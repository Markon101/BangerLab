//! ATLAS: Comparative computational musicology, pitch-graph Laplacian topology,
//! and inverse spectral-curve mathematical reconstruction.
use crate::{
    dsp::smooth,
    frontier::{self, primitives::SpectralCurve},
    music::Score,
    require, Result, SCHEMA,
};
use hound::{SampleFormat, WavReader};
use rustfft::{num_complex::Complex64, FftPlanner};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, f64::consts::TAU, path::Path};

const INV_FFT: usize = 2048;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InverseSpectrumReport {
    pub schema: u32,
    pub source_sample_rate: u32,
    pub source_frames: u32,
    pub detected_root_hz: f64,
    pub recovered_root_hz: f64,
    pub recovered_gap: f64,
    pub recovered_cutoff: f64,
    pub recovered_curvature: f64,
    pub recovered_tilt: f64,
    pub spectral_curve_lsd_db: f64,
    pub harmonic_control_lsd_db: f64,
    pub lsd_improvement_db: f64,
    pub recovered_ratios: Vec<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reconstructed_wav: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScoreTopologyReport {
    pub schema: u32,
    pub active_pitch_classes: usize,
    pub total_transitions: usize,
    pub eigenvalues: Vec<f64>,
    pub fiedler_connectivity: f64,
    pub spectral_gap: f64,
    pub directed_asymmetry: f64,
    pub transition_entropy_bits: f64,
    pub self_loop_ratio: f64,
}

fn read_mono(path: &Path) -> Result<(u32, u32, Vec<f64>)> {
    let mut reader = WavReader::open(path)?;
    let spec = reader.spec();
    require(
        (1..=2).contains(&spec.channels) && spec.sample_rate > 0,
        "ATLAS expects mono or stereo WAV",
    )?;
    let frames = reader.duration();
    require(frames > 0, "empty WAV")?;
    let mut mono = Vec::with_capacity(frames as usize);
    let mut lane = 0u16;
    let mut acc = 0.0f64;
    if spec.sample_format == SampleFormat::Float {
        for x in reader.samples::<f32>() {
            let v = f64::from(x?);
            require(v.is_finite(), "nonfinite sample in WAV")?;
            acc += v;
            lane += 1;
            if lane == spec.channels {
                mono.push(acc / f64::from(spec.channels));
                acc = 0.0;
                lane = 0;
            }
        }
    } else {
        let scale = 2.0f64.powi(i32::from(spec.bits_per_sample) - 1);
        for x in reader.samples::<i32>() {
            acc += f64::from(x?) / scale;
            lane += 1;
            if lane == spec.channels {
                mono.push(acc / f64::from(spec.channels));
                acc = 0.0;
                lane = 0;
            }
        }
    }
    Ok((spec.sample_rate, frames, mono))
}

fn mean_power_spectrum(mono: &[f64], rate: u32) -> Vec<f64> {
    let bins = INV_FFT / 2 + 1;
    let hann: Vec<f64> = (0..INV_FFT)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / INV_FFT as f64).cos())
        .collect();
    let fft = FftPlanner::new().plan_fft_forward(INV_FFT);
    let mut scratch = vec![Complex64::default(); fft.get_inplace_scratch_len()];
    let mut buf = vec![Complex64::default(); INV_FFT];
    let hop_base = INV_FFT / 2;
    let hop = if mono.len() > hop_base * 512 {
        (mono.len() / 512).max(hop_base)
    } else {
        hop_base
    };
    let mut power = vec![0.0f64; bins];
    let mut windows = 0usize;
    let mut pos = 0usize;
    while pos < mono.len() {
        let end = (pos + INV_FFT).min(mono.len());
        let len = end - pos;
        for i in 0..len {
            buf[i] = Complex64::new(mono[pos + i] * hann[i], 0.0);
        }
        buf[len..].fill(Complex64::default());
        fft.process_with_scratch(&mut buf, &mut scratch);
        for (i, dst) in power.iter_mut().enumerate().skip(1) {
            *dst += buf[i].norm_sqr();
        }
        windows += 1;
        if pos + INV_FFT >= mono.len() {
            break;
        }
        pos += hop;
    }
    let scale = 1.0 / windows.max(1) as f64 / f64::from(rate.max(1));
    for p in &mut power {
        *p *= scale;
    }
    power
}

