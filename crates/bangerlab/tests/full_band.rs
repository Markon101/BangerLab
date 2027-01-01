//! Behavior and replay contracts for opt-in band features.
#![forbid(unsafe_code)]
use bangerlab::{
    band::EnsembleStyle,
    civilization::{Civilization, PerformanceRequest},
    crosstalk::{self, BandFeatures, CrosstalkOptions},
    living_math::{MorphMode, SpectralPreset, TimbreSpectrum, WassersteinMorphVoice},
    load_json,
    music::{voices, Score},
};
use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};

struct Work(PathBuf);
impl Work {
    fn new(tag: &str) -> Self {
        let d =
            std::env::temp_dir().join(format!("bangerlab-casting-{tag}-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        Self(d)
    }
    fn run_output(&self, args: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_bangerlab"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn run(&self, args: &[&str]) {
        let o = self.run_output(args);
        assert!(
            o.status.success(),
            "{args:?} {}",
            String::from_utf8_lossy(&o.stderr)
        );
    }
    fn data(&self, file: &str) -> Value {
        load_json(&self.0.join(file)).unwrap()
    }
    fn same(&self, a: &str, b: &str) {
        assert!(
            fs::read(self.0.join(a)).unwrap() == fs::read(self.0.join(b)).unwrap(),
            "{a} != {b}"
        );
    }
}
impl Drop for Work {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn selections_are_resolved_repeatable_and_cover_the_catalog() {
    for style in [
        EnsembleStyle::VelvetBand,
        EnsembleStyle::GlassQuartet,
        EnsembleStyle::NeonBounce,
        EnsembleStyle::IronChoir,
    ] {
        assert!((0..128).any(|seed| voices::ensemble(seed) == style));
    }
    for &kind in &voices::KINDS {
        assert!((0..4096).any(|seed| voices::solo(seed) == kind));
    }
    let d = Work::new("solo");
    let kind = serde_json::to_value(voices::solo(23)).unwrap();
    for (choice, out) in [("random", "a.wav"), (kind.as_str().unwrap(), "b.wav")] {
        d.run(&[
            "synth",
            "--instrument",
            choice,
            "--seed",
            "23",
            "--duration",
            "0.2",
            "--out",
            out,
        ]);
    }
    d.same("a.wav", "b.wav");
}

#[test]
fn casting_keeps_written_music_mixer_and_specialized_voices() {
    let d = Work::new("casting");
    for method in [
        "phrase",
        "undertow",
        "afterhours",
        "colossus",
        "nca",
        "monolith",
    ] {
        let name = format!("{method}.json");
        d.run(&[
            "compose",
            "--composer",
            method,
            "--seed",
            "7319",
            "--bars",
            "24",
            "--out",
            &name,
        ]);
        let score: Score = load_json(&d.0.join(name)).unwrap();
        let mut random = score.clone();
        voices::randomize(&mut random.tracks, 17);
        random.validate().unwrap();
        let mut count = 0;
        for (x, y) in random.tracks.iter_mut().zip(&score.tracks) {
            if x.instrument.kind != y.instrument.kind {
                assert!(!y.instrument.kind.percussion() && !x.instrument.kind.percussion());
                count += 1;
                x.instrument = y.instrument;
                x.program = y.program;
            }
        }
        assert!(count >= 4);
        assert_eq!(
            serde_json::to_vec(&score).unwrap(),
            serde_json::to_vec(&random).unwrap()
        );
    }
    d.run(&[
        "compose",
        "--random-voices",
        "--seed",
        "7319",
        "--bars",
        "24",
        "--out",
        "a.json",
    ]);
    d.run(&[
        "compose",
        "--voice-seed",
        "7319",
        "--seed",
        "7319",
        "--bars",
        "24",
        "--out",
        "b.json",
    ]);
    d.same("a.json", "b.json");
    assert_ne!(d.data("a.json"), d.data("phrase.json"));
    d.run(&[
        "compose",
        "--voice-seed",
        "1",
        "--seed",
        "7319",
        "--bars",
        "24",
        "--out",
        "c.json",
    ]);
    assert_ne!(d.data("a.json"), d.data("c.json"));
}

#[test]
fn movement_is_chunk_invariant_and_depths_are_checked() {
    let make = || {
        WassersteinMorphVoice::new(
            48000,
            220.0,
            TimbreSpectrum::preset(SpectralPreset::Choir, 220.0).unwrap(),
            TimbreSpectrum::preset(SpectralPreset::Glass, 220.0).unwrap(),
            MorphMode::WassersteinTransport,
            17,
        )
        .unwrap()
    };
    let mut static_audio = vec![[0.; 2]; 8192];
    make().render_block(&mut static_audio).unwrap();
    let mut v = make();
    assert!(v.set_partial_motion(f64::NAN).is_err());
    v.set_partial_motion(0.85).unwrap();
    let mut a = static_audio.clone();
    let mut b = a.clone();
    let mut full = make();
    full.set_partial_motion(0.85).unwrap();
    full.render_block(&mut a).unwrap();
    for chunk in b.chunks_mut(137) {
        v.render_block(chunk).unwrap();
    }
    assert!(a
        .iter()
        .flatten()
        .zip(b.iter().flatten())
        .all(|(a, b)| (a - b).abs() < 1e-6));
    assert!(a
        .iter()
        .flatten()
        .zip(static_audio.iter().flatten())
        .any(|(a, b)| (a - b).abs() > 1e-3));
    // Partial motion refreshes pans immediately rather than jumping at sample 32.
    assert!(a[..32]
        .iter()
        .flatten()
        .zip(static_audio[..32].iter().flatten())
        .any(|(a, b)| (a - b).abs() > 1e-4));
    for args in [
        BandFeatures {
            conductor: -0.1,
            ..Default::default()
        },
        BandFeatures {
            partial_motion: 1.,
            ..Default::default()
        },
        BandFeatures {
            living_math: f64::NAN,
            ..Default::default()
        },
    ] {
        assert!(args.validate().is_err());
    }
}

#[test]
fn full_band_uses_resolved_voices_and_holds_slow_choices() {
    let d = Work::new("band");
    let style = serde_json::to_value(voices::ensemble(7319)).unwrap();
    for (name, ensemble, flags) in [
        ("a", "random", vec!["--full-band"]),
        (
            "b",
            style.as_str().unwrap(),
            vec![
                "--conductor",
                "0.65",
                "--preserve-contour",
                "--living-math",
                "0.75",
                "--partial-motion",
                "0.8",
            ],
        ),
    ] {
        let mut args = vec![
            "crosstalk",
            "--seed",
            "7319",
            "--bars",
            "16",
            "--rate",
            "12000",
            "--ensemble",
            ensemble,
            "--voice-seed",
            "41",
            "--no-stems",
            "--out",
            name,
        ];
        args.extend(flags);
        d.run(&args);
    }
    for f in [
        "score.json",
        "score.mid",
        "master.wav",
        "band-decisions.json",
        "voice-selection.json",
    ] {
        d.same(&format!("a/{f}"), &format!("b/{f}"));
    }
    assert_eq!(d.data("a/manifest.json")["ensemble"], style);
    let selection = d.data("a/voice-selection.json");
    assert_eq!(selection["voice_seed"], 41);
    let score = d.data("a/score.json");
    for (k, t) in selection["voices"]
        .as_array()
        .unwrap()
        .iter()
        .zip(score["tracks"].as_array().unwrap())
    {
        assert_eq!(k[0], t["name"]);
        assert_eq!(k[1], t["instrument"]["kind"]);
    }
    let report = d.data("a/band-decisions.json");
    let rows = report["decisions"].as_array().unwrap();
    assert_eq!(rows.len(), 64);
    assert!(rows[0]["previous_openness"].is_null());
    for (i, r) in rows.iter().enumerate().skip(1) {
        assert!(r["previous_openness"].is_number());
        if i % 4 != 0 {
            assert_eq!(r["density"], rows[i - 1]["density"]);
        }
        if i % 16 != 0 {
            assert_eq!(r["competition"], rows[i - 1]["competition"]);
        }
    }
    for field in ["density", "competition", "gain"] {
        assert!(rows.iter().any(|r| r[field] != rows[0][field]));
    }
    for field in ["shifted_notes", "tuned_notes", "replies"] {
        assert!(
            rows.iter().any(|r| r["math"][field].as_u64().unwrap() > 0),
            "{field}"
        );
    }
}

#[test]
fn conductor_without_observations_is_an_exact_control() {
    let d = Work::new("no-listener");
    for (label, depth) in [("off", "0"), ("on", "1")] {
        d.run(&[
            "crosstalk",
            "--seed",
            "8173",
            "--bars",
            "16",
            "--rate",
            "12000",
            "--listen-coupling",
            "0",
            "--no-stems",
            "--conductor",
            depth,
            "--out",
            label,
        ]);
    }
    d.same("off/master.wav", "on/master.wav");
    d.same("off/score.json", "on/score.json");
    assert!(!d.0.join("off/band-decisions.json").exists());
    for r in d.data("on/band-decisions.json")["decisions"]
        .as_array()
        .unwrap()
    {
        assert!(r["previous_openness"].is_null());
        assert_eq!(r["gain"], 1.0);
    }
}

#[test]
fn later_performance_recalls_prior_motifs_once_and_reuses_committed_id() {
    let d = Work::new("recall");
    d.run(&[
        "civilization",
        "create",
        "--ensemble",
        "random",
        "--dir",
        "c",
        "--rate",
        "12000",
        "--seed",
        "1729",
    ]);
    for id in ["first", "next"] {
        d.run(&[
            "civilization",
            "perform",
            "--dir",
            "c",
            "--seed",
            "8173",
            "--id",
            id,
            "--full-band",
            "--no-stems",
            "--idempotent",
        ]);
    }
    let first = d.data("c/performances/first/band-decisions.json");
    let second = d.data("c/performances/next/band-decisions.json");
    assert!(first["motifs"]
        .as_array()
        .unwrap()
        .iter()
        .all(Value::is_null));
    assert_ne!(first["memory_checkpoint"], second["memory_checkpoint"]);
    let mut seen = std::collections::HashSet::new();
    for r in second["decisions"].as_array().unwrap() {
        if let Some(id) = r["recalled_from"].as_str() {
            assert_eq!(r["theft"], true);
            assert!(seen.insert(id));
        }
    }
    assert!(!seen.is_empty());
    let history = fs::read(d.0.join("c/chronicle.jsonl")).unwrap();
    d.run(&[
        "civilization",
        "perform",
        "--dir",
        "c",
        "--seed",
        "8173",
        "--id",
        "next",
        "--full-band",
        "--no-stems",
        "--idempotent",
    ]);
    assert_eq!(history, fs::read(d.0.join("c/chronicle.jsonl")).unwrap());
}

#[test]
fn recall_from_fires_and_keeps_source_civilization_byte_identical() {
    let d = Work::new("recall-from");
    d.run(&[
        "civilization",
        "create",
        "--ensemble",
        "random",
        "--dir",
        "src",
        "--rate",
        "12000",
        "--seed",
        "1729",
    ]);
    d.run(&[
        "civilization",
        "perform",
        "--dir",
        "src",
        "--seed",
        "4409",
        "--bars",
        "16",
        "--id",
        "origin",
        "--full-band",
        "--no-stems",
    ]);

    let tracked = [
        "src/civilization.json",
        "src/chronicle.jsonl",
        "src/ember/ecology.json",
    ];
    let before: Vec<Vec<u8>> = tracked
        .iter()
        .map(|p| fs::read(d.0.join(p)).unwrap())
        .collect();

    d.run(&[
        "crosstalk",
        "--ensemble",
        "random",
        "--seed",
        "8173",
        "--bars",
        "16",
        "--rate",
        "12000",
        "--full-band",
        "--no-stems",
        "--out",
        "norecall",
    ]);
    d.run(&[
        "crosstalk",
        "--ensemble",
        "random",
        "--seed",
        "8173",
        "--bars",
        "16",
        "--rate",
        "12000",
        "--full-band",
        "--recall-from",
        "src",
        "--no-stems",
        "--out",
        "recalled",
    ]);

    for (path, orig) in tracked.iter().zip(&before) {
        assert_eq!(
            &fs::read(d.0.join(path)).unwrap(),
            orig,
            "read-only --recall-from mutated {path}"
        );
    }

    let report = d.data("recalled/band-decisions.json");
    assert!(report["memory_checkpoint"].as_str().is_some());
    assert!(report["motifs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| !m.is_null()));
    let mut seen = std::collections::HashSet::new();
    for r in report["decisions"].as_array().unwrap() {
        if let Some(id) = r["recalled_from"].as_str() {
            assert_eq!(r["theft"], true);
            assert!(seen.insert(id.to_string()));
        }
    }
    assert!(!seen.is_empty(), "expected at least one recalled motif");
    assert_ne!(
        fs::read(d.0.join("norecall/master.wav")).unwrap(),
        fs::read(d.0.join("recalled/master.wav")).unwrap()
    );
    assert_ne!(d.data("norecall/score.json"), d.data("recalled/score.json"));

    // No theft contour collapses to a single repeated interval.
    let trace = d.data("recalled/crosstalk-trace.json");
    for theft in trace["summary"]["thefts"].as_array().unwrap() {
        let ivs: std::collections::HashSet<i64> = theft["intervals"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_i64)
            .collect();
        assert!(ivs.len() >= 2, "collapsed theft intervals: {theft}");
    }
}

#[test]
fn default_opt_in_isolation_and_voice_casting_in_afterglow_and_render() {
    let d = Work::new("isolation");
    let opts = CrosstalkOptions {
        seed: 7319,
        bars: 16,
        rate: 12_000,
        ensemble: EnsembleStyle::GlassQuartet,
        write_stems: false,
        ..Default::default()
    };
    crosstalk::generate_bundle(&opts, &d.0.join("legacy")).unwrap();
    crosstalk::generate_with_band(
        &opts,
        &d.0.join("default_band"),
        &BandFeatures::default(),
        None,
    )
    .unwrap();
    for f in ["master.wav", "score.json", "crosstalk-trace.json"] {
        d.same(&format!("legacy/{f}"), &format!("default_band/{f}"));
    }
    assert!(!d.0.join("default_band/band-decisions.json").exists());
    assert!(!d.0.join("default_band/voice-selection.json").exists());

    // afterglow default vs --voice-seed
    d.run(&[
        "afterglow",
        "--seed",
        "1729",
        "--bars",
        "8",
        "--rate",
        "12000",
        "--no-stems",
        "--out",
        "afg_base",
    ]);
    assert!(!d.0.join("afg_base/voice-selection.json").exists());
    for out in ["afg_cast_a", "afg_cast_b"] {
        d.run(&[
            "afterglow",
            "--seed",
            "1729",
            "--bars",
            "8",
            "--rate",
            "12000",
            "--voice-seed",
            "17",
            "--no-stems",
            "--out",
            out,
        ]);
    }
    d.same("afg_cast_a/master.wav", "afg_cast_b/master.wav");
    d.same(
        "afg_cast_a/voice-selection.json",
        "afg_cast_b/voice-selection.json",
    );
    let sel = d.data("afg_cast_a/voice-selection.json");
    assert_eq!(sel["voice_seed"], 17);
    assert_ne!(
        d.data("afg_base/score.json"),
        d.data("afg_cast_a/score.json")
    );

    // render --voice-seed swaps pitched voices while preserving notes and timing
    d.run(&[
        "compose",
        "--composer",
        "phrase",
        "--seed",
        "1729",
        "--bars",
        "8",
        "--out",
        "score.json",
    ]);
    d.run(&[
        "render",
        "score.json",
        "--rate",
        "12000",
        "--no-stems",
        "--out",
        "ren_base",
    ]);
    d.run(&[
        "render",
        "score.json",
        "--rate",
        "12000",
        "--voice-seed",
        "17",
        "--no-stems",
        "--out",
        "ren_cast",
    ]);
    let base_score: Score = load_json(&d.0.join("ren_base/score.json")).unwrap();
    let cast_score: Score = load_json(&d.0.join("ren_cast/score.json")).unwrap();
    let mut swapped = 0usize;
    for (a, b) in base_score.tracks.iter().zip(&cast_score.tracks) {
        assert_eq!(
            serde_json::to_vec(&a.notes).unwrap(),
            serde_json::to_vec(&b.notes).unwrap()
        );
        if a.instrument.kind != b.instrument.kind {
            assert!(!a.instrument.kind.percussion() && !b.instrument.kind.percussion());
            swapped += 1;
        }
    }
    assert!(swapped >= 4);
    assert_ne!(
        fs::read(d.0.join("ren_base/master.wav")).unwrap(),
        fs::read(d.0.join("ren_cast/master.wav")).unwrap()
    );
}

#[test]
fn controller_off_and_feedback_off_isolate_controls() {
    let d = Work::new("controls");
    d.run(&[
        "crosstalk",
        "--seed",
        "7319",
        "--bars",
        "16",
        "--rate",
        "12000",
        "--no-stems",
        "--full-band",
        "--out",
        "full",
    ]);
    d.run(&[
        "crosstalk",
        "--seed",
        "7319",
        "--bars",
        "16",
        "--rate",
        "12000",
        "--no-stems",
        "--full-band",
        "--conductor",
        "0",
        "--out",
        "fixed",
    ]);
    d.run(&[
        "crosstalk",
        "--seed",
        "7319",
        "--bars",
        "16",
        "--rate",
        "12000",
        "--no-stems",
        "--full-band",
        "--listen-coupling",
        "0",
        "--out",
        "open",
    ]);

    let fixed = d.data("fixed/band-decisions.json");
    assert_eq!(fixed["features"]["conductor"], 0.0);
    let fixed_rows = fixed["decisions"].as_array().unwrap();
    assert_eq!(fixed_rows.len(), 64);
    assert!(fixed_rows[0]["previous_openness"].is_null());
    for (i, r) in fixed_rows.iter().enumerate() {
        assert_eq!(r["density"], fixed_rows[0]["density"]);
        assert_eq!(r["competition"], fixed_rows[0]["competition"]);
        assert_eq!(r["gain"], 1.0);
        if i > 0 {
            assert!(r["previous_openness"].is_number());
        }
    }
    for field in ["shifted_notes", "tuned_notes", "replies"] {
        assert!(
            fixed_rows
                .iter()
                .any(|r| r["math"][field].as_u64().unwrap() > 0),
            "fixed missing {field}"
        );
    }
    assert_ne!(
        fs::read(d.0.join("full/master.wav")).unwrap(),
        fs::read(d.0.join("fixed/master.wav")).unwrap()
    );

    let open = d.data("open/band-decisions.json");
    let open_rows = open["decisions"].as_array().unwrap();
    assert_eq!(open_rows.len(), 64);
    for r in open_rows {
        assert!(r["previous_openness"].is_null());
        assert_eq!(r["density"], open_rows[0]["density"]);
        assert_eq!(r["competition"], open_rows[0]["competition"]);
        assert_eq!(r["gain"], 1.0);
    }
    for field in ["shifted_notes", "tuned_notes", "replies"] {
        assert!(
            open_rows
                .iter()
                .any(|r| r["math"][field].as_u64().unwrap() > 0),
            "open-loop missing {field}"
        );
    }
    assert_ne!(
        fs::read(d.0.join("full/master.wav")).unwrap(),
        fs::read(d.0.join("open/master.wav")).unwrap()
    );
}

#[test]
fn full_band_with_stems_matches_raw_and_mutes_vacuum_replies() {
    let d = Work::new("stems-vacuum");
    d.run(&[
        "crosstalk",
        "--seed",
        "7319",
        "--bars",
        "24",
        "--root",
        "E2",
        "--ensemble",
        "glass-quartet",
        "--competition",
        "0.86",
        "--weirdness",
        "0.52",
        "--density",
        "0.58",
        "--rate",
        "12000",
        "--full-band",
        "--out",
        "band",
    ]);

    let manifest = d.data("band/manifest.json");
    let stem_paths: Vec<String> = manifest["stems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(stem_paths.len(), 16);

    let read_f32_wav = |rel: &str| -> Vec<f32> {
        let mut r = hound::WavReader::open(d.0.join(rel)).unwrap();
        r.samples::<f32>().map(Result::unwrap).collect()
    };
    let raw = read_f32_wav("band/raw.wav");
    let mut sum = vec![0.0_f32; raw.len()];
    for rel in &stem_paths {
        let s = read_f32_wav(&format!("band/{rel}"));
        assert_eq!(s.len(), raw.len(), "stem length mismatch for {rel}");
        for (dst, &x) in sum.iter_mut().zip(&s) {
            *dst += x;
        }
    }
    let max_err = sum
        .iter()
        .zip(&raw)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        max_err < 1e-6,
        "16-stem sum diverged from raw.wav by {max_err}"
    );

    // Verify replies ran and --preserve-contour prevented repeated-pitch collapse on Glass Quartet.
    let report = d.data("band/band-decisions.json");
    assert!(report["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["math"]["replies"].as_u64().unwrap() > 0));
    let trace = d.data("band/crosstalk-trace.json");
    for theft in trace["summary"]["thefts"].as_array().unwrap() {
        let ivs: std::collections::HashSet<i64> = theft["intervals"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_i64)
            .collect();
        assert!(ivs.len() >= 2, "collapsed theft intervals: {theft}");
    }
    // Verify Vacuum drop gain automation mutes vox-touch and spark-orbit when Vacuum occurs.
    let score: Score = load_json(&d.0.join("band/score.json")).unwrap();
    if trace["summary"]["vacuum_drops"].as_u64().unwrap() > 0 {
        for name in ["vox-touch", "spark-orbit"] {
            let tr = score.tracks.iter().find(|t| t.name == name).unwrap();
            assert!(
                tr.automation
                    .iter()
                    .any(|p| p.target == bangerlab::music::ControlTarget::Gain && p.value == 0.0),
                "{name} missing Gain=0.0 Vacuum mute automation"
            );
        }
    }
}

#[test]
fn cli_flags_recall_false_idempotent_validation_and_random_synth_json() {
    let d = Work::new("cli-edge");
    d.run(&[
        "civilization",
        "create",
        "--ensemble",
        "random",
        "--dir",
        "c",
        "--rate",
        "12000",
        "--seed",
        "1729",
    ]);
    d.run(&[
        "civilization",
        "perform",
        "--dir",
        "c",
        "--seed",
        "8173",
        "--bars",
        "16",
        "--id",
        "first",
        "--full-band",
        "--no-stems",
        "--idempotent",
    ]);
    d.run(&[
        "civilization",
        "perform",
        "--dir",
        "c",
        "--seed",
        "8173",
        "--bars",
        "16",
        "--id",
        "second_norecall",
        "--full-band",
        "--recall",
        "false",
        "--no-stems",
    ]);
    let second = d.data("c/performances/second_norecall/band-decisions.json");
    assert!(second["memory_checkpoint"].is_null());
    assert!(second["motifs"]
        .as_array()
        .unwrap()
        .iter()
        .all(Value::is_null));
    assert!(second["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["recalled_from"].is_null()));

    // perform_idempotent_with_band must reject invalid BandFeatures even on committed event_id.
    let mut civ = Civilization::open(&d.0.join("c")).unwrap();
    let req = PerformanceRequest::standard("first", 8173, 16);
    for bad in [
        BandFeatures {
            conductor: -0.1,
            ..Default::default()
        },
        BandFeatures {
            living_math: 0.0,
            partial_motion: 0.5,
            ..Default::default()
        },
    ] {
        assert!(civ
            .perform_idempotent_with_band(&d.0.join("c"), &req, &bad, false)
            .is_err());
    }

    // CLI rejects --living-math 0 --partial-motion 0.5
    let bad_out = d.run_output(&[
        "crosstalk",
        "--seed",
        "7319",
        "--bars",
        "16",
        "--rate",
        "12000",
        "--no-stems",
        "--living-math",
        "0",
        "--partial-motion",
        "0.5",
        "--out",
        "bad",
    ]);
    assert!(!bad_out.status.success());
    assert!(
        String::from_utf8_lossy(&bad_out.stderr).contains("partial motion"),
        "unexpected stderr: {}",
        String::from_utf8_lossy(&bad_out.stderr)
    );

    // CLI accepts --full-band --living-math 0 (automatically zeros partial_motion)
    d.run(&[
        "crosstalk",
        "--seed",
        "7319",
        "--bars",
        "16",
        "--rate",
        "12000",
        "--no-stems",
        "--full-band",
        "--living-math",
        "0",
        "--out",
        "nomath",
    ]);
    let nomath = d.data("nomath/band-decisions.json");
    assert_eq!(nomath["features"]["living_math"], 0.0);
    assert_eq!(nomath["features"]["partial_motion"], 0.0);
    assert_eq!(nomath["features"]["preserve_contour"], true);
    assert_eq!(nomath["features"]["conductor"], 0.65);
    assert!(nomath["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["math"].is_null()));

    // synth --instrument random emits JSON with seed + resolved instrument kind
    let synth_out = d.run_output(&[
        "synth",
        "--instrument",
        "random",
        "--seed",
        "23",
        "--duration",
        "0.1",
        "--rate",
        "12000",
        "--out",
        "rand.wav",
    ]);
    assert!(synth_out.status.success());
    let synth_json: Value = serde_json::from_slice(&synth_out.stdout).unwrap();
    assert_eq!(synth_json["seed"], 23);
    assert_eq!(
        synth_json["instrument"],
        serde_json::to_value(voices::solo(23)).unwrap()
    );
}

#[test]
fn whole_song_scatter_keeps_release_and_rejects_bar_selection() {
    let d = Work::new("whole");
    d.run(&[
        "generate",
        "--composer",
        "kinetic",
        "--seed",
        "9137",
        "--bars",
        "8",
        "--rate",
        "12000",
        "--out",
        "song",
    ]);
    let args = [
        "scatter",
        "song",
        "--tracks",
        "pilot",
        "--whole-song",
        "--arc",
        "--out",
        "wide",
    ];
    for flag in ["--bars", "--start-bar"] {
        let mut bad = args.to_vec();
        bad.extend([flag, "1"]);
        assert!(!d.run_output(&bad).status.success());
    }
    d.run(&args);
    let score: Score = load_json(&d.0.join("song/score.json")).unwrap();
    let mut raw = hound::WavReader::open(d.0.join("song/raw.wav")).unwrap();
    let mut mix = hound::WavReader::open(d.0.join("wide/mix.wav")).unwrap();
    let end = score.frame(score.total_ticks(), 12000) as u32;
    assert!(raw.duration() > end);
    assert_eq!(raw.duration(), mix.duration());
    raw.seek(end).unwrap();
    mix.seek(end).unwrap();
    assert!(raw
        .samples::<f32>()
        .zip(mix.samples::<f32>())
        .all(|(a, b)| a.unwrap() == b.unwrap()));
    assert_eq!(d.data("wide/options.json")["bars"], 8);
}

#[test]
fn independent_reply_scale_preserves_open_loop_score() {
    for gain in [f32::NAN, f32::INFINITY, -0.1, 6.01] {
        assert!(BandFeatures {
            reply_gain: Some(gain),
            ..BandFeatures::full()
        }
        .validate()
        .is_err());
    }
    assert!(BandFeatures {
        reply_gain: Some(2.),
        ..Default::default()
    }
    .validate()
    .is_err());
    let d = Work::new("scale");
    for dir in ["base", "0", "1", "4", "adaptive"] {
        let mut args = vec![
            "crosstalk",
            "--ensemble",
            "glass-quartet",
            "--full-band",
            "--seed",
            "7319",
            "--bars",
            "16",
            "--rate",
            "12000",
            "--weirdness",
            "0.28",
            "--listen-coupling",
            "0",
            "--conductor",
            "0",
            "--no-stems",
            "--out",
            dir,
        ];
        if dir == "adaptive" {
            args.extend(["--adaptive-reply", "--reply-gain", "4"]);
        } else if dir != "base" {
            args.extend(["--reply-gain", dir]);
        }
        d.run(&args);
        d.same("base/score.json", &format!("{dir}/score.json"));
    }
    d.same("base/master.wav", "1/master.wav");
    let muted = d.data("0/band-decisions.json");
    assert!(muted["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .all(|d| d["math"]["replies"] == 0));
    let adaptive = d.data("adaptive/band-decisions.json");
    let scales: Vec<_> = adaptive["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["math"]["replies"].as_u64().unwrap() > 0)
        .map(|d| d["math"]["reply_scale"].as_f64().unwrap())
        .collect();
    assert!(scales.iter().all(|v| (0.0..=4.0).contains(v)));
    assert!(scales.windows(2).any(|p| p[0] != p[1]));
    for dir in ["0", "4", "adaptive"] {
        assert!(
            fs::read(d.0.join("base/master.wav")).unwrap()
                != fs::read(d.0.join(dir).join("master.wav")).unwrap()
        );
    }
}

#[test]
fn coda_answer_changes_only_later_epochs() {
    let d = Work::new("coda");
    for dir in ["default", "answer"] {
        let mut args = vec![
            "afterglow",
            "--style",
            "prism",
            "--bars",
            "32",
            "--seed",
            "6203",
            "--rate",
            "12000",
            "--no-stems",
            "--out",
            dir,
        ];
        if dir == "answer" {
            args.push("--coda-answer");
        }
        d.run(&args);
    }
    let read = |dir: &str| -> Score { load_json(&d.0.join(dir).join("score.json")).unwrap() };
    let base = read("default");
    let answer = read("answer");
    let start = 30 * 4 * bangerlab::music::PPQ; // Prism is in 4/4.
    let prefix = |s: &Score| {
        s.tracks
            .iter()
            .map(|t| {
                t.notes
                    .iter()
                    .take_while(|n| n.tick < start)
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        serde_json::to_value(prefix(&base)).unwrap(),
        serde_json::to_value(prefix(&answer)).unwrap()
    );
    assert_eq!(base.total_ticks(), answer.total_ticks());
    let cantor = |s: &Score| {
        s.tracks
            .iter()
            .find(|t| t.name == "cantor-lead")
            .unwrap()
            .notes
            .iter()
            .filter(|n| n.tick >= start)
            .count()
    };
    assert_eq!(cantor(&base), 0);
    assert_eq!(cantor(&answer), 1);
    answer.validate().unwrap();
}
