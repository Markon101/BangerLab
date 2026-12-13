//! Offline motif exchanges. Each bar can hear earlier replies, never future ones.
use super::{ensemble::player, variation::harmony_at, Note, Pitch, Score, Track, PPQ};
use crate::{
    require,
    rng::{derive, Rng},
    Result,
};
use serde::Serialize;

const DIALOGUE: u64 = 0x4449414c4f475545;
const GRID: u32 = PPQ / 4;

#[derive(Serialize)]
pub struct Exchange {
    pub from: String,
    pub to: String,
    pub source: [Note; 3],
    pub response: [Note; 3],
    pub compact: bool,
    pub inverted: bool,
    pub pickup: bool,
    pub simultaneous_notes: usize,
}

struct Line<'a> {
    track: &'a Track,
    ends: Vec<u32>,
    center: i16,
    added: Vec<Note>,
}

impl<'a> Line<'a> {
    fn new(track: &'a Track) -> Self {
        let mut high = 0;
        let ends = track
            .notes
            .iter()
            .map(|n| {
                high = high.max(n.tick + n.duration);
                high
            })
            .collect();
        let mut pitches: Vec<_> = track.notes.iter().map(|n| n.pitch.midi).collect();
        let mid = pitches.len() / 2;
        let center = i16::from(*pitches.select_nth_unstable(mid).1).clamp(48, 84);
        Self {
            track,
            ends,
            center,
            added: vec![],
        }
    }

    // Prefix maxima include sustained notes hidden behind shorter ones.
    fn sounding(&self, start: u32, end: u32) -> impl Iterator<Item = &Note> {
        let first = self.ends.partition_point(|&e| e <= start);
        self.track.notes[first..]
            .iter()
            .take_while(move |n| n.tick < end)
            .filter(move |n| n.tick + n.duration > start)
    }

    fn motif(&self, tick: u32) -> Option<[Note; 3]> {
        let i = self.track.notes.partition_point(|n| n.tick < tick);
        let mut recent = self.track.notes[i.saturating_sub(3)..i].to_vec();
        recent.extend(self.added.iter().rev().take(3).copied());
        recent.sort_by_key(|n| n.tick);
        let notes: [Note; 3] = recent
            .get(recent.len().checked_sub(3)?..)?
            .try_into()
            .ok()?;
        (tick - notes[0].tick <= 8 * PPQ
            && tick - notes[2].tick >= GRID
            && notes.windows(2).all(|p| p[0].tick < p[1].tick)
            && notes.iter().any(|n| n.pitch.midi != notes[0].pitch.midi))
        .then_some(notes)
    }
}

fn phrase(
    score: &Score,
    from: &Line,
    to: &Line,
    start: u32,
    limit: u32,
    inverted: bool,
    unit: u32,
) -> Option<Exchange> {
    let source = from.motif(start)?;
    // Compress the call's rhythm to a short answer while retaining its accent spacing.
    let span = source[2].tick - source[0].tick;
    let middle = (((source[1].tick - source[0].tick) * 4 + span / 2) / span).clamp(1, 3);
    let offsets = [0, middle * unit, 4 * unit];
    let end = start + 5 * unit;
    if end > limit
        || to
            .sounding(start.saturating_sub(unit / 2), end)
            .next()
            .is_some()
    {
        return None;
    }
    let next = to.track.notes.partition_point(|n| n.tick < end);
    let landing = to.track.notes.get(next).filter(|n| n.tick - end <= GRID);
    let mut response = source;
    let mut simultaneous_notes = 0;
    let mut previous = None;
    for j in 0..3 {
        let tick = start + offsets[j];
        let duration = (offsets.get(j + 1).copied().unwrap_or(5 * unit) - offsets[j]) * 3 / 4;
        let (_, chord) = harmony_at(score, tick);
        let sounding: Vec<_> = from.sounding(tick, tick + duration).take(9).collect();
        if sounding.len() > 8 {
            return None;
        }
        simultaneous_notes += usize::from(!sounding.is_empty());
        let delta =
            i16::from(source[j].pitch.midi) - i16::from(source[j.saturating_sub(1)].pitch.midi);
        let motion = if inverted { -delta } else { delta };
        let target = previous.map_or(to.center, |p| p + motion.clamp(-7, 7));
        let pitch = (to.center - 10..=to.center + 10)
            .filter(|p| chord.iter().any(|&c| i16::from(c) % 12 == p % 12))
            .filter(|p| {
                sounding.iter().all(|n| {
                    matches!(
                        (p - i16::from(n.pitch.midi)).unsigned_abs() % 12,
                        3 | 4 | 5 | 7 | 8 | 9
                    )
                })
            })
            .filter(|p| {
                previous
                    .is_none_or(|prev: i16| (*p - prev).abs() <= 9 && (motion == 0 || *p != prev))
            })
            .min_by_key(|p| {
                let contrary = previous.is_some_and(|prev| motion * (*p - prev) < 0);
                let approach = if j == 2 {
                    landing.map_or(0, |n| (*p - i16::from(n.pitch.midi)).abs().min(12))
                } else {
                    0
                };
                2 * (*p - target).abs() + 6 * i16::from(contrary) + approach
            })?;
        response[j] = Note {
            tick,
            duration,
            pitch: Pitch {
                midi: pitch as u8,
                cents: 0,
            },
            velocity: (source[j].velocity as u16 * 3 / 4).clamp(1, 96) as u8,
            glide_cents: 0,
            glide_ms: 0,
        };
        previous = Some(pitch);
    }
    Some(Exchange {
        from: from.track.name.clone(),
        to: to.track.name.clone(),
        source,
        response,
        compact: unit < GRID,
        inverted,
        pickup: landing.is_some(),
        simultaneous_notes,
    })
}

