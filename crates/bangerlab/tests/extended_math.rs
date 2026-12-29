use bangerlab::frontier::extended_math::{
    fisher_rao_distance, fisher_rao_geodesic, mobius_add, persistence_h0_bars,
    persistence_h0_from_distance_matrix, poincare_distance, poincare_geodesic,
    total_persistence_h0, GrayScottRing1D, PersistenceBar, PoincarePoint, PortHamiltonianResonator,
    POINCARE_MAX_NORM,
};
use std::f64::consts::PI;

// ---------------------------------------------------------------------------
// 1. Hyperbolic Geometry (Poincaré Disk) Tests
// ---------------------------------------------------------------------------

#[test]
fn poincare_metric_axioms_mobius_isometry_and_geodesic_exactness() {
    let pts = [
        PoincarePoint::origin(),
        PoincarePoint::new(0.35, -0.22).unwrap(),
        PoincarePoint::new(-0.61, 0.44).unwrap(),
        PoincarePoint::new(0.12, 0.81).unwrap(),
        PoincarePoint::new(-0.78, -0.49).unwrap(),
    ];

    // Identity, positivity, exact symmetry, and triangle inequality over all triples.
    for &a in &pts {
        assert_eq!(poincare_distance(a, a).unwrap(), 0.0);
        // Exact closed form from origin: d(0, z) = 2 * atanh(|z|).
        let d0 = poincare_distance(PoincarePoint::origin(), a).unwrap();
        assert!((d0 - 2.0 * a.norm().atanh()).abs() < 1e-14);
        for &b in &pts {
            let dab = poincare_distance(a, b).unwrap();
            let dba = poincare_distance(b, a).unwrap();
            assert_eq!(dab, dba, "distance must be bit-for-bit symmetric");
            if a != b {
                assert!(dab > 0.0);
            }
            for &c in &pts {
                let dbc = poincare_distance(b, c).unwrap();
                let dac = poincare_distance(a, c).unwrap();
                assert!(
                    dac <= dab + dbc + 1e-12,
                    "triangle inequality violated: {dac} > {dab} + {dbc}"
                );
            }
        }
    }

    // Gyrogroup identity, left-cancellation, and exact Möbius left-translation isometry.
    let shift = PoincarePoint::new(0.53, -0.41).unwrap();
    for &u in &pts {
        let u0 = mobius_add(PoincarePoint::origin(), u).unwrap();
        let u1 = mobius_add(u, PoincarePoint::origin()).unwrap();
        assert!((u0.x() - u.x()).abs() < 1e-15 && (u0.y() - u.y()).abs() < 1e-15);
        assert!((u1.x() - u.x()).abs() < 1e-15 && (u1.y() - u.y()).abs() < 1e-15);

        let cancel = mobius_add(shift.neg(), mobius_add(shift, u).unwrap()).unwrap();
        assert!(
            (cancel.x() - u.x()).abs() < 1e-13 && (cancel.y() - u.y()).abs() < 1e-13,
            "left cancellation failed: {cancel:?} vs {u:?}"
        );

        for &v in &pts {
            let d_orig = poincare_distance(u, v).unwrap();
            let su = mobius_add(shift, u).unwrap();
            let sv = mobius_add(shift, v).unwrap();
            let d_shifted = poincare_distance(su, sv).unwrap();
            assert!(
                (d_orig - d_shifted).abs() < 1e-12 * (1.0 + d_orig),
                "Möbius left translation must be an exact isometry: {d_orig} vs {d_shifted}"
            );
        }
    }

    // Geodesic endpoints, constant hyperbolic speed, exact midpoint, and reversal symmetry.
    let a = PoincarePoint::new(-0.55, 0.37).unwrap();
    let b = PoincarePoint::new(0.68, -0.48).unwrap();
    let d_ab = poincare_distance(a, b).unwrap();
    assert_eq!(poincare_geodesic(a, b, 0.0).unwrap(), a);
    assert_eq!(poincare_geodesic(a, b, 1.0).unwrap(), b);

    for &t in &[0.1, 0.25, 0.5, 0.73, 0.9] {
        let g = poincare_geodesic(a, b, t).unwrap();
        let g_rev = poincare_geodesic(b, a, 1.0 - t).unwrap();
        assert!(g.norm() < 1.0);
        let d_ag = poincare_distance(a, g).unwrap();
        let d_gb = poincare_distance(g, b).unwrap();
        assert!(
            (d_ag - t * d_ab).abs() < 1e-12 * d_ab,
            "geodesic speed drift at t={t}: {d_ag} vs {}",
            t * d_ab
        );
        assert!(
            (d_gb - (1.0 - t) * d_ab).abs() < 1e-12 * d_ab,
            "geodesic remainder drift at t={t}: {d_gb} vs {}",
            (1.0 - t) * d_ab
        );
        assert!(
            poincare_distance(g, g_rev).unwrap() < 1e-12,
            "geodesic reversal mismatch at t={t}"
        );
    }

    // Exact midpoint verification.
    let mid = poincare_geodesic(a, b, 0.5).unwrap();
    let d_am = poincare_distance(a, mid).unwrap();
    let d_mb = poincare_distance(mid, b).unwrap();
    assert!((d_am - 0.5 * d_ab).abs() < 1e-13);
    assert!((d_mb - 0.5 * d_ab).abs() < 1e-13);

    // Near-coincident precision check (no arcosh(1+eps) precision collapse).
    let p_near_a = PoincarePoint::new(0.4, 0.3).unwrap();
    let p_near_b = PoincarePoint::new(0.4 + 1e-11, 0.3).unwrap();
    let expected_infinitesimal = 2.0 * 1e-11 / (1.0 - p_near_a.norm_sqr());
    let got_infinitesimal = poincare_distance(p_near_a, p_near_b).unwrap();
    assert!(
        (got_infinitesimal - expected_infinitesimal).abs() / expected_infinitesimal < 1e-4,
        "near-coincident accuracy lost: got {got_infinitesimal:e} vs {expected_infinitesimal:e}"
    );
}

