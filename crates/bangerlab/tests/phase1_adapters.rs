//! CORE-02 hardening regressions and Phase 1 (ADP-01..ADP-05) Universal Patch Bay adapter tests.

use bangerlab::{
    modular::{
        adapters::voice::ALL_VOICE_KINDS, default_registry, self_regulating_synth,
        sympathetic_orbit, Connection, ModularGraph, ModularHarness, ModuleNode, OutputBinding,
        PersistentWorld, ResourceBudget, SympatheticCondition,
    },
    SCHEMA,
};
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("bangerlab_p1_{tag}_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn node(id: &str, kind: &str, p: &[(&str, f32)], config: Value) -> ModuleNode {
    ModuleNode {
        id: id.into(),
        kind: kind.into(),
        params: p.iter().map(|&(k, v)| (k.to_string(), v)).collect(),
        config,
    }
}

fn conn(f: &str, fp: &str, t: &str, tp: &str, gain: f32) -> Connection {
    Connection {
        from_node: f.into(),
        from_port: fp.into(),
        to_node: t.into(),
        to_port: tp.into(),
        gain,
        offset: 0.0,
    }
}

// ============================================================================
// CORE-02 REGRESSIONS (Astra's review findings)
// ============================================================================

#[test]
fn core02_future_delay_resize_does_not_disturb_preceding_feedback_history() {
    let reg = default_registry();
    let g = ModularGraph {
        schema: SCHEMA,
        name: "fb-pure-check".into(),
        nodes: vec![
            node("osc", "oscillator", &[("hz", 180.0), ("gain", 0.5)], Value::Null),
            node("sum", "add", &[("gain_a", 0.6), ("gain_b", 0.45)], Value::Null),
            node("fb", "feedback_delay", &[("delay_blocks", 2.0), ("gain", 0.85)], Value::Null),
        ],
        connections: vec![
            conn("osc", "out", "sum", "a", 1.0),
            conn("fb", "out", "sum", "b", 1.0),
            conn("sum", "out", "fb", "in", 1.0),
        ],
        output: OutputBinding { node: "sum".into(), port: "out".into() },
        right_output: None,
        budgets: ResourceBudget::default(),
    };

    let mut untouched = ModularHarness::new(&g, &reg, 48_000, 99).unwrap();
    let mut scheduled = ModularHarness::new(&g, &reg, 48_000, 99).unwrap();

    // Warm up feedback history for 1024 frames
    let mut u_warm = Vec::new();
    let mut s_warm = Vec::new();
    untouched.render_frames(1024, |c| { u_warm.extend_from_slice(c); Ok(()) }).unwrap();
    scheduled.render_frames(1024, |c| { s_warm.extend_from_slice(c); Ok(()) }).unwrap();

    // Schedule a future delay_blocks resize 10_000 frames ahead; must NOT clear current ring!
    scheduled
        .schedule_event(1024 + 10_000, "fb".into(), "delay_blocks".into(), 6.0, None)
        .unwrap();

    let mut u_next = Vec::new();
    let mut s_next = Vec::new();
    untouched.render_frames(4096, |c| { u_next.extend_from_slice(c); Ok(()) }).unwrap();
    scheduled.render_frames(4096, |c| { s_next.extend_from_slice(c); Ok(()) }).unwrap();

    for (i, (a, b)) in u_next.iter().zip(s_next.iter()).enumerate() {
        assert_eq!(a[0].to_bits(), b[0].to_bits(), "future resize corrupted history at frame {i}");
    }
}

