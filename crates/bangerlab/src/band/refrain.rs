//! Rank played four-attack windows, then bring one back twice.
//! Ties go to the first completed window in canonical event order.
use super::{BeatNoteEvent, MusicianId, QueuedPhraseNote, SignatureReturn, PPQ};

type Line = Vec<(u32, BeatNoteEvent)>;

#[derive(Clone, Debug)]
struct Candidate {
    rank: (bool, bool, usize, bool, u8),
    notes: Line,
    recalled_at: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Refrain {
    best: Option<Candidate>,
    // The queue supplies provenance only. All four attacks must subsequently
    // survive beat finalization before this line can take priority.
    loan: Option<(u32, Vec<(u32, u8, super::BandTrack)>)>,
    last: Option<(u32, MusicianId)>,
    done: bool,
}

impl Refrain {
    pub(super) fn mark_loan(&mut self, beat: u32, queued: &[QueuedPhraseNote]) {
        self.loan = Some((
            beat,
            queued
                .iter()
                .take(4)
                .map(|n| (n.beat * PPQ + n.tick_offset, n.midi, n.track))
                .collect(),
        ));
    }

    pub(super) fn consider(&mut self, line: &Line) {
        let gaps = [
            line[1].0 - line[0].0,
            line[2].0 - line[1].0,
            line[3].0 - line[2].0,
        ];
        // A stray near-unison onset isn't a recognizable rhythm.
        if *gaps.iter().min().unwrap() < PPQ / 8 {
            return;
        }
        let pitches = [
            line[0].1.midi,
            line[1].1.midi,
            line[2].1.midi,
            line[3].1.midi,
        ];
        let distinct = (0..4)
            .filter(|&i| !pitches[..i].contains(&pitches[i]))
            .count();
        let range = pitches.iter().max().unwrap() - pitches.iter().min().unwrap();
        let varied = gaps.iter().max().unwrap() - gaps.iter().min().unwrap() >= PPQ / 4;
        let recalled_at = self.loan.as_ref().and_then(|(b, loan)| {
            line.iter()
                .map(|(t, n)| (*t, n.midi, n.track))
                .eq(loan.iter().copied())
                .then_some(*b)
        });
        if recalled_at.is_none() && (distinct < 3 || range < 4) {
            return;
        }
        // Prefer a verified loan, then rhythmic contrast and an identifiable
        // contour. Limit the reward for large intervals to a single octave.
        let rank = (
            recalled_at.is_some(),
            varied,
            distinct,
            range <= 14,
            range.min(12),
        );
        if self.best.as_ref().is_none_or(|old| rank > old.rank) {
            self.best = Some(Candidate {
                rank,
                notes: line.clone(),
                recalled_at,
            });
        }
    }

    pub(super) fn quote(&mut self, beat: u32, requested: MusicianId) -> Option<SignatureReturn> {
        let best = self.best.as_ref()?;
        if self.done || beat < best.notes[3].0 / PPQ + 16 {
            return None;
        }
        let from = best.notes[0].1.track.musician()?;
        let mut to = requested;
        if let Some((prev, receiver)) = self.last {
            if beat < prev + 16 {
                return None;
            }
            // The third musician answers the first receiver.
            to = MusicianId::from_active_index(3 - from.index() - receiver.index());
            self.done = true;
        } else if to == from {
            to = MusicianId::from_active_index((from.index() + 1) % 3);
        }
        self.last = Some((beat, to));
        Some(SignatureReturn {
            from,
            to,
            start_beat: beat,
            notes: best.notes.clone(),
            recalled_at: best.recalled_at,
        })
    }

    pub(super) fn playing(&self, start: u32) -> bool {
        self.last.is_some_and(|(beat, _)| start == beat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::band::{BandConfig, BandEcology, BandTrack, Signatures};

    fn line(ticks: [u32; 4], pitches: [u8; 4]) -> Line {
        ticks
            .into_iter()
            .zip(pitches)
            .map(|(tick, midi)| {
                (
                    tick,
                    BeatNoteEvent {
                        track: BandTrack::VoxLead,
                        tick_offset: tick % PPQ,
                        duration: 301,
                        midi,
                        velocity: 92,
                        cents: 0,
                        glide_cents: 0,
                        glide_ms: 0,
                    },
                )
            })
            .collect()
    }

    #[test]
    fn rank_rhythm_before_span_and_leave_space_between_answers() {
        let mut r = Refrain::default();
        let straight = line([0, 960, 1920, 2880], [64, 70, 75, 76]);
        r.consider(&straight);
        let sync = line([120, 600, 1560, 2280], [64, 67, 69, 71]);
        r.consider(&sync);
        r.consider(&line([120, 600, 1560, 2280], [66, 69, 71, 73]));
        r.consider(&line([0, 12, 1440, 2880], [67, 71, 73, 79]));
        assert!(r.quote(17, MusicianId::Spark).is_none());
        let first = r.quote(18, MusicianId::Vox).unwrap();
        assert_eq!(first.notes, sync);
        assert_ne!(first.to, first.from);
        assert!(r.quote(33, MusicianId::Glass).is_none());
        let second = r.quote(34, MusicianId::Vox).unwrap();
        assert_eq!(second.notes, sync);
        assert_ne!(first.to, second.to);
        assert_ne!(second.to, second.from);
        assert!(r.quote(60, MusicianId::Vox).is_none());
    }

    #[test]
    fn only_a_played_loan_has_priority() {
        let mut r = Refrain::default();
        let loan = line([3840, 4800, 5760, 6720], [58, 58, 65, 65]);
        r.loan = Some((4, loan.iter().map(|(t, n)| (*t, n.midi, n.track)).collect()));
        let mut partial = loan.clone();
        partial[3].1.midi = 58;
        r.consider(&partial);
        assert!(r.best.is_none());
        r.consider(&loan);
        r.consider(&line([0, 480, 1200, 2160], [60, 64, 67, 72]));
        let event = r.quote(32, MusicianId::Glass).unwrap();
        assert_eq!(event.notes, loan);
        assert_eq!(event.recalled_at, Some(4));
    }

    #[test]
    fn refrain_is_causal_sparse_and_optional() {
        let mut band = BandEcology::new(BandConfig {
            bars: 48,
            ..Default::default()
        })
        .unwrap();
        let mut control = band.clone();
        band.enable_signatures(true);
        let mut returns = Vec::new();
        for b in 0..192 {
            let plan = band.step_beat(b, None);
            if let Some(q) = band.take_signature_return() {
                assert!(b >= 96);
                assert!(q.notes.iter().all(|(t, _)| *t < 96 * PPQ));
                assert!(plan
                    .automation
                    .iter()
                    .any(|e| e.track == BandTrack::GlassPad
                        && e.target == crate::music::ControlTarget::Gain
                        && e.value == 0.25));
                returns.push(q);
            }
            if returns.is_empty() {
                assert_eq!(control.step_beat(b, None), plan);
            }
        }
        assert_eq!(returns.len(), 2);
        assert_eq!(returns[0].notes, returns[1].notes);
        let mut empty = Signatures {
            refrain: Some(Refrain::default()),
            ..Default::default()
        };
        assert!(empty
            .quote(128, MusicianId::Glass, MusicianId::Vox)
            .is_none());
    }
}
