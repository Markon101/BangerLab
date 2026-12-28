use bangerlab::music::{self, undertow::Undertow, ComposeOptions, Composer, SectionKind, BAR};
use serde_json::to_value;

fn options(seed: u64, bars: u32) -> ComposeOptions {
    ComposeOptions {
        seed,
        bars,
        genre: music::blend("ambient:0.73,cinematic:0.27", None).unwrap(),
        creativity: 0.67,
        root: Some(53),
    }
}

#[test]
fn held_tones_and_bar_decisions_are_replayable() {
    let generator = Undertow::default();
    let (song, trace) = generator.plan(options(7319, 28)).unwrap();
    assert_eq!(
        to_value(&song).unwrap(),
        to_value(generator.compose(options(7319, 28)).unwrap()).unwrap()
    );
    let lead = &song.tracks.iter().find(|t| t.name == "lead").unwrap().notes;
    let drums = &song.tracks.iter().find(|t| t.name == "kick").unwrap().notes;
    assert!(lead.iter().any(|n| n.duration > BAR));
    assert!(lead
        .windows(2)
        .all(|w| w[0].tick + w[0].duration <= w[1].tick));
    assert!(song.sections.iter().any(|s| s.kind == SectionKind::Peak));
    assert_eq!(trace.len(), song.bars as usize);
    for (bar, row) in trace.into_iter().enumerate() {
        let tick = bar as u32 * BAR;
        let held = lead
            .iter()
            .find(|n| n.tick < tick && n.tick + n.duration > tick);
        let kicks = drums.iter().filter(|n| n.tick / BAR == bar as u32).count();
        let decision = to_value(row).unwrap();
        assert_eq!(
            decision["held_midi"],
            to_value(held.map(|n| n.pitch.midi)).unwrap()
        );
        assert_eq!(decision["kicks"], kicks);
    }
}

#[test]
fn feedback_control_seed_and_gate_boundaries() {
    let live = Undertow::default();
    let fixed = Undertow {
        coupling: 0.,
        ..live
    };
    let a = live.compose(options(7319, 28)).unwrap();
    let b = fixed.compose(options(7319, 28)).unwrap();
    assert_eq!(a.motif, b.motif);
    assert_ne!(to_value(a.sections).unwrap(), to_value(b.sections).unwrap());
    for (i, bars) in [1, 2, 3, 7, 8, 16, 64, 256].into_iter().enumerate() {
        for sustain in [0., 1.] {
            let settings = Undertow {
                coupling: 1.,
                sustain,
            };
            let song = settings.compose(options(i as u64, bars)).unwrap();
            song.validate().unwrap();
            assert!(song
                .tracks
                .iter()
                .flat_map(|t| &t.notes)
                .all(|n| n.tick + n.duration <= bars * BAR));
        }
    }
    assert!(Undertow {
        coupling: f32::NAN,
        ..live
    }
    .compose(options(0, 16))
    .is_err());
    assert!(Undertow {
        sustain: 1.01,
        ..live
    }
    .compose(options(0, 16))
    .is_err());
}

#[test]
fn uncoupled_timing_and_withheld_automation() {
    let settings = Undertow {
        coupling: 0.,
        ..Undertow::default()
    };
    let (a, rows) = settings.plan(options(19087, 32)).unwrap();
    let mut short = settings;
    short.sustain = 0.;
    let (b, _) = short.plan(options(19087, 32)).unwrap();
    // In the control, changing lead gates cannot change drum timing.
    let kicks = |s: &music::Score| {
        s.tracks
            .iter()
            .find(|t| t.name == "kick")
            .unwrap()
            .notes
            .iter()
            .map(|n| n.tick)
            .collect::<Vec<_>>()
    };
    assert_eq!(kicks(&a), kicks(&b));
    assert!(rows
        .iter()
        .all(|r| !to_value(r).unwrap()["withheld"].as_bool().unwrap()));
    let mut found = false;
    for seed in 1..=16 {
        let (s, rows) = Undertow::default().plan(options(seed, 32)).unwrap();
        for row in rows {
            let d = to_value(row).unwrap();
            if d["withheld"] == true {
                found = true;
                let bar = d["bar"].as_u64().unwrap() as u32;
                let tick = (bar + 1) * BAR - 90;
                for track in &s.tracks {
                    if ["body", "veil", "lead", "touch", "thread", "felt"]
                        .contains(&track.name.as_str())
                    {
                        assert!(track.automation.iter().any(|p| p.tick == tick
                            && p.target == music::ControlTarget::Gain
                            && p.value == 0.));
                    }
                }
            }
        }
    }
    assert!(found);
}
