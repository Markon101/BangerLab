//! Opt-in Frontier Mathematical Synthesis experiments.
pub mod equation;
pub mod extended_math;
pub mod lab_math;
pub mod primitives;

use crate::{
    analysis, check_rate,
    dsp::{smooth, Stereo},
    export, require, save_json, Result, SCHEMA,
};
use equation::Equation;
use primitives::{
    adaa_cubic, chain_modes, fibonacci_word, modular_bootstrap_lambda, FractionalDft, Hopf, Modes,
    Polygon, RotatingNetwork, SpectralCascade, SpectralCurve, WavePacketField, POLYGON,
};
use rustfft::{num_complex::Complex64, FftPlanner};
use serde_json::{json, Value};
use std::{f64::consts::TAU, path::Path, time::Instant};

pub fn write_sound(
    path: &Path,
    rate: u32,
    seconds: f32,
    mut fill: impl FnMut(usize, &mut [Stereo]) -> Result<()>,
) -> Result<()> {
    check_rate(rate)?;
    require(
        (0.02..=120.0).contains(&seconds),
        "frontier sound duration must be 0.02..=120 seconds",
    )?;
    let length = (seconds * rate as f32).round() as usize;
    let fade = (rate as usize / 30).min(length / 2).max(1);
    let mut writer = export::float_wav(path, rate)?;
    let mut buffer = [[0.0; 2]; 1024];
    for start in (0..length).step_by(buffer.len()) {
        let size = buffer.len().min(length - start);
        let frames = &mut buffer[..size];
        fill(start, frames)?;
        for (i, frame) in frames.iter_mut().enumerate() {
            let sample = start + i;
            let edge = sample.min(length - 1 - sample).min(fade);
            let gain = smooth(edge as f32 / fade as f32);
            for ch in frame {
                require(
                    ch.abs() <= 1.0,
                    "frontier audio exceeds full scale or is nonfinite",
                )?;
                *ch *= gain;
            }
        }
        export::samples(&mut writer, frames)?;
    }
    writer.finalize()?;
    Ok(())
}

pub fn render_equation(
    path: &Path,
    equation: &Equation,
    rate: u32,
    root: f64,
    seconds: f32,
) -> Result<equation::Cost> {
    let mut program = equation.compile(rate, root)?;
    let mut mono = [0.0; 1024];
    write_sound(path, rate, seconds, |_, frames| {
        program.process(&mut mono[..frames.len()])?;
        for (frame, &x) in frames.iter_mut().zip(&mono) {
            let sample = x * 0.45;
            *frame = [sample; 2];
        }
        Ok(())
    })?;
    Ok(program.cost())
}

fn bin_powers(signal: impl IntoIterator<Item = f64>) -> Vec<f64> {
    let mut data: Vec<_> = signal.into_iter().map(|x| Complex64::new(x, 0.0)).collect();
    FftPlanner::new()
        .plan_fft_forward(data.len())
        .process(&mut data);
    (0..=data.len() / 2).map(|i| data[i].norm_sqr()).collect()
}

fn residual_db(power: &[f64], wanted: impl Fn(usize) -> bool) -> f64 {
    let mut ok = 0.0;
    let mut other = 0.0;
    for (i, &p) in power.iter().enumerate().skip(1) {
        if wanted(i) {
            ok += p;
        } else {
            other += p;
        }
    }
    10.0 * (other.max(1e-30) / ok.max(1e-30)).log10()
}

