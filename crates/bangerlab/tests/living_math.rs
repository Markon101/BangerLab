//! Comprehensive integration tests for Frontier 2 Living Mathematics
//! (`crates/bangerlab/src/living_math.rs`).

use bangerlab::{
    desk::ModalChamber,
    dsp::Stereo,
    living_math::{
        render_living_orchestra, run_living_math_ablation_with_bars, AdaptiveTuningConfig,
        AdaptiveTuningEngine, CouplingConfig, CrossCoupledOrchestra, GrooveRegime,
        KuramotoGrooveConfig, KuramotoGrooveEngine, LivingMathOptions, MorphMode,
        SabraTurbulenceConfig, SabraTurbulenceEngine, SpectralPreset, TimbreSpectrum,
        WassersteinMorphVoice, SABRA_REDUCED_ORDER_CAVEAT,
    },
};
use rustfft::{num_complex::Complex64, FftPlanner};
use std::{
    f64::consts::TAU,
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn fresh_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "bangerlab_living_math_{tag}_{}_{nanos}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn stereo_rms(buf: &[Stereo]) -> f64 {
    assert!(!buf.is_empty());
    let mut sq = 0.0_f64;
    for &[l, r] in buf {
        assert!(l.is_finite() && r.is_finite(), "nonfinite audio sample");
        sq += 0.5 * (f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r));
    }
    (sq / buf.len() as f64).sqrt()
}

fn max_sample_derivative(buf: &[Stereo]) -> f64 {
    let mut max_d = 0.0_f64;
    for w in buf.windows(2) {
        let dl = (f64::from(w[1][0]) - f64::from(w[0][0])).abs();
        let dr = (f64::from(w[1][1]) - f64::from(w[0][1])).abs();
        max_d = max_d.max(dl).max(dr);
    }
    max_d
}

/// Computes FFT magnitude-weighted spectral centroid (Hz), log-frequency geometric
/// spectral centroid (Hz), and spectral bandwidth (Hz) over a stereo window.
fn window_spectral_metrics(buf: &[Stereo], rate: u32) -> (f64, f64, f64) {
    let n = 4096usize;
    let slice = if buf.len() >= n {
        &buf[buf.len() - n..]
    } else {
        buf
    };
    let mut fft_buf = vec![Complex64::new(0.0, 0.0); n];
    for (i, &[l, r]) in slice.iter().enumerate() {
        let win = 0.5 - 0.5 * (TAU * i as f64 / slice.len() as f64).cos();
        fft_buf[i] = Complex64::new(f64::from(l) * win, f64::from(r) * win);
    }
    let mut planner = FftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(n);
    fft.process(&mut fft_buf);

    let bin_hz = f64::from(rate) / n as f64;
    let mut mag_num = 0.0_f64;
    let mut mag_den = 0.0_f64;
    let mut log_num = 0.0_f64;
    let mut pow_den = 0.0_f64;
    let mut lin_num = 0.0_f64;
    let mut powers = vec![0.0_f64; n / 2];

    for k in 1..(n / 2) {
        let hz = k as f64 * bin_hz;
        let p = 0.25 * (fft_buf[k].norm_sqr() + fft_buf[n - k].norm_sqr());
        let m = p.sqrt();
        powers[k] = p;
        mag_num += m * hz;
        mag_den += m;
        log_num += p * hz.ln();
        lin_num += p * hz;
        pow_den += p;
    }
    let mag_centroid = mag_num / mag_den.max(1e-24);
    let log_centroid = (log_num / pow_den.max(1e-24)).exp();
    let lin_centroid = lin_num / pow_den.max(1e-24);
    let mut var_num = 0.0_f64;
    for k in 1..(n / 2) {
        let hz = k as f64 * bin_hz;
        var_num += powers[k] * (hz - lin_centroid).powi(2);
    }
    let bandwidth = (var_num / pow_den.max(1e-24)).sqrt();
    (mag_centroid, log_centroid, bandwidth)
}

fn stereo_l2_diff(a: &[Stereo], b: &[Stereo]) -> f64 {
    assert_eq!(a.len(), b.len());
    let mut sq = 0.0_f64;
    for (&[al, ar], &[bl, br]) in a.iter().zip(b) {
        let dl = f64::from(al) - f64::from(bl);
        let dr = f64::from(ar) - f64::from(br);
        sq += 0.5 * (dl * dl + dr * dr);
    }
    (sq / a.len() as f64).sqrt()
}

// ============================================================================
// 1. Sethares Adaptive Tuning Tests
// ============================================================================