pub fn compose(
    score: &Score,
    lead: &str,
    partner: &str,
    density: f32,
) -> Result<(Score, Vec<Exchange>)> {
    score.validate()?;
    require((0.0..=1.0).contains(&density), "density must be in 0..=1")?;
    require(
        !score.harmony.is_empty(),
        "dialogue requires a harmonic timeline",
    )?;
    let find = |name: &str| {
        score
            .tracks
            .iter()
            .position(|t| t.name.eq_ignore_ascii_case(name))
    };
    let (Some(a), Some(b)) = (find(lead), find(partner)) else {
        return Err("unknown dialogue player".into());
    };
    require(
        a != b
            && [a, b].iter().all(|&i| {
                let t = &score.tracks[i];
                player(t) && !t.notes.is_empty() && t.gain > 0.0
            }),
        "choose two distinct sounding pitched players",
    )?;
    let mut lines = [Line::new(&score.tracks[a]), Line::new(&score.tracks[b])];
    let bounds = score.bar_boundaries();
    let mut exchanges = vec![];
    let mut turn = 0;
    let mut free = 0;
    let mut retry_bar = 0;
    for (bar, pair) in bounds.windows(2).enumerate() {
        let mut rng = Rng::new(derive(score.seed, &[DIALOGUE, bar as u64]));
        if rng.unit() >= density {
            continue;
        }
        let section = score
            .sections
            .partition_point(|s| s.start_bar <= bar as u32);
        let boundary = score
            .sections
            .get(section)
            .map_or(score.total_ticks(), |s| bounds[s.start_bar as usize]);
        let limit = pair[1].min(boundary.saturating_sub(2 * PPQ));
        let inverted = rng.unit() < 0.5;
        for sender in [turn, 1 - turn] {
            // Allow the last responder two bars to initiate a return before repeating.
            if sender != turn && bar < retry_bar {
                continue;
            }
            let receiver = 1 - sender;
            let best = [GRID, GRID / 2].into_iter().find_map(|unit| {
                (pair[0]..limit)
                    .step_by(unit as usize)
                    .filter(|t| *t >= free)
                    .filter_map(|t| {
                        phrase(
                            score,
                            &lines[sender],
                            &lines[receiver],
                            t,
                            limit,
                            inverted,
                            unit,
                        )
                    })
                    .min_by_key(|x| (!x.pickup, x.simultaneous_notes, x.response[0].tick))
            });
            if let Some(x) = best {
                lines[receiver].added.extend(x.response);
                turn = receiver;
                retry_bar = bar + 3;
                free = x.response[2].tick + GRID + PPQ;
                exchanges.push(x);
                break;
            }
        }
    }
    let mut out = score.clone();
    for (i, line) in [a, b].into_iter().zip(lines) {
        out.tracks[i].notes.extend(line.added);
        out.tracks[i].notes.sort_by_key(|n| n.tick);
    }
    out.validate()?;
    Ok((out, exchanges))
}
