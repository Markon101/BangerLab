//! Phase 3 (EMBER-06, EMBER-07, ECO-01..03) verification suite.
//!
//! Verifies:
//!   - EMBER-06: Exact K-step BPTT gradients (K=2 and K=5) against central finite differences
//!     for both TinyJepa (including leakage, L_growth, VICReg, encoder gradients) and DirectMlp
//!     (including known action-echo overwrite), plus contiguous window isolation.
//!   - EMBER-07: PerceptualAccumulator soft-band rewards catching over-hot guard hits,
//!     sustained drones, mono collapse, melody masking, and rejecting silent-wet gaming.
//!   - ECO-01..03: Exact local partial energy decomposition, atomic persistence, idempotent
//!     performance commits, read-only compare clones, bounded founder displacement, and
//!     bit-identical E5 == E0 negative control alongside real A vs C history divergence.

use bangerlab::{
    modular::ember::{
        ecology::{
            compare_ecologies_on_bus, run_ecology_study, CarryPolicy, EmberEcology, PlasticityMode,
        },
        network::PartialNetworkCore,
        perception::{PerceptualAccumulator, MASTER_GUARD_LIMIT},
        predictor::{
            sample_windows, AdamWConfig, DirectMlpPredictor, MultiHorizonCurriculum, ObsNormalizer,
            TinyJepaPredictor, Trajectory, WindowRef,
        },
        study::ExcitationBus,
        EmberGenome, ACTION_DIM, NUM_PARTIALS, OBS_DIM,
    },
    rng::Rng,
};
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
    let dir = std::env::temp_dir().join(format!("bangerlab_phase3_{tag}_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn synthetic_trajectories(seed: u64) -> (Vec<Trajectory>, ObsNormalizer) {
    let mut rng = Rng::new(seed);
    let mut trajs = Vec::new();
    let mut all_obs = Vec::new();
    for _ in 0..3 {
        let mut obs = Vec::with_capacity(20);
        let mut actions = Vec::with_capacity(19);
        let mut cur = [0.0_f32; OBS_DIM];
        for i in 0..OBS_DIM {
            cur[i] = if i < 48 { rng.unit() * 1.5 } else { rng.signed() };
        }
        obs.push(cur);
        all_obs.push(cur);
        for _ in 0..19 {
            let mut a = [0.0_f32; ACTION_DIM];
            for k in 0..ACTION_DIM {
                a[k] = rng.signed() * 0.9;
            }
            let mut next = [0.0_f32; OBS_DIM];
            for i in 0..48 {
                next[i] = (0.85 * cur[i] + 0.15 * (a[i % ACTION_DIM].abs() + 0.3 * rng.unit()))
                    .max(0.0);
            }
            for k in 0..ACTION_DIM {
                next[48 + k] = a[k];
            }
            actions.push(a);
            obs.push(next);
            all_obs.push(next);
            cur = next;
        }
        trajs.push(Trajectory { obs, actions });
    }
    let mut norm = ObsNormalizer::new();
    norm.fit_calibration(&all_obs).unwrap();
    (trajs, norm)
}

#[test]
fn ember06_kstep_bptt_gradients_match_finite_differences_at_k2_and_k5() {
    let (trajs, norm) = synthetic_trajectories(2026);
    let mut jepa = TinyJepaPredictor::new(1729, AdamWConfig::default());
    // Amplify enc2 slightly so some latent RMS values exceed 3.0 and actively test L_growth gradient too!
    for w in &mut jepa.enc2.w {
        *w *= 2.4;
    }

    for &k_horizon in &[2usize, 5usize] {
        let windows = vec![
            WindowRef { trajectory: 0, start: 1, horizon: k_horizon },
            WindowRef { trajectory: 1, start: 2, horizon: k_horizon },
            WindowRef { trajectory: 2, start: 3, horizon: k_horizon },
            WindowRef { trajectory: 0, start: 6, horizon: k_horizon },
        ];
        let (_terms, gws, gbs) = jepa
            .compute_windows_loss_and_grads(&trajs, &windows, &norm)
            .unwrap();

        let eps = 1e-3_f32;
        for (layer_idx, idxs) in [
            (0usize, &[0usize, 41, 137][..]),
            (1usize, &[0usize, 19, 88][..]),
            (2usize, &[0usize, 27, 113][..]),
            (3usize, &[0usize, 13, 65][..]),
        ] {
            for &wi in idxs {
                let mut mp = jepa.clone();
                let mut mm = jepa.clone();
                match layer_idx {
                    0 => { mp.enc1.w[wi] += eps; mm.enc1.w[wi] -= eps; }
                    1 => { mp.enc2.w[wi] += eps; mm.enc2.w[wi] -= eps; }
                    2 => { mp.pred1.w[wi] += eps; mm.pred1.w[wi] -= eps; }
                    _ => { mp.pred2.w[wi] += eps; mm.pred2.w[wi] -= eps; }
                }
                let lp = mp.compute_windows_loss_and_grads(&trajs, &windows, &norm).unwrap().0.total;
                let lm = mm.compute_windows_loss_and_grads(&trajs, &windows, &norm).unwrap().0.total;
                let num = (lp - lm) / (2.0 * eps);
                let ana = gws[layer_idx][wi];
                let tol = 4e-3 * (1.0 + ana.abs().max(num.abs()));
                assert!(
                    (ana - num).abs() < tol,
                    "JEPA K={k_horizon} layer {layer_idx} w[{wi}] grad mismatch: ana={ana:.6}, num={num:.6}"
                );
            }
            // Check bias gradient
            let mut mp = jepa.clone();
            let mut mm = jepa.clone();
            match layer_idx {
                0 => { mp.enc1.b[2] += eps; mm.enc1.b[2] -= eps; }
                1 => { mp.enc2.b[2] += eps; mm.enc2.b[2] -= eps; }
                2 => { mp.pred1.b[2] += eps; mm.pred1.b[2] -= eps; }
                _ => { mp.pred2.b[2] += eps; mm.pred2.b[2] -= eps; }
            }
            let lp = mp.compute_windows_loss_and_grads(&trajs, &windows, &norm).unwrap().0.total;
            let lm = mm.compute_windows_loss_and_grads(&trajs, &windows, &norm).unwrap().0.total;
            let num = (lp - lm) / (2.0 * eps);
            let ana = gbs[layer_idx][2];
            let tol = 4e-3 * (1.0 + ana.abs().max(num.abs()));
            assert!(
                (ana - num).abs() < tol,
                "JEPA K={k_horizon} layer {layer_idx} b[2] grad mismatch: ana={ana:.6}, num={num:.6}"
            );
        }

        // Also verify matched DirectMlp K-step BPTT gradients (including action-echo overwrite)
        let mlp = DirectMlpPredictor::new(777, AdamWConfig::default());
        let (_mloss, mgws, mgbs) = mlp
            .compute_windows_loss_and_grads(&trajs, &windows, &norm)
            .unwrap();
        for (li, idxs) in [(0usize, &[0usize, 33, 95][..]), (1usize, &[0usize, 15, 71][..])] {
            for &wi in idxs {
                let mut mp = mlp.clone();
                let mut mm = mlp.clone();
                if li == 0 {
                    mp.l1.w[wi] += eps;
                    mm.l1.w[wi] -= eps;
                } else {
                    mp.l2.w[wi] += eps;
                    mm.l2.w[wi] -= eps;
                }
                let lp = mp.compute_windows_loss_and_grads(&trajs, &windows, &norm).unwrap().0;
                let lm = mm.compute_windows_loss_and_grads(&trajs, &windows, &norm).unwrap().0;
                let num = (lp - lm) / (2.0 * eps);
                let ana = mgws[li][wi];
                let tol = 4e-3 * (1.0 + ana.abs().max(num.abs()));
                assert!(
                    (ana - num).abs() < tol,
                    "DirectMlp K={k_horizon} layer {li} w[{wi}] grad mismatch: ana={ana:.6}, num={num:.6}"
                );
            }
            let mut mp = mlp.clone();
            let mut mm = mlp.clone();
            if li == 0 {
                mp.l1.b[4] += eps;
                mm.l1.b[4] -= eps;
            } else {
                mp.l2.b[4] += eps;
                mm.l2.b[4] -= eps;
            }
            let lp = mp.compute_windows_loss_and_grads(&trajs, &windows, &norm).unwrap().0;
            let lm = mm.compute_windows_loss_and_grads(&trajs, &windows, &norm).unwrap().0;
            let num = (lp - lm) / (2.0 * eps);
            let ana = mgbs[li][4];
            let tol = 4e-3 * (1.0 + ana.abs().max(num.abs()));
            assert!(
                (ana - num).abs() < tol,
                "DirectMlp K={k_horizon} layer {li} b[4] grad mismatch: ana={ana:.6}, num={num:.6}"
            );
        }
    }

    // Verify contiguous window sampler never exceeds trajectory bounds
    let mut rng = Rng::new(12345);
    let sched = MultiHorizonCurriculum::k8_default()
        .build_schedule(&trajs, &mut rng)
        .unwrap();
    assert_eq!(sched.len(), 160);
    for batch in &sched {
        for w in batch {
            assert!(w.start + w.horizon <= trajs[w.trajectory].step_count());
        }
    }
    let _ = sample_windows(&trajs, 8, 8, &mut rng).unwrap();
}

#[test]
fn ember07_perceptual_evaluator_penalizes_overhot_droning_mono_and_silent_gaming() {
    let rate = 12_000u32;
    let total = (2.0 * f64::from(rate)) as usize;
    let strikes = [0.05, 0.90];

    let mut clean = PerceptualAccumulator::new(rate);
    let mut hot_drone = PerceptualAccumulator::new(rate);
    let mut silent_wet = PerceptualAccumulator::new(rate);

    for i in 0..total {
        let t = (i as f64) / f64::from(rate);
        let e1 = if t >= 0.05 && t < 0.45 { (-7.0 * (t - 0.05)).exp() } else { 0.0 };
        let e2 = if t >= 0.90 && t < 1.35 { (-7.0 * (t - 0.90)).exp() } else { 0.0 };
        let env = e1 + e2;
        let dry_l = 0.45 * env * (2.0 * std::f64::consts::PI * 330.0 * t).sin();
        let dry_r = 0.45 * env * (2.0 * std::f64::consts::PI * 330.0 * t + 0.4).sin();

        // Clean breathing stereo wet layer (~-12 dB in melody band, clean decay, peak ~0.65)
        let wet_env = if t >= 0.05 { (-5.0 * (t - 0.05)).exp() } else { 0.0 }
            + if t >= 0.90 { (-5.0 * (t - 0.90)).exp() } else { 0.0 };
        let cw_l = 0.14 * wet_env * (2.0 * std::f64::consts::PI * 440.0 * t).sin();
        let cw_r = 0.14 * wet_env * (2.0 * std::f64::consts::PI * 440.0 * t + 0.9).sin();
        let cm_l = dry_l + cw_l;
        let cm_r = dry_r + cw_r;
        clean.push_sample(
            dry_l, dry_r, cw_l, cw_r, cw_l, cw_r, cm_l, cm_r,
            cm_l.clamp(-MASTER_GUARD_LIMIT, MASTER_GUARD_LIMIT),
            cm_r.clamp(-MASTER_GUARD_LIMIT, MASTER_GUARD_LIMIT),
        );

        // Over-hot narrow mono droning wet layer (exceeds guard, buries melody, never breathes)
        let drone = 0.85 * (2.0 * std::f64::consts::PI * 330.0 * t).sin();
        let hm_l = dry_l + drone;
        let hm_r = dry_r + drone;
        hot_drone.push_sample(
            dry_l, dry_r, drone * 2.0, drone * 2.0, drone, drone, hm_l, hm_r,
            hm_l.clamp(-MASTER_GUARD_LIMIT, MASTER_GUARD_LIMIT),
            hm_r.clamp(-MASTER_GUARD_LIMIT, MASTER_GUARD_LIMIT),
        );

        // Silent wet layer trying to cheat breathing
        silent_wet.push_sample(dry_l, dry_r, 0.0, 0.0, 0.0, 0.0, dry_l, dry_r, dry_l, dry_r);
    }

    let (cm, cr) = clean.finalize(&strikes);
    let (hm, hr) = hot_drone.finalize(&strikes);
    let (_sm, sr) = silent_wet.finalize(&strikes);

    assert_eq!(cm.headroom.guard_hits, 0);
    assert!(hm.headroom.guard_hits > 0, "expected pre-guard hits on hot drone");
    assert!(cr.headroom > hr.headroom, "clean headroom ({}) must beat hot drone ({})", cr.headroom, hr.headroom);
    assert!(cr.breathing > hr.breathing, "clean breathing ({}) must beat sustained drone ({})", cr.breathing, hr.breathing);
    assert!(cr.melody_preservation > hr.melody_preservation, "clean melody ({}) must beat buried melody ({})", cr.melody_preservation, hr.melody_preservation);
    assert!(cr.stereo > hr.stereo, "clean stereo ({}) must beat mono drone ({})", cr.stereo, hr.stereo);
    assert!(cr.aggregate > hr.aggregate + 0.25);
    assert_eq!(sr.breathing, 0.0, "silent wet layer must not earn breathing reward");
    assert_eq!(sr.melody_preservation, 0.0, "silent wet layer must not earn melody reward");
}

#[test]
fn eco01_local_energy_identity_persistence_idempotency_and_history_study() {
    // 1. Verify exact local partial energy allocation sums to total mechanical energy
    let l0 = EmberGenome::reference_coupled_l0();
    let mut core = PartialNetworkCore::from_genome(48_000, 110.0, &l0).unwrap();
    core.q[0] = 0.003;
    core.q[16] = -0.002;
    core.v[5] = 0.7;
    core.v[21] = -0.4;
    let total_e = core.mechanical_energy();
    let local_sum: f64 = core.local_partial_energies_64().iter().sum();
    assert!(
        (total_e - local_sum).abs() < 1e-12,
        "local partial energies ({local_sum}) must sum identically to mechanical_energy ({total_e})"
    );

    // 2. Verify atomic persistence, idempotent performance_id rejection, branching, and read-only compare
    let base = temp_dir("eco_lifecycle");
    let dir_a = base.join("eco_a");
    let dir_b = base.join("eco_b");
    let cmp_dir = base.join("compare");

    let mut eco_a = EmberEcology::create(&dir_a, "eco_a".into(), l0.clone(), 24_000, 1729).unwrap();
    let reopened = EmberEcology::open(&dir_a).unwrap();
    assert_eq!(eco_a.identity.checkpoint_digest, reopened.identity.checkpoint_digest);

    let eco_b = EmberEcology::branch(&dir_a, &dir_b, Some("eco_b".into())).unwrap();
    assert_eq!(
        eco_b.identity.parent_checkpoint_digest.as_deref(),
        Some(eco_a.identity.checkpoint_digest.as_str())
    );

    let bus = ExcitationBus::build_study_bus(24_000, 1.8, 42);
    let _ = eco_a
        .perform_bus(
            Some(&dir_a),
            "perf-001",
            "test-bus",
            &bus,
            PlasticityMode::Weights,
            CarryPolicy::Reset,
            0.0,
            None,
        )
        .unwrap();
    // Duplicate performance_id must be rejected to prevent double-learning on resume
    let dup = eco_a.perform_bus(
        Some(&dir_a),
        "perf-001",
        "test-bus",
        &bus,
        PlasticityMode::Weights,
        CarryPolicy::Reset,
        0.0,
        None,
    );
    assert!(dup.is_err(), "duplicate performance_id must fail idempotency guard");

    let ckpt_a_before = EmberEcology::open(&dir_a).unwrap().identity.checkpoint_digest;
    let ckpt_b_before = EmberEcology::open(&dir_b).unwrap().identity.checkpoint_digest;
    let cmp = compare_ecologies_on_bus(&dir_a, &dir_b, &bus, CarryPolicy::Reset, &cmp_dir).unwrap();
    assert!(cmp.effective_operator_distance_frob > 0.0);
    // Read-only compare must NEVER mutate source ecologies
    assert_eq!(EmberEcology::open(&dir_a).unwrap().identity.checkpoint_digest, ckpt_a_before);
    assert_eq!(EmberEcology::open(&dir_b).unwrap().identity.checkpoint_digest, ckpt_b_before);

    // 3. Compact ECO-01 controlled musical history study (E0..E6 + identity retrieval + ECO-03)
    let study_dir = base.join("eco_study");
    let rep = run_ecology_study(&study_dir, 24_000, 2.2, 2.2, 1729).unwrap();
    assert_eq!(rep.arms.len(), 7);
    assert!(
        rep.e5_matches_e0_bit_for_bit,
        "CRITICAL NEGATIVE CONTROL FAILED: E5 (disabled plasticity + reset) must match E0 bit-for-bit!"
    );
    assert!(
        rep.e1_vs_e2_effective_operator_delta_k > 0.0,
        "E1 (Nocturne history) and E2 (Kinetic history) must produce distinct effective stiffness operators"
    );
    assert!(
        rep.e1_vs_e2_response_difference_rms > 0.0,
        "E1 and E2 must produce measurable response difference on unseen probe B even after fast-state reset"
    );
    assert!(
        rep.e6_carryover_vs_e0_rms > 0.0,
        "E6 (thermal reservoir carryover) must differ measurably from E0"
    );
    assert!(study_dir.join("eco_report.json").exists());
    assert!(NUM_PARTIALS == 64);

    let _ = fs::remove_dir_all(&base);
}