#[test]
fn sethares_adaptive_tuning_shifts_stretched_intervals_and_preserves_anchors() {
    let f0 = 220.0;
    // Strongly stretched inharmonic spectrum (pseudo-octave near 2.4).
    let stretched_f: Vec<f64> = (0..6).map(|k| f0 * 2.4_f64.powi(k)).collect();
    let stretched_a: Vec<f64> = (0..6).map(|k| 0.85_f64.powi(k)).collect();

    // Unanchored (`anchor_strength = 0.0`): pseudo-octave and interior scale degrees shift clearly.
    let cfg_free = AdaptiveTuningConfig {
        anchor_strength: 0.0,
        target_roughness: 0.0,
        max_shift_cents: 85.0,
        curve_steps: 1001,
        ratio_max: 2.8,
        chamber_weight: 0.0,
        sample_rate: 48_000,
    };
    let mut eng_free = AdaptiveTuningEngine::new(f0, cfg_free).unwrap();
    let snap_free = eng_free
        .update_from_spectra(f0, &stretched_f, &stretched_a, None)
        .unwrap()
        .clone();

    assert!(
        (snap_free.octave_ratio - 2.4).abs() < 0.05,
        "expected unanchored pseudo-octave near 2.4, got {}",
        snap_free.octave_ratio
    );
    assert!(
        snap_free.mean_abs_offset_cents() > 10.0,
        "expected significant interior microtonal adaptation for stretched timbre, got {}c",
        snap_free.mean_abs_offset_cents()
    );
    assert!(
        !snap_free.minima_ratios.is_empty(),
        "expected extracted local consonance minima"
    );

    // Fully anchored (`anchor_strength = 1.0`): unison, fifth, and octave are locked exactly
    // while non-anchor degrees still adapt to the inharmonic timbre.
    let cfg_anchored = AdaptiveTuningConfig {
        anchor_strength: 1.0,
        target_roughness: 0.0,
        max_shift_cents: 85.0,
        curve_steps: 1001,
        ratio_max: 2.8,
        chamber_weight: 0.0,
        sample_rate: 48_000,
    };
    let mut eng_anchored = AdaptiveTuningEngine::new(f0, cfg_anchored).unwrap();
    let snap_anchored = eng_anchored
        .update_from_spectra(f0, &stretched_f, &stretched_a, None)
        .unwrap()
        .clone();

    assert_eq!(snap_anchored.offsets_cents[0], 0.0);
    assert!(
        snap_anchored.offsets_cents[7].abs() < 1e-12,
        "anchor_strength=1.0 must preserve perfect fifth anchor, got {}c",
        snap_anchored.offsets_cents[7]
    );
    assert!(
        (snap_anchored.octave_ratio - 2.0).abs() < 1e-12,
        "anchor_strength=1.0 must preserve octave ratio 2.0, got {}",
        snap_anchored.octave_ratio
    );
    assert!(
        snap_anchored.mean_abs_offset_cents() > 8.0,
        "non-anchor intervals should still adapt when anchor_strength=1.0"
    );

    // Deliberate movement along roughness target (`0.0` consonance -> `0.95` tension).
    let mut eng_rough = AdaptiveTuningEngine::new(f0, AdaptiveTuningConfig::default()).unwrap();
    let harm_f: Vec<f64> = (1..=8).map(|k| f0 * k as f64).collect();
    let harm_a: Vec<f64> = (1..=8).map(|k| 1.0 / k as f64).collect();
    eng_rough.set_target_roughness(0.0).unwrap();
    let d_cons = eng_rough
        .update_from_spectra(f0, &harm_f, &harm_a, None)
        .unwrap()
        .mean_dissonance;
    eng_rough.set_target_roughness(0.5).unwrap();
    let d_mid = eng_rough
        .update_from_spectra(f0, &harm_f, &harm_a, None)
        .unwrap()
        .mean_dissonance;
    eng_rough.set_target_roughness(0.95).unwrap();
    let d_hi = eng_rough
        .update_from_spectra(f0, &harm_f, &harm_a, None)
        .unwrap()
        .mean_dissonance;
    assert!(
        d_hi > d_mid && d_mid > d_cons,
        "expected monotonic roughness climb: cons={d_cons}, mid={d_mid}, hi={d_hi}"
    );

    // ModalChamber resonances genuinely reshape adaptive tuning when coupled.
    let chamber = ModalChamber::new(48_000, f0, 0.85, 9911);
    let mut eng_no_ch = AdaptiveTuningEngine::new(
        f0,
        AdaptiveTuningConfig {
            anchor_strength: 0.4,
            chamber_weight: 0.0,
            ..AdaptiveTuningConfig::default()
        },
    )
    .unwrap();
    let snap_no_ch = eng_no_ch
        .update_with_chamber(f0, &harm_f, &harm_a, &chamber)
        .unwrap()
        .clone();

    let mut eng_with_ch = AdaptiveTuningEngine::new(
        f0,
        AdaptiveTuningConfig {
            anchor_strength: 0.4,
            chamber_weight: 0.55,
            ..AdaptiveTuningConfig::default()
        },
    )
    .unwrap();
    let snap_with_ch = eng_with_ch
        .update_with_chamber(f0, &harm_f, &harm_a, &chamber)
        .unwrap()
        .clone();

    assert!(!snap_no_ch.chamber_coupled);
    assert!(snap_with_ch.chamber_coupled);
    let scale_l1_diff: f64 = snap_no_ch
        .offsets_cents
        .iter()
        .zip(&snap_with_ch.offsets_cents)
        .map(|(a, b)| (a - b).abs())
        .sum();
    assert!(
        scale_l1_diff > 5.0,
        "expected ModalChamber modes to reshape adaptive scale, diff={scale_l1_diff}c"
    );

    // Chord dissonance query succeeds and stays strictly finite.
    let chord_d = snap_with_ch
        .chord_dissonance(
            57,
            &[57, 60, 64],
            &[1.0, 2.0, 3.0, 4.0],
            &[1.0, 0.5, 0.33, 0.25],
            48_000,
        )
        .unwrap();
    assert!(chord_d.is_finite() && chord_d > 0.0);
}

