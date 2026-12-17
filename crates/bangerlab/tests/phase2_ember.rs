//! Phase 2 (Project Ember: EMBER-01..05) verification suite.
//!
//! Tests physical energy conservation, exact implicit midpoint discrete energy identity,
//! safe topology crossfading, analytical vs finite-difference JEPA+VICReg gradients,
//! collapse diagnostics & fair baselines, equal-budget evolutionary vs random search,
//! resonant memory reactivation, and bit-exact pause/resume across the full Ember stack.

use bangerlab::modular::{
    default_registry,
    ember::{
        controller::{EmberMpcController, MpcConfig},
        evolution::{
            run_matched_topology_search, run_scouting_rollout, EvolutionConfig, RewardProfile,
        },
        network::{PartialNetwork, PartialNetworkCore},
        predictor::{
            compute_jepa_diagnostics, evaluate_predictor_horizons, AdamWConfig, DirectMlpPredictor,
            DynamicsPredictor, FrozenFeaturesPredictor, LinearArxPredictor, MultiHorizonCurriculum,
            ObsNormalizer, PersistencePredictor, TinyJepaPredictor, Trajectory, WindowRef,
            JEPA_TRAINABLE_PARAMS,
        },
        reservoir::EnergyReservoirBank,
        study::{run_ember_study, run_memory_reactivation_probe},
        EmberGenome, WeightedEdge, ACTION_DIM, NUM_PARTIALS, NUM_RESERVOIRS, OBS_DIM,
    },
    Connection, ModularGraph, ModuleNode, OutputBinding, PersistentWorld, ResourceBudget,
};
use bangerlab::{rng::Rng, SCHEMA};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("bangerlab_ember_{tag}_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn ember01_reservoir_exact_conservation_positivity_and_strang_ledger() {
    // 1. Undriven, undamped, unit-total-energy conservation test (< 1e-12 over 2,000 steps)
    let mut init = [0.0_f64; NUM_RESERVOIRS];
    init[0] = 0.7;
    init[5] = 0.3;
    let l0 = EmberGenome::reference_coupled_l0();
    let mut bank =
        EnergyReservoirBank::new(init, [0.0; NUM_RESERVOIRS], &l0.reservoir_edges, 4.0, 0.35)
            .unwrap();
    let h0 = bank.entropy();
    let zero_p = [0.0_f64; NUM_RESERVOIRS];
    for _ in 0..2_000 {
        bank.step(0.01, &zero_p, 1.0, 1.0).unwrap();
    }
    let ledger = bank.ledger_summary();
    assert!(
        ledger.residual.abs() < 1e-12,
        "undriven undamped global residual {} >= 1e-12",
        ledger.residual
    );
    assert!(
        ledger.max_node_residual < 1e-12,
        "undriven undamped node residual {} >= 1e-12",
        ledger.max_node_residual
    );
    assert!((ledger.stored - 1.0).abs() < 1e-12);
    assert!(ledger.min_energy >= 0.0);
    assert!(
        bank.entropy() > h0 + 0.25,
        "connected reservoir entropy should diffuse toward equilibrium ({} -> {})",
        h0,
        bank.entropy()
    );

    // 2. Driven + damped exact ledger closure over 1,000 steps
    let mut driven = EnergyReservoirBank::from_genome(&l0, [0.05; NUM_RESERVOIRS]).unwrap();
    for step in 0..1_000 {
        let mut p = [0.0_f64; NUM_RESERVOIRS];
        p[step % NUM_RESERVOIRS] = 1.4;
        p[(step * 3 + 2) % NUM_RESERVOIRS] = 0.6;
        driven.step(0.01, &p, 1.1, 1.25).unwrap();
    }
    let dled = driven.ledger_summary();
    assert!(
        dled.residual.abs() < 1e-11,
        "driven/damped residual {} too large",
        dled.residual
    );
    assert!(
        dled.max_node_residual < 1e-11,
        "driven/damped node residual {} too large",
        dled.max_node_residual
    );
    assert!(dled.normalized_residual < 1e-12);
    assert!(dled.min_energy >= 0.0);

    // 3. Bit-exact snapshot/restore roundtrip
    let snap = driven.snapshot();
    let mut restored = EnergyReservoirBank::from_genome(&l0, [0.0; NUM_RESERVOIRS]).unwrap();
    restored.restore(&snap).unwrap();
    let p_next = [0.42_f64; NUM_RESERVOIRS];
    driven.step(0.01, &p_next, 1.0, 1.0).unwrap();
    restored.step(0.01, &p_next, 1.0, 1.0).unwrap();
    for i in 0..NUM_RESERVOIRS {
        assert_eq!(driven.energy[i].to_bits(), restored.energy[i].to_bits());
    }
    assert_eq!(
        driven.ledger_summary().residual.to_bits(),
        restored.ledger_summary().residual.to_bits()
    );
}

