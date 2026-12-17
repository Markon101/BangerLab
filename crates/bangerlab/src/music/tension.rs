//! A short deterministic tension arc around structural arrivals.
use super::{ensemble::player, track, variation::harmony_at, Note, Pitch, Score, SectionKind, PPQ};
use crate::{
    dsp::{Instrument, Kind},
    require, Result,
};
use serde::Serialize;

const LOW: u8 = 60;
const WIDTH: usize = 20;
const CURVE: [f64; 6] = [0., 0.25, 0.55, 0.85, 1., 0.];

#[derive(Serialize)]
pub struct Arc {
    pub bar: u32,
    pub arrival_tick: u32,
    pub notes: [Note; 6],
    pub target: [f64; 6],
    pub distance: [f64; 6],
    pub total_cost: f64,
}

// Squared chord distance on the unit circle of fifths divided by four,
// for 0..=6 fifth steps. A fixed table avoids platform-specific trig.
pub(super) fn distance(p: u8, chord: (u8, [u8; 4])) -> f64 {
    const D: [f64; 7] = [
        0.,
        0.0669872981077807,
        0.25,
        0.5,
        0.75,
        0.9330127018922193,
        1.,
    ];
    // Rootless upper voicings are common. Count the root and each class once.
    let mut seen = 0u16;
    let mut sum = 0.;
    let mut clash = false;
    for q in std::iter::once(chord.0).chain(chord.1) {
        let bit = 1u16 << (q % 12);
        if seen & bit != 0 {
            continue;
        }
        seen |= bit;
        if p % 12 == q % 12 {
            return 0.;
        }
        let gap = p.abs_diff(q) % 12;
        let step = (gap * 5) % 12;
        sum += D[step.min(12 - step) as usize];
        clash |= matches!(gap, 1 | 11);
    }
    0.25 + 0.5 * sum / f64::from(seen.count_ones()) + if clash { 0.25 } else { 0. }
}

fn arc(score: &Score, bar: u32, arrival: u32, amount: f32, delay: u32) -> Option<Arc> {
    let ticks = [
        arrival - 8 * PPQ,
        arrival - 6 * PPQ,
        arrival - 4 * PPQ,
        arrival - 3 * PPQ,
        arrival,
        arrival + delay,
    ];
    let lengths = [2 * PPQ, 2 * PPQ, PPQ, PPQ, delay, 2 * PPQ - delay];
    let chords = ticks.map(|tick| harmony_at(score, tick));
    let target = CURVE.map(|v| v * f64::from(amount));
    let mut costs = [0.; WIDTH];
    let mut prev = [[0usize; WIDTH]; 6];
    for i in 0..6 {
        let mut next = [f64::INFINITY; WIDTH];
        for (j, cost) in next.iter_mut().enumerate() {
            let p = LOW + j as u8;
            let d = distance(p, chords[i]);
            if (target[i] == 0. && d != 0.) || (i == 4 && amount >= 0.5 && d == 0.) {
                continue;
            }
            let local = 12. * (d - target[i]).powi(2) + 0.002 * (f64::from(p) - 70.).powi(2);
            if i == 0 {
                *cost = local;
                continue;
            }
            for (k, &old) in costs.iter().enumerate() {
                let step = j.abs_diff(k);
                if step > 5 || (i == 5 && (step > 2 || (step == 0 && amount >= 0.5))) {
                    continue;
                }
                let candidate =
                    old + local + 0.035 * (step * step) as f64 + if step == 0 { 0.16 } else { 0. };
                if candidate < *cost {
                    *cost = candidate;
                    prev[i][j] = k;
                }
            }
        }
        costs = next;
    }
    let (mut j, &total_cost) = costs.iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1))?;
    if !total_cost.is_finite() {
        return None;
    }
    let mut pitches = [0; 6];
    for i in (0..6).rev() {
        pitches[i] = LOW + j as u8;
        j = prev[i][j];
    }
    let notes = std::array::from_fn(|i| Note {
        tick: ticks[i],
        duration: lengths[i] * 7 / 8,
        pitch: Pitch {
            midi: pitches[i],
            cents: 0,
        },
        velocity: [61, 68, 78, 86, 89, 76][i],
        glide_cents: 0,
        glide_ms: 0,
    });
    let distance = std::array::from_fn(|i| distance(pitches[i], chords[i]));
    Some(Arc {
        bar,
        arrival_tick: arrival,
        notes,
        target,
        distance,
        total_cost,
    })
}

pub fn compose(
    score: &Score,
    voice: Instrument,
    gain: f32,
    amount: f32,
    delay: u32,
) -> Result<(Score, Vec<Arc>)> {
    score.validate()?;
    voice.validate()?;
    require(
        (0.0..=1.0).contains(&amount) && (0.0..=1.0).contains(&gain),
        "amount and gain must be in 0..=1",
    )?;
    require(
        (PPQ / 4..=PPQ * 3 / 2).contains(&delay),
        "resolution must be 240..=1440 ticks",
    )?;
    require(
        !score.harmony.is_empty(),
        "tension requires written harmony",
    )?;
    let program = match voice.kind {
        Kind::ConcertGrand | Kind::GrandPiano => 0,
        Kind::PipeOrgan | Kind::FlueOrgan => 19,
        Kind::Modal => 11,
        _ => 81,
    };
    let mut part = track("tension", voice.kind, program, gain, -0.27, 0., 0.08);
    part.instrument = voice;
    require(player(&part), "choose a pitched voice")?;
    let bounds = score.bar_boundaries();
    let mut report = Vec::new();
    for pair in score.sections.windows(2) {
        let section = &pair[1];
        if !matches!(section.kind, SectionKind::Peak | SectionKind::Return) {
            continue;
        }
        let tick = bounds[section.start_bar as usize];
        if tick - bounds[pair[0].start_bar as usize] < 8 * PPQ
            || bounds[(section.start_bar + section.bars) as usize] - tick < 4 * PPQ
        {
            continue;
        }
        if part
            .notes
            .last()
            .is_some_and(|n| n.tick + n.duration > tick - 8 * PPQ)
        {
            continue;
        }
        if let Some(a) = arc(score, section.start_bar, tick, amount, delay) {
            part.notes.extend_from_slice(&a.notes);
            report.push(a);
        }
    }
    require(
        !report.is_empty(),
        "no playable peak or return with eight preceding and four following quarter notes",
    )?;
    let mut out = score.clone();
    out.tracks.push(part);
    out.validate()?;
    Ok((out, report))
}

#[test]
fn bass_root_counts_even_when_omitted_above() {
    let chord = (45, [56, 59, 61, 64]);
    assert_eq!(distance(69, chord), 0.);
    for n in 60..72 {
        assert_eq!(
            distance(n, (45, [57, 61, 64, 69])),
            distance(n, (45, [61, 64, 73, 76]))
        );
        assert!((distance(n, chord) - distance(n + 1, (46, [57, 60, 62, 65]))).abs() < 1e-12);
    }
}