// ============================================================================
// 2. Wasserstein Morph Voice Tests
// ============================================================================

#[test]
fn wasserstein_morph_phase_continuity_l2_balance_and_centroid_trajectory_vs_linear() {
    let rate = 48_000u32;
    let base_hz = 220.0;
    let spec_a = TimbreSpectrum::preset(SpectralPreset::Saw, base_hz).unwrap();
    let spec_b = TimbreSpectrum::preset(SpectralPreset::Glass, base_hz).unwrap();

    // A. Continuous fast morph sweep `0.0 -> 1.0`: strict phase continuity (zero clicks)
    // and split-block bit-identity.
    let total_frames = 24_000usize; // 0.5 seconds
    let mut voice_full = WassersteinMorphVoice::new(
        rate,
        base_hz,
        spec_a.clone(),
        spec_b.clone(),
        MorphMode::WassersteinTransport,
        777,
    )
    .unwrap();
    let mut voice_split = WassersteinMorphVoice::new(
        rate,
        base_hz,
        spec_a.clone(),
        spec_b.clone(),
        MorphMode::WassersteinTransport,
        777,
    )
    .unwrap();

    let mut out_full = vec![[0.0_f32; 2]; total_frames];
    let mut out_split = vec![[0.0_f32; 2]; total_frames];
    let step_full = 256usize;
    let mut pos = 0;
    while pos < total_frames {
        let len = (total_frames - pos).min(step_full);
        let t = (pos as f64 / total_frames as f64).clamp(0.0, 1.0);
        voice_full.set_morph(t).unwrap();
        voice_full
            .render_block(&mut out_full[pos..pos + len])
            .unwrap();
        pos += len;
    }

    // Verify chunk-size bit-identity on fixed-control render.
    let mut v1 = WassersteinMorphVoice::new(
        rate,
        base_hz,
        spec_a.clone(),
        spec_b.clone(),
        MorphMode::WassersteinTransport,
        888,
    )
    .unwrap();
    let mut v2 = WassersteinMorphVoice::new(
        rate,
        base_hz,
        spec_a.clone(),
        spec_b.clone(),
        MorphMode::WassersteinTransport,
        888,
    )
    .unwrap();
    v1.set_morph_immediate(0.42).unwrap();
    v2.set_morph_immediate(0.42).unwrap();
    let mut b1 = vec![[0.0_f32; 2]; 4096];
    let mut b2 = vec![[0.0_f32; 2]; 4096];
    v1.render_block(&mut b1).unwrap();
    let mut p = 0;
    while p < b2.len() {
        let s = 137.min(b2.len() - p);
        v2.render_block(&mut b2[p..p + s]).unwrap();
        p += s;
    }
    for (i, (x, y)) in b1.iter().zip(&b2).enumerate() {
        assert_eq!(x[0].to_bits(), y[0].to_bits(), "split L mismatch at {i}");
        assert_eq!(x[1].to_bits(), y[1].to_bits(), "split R mismatch at {i}");
    }
    let _ = (&mut voice_split, &mut out_split);

    let max_d = max_sample_derivative(&out_full);
    assert!(
        max_d < 0.35,
        "Wasserstein morph sweep exhibited click/discontinuity (max sample diff={max_d})"
    );
    let sweep_rms = stereo_rms(&out_full);
    assert!(
        sweep_rms > 0.25 && sweep_rms < 0.85,
        "unexpected sweep RMS: {sweep_rms}"
    );

    // B. L2 energy balance across morph stations `t = 0.0, 0.25, 0.5, 0.75, 1.0`.
    let mut rms_stations = Vec::new();
    for &t in &[0.0, 0.25, 0.5, 0.75, 1.0] {
        let mut v = WassersteinMorphVoice::new(
            rate,
            base_hz,
            spec_a.clone(),
            spec_b.clone(),
            MorphMode::WassersteinTransport,
            555,
        )
        .unwrap();
        v.set_morph_immediate(t).unwrap();
        let mut buf = vec![[0.0_f32; 2]; 12_000];
        v.render_block(&mut buf).unwrap();
        let telem = v.telemetry();
        assert!(
            (telem.spectral_l2_norm_sq - 1.0).abs() < 1e-11,
            "spectral L2 conservation drift at t={t}: {}",
            telem.spectral_l2_norm_sq
        );
        assert!(
            (telem.transported_mass_sum - 1.0).abs() < 1e-11,
            "Wasserstein mass sum drift at t={t}: {}",
            telem.transported_mass_sum
        );
        // Measure steady tail after DC blocker settles.
        let r = stereo_rms(&buf[4000..]);
        rms_stations.push(r);
    }
    let rms_min = rms_stations.iter().copied().fold(f64::INFINITY, f64::min);
    let rms_max = rms_stations.iter().copied().fold(0.0_f64, f64::max);
    assert!(
        rms_max / rms_min < 1.25,
        "L2 time-domain RMS balance drifted too widely across morph stations: {rms_stations:?}"
    );

    // C. Measurable spectral centroid trajectory difference vs LinearCrossfadeControl!
    // Test both harmonic->inharmonic preset morph AND a clean unimodal portamento check.
    let mut max_log_cent_diff = 0.0_f64;
    let mut max_mag_cent_diff = 0.0_f64;
    let mut max_bw_diff = 0.0_f64;
    for &t in &[0.25, 0.5, 0.75] {
        let mut vw = WassersteinMorphVoice::new(
            rate,
            base_hz,
            spec_a.clone(),
            spec_b.clone(),
            MorphMode::WassersteinTransport,
            404,
        )
        .unwrap();
        let mut vl = WassersteinMorphVoice::new(
            rate,
            base_hz,
            spec_a.clone(),
            spec_b.clone(),
            MorphMode::LinearCrossfadeControl,
            404,
        )
        .unwrap();
        vw.set_morph_immediate(t).unwrap();
        vl.set_morph_immediate(t).unwrap();
        let mut bw_buf = vec![[0.0_f32; 2]; 8192];
        let mut bl_buf = vec![[0.0_f32; 2]; 8192];
        vw.render_block(&mut bw_buf).unwrap();
        vl.render_block(&mut bl_buf).unwrap();

        let (mag_w, log_w, bw_w) = window_spectral_metrics(&bw_buf, rate);
        let (mag_l, log_l, bw_l) = window_spectral_metrics(&bl_buf, rate);
        max_mag_cent_diff = max_mag_cent_diff.max((mag_w - mag_l).abs());
        max_log_cent_diff = max_log_cent_diff.max((log_w - log_l).abs());
        max_bw_diff = max_bw_diff.max((bw_w - bw_l).abs());
    }
    assert!(
        max_log_cent_diff > 40.0 && max_mag_cent_diff > 30.0,
        "expected clear spectral centroid trajectory divergence vs linear crossfade: \
         log_diff={max_log_cent_diff:.1} Hz, mag_diff={max_mag_cent_diff:.1} Hz, bw_diff={max_bw_diff:.1} Hz"
    );

    // D. Chamber-derived spectrum morph and Nyquist guard check.
    let chamber = ModalChamber::new(rate, 146.83, 0.45, 321);
    let ch_spec = TimbreSpectrum::from_chamber_modes(&chamber.mode_frequencies(), 440.0).unwrap();
    let bell_spec = TimbreSpectrum::preset(SpectralPreset::Bell, 440.0).unwrap();
    let mut v_high = WassersteinMorphVoice::new(
        rate,
        440.0,
        ch_spec,
        bell_spec,
        MorphMode::WassersteinTransport,
        909,
    )
    .unwrap();
    v_high.set_pitch_immediate(6_000.0).unwrap(); // Upper partials cross > 0.45 * rate -> cleanly pruned!
    v_high.set_morph_immediate(0.5).unwrap();
    let mut hi_buf = vec![[0.0_f32; 2]; 2048];
    v_high.render_block(&mut hi_buf).unwrap();
    assert!(stereo_rms(&hi_buf).is_finite());
}