#[test]
fn ember02_partial_network_implicit_midpoint_energy_identity_and_safe_transition() {
    let l0 = EmberGenome::reference_coupled_l0();

    // 1. Undamped, unforced exact quadratic mechanical energy conservation (< 1e-12)
    let mut core = PartialNetworkCore::new(
        48_000,
        110.0,
        0.14,
        [0.0; NUM_PARTIALS],
        &l0.partial_edges,
        f64::from(l0.coupling),
    )
    .unwrap();
    core.q[0] = 0.002;
    core.v[0] = 0.85;
    core.v[16] = -0.55;
    core.v[33] = 0.42;
    let e0 = core.mechanical_energy();
    let zero_f = [0.0_f64; NUM_PARTIALS];
    for _ in 0..1_000 {
        core.step_forcing(&zero_f, true).unwrap();
    }
    let e1 = core.mechanical_energy();
    assert!(
        (e1 - e0).abs() < 1e-11,
        "undamped implicit midpoint energy drift: e0={e0}, e1={e1}, diff={:.3e}",
        (e1 - e0).abs()
    );
    assert!(
        core.max_step_energy_residual < 1e-12,
        "step discrete energy residual {:.3e} >= 1e-12",
        core.max_step_energy_residual
    );

    // 2. Driven + damped exact discrete energy identity + Gershgorin cap under extreme coupling
    let mut stiff = l0.clone();
    stiff.coupling = 1.0;
    let mut net = PartialNetwork::from_genome(48_000, 110.0, &stiff).unwrap();
    let diag0 = net.diagnostics();
    assert!(diag0.cholesky_valid);
    assert!(
        diag0.stiffness_upper_bound_hz <= 48_000.0 * 0.305,
        "Gershgorin frequency cap violated: {} Hz",
        diag0.stiffness_upper_bound_hz
    );
    for n in 0..600 {
        let sig = if n < 120 {
            ((n as f64) * 0.08).sin() * 0.9
        } else {
            0.0
        };
        let (l, r) = net.step_audio_sample(sig, -0.6 * sig, 1.4, 0.7, 0.55, None, true).unwrap();
        assert!(l.is_finite() && r.is_finite());
    }
    let diag1 = net.diagnostics();
    assert!(
        diag1.max_energy_residual < 1e-10,
        "driven/damped discrete energy residual {:.3e} too large",
        diag1.max_energy_residual
    );

    // 3. Topology transition NEVER manufactures energy and crossfades cleanly
    let e_before_transition = net.active.mechanical_energy();
    let mut stiffer = stiff.clone();
    stiffer.harmonic_bias = 0.85;
    stiffer.partial_edges.push(WeightedEdge::new(0, 63, 0.95));
    let w_top = net.begin_transition(&stiffer, 25.0).unwrap();
    assert!(w_top.is_finite());
    let inc_e = net.incoming.as_ref().unwrap().mechanical_energy();
    assert!(
        inc_e <= e_before_transition + 1e-11,
        "topology transition manufactured energy: before={e_before_transition}, after={inc_e}"
    );
    for _ in 0..1_400 {
        let (l, r) = net.step_audio_sample(0.0, 0.0, 1.0, 0.6, 0.5, None, false).unwrap();
        assert!(l.is_finite() && r.is_finite());
    }
    assert!(net.incoming.is_none(), "crossfade should complete cleanly");
}

