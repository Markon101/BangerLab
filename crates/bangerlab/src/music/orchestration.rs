//! Coordinate timbre, articulation and alternating percussion around Tension arcs.
use super::{
    ensemble::player, tension::distance, track, variation::harmony_at, ControlPoint, ControlTarget,
    Note, Pitch, Score, SectionKind, PPQ,
};
use crate::{dsp::Kind, require, Result};
use serde::Serialize;

#[derive(Serialize)]
pub struct Gesture {
    pub arrival: u32,
    pub resolution: u32,
    pub pressure: [f32; 5],
    pub shortened: usize,
    pub pulses: usize,
}

pub fn apply(
    score: &Score,
    expression: f32,
    rhythm: f32,
    bells: bool,
) -> Result<(Score, Vec<Gesture>)> {
    score.validate()?;
    require(
        [expression, rhythm]
            .into_iter()
            .all(|v| (0.0..=1.0).contains(&v)),
        "expression and rhythm must be in 0..=1",
    )?;
    let mut out = score.clone();
    if expression == 0. && rhythm == 0. {
        return Ok((out, vec![]));
    }
    let Some(line) = score.tracks.iter().find(|t| t.name == "tension") else {
        return Err("run tension first".into());
    };
    require(
        !score.harmony.is_empty() && !line.notes.is_empty() && line.notes.len() % 6 == 0,
        "expected six-note tension arcs with harmony",
    )?;
    let bounds = score.bar_boundaries();
    let mut pulses = [
        track("rush-left", Kind::Hat, 0, 0.25, -0.65, 0., 0.),
        track("rush-right", Kind::Hat, 0, 0.25, 0.65, 0., 0.),
    ];
    if bells {
        for part in &mut pulses {
            part.instrument = crate::dsp::Instrument::preset(Kind::Modal);
            part.instrument.release_s = 0.14;
            part.program = 11;
            part.gain = 0.48;
        }
    }
    let mut report = vec![];
    let mut last_end = None;
    for notes in line.notes.chunks_exact(6) {
        let arrival = notes[4].tick;
        let resolution = notes[5].tick;
        let start = notes[0].tick;
        let finish = resolution;
        require(
            last_end.is_none_or(|end| start > end)
                && [0, 2, 4, 5, 8]
                    .iter()
                    .enumerate()
                    .all(|(i, b)| notes[i].tick == start + b * PPQ)
                && (arrival + PPQ / 4..=arrival + 3 * PPQ / 2).contains(&resolution)
                && finish <= score.total_ticks()
                && score.sections.iter().any(|s| {
                    matches!(s.kind, SectionKind::Peak | SectionKind::Return)
                        && bounds[s.start_bar as usize] == arrival
                }),
            "expected isolated tension arcs at peaks or returns",
        )?;
        last_end = Some(finish);
        let pressure = std::array::from_fn(|i| {
            distance(notes[i].pitch.midi, harmony_at(score, notes[i].tick)) as f32
        });
        let depth = pressure.iter().copied().fold(0f32, f32::max);
        let mut gesture = Gesture {
            arrival,
            resolution,
            pressure,
            shortened: 0,
            pulses: 0,
        };
        let stop = arrival - 2 * PPQ;
        if depth == 0. {
            report.push(gesture);
            continue;
        }
        if expression > 0. {
            if out.schema == 1 {
                out.schema = 2;
            }
            for (part, original) in out.tracks.iter_mut().zip(&score.tracks) {
                if !player(part) || part.name == line.name {
                    continue;
                }
                // Existing lanes belong to the arranger. Only add unused controls.
                for (target, base) in [
                    (ControlTarget::Tone, part.instrument.tone),
                    (ControlTarget::Motion, part.instrument.motion),
                    (ControlTarget::Gain, 1.),
                ] {
                    if original.automation.iter().any(|p| p.target == target) {
                        continue;
                    }
                    if target == ControlTarget::Motion && part.instrument.kind != Kind::Orbit {
                        continue;
                    }
                    let points = [
                        (start, 0.),
                        (notes[1].tick, 0.25 * depth),
                        (notes[2].tick, pressure[2].max(0.4 * depth)),
                        (notes[3].tick, pressure[3].max(0.65 * depth)),
                        (stop, depth),
                        (arrival - PPQ / 8, depth),
                        (arrival, pressure[4]),
                        (resolution, 0.),
                    ];
                    for (tick, weight) in points {
                        let force = expression * weight;
                        let value = match target {
                            ControlTarget::Tone => base + (1. - base) * force * 0.85,
                            ControlTarget::Motion => {
                                if tick < arrival {
                                    base * (1. - 0.9 * force)
                                } else {
                                    base + (1. - base) * force
                                }
                            }
                            ControlTarget::Gain => {
                                if tick < arrival {
                                    1. - 0.4 * force
                                } else {
                                    1.
                                }
                            }
                        };
                        part.automation.push(ControlPoint {
                            tick,
                            target,
                            value,
                        });
                    }
                }
                for n in &mut part.notes {
                    if (start..stop).contains(&n.tick)
                        && n.tick + n.duration <= stop
                        && n.duration <= PPQ
                    {
                        let u = (n.tick - start) as f32 / (stop - start) as f32;
                        let gate = (n.duration as f32 * (1. - 0.58 * u * expression * depth))
                            .round()
                            .max(1.) as u32;
                        gesture.shortened += usize::from(gate < n.duration);
                        n.duration = gate;
                    }
                }
            }
        }
        if rhythm > 0. {
            // Offbeats accelerate from eighths into sixteenths and thirty-seconds.
            let mut tick = start + PPQ / 4;
            while tick < stop {
                let u = (tick - start) as f32 / (stop - start) as f32;
                let step = if u < 0.5 {
                    PPQ / 2
                } else if u < 0.83 {
                    PPQ / 4
                } else {
                    PPQ / 8
                };
                let velocity = ((44. + 55. * u) * depth * rhythm).round() as u8;
                if velocity > 0 {
                    // Alternate an upper neighbor with a rising register.
                    let midi = if bells {
                        let chord = harmony_at(score, tick).1;
                        let goal = 60
                            + (20. * u).round() as u8
                            + if gesture.pulses % 2 == 0 { 0 } else { 5 };
                        (56u8..=89)
                            .filter(|p| chord.iter().any(|q| p % 12 == q % 12))
                            .min_by_key(|p| p.abs_diff(goal))
                            .unwrap()
                    } else {
                        42
                    };
                    pulses[gesture.pulses % 2].notes.push(Note {
                        tick,
                        duration: step / 2,
                        pitch: Pitch { midi, cents: 0 },
                        velocity,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                    gesture.pulses += 1;
                }
                tick += step;
            }
        }
        report.push(gesture);
    }
    for part in &mut out.tracks {
        part.automation.sort_by_key(|p| p.tick);
    }
    out.tracks
        .extend(pulses.into_iter().filter(|t| !t.notes.is_empty()));
    out.validate()?;
    Ok((out, report))
}
