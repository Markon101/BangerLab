//! Opt-in score variations. Reports trace recalls without changing the score format.
use super::{Note, Pitch, Score, SectionKind, Track};
use crate::{
    dsp::{Instrument, Kind},
    require,
    rng::derive,
    Result,
};
use serde::Serialize;
use std::ops::Range;

#[derive(Serialize)]
pub struct Recall {
    pub track: String,
    pub source_bar: u32,
    pub source_bars: u32,
    pub return_bar: u32,
    pub return_bars: u32,
    pub notes: usize,
    pub transposition: i16,
}

#[derive(Serialize)]
pub struct Report {
    pub recalls: Vec<Recall>,
    pub tuned_drops: usize,
    pub rumble_bars: Option<[u32; 2]>,
}

pub fn apply(score: &Score, memory: bool, long_bass: bool) -> Result<(Score, Report)> {
    score.validate()?;
    require(memory || long_bass, "choose musical memory or long bass")?;
    let mut varied = score.clone();
    let bounds = score.bar_boundaries();
    let recalls = if memory {
        recall_phrases(&mut varied, &bounds)
    } else {
        Vec::new()
    };
    let (tuned_drops, rumble_bars) = if long_bass {
        add_long_bass(&mut varied, &bounds)?
    } else {
        (0, None)
    };
    varied.validate()?;
    Ok((
        varied,
        Report {
            recalls,
            tuned_drops,
            rumble_bars,
        },
    ))
}

pub(super) fn harmony_at(score: &Score, tick: u32) -> (u8, [u8; 4]) {
    score
        .harmony
        .partition_point(|chord| chord.tick <= tick)
        .checked_sub(1)
        .map_or((score.root_midi, [score.root_midi; 4]), |i| {
            (score.harmony[i].root, score.harmony[i].voicing)
        })
}

fn phrase_notes(notes: &[Note], start: u32, end: u32) -> Option<Range<usize>> {
    let from = notes.partition_point(|note| note.tick < start);
    let to = notes.partition_point(|note| note.tick < end);
    let inside = &notes[from..to];
    if !(2..=8).contains(&inside.len())
        || notes[..from]
            .iter()
            .rev()
            .any(|note| note.tick + note.duration > start)
        || inside.iter().any(|note| note.tick + note.duration > end)
        || inside.windows(2).any(|pair| pair[0].tick == pair[1].tick)
        || inside
            .iter()
            .all(|note| note.pitch.midi == inside[0].pitch.midi)
    {
        return None;
    }
    Some(from..to)
}

struct PhraseMemory {
    bar: usize,
    ticks: Range<u32>,
    bars: usize,
    notes: Vec<Note>,
    root: u8,
    theme: bool,
    last_heard: usize,
}

impl PhraseMemory {
    fn fit(&self, target: Range<u32>, root: u8, reference: &[Note]) -> Option<(i16, Vec<Note>)> {
        let count = self.notes.len().min(reference.len());
        let source_end = self.notes.get(count).map_or(self.ticks.end, |n| n.tick);
        let target_end = reference.get(count).map_or(target.end, |n| n.tick);
        let pitch_class = (i16::from(root) - i16::from(self.root) + 6).rem_euclid(12) - 6;
        let wanted = i16::from(reference[0].pitch.midi) - i16::from(self.notes[0].pitch.midi);
        let shift = pitch_class + 12 * (wanted - pitch_class + 6).div_euclid(12);
        let project_tick = |tick| {
            target.start
                + (u64::from(tick - self.ticks.start) * u64::from(target_end - target.start)
                    / u64::from(source_end - self.ticks.start)) as u32
        };
        let mut moved = self.notes[..count].to_vec();
        for note in &mut moved {
            let pitch = i16::from(note.pitch.midi) + shift;
            if !(0..=127).contains(&pitch) {
                return None;
            }
            note.pitch.midi = pitch as u8;
            let end = project_tick((note.tick + note.duration).min(source_end));
            note.tick = project_tick(note.tick);
            note.duration = (end - note.tick).max(1);
        }
        if moved.windows(2).any(|pair| pair[0].tick == pair[1].tick)
            || moved.iter().zip(reference).all(|(a, b)| {
                (a.tick, a.duration, a.pitch.midi, a.pitch.cents)
                    == (b.tick, b.duration, b.pitch.midi, b.pitch.cents)
            })
        {
            return None;
        }
        Some((shift, moved))
    }
}