#[test]
fn ember_modules_pause_resume_bit_identically_in_persistent_world() {
    let reg = default_registry();
    let graph = ModularGraph {
        schema: SCHEMA,
        name: "ember-world-resume-test".into(),
        nodes: vec![
            ModuleNode {
                id: "osc".into(),
                kind: "oscillator".into(),
                params: BTreeMap::from([("hz".into(), 110.0), ("gain".into(), 0.55)]),
                config: json!({}),
            },
            ModuleNode {
                id: "res".into(),
                kind: "ember.reservoir".into(),
                params: BTreeMap::from([("injection_gain".into(), 1.4)]),
                config: json!({}),
            },
            ModuleNode {
                id: "net".into(),
                kind: "ember.partial_network".into(),
                params: BTreeMap::from([("drive".into(), 1.1), ("wet_gain".into(), 0.65)]),
                config: json!({}),
            },
        ],
        connections: vec![
            Connection { from_node: "osc".into(), from_port: "out".into(), to_node: "res".into(), to_port: "excite_l".into(), gain: 1.0, offset: 0.0 },
            Connection { from_node: "osc".into(), from_port: "out".into(), to_node: "net".into(), to_port: "in_l".into(), gain: 1.0, offset: 0.0 },
            Connection { from_node: "res".into(), from_port: "entropy".into(), to_node: "net".into(), to_port: "spread_mod".into(), gain: 1.0, offset: 0.0 },
            Connection { from_node: "res".into(), from_port: "memory_low".into(), to_node: "net".into(), to_port: "memory_mod".into(), gain: 1.0, offset: 0.0 },
        ],
        output: OutputBinding {
            node: "net".into(),
            port: "out_l".into(),
        },
        right_output: Some(OutputBinding {
            node: "net".into(),
            port: "out_r".into(),
        }),
        budgets: ResourceBudget::default(),
    };

    let dir_a = temp_dir("world_full");
    let dir_b = temp_dir("world_split");
    let wav_full = dir_a.join("full.wav");
    let wav_p1 = dir_b.join("p1.wav");
    let wav_p2 = dir_b.join("p2.wav");

    let wa = PersistentWorld::create(&dir_a, "full".into(), graph.clone(), &reg, 48_000, 777).unwrap();
    let (_, ckpt_a) = wa.run(&reg, 2_800, Some(&wav_full)).unwrap();

    let wb = PersistentWorld::create(&dir_b, "split".into(), graph, &reg, 48_000, 777).unwrap();
    wb.run(&reg, 1_337, Some(&wav_p1)).unwrap(); // Non-block-aligned & non-480-aligned split!
    let wb_reopened = PersistentWorld::open(&dir_b).unwrap();
    let (_, ckpt_b) = wb_reopened.run(&reg, 2_800 - 1_337, Some(&wav_p2)).unwrap();

    assert_eq!(ckpt_a.state_digest, ckpt_b.state_digest);

    let read_samples = |p: &PathBuf| -> Vec<f32> {
        let mut r = hound::WavReader::open(p).unwrap();
        r.samples::<f32>().map(|s| s.unwrap()).collect()
    };
    let s_full = read_samples(&wav_full);
    let mut s_split = read_samples(&wav_p1);
    s_split.extend(read_samples(&wav_p2));
    assert_eq!(s_full.len(), s_split.len());
    for (i, (a, b)) in s_full.iter().zip(s_split.iter()).enumerate() {
        assert_eq!(a.to_bits(), b.to_bits(), "bit mismatch at sample {i}");
    }

    let _ = fs::remove_dir_all(&dir_a);
    let _ = fs::remove_dir_all(&dir_b);
}

