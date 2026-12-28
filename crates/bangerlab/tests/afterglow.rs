use bangerlab::{
    afterglow::{self, AfterglowOptions, AfterglowStyle, AfterglowTrace},
    desk::DeskReport,
    dsp::Stereo,
    load_json,
    music::Score,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIR: AtomicUsize = AtomicUsize::new(1);

fn temp_dir(label: &str) -> PathBuf {
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "bangerlab-afterglow-test-{}-{}-{}",
        std::process::id(),
        id,
        label
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn read_float_wav(path: &Path) -> (u32, Vec<Stereo>) {
    let mut reader = hound::WavReader::open(path).expect("open float wav");
    let spec = reader.spec();
    assert_eq!(spec.channels, 2);
    assert_eq!(spec.bits_per_sample, 32);
    assert_eq!(spec.sample_format, hound::SampleFormat::Float);
    let mut out = Vec::with_capacity(reader.duration() as usize);
    let mut iter = reader.samples::<f32>();
    while let (Some(l), Some(r)) = (iter.next(), iter.next()) {
        out.push([l.unwrap(), r.unwrap()]);
    }
    (spec.sample_rate, out)
}

fn verify_bundle_invariants(dir: &Path, expect_stems: bool) {
    let manifest: serde_json::Value = load_json(&dir.join("manifest.json")).unwrap();
    let score: Score = load_json(&dir.join("score.json")).unwrap();
    score.validate().unwrap();
    assert!(dir.join("score.mid").exists());
    assert!(dir.join("afterglow-trace.json").exists());
    assert!(dir.join("desk-report.json").exists());

    let rate = manifest["render"]["rate"].as_u64().unwrap() as u32;
    let expected_frames = score.frame(score.total_ticks(), rate) + rate as usize * 6;
    assert_eq!(
        manifest["render"]["frames"].as_u64().unwrap() as usize,
        expected_frames
    );

    let (raw_rate, raw) = read_float_wav(&dir.join("raw.wav"));
    let (master_rate, master) = read_float_wav(&dir.join("master.wav"));
    assert_eq!(raw_rate, rate);
    assert_eq!(master_rate, rate);
    assert_eq!(raw.len(), expected_frames);
    assert_eq!(master.len(), expected_frames);

    // Master finiteness, strict < 1.0 peak bound, audible RMS, exact [0.0, 0.0] final frame
    let mut master_peak = 0.0_f32;
    let mut master_sq = 0.0_f64;
    for &[l, r] in &master {
        assert!(l.is_finite() && r.is_finite());
        assert!(l.abs() < 1.0 && r.abs() < 1.0);
        master_peak = master_peak.max(l.abs()).max(r.abs());
        master_sq += 0.5 * (f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r));
    }
    let master_rms = (master_sq / master.len() as f64).sqrt() as f32;
    assert!(master_peak > 0.05 && master_peak < 1.0, "peak={master_peak}");
    assert!(master_rms > 0.01, "rms={master_rms}");
    assert_eq!(master[expected_frames - 1], [0.0, 0.0]);
    assert_eq!(raw[expected_frames - 1], [0.0, 0.0]);

    let stem_names = manifest["stems"].as_array().unwrap();
    if expect_stems {
        assert_eq!(stem_names.len(), score.tracks.len() + 2);
        let stems: Vec<Vec<Stereo>> = stem_names
            .iter()
            .map(|s| {
                let (sr, data) = read_float_wav(&dir.join(s.as_str().unwrap()));
                assert_eq!(sr, rate);
                assert_eq!(data.len(), expected_frames);
                assert_eq!(data[expected_frames - 1], [0.0, 0.0]);
                data
            })
            .collect();

        // Bit-exact left-to-right f32 stem sum == raw.wav across endpoints + stride samples
        let stride = (expected_frames / 1024).max(1);
        for i in (0..expected_frames).step_by(stride).chain(std::iter::once(expected_frames - 1)) {
            let mut sum = [0.0_f32; 2];
            for stem in &stems {
                sum[0] += stem[i][0];
                sum[1] += stem[i][1];
            }
            assert_eq!(sum[0].to_bits(), raw[i][0].to_bits(), "L mismatch at frame {i}");
            assert_eq!(sum[1].to_bits(), raw[i][1].to_bits(), "R mismatch at frame {i}");
        }
    } else {
        assert!(stem_names.is_empty());
    }
}

fn fast_opts(style: AfterglowStyle, seed: u64, bars: u32) -> AfterglowOptions {
    AfterglowOptions {
        seed,
        bars,
        root: Some(50),
        style,
        listen_coupling: 0.90,
        weirdness: 0.50,
        sustain: 0.82,
        space: 0.78,
        desk: 0.75,
        scatter: 0.48,
        chamber: 0.45,
        binaural: true,
        rate: 12_000,
        write_stems: true,
    }
}

#[test]
fn determinism_bit_exact_bundle() {
    let dir_a = temp_dir("det-a");
    let dir_b = temp_dir("det-b");
    let opts = fast_opts(AfterglowStyle::Velvet, 1729, 8);

    let rep_a = afterglow::generate(&dir_a, &opts).unwrap();
    let rep_b = afterglow::generate(&dir_b, &opts).unwrap();
    assert_eq!(rep_a.frames, rep_b.frames);
    assert_eq!(rep_a.discoveries, rep_b.discoveries);

    for rel in [
        "score.json",
        "score.mid",
        "afterglow-trace.json",
        "desk-report.json",
        "manifest.json",
        "raw.wav",
        "master.wav",
    ] {
        let a = fs::read(dir_a.join(rel)).unwrap();
        let b = fs::read(dir_b.join(rel)).unwrap();
        assert_eq!(a, b, "determinism mismatch in {rel}");
    }
    verify_bundle_invariants(&dir_a, true);

    let _ = fs::remove_dir_all(&dir_a);
    let _ = fs::remove_dir_all(&dir_b);
}

#[test]
fn causal_sound_to_score_proof_coupled_vs_control() {
    let dir_coupled = temp_dir("causal-coupled");
    let dir_control = temp_dir("causal-control");

    let mut opts_coupled = fast_opts(AfterglowStyle::Velvet, 2026, 12);
    opts_coupled.listen_coupling = 0.90;
    let mut opts_control = opts_coupled.clone();
    opts_control.listen_coupling = 0.0;

    let rep_coupled = afterglow::generate(&dir_coupled, &opts_coupled).unwrap();
    let rep_control = afterglow::generate(&dir_control, &opts_control).unwrap();

    let trace_coupled: AfterglowTrace =
        load_json(&dir_coupled.join("afterglow-trace.json")).unwrap();
    let trace_control: AfterglowTrace =
        load_json(&dir_control.join("afterglow-trace.json")).unwrap();

    // Coupled run discovers real emergent acoustic peaks and promotes them to the Act IV hook
    assert!(
        rep_coupled.discoveries > 0 && !trace_coupled.discoveries.is_empty(),
        "expected real acoustic discoveries in coupled run"
    );
    assert_eq!(rep_control.discoveries, 0);
    assert!(trace_control.discoveries.is_empty());

    let hook_coupled = trace_coupled
        .promoted_hook
        .as_ref()
        .expect("coupled run should promote an Act IV hook");
    assert_eq!(hook_coupled.mode, "discovered_acoustic");
    assert!(hook_coupled.slice_count > 0);
    assert!(
        hook_coupled.source_end <= hook_coupled.first_dest_frame,
        "hook must be strictly causal"
    );
    assert!(trace_coupled.self_sample.causal_verified);
    assert!(trace_coupled.self_sample.total_grains > 0);

    let hook_control = trace_control
        .promoted_hook
        .as_ref()
        .expect("control run should still render matched hook control");
    assert_eq!(hook_control.mode, "seeded_motif_control");

    // Both symbolic composed notes AND synthesized audio must measurably diverge!
    let score_coupled: Score = load_json(&dir_coupled.join("score.json")).unwrap();
    let score_control: Score = load_json(&dir_control.join("score.json")).unwrap();
    let scav_coupled = score_coupled
        .tracks
        .iter()
        .find(|t| t.name == "scavenger-reply")
        .unwrap();
    let scav_control = score_control
        .tracks
        .iter()
        .find(|t| t.name == "scavenger-reply")
        .unwrap();
    assert_ne!(
        serde_json::to_value(&scav_coupled.notes).unwrap(),
        serde_json::to_value(&scav_control.notes).unwrap(),
        "scavenger notes must diverge when listening is coupled"
    );

    let (_, raw_coupled) = read_float_wav(&dir_coupled.join("raw.wav"));
    let (_, raw_control) = read_float_wav(&dir_control.join("raw.wav"));
    assert_eq!(raw_coupled.len(), raw_control.len());
    let diff_sq: f64 = raw_coupled
        .iter()
        .zip(raw_control.iter())
        .map(|(a, b)| {
            let dl = f64::from(a[0] - b[0]);
            let dr = f64::from(a[1] - b[1]);
            0.5 * (dl * dl + dr * dr)
        })
        .sum();
    let diff_rms = (diff_sq / raw_coupled.len() as f64).sqrt();
    assert!(
        diff_rms > 0.005,
        "coupled and control audio must measurably diverge (diff_rms={diff_rms})"
    );

    verify_bundle_invariants(&dir_coupled, true);
    verify_bundle_invariants(&dir_control, true);

    // Round 2 Foreground Self-Sample Verification: Act IV self-sample RMS must be >= 0.025!
    let (_, self_sample_wav) = read_float_wav(&dir_coupled.join("stems/15-self-sample.wav"));
    let act4_start_bar = trace_coupled.act_bars[3];
    let coda_bar = trace_coupled.coda_start_bar;
    let act4_start_frame = trace_coupled
        .epochs
        .iter()
        .find(|e| e.start_bar >= act4_start_bar)
        .unwrap()
        .start_frame;
    let coda_frame = trace_coupled
        .epochs
        .iter()
        .find(|e| e.start_bar >= coda_bar)
        .map_or(self_sample_wav.len(), |e| e.start_frame);
    assert!(coda_frame > act4_start_frame);
    let act4_slice = &self_sample_wav[act4_start_frame..coda_frame];
    let act4_sq: f64 = act4_slice
        .iter()
        .map(|&[l, r]| 0.5 * (f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r)))
        .sum();
    let act4_rms = (act4_sq / act4_slice.len() as f64).sqrt() as f32;
    assert!(
        act4_rms >= 0.025,
        "Act IV self-sampled central hook must be clearly foreground-audible (act4_rms={act4_rms:.4} < 0.025)"
    );

    let _ = fs::remove_dir_all(&dir_coupled);
    let _ = fs::remove_dir_all(&dir_control);
}