fn detect_root_hz(power: &[f64], bin_hz: f64) -> f64 {
    let lo_bin = ((40.0 / bin_hz).ceil() as usize).max(2);
    let hi_bin = ((800.0 / bin_hz).floor() as usize).min(power.len() - 2);
    let max_p = power[lo_bin..=hi_bin]
        .iter()
        .copied()
        .fold(0.0f64, f64::max);
    // Pick the lowest strong local peak (fundamental candidate even for inharmonic spectra).
    for k in lo_bin..=hi_bin {
        if power[k] >= max_p * 0.28 && power[k] >= power[k - 1] && power[k] >= power[k + 1] {
            return k as f64 * bin_hz;
        }
    }
    (lo_bin..=hi_bin)
        .max_by(|&a, &b| power[a].total_cmp(&power[b]))
        .map_or(110.0, |k| k as f64 * bin_hz)
}

fn lsd_against_target(
    target_log: &[f64],
    lo_bin: usize,
    hi_bin: usize,
    bin_hz: f64,
    root_hz: f64,
    ratios: &[f64],
    tilt: f64,
) -> f64 {
    let mut model = vec![0.0f64; hi_bin + 1];
    for &r in ratios {
        let f = root_hz * r;
        let k_center = f / bin_hz;
        let k0 = (k_center - 4.0).floor().max(lo_bin as f64) as usize;
        let k1 = (k_center + 4.0).ceil().min(hi_bin as f64) as usize;
        if k0 > hi_bin || k1 < lo_bin {
            continue;
        }
        let amp_sq = r.powf(-2.0 * tilt);
        for (k, dst) in model.iter_mut().enumerate().take(k1 + 1).skip(k0) {
            let d = (k as f64 - k_center) / 0.90;
            *dst += amp_sq * (-0.5 * d * d).exp();
        }
    }
    let peak = model[lo_bin..=hi_bin]
        .iter()
        .copied()
        .fold(0.0f64, f64::max)
        .max(1e-18);
    let floor = peak * 1e-4;
    let count = (hi_bin - lo_bin + 1) as f64;
    let mut m_log = Vec::with_capacity(hi_bin - lo_bin + 1);
    let mut sum = 0.0;
    for &p in &model[lo_bin..=hi_bin] {
        let v = 10.0 * (p + floor).log10();
        sum += v;
        m_log.push(v);
    }
    let mean = sum / count;
    let mse = m_log
        .iter()
        .zip(&target_log[lo_bin..=hi_bin])
        .map(|(&a, &b)| ((a - mean) - b).powi(2))
        .sum::<f64>()
        / count;
    mse.sqrt()
}

