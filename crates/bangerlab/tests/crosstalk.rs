use bangerlab::{
    band::{EnsembleStyle, GrooveRegime},
    crosstalk::{self, CrosstalkOptions, CrosstalkTrace},
    desk::DeskOptions,
    dsp::Stereo,
    load_json,
    music::Score,
};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIR: AtomicUsize = AtomicUsize::new(1);

fn temp_dir(label: &str) -> PathBuf {
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "bangerlab-crosstalk-test-{}-{}-{}",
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
    assert!(dir.join("crosstalk-trace.json").exists());
    assert!(dir.join("desk-report.json").exists());
    assert_eq!(
        manifest["midi_same_pitch_gates_trimmed"].as_u64().unwrap(),
        0,
        "Crosstalk should commit zero overlapping same-pitch MIDI notes"
    );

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
        assert_eq!(stem_names.len(), 16, "expected 14 tracks + chamber + ghost");
        assert_eq!(stem_names[14].as_str().unwrap(), "stems/15-chamber.wav");
        assert_eq!(stem_names[15].as_str().unwrap(), "stems/16-ghost.wav");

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
        for i in (0..expected_frames)
            .step_by(stride)
            .chain(std::iter::once(expected_frames - 1))
        {
            let mut sum = [0.0_f32; 2];
            for stem in &stems {
                sum[0] += stem[i][0];
                sum[1] += stem[i][1];
            }
            assert_eq!(
                sum[0].to_bits(),
                raw[i][0].to_bits(),
                "L stem sum mismatch at frame {i}"
            );
            assert_eq!(
                sum[1].to_bits(),
                raw[i][1].to_bits(),
                "R stem sum mismatch at frame {i}"
            );
        }
    } else {
        assert!(stem_names.is_empty());
    }
}