#[test]
fn autonomous_desk_ab_proof() {
    let dir_on = temp_dir("desk-on");
    let dir_off = temp_dir("desk-off");

    let mut opts_on = fast_opts(AfterglowStyle::Velvet, 4242, 8);
    opts_on.desk = 0.80;
    opts_on.space = 0.78;
    let mut opts_off = opts_on.clone();
    opts_off.desk = 0.0;
    opts_off.space = 0.0;

    let rep_on = afterglow::generate(&dir_on, &opts_on).unwrap();
    let rep_off = afterglow::generate(&dir_off, &opts_off).unwrap();

    let desk_on: DeskReport = load_json(&dir_on.join("desk-report.json")).unwrap();
    let desk_off: DeskReport = load_json(&dir_off.join("desk-report.json")).unwrap();

    let pad_carve_on = desk_on
        .tracks
        .iter()
        .find(|t| t.name == "loom-glass")
        .unwrap()
        .avg_carve_db;
    let pad_carve_off = desk_off
        .tracks
        .iter()
        .find(|t| t.name == "loom-glass")
        .unwrap()
        .avg_carve_db;

    assert!(
        pad_carve_on > 0.1 && rep_on.max_track_carve_db > 0.1,
        "expected active spectral carving when desk=0.8 (pad_carve={pad_carve_on})"
    );
    assert!(
        desk_on.avg_repulsion_deg > 0.05 && rep_on.avg_repulsion_deg > 0.05,
        "expected positive 3D anti-collision repulsion (repulsion={})",
        desk_on.avg_repulsion_deg
    );
    assert_eq!(pad_carve_off, 0.0);
    assert_eq!(desk_off.avg_repulsion_deg, 0.0);
    assert_eq!(rep_off.max_track_carve_db, 0.0);

    verify_bundle_invariants(&dir_on, true);
    verify_bundle_invariants(&dir_off, true);

    let _ = fs::remove_dir_all(&dir_on);
    let _ = fs::remove_dir_all(&dir_off);
}

