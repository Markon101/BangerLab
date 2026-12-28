//! Native 3D Acoustic World, Sympathetic Modal Chamber, FFT Tail Listener,
//! and Autonomous Spectral Mixing Desk for BangerLab Afterglow.

use crate::{
    check_rate,
    dsp::{MasterGlue, Stereo},
    export, load_json,
    music::Score,
    require,
    rng::{derive, Rng},
    save_json, Result,
};
use rustfft::{
    num_complex::{Complex32, Complex64},
    FftPlanner,
};
use serde::{Deserialize, Serialize};
use std::{
    f64::consts::{FRAC_PI_4, PI, TAU},
    path::Path,
};

const CHAMBER_MODES: usize = 24;
const CHAMBER_FDN_LINES: usize = 4;
const TAIL_FFT_SIZE: usize = 8192;
const DESK_STFT_SIZE: usize = 2048;
const DESK_HOP_SIZE: usize = 512;
const HEAD_RADIUS_M: f64 = 0.0875;
const SPEED_OF_SOUND_MPS: f64 = 343.0;
const LN_1000: f64 = 6.907_755_278_982_137;

/// Musical harmonic, pentatonic, and upper-extension ratios spanning 1..8x root.
const MODAL_BASE_RATIOS: [f64; CHAMBER_MODES] = [
    1.0,
    1.125,
    4.0 / 3.0,
    1.5,
    1.6875,
    2.0,
    2.25,
    2.5,
    8.0 / 3.0,
    3.0,
    3.375,
    3.5,
    3.75,
    4.0,
    4.5,
    5.0,
    16.0 / 3.0,
    5.625,
    6.0,
    6.5,
    6.75,
    7.0,
    7.5,
    8.0,
];

#[inline]
fn flush_f64(x: f64) -> f64 {
    if x.abs() < 1e-30 {
        0.0
    } else {
        x
    }
}

#[inline]
fn flush_f32(x: f32) -> f32 {
    if x.abs() < 1e-20 {
        0.0
    } else {
        x
    }
}

#[inline]
fn pole_f64(hz: f64, rate: f64) -> f64 {
    let cut = hz.clamp(1.0, rate * 0.44);
    1.0 - (-TAU * cut / rate).exp()
}

#[inline]
fn smoothstep_f32(x: f32) -> f32 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn sanitize_sample(x: f32) -> f64 {
    if x.is_finite() {
        f64::from(x).clamp(-16.0, 16.0)
    } else {
        0.0
    }
}

#[inline]
fn read_ring_linear_f64(buf: &[f64], cursor: usize, delay: f64) -> f64 {
    let len = buf.len();
    let d = delay.clamp(1.0, (len - 3) as f64);
    let i0 = d.floor() as usize;
    let frac = d - i0 as f64;
    let idx0 = (cursor + len - i0) % len;
    let idx1 = if idx0 == 0 { len - 1 } else { idx0 - 1 };
    let a = buf[idx0];
    let b = buf[idx1];
    a + (b - a) * frac
}

#[inline]
fn read_ring_cubic_f64(buf: &[f64], cursor: usize, delay: f64) -> f64 {
    let len = buf.len();
    let d = delay.clamp(2.0, (len - 4) as f64);
    let i0 = d.floor() as usize;
    let t = d - i0 as f64;
    let idx0 = (cursor + len - i0) % len;
    let idx_m1 = if idx0 + 1 == len { 0 } else { idx0 + 1 };
    let idx1 = if idx0 == 0 { len - 1 } else { idx0 - 1 };
    let idx2 = if idx1 == 0 { len - 1 } else { idx1 - 1 };

    let ym1 = buf[idx_m1];
    let y0 = buf[idx0];
    let y1 = buf[idx1];
    let y2 = buf[idx2];

    let c0 = y0;
    let c1 = 0.5 * (y1 - ym1);
    let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * t + c2) * t + c1) * t + c0
}

// ============================================================================
// 1. Sympathetic Modal Chamber (24-mode f64 resonator + modulated stereo FDN)
// ============================================================================

/// Continuous, deterministic, strictly causal `f64`-state 24-mode sympathetic
/// resonant cavity paired with a subtle modulated 4-line Walsh-Hadamard FDN
/// stereo shimmer tail.
pub struct ModalChamber {
    rate: f64,
    max_mode_hz: f64,
    retune_alpha: f64,
    weirdness: f64,
    // Per-mode deterministic seed offsets
    jitter_signed: [f64; CHAMBER_MODES],
    base_weight: [f64; CHAMBER_MODES],
    // Per-mode resonator parameters & state (coupled-form orthogonal rotation)
    cur_freq: [f64; CHAMBER_MODES],
    target_freq: [f64; CHAMBER_MODES],
    rot_c: [f64; CHAMBER_MODES],
    rot_s: [f64; CHAMBER_MODES],
    decay: [f64; CHAMBER_MODES],
    in_gain: [f64; CHAMBER_MODES],
    cur_weight: [f64; CHAMBER_MODES],
    target_weight: [f64; CHAMBER_MODES],
    gain_l: [f64; CHAMBER_MODES],
    gain_r: [f64; CHAMBER_MODES],
    quad_c: [f64; CHAMBER_MODES],
    quad_s: [f64; CHAMBER_MODES],
    u: [f64; CHAMBER_MODES],
    v: [f64; CHAMBER_MODES],
    // Subtle modulated 4-line FDN shimmer tail
    fdn_lines: [Vec<f64>; CHAMBER_FDN_LINES],
    fdn_base_delay: [f64; CHAMBER_FDN_LINES],
    fdn_cursor: [usize; CHAMBER_FDN_LINES],
    fdn_decay: [f64; CHAMBER_FDN_LINES],
    fdn_damp: [f64; CHAMBER_FDN_LINES],
    fdn_damp_coeff: f64,
    fdn_hpf: [f64; CHAMBER_FDN_LINES],
    fdn_hpf_coeff: f64,
    fdn_lfo_phase: [f64; CHAMBER_FDN_LINES],
    fdn_lfo_inc: [f64; CHAMBER_FDN_LINES],
    fdn_mod_depth: f64,
    // Gentle DC blocker on cavity output
    dc_coeff: f64,
    dc_lp: [f64; 2],
}

impl ModalChamber {
    /// Creates a new 24-mode sympathetic resonant cavity tuned to `root_hz`.
    /// Mode frequencies span `1..8x root_hz` (guarded strictly `< 0.35 * rate`),
    /// with physical stiffness/inharmonicity controlled by `weirdness` in `0..1`
    /// and bounded physical damping (`T60` in `1.6..4.8s`).
    pub fn new(rate: u32, root_hz: f64, weirdness: f32, seed: u64) -> Self {
        let rate_f = f64::from(rate.clamp(8_000, 192_000));
        let max_mode_hz = 0.349 * rate_f;
        let w = if weirdness.is_finite() {
            f64::from(weirdness.clamp(0.0, 1.0))
        } else {
            0.0
        };
        let root = if root_hz.is_finite() && root_hz > 1.0 {
            root_hz.clamp(24.0, max_mode_hz * 0.9)
        } else {
            110.0
        };

        let mut rng = Rng::new(derive(seed, &[0x4d4f_4441_4c43_4841]));
        let mut jitter_signed = [0.0; CHAMBER_MODES];
        let mut base_weight = [0.0; CHAMBER_MODES];
        let mut decay = [0.0; CHAMBER_MODES];
        let mut in_gain = [0.0; CHAMBER_MODES];
        let mut gain_l = [0.0; CHAMBER_MODES];
        let mut gain_r = [0.0; CHAMBER_MODES];
        let mut quad_c = [1.0; CHAMBER_MODES];
        let mut quad_s = [0.0; CHAMBER_MODES];

        for m in 0..CHAMBER_MODES {
            jitter_signed[m] = f64::from(rng.signed());
            let r = MODAL_BASE_RATIOS[m];
            let hi_frac = (r.ln() / 8.0_f64.ln()).clamp(0.0, 1.0);
            let t60_jitter = f64::from(rng.signed()) * 0.30;
            // Lower modes sustain ~4.2..4.8s; upper modes damp physically toward ~1.6..2.2s.
            let t60 = (4.6 - 2.75 * hi_frac.powf(0.85) + t60_jitter).clamp(1.6, 4.8);
            let dec = (-LN_1000 / (t60 * rate_f)).exp();
            decay[m] = dec;
            // Bounded excitation coupling: steady-state resonant gain is strictly bounded.
            in_gain[m] = (1.0 - dec) * (4.2 + 1.8 * (1.0 - hi_frac));

            // Natural spectral rolloff favoring musical core & sympathetic upper shimmer.
            let is_harmonic = (r - r.round()).abs() < 1e-6;
            let harm_boost = if is_harmonic { 1.15 } else { 0.85 };
            base_weight[m] = harm_boost / r.powf(0.58);

            // Azimuth taps: low modes sit narrower near center, upper harmonics spread wide.
            let spread = 0.22 + 0.66 * (m as f64 / (CHAMBER_MODES - 1) as f64);
            let side_sign = if m % 2 == 0 { -1.0 } else { 1.0 };
            let pan = (side_sign * spread * (0.76 + 0.24 * f64::from(rng.unit()))).clamp(-0.92, 0.92);
            let angle = (pan + 1.0) * FRAC_PI_4;
            gain_l[m] = angle.cos();
            gain_r[m] = angle.sin();

            // Delicate quadrature stereo shimmer on upper modes, phase-locked on low modes.
            let q_angle = side_sign * 0.20 * hi_frac;
            let (qs, qc) = q_angle.sin_cos();
            quad_c[m] = qc;
            quad_s[m] = qs;
        }

        // Normalize base weights so aggregate 24-mode gain is balanced.
        let w_sum: f64 = base_weight.iter().sum();
        let norm = 2.6 / w_sum.max(1e-9);
        for bw in &mut base_weight {
            *bw *= norm;
        }

        let (freqs, weights) =
            Self::compute_targets(root, None, w, max_mode_hz, &jitter_signed, &base_weight);
        let mut rot_c = [1.0; CHAMBER_MODES];
        let mut rot_s = [0.0; CHAMBER_MODES];
        for m in 0..CHAMBER_MODES {
            let (s, c) = (TAU * freqs[m] / rate_f).sin_cos();
            rot_c[m] = c;
            rot_s[m] = s;
        }

        // 4-line modulated orthogonal Hadamard FDN shimmer tail.
        let mut fdn_rng = Rng::new(derive(seed, &[0x4644_4e53_4849_4d4d]));
        const FDN_MS: [f64; CHAMBER_FDN_LINES] = [29.3, 37.1, 43.7, 53.3];
        const FDN_LFO_HZ: [f64; CHAMBER_FDN_LINES] = [0.23, 0.31, 0.41, 0.53];
        let fdn_mod_depth = (0.00045 * rate_f).max(0.5);
        let pad = (fdn_mod_depth.ceil() as usize) + 8;
        let fdn_t60 = 2.3 + 1.1 * w;
        let fdn_base_delay = FDN_MS.map(|ms| (ms * 0.001 * rate_f).max(16.0));
        let fdn_lines = fdn_base_delay.map(|d| vec![0.0; d.ceil() as usize + pad]);
        let fdn_decay = fdn_base_delay.map(|d| (-LN_1000 * d / (fdn_t60 * rate_f)).exp());
        let fdn_lfo_phase = std::array::from_fn(|_| f64::from(fdn_rng.unit()));
        let fdn_lfo_inc = FDN_LFO_HZ.map(|hz| hz / rate_f);

        Self {
            rate: rate_f,
            max_mode_hz,
            retune_alpha: 1.0 - (-1.0 / (0.085 * rate_f)).exp(),
            weirdness: w,
            jitter_signed,
            base_weight,
            cur_freq: freqs,
            target_freq: freqs,
            rot_c,
            rot_s,
            decay,
            in_gain,
            cur_weight: weights,
            target_weight: weights,
            gain_l,
            gain_r,
            quad_c,
            quad_s,
            u: [0.0; CHAMBER_MODES],
            v: [0.0; CHAMBER_MODES],
            fdn_lines,
            fdn_base_delay,
            fdn_cursor: [0; CHAMBER_FDN_LINES],
            fdn_decay,
            fdn_damp: [0.0; CHAMBER_FDN_LINES],
            fdn_damp_coeff: pole_f64(5400.0, rate_f),
            fdn_hpf: [0.0; CHAMBER_FDN_LINES],
            fdn_hpf_coeff: pole_f64(145.0, rate_f),
            fdn_lfo_phase,
            fdn_lfo_inc,
            fdn_mod_depth,
            dc_coeff: pole_f64(14.0, rate_f),
            dc_lp: [0.0; 2],
        }
    }