#[test]
fn wasserstein_morph_caches_mass_sum_and_smoothly_ramps_retired_partials() {
    let rate = 48_000u32;
    let base_hz = 220.0;
    let rich_a = TimbreSpectrum::preset(SpectralPreset::Saw, base_hz).unwrap();
    let rich_b = TimbreSpectrum::preset(SpectralPreset::Glass, base_hz).unwrap();
    let sparse_a = TimbreSpectrum::from_powers(&[base_hz, base_hz * 2.0], &[0.65, 0.35]).unwrap();
    let sparse_b = TimbreSpectrum::from_powers(&[base_hz, base_hz * 3.0], &[0.55, 0.45]).unwrap();

    for mode in [
        MorphMode::WassersteinTransport,
        MorphMode::LinearCrossfadeControl,
    ] {
        let mut voice =
            WassersteinMorphVoice::new(rate, base_hz, rich_a.clone(), rich_b.clone(), mode, 1337)
                .unwrap();
        let before_paths = voice.telemetry().active_paths;
        assert!(
            before_paths >= 12,
            "expected rich spectrum with >= 12 active paths in {mode:?}, got {before_paths}"
        );

        // Sweep morph across multiple control blocks and verify cached mass sum stays invariant.
        let mut scratch = vec![[0.0_f32; 2]; 128];
        for &t in &[0.0, 0.25, 0.5, 0.75, 1.0] {
            voice.set_morph(t).unwrap();
            voice.render_block(&mut scratch).unwrap();
            let telem = voice.telemetry();
            assert!(
                (telem.transported_mass_sum - 1.0).abs() < 1e-12,
                "transported_mass_sum drifted in {mode:?} at t={t}: {}",
                telem.transported_mass_sum
            );
        }

        // Settle steady pre-boundary signal at mid-morph.
        voice.set_morph_immediate(0.5).unwrap();
        let mut pre = vec![[0.0_f32; 2]; 512];
        voice.render_block(&mut pre).unwrap();
        let pre_max_d = max_sample_derivative(&pre);

        // Lower active_count sharply via sparse endpoint spectra.
        voice
            .set_endpoints(sparse_a.clone(), sparse_b.clone(), 4242)
            .unwrap();
        let after_paths = voice.telemetry().active_paths;
        assert!(
            after_paths < before_paths && after_paths <= 4,
            "expected active_count reduction in {mode:?}: before={before_paths}, after={after_paths}"
        );

        // Render across the 32-sample ramp-down block and verify zero jump discontinuity.
        let mut post = vec![[0.0_f32; 2]; 512];
        voice.render_block(&mut post).unwrap();

        let pre_last = pre[pre.len() - 1];
        let boundary_jump = (f64::from(post[0][0]) - f64::from(pre_last[0]))
            .abs()
            .max((f64::from(post[0][1]) - f64::from(pre_last[1])).abs());
        let mut combined = Vec::with_capacity(pre.len() + post.len());
        combined.extend_from_slice(&pre);
        combined.extend_from_slice(&post);
        let combined_max_d = max_sample_derivative(&combined);

        assert!(
            stereo_rms(&combined).is_finite(),
            "nonfinite sample across active_count reduction in {mode:?}"
        );
        assert!(
            boundary_jump <= pre_max_d * 2.0 + 0.02,
            "jump discontinuity on active_count reduction in {mode:?}: boundary_jump={boundary_jump:.5}, pre_max_d={pre_max_d:.5}"
        );
        assert!(
            combined_max_d < 0.25,
            "unexpected spike across retired-partial ramp-down in {mode:?}: max_d={combined_max_d:.5}"
        );

        let telem_after = voice.telemetry();
        assert_eq!(telem_after.active_paths, after_paths);
        assert!(
            (telem_after.transported_mass_sum - 1.0).abs() < 1e-12,
            "cached mass sum drifted after set_endpoints in {mode:?}: {}",
            telem_after.transported_mass_sum
        );
        assert!(
            (telem_after.spectral_l2_norm_sq - 1.0).abs() < 1e-11,
            "spectral L2 norm drifted after ramp-down in {mode:?}: {}",
            telem_after.spectral_l2_norm_sq
        );
    }
}