fn recall_phrases(score: &mut Score, bounds: &[u32]) -> Vec<Recall> {
    let lead = ["pilot", "lead", "vocal"].into_iter().find_map(|name| {
        score.tracks.iter().position(|track| {
            track.name.eq_ignore_ascii_case(name)
                && !track.instrument.kind.percussion()
                && !track.notes.is_empty()
        })
    });
    let Some(lead) = lead else { return Vec::new() };
    let mut recovered = Vec::new();
    let mut memory: Vec<PhraseMemory> = Vec::new();
    for section in &score.sections {
        let first = section.start_bar as usize;
        let stop = first + section.bars as usize;
        for bar in first..stop {
            let track = &score.tracks[lead];
            // A sparse melody can take several bars to complete a figure.
            let Some((bars, ticks, notes)) = (1..=(stop - bar).min(4)).find_map(|bars| {
                let ticks = bounds[bar]..bounds[bar + bars];
                let notes = phrase_notes(&track.notes, ticks.start, ticks.end)?;
                Some((bars, ticks, notes))
            }) else {
                continue;
            };
            let (root, chord) = harmony_at(score, ticks.start);
            let current = &track.notes[notes.clone()];

            match section.kind {
                SectionKind::Theme | SectionKind::Build | SectionKind::Peak => {
                    memory.push(PhraseMemory {
                        bar,
                        bars,
                        ticks,
                        notes: current.to_vec(),
                        root,
                        theme: section.kind == SectionKind::Theme,
                        last_heard: bar + bars - 1,
                    });
                }
                SectionKind::Break | SectionKind::Return => {
                    let choice = memory
                        .iter()
                        .enumerate()
                        .filter(|(_, old)| bar >= old.last_heard + 4)
                        .filter_map(|(i, old)| {
                            let (shift, moved) = old.fit(ticks.clone(), root, current)?;
                            let cadence_pitch = moved.last()?.pitch.midi % 12;
                            let cadence = chord.iter().any(|p| p % 12 == cadence_pitch);
                            let tie =
                                derive(score.seed, &[0x5245_4341_4c4c, old.bar as u64, bar as u64]);
                            let rank = (
                                cadence,
                                old.theme,
                                moved.len(),
                                bars == old.bars,
                                bar - old.last_heard,
                                tie,
                            );
                            Some((rank, i, shift, moved))
                        })
                        .max_by_key(|(rank, ..)| *rank);
                    if let Some((_, i, shift, moved)) = choice {
                        let old = &mut memory[i];
                        old.last_heard = bar + bars - 1;
                        let count = moved.len();
                        let dst = &mut score.tracks[lead].notes[notes.start..notes.start + count];
                        for (dst, mut note) in dst.iter_mut().zip(moved) {
                            if section.kind == SectionKind::Break {
                                note.velocity =
                                    note.velocity.min(dst.velocity).saturating_sub(8).max(1);
                            }
                            *dst = note;
                        }
                        recovered.push(Recall {
                            track: score.tracks[lead].name.clone(),
                            source_bar: old.bar as u32 + 1,
                            source_bars: old.bars as u32,
                            return_bar: bar as u32 + 1,
                            return_bars: bars as u32,
                            notes: count,
                            transposition: shift,
                        });
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    recovered
}

fn low_pitch(root: u8) -> u8 {
    24 + root % 12
}

fn add_long_bass(score: &mut Score, bounds: &[u32]) -> Result<(usize, Option<[u32; 2]>)> {
    let mut drops = 0;
    for i in 0..score.tracks.len() {
        if score.tracks[i].instrument.kind != Kind::SubBoom {
            continue;
        }
        let notes = &score.tracks[i].notes;
        if notes.is_empty() {
            continue;
        }
        let mut tuned = notes.clone();
        for (j, note) in tuned.iter_mut().enumerate() {
            let bar = bounds.partition_point(|&tick| tick <= note.tick) - 1;
            let limit = bounds[(bar + 2).min(bounds.len() - 1)];
            let next = notes.get(j + 1).map_or(limit, |next| {
                if next.tick > note.tick {
                    limit.min(next.tick)
                } else {
                    limit
                }
            });
            note.pitch = Pitch {
                midi: low_pitch(harmony_at(score, note.tick).0),
                cents: 0,
            };
            note.duration = (next - note.tick).max(1);
        }
        drops += tuned.len();
        score.tracks[i].instrument = Instrument::preset(Kind::TunedDrop);
        score.tracks[i].notes = tuned;
    }

    let rumble_region = score
        .sections
        .iter()
        .filter(|s| matches!(s.kind, SectionKind::Break | SectionKind::Coda) && s.bars >= 2)
        .find_map(|s| {
            let start = s.start_bar as usize;
            let end = bounds[start + (s.bars.min(4) as usize)];
            let tick = bounds[start];
            let occupied = score.tracks.iter().any(|track| {
                matches!(
                    track.instrument.kind,
                    Kind::Bass | Kind::Reese | Kind::PulseBass | Kind::TunedDrop | Kind::Rumble
                ) && track
                    .notes
                    .iter()
                    .any(|n| n.pitch.midi < 48 && n.tick < end && n.tick + n.duration > tick)
            });
            (!occupied).then_some((start, tick, end))
        });
    let Some((start, tick, end)) = rumble_region else {
        return Ok((drops, None));
    };
    require(score.tracks.len() < 32, "rumble needs one free track")?;
    require(
        score
            .tracks
            .iter()
            .all(|t| !t.name.eq_ignore_ascii_case("long-rumble")),
        "score already has a long-rumble track",
    )?;
    let (root, _) = harmony_at(score, tick);
    score.tracks.push(Track {
        name: "long-rumble".to_owned(),
        program: 38,
        instrument: Instrument::preset(Kind::Rumble),
        gain: 0.48,
        pan: 0.0,
        space: 0.0,
        duck: 0.30,
        reverb: 0.0,
        drive: 0.0,
        chorus: 0.0,
        delay: 0.0,
        hpf_hz: 0.0,
        air: 0.0,
        automation: Vec::new(),
        notes: vec![Note {
            tick,
            duration: end - tick,
            pitch: Pitch {
                midi: low_pitch(root),
                cents: 0,
            },
            velocity: 98,
            glide_cents: 0,
            glide_ms: 0,
        }],
    });
    Ok((
        drops,
        Some([
            start as u32 + 1,
            bounds.partition_point(|&b| b < end) as u32,
        ]),
    ))
}

/// Pull selected melody targets toward the inferred tonic scale and active chord.
pub fn adjust_key(score: &mut Score, strength: f32, names: &[String]) -> Result<usize> {
    require(super::unit(strength), "key strength must be 0..=1")?;
    score.validate()?;
    if strength == 0.0 {
        return Ok(0);
    }
    let selected: Vec<usize> = if names.is_empty() {
        ["pilot", "lead", "vocal"]
            .into_iter()
            .find_map(|name| {
                score.tracks.iter().position(|track| {
                    track.name.eq_ignore_ascii_case(name) && !track.instrument.kind.percussion()
                })
            })
            .into_iter()
            .collect()
    } else {
        let mut selected = Vec::new();
        for name in names {
            let index = score
                .tracks
                .iter()
                .position(|track| {
                    track.name.eq_ignore_ascii_case(name) && !track.instrument.kind.percussion()
                })
                .ok_or_else(|| format!("no pitched track named {name}"))?;
            if !selected.contains(&index) {
                selected.push(index);
            }
        }
        selected
    };
    require(
        !selected.is_empty(),
        "key strength needs a melody track or --key-track",
    )?;
    let tonic = score.root_midi % 12;
    let major = score
        .harmony
        .iter()
        .find(|chord| chord.root % 12 == tonic)
        .is_some_and(|chord| chord.voicing.iter().any(|p| p % 12 == (tonic + 4) % 12));
    let scale = if major {
        [0, 2, 4, 5, 7, 9, 11]
    } else {
        [0, 2, 3, 5, 7, 8, 10]
    };
    let mut changed = 0;
    for index in selected {
        for (i, note) in score.tracks[index].notes.iter_mut().enumerate() {
            let seed = derive(score.seed, &[0x4b45_592d_544f_4e45, index as u64, i as u64]);
            if crate::rng::Rng::new(seed).unit() >= strength {
                continue;
            }
            let pos = score
                .harmony
                .partition_point(|chord| chord.tick <= note.tick);
            let chord = pos.checked_sub(1).map(|i| &score.harmony[i]);
            let chord_tone = |pc| {
                chord.is_some_and(|h| h.root % 12 == pc || h.voicing.iter().any(|n| n % 12 == pc))
            };
            let allowed = |pitch: u8| {
                let pc = pitch % 12;
                chord_tone(pc) || scale.contains(&((pc + 12 - tonic) % 12))
            };
            let original = i32::from(note.pitch.midi) * 100 + i32::from(note.pitch.cents);
            let pitch = (0u8..=127)
                .filter(|&p| allowed(p))
                .min_by_key(|&p| ((i32::from(p) * 100 - original).abs(), !chord_tone(p % 12)))
                .expect("tonic scale has allowed pitches");
            if (pitch, 0) != (note.pitch.midi, note.pitch.cents) {
                changed += 1;
                note.pitch = Pitch {
                    midi: pitch,
                    cents: 0,
                };
            }
        }
    }
    Ok(changed)
}

/// Reflect the last melodic interval into a short chord-tone answer.
pub fn reply(score: &Score, source: &str, reserve_ticks: u32) -> Result<Score> {
    use super::{ControlPoint, ControlTarget, PPQ};
    score.validate()?;
    let lead = score
        .tracks
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(source));
    let Some(lead) = lead else {
        return Err(format!("unknown reply source {source}").into());
    };
    require(
        !lead.instrument.kind.percussion(),
        "choose a pitched reply source",
    )?;
    let mut part = super::track("orbit-reply", Kind::Orbit, 81, 0.19, -0.32, 0.16, 0.12);
    let mut held_until = 0;
    let end = score.total_ticks();
    let bounds = score.bar_boundaries();
    for (i, call) in lead.notes.iter().enumerate() {
        held_until = held_until.max(call.tick + call.duration);
        let next = lead.notes.get(i + 1).map_or(end, |n| n.tick);
        if i == 0 || call.tick <= lead.notes[i - 1].tick {
            continue;
        }
        // Keep whole answers together and preserve stops before section changes.
        let section = score
            .sections
            .partition_point(|s| bounds[s.start_bar as usize] <= call.tick);
        let boundary = score
            .sections
            .get(section)
            .map_or(end, |s| bounds[s.start_bar as usize]);
        let next = if reserve_ticks == 0 {
            next
        } else {
            next.min(boundary.saturating_sub(reserve_ticks))
        };
        if next.saturating_sub(held_until) < PPQ {
            continue;
        }
        let interval = i16::from(lead.notes[i - 1].pitch.midi) - i16::from(call.pitch.midi);
        let step = if interval == 0 {
            -4
        } else {
            interval.clamp(-7, 7)
        };
        let start = held_until + PPQ / 4;
        let mut pitch = i16::from(call.pitch.midi);
        let count = if next - start >= PPQ * 3 / 2 { 3 } else { 2 };
        for j in 0..count {
            let tick = start + j * (next - start).min(PPQ * 2) / count;
            let (_, chord) = harmony_at(score, tick);
            let target = (pitch + if j == 2 { -step } else { step }).clamp(55, 84);
            let previous = pitch;
            pitch = (52i16..=88)
                .filter(|p| chord.iter().any(|c| c % 12 == (*p % 12) as u8))
                .min_by_key(|p| ((*p == previous), (*p - target).abs()))
                .unwrap();
            let glide = if score.schema == 2 && j > 0 {
                (previous - pitch).clamp(-2, 2) * 100
            } else {
                0
            };
            part.notes.push(Note {
                tick,
                duration: (next - start).min(PPQ * 2) / count * 3 / 4,
                pitch: Pitch {
                    midi: pitch as u8,
                    cents: 0,
                },
                velocity: (call.velocity.saturating_sub(12 * j as u8)).max(1),
                glide_cents: glide,
                glide_ms: if glide == 0 { 0 } else { 65 },
            });
            if score.schema == 2 {
                part.automation.push(ControlPoint {
                    tick,
                    target: ControlTarget::Tone,
                    value: if j == 0 { 0.72 } else { 0.29 },
                });
            }
        }
    }
    require(
        !part.notes.is_empty(),
        "no eligible melodic rests of at least one quarter note",
    )?;
    let mut varied = score.clone();
    varied.tracks.push(part);
    varied.validate()?;
    Ok(varied)
}