pub fn invert_spectrum(wav_path: &Path, out_wav: Option<&Path>) -> Result<InverseSpectrumReport> {
    let (rate, frames, mono) = read_mono(wav_path)?;
    let power = mean_power_spectrum(&mono, rate);
    let bin_hz = f64::from(rate) / INV_FFT as f64;
    let lo_bin = ((35.0 / bin_hz).ceil() as usize).max(2);
    let peak_power = power[lo_bin..]
        .iter()
        .copied()
        .fold(0.0f64, f64::max)
        .max(1e-18);
    let active_hi = power
        .iter()
        .rposition(|&p| p >= peak_power * 1e-4)
        .unwrap_or(lo_bin + 64);
    let hi_bin = active_hi
        .max((2500.0 / bin_hz).ceil() as usize)
        .min((8000.0 / bin_hz).floor() as usize)
        .min(power.len() - 1);
    require(hi_bin > lo_bin + 8, "insufficient bandwidth for inversion")?;

    let target_floor = peak_power * 1e-4;
    let count = (hi_bin - lo_bin + 1) as f64;
    let mut target_log = vec![0.0; hi_bin + 1];
    let mut sum = 0.0;
    for k in lo_bin..=hi_bin {
        let v = 10.0 * (power[k] + target_floor).log10();
        target_log[k] = v;
        sum += v;
    }
    let mean = sum / count;
    for v in &mut target_log[lo_bin..=hi_bin] {
        *v -= mean;
    }

    let detected_root = detect_root_hz(&power, bin_hz);
    const MODES: usize = 20;
    let harmonic_ratios: Vec<f64> = (1..=MODES).map(|m| m as f64).collect();

    // 1. Optimize matched harmonic-series control over (root_scale, tilt).
    let mut best_harm_lsd = f64::INFINITY;
    for rs in [0.95, 0.98, 1.0, 1.02, 1.05] {
        for ti in 0..=8 {
            let tilt = 0.2 + 0.2 * ti as f64;
            let lsd = lsd_against_target(
                &target_log,
                lo_bin,
                hi_bin,
                bin_hz,
                detected_root * rs,
                &harmonic_ratios,
                tilt,
            );
            best_harm_lsd = best_harm_lsd.min(lsd);
        }
    }

    // 2. Multi-start coarse grid over SpectralCurve (root_scale, cutoff, curvature, tilt).
    let mut best_params = (1.0f64, 8.0f64, 0.25f64, 0.9f64);
    let mut best_lsd = f64::INFINITY;
    for rs in [0.95, 0.98, 1.0, 1.02, 1.05] {
        for cutoff in [3.0, 5.0, 7.5, 9.1266, 11.5, 15.0] {
            for curv in [-0.7, -0.2, 0.25, 0.7] {
                let curve = SpectralCurve::new(1.0, cutoff, curv, MODES)?;
                for tilt in [0.4, 0.8, 1.2, 1.6] {
                    let lsd = lsd_against_target(
                        &target_log,
                        lo_bin,
                        hi_bin,
                        bin_hz,
                        detected_root * rs,
                        &curve.ratios,
                        tilt,
                    );
                    if lsd < best_lsd {
                        best_lsd = lsd;
                        best_params = (rs, cutoff, curv, tilt);
                    }
                }
            }
        }
    }

    // 3. Deterministic coordinate refinement around the best grid cell.
    let mut steps = [0.015, 0.8, 0.2, 0.15];
    for _ in 0..4 {
        for dim in 0..4 {
            for sign in [-1.0, 1.0] {
                let mut cand = best_params;
                match dim {
                    0 => cand.0 = (cand.0 + sign * steps[0]).clamp(0.90, 1.10),
                    1 => cand.1 = (cand.1 + sign * steps[1]).clamp(1.5, 24.0),
                    2 => cand.2 = (cand.2 + sign * steps[2]).clamp(-1.4, 1.4),
                    _ => cand.3 = (cand.3 + sign * steps[3]).clamp(0.1, 2.5),
                }
                let curve = SpectralCurve::new(1.0, cand.1, cand.2, MODES)?;
                let lsd = lsd_against_target(
                    &target_log,
                    lo_bin,
                    hi_bin,
                    bin_hz,
                    detected_root * cand.0,
                    &curve.ratios,
                    cand.3,
                );
                if lsd < best_lsd {
                    best_lsd = lsd;
                    best_params = cand;
                }
            }
        }
        for s in &mut steps {
            *s *= 0.5;
        }
    }

    let recovered_root = detected_root * best_params.0;
    let recovered_curve = SpectralCurve::new(1.0, best_params.1, best_params.2, MODES)?;
    let reconstructed_wav = if let Some(out) = out_wav {
        let period = f64::from(rate);
        let weights: Vec<f64> = recovered_curve
            .ratios
            .iter()
            .map(|r| r.powf(-best_params.3))
            .collect();
        let w_sum: f64 = weights.iter().sum::<f64>().max(1e-12);
        frontier::write_sound(out, rate, 4.0, |start, buf| {
            for (i, frame) in buf.iter_mut().enumerate() {
                let t = (start + i) as f64 / period;
                let hit = t % 1.0;
                let mut mix = [0.0f64; 2];
                for (m, (&r, &w)) in recovered_curve.ratios.iter().zip(&weights).enumerate() {
                    let hz = recovered_root * r;
                    if hz >= period * 0.45 {
                        continue;
                    }
                    let vib = (TAU * hz * hit).sin() * (-hit * (1.8 + 0.2 * m as f64)).exp();
                    let s = vib * (w / w_sum);
                    if m % 2 == 0 {
                        mix[0] += s;
                        mix[1] += s * 0.74;
                    } else {
                        mix[0] += s * 0.74;
                        mix[1] += s;
                    }
                }
                let env =
                    f64::from(smooth((hit * 240.0) as f32) * smooth(((1.0 - hit) * 60.0) as f32));
                *frame = [(mix[0] * env * 0.85) as f32, (mix[1] * env * 0.85) as f32];
            }
            Ok(())
        })?;
        Some(out.display().to_string())
    } else {
        None
    };

    Ok(InverseSpectrumReport {
        schema: SCHEMA,
        source_sample_rate: rate,
        source_frames: frames,
        detected_root_hz: detected_root,
        recovered_root_hz: recovered_root,
        recovered_gap: 1.0,
        recovered_cutoff: best_params.1,
        recovered_curvature: best_params.2,
        recovered_tilt: best_params.3,
        spectral_curve_lsd_db: best_lsd,
        harmonic_control_lsd_db: best_harm_lsd,
        lsd_improvement_db: best_harm_lsd - best_lsd,
        recovered_ratios: recovered_curve.ratios,
        reconstructed_wav,
    })
}