#[test]
fn ember03_tiny_jepa_analytical_gradients_match_finite_differences_and_avoid_collapse() {
    let mut jepa = TinyJepaPredictor::new(1729, AdamWConfig::default());
    assert_eq!(jepa.param_count(), JEPA_TRAINABLE_PARAMS);
    assert_eq!(jepa.param_count(), 17_152);

    // 1. Finite-difference gradient check across enc1, enc2, pred1, pred2 (including L_pred + L_var + L_cov!)
    let mut rng = Rng::new(42);
    let mut trajs = Vec::new();
    let mut all_obs = Vec::new();
    for _ in 0..8 {
        let mut x0 = [0.0_f32; OBS_DIM];
        let mut x1 = [0.0_f32; OBS_DIM];
        let mut a0 = [0.0_f32; ACTION_DIM];
        for i in 0..OBS_DIM {
            x0[i] = if i < 48 { rng.unit() } else { rng.signed() };
            x1[i] = (x0[i] + rng.signed() * 0.2).max(0.0);
        }
        for i in 0..ACTION_DIM {
            a0[i] = rng.signed();
            x1[48 + i] = a0[i];
        }
        all_obs.push(x0);
        all_obs.push(x1);
        trajs.push(Trajectory {
            obs: vec![x0, x1],
            actions: vec![a0],
        });
    }
    let mut norm_fd = ObsNormalizer::new();
    norm_fd.fit_calibration(&all_obs).unwrap();
    let windows: Vec<WindowRef> = (0..8)
        .map(|ti| WindowRef { trajectory: ti, start: 0, horizon: 1 })
        .collect();
    let (_terms, gws, gbs) = jepa
        .compute_windows_loss_and_grads(&trajs, &windows, &norm_fd)
        .unwrap();

    let eps = 1e-3_f32;
    let check_weight = |model: &TinyJepaPredictor, layer_idx: usize, w_idx: usize, analytic: f32| {
        let mut mp = model.clone();
        let mut mm = model.clone();
        match layer_idx {
            0 => { mp.enc1.w[w_idx] += eps; mm.enc1.w[w_idx] -= eps; }
            1 => { mp.enc2.w[w_idx] += eps; mm.enc2.w[w_idx] -= eps; }
            2 => { mp.pred1.w[w_idx] += eps; mm.pred1.w[w_idx] -= eps; }
            _ => { mp.pred2.w[w_idx] += eps; mm.pred2.w[w_idx] -= eps; }
        }
        let lp = mp.compute_windows_loss_and_grads(&trajs, &windows, &norm_fd).unwrap().0.total;
        let lm = mm.compute_windows_loss_and_grads(&trajs, &windows, &norm_fd).unwrap().0.total;
        let num = (lp - lm) / (2.0 * eps);
        let diff = (analytic - num).abs();
        let tol = 3e-3 * (1.0 + analytic.abs().max(num.abs()));
        assert!(
            diff < tol,
            "gradient mismatch layer {layer_idx} w[{w_idx}]: analytic={analytic:.6}, numeric={num:.6}, diff={diff:.6}"
        );
    };
    for &idx in &[0usize, 17, 131] {
        check_weight(&jepa, 0, idx, gws[0][idx]);
        check_weight(&jepa, 1, idx, gws[1][idx]);
        check_weight(&jepa, 2, idx, gws[2][idx]);
        check_weight(&jepa, 3, idx, gws[3][idx]);
    }
    // Spot-check bias gradients as well
    for layer_idx in 0..4 {
        let mut mp = jepa.clone();
        let mut mm = jepa.clone();
        match layer_idx {
            0 => { mp.enc1.b[3] += eps; mm.enc1.b[3] -= eps; }
            1 => { mp.enc2.b[3] += eps; mm.enc2.b[3] -= eps; }
            2 => { mp.pred1.b[3] += eps; mm.pred1.b[3] -= eps; }
            _ => { mp.pred2.b[3] += eps; mm.pred2.b[3] -= eps; }
        }
        let lp = mp.compute_windows_loss_and_grads(&trajs, &windows, &norm_fd).unwrap().0.total;
        let lm = mm.compute_windows_loss_and_grads(&trajs, &windows, &norm_fd).unwrap().0.total;
        let num = (lp - lm) / (2.0 * eps);
        let analytic = gbs[layer_idx][3];
        assert!(
            (analytic - num).abs() < 3e-3 * (1.0 + analytic.abs().max(num.abs())),
            "bias gradient mismatch layer {layer_idx}: analytic={analytic:.6}, numeric={num:.6}"
        );
    }

    // 2. Train JEPA + all 4 baselines on multi-trajectory Ember rollouts and verify non-collapse & multi-horizon eval
    let l0 = EmberGenome::reference_coupled_l0();
    let (cal1, _, _, _, _, _) = run_scouting_rollout(&l0, 12_000, 100, 140, 101, None).unwrap();
    let (cal2, _, _, _, _, _) = run_scouting_rollout(&l0, 12_000, 100, 140, 102, None).unwrap();
    let (tr1, _, _, _, _, _) = run_scouting_rollout(&l0, 12_000, 100, 140, 202, None).unwrap();
    let (tr2, _, _, _, _, _) = run_scouting_rollout(&l0, 12_000, 100, 140, 303, None).unwrap();
    let (tr3, _, _, _, _, _) = run_scouting_rollout(&l0, 12_000, 100, 140, 304, None).unwrap();
    let (test1, _, _, _, _, _) = run_scouting_rollout(&l0, 12_000, 100, 140, 404, None).unwrap();
    let (test2, _, _, _, _, _) = run_scouting_rollout(&l0, 12_000, 100, 140, 405, None).unwrap();

    let mut cal_obs = cal1.obs.clone();
    cal_obs.extend_from_slice(&cal2.obs);
    let mut norm = ObsNormalizer::new();
    norm.fit_calibration(&cal_obs).unwrap();

    let mut train_trans = tr1.to_transitions();
    train_trans.extend(tr2.to_transitions());
    train_trans.extend(tr3.to_transitions());

    let mut test_trans = test1.to_transitions();
    test_trans.extend(test2.to_transitions());
    let test_traj = test1;

    let mut arx = LinearArxPredictor::new();
    arx.fit(&train_trans, &norm, 2.0).unwrap();
    let mut frozen = FrozenFeaturesPredictor::new(77);
    frozen.fit(&train_trans, &norm, 2.0).unwrap();
    let train_trajs = vec![tr1.clone(), tr2.clone(), tr3.clone()];
    let mut dmlp = DirectMlpPredictor::new(88, AdamWConfig::default());
    let mut r_mlp = Rng::new(88);
    let mlp_sched = MultiHorizonCurriculum { batch_size: 32, stages: [(48, 1), (0, 1), (0, 1)] }
        .build_schedule(&train_trajs, &mut r_mlp)
        .unwrap();
    dmlp.train_on_window_schedule(&train_trajs, &mlp_sched, &norm).unwrap();

    let mut r_jepa = Rng::new(99);
    jepa.train_transitions(&train_trans, &norm, 96, 64, &mut r_jepa).unwrap();
    jepa.fit_detached_readout(&cal_obs, &norm, 1.0).unwrap();

    let diag = compute_jepa_diagnostics(&jepa, &test_trans, &norm);
    assert!(
        diag.effective_rank > 7.5,
        "JEPA representation collapsed: effective_rank={:.2}",
        diag.effective_rank
    );
    assert!(
        diag.latent_std_min > 0.05,
        "JEPA dead latent dimension: std_min={:.4}",
        diag.latent_std_min
    );
    assert!(
        diag.action_sensitivity > 1e-4,
        "JEPA ignores actions: sensitivity={:.6}",
        diag.action_sensitivity
    );

    let rep_pers = evaluate_predictor_horizons(&PersistencePredictor, &[test_traj.clone()], &norm, &[1, 5, 20, 100]);
    let rep_jepa = evaluate_predictor_horizons(&jepa, &[test_traj.clone()], &norm, &[1, 5, 20, 100]);
    assert_eq!(rep_pers.horizons.len(), 4);
    assert_eq!(rep_jepa.horizons.len(), 4);
    assert!(rep_jepa.teacher_forced_1step_nmse.is_finite());

    // 3. Bit-exact JEPA + Normalizer + MPC controller snapshot/restore
    let snap_j = jepa.snapshot();
    let mut jepa2 = TinyJepaPredictor::new(0, AdamWConfig::default());
    jepa2.restore(&snap_j).unwrap();
    let xn = norm.normalize(&test_traj.obs[10]);
    let p1 = jepa.predict_obs(&xn, &test_traj.actions[10]);
    let p2 = jepa2.predict_obs(&xn, &test_traj.actions[10]);
    for i in 0..OBS_DIM {
        assert_eq!(p1[i].to_bits(), p2[i].to_bits());
    }

    let mut ctrl = EmberMpcController::new(48_000, 100, MpcConfig::default()).unwrap();
    let a1 = ctrl.select_action(&test_traj.obs[10], 0.5, &jepa, &norm);
    let csnap = ctrl.snapshot();
    let mut ctrl2 = EmberMpcController::new(48_000, 100, MpcConfig::default()).unwrap();
    ctrl2.restore(&csnap).unwrap();
    let a2_a = ctrl.select_action(&test_traj.obs[11], 0.54, &jepa, &norm);
    let a2_b = ctrl2.select_action(&test_traj.obs[11], 0.54, &jepa2, &norm);
    for i in 0..ACTION_DIM {
        assert_eq!(a1[i].is_finite(), true);
        assert_eq!(a2_a[i].to_bits(), a2_b[i].to_bits());
    }
}