fn assert_style_clean(style: AfterglowStyle, seed: u64, bars: u32, weirdness: f32) {
    let dir = temp_dir(&format!("style-{style:?}-{seed}"));
    let mut opts = fast_opts(style, seed, bars);
    opts.weirdness = weirdness;
    let rep = afterglow::generate(&dir, &opts).unwrap();
    assert!(rep.discoveries > 0, "style {style:?} should discover peaks");
    if style == AfterglowStyle::Drift && bars >= 16 && weirdness >= 0.45 {
        let score: Score = load_json(&dir.join("score.json")).unwrap();
        assert!(
            !score.timing.is_empty(),
            "Drift with weirdness >= 0.45 and 16 bars should insert odd-meter shift"
        );
    }
    verify_bundle_invariants(&dir, true);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn style_velvet_and_prism_clean() {
    assert_style_clean(AfterglowStyle::Velvet, 9001, 8, 0.55);
    assert_style_clean(AfterglowStyle::Prism, 9002, 8, 0.55);
}

#[test]
fn style_obsidian_clean() {
    assert_style_clean(AfterglowStyle::Obsidian, 9003, 8, 0.55);
}

#[test]
fn style_drift_odd_meter_clean() {
    assert_style_clean(AfterglowStyle::Drift, 9004, 16, 0.55);
}

#[test]
fn weirdness_sweep_and_no_stems() {
    let mut traces = Vec::new();
    let mut scores = Vec::new();
    let mut masters = Vec::new();
    for (i, w) in [0.20_f32, 0.55, 0.85].into_iter().enumerate() {
        let dir = temp_dir(&format!("weird-{i}"));
        let mut opts = fast_opts(AfterglowStyle::Velvet, 7777, 12);
        opts.weirdness = w;
        opts.write_stems = i == 0; // also test write_stems = false on i > 0!
        afterglow::generate(&dir, &opts).unwrap();
        verify_bundle_invariants(&dir, i == 0);
        let trace: AfterglowTrace = load_json(&dir.join("afterglow-trace.json")).unwrap();
        let score: Score = load_json(&dir.join("score.json")).unwrap();
        let (_, master) = read_float_wav(&dir.join("master.wav"));
        assert!(!trace.discoveries.is_empty());
        traces.push(trace);
        scores.push(score);
        masters.push(master);
        let _ = fs::remove_dir_all(&dir);
    }

    // 1. Strict microtonal spread: w=0.20 is pure equal temperament (0c), w=0.85 preserves bold microtonality
    let low_cents_sum: i32 = traces[0]
        .discoveries
        .iter()
        .map(|d| i32::from(d.adopted_cents.abs()))
        .sum();
    let high_cents_sum: i32 = traces[2]
        .discoveries
        .iter()
        .map(|d| i32::from(d.adopted_cents.abs()))
        .sum();
    assert_eq!(
        low_cents_sum, 0,
        "w=0.20 should snap to pure equal temperament (got {low_cents_sum})"
    );
    assert!(
        high_cents_sum > 40,
        "w=0.85 should preserve strong emergent microtonality (got {high_cents_sum})"
    );

    // 2. Composed symbolic note divergence between w=0.20 and w=0.85 (note_diff >= 10)
    let note_tuples = |s: &Score| -> Vec<(usize, u32, u8, i16)> {
        s.tracks
            .iter()
            .enumerate()
            .flat_map(|(ti, tr)| {
                tr.notes
                    .iter()
                    .map(move |n| (ti, n.tick, n.pitch.midi, n.pitch.cents))
            })
            .collect()
    };
    let a_notes = note_tuples(&scores[0]);
    let b_notes = note_tuples(&scores[2]);
    let shared = a_notes.len().min(b_notes.len());
    let mut note_diff = a_notes.len().abs_diff(b_notes.len());
    for i in 0..shared {
        if a_notes[i] != b_notes[i] {
            note_diff += 1;
        }
    }
    assert!(
        note_diff >= 10,
        "weirdness 0.20 vs 0.85 must produce >= 10 distinct composed notes (got {note_diff})"
    );

    // 3. Rendered audio divergence between w=0.20 and w=0.85 (rms_diff >= 0.025)
    assert_eq!(masters[0].len(), masters[2].len());
    let diff_sq: f64 = masters[0]
        .iter()
        .zip(masters[2].iter())
        .map(|(a, b)| {
            let dl = f64::from(a[0] - b[0]);
            let dr = f64::from(a[1] - b[1]);
            0.5 * (dl * dl + dr * dr)
        })
        .sum();
    let rms_diff = (diff_sq / masters[0].len() as f64).sqrt() as f32;
    assert!(
        rms_diff >= 0.025,
        "weirdness 0.20 vs 0.85 audio must diverge unmistakably (rms_diff={rms_diff:.4} < 0.025)"
    );
}

#[test]
fn invalid_options_rejected() {
    let dir = temp_dir("invalid");
    let mut bad = fast_opts(AfterglowStyle::Velvet, 1, 8);
    bad.bars = 4;
    assert!(afterglow::generate(&dir, &bad).is_err());

    bad.bars = 65;
    assert!(afterglow::generate(&dir, &bad).is_err());

    bad.bars = 16;
    bad.listen_coupling = f32::NAN;
    assert!(afterglow::generate(&dir, &bad).is_err());

    bad.listen_coupling = 0.5;
    bad.weirdness = 1.2;
    assert!(afterglow::generate(&dir, &bad).is_err());

    bad.weirdness = 0.5;
    bad.root = Some(20);
    assert!(afterglow::generate(&dir, &bad).is_err());
    let _ = fs::remove_dir_all(&dir);
}