// ============================================================================
// 3. Sabra Turbulence Engine Tests
// ============================================================================

#[test]
fn sabra_turbulence_bounded_inviscid_reference_and_reynolds_separation() {
    // A. Explicit reduced-order epistemic caveat is documented.
    assert!(
        SABRA_REDUCED_ORDER_CAVEAT.contains("reduced-order")
            && SABRA_REDUCED_ORDER_CAVEAT.contains("NOT a 3D Navier-Stokes"),
        "Sabra caveat must explicitly disclaim full 3D Navier-Stokes"
    );

    // B. Inviscid conservation reference check (`viscosity = 0`, `forcing = 0`).
    let audit = SabraTurbulenceEngine::inviscid_conservation_audit(600, 1e-3, 1234).unwrap();
    assert!(
        audit.max_energy_rel_err < 1e-11,
        "inviscid energy drift too large: {:e}",
        audit.max_energy_rel_err
    );
    assert!(
        audit.max_helicity_rel_err < 1e-10,
        "inviscid helicity drift too large: {:e}",
        audit.max_helicity_rel_err
    );
    assert!(
        audit.high_shell_transfer_share > 1e-3,
        "expected nonzero nonlinear cascade transfer, got {}",
        audit.high_shell_transfer_share
    );

    // C. Strong forcing stability: stays strictly finite and <= energy_cap under extreme acoustic input.
    let cfg_extreme = SabraTurbulenceConfig {
        reynolds_drive: 1.0,
        acoustic_coupling: 4.0,
        energy_cap: 25.0,
        max_azimuth: 0.85,
    };
    let mut eng_extreme = SabraTurbulenceEngine::new(cfg_extreme, 4242).unwrap();
    for step in 0..800 {
        let rms = if step % 7 == 0 { 1_000.0 } else { 50.0 };
        let frame = eng_extreme.step(0.01, rms, 200.0).unwrap();
        assert!(frame.energy.is_finite() && frame.energy <= 25.0 + 1e-9);
        assert!(frame.helicity.is_finite());
        assert!((-1.0..=1.0).contains(&frame.normalized_helicity));
        assert!(frame.stereo_azimuth.abs() <= 0.85 + 1e-9);
        assert!((0.0..=1.0).contains(&frame.low_band));
        assert!((0.0..=1.0).contains(&frame.mid_band));
        assert!((0.0..=1.0).contains(&frame.high_band));
        assert!((0.0..=1.0).contains(&frame.burst_intensity));
    }
    assert!(eng_extreme.ledger().cumulative_energy_injected > 0.0);
    assert!(eng_extreme.ledger().cumulative_energy_dissipated > 0.0);

    // D. Low vs High `reynolds_drive` distinction (laminar order vs turbulent high-shell cascade).
    let mut low = SabraTurbulenceEngine::new(
        SabraTurbulenceConfig {
            reynolds_drive: 0.04,
            ..SabraTurbulenceConfig::default()
        },
        2026,
    )
    .unwrap();
    let mut high = SabraTurbulenceEngine::new(
        SabraTurbulenceConfig {
            reynolds_drive: 0.94,
            ..SabraTurbulenceConfig::default()
        },
        2026,
    )
    .unwrap();

    let mut low_hi_sum = 0.0_f64;
    let mut high_hi_sum = 0.0_f64;
    let mut low_mid_hi_band = 0.0_f64;
    let mut high_mid_hi_band = 0.0_f64;
    let mut high_az_travel = 0.0_f64;
    let mut prev_az = 0.0_f64;

    for i in 0..900 {
        let pulse = 0.25 + 0.20 * ((i as f64 * 0.17).sin()).abs();
        let flux = if i % 25 == 0 { 0.45 } else { 0.05 };
        let fl = low.step(0.01, pulse, flux).unwrap();
        let fh = high.step(0.01, pulse, flux).unwrap();
        if i >= 200 {
            low_hi_sum += fl.high_shell_share;
            high_hi_sum += fh.high_shell_share;
            low_mid_hi_band += fl.mid_band + fl.high_band;
            high_mid_hi_band += fh.mid_band + fh.high_band;
            high_az_travel += (fh.stereo_azimuth - prev_az).abs();
        }
        prev_az = fh.stereo_azimuth;
    }

    let low_mean_share = low_hi_sum / 700.0;
    let high_mean_share = high_hi_sum / 700.0;
    assert!(
        high_mean_share > low_mean_share * 2.0 + 0.05,
        "high reynolds_drive must cascade far more energy to high shells: low={low_mean_share:.4}, high={high_mean_share:.4}"
    );
    assert!(
        high_mid_hi_band > low_mid_hi_band * 1.5,
        "high reynolds_drive must activate mid/high band envelopes: low={low_mid_hi_band:.3}, high={high_mid_hi_band:.3}"
    );
    assert!(
        high_az_travel > 0.25,
        "expected active helicity-driven stereo azimuth motion at high drive, travel={high_az_travel:.3}"
    );
}