#[test]
fn poincare_validation_and_clamping() {
    assert!(PoincarePoint::new(1.0, 0.0).is_err());
    assert!(PoincarePoint::new(0.0, -1.0).is_err());
    assert!(PoincarePoint::new(0.8, 0.8).is_err());
    assert!(PoincarePoint::new(1.0 - 1e-14, 0.0).is_err());
    assert!(PoincarePoint::new(f64::NAN, 0.0).is_err());
    assert!(PoincarePoint::new(0.0, f64::INFINITY).is_err());

    let clamped = PoincarePoint::clamped(3.0, 4.0).unwrap();
    assert!((clamped.norm() - POINCARE_MAX_NORM).abs() < 1e-12);
    assert!((clamped.x() / clamped.y() - 0.75).abs() < 1e-12);
    assert!(PoincarePoint::clamped(f64::NAN, 0.0).is_err());

    // Exact inverse cancellation even right at the boundary ceiling POINCARE_MAX_NORM.
    let near_edge = PoincarePoint::new(POINCARE_MAX_NORM, 0.0).unwrap();
    let zero = mobius_add(near_edge.neg(), near_edge).unwrap();
    assert_eq!(zero, PoincarePoint::origin());

    let a = PoincarePoint::new(0.2, 0.1).unwrap();
    let b = PoincarePoint::new(-0.3, 0.4).unwrap();
    assert!(poincare_geodesic(a, b, -0.01).is_err());
    assert!(poincare_geodesic(a, b, 1.01).is_err());
    assert!(poincare_geodesic(a, b, f64::NAN).is_err());
}

// ---------------------------------------------------------------------------
// 2. Fisher–Rao Information Geometry Tests
// ---------------------------------------------------------------------------