fn controls(
    rate: u32,
    seed: u64,
    polygon: &Polygon,
    chain: &Modes,
    periodic: &Modes,
) -> Result<Value> {
    let n = 4096;
    let poly_n = 8192;
    let k = 839;
    let partials = (poly_n / 2 - 1) / k;
    let table = polygon.table(0, partials)?;
    let phase = |j| (((j * k) % poly_n) as f64 + 0.371) / poly_n as f64;
    let naive = bin_powers((0..poly_n).map(|i| polygon.point(phase(i))[0]));
    let filtered = bin_powers((0..poly_n).map(|i| table.point(phase(i))));
    let harmonic = |i: usize| i.is_multiple_of(k);
    let m = 769;
    let wave = |i: usize| (TAU * ((i * m) % n) as f64 / n as f64).sin();
    let cubic = bin_powers((0..n).map(|i| wave(i).powi(3)));
    let adaa = bin_powers((0..n).map(|i| adaa_cubic(wave(i), wave((i + n - 1) % n))));
    let folded = n - 3 * m;

    let mut f = FractionalDft::new(128)?;
    let input: Vec<_> = (0..128)
        .map(|i| {
            let t = (i as f64 - 63.5) / 20.0;
            Complex64::from_polar((-0.5 * t * t).exp(), 3.0 * t * t)
        })
        .collect();
    let mut middle = vec![Complex64::default(); input.len()];
    let mut back = middle.clone();
    f.apply(0.63, &input, &mut middle)?;
    f.apply(-0.63, &middle, &mut back)?;
    let inverse_max_error = input
        .iter()
        .zip(back)
        .map(|(a, b)| (a - b).norm())
        .fold(0.0f64, f64::max);
    let input_energy: f64 = input.iter().map(|x| x.norm_sqr()).sum();
    let middle_energy: f64 = middle.iter().map(|x| x.norm_sqr()).sum();

    let mut hopf = Hopf::new(rate, 110.0, 19.0, 0.0, 0.027)?;
    let start_radius = hopf.radius();
    let mut network = RotatingNetwork::new(rate, 147.0, seed, 0.45)?;
    let start_energy = network.energy();
    let mut violations = 0;
    let mut energy = start_energy;
    let mut crossings = 0;
    let mut old = 0.0;
    for _ in 0..rate {
        let sample = hopf.advance()[1];
        if old <= 0.0 && sample > 0.0 {
            crossings += 1;
        }
        old = sample;
        network.advance();
        let next = network.energy();
        if next > energy + 1e-12 {
            violations += 1;
        }
        energy = next;
    }

    let delta = f64::from(rate) * 11.0 / n as f64;
    let mut ring = Equation::difference_product().compile(rate, delta)?;
    let mut ring_samples = vec![0.0; n];
    ring.process(&mut ring_samples)?;
    let ring_bins = bin_powers(ring_samples.into_iter().map(f64::from));
    let ring_total = ring_bins.iter().sum::<f64>();
    Ok(json!({
        "hopf": {"expected_hz": 110, "one_second_positive_crossings": crossings, "start_radius": start_radius, "end_radius": hopf.radius()},
        "polygon": {"frames": poly_n, "fundamental_bin": k, "retained_partials": partials, "raw_residual_dbc": residual_db(&naive, harmonic),
            "analytic_bake_residual_dbc": residual_db(&filtered, harmonic)},
        "fractional_dft": {"order": 0.63, "length": 128, "inverse_max_abs_error": inverse_max_error,
            "relative_energy_error": (middle_energy - input_energy).abs() / input_energy},
        "chain": {"sites": chain.squared.len(), "finite_boundary": "open", "fibonacci_eigen_residual": chain.residual,
            "matched_population_periodic_prefix_residual": periodic.residual, "mean_sorted_eigenvalue_difference":
            chain.squared.iter().zip(&periodic.squared).map(|(a,b)| (a-b).abs()).sum::<f64>() / chain.squared.len() as f64},
        "network": {"parameter_origin": "seeded_random", "start_energy": start_energy,
            "end_energy": energy, "expected_end_energy": start_energy * (-0.9f64).exp(), "increase_violations": violations},
        "difference_product": {"root_hz": delta, "difference_energy_share": ring_bins[11] / ring_total,
            "sum_energy_share": ring_bins[77] / ring_total},
        "cubic_adaa": {"fundamental_bin": m, "folded_third_bin": folded,
            "naive_alias_dbc": 10.0 * (cubic[folded] / cubic[m]).log10(),
            "adaa_alias_dbc": 10.0 * (adaa[folded] / adaa[m]).log10(),
            "fundamental_attenuation_db": 10.0 * (adaa[m] / cubic[m]).log10()}
    }))
}