    fn compute_targets(
        root_hz: f64,
        accent_hz: Option<f64>,
        weirdness: f64,
        max_mode_hz: f64,
        jitter_signed: &[f64; CHAMBER_MODES],
        base_weight: &[f64; CHAMBER_MODES],
    ) -> ([f64; CHAMBER_MODES], [f64; CHAMBER_MODES]) {
        let stiffness_b = 0.0002 + 0.0046 * weirdness * weirdness;
        let detune_cents = 2.2 + 34.0 * weirdness;
        let mut freqs = [0.0; CHAMBER_MODES];
        let mut weights = [0.0; CHAMBER_MODES];

        for m in 0..CHAMBER_MODES {
            let r = MODAL_BASE_RATIOS[m];
            let stretch = (1.0 + stiffness_b * (r * r - 1.0).max(0.0)).sqrt();
            let detune = 2.0_f64.powf(jitter_signed[m] * detune_cents / 1200.0);
            let mut f = root_hz * r * stretch * detune;
            let mut fold_atten = 1.0;
            while f >= max_mode_hz && f > 40.0 {
                f *= 0.5;
                fold_atten *= 0.72;
            }
            freqs[m] = f.clamp(20.0, max_mode_hz);
            weights[m] = base_weight[m] * fold_atten;
        }

        if let Some(ahz) = accent_hz {
            if ahz.is_finite() && ahz > 20.0 && ahz < max_mode_hz {
                // Sympathetically emphasize modes aligned with accent_hz or its octaves/fifth.
                let targets = [ahz * 0.5, ahz, ahz * 1.5, ahz * 2.0, ahz * 3.0];
                let mut closest_idx = None;
                let mut closest_dist = f64::INFINITY;
                for m in 0..CHAMBER_MODES {
                    let mut best_semitones = f64::INFINITY;
                    for &t in &targets {
                        if t > 20.0 && t < max_mode_hz {
                            let st = (12.0 * (freqs[m] / t).log2()).abs();
                            if st < best_semitones {
                                best_semitones = st;
                            }
                        }
                    }
                    let boost = 1.0 + 0.45 * (-0.5 * (best_semitones / 1.25).powi(2)).exp();
                    weights[m] *= boost;

                    let dist_direct = (12.0 * (freqs[m] / ahz).log2()).abs();
                    if dist_direct < closest_dist {
                        closest_dist = dist_direct;
                        closest_idx = Some(m);
                    }
                }
                // Gently nudge the nearest upper mode toward the accent pitch.
                if let Some(idx) = closest_idx {
                    if idx > 0 && closest_dist < 2.5 {
                        freqs[idx] = (freqs[idx] * 0.65 + ahz * 0.35).clamp(20.0, max_mode_hz);
                    }
                }
            }
        }

        (freqs, weights)
    }

    /// Smoothly updates target mode frequencies and weights across subsequent samples
    /// without clicks or stored-energy jumps.
    pub fn retune_gently(&mut self, root_hz: f64, accent_hz: Option<f64>, weirdness: f32) {
        let w = if weirdness.is_finite() {
            f64::from(weirdness.clamp(0.0, 1.0))
        } else {
            self.weirdness
        };
        let root = if root_hz.is_finite() && root_hz > 1.0 {
            root_hz.clamp(24.0, self.max_mode_hz * 0.9)
        } else {
            self.target_freq[0].clamp(24.0, self.max_mode_hz * 0.9)
        };
        self.weirdness = w;
        let (freqs, weights) = Self::compute_targets(
            root,
            accent_hz,
            w,
            self.max_mode_hz,
            &self.jitter_signed,
            &self.base_weight,
        );
        self.target_freq = freqs;
        self.target_weight = weights;
    }

    /// Advances chamber state continuously and writes bounded stereo output into `out`.
    /// Bit-identical whether called on one contiguous block or split into arbitrary sub-blocks.
    pub fn process_block(&mut self, input: &[Stereo], out: &mut [Stereo]) {
        const CEILING: f64 = 0.92;
        for (inp, dst) in input.iter().zip(out.iter_mut()) {
            let in_l = sanitize_sample(inp[0]);
            let in_r = sanitize_sample(inp[1]);

            let mut modal_l = 0.0;
            let mut modal_r = 0.0;

            for m in 0..CHAMBER_MODES {
                let df = self.target_freq[m] - self.cur_freq[m];
                if df != 0.0 {
                    if df.abs() < 1e-9 {
                        self.cur_freq[m] = self.target_freq[m];
                    } else {
                        self.cur_freq[m] += self.retune_alpha * df;
                    }
                    let (s, c) = (TAU * self.cur_freq[m] / self.rate).sin_cos();
                    self.rot_c[m] = c;
                    self.rot_s[m] = s;
                }

                let dw = self.target_weight[m] - self.cur_weight[m];
                if dw != 0.0 {
                    if dw.abs() < 1e-9 {
                        self.cur_weight[m] = self.target_weight[m];
                    } else {
                        self.cur_weight[m] += self.retune_alpha * dw;
                    }
                }

                // Exact orthogonal rotation preserves modal energy under retuning.
                let gl = self.gain_l[m];
                let gr = self.gain_r[m];
                let drive = (gl * in_l + gr * in_r) * self.in_gain[m];
                let r = self.decay[m];
                let c = self.rot_c[m];
                let s = self.rot_s[m];
                let u_prev = self.u[m];
                let v_prev = self.v[m];

                let mut u_next = r * (c * u_prev - s * v_prev) + drive;
                let mut v_next = r * (s * u_prev + c * v_prev);

                // Soft modal energy safety guard so extreme sustained resonance never grows unbounded.
                let e_sq = u_next * u_next + v_next * v_next;
                if e_sq > 16.0 {
                    let scale = 4.0 / e_sq.sqrt();
                    u_next *= scale;
                    v_next *= scale;
                }
                u_next = flush_f64(u_next);
                v_next = flush_f64(v_next);
                self.u[m] = u_next;
                self.v[m] = v_next;

                let w = self.cur_weight[m];
                modal_l += gl * w * u_next;
                modal_r += gr * w * (u_next * self.quad_c[m] + v_next * self.quad_s[m]);
            }

            // Subtle 4-line modulated Walsh-Hadamard FDN stereo shimmer tail.
            let mut y = [0.0; CHAMBER_FDN_LINES];
            for i in 0..CHAMBER_FDN_LINES {
                self.fdn_lfo_phase[i] = (self.fdn_lfo_phase[i] + self.fdn_lfo_inc[i]).fract();
                let lfo = (TAU * self.fdn_lfo_phase[i]).sin();
                let delay = self.fdn_base_delay[i] + self.fdn_mod_depth * lfo;
                let tap = read_ring_linear_f64(&self.fdn_lines[i], self.fdn_cursor[i], delay);
                self.fdn_hpf[i] =
                    flush_f64(self.fdn_hpf[i] + self.fdn_hpf_coeff * (tap - self.fdn_hpf[i]));
                let hp = tap - self.fdn_hpf[i];
                self.fdn_damp[i] =
                    flush_f64(self.fdn_damp[i] + self.fdn_damp_coeff * (hp - self.fdn_damp[i]));
                y[i] = self.fdn_damp[i] * self.fdn_decay[i];
            }

            // 4x4 orthogonal Walsh-Hadamard mixing matrix (unit L2 norm).
            let m0 = 0.5 * (y[0] + y[1] + y[2] + y[3]);
            let m1 = 0.5 * (y[0] - y[1] + y[2] - y[3]);
            let m2 = 0.5 * (y[0] + y[1] - y[2] - y[3]);
            let m3 = 0.5 * (y[0] - y[1] - y[2] + y[3]);

            let fdn_in_l = 0.65 * modal_l + 0.12 * in_l;
            let fdn_in_r = 0.65 * modal_r + 0.12 * in_r;
            let next_vals = [
                m0 + 0.42 * fdn_in_l,
                m1 + 0.42 * fdn_in_r,
                m2 - 0.42 * fdn_in_l,
                m3 - 0.42 * fdn_in_r,
            ];

            for i in 0..CHAMBER_FDN_LINES {
                self.fdn_lines[i][self.fdn_cursor[i]] = flush_f64(next_vals[i].clamp(-8.0, 8.0));
                self.fdn_cursor[i] += 1;
                if self.fdn_cursor[i] == self.fdn_lines[i].len() {
                    self.fdn_cursor[i] = 0;
                }
            }

            let fdn_l = 0.42 * (y[0] + y[2]) + 0.18 * (y[1] - y[3]);
            let fdn_r = 0.42 * (y[1] + y[3]) + 0.18 * (y[2] - y[0]);

            let raw_l = modal_l + 0.28 * fdn_l;
            let raw_r = modal_r + 0.28 * fdn_r;

            self.dc_lp[0] = flush_f64(self.dc_lp[0] + self.dc_coeff * (raw_l - self.dc_lp[0]));
            self.dc_lp[1] = flush_f64(self.dc_lp[1] + self.dc_coeff * (raw_r - self.dc_lp[1]));

            let clean_l = raw_l - self.dc_lp[0];
            let clean_r = raw_r - self.dc_lp[1];

            // Smooth bounded soft ceiling.
            dst[0] = (CEILING * (clean_l / CEILING).tanh()) as f32;
            dst[1] = (CEILING * (clean_r / CEILING).tanh()) as f32;
        }
    }

    /// Returns the current 24 modal resonance frequencies in Hz.
    pub fn mode_frequencies(&self) -> Vec<f64> {
        self.cur_freq.to_vec()
    }
}