fn fast_opts(ensemble: EnsembleStyle, seed: u64, bars: u32) -> CrosstalkOptions {
    CrosstalkOptions {
        seed,
        bars,
        root: Some(50),
        ensemble,
        competition: 0.78,
        listen_coupling: 0.92,
        weirdness: 0.50,
        density: 0.65,
        space: 0.78,
        desk: 0.76,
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
    let opts = fast_opts(EnsembleStyle::VelvetBand, 1729, 16);

    let trace_a = crosstalk::generate_bundle(&opts, &dir_a).unwrap();
    let trace_b = crosstalk::generate_bundle(&opts, &dir_b).unwrap();
    assert_eq!(trace_a.beats.len(), 64);
    assert_eq!(trace_a.summary, trace_b.summary);

    for rel in [
        "score.json",
        "score.mid",
        "crosstalk-trace.json",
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
fn beat_level_causal_audio_feedback_proof() {
    let dir_live = temp_dir("causal-live");
    let dir_ctrl = temp_dir("causal-ctrl");

    let mut opts_live = fast_opts(EnsembleStyle::VelvetBand, 2026, 24);
    opts_live.listen_coupling = 0.92;
    let mut opts_ctrl = opts_live.clone();
    opts_ctrl.listen_coupling = 0.0;

    let trace_live = crosstalk::generate_bundle(&opts_live, &dir_live).unwrap();
    let trace_ctrl = crosstalk::generate_bundle(&opts_ctrl, &dir_ctrl).unwrap();

    assert!(
        trace_live.summary.chamber_adoptions > 0,
        "live audio feedback must adopt real ModalChamber resonances (got 0)"
    );
    assert_eq!(
        trace_ctrl.summary.chamber_adoptions, 0,
        "control (listen_coupling=0.0) must never adopt chamber resonances"
    );
    assert!(
        trace_live.summary.regime_sequence != trace_ctrl.summary.regime_sequence
            || trace_live.summary.thefts != trace_ctrl.summary.thefts,
        "live audio feedback must diverge in emergent regime_sequence or thefts"
    );

    let score_live = fs::read(dir_live.join("score.json")).unwrap();
    let score_ctrl = fs::read(dir_ctrl.join("score.json")).unwrap();
    assert_ne!(
        score_live, score_ctrl,
        "live and control score.json must diverge"
    );

    let (_, master_live) = read_float_wav(&dir_live.join("master.wav"));
    let (_, master_ctrl) = read_float_wav(&dir_ctrl.join("master.wav"));
    assert_eq!(master_live.len(), master_ctrl.len());
    let diff_sq: f64 = master_live
        .iter()
        .zip(master_ctrl.iter())
        .map(|(a, b)| {
            let dl = f64::from(a[0] - b[0]);
            let dr = f64::from(a[1] - b[1]);
            0.5 * (dl * dl + dr * dr)
        })
        .sum();
    let diff_rms = (diff_sq / master_live.len() as f64).sqrt();
    assert!(
        diff_rms > 0.005,
        "live and control master.wav must measurably diverge (diff_rms={diff_rms})"
    );

    verify_bundle_invariants(&dir_live, true);
    verify_bundle_invariants(&dir_ctrl, true);

    let _ = fs::remove_dir_all(&dir_live);
    let _ = fs::remove_dir_all(&dir_ctrl);
}

#[test]
fn multi_seed_non_template_structural_diversity() {
    let seeds = [1001u64, 2002, 3003];
    let mut forms: HashSet<Vec<(u32, GrooveRegime)>> = HashSet::new();

    for seed in seeds {
        let dir = temp_dir(&format!("div-{seed}"));
        let mut opts = fast_opts(EnsembleStyle::VelvetBand, seed, 32);
        opts.write_stems = false;
        let trace = crosstalk::generate_bundle(&opts, &dir).unwrap();
        assert_eq!(trace.beats.len(), 128);
        assert!(
            trace.summary.lead_handoffs >= 2,
            "seed {seed} had only {} lead_handoffs",
            trace.summary.lead_handoffs
        );
        assert!(
            trace.summary.motif_thefts >= 3,
            "seed {seed} had only {} motif_thefts",
            trace.summary.motif_thefts
        );
        assert!(
            trace.summary.off_grid_chord_changes >= 1,
            "seed {seed} had only {} off_grid_chord_changes",
            trace.summary.off_grid_chord_changes
        );
        forms.insert(trace.summary.regime_sequence);
        verify_bundle_invariants(&dir, false);
        let _ = fs::remove_dir_all(&dir);
    }

    assert_eq!(
        forms.len(),
        3,
        "all 3 seeds must produce distinct emergent regime_sequence forms"
    );
}

#[test]
fn competition_dial_strictly_increases_handoffs_and_thefts() {
    let dir_coop = temp_dir("comp-0");
    let dir_high = temp_dir("comp-90");

    let mut opts_coop = fast_opts(EnsembleStyle::VelvetBand, 3003, 24);
    opts_coop.competition = 0.0;
    opts_coop.write_stems = false;

    let mut opts_high = opts_coop.clone();
    opts_high.competition = 0.90;

    let trace_coop = crosstalk::generate_bundle(&opts_coop, &dir_coop).unwrap();
    let trace_high = crosstalk::generate_bundle(&opts_high, &dir_high).unwrap();

    let coop_total = trace_coop.summary.lead_handoffs + trace_coop.summary.motif_thefts;
    let high_total = trace_high.summary.lead_handoffs + trace_high.summary.motif_thefts;
    assert_eq!(coop_total, 0);
    assert!(
        high_total > coop_total
            && trace_high.summary.lead_handoffs >= 2
            && trace_high.summary.motif_thefts >= 3,
        "competition=0.90 ({high_total}) must strictly exceed competition=0.0 ({coop_total})"
    );

    verify_bundle_invariants(&dir_coop, false);
    verify_bundle_invariants(&dir_high, false);

    let _ = fs::remove_dir_all(&dir_coop);
    let _ = fs::remove_dir_all(&dir_high);
}

fn assert_ensemble_clean(style: EnsembleStyle, seed: u64, bars: u32, test_desk_reload: bool) {
    let dir = temp_dir(&format!("ens-{style:?}-{seed}"));
    let opts = fast_opts(style, seed, bars);
    let trace = crosstalk::generate_bundle(&opts, &dir).unwrap();
    verify_bundle_invariants(&dir, true);

    let loaded_trace: CrosstalkTrace = load_json(&dir.join("crosstalk-trace.json")).unwrap();
    assert_eq!(loaded_trace.options.ensemble, style);
    assert_eq!(loaded_trace.beats.len(), (bars * 4) as usize);
    assert!(loaded_trace.self_sample.causal_verified);
    assert!(
        loaded_trace.self_sample.rms >= 0.015 && loaded_trace.self_sample.rms <= 0.075,
        "{style:?} ghost stem out of silky range: rms={}",
        loaded_trace.self_sample.rms
    );

    if test_desk_reload {
        let desk_out = temp_dir("desk-reload");
        let rep = bangerlab::desk::process_bundle(&dir, &desk_out, &DeskOptions::default())
            .expect("desk::process_bundle must load all 16 Crosstalk stems");
        assert_eq!(rep.tracks.len(), 16);
        assert!(rep.master_peak > 0.05 && rep.master_peak < 1.0);
        let _ = fs::remove_dir_all(&desk_out);
    }

    assert!(trace.desk.mono_sub_corr > 0.90);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ensemble_velvet_and_desk_reload() {
    assert_ensemble_clean(EnsembleStyle::VelvetBand, 4101, 24, true);
}

#[test]
fn ensemble_neon_bounce_clean() {
    assert_ensemble_clean(EnsembleStyle::NeonBounce, 4202, 24, false);
}

#[test]
fn ensemble_iron_choir_clean() {
    assert_ensemble_clean(EnsembleStyle::IronChoir, 4303, 24, false);
}

#[test]
fn ensemble_glass_quartet_and_static_bypass() {
    assert_ensemble_clean(EnsembleStyle::GlassQuartet, 4404, 24, false);

    // Verify clean static-mix bypass at desk == 0 && space == 0
    let dir_static = temp_dir("static-bypass");
    let mut opts_static = fast_opts(EnsembleStyle::VelvetBand, 5555, 16);
    opts_static.desk = 0.0;
    opts_static.space = 0.0;
    opts_static.write_stems = false;
    let trace_static = crosstalk::generate_bundle(&opts_static, &dir_static).unwrap();
    assert_eq!(trace_static.desk.avg_repulsion_deg, 0.0);
    for tr in &trace_static.desk.tracks {
        assert_eq!(tr.avg_carve_db, 0.0);
    }
    verify_bundle_invariants(&dir_static, false);
    let _ = fs::remove_dir_all(&dir_static);
}

#[test]
fn invalid_options_rejected() {
    let dir = temp_dir("invalid");
    let mut bad = fast_opts(EnsembleStyle::VelvetBand, 1, 16);
    bad.bars = 12;
    assert!(crosstalk::generate_bundle(&bad, &dir).is_err());

    bad.bars = 65;
    assert!(crosstalk::generate_bundle(&bad, &dir).is_err());

    bad.bars = 16;
    bad.root = Some(20);
    assert!(crosstalk::generate_bundle(&bad, &dir).is_err());

    bad.root = Some(50);
    bad.competition = f32::NAN;
    assert!(crosstalk::generate_bundle(&bad, &dir).is_err());

    bad.competition = 0.5;
    bad.listen_coupling = 1.2;
    assert!(crosstalk::generate_bundle(&bad, &dir).is_err());

    let _ = fs::remove_dir_all(&dir);
}