// ============================================================================
// 4. Kuramoto Groove Engine Tests
// ============================================================================

#[test]
fn kuramoto_groove_coupling_increases_r_preserves_tempo_and_reunifies_on_drop() {
    // A. Higher coupling `K` measurably increases order parameter `R`.
    let cfg_weak = KuramotoGrooveConfig {
        base_bpm: 120.0,
        base_coupling: 0.15,
        groove_grounding: 0.0,
        rubato_depth: 0.0,
        natural_ratios: [1.00, 0.95, 1.05, 0.94, 1.06],
        ..KuramotoGrooveConfig::default()
    };
    let cfg_strong = KuramotoGrooveConfig {
        base_coupling: 7.5,
        ..cfg_weak.clone()
    };
    let mut weak = KuramotoGrooveEngine::new(cfg_weak, 31415).unwrap();
    let mut strong = KuramotoGrooveEngine::new(cfg_strong, 31415).unwrap();

    let mut r_weak_sum = 0.0_f64;
    let mut r_strong_sum = 0.0_f64;
    for step in 0..500 {
        let fw = weak.step(0.01).unwrap();
        let fs = strong.step(0.01).unwrap();
        if step >= 250 {
            r_weak_sum += fw.order_r;
            r_strong_sum += fs.order_r;
        }
    }
    let r_weak = r_weak_sum / 250.0;
    let r_strong = r_strong_sum / 250.0;
    assert!(
        r_strong > r_weak + 0.20 && r_strong > 0.92,
        "higher coupling must measurably raise R: weak={r_weak:.3}, strong={r_strong:.3}"
    );

    // B. Grounded tempo preservation + controlled fragmentation -> coordinated drop reunification.
    let cfg_groove = KuramotoGrooveConfig {
        base_bpm: 118.0,
        base_coupling: 5.0,
        groove_grounding: 0.78,
        rubato_depth: 0.025,
        ..KuramotoGrooveConfig::default()
    };
    let mut eng = KuramotoGrooveEngine::new(cfg_groove, 27182).unwrap();

    let dt = 0.01;
    let mut pre_r_sum = 0.0_f64;
    let mut pre_n = 0usize;
    let mut frag_min_r = 1.0_f64;
    let mut drop_r_sum = 0.0_f64;
    let mut drop_n = 0usize;
    let mut trigger_counts = [0usize; 5];

    // 0..4s Grounded, 4..8s Fragmenting, 8..12s Reunifying -> Grounded.
    for step in 0..1200 {
        let t = step as f64 * dt;
        if t < 4.0 {
            eng.set_regime(GrooveRegime::Grounded);
        } else if t < 8.0 {
            eng.set_regime(GrooveRegime::Fragmenting);
        } else if t < 10.0 {
            eng.set_regime(GrooveRegime::Reunifying);
        } else {
            eng.set_regime(GrooveRegime::Grounded);
        }
        let f = eng.step(dt).unwrap();
        for (c, &trig) in trigger_counts.iter_mut().zip(&f.subdivision_triggers) {
            if trig {
                *c += 1;
            }
        }
        if (1.5..4.0).contains(&t) {
            pre_r_sum += f.order_r;
            pre_n += 1;
        } else if (4.5..8.0).contains(&t) {
            frag_min_r = frag_min_r.min(f.order_r);
        } else if (8.6..12.0).contains(&t) {
            drop_r_sum += f.order_r;
            drop_n += 1;
        }
    }

    let pre_r = pre_r_sum / pre_n as f64;
    let drop_r = drop_r_sum / drop_n as f64;
    let mean_bpm = eng.realized_mean_bpm();

    assert!(
        (mean_bpm - 118.0).abs() < 3.0,
        "grounded ensemble must preserve base tempo ~118 BPM, got {mean_bpm:.2}"
    );
    assert!(
        pre_r > 0.92 && frag_min_r < 0.72 && drop_r > 0.94,
        "expected grounded -> fragmentation dip -> coordinated drop reunification: \
         pre={pre_r:.3}, frag_min={frag_min_r:.3}, post_drop={drop_r:.3}"
    );
    // Polymetric subdivision ratios `[1.0, 1.0, 2.0, 1.5, 0.5]` yield proportional trigger counts.
    assert!(
        trigger_counts[2] > trigger_counts[0] && trigger_counts[0] > trigger_counts[4],
        "expected polymetric trigger hierarchy (hat > kick > shimmer), got {trigger_counts:?}"
    );
}