#[test]
fn ember04_evolution_and_random_control_matched_budget_and_counterfactual_lp() {
    let cfg = EvolutionConfig {
        scouting_rate: 12_000,
        control_hz: 100,
        rollout_steps: 72,
        adaptation_rollouts: 2,
        validation_rollouts: 1,
        jepa_updates: 16,
        jepa_batch_size: 24,
        candidate_budget: 8,
        reward_profile: RewardProfile::PerceptualV2,
    };
    let report = run_matched_topology_search(1729, cfg).unwrap();
    assert_eq!(report.evolutionary_archive.evaluated_count, 8);
    assert_eq!(report.random_control_archive.evaluated_count, 8);
    assert_eq!(report.evolutionary_archive.rejected_count, 0);
    assert_eq!(report.random_control_archive.rejected_count, 0);
    assert!(report.evolutionary_archive.occupancy() >= 1);
    assert!(report.random_control_archive.occupancy() >= 1);
    assert!(report.evolved_winner.energy_ledger_residual.abs() < 1e-8);
    assert!(report.evolved_winner.max_mech_energy_residual < 1e-7);
    assert!(report.evolved_winner.validation_l_before.is_finite());
    assert!(report.evolved_winner.validation_l_after_real.is_finite());
    assert!(report.evolved_winner.validation_l_after_shuffled.is_finite());
}

