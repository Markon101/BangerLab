//! Transfer a written motif to a new voice at later structural peaks.
use super::{ensemble::player, track, variation::harmony_at, Note, Score, SectionKind, PPQ};
use crate::{
    dsp::{Instrument, Kind},
    require, Result,
};
use serde::Serialize;

#[derive(Serialize)]
pub struct Recall {
    pub section: SectionKind,
    pub bar: u32,
    pub compressed: bool,
    pub transposition: i16,
    pub notes: Vec<Note>,
}

#[derive(Serialize)]
pub struct Memory {
    pub source: String,
    pub source_bar: u32,
    pub motif: Vec<Note>,
    pub recalls: Vec<Recall>,
}

// Preserve the whole contour. Prefer one transposition that fits every onset
// over independent pitch corrections that can erase a signature interval.
fn transpose(score: &Score, notes: &[Note], root: u8) -> Option<i16> {
    let target = harmony_at(score, notes[0].tick).0;
    let shift = (i16::from(target) - i16::from(root) + 6).rem_euclid(12) - 6;
    (-24i16..=24)
        .filter(|d| {
            notes
                .iter()
                .all(|n| (40..=96).contains(&(i16::from(n.pitch.midi) + d)))
        })
        .min_by_key(|d| {
            let misses = notes
                .iter()
                .map(|n| {
                    let (_, chord) = harmony_at(score, n.tick);
                    let p = (i16::from(n.pitch.midi) + d) % 12;
                    i32::from(!chord.iter().any(|&v| i16::from(v) % 12 == p))
                })
                .sum::<i32>();
            (misses, (*d - shift).abs(), d.abs())
        })
}

pub fn compose(
    score: &Score,
    source: &str,
    source_bar: u32,
    bars: u32,
    voice: Instrument,
    gain: f32,
    bridge: bool,
) -> Result<(Score, Memory)> {
    score.validate()?;
    voice.validate()?;
    require(
        gain.is_finite() && (0.0..=1.0).contains(&gain),
        "gain must be in 0..=1",
    )?;
    require(
        !score.harmony.is_empty(),
        "reprise requires written harmony",
    )?;
    require(
        source_bar < score.bars && (1..=score.bars - source_bar).contains(&bars),
        "invalid motif bar range",
    )?;
    let Some(lead) = score
        .tracks
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(source))
    else {
        return Err("unknown reprise source".into());
    };
    let program = match voice.kind {
        Kind::GrandPiano | Kind::ConcertGrand => 0,
        Kind::FlueOrgan | Kind::PipeOrgan => 19,
        Kind::Modal => 11,
        Kind::Waveguide => 24,
        _ => 81,
    };
    let mut part = track("reprise", voice.kind, program, gain, 0.25, 0.11, 0.12);
    part.instrument = voice;
    require(
        player(lead) && player(&part) && lead.gain > 0.0,
        "choose pitched players",
    )?;
    let bounds = score.bar_boundaries();
    let start = bounds[source_bar as usize];
    let end = bounds[(source_bar + bars) as usize];
    let motif: Vec<_> = lead
        .notes
        .iter()
        .copied()
        .filter(|n| (start..end).contains(&n.tick))
        .collect();
    require(
        (3..=16).contains(&motif.len())
            && motif.windows(2).all(|p| p[0].tick < p[1].tick)
            && motif.iter().any(|n| n.pitch.midi != motif[0].pitch.midi),
        "select 3 to 16 melodic notes with distinct onsets and at least two pitches",
    )?;
    let root = harmony_at(score, motif[0].tick).0;
    let mut recalls = vec![];
    let last_peak = score
        .sections
        .iter()
        .rev()
        .find(|s| matches!(s.kind, SectionKind::Peak | SectionKind::Return))
        .map_or(0, |s| s.start_bar);
    for section in &score.sections {
        let stretched =
            bridge && section.kind == SectionKind::Break && section.start_bar < last_peak;
        if section.start_bar < source_bar + bars
            || !(stretched || matches!(section.kind, SectionKind::Peak | SectionKind::Return))
        {
            continue;
        }
        let stop = section.start_bar + section.bars;
        let limit = bounds[stop as usize].saturating_sub(2 * PPQ);
        let compressed = section.kind == SectionKind::Peak && section.start_bar < last_peak;
        // A short preview, then two statements separated by half a section.
        let mut anchors = vec![section.start_bar];
        if !stretched && !compressed && section.bars >= 8 {
            anchors.push(section.start_bar + section.bars / 2);
        }
        for bar in anchors {
            let at = bounds[bar as usize];
            if part.notes.iter().any(|n| n.tick + n.duration > at) {
                continue;
            }
            let multiplier = if stretched { 2 } else { 1 };
            let divisor = if compressed { 2 } else { 1 };
            let mut notes: Vec<_> = motif
                .iter()
                .take(if compressed { 3 } else { motif.len() })
                .map(|n| {
                    let mut note = *n;
                    note.tick = at + (n.tick - start) * multiplier / divisor;
                    note.duration = (n.duration * multiplier / divisor).max(1);
                    if compressed || stretched {
                        note.velocity = (u16::from(n.velocity) * 3 / 4).max(1) as u8;
                    }
                    note
                })
                .collect();
            if notes.iter().any(|n| n.tick + n.duration > limit)
                || notes.windows(2).any(|p| p[0].tick == p[1].tick)
            {
                continue;
            }
            let Some(transposition) = transpose(score, &notes, root) else {
                continue;
            };
            for n in &mut notes {
                n.pitch.midi = (i16::from(n.pitch.midi) + transposition) as u8;
            }
            part.notes.extend_from_slice(&notes);
            recalls.push(Recall {
                section: section.kind,
                bar,
                compressed,
                transposition,
                notes,
            });
        }
    }
    require(
        recalls
            .iter()
            .any(|r| !r.compressed && r.section != SectionKind::Break),
        "no later peak or return fits a full motif with two quarter notes of space",
    )?;
    let mut out = score.clone();
    out.tracks.push(part);
    out.validate()?;
    Ok((
        out,
        Memory {
            source: lead.name.clone(),
            source_bar,
            motif,
            recalls,
        },
    ))
}
