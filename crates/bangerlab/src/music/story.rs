//! Borrowed Light, a long-form variation on the bundled Prism Relay score.
use super::{
    dialogue, ensemble, orchestration, put, reprise, tension, track, ControlPoint, ControlTarget,
    Harmony, Phrase, Score, Section, SectionKind, TimingChange, BAR, PPQ,
};
use crate::{
    dsp::{Instrument, Kind},
    Result,
};
use serde::Serialize;

#[derive(Serialize)]
pub struct Chapter {
    pub name: &'static str,
    pub bar: u32,
    pub seconds: f64,
}
#[derive(Serialize)]
pub struct Report {
    pub chapters: Vec<Chapter>,
    pub exchanges: Vec<dialogue::Exchange>,
    pub memory: reprise::Memory,
    pub arcs: Vec<tension::Arc>,
    pub gestures: Vec<orchestration::Gesture>,
    pub withheld: usize,
}

fn waltz(score: &mut Score, start: u32) {
    let mut piano = track("night-piano", Kind::ConcertGrand, 0, 0.69, -0.14, 0.12, 0.);
    let mut choir = track("night-choir", Kind::AirChoir, 52, 0.31, 0.24, 0.18, 0.);
    let chords = [
        (42, [57, 61, 64, 68], "vi9"),
        (38, [54, 57, 61, 64], "IVmaj9"),
        (47, [54, 57, 62, 66], "ii7"),
        (40, [56, 59, 62, 66], "V9"),
        (45, [56, 59, 61, 64], "Imaj9"),
        (38, [54, 57, 61, 64], "IVmaj9"),
        (47, [54, 57, 62, 66], "ii7"),
        (40, [56, 59, 62, 66], "V9"),
    ];
    // The opening leap and fall, then a progressively longer answer.
    let tune = [
        69, 81, 64, 66, 69, 74, 73, 71, 76, 83, 73, 69, 66, 74, 71, 68,
    ];
    for (i, &pitch) in tune.iter().enumerate() {
        let (root, voicing, function) = chords[i / 2];
        let at = start + i as u32 * 3 * PPQ;
        score.harmony.push(Harmony {
            tick: at,
            duration: 3 * PPQ,
            root,
            voicing,
            function: function.into(),
        });
        put(&mut piano, at, 2 * PPQ, root, 68.);
        put(&mut piano, at + PPQ / 8, PPQ * 7 / 4, pitch, 96.);
        for j in 0..if i < 8 { 2 } else { 4 } {
            put(
                &mut piano,
                at + PPQ + j * PPQ / 2,
                PPQ * 3 / 4,
                voicing[(j as usize + i) % 4],
                51. + j as f32 * 3.,
            );
        }
        if i >= 4 && i % 2 == 0 {
            for &p in &voicing[1..3] {
                put(&mut choir, at, 5 * PPQ, p, 65.);
            }
        }
    }
    score.tracks.extend([piano, choir]);
}