#[test]
fn fisher_rao_metric_axioms_closed_form_and_geodesic_convexity() {
    let p = [0.55, 0.25, 0.12, 0.05, 0.03];
    let q = [0.04, 0.11, 0.20, 0.35, 0.30];
    let r = [0.20, 0.20, 0.20, 0.20, 0.20];

    // Identity, exact symmetry, triangle inequality, and match to 2 * acos(sum sqrt(p_i q_i)).
    assert_eq!(fisher_rao_distance(&p, &p).unwrap(), 0.0);
    let dpq = fisher_rao_distance(&p, &q).unwrap();
    let dqp = fisher_rao_distance(&q, &p).unwrap();
    let dqr = fisher_rao_distance(&q, &r).unwrap();
    let dpr = fisher_rao_distance(&p, &r).unwrap();
    assert_eq!(dpq, dqp);
    assert!(dpq > 0.0 && dpq < PI);
    assert!(dpr <= dpq + dqr + 1e-12);

    let bhattacharyya: f64 = p.iter().zip(&q).map(|(&a, &b)| (a * b).sqrt()).sum();
    let direct_acos = 2.0 * bhattacharyya.clamp(-1.0, 1.0).acos();
    assert!(
        (dpq - direct_acos).abs() < 1e-13,
        "chord formula mismatch vs 2*acos(B): {dpq} vs {direct_acos}"
    );

    // Near-orthogonal distributions approach pi cleanly.
    let e0 = [1.0 - 1e-12, 1e-12];
    let e1 = [1e-12, 1.0 - 1e-12];
    let d_orth = fisher_rao_distance(&e0, &e1).unwrap();
    assert!((PI - d_orth) < 1e-5 && d_orth < PI);

    // Exact geodesic endpoints, strict positivity, unit sum, constant speed, and reversal symmetry.
    let g0 = fisher_rao_geodesic(&p, &q, 0.0).unwrap();
    let g1 = fisher_rao_geodesic(&p, &q, 1.0).unwrap();
    for (&a, &b) in g0.iter().zip(&p) {
        assert!((a - b).abs() < 1e-14);
    }
    for (&a, &b) in g1.iter().zip(&q) {
        assert!((a - b).abs() < 1e-14);
    }

    for &t in &[0.05, 0.25, 0.5, 0.77, 0.95] {
        let gt = fisher_rao_geodesic(&p, &q, t).unwrap();
        let gt_rev = fisher_rao_geodesic(&q, &p, 1.0 - t).unwrap();
        assert_eq!(gt.len(), p.len());
        assert!(gt.iter().all(|&x| x.is_finite() && x > 0.0));
        let sum: f64 = gt.iter().sum();
        assert!((sum - 1.0).abs() < 1e-14, "simplex sum drifted: {sum}");

        let d_pg = fisher_rao_distance(&p, &gt).unwrap();
        let d_gq = fisher_rao_distance(&gt, &q).unwrap();
        assert!(
            (d_pg - t * dpq).abs() < 1e-13,
            "Fisher-Rao geodesic speed error at t={t}: {d_pg} vs {}",
            t * dpq
        );
        assert!(
            (d_gq - (1.0 - t) * dpq).abs() < 1e-13,
            "Fisher-Rao remainder error at t={t}: {d_gq} vs {}",
            (1.0 - t) * dpq
        );
        for (&a, &b) in gt.iter().zip(&gt_rev) {
            assert!((a - b).abs() < 1e-14);
        }
    }

    // Small-angle geodesic branch (theta < 1e-8) remains exact and smooth.
    let p_close = [0.5, 0.5];
    let q_close = [0.5 + 1e-10, 0.5 - 1e-10];
    let d_close = fisher_rao_distance(&p_close, &q_close).unwrap();
    let mid_close = fisher_rao_geodesic(&p_close, &q_close, 0.5).unwrap();
    let d_half = fisher_rao_distance(&p_close, &mid_close).unwrap();
    assert!((d_half - 0.5 * d_close).abs() <= 1e-14);
}

#[test]
fn fisher_rao_validation_rejects_bad_simplices() {
    assert!(fisher_rao_distance(&[], &[]).is_err());
    assert!(fisher_rao_distance(&[0.5, 0.5], &[1.0]).is_err());
    assert!(fisher_rao_distance(&[0.0, 1.0], &[0.5, 0.5]).is_err());
    assert!(fisher_rao_distance(&[-0.1, 1.1], &[0.5, 0.5]).is_err());
    assert!(fisher_rao_distance(&[0.4, 0.4], &[0.5, 0.5]).is_err());
    assert!(fisher_rao_distance(&[f64::NAN, 0.5], &[0.5, 0.5]).is_err());
    assert!(fisher_rao_geodesic(&[0.5, 0.5], &[0.2, 0.8], -0.1).is_err());
    assert!(fisher_rao_geodesic(&[0.5, 0.5], &[0.2, 0.8], 1.1).is_err());
    assert!(fisher_rao_geodesic(&[0.5, 0.5], &[0.2, 0.8], f64::NAN).is_err());
}

// ---------------------------------------------------------------------------
// 3. Port-Hamiltonian Nonlinear Duffing Resonator Tests
// ---------------------------------------------------------------------------