pub fn suite(out: &Path, rate: u32, seed: u64) -> Result<Value> {
    check_rate(rate)?;
    std::fs::create_dir(out)?;
    let started = Instant::now();
    let polygon = Polygon::new(&POLYGON)?;
    let word = fibonacci_word(48)?;
    let periodic: Vec<_> = [0u8, 0, 1, 0, 1, 0, 0, 1]
        .into_iter()
        .cycle()
        .take(word.len())
        .collect();
    require(
        periodic.iter().sum::<u8>() == word.iter().sum::<u8>(),
        "chain control has unequal symbol populations",
    )?;
    let chain = chain_modes(&word)?;
    let periodic = chain_modes(&periodic)?;
    let metrics = controls(rate, seed, &polygon, &chain, &periodic)?;
    let mut files = Vec::new();
    let mut sound = |name: &str,
                     seconds: f32,
                     fill: &mut dyn FnMut(usize, &mut [Stereo]) -> Result<()>|
     -> Result<()> {
        let path = out.join(name);
        write_sound(&path, rate, seconds, fill)?;
        files.push(json!({"path": name, "statistics": analysis::wav(&path)?}));
        Ok(())
    };

    let x = polygon.table(0, (rate as usize / 750).min(128))?;
    let y = polygon.table(1, (rate as usize / 750).min(128))?;
    let z = polygon.table(2, (rate as usize / 750).min(128))?;
    let period = f64::from(rate);
    let mut hopf = Hopf::new(rate, 110.0, 5.8, 32.0, 0.052)?;
    let mut network = RotatingNetwork::new(rate, 146.83, seed, 0.35)?;
    let orbit = fibonacci_word(48)?;
    sound("impossible-orbit.wav", 12.0, &mut |start, out| {
        for (index, frame) in out.iter_mut().enumerate() {
            let t = (start + index) as f64 / period;
            let pulse = (t * 4.0) as usize;
            let gate = (0.55 + 0.45 * f64::from(orbit[pulse.min(47)]))
                * ((-7.0 * (t * 4.0).fract()).exp() * 0.68 + 0.32);
            let phase = 164.81 * t + 0.06 * (TAU * 0.38 * t).sin();
            let p = [x.point(phase), y.point(phase), z.point(phase)];
            let h = hopf.advance();
            let n = network.advance();
            let tail = 0.5 + 0.5 * (TAU * 0.083 * t).cos();
            let low = (0.20 * h[0] + 0.09 * h[1] * h[0]) * (0.32 + 0.68 * tail);
            *frame = [
                (low + (0.32 * p[0] + p[2] * 0.19) * gate + f64::from(n[0]) * 0.32) as f32,
                (low + (0.34 * p[1] - p[2] * 0.13) * gate + f64::from(n[1]) * 0.32) as f32,
            ];
        }
        Ok(())
    })?;

    for (name, modes) in [
        ("fibonacci-chain.wav", &chain),
        ("periodic-chain-control.wav", &periodic),
    ] {
        sound(name, 7.0, &mut |start, out| {
            for (i, frame) in out.iter_mut().enumerate() {
                let t = (start + i) as f64 / period;
                let hit = t % 1.75;
                let root = [106.0, 138.0, 174.0, 93.0][(t / 1.75) as usize % 4];
                let mut mix = [0.0; 2];
                for (m, &eigenvalue) in modes.squared.iter().enumerate() {
                    let vibration = (TAU * root * eigenvalue.sqrt() * hit).sin()
                        * (-hit * (2.0 + m as f64 * 0.028)).exp();
                    mix[0] += vibration * (modes.left[m] + modes.right[m] * 0.26);
                    mix[1] += vibration * (modes.left[m] * 0.65 - modes.right[m] * 0.70);
                }
                let envelope =
                    f64::from(smooth((hit * 350.0) as f32) * smooth(((1.75 - hit) * 95.0) as f32));
                *frame = [
                    (mix[0] * envelope * 0.55) as f32,
                    (mix[1] * envelope * 0.50) as f32,
                ];
            }
            Ok(())
        })?;
    }

    let size = 2048;
    let mut transform = FractionalDft::new(size)?;
    let source: Vec<_> = (0..size)
        .map(|i| {
            let t = (i as f64 / size as f64 - 0.5) * 2.0;
            Complex64::from_polar((-8.0 * t * t).exp(), TAU * (15.0 * t + 34.0 * t * t))
        })
        .collect();
    let mut tiles = Vec::new();
    for order in [0.0, 0.20, 0.43, 0.65, 0.85, 1.0] {
        let mut result = vec![Complex64::default(); size];
        transform.apply(order, &source, &mut result)?;
        tiles.push(result);
    }
    sound("fractional-chirp-study.wav", 6.0, &mut |start, out| {
        for (i, frame) in out.iter_mut().enumerate() {
            let t = (start + i) as f64 / period;
            let page = t as usize % tiles.len();
            let pass = (t.fract() * 7.0).fract();
            let n = (pass * size as f64) as usize;
            let value = tiles[page][n];
            let gate = 0.27 * (std::f64::consts::PI * pass).sin().powi(2);
            *frame = [
                (value.re * gate) as f32,
                ((value.re * 0.70 + value.im * 0.40) * gate) as f32,
            ];
        }
        Ok(())
    })?;

    let equation = Equation::difference_product();
    save_json(&out.join("difference-product.json"), &equation)?;
    let path = out.join("difference-product.wav");
    render_equation(&path, &equation, rate, 157.0, 4.0)?;
    files.push(json!({"path": "difference-product.wav", "statistics": analysis::wav(&path)?}));
    let result = json!({"schema": SCHEMA, "experiment": "frontier_mathematics_01", "rate": rate, "seed": seed,
        "controls": metrics, "audio": files, "elapsed_seconds_including_io_and_analysis": started.elapsed().as_secs_f64(),
        "listening": "pending"});
    save_json(&out.join("manifest.json"), &result)?;
    Ok(result)
}