// ============================================================================
// 2. Real Acoustic Tail Listener (8192-pt Hann FFT + parabolic peak recovery)
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AcousticPeak {
    pub hz: f32,
    pub midi: u8,
    pub cents: i16,
    pub prominence_db: f32,
    pub energy_db: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TailObservation {
    pub peaks: Vec<AcousticPeak>,
    pub sub_rms: f32,
    pub low_mid_rms: f32,
    pub mid_rms: f32,
    pub high_rms: f32,
    pub centroid_hz: f32,
    pub stereo_width: f32,
    pub rms: f32,
    pub peak: f32,
}

/// Analyzes the tail slice of stereo audio using an 8192-point Hann-windowed FFT
/// with parabolic log-magnitude peak interpolation (`±0.5` bin refinement).
/// Excludes peaks within `±65 cents` of any frequency in `excluded_hz` and returns
/// up to 6 peaks sorted by prominence alongside calibrated band RMS and stereo metrics.
pub fn analyze_tail_spectrum(
    audio: &[Stereo],
    rate: u32,
    excluded_hz: &[f32],
    min_hz: f32,
    max_hz: f32,
) -> TailObservation {
    if audio.is_empty() || rate == 0 {
        return TailObservation {
            peaks: Vec::new(),
            sub_rms: 0.0,
            low_mid_rms: 0.0,
            mid_rms: 0.0,
            high_rms: 0.0,
            centroid_hz: 0.0,
            stereo_width: 0.0,
            rms: 0.0,
            peak: 0.0,
        };
    }

    let tail = if audio.len() > TAIL_FFT_SIZE {
        &audio[audio.len() - TAIL_FFT_SIZE..]
    } else {
        audio
    };
    let win_len = tail.len();
    let rate_f = f64::from(rate);

    let mut sum_sq = 0.0_f64;
    let mut mid_sq = 0.0_f64;
    let mut side_sq = 0.0_f64;
    let mut peak = 0.0_f64;
    let mut win_sum = 0.0_f64;
    let mut win_sq_sum = 0.0_f64;

    let mut buf = vec![Complex64::new(0.0, 0.0); TAIL_FFT_SIZE];
    for (i, &[l_raw, r_raw]) in tail.iter().enumerate() {
        let l = if l_raw.is_finite() { f64::from(l_raw) } else { 0.0 };
        let r = if r_raw.is_finite() { f64::from(r_raw) } else { 0.0 };
        peak = peak.max(l.abs()).max(r.abs());
        sum_sq += 0.5 * (l * l + r * r);
        let mid = 0.5 * (l + r);
        let side = 0.5 * (l - r);
        mid_sq += mid * mid;
        side_sq += side * side;

        let w = if win_len > 1 {
            0.5 - 0.5 * (TAU * i as f64 / win_len as f64).cos()
        } else {
            1.0
        };
        win_sum += w;
        win_sq_sum += w * w;
        buf[i] = Complex64::new(l * w, r * w);
    }

    let n_frames = win_len as f64;
    let rms = (sum_sq / n_frames).sqrt() as f32;
    let mid_rms_ch = (mid_sq / n_frames).sqrt();
    let side_rms_ch = (side_sq / n_frames).sqrt();
    let stereo_width = (side_rms_ch / (mid_rms_ch + 1e-9)) as f32;

    let mut planner = FftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(TAIL_FFT_SIZE);
    let mut scratch = vec![Complex64::new(0.0, 0.0); fft.get_inplace_scratch_len()];
    fft.process_with_scratch(&mut buf, &mut scratch);

    let half = TAIL_FFT_SIZE / 2;
    let bin_hz = rate_f / TAIL_FFT_SIZE as f64;
    let amp_norm_sq = (0.25 * win_sum * win_sum).max(1e-24);
    let parseval_den = (TAIL_FFT_SIZE as f64 * win_sq_sum).max(1e-24);

    let mut power = vec![0.0_f64; half + 1];
    let mut mag_db = vec![-240.0_f64; half + 1];

    power[0] = 0.5 * buf[0].norm_sqr();
    mag_db[0] = 10.0 * (power[0] / amp_norm_sq).max(1e-24).log10();

    for k in 1..half {
        // Stereo-averaged power: 0.5 * (|L_k|^2 + |R_k|^2) == 0.25 * (|Z_k|^2 + |Z_{N-k}|^2).
        let p = 0.25 * (buf[k].norm_sqr() + buf[TAIL_FFT_SIZE - k].norm_sqr());
        power[k] = p;
        mag_db[k] = 10.0 * (p / amp_norm_sq).max(1e-24).log10();
    }
    power[half] = 0.5 * buf[half].norm_sqr();
    mag_db[half] = 10.0 * (power[half] / amp_norm_sq).max(1e-24).log10();

    // Parseval-calibrated band RMS and spectral centroid.
    let mut sub_p = 0.0_f64;
    let mut low_mid_p = 0.0_f64;
    let mut mid_p = 0.0_f64;
    let mut high_p = 0.0_f64;
    let mut total_p = 0.0_f64;
    let mut centroid_num = 0.0_f64;

    for (k, &pk) in power.iter().enumerate().take(half + 1).skip(1) {
        let mult = if k == half { 1.0 } else { 2.0 };
        let bp = mult * pk / parseval_den;
        let hz = k as f64 * bin_hz;
        total_p += bp;
        centroid_num += hz * bp;
        if hz < 140.0 {
            sub_p += bp;
        } else if hz < 500.0 {
            low_mid_p += bp;
        } else if hz < 2800.0 {
            mid_p += bp;
        } else {
            high_p += bp;
        }
    }

    let centroid_hz = if total_p > 1e-20 {
        (centroid_num / total_p) as f32
    } else {
        0.0
    };

    // Peak picking with parabolic log-magnitude interpolation and neighborhood median prominence.
    let lo_hz = f64::from(min_hz).max(bin_hz);
    let hi_hz = f64::from(max_hz).min(0.495 * rate_f);
    let mut peaks = Vec::new();

    if lo_hz < hi_hz && peak > 1e-9 {
        let k_start = ((lo_hz / bin_hz).floor() as usize).clamp(1, half - 1);
        let k_end = ((hi_hz / bin_hz).ceil() as usize).clamp(1, half - 1);
        // Adapt mainlobe guard and neighborhood span for zero-padded short tails.
        let zp = ((TAIL_FFT_SIZE as f64 / win_len.max(1) as f64).ceil() as usize).clamp(1, 16);
        let lobe_guard = (3 * zp).min(half / 4);
        let neigh_span = (24 * zp).min(half / 2);
        let mut neigh = Vec::with_capacity(neigh_span * 2);

        for k in k_start..=k_end {
            let beta = mag_db[k];
            if beta < -105.0 {
                continue;
            }
            let alpha = mag_db[k - 1];
            let gamma = mag_db[k + 1];
            if !(beta >= alpha && beta > gamma) && !(beta > alpha && beta >= gamma) {
                continue;
            }

            let denom = alpha - 2.0 * beta + gamma;
            let delta = if denom.abs() > 1e-12 {
                (0.5 * (alpha - gamma) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let hz = (k as f64 + delta) * bin_hz;
            if hz < lo_hz || hz > hi_hz {
                continue;
            }
            let energy_db = beta - 0.25 * (alpha - gamma) * delta;

            // Exclude ±65 cents around any frequency in excluded_hz.
            let excluded = excluded_hz.iter().any(|&ex| {
                if !ex.is_finite() || ex <= 0.0 {
                    return false;
                }
                let cents_diff = (1200.0 * (hz / f64::from(ex)).log2()).abs();
                cents_diff <= 65.0
            });
            if excluded {
                continue;
            }

            // Neighborhood median excluding immediate Hann mainlobe.
            neigh.clear();
            let left_lo = k.saturating_sub(neigh_span).max(1);
            let left_hi = k.saturating_sub(lobe_guard);
            if left_lo < left_hi {
                neigh.extend_from_slice(&mag_db[left_lo..left_hi]);
            }
            let right_lo = (k + lobe_guard + 1).min(half);
            let right_hi = (k + neigh_span + 1).min(half);
            if right_lo < right_hi {
                neigh.extend_from_slice(&mag_db[right_lo..right_hi]);
            }
            if neigh.is_empty() {
                continue;
            }
            neigh.sort_by(f64::total_cmp);
            let median_db = if neigh.len() % 2 == 1 {
                neigh[neigh.len() / 2]
            } else {
                0.5 * (neigh[neigh.len() / 2 - 1] + neigh[neigh.len() / 2])
            };
            let prominence_db = (energy_db - median_db).max(0.0);
            if prominence_db < 3.0 {
                continue;
            }

            let midi_f = 69.0 + 12.0 * (hz / 440.0).log2();
            let midi_round = midi_f.round().clamp(0.0, 127.0) as i32;
            let cents = ((midi_f - f64::from(midi_round)) * 100.0)
                .round()
                .clamp(-50.0, 50.0) as i16;

            peaks.push(AcousticPeak {
                hz: hz as f32,
                midi: midi_round as u8,
                cents,
                prominence_db: prominence_db as f32,
                energy_db: energy_db as f32,
            });
        }

        peaks.sort_by(|a, b| {
            b.prominence_db
                .total_cmp(&a.prominence_db)
                .then_with(|| b.energy_db.total_cmp(&a.energy_db))
                .then_with(|| a.hz.total_cmp(&b.hz))
        });
        peaks.truncate(6);
    }

    TailObservation {
        peaks,
        sub_rms: sub_p.sqrt() as f32,
        low_mid_rms: low_mid_p.sqrt() as f32,
        mid_rms: mid_p.sqrt() as f32,
        high_rms: high_p.sqrt() as f32,
        centroid_hz,
        stereo_width,
        rms,
        peak: peak as f32,
    }
}

// ============================================================================
// 3. 3D Acoustic World + Autonomous Spectral Mixing Desk
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackRole {
    Hook,
    Lead,
    Scavenger,
    Perc,
    Bass,
    Pad,
    Chamber,
    Fx,
}

impl TrackRole {
    pub fn from_track_name(name: &str, percussion: bool) -> Self {
        let lower = name.to_ascii_lowercase();
        if lower.contains("hook") || lower.contains("vocal") {
            Self::Hook
        } else if lower.contains("scavenger")
            || lower.contains("reply")
            || lower.contains("counter")
        {
            Self::Scavenger
        } else if lower.contains("chamber")
            || lower.contains("reverb")
            || lower.contains("cloud")
            || lower.contains("shimmer")
            || lower.contains("tail")
            || lower.contains("reson")
        {
            Self::Chamber
        } else if percussion
            || lower.contains("kick")
            || lower.contains("snare")
            || lower.contains("hat")
            || lower.contains("perc")
            || lower.contains("drum")
            || lower.contains("clap")
            || lower.contains("rim")
            || lower.contains("crash")
            || lower.contains("boom")
        {
            Self::Perc
        } else if lower.contains("bass")
            || lower.contains("sub")
            || lower.contains("reese")
            || lower.contains("808")
        {
            Self::Bass
        } else if lower.contains("lead")
            || lower.contains("pluck")
            || lower.contains("arp")
            || lower.contains("mel")
            || lower.contains("orbit")
            || lower.contains("motif")
            || lower.contains("piano")
            || lower.contains("keys")
            || lower.contains("bell")
            || lower.contains("brass")
        {
            Self::Lead
        } else if lower.contains("fx")
            || lower.contains("riser")
            || lower.contains("sweep")
            || lower.contains("swell")
            || lower.contains("noise")
            || lower.contains("trans")
            || lower.contains("drop")
            || lower.contains("rumble")
        {
            Self::Fx
        } else {
            Self::Pad
        }
    }

    fn base_priority(self) -> f32 {
        match self {
            Self::Hook => 1.00,
            Self::Lead => 0.92,
            Self::Scavenger => 0.85,
            Self::Perc => 0.82,
            Self::Bass => 0.72,
            Self::Fx => 0.50,
            Self::Pad => 0.45,
            Self::Chamber => 0.36,
        }
    }

    fn base_distance_m(self) -> f64 {
        match self {
            Self::Bass => 1.20,
            Self::Hook => 1.35,
            Self::Lead => 1.65,
            Self::Perc => 1.80,
            Self::Scavenger => 2.15,
            Self::Fx => 2.45,
            Self::Pad => 2.85,
            Self::Chamber => 3.40,
        }
    }

    fn scatter_enabled(self) -> bool {
        matches!(self, Self::Pad | Self::Chamber | Self::Hook)
    }
}

fn is_anchored_low_end(name: &str, role: TrackRole) -> bool {
    if role == TrackRole::Bass {
        return true;
    }
    if role == TrackRole::Perc {
        let lower = name.to_ascii_lowercase();
        return lower.contains("kick") || lower.contains("sub") || lower.contains("boom");
    }
    false
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeskOptions {
    pub carve: f32,
    pub space: f32,
    pub scatter: f32,
    pub chamber: f32,
    pub binaural: bool,
    pub target_peak: f32,
}

impl Default for DeskOptions {
    fn default() -> Self {
        Self {
            carve: 0.72,
            space: 0.75,
            scatter: 0.45,
            chamber: 0.35,
            binaural: true,
            target_peak: 0.90,
        }
    }
}

impl DeskOptions {
    pub fn validate(&self) -> Result<()> {
        require(
            [self.carve, self.space, self.scatter, self.chamber]
                .into_iter()
                .all(|x| x.is_finite() && (0.0..=1.0).contains(&x))
                && self.target_peak.is_finite()
                && (0.10..=0.99).contains(&self.target_peak),
            "invalid DeskOptions: carve/space/scatter/chamber must be 0..=1, target_peak 0.10..=0.99",
        )
    }
}

pub struct DeskTrackInput<'a> {
    pub name: String,
    pub role: TrackRole,
    pub pan_hint: f32,
    pub samples: &'a [Stereo],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrackDeskTelemetry {
    pub name: String,
    pub role: TrackRole,
    pub avg_carve_db: f32,
    pub max_carve_db: f32,
    pub mean_azimuth_deg: f32,
    pub azimuth_travel_deg: f32,
    pub mean_distance_m: f32,
    pub output_rms: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeskReport {
    pub rate: u32,
    pub frames: usize,
    pub raw_peak: f32,
    pub master_peak: f32,
    pub master_rms: f32,
    pub mono_sub_corr: f32,
    pub avg_repulsion_deg: f32,
    pub tracks: Vec<TrackDeskTelemetry>,
}

/// Per-track 3D Acoustic World state: binaural spherical-head delay + head-shadow LPF,
/// distance air absorption, and 4 first-order shoebox early reflections.
struct SpatialTrackState {
    spatialized: bool,
    priority: f64,
    anchor_az: f64,
    az: f64,
    prev_az: f64,
    vel: f64,
    dist_m: f64,
    elev_m: f64,
    // Causal analysis state (previous hop)
    centroid_hz: f64,
    hop_rms: f64,
    // Ring buffers for binaural ITD and early reflections
    buf_l: Vec<f64>,
    buf_r: Vec<f64>,
    cursor: usize,
    // 1-pole filters
    air_lp: [f64; 2],
    shadow_lp: [f64; 2],
    er_lp: [f64; 2],
    // Telemetry accumulators
    az_sum_deg: f64,
    az_count: f64,
    az_travel_deg: f64,
}

impl SpatialTrackState {
    fn new(
        rate: u32,
        name: &str,
        role: TrackRole,
        pan_hint: f32,
        space: f32,
        rng: &mut Rng,
    ) -> Self {
        let rate_f = f64::from(rate);
        let spatialized = space > 0.0 && !is_anchored_low_end(name, role);
        let space_f = f64::from(space);
        let max_anchor_rad = 64.0_f64.to_radians();
        let anchor_az = if spatialized {
            f64::from(pan_hint.clamp(-1.0, 1.0)) * max_anchor_rad * (0.55 + 0.45 * space_f)
        } else {
            0.0
        };
        let dist_m = if spatialized {
            1.20 + (role.base_distance_m() - 1.20) * space_f
        } else {
            1.20
        };
        let elev_m = if spatialized {
            f64::from(rng.signed()) * 0.45 * space_f
        } else {
            0.0
        };
        // Max reflection delay is 36 ms + ITD (< 1 ms) + cubic padding.
        let ring_len = ((0.044 * rate_f).ceil() as usize).max(64) + 16;

        Self {
            spatialized,
            priority: f64::from(role.base_priority()),
            anchor_az,
            az: anchor_az,
            prev_az: anchor_az,
            vel: 0.0,
            dist_m,
            elev_m,
            centroid_hz: 500.0,
            hop_rms: 0.0,
            buf_l: vec![0.0; ring_len],
            buf_r: vec![0.0; ring_len],
            cursor: 0,
            air_lp: [0.0; 2],
            shadow_lp: [0.0; 2],
            er_lp: [0.0; 2],
            az_sum_deg: 0.0,
            az_count: 0.0,
            az_travel_deg: 0.0,
        }
    }

    fn render_hop(
        &mut self,
        input: &[Stereo],
        out: &mut [Stereo],
        rate: f64,
        space: f64,
        binaural: bool,
    ) {
        if !self.spatialized {
            out.copy_from_slice(input);
            return;
        }
        let n = input.len();
        if n == 0 {
            return;
        }

        let az0 = self.prev_az;
        let az1 = self.az;
        let inv_n = 1.0 / n as f64;
        let dist = self.dist_m;
        let dist_gain = (1.20 / dist).powf(0.45);
        let air_cut = (18_000.0 - 2_400.0 * (dist - 1.0).max(0.0)).clamp(3_500.0, 18_000.0);
        let air_coeff = pole_f64(air_cut, rate);
        let er_damp_coeff = pole_f64(4_200.0, rate);
        let er_mix = 0.28 * space;
        let ring_len = self.buf_l.len();

        // Shoebox room geometry (10m wide x 11m deep x 5.2m tall, listener at (0, 0, 1.7)).
        let az_mid = 0.5 * (az0 + az1);
        let sx = dist * az_mid.sin();
        let sy = dist * az_mid.cos();
        let sz = 1.7 + self.elev_m;
        let lz = 1.7;

        let path_delay = |ix: f64, iy: f64, iz: f64| -> (f64, f64) {
            let d_img = (ix * ix + iy * iy + (iz - lz) * (iz - lz)).sqrt();
            let dt_s = ((d_img - dist).max(0.0) / SPEED_OF_SOUND_MPS).clamp(0.008, 0.036);
            let gain = (1.20 / d_img.max(1.20)).clamp(0.08, 0.55);
            (dt_s * rate, gain)
        };

        // 4 first-order reflections: left wall (x=-5), right wall (x=+5), rear wall (y=-3.2), ceiling (z=4.8)
        let (d_left, g_left) = path_delay(-10.0 - sx, sy, sz);
        let (d_right, g_right) = path_delay(10.0 - sx, sy, sz);
        let (d_rear, g_rear) = path_delay(sx, -6.4 - sy, sz);
        let (d_ceil, g_ceil) = path_delay(sx, sy, 9.6 - sz);

        for i in 0..n {
            let frac = (i as f64 + 1.0) * inv_n;
            let theta = az0 + (az1 - az0) * frac;
            let abs_theta = theta.abs();
            let shadow_frac = abs_theta.sin();

            // Distance air absorption on incoming stereo stem.
            let in_l = f64::from(input[i][0]);
            let in_r = f64::from(input[i][1]);
            self.air_lp[0] = flush_f64(self.air_lp[0] + air_coeff * (in_l - self.air_lp[0]));
            self.air_lp[1] = flush_f64(self.air_lp[1] + air_coeff * (in_r - self.air_lp[1]));
            let sig_l = self.air_lp[0] * dist_gain;
            let sig_r = self.air_lp[1] * dist_gain;

            // Acoustic crosstalk keeps stereo width coherent while localizing to azimuth theta.
            let bleed = 0.34 * shadow_frac;
            let src_l = (1.0 - bleed) * sig_l + bleed * sig_r;
            let src_r = (1.0 - bleed) * sig_r + bleed * sig_l;

            self.buf_l[self.cursor] = src_l;
            self.buf_r[self.cursor] = src_r;

            let (dir_l, dir_r) = if binaural {
                // Woodworth spherical-head ITD (near ear = base 2 samples, far ear = 2 + ITD).
                let itd_s = (HEAD_RADIUS_M / SPEED_OF_SOUND_MPS) * (abs_theta + shadow_frac);
                let itd_samples = itd_s * rate;
                let (del_l, del_r) = if theta >= 0.0 {
                    (2.0 + itd_samples, 2.0)
                } else {
                    (2.0, 2.0 + itd_samples)
                };
                let tap_l = read_ring_cubic_f64(&self.buf_l, self.cursor, del_l);
                let tap_r = read_ring_cubic_f64(&self.buf_r, self.cursor, del_r);

                // Far-ear 1-pole head-shadow LPF + ILD.
                let far_cut = 18_000.0 * (1_800.0 / 18_000.0_f64).powf(shadow_frac);
                let open_coeff = pole_f64(18_000.0, rate);
                let far_coeff = pole_f64(far_cut, rate);
                let (c_l, c_r, g_l, g_r) = if theta >= 0.0 {
                    (
                        far_coeff,
                        open_coeff,
                        1.0 - 0.40 * shadow_frac,
                        1.0 + 0.10 * shadow_frac,
                    )
                } else {
                    (
                        open_coeff,
                        far_coeff,
                        1.0 + 0.10 * shadow_frac,
                        1.0 - 0.40 * shadow_frac,
                    )
                };
                self.shadow_lp[0] = flush_f64(self.shadow_lp[0] + c_l * (tap_l - self.shadow_lp[0]));
                self.shadow_lp[1] = flush_f64(self.shadow_lp[1] + c_r * (tap_r - self.shadow_lp[1]));
                (self.shadow_lp[0] * g_l, self.shadow_lp[1] * g_r)
            } else {
                // Non-binaural fallback: clean equal-power azimuth panning.
                let norm_pan = (theta / (78.0_f64.to_radians())).clamp(-1.0, 1.0);
                let ang = (norm_pan + 1.0) * FRAC_PI_4;
                let gl = ang.cos() * std::f64::consts::SQRT_2;
                let gr = ang.sin() * std::f64::consts::SQRT_2;
                (src_l * gl, src_r * gr)
            };

            // 4 first-order shoebox early reflections (left, right, rear, ceiling).
            let r_left = read_ring_linear_f64(&self.buf_l, self.cursor, d_left) * g_left;
            let r_right = read_ring_linear_f64(&self.buf_r, self.cursor, d_right) * g_right;
            let r_rear_l = read_ring_linear_f64(&self.buf_l, self.cursor, d_rear) * g_rear;
            let r_rear_r = read_ring_linear_f64(&self.buf_r, self.cursor, d_rear) * g_rear;
            let r_ceil_l = read_ring_linear_f64(&self.buf_l, self.cursor, d_ceil) * g_ceil;
            let r_ceil_r = read_ring_linear_f64(&self.buf_r, self.cursor, d_ceil) * g_ceil;

            let er_raw_l = 0.72 * r_left + 0.24 * r_right + 0.46 * r_rear_r + 0.44 * r_ceil_l;
            let er_raw_r = 0.24 * r_left + 0.72 * r_right + 0.46 * r_rear_l + 0.44 * r_ceil_r;
            self.er_lp[0] = flush_f64(self.er_lp[0] + er_damp_coeff * (er_raw_l - self.er_lp[0]));
            self.er_lp[1] = flush_f64(self.er_lp[1] + er_damp_coeff * (er_raw_r - self.er_lp[1]));

            out[i] = [
                (dir_l + er_mix * self.er_lp[0]) as f32,
                (dir_r + er_mix * self.er_lp[1]) as f32,
            ];

            self.cursor += 1;
            if self.cursor == ring_len {
                self.cursor = 0;
            }
        }
    }
}

/// Computes causal hop spectral centroid (Hz) and RMS using a 512-point Hann FFT.
fn analyze_hop_centroid(
    slice: &[Stereo],
    rate: f64,
    window: &[f32],
    fft: &dyn rustfft::Fft<f32>,
    buf: &mut [Complex32],
    scratch: &mut [Complex32],
) -> (f64, f64) {
    let n = slice.len();
    if n == 0 {
        return (500.0, 0.0);
    }
    let mut sum_sq = 0.0_f64;
    for i in 0..DESK_HOP_SIZE {
        if i < n {
            let l = slice[i][0];
            let r = slice[i][1];
            sum_sq += 0.5 * (f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r));
            let mono = 0.5 * (l + r);
            buf[i] = Complex32::new(mono * window[i], 0.0);
        } else {
            buf[i] = Complex32::new(0.0, 0.0);
        }
    }
    let rms = (sum_sq / n as f64).sqrt();
    if rms < 1e-5 {
        return (500.0, rms);
    }
    fft.process_with_scratch(buf, scratch);
    let bin_hz = rate / DESK_HOP_SIZE as f64;
    let mut num = 0.0_f64;
    let mut den = 0.0_f64;
    for (k, c) in buf.iter().enumerate().take(DESK_HOP_SIZE / 2).skip(1) {
        let p = f64::from(c.norm_sqr());
        num += (k as f64 * bin_hz) * p;
        den += p;
    }
    let centroid = if den > 1e-18 {
        (num / den).clamp(40.0, rate * 0.45)
    } else {
        500.0
    };
    (centroid, rms)
}

/// Runs the causal 3D Acoustic World pass with dynamic 512-hop centroid anti-collision repulsion.
fn run_spatial_world(
    tracks: &[DeskTrackInput<'_>],
    rate: u32,
    seed: u64,
    opts: &DeskOptions,
) -> (Vec<Vec<Stereo>>, Vec<SpatialTrackState>, f32) {
    let frames = tracks[0].samples.len();
    let num_tracks = tracks.len();
    let rate_f = f64::from(rate);
    let space_f = f64::from(opts.space);

    let mut rng = Rng::new(derive(seed, &[0x3344_574f_524c_4401]));
    let mut states: Vec<SpatialTrackState> = tracks
        .iter()
        .map(|t| SpatialTrackState::new(rate, &t.name, t.role, t.pan_hint, opts.space, &mut rng))
        .collect();

    let mut spatial_stems: Vec<Vec<Stereo>> = (0..num_tracks)
        .map(|_| vec![[0.0; 2]; frames])
        .collect();

    if opts.space == 0.0 {
        for (i, t) in tracks.iter().enumerate() {
            spatial_stems[i].copy_from_slice(t.samples);
        }
        return (spatial_stems, states, 0.0);
    }

    // Deterministic tie-breaker signs for exact-center overlapping pairs.
    let mut pair_tie = vec![1.0_f64; num_tracks * num_tracks];
    for i in 0..num_tracks {
        for j in (i + 1)..num_tracks {
            let sign = if rng.next_u64() & 1 == 0 { -1.0 } else { 1.0 };
            pair_tie[i * num_tracks + j] = sign;
            pair_tie[j * num_tracks + i] = -sign;
        }
    }

    let mut planner = FftPlanner::<f32>::new();
    let hop_fft = planner.plan_fft_forward(DESK_HOP_SIZE);
    let mut hop_buf = vec![Complex32::new(0.0, 0.0); DESK_HOP_SIZE];
    let mut hop_scratch = vec![Complex32::new(0.0, 0.0); hop_fft.get_inplace_scratch_len()];
    let hop_win: Vec<f32> = (0..DESK_HOP_SIZE)
        .map(|i| 0.5 - 0.5 * (TAU as f32 * i as f32 / DESK_HOP_SIZE as f32).cos())
        .collect();

    const MAX_AZ_RAD: f64 = 78.0 * PI / 180.0;
    const K_SPRING: f64 = 4.2;
    const C_DAMP: f64 = 4.8;
    const K_REPEL: f64 = 28.0;
    const OCTAVE_LIMIT: f64 = 0.65;
    const MAX_REPEL_SEP: f64 = 1.35; // ~77 deg
    let dt = DESK_HOP_SIZE as f64 / rate_f;

    let mut torques = vec![0.0_f64; num_tracks];
    let mut repulsion_sum_deg = 0.0_f64;
    let mut repulsion_samples = 0.0_f64;

    for hop_start in (0..frames).step_by(DESK_HOP_SIZE) {
        let hop_end = (hop_start + DESK_HOP_SIZE).min(frames);

        // 1. Update dynamic 3D anti-collision repulsion strictly from PREVIOUS hop measurements.
        torques.fill(0.0);
        for i in 0..num_tracks {
            if !states[i].spatialized || states[i].hop_rms <= 0.002 {
                continue;
            }
            for j in (i + 1)..num_tracks {
                if !states[j].spatialized || states[j].hop_rms <= 0.002 {
                    continue;
                }
                let oct_dist = (states[i].centroid_hz / states[j].centroid_hz).log2().abs();
                if oct_dist < OCTAVE_LIMIT {
                    let overlap = ((OCTAVE_LIMIT - oct_dist) / OCTAVE_LIMIT).powf(1.15);
                    let e_weight = (states[i].hop_rms.min(states[j].hop_rms) / 0.06).clamp(0.20, 1.0);
                    let d_az = states[i].az - states[j].az;
                    if d_az.abs() < MAX_REPEL_SEP {
                        let dir = if d_az.abs() > 0.025 {
                            d_az.signum()
                        } else if (states[i].anchor_az - states[j].anchor_az).abs() > 0.025 {
                            (states[i].anchor_az - states[j].anchor_az).signum()
                        } else {
                            pair_tie[i * num_tracks + j]
                        };
                        let falloff = 1.0 - d_az.abs() / MAX_REPEL_SEP;
                        let mag = K_REPEL * space_f * overlap * e_weight * falloff;

                        // Foreground priority holds closer to center; lower priority yields wider.
                        let wi_raw = 1.15 - 0.65 * states[i].priority;
                        let wj_raw = 1.15 - 0.65 * states[j].priority;
                        let w_norm = 2.0 / (wi_raw + wj_raw).max(1e-6);
                        torques[i] += dir * mag * wi_raw * w_norm;
                        torques[j] -= dir * mag * wj_raw * w_norm;
                    }
                }
            }
        }

        for i in 0..num_tracks {
            let st = &mut states[i];
            if st.spatialized {
                st.prev_az = st.az;
                let f_spring = -K_SPRING * (st.az - st.anchor_az);
                let f_damp = -C_DAMP * st.vel;
                st.vel = (st.vel + (f_spring + f_damp + torques[i]) * dt).clamp(-2.8, 2.8);
                st.az = (st.az + st.vel * dt).clamp(-MAX_AZ_RAD, MAX_AZ_RAD);

                let az_deg = st.az.to_degrees();
                st.az_sum_deg += az_deg;
                st.az_count += 1.0;
                st.az_travel_deg += (st.az - st.prev_az).abs().to_degrees();

                if st.hop_rms > 0.002 {
                    repulsion_sum_deg += (st.az - st.anchor_az).abs().to_degrees();
                    repulsion_samples += 1.0;
                }
            }
        }

        // 2. Render current 512-sample hop through 3D binaural + early reflection world.
        for i in 0..num_tracks {
            states[i].render_hop(
                &tracks[i].samples[hop_start..hop_end],
                &mut spatial_stems[i][hop_start..hop_end],
                rate_f,
                space_f,
                opts.binaural,
            );
        }

        // 3. Measure current hop's centroid & RMS for the NEXT hop (strictly causal 1-hop lag).
        for i in 0..num_tracks {
            if states[i].spatialized {
                let (c_hz, rms) = analyze_hop_centroid(
                    &tracks[i].samples[hop_start..hop_end],
                    rate_f,
                    &hop_win,
                    hop_fft.as_ref(),
                    &mut hop_buf,
                    &mut hop_scratch,
                );
                if rms > 0.002 {
                    if states[i].hop_rms <= 0.002 {
                        states[i].centroid_hz = c_hz;
                    } else {
                        states[i].centroid_hz += 0.35 * (c_hz - states[i].centroid_hz);
                    }
                }
                states[i].hop_rms = rms;
            }
        }
    }

    let avg_repulsion_deg = if repulsion_samples > 0.0 {
        (repulsion_sum_deg / repulsion_samples) as f32
    } else {
        0.0
    };

    (spatial_stems, states, avg_repulsion_deg)
}

/// Computes exact Welch cross-spectral stereo correlation below `cutoff_hz` (Hz).
fn measure_sub_correlation(audio: &[Stereo], rate: u32, cutoff_hz: f64) -> f32 {
    if audio.is_empty() {
        return 1.0;
    }
    let n = DESK_STFT_SIZE;
    let hop = DESK_HOP_SIZE;
    let rate_f = f64::from(rate);
    let bin_hz = rate_f / n as f64;
    let max_bin = ((cutoff_hz / bin_hz).floor() as usize).clamp(1, n / 2 - 1);

    let win: Vec<f64> = (0..n)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos())
        .collect();
    let mut planner = FftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(n);
    let mut buf = vec![Complex64::new(0.0, 0.0); n];
    let mut scratch = vec![Complex64::new(0.0, 0.0); fft.get_inplace_scratch_len()];

    let mut p_ll = 0.0_f64;
    let mut p_rr = 0.0_f64;
    let mut p_lr = 0.0_f64;

    let mut pos = 0usize;
    while pos < audio.len() {
        for j in 0..n {
            if let Some(&[l, r]) = audio.get(pos + j) {
                buf[j] = Complex64::new(f64::from(l) * win[j], f64::from(r) * win[j]);
            } else {
                buf[j] = Complex64::new(0.0, 0.0);
            }
        }
        fft.process_with_scratch(&mut buf, &mut scratch);
        for k in 1..=max_bin {
            let a = buf[k];
            let b = buf[n - k].conj();
            let lk = Complex64::new(0.5 * (a.re + b.re), 0.5 * (a.im + b.im));
            let rk = Complex64::new(0.5 * (a.im - b.im), -0.5 * (a.re - b.re));
            p_ll += lk.norm_sqr();
            p_rr += rk.norm_sqr();
            p_lr += lk.re * rk.re + lk.im * rk.im;
        }
        pos += hop;
    }

    let denom = (p_ll * p_rr).sqrt();
    if denom <= 1e-18 {
        1.0
    } else {
        (p_lr / denom).clamp(-1.0, 1.0) as f32
    }
}

/// Mixes aligned stereo stems through the 3D Acoustic World, Autonomous Spectral
/// Mixing Desk, optional Sympathetic Modal Chamber, and causal mastering bus.
pub fn mix_stems(
    tracks: &[DeskTrackInput<'_>],
    rate: u32,
    seed: u64,
    opts: &DeskOptions,
) -> Result<(Vec<Stereo>, DeskReport)> {
    check_rate(rate)?;
    opts.validate()?;
    require(!tracks.is_empty(), "mix_stems requires at least one track")?;

    let frames = tracks[0].samples.len();
    require(frames > 0, "mix_stems requires non-empty tracks")?;
    for t in tracks {
        require(
            t.samples.len() == frames,
            format!(
                "track '{}' length {} does not match {}",
                t.name,
                t.samples.len(),
                frames
            ),
        )?;
        require(t.pan_hint.is_finite(), "nonfinite pan_hint")?;
        for &[l, r] in t.samples {
            require(
                l.is_finite() && r.is_finite(),
                format!("nonfinite input sample in track '{}'", t.name),
            )?;
        }
    }

    // 1. 3D Acoustic World + Dynamic Anti-Collision Repulsion
    let (mut spatial_stems, spatial_states, avg_repulsion_deg) =
        run_spatial_world(tracks, rate, seed, opts);

    // 2. Optional Sympathetic Modal Chamber send (strictly causal block-by-block retuning)
    let user_tracks = tracks.len();
    let mut track_roles: Vec<TrackRole> = tracks.iter().map(|t| t.role).collect();
    if opts.chamber > 0.0 {
        let mut send_buf = vec![[0.0_f32; 2]; frames];
        for (i, stem) in spatial_stems.iter().enumerate() {
            let send_gain = match tracks[i].role {
                TrackRole::Bass => 0.0,
                TrackRole::Perc if is_anchored_low_end(&tracks[i].name, tracks[i].role) => 0.0,
                TrackRole::Perc => 0.14,
                TrackRole::Pad => 0.42,
                TrackRole::Hook => 0.32,
                TrackRole::Lead => 0.36,
                TrackRole::Scavenger => 0.46,
                TrackRole::Fx => 0.34,
                TrackRole::Chamber => 0.22,
            };
            if send_gain > 0.0 {
                let g = send_gain * opts.chamber * 0.45;
                for (dst, &[l, r]) in send_buf.iter_mut().zip(stem.iter()) {
                    dst[0] += l * g;
                    dst[1] += r * g;
                }
            }
        }
        let mut chamber = ModalChamber::new(
            rate,
            110.0,
            0.26,
            derive(seed, &[0x4348_414d_4245_5201]),
        );
        let mut chamber_out = vec![[0.0_f32; 2]; frames];
        let mut current_root = 110.0_f64;
        // Strictly causal chunked processing: retune gently for the NEXT block from past audio only.
        for start in (0..frames).step_by(TAIL_FFT_SIZE) {
            let end = (start + TAIL_FFT_SIZE).min(frames);
            chamber.process_block(&send_buf[start..end], &mut chamber_out[start..end]);
            if end < frames && (end - start) >= 1024 {
                let obs = analyze_tail_spectrum(&send_buf[start..end], rate, &[], 55.0, 520.0);
                if let Some(first) = obs.peaks.first() {
                    let mut r = f64::from(first.hz);
                    while r > 220.0 {
                        r *= 0.5;
                    }
                    if r >= 55.0 {
                        current_root = r;
                    }
                    let accent = obs.peaks.get(1).map(|p| f64::from(p.hz));
                    chamber.retune_gently(current_root, accent, 0.26);
                }
            }
        }
        spatial_stems.push(chamber_out);
        track_roles.push(TrackRole::Chamber);
    }

    // 3. Autonomous Spectral Mixing Desk (strictly causal 2048-pt / 512-hop periodic Hann STFT)
    let total_tracks = spatial_stems.len();
    let n = DESK_STFT_SIZE;
    let hop = DESK_HOP_SIZE;
    let bins = n / 2 + 1;
    let bin_hz = rate as f32 / n as f32;

    // Periodic Hann window: squared sum at 75% overlap is identically 3/2 (1.5).
    let window: Vec<f32> = (0..n)
        .map(|i| (PI as f32 * i as f32 / n as f32).sin().powi(2))
        .collect();
    let inv_ola_norm = 1.0 / (1.5 * n as f32);

    // Precompute frequency-domain band curves.
    let mut carve_band_w = vec![0.0_f32; bins];
    let mut sub_side_w = vec![1.0_f32; bins];
    let mut sub_duck_w = vec![0.0_f32; bins];
    let mut scatter_ramp = vec![0.0_f32; bins];
    let mut is_sub_bin = vec![false; bins];
    let mut is_carve_bin = vec![false; bins];

    for k in 0..bins {
        let hz = k as f32 * bin_hz;
        // Mid-only dynamic spectral carving band: 140..6500 Hz with smooth edges.
        if (115.0..=6800.0).contains(&hz) {
            let lo = smoothstep_f32((hz - 115.0) / 50.0);
            let hi = 1.0 - smoothstep_f32((hz - 6200.0) / 600.0);
            carve_band_w[k] = lo * hi;
            if (140.0..=6500.0).contains(&hz) {
                is_carve_bin[k] = true;
            }
        }
        // Sub-band mono focus (< 115 Hz exact mono, smooth ramp 120..170 Hz).
        sub_side_w[k] = smoothstep_f32((hz - 120.0) / 50.0);
        sub_duck_w[k] = 1.0 - smoothstep_f32((hz - 115.0) / 45.0);
        is_sub_bin[k] = hz > 15.0 && hz < 115.0;
        // Harmonic overtone stereo scatter (> 450 Hz).
        scatter_ramp[k] = smoothstep_f32((hz - 450.0) / 400.0);
    }

    // Deterministic scatter orbit trajectories per track & logarithmic harmonic band.
    const SCATTER_BANDS: usize = 32;
    let mut scatter_phase0 = vec![[0.0_f32; SCATTER_BANDS]; total_tracks];
    let mut scatter_omega = vec![[0.0_f32; SCATTER_BANDS]; total_tracks];
    for t in 0..total_tracks {
        let mut s_rng = Rng::new(derive(seed, &[0x5343_4154_5445_5201, t as u64]));
        for b in 0..SCATTER_BANDS {
            let dir = if b % 2 == 0 { 1.0 } else { -1.0 };
            scatter_phase0[t][b] = TAU as f32 * s_rng.unit();
            scatter_omega[t][b] = dir * (0.35 + 1.25 * s_rng.unit()) * TAU as f32 * 0.50;
        }
    }
    let bin_scatter_band: Vec<usize> = (0..bins)
        .map(|k| {
            let hz = (k as f32 * bin_hz).max(450.0);
            (((hz / 450.0).log2() * 5.0).floor() as usize).min(SCATTER_BANDS - 1)
        })
        .collect();

    let mut planner = FftPlanner::<f32>::new();
    let forward = planner.plan_fft_forward(n);
    let inverse = planner.plan_fft_inverse(n);
    let mut fft_scratch = vec![
        Complex32::new(0.0, 0.0);
        forward
            .get_inplace_scratch_len()
            .max(inverse.get_inplace_scratch_len())
    ];
    let mut work_buf = vec![Complex32::new(0.0, 0.0); n];

    // Per-hop spectral buffers & causal 1-hop-lag state.
    let mut cur_mid = vec![vec![Complex32::new(0.0, 0.0); bins]; total_tracks];
    let mut cur_side = vec![vec![Complex32::new(0.0, 0.0); bins]; total_tracks];

    let mut lag_mid_mag = vec![vec![0.0_f32; bins]; total_tracks];
    let mut smooth_mid_mag = vec![vec![0.0_f32; bins]; total_tracks];
    let mut onset_boost = vec![0.0_f32; total_tracks];
    let mut mask_mid = vec![vec![1.0_f32; bins]; total_tracks];
    let mut mask_side = vec![vec![1.0_f32; bins]; total_tracks];
    let mut lag_perc_sub_rms = 0.0_f32;
    let mut sub_duck_env = 1.0_f32;

    // Telemetry accumulators (for user tracks).
    let mut carve_db_weighted_sum = vec![0.0_f64; user_tracks];
    let mut carve_weight_sum = vec![0.0_f64; user_tracks];
    let mut max_carve_db = vec![0.0_f32; user_tracks];
    let mut track_out_power_sum = vec![0.0_f64; user_tracks];

    let mut mix_mid = vec![Complex32::new(0.0, 0.0); bins];
    let mut mix_side = vec![Complex32::new(0.0, 0.0); bins];
    let mut desk_mix = vec![[0.0_f32; 2]; frames];

    // Cover frames [0..frames) with exact 75%-overlap COLA coverage from sample 0 to frames-1.
    let first_hop: isize = -((n / hop) as isize - 1);
    let last_hop: isize = ((frames.saturating_sub(1)) / hop) as isize;

    for h in first_hop..=last_hop {
        let win_start = h * hop as isize;
        let time_s = ((win_start + (n / 2) as isize).max(0) as f32) / rate as f32;

        // A. Analyze Mid & Side spectra of all tracks for hop h (single complex FFT per track).
        for t in 0..total_tracks {
            let stem = &spatial_stems[t];
            for j in 0..n {
                let idx = win_start + j as isize;
                if idx >= 0 && (idx as usize) < frames {
                    let [l, r] = stem[idx as usize];
                    let w = window[j];
                    let mid = 0.5 * (l + r) * w;
                    let side = 0.5 * (l - r) * w;
                    work_buf[j] = Complex32::new(mid, side);
                } else {
                    work_buf[j] = Complex32::new(0.0, 0.0);
                }
            }
            forward.process_with_scratch(&mut work_buf, &mut fft_scratch);

            cur_mid[t][0] = Complex32::new(work_buf[0].re, 0.0);
            cur_side[t][0] = Complex32::new(work_buf[0].im, 0.0);
            cur_mid[t][n / 2] = Complex32::new(work_buf[n / 2].re, 0.0);
            cur_side[t][n / 2] = Complex32::new(work_buf[n / 2].im, 0.0);
            for k in 1..(n / 2) {
                let a = work_buf[k];
                let b = work_buf[n - k].conj();
                cur_mid[t][k] = Complex32::new(0.5 * (a.re + b.re), 0.5 * (a.im + b.im));
                cur_side[t][k] = Complex32::new(0.5 * (a.im - b.im), -0.5 * (a.re - b.re));
            }
        }

        // B. Compute strictly causal gain masks from 1-hop-lagged magnitudes (`lag_mid_mag`).
        // Smooth lagged magnitudes across 3 adjacent bins to prevent narrowband ringing.
        for t in 0..total_tracks {
            smooth_mid_mag[t][0] = lag_mid_mag[t][0];
            smooth_mid_mag[t][bins - 1] = lag_mid_mag[t][bins - 1];
            for k in 1..(bins - 1) {
                smooth_mid_mag[t][k] = 0.25 * lag_mid_mag[t][k - 1]
                    + 0.50 * lag_mid_mag[t][k]
                    + 0.25 * lag_mid_mag[t][k + 1];
            }
        }

        let eff_priority: Vec<f32> = (0..total_tracks)
            .map(|t| track_roles[t].base_priority() + 0.18 * onset_boost[t])
            .collect();

        // Sub-band ducking envelope driven by lagged percussive sub peaks.
        let sub_thresh = 0.025;
        let sub_excess = (lag_perc_sub_rms - sub_thresh).max(0.0);
        let target_sub_duck =
            (1.0 / (1.0 + 10.0 * opts.carve.max(0.35) * sub_excess)).clamp(0.25, 1.0);
        let sub_alpha = if target_sub_duck < sub_duck_env {
            0.70
        } else {
            0.22
        };
        sub_duck_env += sub_alpha * (target_sub_duck - sub_duck_env);

        // Update per-track Mid/Side carving masks.
        for t in 0..total_tracks {
            let my_p = eff_priority[t];
            for k in 1..(bins - 1) {
                let bw = carve_band_w[k];
                let (target_m, target_s) = if opts.carve > 0.0 && bw > 0.0 {
                    let mut comp_e = 0.0_f32;
                    for u in 0..total_tracks {
                        if u == t {
                            continue;
                        }
                        let dp = eff_priority[u] - my_p;
                        if dp > 0.02 {
                            let p_w = (dp / 0.42).clamp(0.30, 1.35);
                            let m = smooth_mid_mag[u][k];
                            comp_e += p_w * m * m;
                        }
                    }
                    let comp_mag = comp_e.sqrt();
                    let my_mag = smooth_mid_mag[t][k];
                    // Scaled noise threshold in FFT bin magnitude units.
                    let noise_floor = 0.002 * n as f32 * 0.05;
                    if comp_mag > noise_floor {
                        let dominance =
                            (comp_mag / (comp_mag + 0.32 * my_mag + noise_floor)).clamp(0.0, 1.0);
                        let cut = (opts.carve * dominance * bw).clamp(0.0, opts.carve);
                        (1.0 - cut, 1.0 - 0.25 * cut)
                    } else {
                        (1.0, 1.0)
                    }
                } else {
                    (1.0, 1.0)
                };

                let alpha_m = if target_m < mask_mid[t][k] { 0.58 } else { 0.22 };
                let alpha_s = if target_s < mask_side[t][k] { 0.58 } else { 0.22 };
                mask_mid[t][k] += alpha_m * (target_m - mask_mid[t][k]);
                mask_side[t][k] += alpha_s * (target_s - mask_side[t][k]);
            }
        }

        // C. Apply Mid-only carving, sub-band clarity, and zero-mono-error overtone scatter,
        //    then accumulate into stereo mix spectrum.
        mix_mid.fill(Complex32::new(0.0, 0.0));
        mix_side.fill(Complex32::new(0.0, 0.0));

        for t in 0..total_tracks {
            let role = track_roles[t];
            let do_scatter = opts.scatter > 0.0 && role.scatter_enabled();
            let is_perc = role == TrackRole::Perc;

            // Precompute band orbit angles for this track and hop.
            let mut band_orbit = [0.0_f32; SCATTER_BANDS];
            let mut band_rot = [Complex32::new(1.0, 0.0); SCATTER_BANDS];
            if do_scatter {
                for b in 0..SCATTER_BANDS {
                    let pan = (scatter_phase0[t][b] + scatter_omega[t][b] * time_s).sin();
                    band_orbit[b] = pan;
                    let (qs, qc) = (0.35 * pan).sin_cos();
                    band_rot[b] = Complex32::new(qc, qs);
                }
            }

            let mut frame_power = 0.0_f64;

            for k in 0..bins {
                let mut m_val = cur_mid[t][k];
                let mut s_val = cur_side[t][k];

                // 1. Mid-only dynamic spectral carving (140..6500 Hz) + gentle Side preserve.
                let gm = mask_mid[t][k];
                let gs = mask_side[t][k];
                if k > 0 && k < bins - 1 {
                    if t < user_tracks && is_carve_bin[k] {
                        let e_before = f64::from(m_val.norm_sqr());
                        if e_before > 1e-6 {
                            let db = (-20.0 * gm.max(1e-4).log10()).max(0.0);
                            carve_db_weighted_sum[t] += f64::from(db) * e_before;
                            carve_weight_sum[t] += e_before;
                            if db > max_carve_db[t] {
                                max_carve_db[t] = db;
                            }
                        }
                    }
                    m_val *= gm;
                    s_val *= gs;
                }

                // 2. Sub-band clarity: mono-focus < 120 Hz & duck non-perc sub during kick peaks.
                s_val *= sub_side_w[k];
                if !is_perc && sub_duck_w[k] > 0.0 {
                    let duck_g = 1.0 - sub_duck_w[k] * (1.0 - sub_duck_env);
                    m_val *= duck_g;
                    s_val *= duck_g;
                }

                // 3. Built-in Harmonic Overtone Stereo Scatter (> 450 Hz) on Side ONLY -> zero mono error!
                if do_scatter && scatter_ramp[k] > 0.0 && k > 0 && k < bins - 1 {
                    let b = bin_scatter_band[k];
                    let scatter_gain = 0.56 * opts.scatter * scatter_ramp[k] * band_orbit[b];
                    s_val += m_val * band_rot[b] * scatter_gain;
                }

                mix_mid[k] += m_val;
                mix_side[k] += s_val;

                if t < user_tracks {
                    let mult = if k == 0 || k == bins - 1 { 1.0 } else { 2.0 };
                    frame_power += mult * f64::from(m_val.norm_sqr() + s_val.norm_sqr());
                }
            }

            if t < user_tracks {
                track_out_power_sum[t] += frame_power;
            }
        }

        // D. Update 1-hop-lag causal detector state from current hop's raw analyzed spectra.
        let mut perc_sub_p = 0.0_f64;
        for t in 0..total_tracks {
            let mut flux_num = 0.0_f32;
            let mut flux_den = 0.0_f32;
            let is_perc = track_roles[t] == TrackRole::Perc;
            for k in 0..bins {
                let mag = cur_mid[t][k].norm();
                if is_carve_bin[k] {
                    flux_num += (mag - lag_mid_mag[t][k]).max(0.0);
                    flux_den += mag;
                }
                if is_perc && is_sub_bin[k] {
                    perc_sub_p += 2.0 * f64::from(cur_mid[t][k].norm_sqr());
                }
                lag_mid_mag[t][k] = mag;
            }
            let flux = (flux_num / (flux_den + 1e-4)).clamp(0.0, 1.0);
            let alpha = if flux > onset_boost[t] { 0.68 } else { 0.18 };
            onset_boost[t] += alpha * (flux - onset_boost[t]);
        }
        // Calibrate percussive sub RMS using Hann window squared energy (~0.375 * N).
        let perc_sub_rms = (perc_sub_p / (n as f64 * 0.375 * n as f64)).sqrt() as f32;
        lag_perc_sub_rms = perc_sub_rms;

        // E. Single stereo inverse FFT (`L + i R`) and COLA overlap-add.
        let l0 = mix_mid[0].re + mix_side[0].re;
        let r0 = mix_mid[0].re - mix_side[0].re;
        work_buf[0] = Complex32::new(l0, r0);

        let ln = mix_mid[n / 2].re + mix_side[n / 2].re;
        let rn = mix_mid[n / 2].re - mix_side[n / 2].re;
        work_buf[n / 2] = Complex32::new(ln, rn);

        for k in 1..(n / 2) {
            let lk = mix_mid[k] + mix_side[k];
            let rk = mix_mid[k] - mix_side[k];
            // Z[k] = L_k + i * R_k
            work_buf[k] = Complex32::new(lk.re - rk.im, lk.im + rk.re);
            // Z[N-k] = L_k* + i * R_k*
            work_buf[n - k] = Complex32::new(lk.re + rk.im, -lk.im + rk.re);
        }

        inverse.process_with_scratch(&mut work_buf, &mut fft_scratch);

        for j in 0..n {
            let idx = win_start + j as isize;
            if idx >= 0 && (idx as usize) < frames {
                let scale = window[j] * inv_ola_norm;
                desk_mix[idx as usize][0] += work_buf[j].re * scale;
                desk_mix[idx as usize][1] += work_buf[j].im * scale;
            }
        }
    }

    // 4. Mastering Bus: subtle air clarity + MasterGlue + end fade + smooth causal envelope limiter.
    let mut raw_peak = 0.0_f32;
    let mut master_peak = 0.0_f32;
    let mut master_sq_sum = 0.0_f64;

    let air_coeff = pole_f64(9_200.0, f64::from(rate)) as f32;
    let mut air_lp = [0.0_f32; 2];
    let mut glue = MasterGlue::new(rate);

    let ceiling = opts.target_peak.min(0.99);
    let knee_start = ceiling * 0.88;
    let headroom = ceiling - knee_start;
    let lim_rel_coeff = (-1.0 / (0.085 * rate as f32)).exp();
    let mut lim_env = 0.0_f32;

    let fade = (rate as usize / 20).min(frames / 4).max(1);
    let mut master = vec![[0.0_f32; 2]; frames];

    for i in 0..frames {
        let raw = desk_mix[i];
        require(
            raw[0].is_finite() && raw[1].is_finite(),
            "nonfinite desk mix sample",
        )?;
        raw_peak = raw_peak.max(raw[0].abs()).max(raw[1].abs());

        // Subtle 9.2 kHz air clarity shelf.
        let mut s = raw;
        for ch in 0..2 {
            air_lp[ch] = flush_f32(air_lp[ch] + air_coeff * (s[ch] - air_lp[ch]));
            let hi = s[ch] - air_lp[ch];
            s[ch] += 0.08 * (hi / (1.0 + 0.30 * hi.abs()));
        }

        // Studio VCA glue + sub-mono tightening.
        s = glue.process(s);

        // Smooth fade to exact [0.0, 0.0] on final frame.
        let left = frames - 1 - i;
        if left < fade {
            let fg = left as f32 / fade as f32;
            s[0] *= fg;
            s[1] *= fg;
        }

        // Smooth strictly-causal envelope limiter with C1 hyperbolic knee:
        // guarantees |s| <= opts.target_peak < 1.0 on every sample.
        let inst = s[0].abs().max(s[1].abs());
        if inst > lim_env {
            lim_env = inst;
        } else {
            lim_env = flush_f32(inst + lim_rel_coeff * (lim_env - inst));
        }
        let lim_gain = if lim_env > knee_start {
            let excess = lim_env - knee_start;
            let target_env = knee_start + headroom * (excess / (excess + headroom));
            target_env / lim_env
        } else {
            1.0
        };
        s[0] *= lim_gain;
        s[1] *= lim_gain;

        if left == 0 {
            s = [0.0, 0.0];
        }

        require(
            s[0].is_finite() && s[1].is_finite() && s[0].abs() < 1.0 && s[1].abs() < 1.0,
            "master limiter output exceeded bounds",
        )?;

        master[i] = s;
        master_peak = master_peak.max(s[0].abs()).max(s[1].abs());
        master_sq_sum += 0.5 * (f64::from(s[0]) * f64::from(s[0]) + f64::from(s[1]) * f64::from(s[1]));
    }

    let master_rms = (master_sq_sum / frames as f64).sqrt() as f32;
    let mono_sub_corr = measure_sub_correlation(&master, rate, 115.0);

    // 5. Assemble per-track telemetry.
    let mut track_reports = Vec::with_capacity(user_tracks);
    for i in 0..user_tracks {
        let st = &spatial_states[i];
        let avg_carve_db = if carve_weight_sum[i] > 0.0 {
            (carve_db_weighted_sum[i] / carve_weight_sum[i]) as f32
        } else {
            0.0
        };
        let mean_azimuth_deg = if st.az_count > 0.0 {
            (st.az_sum_deg / st.az_count) as f32
        } else {
            0.0
        };
        let output_rms = (track_out_power_sum[i] / (n as f64 * 1.5 * frames as f64)).sqrt() as f32;

        track_reports.push(TrackDeskTelemetry {
            name: tracks[i].name.clone(),
            role: tracks[i].role,
            avg_carve_db,
            max_carve_db: max_carve_db[i],
            mean_azimuth_deg,
            azimuth_travel_deg: st.az_travel_deg as f32,
            mean_distance_m: st.dist_m as f32,
            output_rms,
        });
    }

    let report = DeskReport {
        rate,
        frames,
        raw_peak,
        master_peak,
        master_rms,
        mono_sub_corr,
        avg_repulsion_deg,
        tracks: track_reports,
    };

    Ok((master, report))
}

fn read_stereo_wav(path: &Path) -> Result<(u32, Vec<Stereo>)> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    check_rate(spec.sample_rate)?;
    require(spec.channels == 2, "expected stereo WAV stem")?;
    let frames = reader.duration() as usize;
    require(frames > 0, "empty WAV stem")?;
    let mut out = Vec::with_capacity(frames);
    if spec.sample_format == hound::SampleFormat::Float {
        let mut iter = reader.samples::<f32>();
        for _ in 0..frames {
            let l = iter.next().ok_or("truncated stereo WAV")??;
            let r = iter.next().ok_or("truncated stereo WAV")??;
            require(l.is_finite() && r.is_finite(), "nonfinite WAV stem sample")?;
            out.push([l, r]);
        }
    } else {
        let scale = 2.0_f32.powi(i32::from(spec.bits_per_sample) - 1);
        let mut iter = reader.samples::<i32>();
        for _ in 0..frames {
            let l = iter.next().ok_or("truncated stereo WAV")?? as f32 / scale;
            let r = iter.next().ok_or("truncated stereo WAV")?? as f32 / scale;
            require(l.is_finite() && r.is_finite(), "nonfinite WAV stem sample")?;
            out.push([l, r]);
        }
    }
    Ok((spec.sample_rate, out))
}

/// Loads `score.json` and aligned stems from `bundle`, runs `mix_stems`, and writes
/// `master.wav`, `desk-report.json`, and `options.json` into `out` (creating `out`).
pub fn process_bundle(bundle: &Path, out: &Path, opts: &DeskOptions) -> Result<DeskReport> {
    opts.validate()?;
    let score: Score = load_json(&bundle.join("score.json"))?;
    score.validate()?;

    let mut stem_meta: Vec<(String, TrackRole, f32, Vec<Stereo>)> =
        Vec::with_capacity(score.tracks.len() + 1);
    let mut expected_rate: Option<u32> = None;
    let mut expected_frames: Option<usize> = None;

    for (i, track) in score.tracks.iter().enumerate() {
        let stem_path = bundle.join(format!("stems/{:02}-{}.wav", i + 1, track.name));
        let (rate, samples) = read_stereo_wav(&stem_path)?;
        if let Some(r) = expected_rate {
            require(rate == r, "stem sample rates disagree")?;
        } else {
            expected_rate = Some(rate);
        }
        if let Some(f) = expected_frames {
            require(samples.len() == f, "stem frame counts disagree")?;
        } else {
            expected_frames = Some(samples.len());
        }
        let role = TrackRole::from_track_name(&track.name, track.instrument.kind.percussion());
        stem_meta.push((track.name.clone(), role, track.pan, samples));
    }

    let reverb_path = bundle.join(format!("stems/{:02}-reverb.wav", score.tracks.len() + 1));
    if reverb_path.exists() {
        let (rate, samples) = read_stereo_wav(&reverb_path)?;
        if let Some(r) = expected_rate {
            require(rate == r, "reverb stem sample rate disagrees")?;
        }
        if let Some(f) = expected_frames {
            require(samples.len() == f, "reverb stem frame count disagrees")?;
        }
        stem_meta.push(("reverb".into(), TrackRole::Chamber, 0.0, samples));
    }

    let rate = expected_rate.ok_or("bundle contains no stems")?;
    let inputs: Vec<DeskTrackInput<'_>> = stem_meta
        .iter()
        .map(|(name, role, pan, samples)| DeskTrackInput {
            name: name.clone(),
            role: *role,
            pan_hint: *pan,
            samples: samples.as_slice(),
        })
        .collect();

    let (master, report) = mix_stems(&inputs, rate, score.seed, opts)?;

    std::fs::create_dir_all(out)?;
    let mut writer = export::float_wav(&out.join("master.wav"), rate)?;
    export::samples(&mut writer, &master)?;
    writer.finalize()?;
    save_json(&out.join("desk-report.json"), &report)?;
    save_json(&out.join("options.json"), opts)?;

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine_stereo(frames: usize, rate: u32, hz: f32, amp_l: f32, amp_r: f32, phase: f32) -> Vec<Stereo> {
        (0..frames)
            .map(|i| {
                let s = (std::f32::consts::TAU * hz * i as f32 / rate as f32 + phase).sin();
                [s * amp_l, s * amp_r]
            })
            .collect()
    }

    #[test]
    fn modal_chamber_block_split_continuity_and_bounded_energy() {
        let rate = 48_000;
        let frames = 24_000;
        let mut input = vec![[0.0_f32; 2]; frames];
        // Excite with a stereo multi-harmonic burst in the first 4000 samples.
        for (i, dst) in input.iter_mut().enumerate().take(4_000) {
            let env = (1.0 - i as f32 / 4_000.0).powi(2);
            let t = i as f32 / rate as f32;
            let s1 = (std::f32::consts::TAU * 110.0 * t).sin();
            let s2 = (std::f32::consts::TAU * 330.0 * t).sin();
            let s3 = (std::f32::consts::TAU * 550.0 * t).sin();
            dst[0] = env * (0.5 * s1 + 0.3 * s2 + 0.2 * s3);
            dst[1] = env * (0.4 * s1 + 0.35 * s2 - 0.15 * s3);
        }

        // Contiguous run
        let mut whole = ModalChamber::new(rate, 110.0, 0.35, 4242);
        let freqs = whole.mode_frequencies();
        assert_eq!(freqs.len(), 24);
        assert!(freqs.iter().all(|&f| f.is_finite() && f >= 20.0 && f < 0.35 * rate as f64));
        let mut out_whole = vec![[0.0_f32; 2]; frames];
        whole.process_block(&input, &mut out_whole);

        // Arbitrarily split sub-block run
        let mut split = ModalChamber::new(rate, 110.0, 0.35, 4242);
        let mut out_split = vec![[0.0_f32; 2]; frames];
        let splits = [0, 1, 17, 128, 513, 2047, 4000, 9999, 15432, frames];
        for w in splits.windows(2) {
            let (a, b) = (w[0], w[1]);
            split.process_block(&input[a..b], &mut out_split[a..b]);
        }

        // Bit-identical continuity across arbitrary splits
        for i in 0..frames {
            assert_eq!(out_whole[i][0].to_bits(), out_split[i][0].to_bits(), "L mismatch at {i}");
            assert_eq!(out_whole[i][1].to_bits(), out_split[i][1].to_bits(), "R mismatch at {i}");
        }

        // Non-trivial resonant tail and strictly bounded finite energy
        let peak = out_whole
            .iter()
            .flat_map(|s| s.iter().copied())
            .fold(0.0_f32, |acc, x| {
                assert!(x.is_finite());
                acc.max(x.abs())
            });
        assert!(peak > 0.01 && peak < 0.95, "unexpected peak: {peak}");
        let tail_rms = (out_whole[12_000..]
            .iter()
            .map(|s| 0.5 * (s[0] * s[0] + s[1] * s[1]))
            .sum::<f32>()
            / 12_000.0)
            .sqrt();
        assert!(tail_rms > 1e-4, "expected audible sympathetic ring tail, got {tail_rms}");

        // Smooth retuning mid-ring stays finite, click-free, bounded, and updates frequencies
        let before_f0 = whole.mode_frequencies()[0];
        let boundary_last = out_whole[frames - 1];
        whole.retune_gently(146.83, Some(440.0), 0.65);
        let silence = vec![[0.0_f32; 2]; 12_000];
        let mut retuned_tail = vec![[0.0_f32; 2]; 12_000];
        whole.process_block(&silence, &mut retuned_tail);
        let step_jump = (retuned_tail[0][0] - boundary_last[0])
            .abs()
            .max((retuned_tail[0][1] - boundary_last[1]).abs());
        assert!(
            step_jump < 0.05,
            "unexpected click discontinuity on retune_gently: {step_jump}"
        );
        let after_f = whole.mode_frequencies();
        assert!((after_f[0] - before_f0).abs() > 15.0);
        assert!(after_f.iter().all(|&f| f.is_finite() && f < 0.35 * rate as f64));
        assert!(retuned_tail.iter().flat_map(|s| s.iter()).all(|x| x.is_finite() && x.abs() < 0.95));
    }

    #[test]
    fn tail_spectrum_handles_short_zero_padded_and_silent_slices() {
        let rate = 48_000;
        let empty = analyze_tail_spectrum(&[], rate, &[], 60.0, 4000.0);
        assert!(empty.peaks.is_empty() && empty.rms == 0.0 && empty.peak == 0.0);

        let silence = vec![[0.0_f32; 2]; 2048];
        let quiet = analyze_tail_spectrum(&silence, rate, &[], 60.0, 4000.0);
        assert!(quiet.peaks.is_empty() && quiet.rms == 0.0 && quiet.centroid_hz == 0.0);

        // Short 2048-frame slice zero-padded to 8192 should still recover an off-bin sine accurately.
        let target_hz = 447.25_f32;
        let short = sine_stereo(2048, rate, target_hz, 0.4, 0.4, 0.0);
        let obs = analyze_tail_spectrum(&short, rate, &[], 80.0, 4000.0);
        assert!(!obs.peaks.is_empty(), "expected peak in short zero-padded tail");
        let err_cents = (1200.0 * (obs.peaks[0].hz / target_hz).log2()).abs();
        assert!(
            err_cents < 3.0,
            "short tail peak error {err_cents:.2} cents >= 3.0 (got {} Hz)",
            obs.peaks[0].hz
        );
    }

    #[test]
    fn tail_spectrum_recovers_off_bin_sines_under_3_cents_and_excludes_fundamentals() {
        let rate = 48_000;
        let frames = 12_000;
        // Off-bin frequencies (48000 / 8192 = 5.859375 Hz per bin):
        let f_excluded = 220.0_f32;
        let f_overtone1 = 332.45_f32; // ~56.74 bins (off-bin!)
        let f_overtone2 = 589.15_f32; // ~100.55 bins (off-bin!)
        let f_high = 3120.7_f32;

        let audio: Vec<Stereo> = (0..frames)
            .map(|i| {
                let t = i as f32 / rate as f32;
                let a = 0.45 * (std::f32::consts::TAU * f_excluded * t).sin();
                let b = 0.30 * (std::f32::consts::TAU * f_overtone1 * t).sin();
                let c = 0.22 * (std::f32::consts::TAU * f_overtone2 * t).sin();
                let d = 0.12 * (std::f32::consts::TAU * f_high * t).sin();
                [a + b + c + d, a + 0.8 * b - 0.6 * c + d]
            })
            .collect();

        let obs = analyze_tail_spectrum(&audio, rate, &[f_excluded], 80.0, 4000.0);
        assert!(!obs.peaks.is_empty());

        // Excluded 220 Hz fundamental must NOT appear (nor anything within ±65 cents)
        for p in &obs.peaks {
            let cents_from_excluded = (1200.0 * (p.hz / f_excluded).log2()).abs();
            assert!(
                cents_from_excluded > 65.0,
                "excluded peak leaked: {} Hz ({cents_from_excluded:.1} cents)",
                p.hz
            );
        }

        // Both off-bin overtones must be recovered to < 3 cents!
        for &target in &[f_overtone1, f_overtone2, f_high] {
            let best = obs
                .peaks
                .iter()
                .min_by(|x, y| {
                    (x.hz - target)
                        .abs()
                        .total_cmp(&(y.hz - target).abs())
                })
                .expect("expected recovered peak");
            let err_cents = (1200.0 * (best.hz / target).log2()).abs();
            assert!(
                err_cents < 3.0,
                "target {target} Hz recovered as {} Hz ({err_cents:.2} cents >= 3.0)",
                best.hz
            );
            assert!(best.prominence_db > 15.0);
        }

        assert!(obs.low_mid_rms > 0.20);
        assert!(obs.mid_rms > 0.10);
        assert!(obs.high_rms > 0.05);
        assert!(obs.stereo_width > 0.05);
        assert!(obs.centroid_hz > 250.0 && obs.centroid_hz < 2000.0);
        assert!(obs.rms > 0.25 && obs.peak > 0.5);
    }

    #[test]
    fn mix_stems_carving_snr_sub_mono_repulsion_bounds_and_determinism() {
        let rate = 48_000;
        let frames = 48_000; // 1.0 second

        // Foreground Hook: clear harmonic motif around 620 Hz (mono center)
        let hook: Vec<Stereo> = (0..frames)
            .map(|i| {
                let t = i as f32 / rate as f32;
                let s = 0.40 * (std::f32::consts::TAU * 620.0 * t).sin()
                    + 0.20 * (std::f32::consts::TAU * 1240.0 * t).sin();
                [s, s]
            })
            .collect();

        // Competing Pad: overlapping 605 Hz + 635 Hz + wide stereo shimmer at 1860 Hz
        let pad: Vec<Stereo> = (0..frames)
            .map(|i| {
                let t = i as f32 / rate as f32;
                let m = 0.36 * (std::f32::consts::TAU * 605.0 * t + 0.4).sin()
                    + 0.26 * (std::f32::consts::TAU * 635.0 * t + 1.1).sin();
                let side = 0.22 * (std::f32::consts::TAU * 1860.0 * t).sin();
                [m + side, m - side]
            })
            .collect();

        // Wide sub-bass test input (deliberately wide stereo at 60 Hz to verify <115 Hz mono focus!)
        let sub_bass: Vec<Stereo> = (0..frames)
            .map(|i| {
                let t = i as f32 / rate as f32;
                let l = 0.42 * (std::f32::consts::TAU * 60.0 * t).sin();
                let r = 0.42 * (std::f32::consts::TAU * 60.0 * t + 1.35).sin();
                [l, r]
            })
            .collect();

        // Second spatial overlapping track at center to verify 3D centroid repulsion
        let lead = sine_stereo(frames, rate, 650.0, 0.30, 0.30, 0.7);

        let inputs = [
            DeskTrackInput {
                name: "hook".into(),
                role: TrackRole::Hook,
                pan_hint: 0.0,
                samples: &hook,
            },
            DeskTrackInput {
                name: "lead".into(),
                role: TrackRole::Lead,
                pan_hint: 0.0,
                samples: &lead,
            },
            DeskTrackInput {
                name: "pad".into(),
                role: TrackRole::Pad,
                pan_hint: 0.0,
                samples: &pad,
            },
            DeskTrackInput {
                name: "sub-bass".into(),
                role: TrackRole::Bass,
                pan_hint: 0.0,
                samples: &sub_bass,
            },
        ];

        // 1. Carve = 0.85 vs Carve = 0.0 (space = 0.0 first to isolate pure Mid carving SNR)
        let opts_uncarved = DeskOptions {
            carve: 0.0,
            space: 0.0,
            scatter: 0.0,
            chamber: 0.0,
            binaural: true,
            target_peak: 0.90,
        };
        let opts_carved = DeskOptions {
            carve: 0.85,
            space: 0.0,
            scatter: 0.0,
            chamber: 0.0,
            binaural: true,
            target_peak: 0.90,
        };

        // Two-track Hook vs Pad overlapping band test for clean direct Mid SNR measurement
        let pair_inputs = [
            DeskTrackInput {
                name: "hook".into(),
                role: TrackRole::Hook,
                pan_hint: 0.0,
                samples: &hook,
            },
            DeskTrackInput {
                name: "pad".into(),
                role: TrackRole::Pad,
                pan_hint: 0.0,
                samples: &pad,
            },
        ];
        let (mix_uncarved, rep_uncarved) =
            mix_stems(&pair_inputs, rate, 777, &opts_uncarved).expect("uncarved mix");
        let (mix_carved, rep_carved) =
            mix_stems(&pair_inputs, rate, 777, &opts_carved).expect("carved mix");

        // Pad Mid must be significantly carved while Hook stays untouched
        assert!(rep_uncarved.tracks[1].avg_carve_db < 0.01);
        assert!(
            rep_carved.tracks[1].avg_carve_db > 4.0,
            "expected >4 dB pad carve, got {}",
            rep_carved.tracks[1].avg_carve_db
        );
        assert!(
            rep_carved.tracks[0].avg_carve_db < 0.1,
            "hook should not be carved by pad: {}",
            rep_carved.tracks[0].avg_carve_db
        );

        // Measure direct Hook-to-Pad Mid SNR in the steady interior [8192..40000)
        // by computing correlation power against the 620 Hz Hook carrier vs 605/635 Hz Pad interferers.
        let mid_tone_power = |buf: &[Stereo], hz: f64| -> f64 {
            let mut re = 0.0_f64;
            let mut im = 0.0_f64;
            let slice = &buf[8_192..40_000];
            for (idx, &[l, r]) in slice.iter().enumerate() {
                let mid = 0.5 * (f64::from(l) + f64::from(r));
                let ang = TAU * hz * (idx + 8_192) as f64 / f64::from(rate);
                re += mid * ang.cos();
                im += mid * ang.sin();
            }
            (re * re + im * im) / (slice.len() as f64).powi(2)
        };
        let snr_db = |buf: &[Stereo]| -> f64 {
            let sig = mid_tone_power(buf, 620.0);
            let bg = mid_tone_power(buf, 605.0) + mid_tone_power(buf, 635.0);
            10.0 * (sig / bg.max(1e-18)).log10()
        };
        let snr_0 = snr_db(&mix_uncarved);
        let snr_85 = snr_db(&mix_carved);
        assert!(
            snr_85 > snr_0 + 4.0,
            "expected carved Mid SNR ({snr_85:.2} dB) > uncarved ({snr_0:.2} dB) + 4 dB"
        );

        // 2. Full 3D World + Carving + Scatter + Chamber + Mastering check
        let full_opts = DeskOptions {
            carve: 0.85,
            space: 0.80,
            scatter: 0.50,
            chamber: 0.35,
            binaural: true,
            target_peak: 0.88,
        };
        let (out_a, rep_a) = mix_stems(&inputs, rate, 1337, &full_opts).expect("full mix A");
        let (out_b, rep_b) = mix_stems(&inputs, rate, 1337, &full_opts).expect("full mix B");

        // Bit-exact deterministic replay
        assert_eq!(out_a.len(), frames);
        for i in 0..frames {
            assert_eq!(out_a[i][0].to_bits(), out_b[i][0].to_bits());
            assert_eq!(out_a[i][1].to_bits(), out_b[i][1].to_bits());
        }
        assert_eq!(rep_a.master_peak.to_bits(), rep_b.master_peak.to_bits());
        assert_eq!(rep_a.mono_sub_corr.to_bits(), rep_b.mono_sub_corr.to_bits());
        assert_eq!(rep_a.avg_repulsion_deg.to_bits(), rep_b.avg_repulsion_deg.to_bits());

        // Strict finite bounds, target_peak ceiling < 1.0, and exact [0.0, 0.0] final frame
        assert!(out_a.iter().flat_map(|s| s.iter()).all(|x| x.is_finite() && x.abs() < 1.0));
        assert!(
            rep_a.master_peak <= full_opts.target_peak + 1e-6 && rep_a.master_peak < 1.0,
            "master_peak {} exceeded target {}",
            rep_a.master_peak,
            full_opts.target_peak
        );
        assert_eq!(out_a[frames - 1], [0.0, 0.0]);

        // Sub-band (< 115 Hz) mono correlation must exceed 0.98 despite wide 60 Hz input!
        assert!(
            rep_a.mono_sub_corr > 0.98,
            "expected mono_sub_corr > 0.98, got {}",
            rep_a.mono_sub_corr
        );

        // Spectrally overlapping 3D spatial tracks must repel apart
        assert!(
            rep_a.avg_repulsion_deg > 2.0,
            "expected avg_repulsion_deg > 2.0, got {}",
            rep_a.avg_repulsion_deg
        );
        // Bass remains anchored at center (0 deg)
        assert_eq!(rep_a.tracks[3].mean_azimuth_deg, 0.0);
        assert_eq!(rep_a.tracks[3].azimuth_travel_deg, 0.0);
    }

    #[test]
    fn harmonic_scatter_preserves_zero_mono_error_and_non_overlapping_tracks_do_not_repel() {
        let rate = 48_000;
        let frames = 48_000;
        // Multi-harmonic pad below MasterGlue -10 dBFS threshold so pure Mid invariance is measurable.
        let pad: Vec<Stereo> = (0..frames)
            .map(|i| {
                let t = i as f32 / rate as f32;
                let s = 0.14 * (std::f32::consts::TAU * 900.0 * t).sin()
                    + 0.11 * (std::f32::consts::TAU * 1650.0 * t).sin()
                    + 0.08 * (std::f32::consts::TAU * 2700.0 * t).sin();
                [s, s]
            })
            .collect();
        let low_lead = sine_stereo(frames, rate, 220.0, 0.30, 0.30, 0.0);
        let high_pad = sine_stereo(frames, rate, 2800.0, 0.30, 0.30, 0.0);

        // Zero mono error check on overtone scatter
        let single = [DeskTrackInput {
            name: "pad".into(),
            role: TrackRole::Pad,
            pan_hint: 0.0,
            samples: &pad,
        }];
        let opts_no_scat = DeskOptions {
            carve: 0.0,
            space: 0.0,
            scatter: 0.0,
            chamber: 0.0,
            binaural: false,
            target_peak: 0.95,
        };
        let opts_scat = DeskOptions {
            scatter: 0.85,
            ..opts_no_scat.clone()
        };
        let (dry, _) = mix_stems(&single, rate, 99, &opts_no_scat).expect("dry scatter");
        let (wet, _) = mix_stems(&single, rate, 99, &opts_scat).expect("wet scatter");

        let mut side_rms_sq = 0.0_f64;
        let mut mono_err_max = 0.0_f32;
        for (&d, &w) in dry[2048..frames - 2400].iter().zip(&wet[2048..frames - 2400]) {
            let side = 0.5 * (w[0] - w[1]);
            side_rms_sq += f64::from(side * side);
            let m_d = 0.5 * (d[0] + d[1]);
            let m_w = 0.5 * (w[0] + w[1]);
            mono_err_max = mono_err_max.max((m_d - m_w).abs());
        }
        let side_rms = (side_rms_sq / (frames - 4448) as f64).sqrt();
        assert!(side_rms > 0.02, "expected non-trivial scattered stereo width, got {side_rms}");
        assert!(
            mono_err_max < 1e-3,
            "expected near-zero mono error from Side-only scatter, got {mono_err_max}"
        );

        // Non-overlapping spectral centroids (> 3 octaves apart) must not repel
        let separated = [
            DeskTrackInput {
                name: "lead".into(),
                role: TrackRole::Lead,
                pan_hint: 0.0,
                samples: &low_lead,
            },
            DeskTrackInput {
                name: "pad".into(),
                role: TrackRole::Pad,
                pan_hint: 0.0,
                samples: &high_pad,
            },
        ];
        let opts_space = DeskOptions {
            carve: 0.0,
            space: 0.8,
            scatter: 0.0,
            chamber: 0.0,
            binaural: true,
            target_peak: 0.90,
        };
        let (_, rep) = mix_stems(&separated, rate, 55, &opts_space).expect("separated mix");
        assert!(
            rep.avg_repulsion_deg < 1e-4,
            "widely separated centroids should not repel, got {}",
            rep.avg_repulsion_deg
        );
    }

    #[test]
    fn sub_band_ducks_non_perc_during_kick_peaks_and_process_bundle_roundtrips() {
        let rate = 48_000;
        let frames = 24_000;
        let bass = sine_stereo(frames, rate, 65.0, 0.35, 0.35, 0.0);
        let kick = sine_stereo(frames, rate, 55.0, 0.55, 0.55, 0.0);
        let silent_kick = vec![[0.0_f32; 2]; frames];

        let opts = DeskOptions {
            carve: 0.80,
            space: 0.0,
            scatter: 0.0,
            chamber: 0.0,
            binaural: false,
            target_peak: 0.90,
        };
        let (_, rep_no_kick) = mix_stems(
            &[
                DeskTrackInput {
                    name: "kick".into(),
                    role: TrackRole::Perc,
                    pan_hint: 0.0,
                    samples: &silent_kick,
                },
                DeskTrackInput {
                    name: "bass".into(),
                    role: TrackRole::Bass,
                    pan_hint: 0.0,
                    samples: &bass,
                },
            ],
            rate,
            11,
            &opts,
        )
        .expect("no kick mix");
        let (_, rep_with_kick) = mix_stems(
            &[
                DeskTrackInput {
                    name: "kick".into(),
                    role: TrackRole::Perc,
                    pan_hint: 0.0,
                    samples: &kick,
                },
                DeskTrackInput {
                    name: "bass".into(),
                    role: TrackRole::Bass,
                    pan_hint: 0.0,
                    samples: &bass,
                },
            ],
            rate,
            11,
            &opts,
        )
        .expect("with kick mix");
        assert!(
            rep_with_kick.tracks[1].output_rms < rep_no_kick.tracks[1].output_rms * 0.65,
            "expected bass sub to duck under kick: with={} vs without={}",
            rep_with_kick.tracks[1].output_rms,
            rep_no_kick.tracks[1].output_rms
        );

        // End-to-end process_bundle test using a real composed 2-bar bundle.
        use crate::music::{blend, ComposeOptions, Composer, PhraseSearch};
        use crate::render;
        let genre = blend("ambient", None).expect("ambient genre");
        let score = PhraseSearch
            .compose(ComposeOptions {
                seed: 2026,
                bars: 2,
                genre,
                creativity: 0.4,
                root: Some(57),
            })
            .expect("compose 2-bar score");
        let uniq = format!(
            "bangerlab-desk-bundle-{}-{}",
            std::process::id(),
            score.seed
        );
        let root_dir = std::env::temp_dir().join(uniq);
        let _ = std::fs::remove_dir_all(&root_dir);
        let bundle_dir = root_dir.join("bundle");
        let desk_out = root_dir.join("desk-out");
        std::fs::create_dir_all(&root_dir).expect("temp root");

        let render_opts = render::Options {
            rate: 16_000,
            threads: 1,
            memory_mib: 96,
            slab: 2048,
        };
        let render_rep =
            export::bundle(&bundle_dir, &score, render_opts, true).expect("export bundle");
        let desk_opts = DeskOptions::default();
        let desk_rep = process_bundle(&bundle_dir, &desk_out, &desk_opts).expect("process_bundle");

        assert_eq!(desk_rep.rate, render_rep.rate);
        assert_eq!(desk_rep.frames, render_rep.frames);
        assert!(desk_rep.master_peak <= desk_opts.target_peak + 1e-6 && desk_rep.master_peak < 1.0);
        assert!(desk_rep.mono_sub_corr > 0.95);
        assert!(desk_out.join("master.wav").exists());
        assert!(desk_out.join("desk-report.json").exists());
        assert!(desk_out.join("options.json").exists());

        let (wav_rate, wav_data) = read_stereo_wav(&desk_out.join("master.wav")).expect("read wav");
        assert_eq!(wav_rate, render_rep.rate);
        assert_eq!(wav_data.len(), render_rep.frames);
        assert_eq!(wav_data[wav_data.len() - 1], [0.0, 0.0]);
        let loaded_report: DeskReport =
            load_json(&desk_out.join("desk-report.json")).expect("load desk-report.json");
        let loaded_opts: DeskOptions =
            load_json(&desk_out.join("options.json")).expect("load options.json");
        assert_eq!(loaded_report.frames, desk_rep.frames);
        assert_eq!(loaded_opts.target_peak, desk_opts.target_peak);

        let _ = std::fs::remove_dir_all(&root_dir);
    }

    #[test]
    fn track_role_inference_and_options_validation() {
        assert_eq!(TrackRole::from_track_name("vocal-hook", false), TrackRole::Hook);
        assert_eq!(TrackRole::from_track_name("prism-lead", false), TrackRole::Lead);
        assert_eq!(TrackRole::from_track_name("scavenger-reply", false), TrackRole::Scavenger);
        assert_eq!(TrackRole::from_track_name("punch-kick", true), TrackRole::Perc);
        assert_eq!(TrackRole::from_track_name("sub-reese-bass", false), TrackRole::Bass);
        assert_eq!(TrackRole::from_track_name("hyper-glass-pad", false), TrackRole::Pad);
        assert_eq!(TrackRole::from_track_name("modal-chamber", false), TrackRole::Chamber);
        assert_eq!(TrackRole::from_track_name("sweep-riser-fx", false), TrackRole::Fx);

        assert!(DeskOptions::default().validate().is_ok());
        assert!(DeskOptions {
            target_peak: 1.0,
            ..DeskOptions::default()
        }
        .validate()
        .is_err());
        assert!(DeskOptions {
            carve: 1.2,
            ..DeskOptions::default()
        }
        .validate()
        .is_err());
    }
}