#[test]
fn port_hamiltonian_inviscid_conservation_under_strong_cubic_nonlinearity() {
    // Undamped, unforced strongly nonlinear Duffing oscillator (k_cubic >> k_linear).
    let mut res = PortHamiltonianResonator::new(1.25, 18.0, 240.0, 0.0).unwrap();
    res.set_state(1.35, -2.4).unwrap();
    let h0 = res.energy();
    assert!(h0 > 50.0);

    let mut max_step_rel = 0.0f64;
    let mut max_cum_rel = 0.0f64;
    // Deliberately stress with both coarse (0.01s) and audio-rate (1/48000s) steps.
    for &dt in &[0.01, 1.0 / 48_000.0] {
        res.set_state(1.35, -2.4).unwrap();
        let steps = if dt > 1e-3 { 2_000 } else { 4_800 };
        for _ in 0..steps {
            let out = res.step(dt, 0.0).unwrap();
            assert_eq!(out.work_in, 0.0);
            assert_eq!(out.work_dissipated, 0.0);
            max_step_rel = max_step_rel.max(out.energy_residual.abs() / h0);
            max_cum_rel = max_cum_rel.max((out.energy - h0).abs() / h0);
        }
    }
    assert!(
        max_step_rel < 1e-13,
        "inviscid per-step relative energy residual too large: {max_step_rel:e}"
    );
    assert!(
        max_cum_rel < 1e-11,
        "inviscid cumulative relative energy drift too large: {max_cum_rel:e}"
    );
}

#[test]
fn port_hamiltonian_driven_dissipative_exact_power_balance_and_passivity() {
    let mut res = PortHamiltonianResonator::new(0.8, 42.0, 180.0, 0.35).unwrap();
    res.set_state(0.75, 1.1).unwrap();
    let h0 = res.energy();

    // 1. Driven + damped trajectory: H(t+dt) - H(t) == W_in - W_dissipated to < 1e-11.
    let dt = 0.0025;
    let mut max_step_rel = 0.0f64;
    let mut abs_work_scale = h0;
    for k in 0..2_000 {
        let t = k as f64 * dt;
        let force = 12.0 * (2.0 * PI * 3.7 * t).sin() + 4.5 * (2.0 * PI * 11.3 * t).cos();
        let prev_e = res.energy();
        let step = res.step(dt, force).unwrap();
        assert!(step.work_dissipated >= 0.0);
        assert!(step.energy >= 0.0);
        let local_scale = prev_e
            .max(step.energy)
            .max(step.work_in.abs())
            .max(step.work_dissipated)
            .max(1.0);
        max_step_rel = max_step_rel.max(step.energy_residual.abs() / local_scale);
        abs_work_scale += step.work_in.abs() + step.work_dissipated;
    }
    let cum_residual =
        ((res.energy() - h0) - (res.total_work_in() - res.total_work_dissipated())).abs();
    let cum_rel = cum_residual / abs_work_scale;
    assert!(
        max_step_rel < 1e-12,
        "driven per-step power balance relative error too large: {max_step_rel:e}"
    );
    assert!(
        cum_rel < 1e-11,
        "driven cumulative power balance relative error too large: {cum_rel:e}"
    );

    // 2. Free passive ringdown (u = 0, r > 0): strictly monotonic non-increasing energy.
    let mut prev_energy = res.energy();
    assert!(prev_energy > 0.0);
    for _ in 0..4_000 {
        let step = res.step(dt, 0.0).unwrap();
        assert!(
            step.energy <= prev_energy + 1e-14 * prev_energy.max(1.0),
            "passivity violated during free decay: {} > {}",
            step.energy,
            prev_energy
        );
        prev_energy = step.energy;
    }
    assert!(
        res.energy() < 0.05 * h0.max(1.0),
        "expected damped resonator to dissipate energy during ringdown"
    );

    // 3. Nonlinear hardening check: large amplitude oscillates strictly faster than small amplitude.
    let count_positive_crossings = |q0: f64| -> usize {
        let mut osc = PortHamiltonianResonator::new(1.0, 40.0, 120.0, 0.0).unwrap();
        osc.set_state(q0, 0.0).unwrap();
        let mut prev_q = osc.q();
        let mut crossings = 0usize;
        for _ in 0..4_000 {
            let s = osc.step(0.002, 0.0).unwrap();
            if prev_q <= 0.0 && s.q > 0.0 {
                crossings += 1;
            }
            prev_q = s.q;
        }
        crossings
    };
    assert!(
        count_positive_crossings(1.5) > count_positive_crossings(0.05),
        "cubic hardening stiffness must raise oscillation frequency at higher amplitude"
    );

    // 4. Pure quartic potential (k_linear = 0, k_cubic > 0) preserves energy to < 1e-12.
    let mut quartic = PortHamiltonianResonator::new(1.0, 0.0, 100.0, 0.0).unwrap();
    quartic.set_state(0.9, 1.2).unwrap();
    let hq0 = quartic.energy();
    for _ in 0..1_000 {
        quartic.step(0.005, 0.0).unwrap();
    }
    assert!((quartic.energy() - hq0).abs() / hq0 < 1e-12);

    // 5. Input validation.
    assert!(PortHamiltonianResonator::new(0.0, 1.0, 1.0, 0.1).is_err());
    assert!(PortHamiltonianResonator::new(1.0, 0.0, 0.0, 0.1).is_err());
    assert!(PortHamiltonianResonator::new(1.0, 1.0, -1.0, 0.1).is_err());
    assert!(PortHamiltonianResonator::new(1.0, 1.0, 1.0, -0.1).is_err());
    assert!(res.step(0.0, 0.0).is_err());
    assert!(res.step(-0.01, 0.0).is_err());
    assert!(res.step(0.01, f64::NAN).is_err());
    assert!(res.set_state(f64::INFINITY, 0.0).is_err());
}