fn jacobi_eigenvalues(mut mat: Vec<Vec<f64>>) -> Result<Vec<f64>> {
    let n = mat.len();
    if n == 0 {
        return Ok(Vec::new());
    }
    if n == 1 {
        return Ok(vec![mat[0][0]]);
    }
    for _ in 0..48 {
        let mut peak = 0.0f64;
        for p in 0..n {
            for q in (p + 1)..n {
                let z = mat[p][q];
                peak = peak.max(z.abs());
                if z.abs() < 1e-13 {
                    continue;
                }
                let theta = 0.5 * (2.0 * z).atan2(mat[q][q] - mat[p][p]);
                let (s, c) = theta.sin_cos();
                let a = mat[p][p];
                let b = mat[q][q];
                mat[p][p] = c * c * a - 2.0 * s * c * z + s * s * b;
                mat[q][q] = s * s * a + 2.0 * s * c * z + c * c * b;
                mat[p][q] = 0.0;
                mat[q][p] = 0.0;
                for k in 0..n {
                    if k != p && k != q {
                        let x = mat[k][p];
                        let y = mat[k][q];
                        mat[k][p] = c * x - s * y;
                        mat[k][q] = s * x + c * y;
                        mat[p][k] = mat[k][p];
                        mat[q][k] = mat[k][q];
                    }
                }
            }
        }
        if peak < 1e-12 {
            break;
        }
    }
    let mut vals: Vec<f64> = (0..n).map(|i| mat[i][i].clamp(0.0, 2.0)).collect();
    vals.sort_by(f64::total_cmp);
    Ok(vals)
}

pub fn analyze_topology(score: &Score) -> Result<ScoreTopologyReport> {
    score.validate()?;
    let mut w = [[0.0f64; 12]; 12];
    let mut active = [false; 12];
    let mut total_transitions = 0usize;
    let mut self_loops = 0usize;
    let mut pair_counts: HashMap<(u8, u8), usize> = HashMap::new();

    for t in &score.tracks {
        if t.instrument.kind.percussion() || t.notes.len() < 2 {
            continue;
        }
        for win in t.notes.windows(2) {
            let a = usize::from(win[0].pitch.midi % 12);
            let b = usize::from(win[1].pitch.midi % 12);
            active[a] = true;
            active[b] = true;
            w[a][b] += 1.0;
            total_transitions += 1;
            if a == b {
                self_loops += 1;
            }
            *pair_counts.entry((a as u8, b as u8)).or_insert(0) += 1;
        }
    }

    let nodes: Vec<usize> = (0..12).filter(|&i| active[i]).collect();
    let k = nodes.len();
    let mut sym = vec![vec![0.0f64; k]; k];
    let mut deg = vec![0.0f64; k];
    let mut asym_sq = 0.0f64;
    let mut norm_sq = 0.0f64;

    for (i, &ni) in nodes.iter().enumerate() {
        for (j, &nj) in nodes.iter().enumerate() {
            let s = 0.5 * (w[ni][nj] + w[nj][ni]);
            sym[i][j] = s;
            deg[i] += s;
            asym_sq += (w[ni][nj] - w[nj][ni]).powi(2);
            norm_sq += w[ni][nj].powi(2);
        }
    }

    let mut lap = vec![vec![0.0f64; k]; k];
    for i in 0..k {
        for j in 0..k {
            let base = if i == j { 1.0 } else { 0.0 };
            let denom = (deg[i] * deg[j]).sqrt();
            lap[i][j] = if denom > 1e-12 {
                base - sym[i][j] / denom
            } else {
                base
            };
        }
    }

    let eigenvalues = jacobi_eigenvalues(lap)?;
    let fiedler_connectivity = eigenvalues.get(1).copied().unwrap_or(0.0);
    let max_ev = eigenvalues.last().copied().unwrap_or(1.0);
    let spectral_gap = if max_ev > 1e-12 {
        fiedler_connectivity / max_ev
    } else {
        0.0
    };
    let directed_asymmetry = if norm_sq > 1e-12 {
        (asym_sq / (4.0 * norm_sq)).sqrt().clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut counts: Vec<usize> = pair_counts.into_values().collect();
    counts.sort_unstable();
    let n_f = total_transitions.max(1) as f64;
    let transition_entropy_bits = if total_transitions == 0 {
        0.0
    } else {
        -counts
            .into_iter()
            .map(|c| {
                let p = c as f64 / n_f;
                p * p.ln() / std::f64::consts::LN_2
            })
            .sum::<f64>()
    };
    let self_loop_ratio = if total_transitions > 0 {
        self_loops as f64 / total_transitions as f64
    } else {
        0.0
    };

    Ok(ScoreTopologyReport {
        schema: SCHEMA,
        active_pitch_classes: k,
        total_transitions,
        eigenvalues,
        fiedler_connectivity,
        spectral_gap,
        directed_asymmetry,
        transition_entropy_bits,
        self_loop_ratio,
    })
}