pub fn compose(seed: u64, full_first: bool) -> Result<(Score, Report)> {
    use SectionKind::*;
    let original: Score = serde_json::from_str(include_str!(
        "../../../../presets/composition/prism-relay.json"
    ))?;
    original.validate()?;
    let mut score = original.clone();
    score.schema = 2;
    score.seed = seed;
    score.bars = 128;
    score.sections.clear();
    score.phrases.clear();
    score.harmony.clear();
    for t in &mut score.tracks {
        t.notes.clear();
    }
    for (bar, bpm, beats) in [
        (24, 132, 4),
        (32, 96, 3),
        (48, 128, 4),
        (52, 144, 4),
        (56, 152, 4),
        (72, 116, 4),
        (80, 132, 4),
        (88, 144, 4),
        (92, 152, 4),
        (120, 112, 4),
        (126, 84, 4),
    ] {
        score.timing.push(TimingChange {
            bar,
            tempo_us: 60_000_000 / bpm,
            meter: [beats, 4],
        });
    }
    let bounds = score.bar_boundaries();
    let plan = [
        (Intro, "Signal", 0, 4),
        (Theme, "First light", 4, 8),
        (Build, "Ascent", 12, 4),
        (Peak, "Mirage", 16, 8),
        (Break, "Afterimage", 28, 8),
        (Break, "Night waltz", 0, 16),
        (Build, "Rekindle", 36, 8),
        (Peak, "Ignition", 44, 16),
        (Break, "Suspended", 28, 8),
        (Theme, "Reflection", 4, 8),
        (Build, "Gathering", 36, 8),
        (Return, "Daybreak", 16, 8),
        (Return, "Radiance", 44, 16),
        (Coda, "Homeward", 28, 4),
        (Coda, "Home", 60, 4),
    ];
    let mut bar = 0;
    let mut chapters = vec![];
    for (kind, name, source, bars) in plan {
        let at = bounds[bar as usize];
        chapters.push(Chapter {
            name,
            bar,
            seconds: score.frame(at, 48000) as f64 / 48000.,
        });
        score.sections.push(Section {
            kind,
            start_bar: bar,
            bars,
        });
        score.phrases.push(Phrase {
            start_bar: bar,
            bars,
            motif: "ribbon".into(),
            transform: name.into(),
        });
        if bar == 32 {
            waltz(&mut score, at);
        } else {
            let lo = source * BAR;
            let hi = lo + bars * BAR;
            for c in original
                .harmony
                .iter()
                .filter(|c| (lo..hi).contains(&c.tick))
            {
                let mut chord = c.clone();
                chord.tick = at + (c.tick - lo);
                score.harmony.push(chord);
            }
            for (src, dst) in original.tracks.iter().zip(&mut score.tracks) {
                for n in src.notes.iter().filter(|n| (lo..hi).contains(&n.tick)) {
                    let mut note = *n;
                    note.tick = at + (n.tick - lo);
                    note.duration = note.duration.min(hi - n.tick);
                    if bar == 80
                        && matches!(src.name.as_str(), "kick" | "clap" | "foil")
                        && n.tick < lo + 4 * BAR
                    {
                        continue;
                    }
                    if matches!(bar, 72 | 80 | 120) && src.name == "ribbon" {
                        note.pitch.midi -= 12;
                    }
                    if bar == 56 && src.name == "answer" {
                        continue;
                    }
                    if bar == 120 && src.name != "halo" {
                        continue;
                    }
                    dst.notes.push(note);
                }
            }
            if bar == 120 {
                let piano = score
                    .tracks
                    .iter_mut()
                    .find(|t| t.name == "night-piano")
                    .unwrap();
                for (i, p) in [69, 81, 64, 68].into_iter().enumerate() {
                    put(piano, at + i as u32 * BAR, 3 * PPQ, p, 84.);
                }
            }
        }
        bar += bars;
    }
    // Foreshadow the waltz in a lower register halfway through Mirage.
    let piano = score
        .tracks
        .iter_mut()
        .find(|t| t.name == "night-piano")
        .unwrap();
    for (beat, pitch) in [
        (0, 45),
        (1, 57),
        (3, 64),
        (4, 69),
        (6, 52),
        (8, 40),
        (9, 56),
        (11, 62),
        (12, 66),
        (14, 59),
    ] {
        put(piano, bounds[20] + beat * PPQ, PPQ * 3 / 2, pitch, 76.);
    }
    piano.notes.sort_by_key(|n| n.tick);
    score.validate()?;
    let (score, _) = ensemble::arrange(&score, "ribbon", "answer", 0.75)?;
    let (score, exchanges) = dialogue::compose(&score, "ribbon", "answer", 0.36)?;
    let (score, memory) = reprise::compose(
        &score,
        "ribbon",
        0,
        2,
        Instrument::preset(Kind::Formant),
        0.57,
        true,
    )?;
    let (score, arcs) =
        tension::compose(&score, Instrument::preset(Kind::FlueOrgan), 0.39, 0.75, 720)?;
    let (mut score, mut gestures) = orchestration::apply(&score, 0.75, 0.7, true)?;
    for gesture in &mut gestures {
        if gesture.arrival == bounds[16] {
            gesture.pulses = 0;
        }
    }
    let mut withheld = 0;
    for t in &mut score.tracks {
        // Save the rising bells for later arrivals.
        if t.name.starts_with("rush-") {
            t.notes
                .retain(|n| n.tick < bounds[12] || n.tick >= bounds[16]);
        }
        if !full_first
            && matches!(
                t.name.as_str(),
                "kick" | "rubber" | "clap" | "foil" | "prism-stabs"
            )
        {
            // Leave events in place so both versions keep identical noise seeds.
            let start = bounds[16];
            let end = bounds[24];
            withheld += t
                .notes
                .iter()
                .filter(|n| (start..end).contains(&n.tick))
                .count();
            t.automation
                .retain(|p| p.target != ControlTarget::Gain || !(start..end).contains(&p.tick));
            for (tick, value) in [
                (start - PPQ / 16, 1.),
                (start, 0.),
                (end, 0.),
                (end + PPQ / 4, 1.),
            ] {
                t.automation.push(ControlPoint {
                    tick,
                    target: ControlTarget::Gain,
                    value,
                });
            }
            t.automation.sort_by_key(|p| p.tick);
        }
    }
    // Equal trim on both variants leaves room for the layered returns.
    for t in &mut score.tracks {
        t.gain *= 0.92;
    }
    score.validate()?;
    Ok((
        score,
        Report {
            chapters,
            exchanges,
            memory,
            arcs,
            gestures,
            withheld,
        },
    ))
}