// ---------------------------------------------------------------------------
// 4A. 0D Persistent Homology Tests
// ---------------------------------------------------------------------------

#[test]
fn persistence_h0_exact_mst_invariance_stability_and_motif_clustering() {
    // 1D analytic check: sorted gaps between [0, 1, 1.5, 5, 9] are [0.5, 1.0, 3.5, 4.0].
    let line = [[9.0], [1.0], [5.0], [0.0], [1.5]];
    let bars = persistence_h0_bars(&line).unwrap();
    let expected = [0.5, 1.0, 3.5, 4.0];
    assert_eq!(bars.len(), expected.len());
    for (bar, &exp) in bars.iter().zip(&expected) {
        assert_eq!(bar.birth, 0.0);
        assert!((bar.death - exp).abs() < 1e-14);
        assert!((bar.lifetime() - exp).abs() < 1e-14);
    }
    assert!((total_persistence_h0(&line).unwrap() - 9.0).abs() < 1e-14);

    // 2D motif cloud: two tight clusters separated by distance 5.0.
    let clustered = [
        [0.0, 0.0],
        [0.2, 0.0],
        [0.0, 0.3],
        [5.0, 0.0],
        [5.1, 0.2],
        [5.2, -0.1],
    ];
    let c_bars = persistence_h0_bars(&clustered).unwrap();
    assert_eq!(c_bars.len(), 5);
    // Four short intra-cluster merges (< 0.4) and one prominent inter-cluster bridge (~4.8).
    assert!(c_bars[3].death < 0.4);
    assert!((c_bars[4].death - 4.8).abs() < 1e-12);

    // Permutation invariance & rigid Euclidean isometry invariance (rotation + translation).
    let permuted = [
        clustered[4],
        clustered[1],
        clustered[5],
        clustered[0],
        clustered[3],
        clustered[2],
    ];
    let p_bars = persistence_h0_bars(&permuted).unwrap();
    assert_eq!(
        c_bars, p_bars,
        "0D persistence must be permutation-invariant"
    );

    let angle = 1.17_f64;
    let (sa, ca) = angle.sin_cos();
    let transformed: Vec<[f64; 2]> = clustered
        .iter()
        .map(|&[x, y]| [ca * x - sa * y + 12.3, sa * x + ca * y - 4.7])
        .collect();
    let t_bars = persistence_h0_bars(&transformed).unwrap();
    for (a, b) in c_bars.iter().zip(&t_bars) {
        assert!((a.death - b.death).abs() < 1e-12);
    }

    // Homothety scaling invariance: bars(alpha * X) == alpha * bars(X).
    let alpha = 3.25;
    let scaled: Vec<[f64; 2]> = clustered
        .iter()
        .map(|&[x, y]| [alpha * x, alpha * y])
        .collect();
    let s_bars = persistence_h0_bars(&scaled).unwrap();
    for (a, b) in c_bars.iter().zip(&s_bars) {
        assert!((b.death - alpha * a.death).abs() < 1e-12);
    }

    // Paired perturbation stability: shifting every point by <= eps changes each
    // sorted H0 death time by <= 2 * eps.
    let eps = 0.05;
    let perturbed: Vec<[f64; 2]> = clustered
        .iter()
        .enumerate()
        .map(|(idx, &[x, y])| {
            let dir = if idx % 2 == 0 { 1.0 } else { -1.0 };
            [x + 0.6 * eps * dir, y - 0.8 * eps * dir]
        })
        .collect();
    let pert_bars = persistence_h0_bars(&perturbed).unwrap();
    for (a, b) in c_bars.iter().zip(&pert_bars) {
        assert!(
            (a.death - b.death).abs() <= 2.0 * eps + 1e-12,
            "stability bound violated: |{} - {}| > {}",
            a.death,
            b.death,
            2.0 * eps
        );
    }

    // Tightly clustered motif has strictly smaller total H0 persistence than dispersed motif.
    let dispersed = [
        [0.0, 0.0],
        [2.0, 0.5],
        [4.0, -0.5],
        [6.0, 1.0],
        [8.0, -1.0],
        [10.0, 0.0],
    ];
    assert!(total_persistence_h0(&clustered).unwrap() < total_persistence_h0(&dispersed).unwrap());

    // Distance-matrix entry point agrees identically with Euclidean point cloud.
    let n = clustered.len();
    let mut dm = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..n {
            let dx = clustered[i][0] - clustered[j][0];
            let dy = clustered[i][1] - clustered[j][1];
            dm[i * n + j] = dx.hypot(dy);
        }
    }
    assert_eq!(persistence_h0_from_distance_matrix(n, &dm).unwrap(), c_bars);

    // Coincident points yield zero-length death bars; cyclic pitch-class torus distance works.
    let coincident = [[1.0, 2.0], [1.0, 2.0], [4.0, 6.0]];
    let coinc_bars = persistence_h0_bars(&coincident).unwrap();
    assert_eq!(coinc_bars.len(), 2);
    assert_eq!(coinc_bars[0].death, 0.0);
    assert!((coinc_bars[1].death - 5.0).abs() < 1e-14);

    // Circular 12-TET pitch-class metric: C(0), C#(1), B(11) form a tight semitone cluster (gaps 1, 1)
    // separated from F#(6) by distance 5.
    let pcs = [0_i32, 1, 11, 6];
    let mut pc_dm = vec![0.0; 16];
    for i in 0..4 {
        for j in 0..4 {
            let diff = (pcs[i] - pcs[j]).abs();
            pc_dm[i * 4 + j] = diff.min(12 - diff) as f64;
        }
    }
    let pc_bars = persistence_h0_from_distance_matrix(4, &pc_dm).unwrap();
    assert_eq!(
        pc_bars,
        vec![
            PersistenceBar {
                birth: 0.0,
                death: 1.0
            },
            PersistenceBar {
                birth: 0.0,
                death: 1.0
            },
            PersistenceBar {
                birth: 0.0,
                death: 5.0
            },
        ]
    );

    // Single point and validation checks.
    assert_eq!(
        persistence_h0_bars(&[[42.0]]).unwrap(),
        Vec::<PersistenceBar>::new()
    );
    assert_eq!(total_persistence_h0(&[[42.0]]).unwrap(), 0.0);
    assert!(persistence_h0_bars::<[f64; 1]>(&[]).is_err());
    assert!(persistence_h0_bars(&[vec![1.0], vec![1.0, 2.0]]).is_err());
    assert!(persistence_h0_bars(&[[f64::NAN, 0.0], [1.0, 0.0]]).is_err());
    assert!(persistence_h0_from_distance_matrix(2, &[0.0, 1.0, 2.0, 0.0]).is_err());
}