// ============================================================================
// 5. Full CrossCoupledOrchestra, Determinism, Export & Ablation Tests
// ============================================================================

#[test]
fn cross_coupled_orchestra_bit_identity_zero_clips_and_ablation_divergence() {
    let seed = 2026_1229;
    let rate = 48_000u32;
    let bars = 8u16;

    // A. Exact bit-for-bit determinism across repeated full runs.
    let opts = LivingMathOptions::cross_coupled_full(seed, rate, bars);
    let mut orch_a = CrossCoupledOrchestra::new(opts.clone()).unwrap();
    let mut orch_b = CrossCoupledOrchestra::new(opts.clone()).unwrap();
    let (audio_a, trace_a, sum_a) = orch_a.render().unwrap();
    let (audio_b, trace_b, sum_b) = orch_b.render().unwrap();

    assert_eq!(audio_a.len(), audio_b.len());
    assert_eq!(trace_a.len(), trace_b.len());
    assert!(!trace_a.is_empty());
    for (i, (x, y)) in audio_a.iter().zip(&audio_b).enumerate() {
        assert_eq!(
            x[0].to_bits(),
            y[0].to_bits(),
            "bit-identity L mismatch at {i}"
        );
        assert_eq!(
            x[1].to_bits(),
            y[1].to_bits(),
            "bit-identity R mismatch at {i}"
        );
        assert!(x[0].is_finite() && x[1].is_finite());
        assert!(x[0].abs() < 1.0 && x[1].abs() < 1.0, "clip detected at {i}");
    }
    assert_eq!(sum_a.sabra_burst_count, sum_b.sabra_burst_count);
    assert!(
        sum_a.drop_reunification_delta_r > 0.12,
        "expected clear fragmentation -> drop reunification delta R, got {:.3} (pre_min={:.3}, post_mean={:.3})",
        sum_a.drop_reunification_delta_r,
        sum_a.pre_drop_min_order_r,
        sum_a.post_drop_mean_order_r
    );
    assert!(
        sum_a.mean_tuning_shift_cents > 2.0,
        "expected active Sethares tuning shifts, got {:.2}c",
        sum_a.mean_tuning_shift_cents
    );
    assert!(
        sum_a.sabra_inviscid_audit.max_energy_rel_err < 1e-11
            && sum_a.sabra_inviscid_audit.max_helicity_rel_err < 1e-10
    );

    // B. Prove cross-coupling itself measurably alters output vs all-4-engines UNCOUPLED control,
    // AND verify each of the 4 individual cross-coupling pathways has a real measurable effect!
    let mut uncoupled_opts = opts.clone();
    uncoupled_opts.condition_name = "uncoupled-all-four".to_string();
    uncoupled_opts.coupling = CouplingConfig::none();
    let mut orch_uncoupled = CrossCoupledOrchestra::new(uncoupled_opts.clone()).unwrap();
    let (audio_uncoupled, _, _) = orch_uncoupled.render().unwrap();
    let coupling_l2 = stereo_l2_diff(&audio_a, &audio_uncoupled);
    assert!(
        coupling_l2 > 0.008,
        "cross-coupled orchestra must differ measurably from uncoupled 4-engine control (l2={coupling_l2:.5})"
    );

    let single_couplings = [
        (
            "sabra_to_kuramoto",
            CouplingConfig {
                sabra_to_kuramoto: 0.85,
                ..CouplingConfig::none()
            },
        ),
        (
            "kuramoto_to_sethares",
            CouplingConfig {
                kuramoto_to_sethares: 0.90,
                ..CouplingConfig::none()
            },
        ),
        (
            "chamber_to_sethares",
            CouplingConfig {
                chamber_to_sethares: 0.50,
                ..CouplingConfig::none()
            },
        ),
        (
            "tension_to_wasserstein",
            CouplingConfig {
                tension_to_wasserstein: 0.85,
                ..CouplingConfig::none()
            },
        ),
    ];
    for (label, cfg) in single_couplings {
        let mut o = uncoupled_opts.clone();
        o.condition_name = format!("only-{label}");
        o.coupling = cfg;
        let mut orch = CrossCoupledOrchestra::new(o).unwrap();
        let (aud, _, _) = orch.render().unwrap();
        let diff = stereo_l2_diff(&aud, &audio_uncoupled);
        assert!(
            diff > 0.001,
            "cross-coupling pathway `{label}` had negligible audio effect vs uncoupled control (l2={diff:.6})"
        );
    }

    // C. Export verification for `render_living_orchestra`.
    let render_dir = fresh_temp_dir("single_render");
    let rep = render_living_orchestra(&opts, &render_dir).unwrap();
    assert!(render_dir.join("master.wav").exists());
    assert!(render_dir.join("living-math-trace.json").exists());
    assert!(render_dir.join("manifest.json").exists());
    assert!(rep.invariants.all_finite);
    assert_eq!(rep.invariants.clip_samples, 0);
    assert!(rep.invariants.peak > 0.15 && rep.invariants.peak < 1.0);
    assert!(rep.invariants.rms_left > 0.04 && rep.invariants.rms_right > 0.04);
    assert!(rep.reduced_order_caveat.contains("NOT a 3D Navier-Stokes"));
    let _ = fs::remove_dir_all(&render_dir);

    // D. Full 6-condition matched-seed ablation suite (`01-baseline` .. `06-cross-coupled-full`).
    let ablation_dir = fresh_temp_dir("ablation");
    let ablation = run_living_math_ablation_with_bars(&ablation_dir, seed, rate, 8).unwrap();
    assert!(ablation_dir.join("ablation-report.json").exists());
    assert_eq!(ablation.conditions.len(), 6);
    assert_eq!(ablation.cross_coupled_vs_controls.len(), 5);

    let expected_names = [
        "01-baseline",
        "02-sethares-tuning",
        "03-wasserstein-morph",
        "04-sabra-turbulence",
        "05-kuramoto-groove",
        "06-cross-coupled-full",
    ];
    for (cond, expected) in ablation.conditions.iter().zip(expected_names) {
        assert_eq!(cond.condition_name, expected);
        assert!(cond.invariants.all_finite);
        assert_eq!(cond.invariants.clip_samples, 0);
        assert!(ablation_dir
            .join(&cond.dir_name)
            .join("master.wav")
            .exists());
        assert!(ablation_dir
            .join(&cond.dir_name)
            .join("manifest.json")
            .exists());
        assert!(ablation_dir
            .join(&cond.dir_name)
            .join("living-math-trace.json")
            .exists());
        if expected != "01-baseline" {
            assert!(
                cond.waveform_l2_diff_vs_baseline > 0.004,
                "condition {expected} did not measurably differ from 01-baseline (l2={})",
                cond.waveform_l2_diff_vs_baseline
            );
        }
    }
    for diff in &ablation.cross_coupled_vs_controls {
        assert!(
            diff.waveform_l2_diff > 0.01,
            "06-cross-coupled-full must differ measurably from {} (l2={})",
            diff.control_name,
            diff.waveform_l2_diff
        );
    }

    // Verify 01-baseline really is rigid 12-TET while 02/04/05/06 show their target signatures.
    assert_eq!(ablation.conditions[0].summary.mean_tuning_shift_cents, 0.0);
    assert!((ablation.conditions[0].summary.mean_order_r - 1.0).abs() < 1e-12);
    assert_eq!(ablation.conditions[0].summary.sabra_peak_energy, 0.0);
    assert!(ablation.conditions[1].summary.mean_tuning_shift_cents > 1.5);
    assert!(ablation.conditions[3].summary.sabra_peak_energy > 0.1);
    assert!(ablation.conditions[4].summary.drop_reunification_delta_r > 0.12);
    let _ = fs::remove_dir_all(&ablation_dir);
}

#[test]
fn living_math_input_validation_rejects_invalid_configs() {
    assert!(AdaptiveTuningEngine::new(f64::NAN, AdaptiveTuningConfig::default()).is_err());
    assert!(AdaptiveTuningEngine::new(
        220.0,
        AdaptiveTuningConfig {
            anchor_strength: 1.5,
            ..AdaptiveTuningConfig::default()
        }
    )
    .is_err());
    assert!(TimbreSpectrum::from_powers(&[], &[]).is_err());
    assert!(TimbreSpectrum::from_powers(&[220.0], &[-0.1]).is_err());
    assert!(SabraTurbulenceEngine::new(
        SabraTurbulenceConfig {
            reynolds_drive: -0.1,
            ..SabraTurbulenceConfig::default()
        },
        1
    )
    .is_err());
    assert!(KuramotoGrooveEngine::new(
        KuramotoGrooveConfig {
            base_bpm: 500.0,
            ..KuramotoGrooveConfig::default()
        },
        1
    )
    .is_err());
    let mut bad_opts = LivingMathOptions::default();
    bad_opts.coupling.sabra_to_kuramoto = 1.2;
    assert!(CrossCoupledOrchestra::new(bad_opts).is_err());
}