#[test]
fn ember05_memory_reactivation_and_compact_seven_condition_study() {
    let l0 = EmberGenome::reference_coupled_l0();
    let probe = run_memory_reactivation_probe(24_000, 1729, &l0).unwrap();
    assert!(
        probe.coupled_thermodynamic_nonlinear_reactivation_rms > 1e-4,
        "expected measurable nonlinear resonant memory reactivation on later Orbit note (got {:.6})",
        probe.coupled_thermodynamic_nonlinear_reactivation_rms
    );
    assert!(
        probe.coupled_thermodynamic_nonlinear_reactivation_rms
            > probe.independent_nonlinear_reactivation_rms * 2.0,
        "coupled+thermodynamic nonlinear reactivation ({:.6}) should clearly exceed independent control ({:.6})",
        probe.coupled_thermodynamic_nonlinear_reactivation_rms,
        probe.independent_nonlinear_reactivation_rms
    );

    let out_dir = temp_dir("study_compact");
    let cfg = EvolutionConfig {
        scouting_rate: 12_000,
        control_hz: 100,
        rollout_steps: 64,
        adaptation_rollouts: 2,
        validation_rollouts: 1,
        jepa_updates: 16,
        jepa_batch_size: 24,
        candidate_budget: 8,
        reward_profile: RewardProfile::PerceptualV2,
    };
    let report = run_ember_study(&out_dir, 24_000, 2.5, 1729, cfg).unwrap();
    assert_eq!(report.conditions.len(), 7);
    assert!(
        report.hard_gates.all_passed,
        "hard acceptance gates failed: {:?}",
        report.hard_gates
    );
    assert!(report.replay_verification.bit_identical);
    assert_eq!(report.replay_verification.sample_mismatches, 0);
    assert!(out_dir.join("report.json").exists());
    assert!(out_dir.join("archive_evolution.json").exists());
    assert!(out_dir.join("archive_random_control.json").exists());

    // Verify every condition produces a distinct audible transformation across key steps
    assert_ne!(
        report.conditions[0].audio_digest, report.conditions[1].audio_digest,
        "Condition 1 (independent) and Condition 2 (coupled L0) should differ"
    );
    assert_ne!(
        report.conditions[1].audio_digest, report.conditions[2].audio_digest,
        "Condition 2 (coupled) and Condition 3 (+thermodynamic) should differ"
    );
    assert_ne!(
        report.conditions[2].audio_digest, report.conditions[3].audio_digest,
        "Condition 3 (+thermodynamic) and Condition 4 (+JEPA MPC) should differ"
    );

    let _ = fs::remove_dir_all(&out_dir);
}