// ---------------------------------------------------------------------------
// 4B. 1D Gray–Scott Reaction–Diffusion Ring Tests
// ---------------------------------------------------------------------------

#[test]
fn gray_scott_ring_bounds_cfl_symmetry_breaking_and_determinism() {
    // 1. Uniform trivial equilibrium (u = 1, v = 0) stays identically invariant.
    let mut steady = GrayScottRing1D::new(32, 0.16, 0.08, 0.037, 0.060, 1.0).unwrap();
    let dt = 0.5;
    assert!(dt <= steady.max_stable_dt());
    steady.step_n(dt, 200).unwrap();
    assert!(steady.u().iter().all(|&x| (x - 1.0).abs() < 1e-15));
    assert!(steady.v().iter().all(|&x| x == 0.0));
    assert_eq!(steady.spatial_variance_v(), 0.0);
    assert!(steady.pattern_envelope().iter().all(|&x| x == 0.0));

    // 2. Classic pulse-splitting regime (F = 0.037, k = 0.060, Du = 0.16, Dv = 0.08):
    //    evolves nontrivial bounded spatial patterns strictly in [0, 1] and replicates cleanly.
    let mut ring_a = GrayScottRing1D::new(64, 0.16, 0.08, 0.037, 0.060, 1.0).unwrap();
    let mut ring_b = ring_a.clone();
    ring_a.seed_pulse(32, 2, 0.50, 0.25).unwrap();
    ring_b.seed_pulse(32, 2, 0.50, 0.25).unwrap();

    for _ in 0..3_000 {
        ring_a.step(dt).unwrap();
        assert!(ring_a
            .u()
            .iter()
            .all(|&x| x.is_finite() && (0.0..=1.0).contains(&x)));
        assert!(ring_a
            .v()
            .iter()
            .all(|&x| x.is_finite() && (0.0..=1.0).contains(&x)));
    }
    ring_b.step_n(dt, 3_000).unwrap();

    // Exact bit-for-bit determinism across repeated runs.
    assert_eq!(ring_a.u(), ring_b.u());
    assert_eq!(ring_a.v(), ring_b.v());

    // Pattern emerged and spread beyond initial central seed (symmetry breaking & propagation).
    assert!(
        ring_a.spatial_variance_v() > 1e-3,
        "expected nontrivial Turing/pulse-splitting spatial pattern, var={}",
        ring_a.spatial_variance_v()
    );
    assert!(
        ring_a.v()[20] > 0.01 || ring_a.v()[44] > 0.01,
        "expected pattern wave to propagate across ring"
    );
    // Symmetric periodic seed preserves exact reflection symmetry around center 32.
    for offset in 1..32 {
        let l = (32 + 64 - offset) % 64;
        let r = (32 + offset) % 64;
        assert!(
            (ring_a.v()[l] - ring_a.v()[r]).abs() < 1e-13,
            "periodic symmetry broken at offset {offset}"
        );
    }

    let env = ring_a.pattern_envelope();
    assert_eq!(env.len(), 64);
    assert!(env.iter().all(|&x| (0.0..=1.0).contains(&x)));
    assert!((env.iter().copied().fold(0.0, f64::max) - 1.0).abs() < 1e-14);
    // Physical pulse-splitting trajectory stays naturally well below the defensive 1.0 ceiling.
    let peak_v = ring_a.v().iter().copied().fold(0.0, f64::max);
    assert!(peak_v > 0.15 && peak_v < 0.85, "unexpected peak_v={peak_v}");

    // Non-physical high-concentration stress state (u + v > 1) stays strictly bounded in [0, 1].
    let mut stress = GrayScottRing1D::new(16, 0.16, 0.08, 0.037, 0.060, 1.0).unwrap();
    stress.set_state(&vec![1.0; 16], &vec![0.99; 16]).unwrap();
    stress.step_n(stress.max_stable_dt() * 0.9, 50).unwrap();
    assert!(stress
        .u()
        .iter()
        .all(|&x| x.is_finite() && (0.0..=1.0).contains(&x)));
    assert!(stress
        .v()
        .iter()
        .all(|&x| x.is_finite() && (0.0..=1.0).contains(&x)));

    // 3. Strict CFL & input validation.
    let bad_dt = ring_a.max_stable_dt() * 1.01;
    assert!(ring_a.step(bad_dt).is_err());
    assert!(ring_a.step(0.0).is_err());
    assert!(ring_a.step(-0.1).is_err());
    assert!(ring_a.step(f64::NAN).is_err());
    assert!(GrayScottRing1D::new(3, 0.16, 0.08, 0.037, 0.06, 1.0).is_err());
    assert!(GrayScottRing1D::new(32, 0.0, 0.08, 0.037, 0.06, 1.0).is_err());
    assert!(GrayScottRing1D::new(32, 0.16, 0.08, -0.01, 0.06, 1.0).is_err());
    assert!(GrayScottRing1D::new(32, 0.16, 0.08, 0.037, 0.06, 0.0).is_err());
    assert!(ring_a.set_state(&vec![1.5; 64], &vec![0.0; 64]).is_err());
    assert!(ring_a.seed_pulse(64, 1, 0.5, 0.25).is_err());
}