#[test]
fn core02_out_of_order_appended_events_resume_deterministically_without_replay() {
    let reg = default_registry();
    let g = self_regulating_synth(true);

    // Reference: schedule Event 1 at 10_000, then Event 2 at 2_000 (out of chronological order!)
    let mut ref_h = ModularHarness::new(&g, &reg, 48_000, 777).unwrap();
    ref_h.schedule_event(10_000, "filter".into(), "cutoff".into(), 1800.0, None).unwrap();
    ref_h.schedule_event(2_000, "controller".into(), "target".into(), 0.36, None).unwrap();
    let mut ref_audio = Vec::new();
    ref_h.render_frames(14_000, |c| { ref_audio.extend_from_slice(c); Ok(()) }).unwrap();

    // Persistent world: append Event 1 (10_000), append Event 2 (2_000), run to 5_000,
    // reopen from disk, run remaining 9_000!
    let dir = temp_dir("ooo_events");
    let wdir = dir.join("world");
    let wav1 = dir.join("p1.wav");
    let wav2 = dir.join("p2.wav");

    PersistentWorld::create(&wdir, "ooo".into(), g, &reg, 48_000, 777).unwrap();
    let w = PersistentWorld::open(&wdir).unwrap();
    w.queue_control(&reg, "filter".into(), "cutoff".into(), 1800.0, Some(10_000), None).unwrap();
    w.queue_control(&reg, "controller".into(), "target".into(), 0.36, Some(2_000), None).unwrap();
    let (t1, ck1) = w.run(&reg, 5_000, Some(&wav1)).unwrap();
    assert_eq!(t1.events_applied_this_run, 1);
    assert_eq!(ck1.applied_event_seqs, vec![2]); // seq 2 (at frame 2_000) applied, seq 1 still pending!

    // Fresh open after checkpoint
    let w2 = PersistentWorld::open(&wdir).unwrap();
    let (t2, ck2) = w2.run(&reg, 9_000, Some(&wav2)).unwrap();
    assert_eq!(t2.events_applied_this_run, 1);
    assert_eq!(ck2.applied_event_seqs, vec![1, 2]);

    let mut resumed = Vec::new();
    for p in [&wav1, &wav2] {
        let mut r = hound::WavReader::open(p).unwrap();
        let s: Vec<f32> = r.samples::<f32>().map(|x| x.unwrap()).collect();
        for pair in s.chunks_exact(2) {
            resumed.push([pair[0], pair[1]]);
        }
    }
    assert_eq!(resumed.len(), ref_audio.len());
    for (i, (a, b)) in resumed.iter().zip(ref_audio.iter()).enumerate() {
        assert_eq!(a[0].to_bits(), b[0].to_bits(), "left mismatch at {i}");
        assert_eq!(a[1].to_bits(), b[1].to_bits(), "right mismatch at {i}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn core02_sequencer_sparse_external_clock_is_invariant_across_block_sizes() {
    let reg = default_registry();
    let g = ModularGraph {
        schema: SCHEMA,
        name: "sparse-ext-clk".into(),
        nodes: vec![
            // Sparse clock pulse: 2 Hz => 24,000 samples between rising edges!
            node("clk", "pulse", &[("hz", 2.0), ("width", 0.2), ("gain", 0.0)], Value::Null),
            node("seq", "sequencer", &[("bpm", 200.0), ("slew_ms", 5.0), ("clock_source", 0.0)], Value::Null),
            node("osc", "oscillator", &[("hz", 220.0), ("waveform", 0.0)], Value::Null),
        ],
        connections: vec![
            conn("clk", "trig", "seq", "clock", 1.0),
            conn("seq", "cv", "osc", "pitch_mod", 1.0),
        ],
        output: OutputBinding { node: "osc".into(), port: "out".into() },
        right_output: None,
        budgets: ResourceBudget::default(),
    };

    let total = 36_000usize;
    let render_with_step = |step: usize| -> Vec<u32> {
        let mut compiled = g.compile(&reg, 48_000, 123).unwrap();
        let mut out = Vec::with_capacity(total);
        let mut left = vec![0.0f32; step];
        let mut right = vec![0.0f32; step];
        let mut done = 0;
        while done < total {
            let n = step.min(total - done);
            compiled.process_block(&mut left[..n], &mut right[..n]).unwrap();
            for &x in &left[..n] {
                out.push(x.to_bits());
            }
            done += n;
        }
        out
    };

    let baseline = render_with_step(128);
    for &step in &[1usize, 17, 63, 127] {
        let variant = render_with_step(step);
        assert_eq!(variant, baseline, "sequencer output changed under block size {step}");
    }
}

#[test]
fn core02_rejects_fractional_discrete_params_corrupt_digest_and_bad_delay_ring() {
    let reg = default_registry();
    let g = self_regulating_synth(true);

    // 1. Fractional discrete param rejected
    let mut h = ModularHarness::new(&g, &reg, 48_000, 1).unwrap();
    assert!(h.schedule_event(100, "fb_rms".into(), "delay_blocks".into(), 2.5, None).is_err());

    // 2. Corrupt state_digest rejected on restore
    let mut ckpt = h.checkpoint(None).unwrap();
    ckpt.state_digest = "0000000000000000".into();
    assert!(h.restore(&g, &reg, &ckpt, vec![]).is_err());

    // 3. Malformed 1-sample causal delay ring rejected
    let mut bad_snap = h.compiled.snapshot_state();
    for ns in &mut bad_snap.nodes {
        if ns.id == "fb_rms" {
            ns.state = json!({ "cursor": 0, "ring_bits": [0] });
        }
    }
    assert!(h.compiled.restore_state(&bad_snap).is_err());

    // 4. Rate-aware DelayModule memory cost scales accurately at 192 kHz
    let d_graph = ModularGraph {
        schema: SCHEMA,
        name: "delay-mem".into(),
        nodes: vec![
            node("osc", "oscillator", &[], Value::Null),
            node("d", "delay", &[], Value::Null),
        ],
        connections: vec![conn("osc", "out", "d", "in", 1.0)],
        output: OutputBinding { node: "d".into(), port: "out".into() },
        right_output: None,
        budgets: ResourceBudget::default(),
    };
    let c48 = d_graph.compile(&reg, 48_000, 1).unwrap();
    let c192 = d_graph.compile(&reg, 192_000, 1).unwrap();
    assert!(c192.report().estimated_cost.memory_bytes > 1_100_000);
    assert!(c192.report().estimated_cost.memory_bytes > c48.report().estimated_cost.memory_bytes * 3);
}

// ============================================================================
// PHASE 1: UNIVERSAL PATCH BAY ADAPTERS (ADP-01 .. ADP-05)
// ============================================================================

#[test]
fn adp01_all_33_dsp_voices_compile_trigger_and_render_finite_audio() {
    let reg = default_registry();
    assert_eq!(ALL_VOICE_KINDS.len(), 33);
    for &(_kind, name) in &ALL_VOICE_KINDS {
        let g = ModularGraph {
            schema: SCHEMA,
            name: format!("voice-test-{name}"),
            nodes: vec![
                node("seq", "sequencer", &[("bpm", 150.0)], Value::Null),
                node(
                    "v",
                    &format!("voice.{name}"),
                    &[("base_hz", 220.0), ("gate_s", 0.25)],
                    json!({ "max_voices": 2 }),
                ),
            ],
            connections: vec![
                conn("seq", "cv", "v", "pitch_oct", 1.0),
                conn("seq", "trig", "v", "strike", 1.0),
            ],
            output: OutputBinding { node: "v".into(), port: "left".into() },
            right_output: Some(OutputBinding { node: "v".into(), port: "right".into() }),
            budgets: ResourceBudget::default(),
        };
        let mut h = ModularHarness::new(&g, &reg, 48_000, 1729).unwrap();
        let tel = h.render_frames(48_000 / 2, |_| Ok(())).unwrap();
        assert!(
            tel.peak > 0.001 && tel.peak.is_finite(),
            "voice.{name} produced silent or non-finite audio (peak={})",
            tel.peak
        );
    }
}

#[test]
fn adp02_sympathetic_orbit_pause_resume_is_bit_identical_mid_polyphony_and_fx_tails() {
    let reg = default_registry();
    let g = sympathetic_orbit(SympatheticCondition::ClosedLoopSympathetic);

    let split_a: u64 = 19_333; // non-block-aligned, mid-note + active PianoBoard + Cascade + HallReverb + Chorus + PingPong!
    let split_b: u64 = 20_667;
    let total = split_a + split_b;

    let mut ref_h = ModularHarness::new(&g, &reg, 48_000, 1729).unwrap();
    ref_h.schedule_event(split_a, "reg_bright".into(), "target".into(), 0.48, None).unwrap();
    let mut ref_audio = Vec::with_capacity(total as usize);
    ref_h.render_frames(total, |c| { ref_audio.extend_from_slice(c); Ok(()) }).unwrap();
    let ref_ckpt = ref_h.checkpoint(None).unwrap();

    let dir = temp_dir("symp_orbit_ckpt");
    let wdir = dir.join("world");
    let wav_a = dir.join("a.wav");
    let wav_b = dir.join("b.wav");

    PersistentWorld::create(&wdir, "symp-orbit".into(), g, &reg, 48_000, 1729).unwrap();
    let w1 = PersistentWorld::open(&wdir).unwrap();
    w1.run(&reg, split_a, Some(&wav_a)).unwrap();

    let w2 = PersistentWorld::open(&wdir).unwrap();
    w2.queue_control(&reg, "reg_bright".into(), "target".into(), 0.48, None, None).unwrap();
    let (_t2, res_ckpt) = w2.run(&reg, split_b, Some(&wav_b)).unwrap();

    let mut resumed = Vec::with_capacity(total as usize);
    for p in [&wav_a, &wav_b] {
        let mut r = hound::WavReader::open(p).unwrap();
        let s: Vec<f32> = r.samples::<f32>().map(|x| x.unwrap()).collect();
        for pair in s.chunks_exact(2) {
            resumed.push([pair[0], pair[1]]);
        }
    }
    assert_eq!(resumed.len(), ref_audio.len());
    for (i, (a, b)) in resumed.iter().zip(ref_audio.iter()).enumerate() {
        assert_eq!(a[0].to_bits(), b[0].to_bits(), "left bit mismatch at frame {i}");
        assert_eq!(a[1].to_bits(), b[1].to_bits(), "right bit mismatch at frame {i}");
    }
    assert_eq!(res_ckpt.state_digest, ref_ckpt.state_digest);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn adp03_frontier_adapters_render_and_resume_bit_identically() {
    let reg = default_registry();
    let g = ModularGraph {
        schema: SCHEMA,
        name: "frontier-patch".into(),
        nodes: vec![
            node("hopf", "frontier.hopf", &[("hz", 110.0), ("gain", 0.35)], Value::Null),
            node("poly", "frontier.polygon", &[("hz", 164.81), ("gain", 0.35)], Value::Null),
            node("casc", "frontier.cascade", &[("root_hz", 110.0), ("gain", 0.35)], json!({ "shells": 16 })),
            node("eq", "frontier.equation", &[("root_hz", 110.0), ("gain", 0.30)], Value::Null),
            node("pan_eq", "stereo.pan", &[("pan", -0.25)], Value::Null),
            node("mix1", "stereo.mix", &[("gain_1", 0.6), ("gain_2", 0.6), ("gain_3", 0.6), ("master", 0.7)], Value::Null),
            node("mix2", "stereo.mix", &[("gain_1", 0.8), ("gain_2", 0.5), ("master", 0.85)], Value::Null),
            node("air", "fx.air", &[("amount", 0.35)], Value::Null),
            node("drv", "fx.drive", &[("drive", 0.25)], Value::Null),
        ],
        connections: vec![
            conn("eq", "out", "pan_eq", "in", 1.0),
            conn("hopf", "x", "mix1", "in1_l", 1.0),
            conn("hopf", "y", "mix1", "in1_r", 1.0),
            conn("poly", "left", "mix1", "in2_l", 1.0),
            conn("poly", "right", "mix1", "in2_r", 1.0),
            conn("casc", "left", "mix1", "in3_l", 1.0),
            conn("casc", "right", "mix1", "in3_r", 1.0),
            conn("mix1", "out_l", "mix2", "in1_l", 1.0),
            conn("mix1", "out_r", "mix2", "in1_r", 1.0),
            conn("pan_eq", "out_l", "mix2", "in2_l", 1.0),
            conn("pan_eq", "out_r", "mix2", "in2_r", 1.0),
            conn("mix2", "out_l", "drv", "in_l", 1.0),
            conn("mix2", "out_r", "drv", "in_r", 1.0),
            conn("drv", "out_l", "air", "in_l", 1.0),
            conn("drv", "out_r", "air", "in_r", 1.0),
        ],
        output: OutputBinding { node: "air".into(), port: "out_l".into() },
        right_output: Some(OutputBinding { node: "air".into(), port: "out_r".into() }),
        budgets: ResourceBudget::default(),
    };

    let mut h_full = ModularHarness::new(&g, &reg, 48_000, 55).unwrap();
    let mut full = Vec::new();
    h_full.render_frames(8192, |c| { full.extend_from_slice(c); Ok(()) }).unwrap();

    let mut h_split = ModularHarness::new(&g, &reg, 48_000, 55).unwrap();
    let mut split = Vec::new();
    h_split.render_frames(3111, |c| { split.extend_from_slice(c); Ok(()) }).unwrap();
    let ck = h_split.checkpoint(None).unwrap();
    let mut h_res = ModularHarness::new(&g, &reg, 48_000, 55).unwrap();
    h_res.restore(&g, &reg, &ck, vec![]).unwrap();
    h_res.render_frames(8192 - 3111, |c| { split.extend_from_slice(c); Ok(()) }).unwrap();

    assert_eq!(full.len(), split.len());
    for (i, (a, b)) in full.iter().zip(split.iter()).enumerate() {
        assert_eq!(a[0].to_bits(), b[0].to_bits(), "frontier left mismatch at {i}");
        assert_eq!(a[1].to_bits(), b[1].to_bits(), "frontier right mismatch at {i}");
    }
}

#[test]
fn adp05_sympathetic_orbit_four_conditions_are_distinct_and_clean() {
    let reg = default_registry();
    let conds = [
        SympatheticCondition::DryBaseline,
        SympatheticCondition::StaticResonator,
        SympatheticCondition::OpenLoopModulation,
        SympatheticCondition::ClosedLoopSympathetic,
    ];
    let mut renders = Vec::new();
    for cond in conds {
        let g = sympathetic_orbit(cond);
        let mut h = ModularHarness::new(&g, &reg, 48_000, 1729).unwrap();
        let mut audio = Vec::new();
        let tel = h.render_frames(48_000 * 2, |c| { audio.extend_from_slice(c); Ok(()) }).unwrap();
        assert_eq!(tel.clipped_samples, 0, "clipped on {cond:?}");
        assert!(tel.rms_left > 0.03, "too quiet on {cond:?}");
        renders.push(audio);
    }
    // Closed-loop must measurably differ from dry, static, and open-loop
    let closed = &renders[3];
    for (idx, other) in renders[..3].iter().enumerate() {
        let max_diff = closed
            .iter()
            .zip(other.iter())
            .map(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()))
            .fold(0.0f32, f32::max);
        assert!(
            max_diff > 0.02,
            "closed-loop sympathetic orbit too close to condition {idx} (max_diff={max_diff})"
        );
    }
}

#[test]
fn adp06_hyper_glass_and_prism_pluck_adapters_checkpoint_bit_identically() {
    let reg = default_registry();
    for name in ["hyper_glass", "prism_pluck"] {
        let g = ModularGraph {
            schema: SCHEMA,
            name: format!("ckpt-{name}"),
            nodes: vec![
                node("seq", "sequencer", &[("bpm", 140.0)], Value::Null),
                node(
                    "v",
                    &format!("voice.{name}"),
                    &[("base_hz", 261.63), ("gate_s", 0.45)],
                    json!({ "max_voices": 4 }),
                ),
            ],
            connections: vec![
                conn("seq", "cv", "v", "pitch_oct", 1.0),
                conn("seq", "trig", "v", "strike", 1.0),
            ],
            output: OutputBinding { node: "v".into(), port: "left".into() },
            right_output: Some(OutputBinding { node: "v".into(), port: "right".into() }),
            budgets: ResourceBudget::default(),
        };

        let split = 13_333u64;
        let total = 24_000u64;
        let mut h_full = ModularHarness::new(&g, &reg, 48_000, 2026).unwrap();
        let mut full = Vec::with_capacity(total as usize);
        h_full.render_frames(total, |c| { full.extend_from_slice(c); Ok(()) }).unwrap();

        let mut h_a = ModularHarness::new(&g, &reg, 48_000, 2026).unwrap();
        let mut split_audio = Vec::with_capacity(total as usize);
        h_a.render_frames(split, |c| { split_audio.extend_from_slice(c); Ok(()) }).unwrap();
        let ckpt = h_a.checkpoint(None).unwrap();

        let mut h_b = ModularHarness::new(&g, &reg, 48_000, 2026).unwrap();
        h_b.restore(&g, &reg, &ckpt, vec![]).unwrap();
        h_b.render_frames(total - split, |c| { split_audio.extend_from_slice(c); Ok(()) }).unwrap();

        assert_eq!(full.len(), split_audio.len());
        for (i, (a, b)) in full.iter().zip(split_audio.iter()).enumerate() {
            assert_eq!(a[0].to_bits(), b[0].to_bits(), "voice.{name} left mismatch at {i}");
            assert_eq!(a[1].to_bits(), b[1].to_bits(), "voice.{name} right mismatch at {i}");
        }
    }
}