fn spacing_entropy(ratios: &[f64]) -> (f64, f64) {
    if ratios.len() < 3 {
        return (0.0, 1.0);
    }
    let diffs: Vec<f64> = ratios
        .windows(2)
        .map(|w| (w[1] - w[0]).max(1e-12))
        .collect();
    let sum: f64 = diffs.iter().sum();
    let entropy = -diffs
        .iter()
        .map(|&d| {
            let p = d / sum;
            p * p.ln()
        })
        .sum::<f64>();
    let step_ratios: Vec<f64> = diffs.windows(2).map(|w| w[1] / w[0]).collect();
    let mean_ratio = step_ratios.iter().sum::<f64>() / step_ratios.len().max(1) as f64;
    (entropy, mean_ratio)
}

pub fn suite_v2(out: &Path, rate: u32, seed: u64) -> Result<Value> {
    check_rate(rate)?;
    std::fs::create_dir(out)?;
    let started = Instant::now();
    let period = f64::from(rate);

    // 1. SpectralCascade: inviscid RK4 energy conservation + driven cascade vs linear control.
    let mut inviscid = SpectralCascade::new(rate, 110.0, 16, 1.0, 14.0, 0.0, 0.0)?;
    let mut init_shells = vec![Complex64::new(0.0, 0.0); 16];
    init_shells[0] = Complex64::new(0.45, 0.10);
    init_shells[1] = Complex64::new(0.28, -0.18);
    init_shells[2] = Complex64::new(0.12, 0.09);
    inviscid.set_shells(&init_shells)?;
    let start_energy = inviscid.energy();
    let mut max_rel_drift = 0.0f64;
    let inv_rate = 1.0 / period;
    for _ in 0..rate {
        inviscid.inviscid_rk4_step(inv_rate);
        let rel = (inviscid.energy() - start_energy).abs() / start_energy;
        max_rel_drift = max_rel_drift.max(rel);
    }
    let end_energy = inviscid.energy();

    let mut cascade_probe = SpectralCascade::new(rate, 110.0, 16, 1.04, 18.0, 1.4, 18.0)?;
    let mut linear_probe = SpectralCascade::new(rate, 110.0, 16, 1.04, 0.0, 1.4, 18.0)?;
    let mut cascade_peak = 0.0f32;
    let mut linear_peak = 0.0f32;
    let mut cascade_high_sum = 0.0f64;
    let mut linear_high_sum = 0.0f64;
    let probe_frames = rate as usize * 4;
    for i in 0..probe_frames {
        let t = i as f64 * inv_rate;
        let pulse = 1.0 + 0.35 * (TAU * 0.75 * t).sin();
        let f = [
            Complex64::new(2.2 * pulse, 0.4 * (TAU * 0.3 * t).cos()),
            Complex64::new(1.5 * (TAU * 0.45 * t).cos(), 0.7 * pulse),
        ];
        let s_c = cascade_probe.advance(f);
        let s_l = linear_probe.advance(f);
        cascade_peak = cascade_peak.max(s_c[0].abs()).max(s_c[1].abs());
        linear_peak = linear_peak.max(s_l[0].abs()).max(s_l[1].abs());
        cascade_high_sum += cascade_probe.high_shell_share();
        linear_high_sum += linear_probe.high_shell_share();
    }

    // 2. WavePacketField: focused vs dispersed L2 energy invariance and space-time concentration.
    let focused = WavePacketField::focused(rate, 110.0, 24, 1.5, 0.045)?;
    let dispersed = focused.dispersed(0.35, 1.7)?;
    let wp_frames = rate as usize * 3;
    let mut f_l2 = 0.0f64;
    let mut d_l2 = 0.0f64;
    let mut f_l4 = 0.0f64;
    let mut d_l4 = 0.0f64;
    let mut f_peak = 0.0f64;
    let mut d_peak = 0.0f64;
    for i in 0..wp_frames {
        let t = i as f64 * inv_rate;
        let sf = focused.sample(t);
        let sd = dispersed.sample(t);
        let ef = f64::from(sf[0]).powi(2) + f64::from(sf[1]).powi(2);
        let ed = f64::from(sd[0]).powi(2) + f64::from(sd[1]).powi(2);
        f_l2 += ef;
        d_l2 += ed;
        f_l4 += ef * ef;
        d_l4 += ed * ed;
        f_peak = f_peak.max(f64::from(sf[0].abs().max(sf[1].abs())));
        d_peak = d_peak.max(f64::from(sd[0].abs().max(sd[1].abs())));
    }
    let f_l2_e = f_l2 * inv_rate;
    let d_l2_e = d_l2 * inv_rate;
    let f_conc = (f_l4 * inv_rate) / (f_l2_e * f_l2_e).max(1e-30);
    let d_conc = (d_l4 * inv_rate) / (d_l2_e * d_l2_e).max(1e-30);

    // 3. SpectralCurve: 3-parameter algebraic density resonator vs linear harmonic control.
    let lambda = modular_bootstrap_lambda();
    let curve = SpectralCurve::new(1.0, lambda, 0.25, 20)?;
    let curve_ctrl = curve.harmonic_control();
    let (curve_entropy, curve_mean_ratio) = spacing_entropy(&curve.ratios);
    let (ctrl_entropy, ctrl_mean_ratio) = spacing_entropy(&curve_ctrl.ratios);

    // Export paired stereo float WAVs and run acoustic analysis on every output.
    let mut files = Vec::new();
    let mut sound = |name: &str,
                     seconds: f32,
                     fill: &mut dyn FnMut(usize, &mut [Stereo]) -> Result<()>|
     -> Result<()> {
        let path = out.join(name);
        write_sound(&path, rate, seconds, fill)?;
        files.push(json!({"path": name, "statistics": analysis::wav(&path)?}));
        Ok(())
    };

    for (name, coupling) in [
        ("cascade-turbulent.wav", 18.0),
        ("cascade-linear-control.wav", 0.0),
    ] {
        let mut sc = SpectralCascade::new(rate, 110.0, 16, 1.04, coupling, 1.4, 18.0)?;
        sound(name, 6.0, &mut |start, buf| {
            for (i, frame) in buf.iter_mut().enumerate() {
                let t = (start + i) as f64 / period;
                let swell = 0.65 + 0.35 * (TAU * 0.25 * t).sin();
                let gate = if t < 5.2 { 1.0 } else { 0.0 };
                let f = [
                    Complex64::new(2.1 * swell * gate, 0.45 * gate * (TAU * 0.4 * t).sin()),
                    Complex64::new(1.4 * gate * (TAU * 0.5 * t).cos(), 0.65 * swell * gate),
                ];
                let s = sc.advance(f);
                *frame = [s[0] * 0.72, s[1] * 0.72];
            }
            Ok(())
        })?;
    }

    let wp_gain = (0.88 / f_peak.max(d_peak).max(1.0)) as f32;
    for (name, field) in [
        ("wavepacket-focused.wav", &focused),
        ("wavepacket-dispersed-control.wav", &dispersed),
    ] {
        sound(name, 3.0, &mut |start, buf| {
            for (i, frame) in buf.iter_mut().enumerate() {
                let t = (start + i) as f64 / period;
                let s = field.sample(t);
                *frame = [s[0] * wp_gain, s[1] * wp_gain];
            }
            Ok(())
        })?;
    }

    for (name, spec) in [
        ("spectral-curve-resonator.wav", &curve),
        ("spectral-curve-control.wav", &curve_ctrl),
    ] {
        sound(name, 5.0, &mut |start, buf| {
            for (i, frame) in buf.iter_mut().enumerate() {
                let t = (start + i) as f64 / period;
                let hit = t % 1.25;
                let root = [110.0, 138.59, 164.81, 98.0][(t / 1.25) as usize % 4];
                let mut mix = [0.0f64; 2];
                for (m, (&ratio, &w)) in spec.ratios.iter().zip(&spec.weights).enumerate() {
                    let hz = root * ratio;
                    if hz >= period * 0.45 {
                        continue;
                    }
                    let vib = (TAU * hz * hit).sin() * (-hit * (1.8 + 0.25 * m as f64)).exp();
                    let s = vib * w;
                    if m % 2 == 0 {
                        mix[0] += s;
                        mix[1] += s * 0.72;
                    } else {
                        mix[0] += s * 0.72;
                        mix[1] += s;
                    }
                }
                let env =
                    f64::from(smooth((hit * 300.0) as f32) * smooth(((1.25 - hit) * 80.0) as f32));
                *frame = [(mix[0] * env * 0.85) as f32, (mix[1] * env * 0.85) as f32];
            }
            Ok(())
        })?;
    }

    let result = json!({
        "schema": SCHEMA,
        "experiment": "frontier_mathematics_02",
        "rate": rate,
        "seed": seed,
        "controls": {
            "spectral_cascade": {
                "shells": 16,
                "inviscid_start_energy": start_energy,
                "inviscid_end_energy": end_energy,
                "inviscid_max_relative_energy_drift": max_rel_drift,
                "driven_mean_high_shell_share": cascade_high_sum / probe_frames as f64,
                "linear_control_mean_high_shell_share": linear_high_sum / probe_frames as f64,
                "driven_peak": cascade_peak,
                "linear_control_peak": linear_peak
            },
            "wave_packet_field": {
                "packets": focused.packets.len(),
                "focused_l2_energy": f_l2_e,
                "dispersed_l2_energy": d_l2_e,
                "relative_l2_diff": (f_l2_e - d_l2_e).abs() / f_l2_e.max(1e-30),
                "focused_peak": f_peak,
                "dispersed_peak": d_peak,
                "peak_focusing_ratio": f_peak / d_peak.max(1e-30),
                "focused_l4_over_l2_sq": f_conc,
                "dispersed_l4_over_l2_sq": d_conc,
                "concentration_ratio": f_conc / d_conc.max(1e-30)
            },
            "spectral_curve": {
                "modular_bootstrap_lambda": lambda,
                "modes": curve.ratios.len(),
                "curve_spacing_entropy": curve_entropy,
                "control_spacing_entropy": ctrl_entropy,
                "curve_mean_step_ratio": curve_mean_ratio,
                "control_mean_step_ratio": ctrl_mean_ratio,
                "max_ratio": curve.ratios.last().copied().unwrap_or(1.0)
            }
        },
        "audio": files,
        "elapsed_seconds_including_io_and_analysis": started.elapsed().as_secs_f64(),
        "listening": "pending"
    });
    save_json(&out.join("manifest.json"), &result)?;
    Ok(result)
}
