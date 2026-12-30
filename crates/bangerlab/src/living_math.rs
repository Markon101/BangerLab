//! Living Mathematics Integration & Mathematical Cross-Coupling for BangerLab.
#![forbid(unsafe_code)]
//!
//! Integrates all four frontier mathematical kernels from [`crate::frontier::lab_math`]
//! into deterministic, `f64`-precision, 48 kHz stereo playable musical engines with
//! bounded, interpretable cross-coupling and independent A/B ablation controls:
//!
//! 1. [`AdaptiveTuningEngine`] — Sethares (1993) / Plomp-Levelt sensory dissonance
//!    and `ModalChamber` sympathetic resonance tuning (`anchor_strength` + `target_roughness`).
//! 2. [`WassersteinMorphVoice`] — 1D Optimal Transport (Wasserstein) spectral portamento
//!    synthesizer with continuous phase accumulators, exact L2 spectral balance,
//!    Nyquist pruning (`< 0.45 * rate`), and an explicit [`MorphMode::LinearCrossfadeControl`].
//! 3. [`SabraTurbulenceEngine`] — Reduced-order 16-shell helical Sabra turbulence cascade
//!    proxy (Lvov, Podivilov & Procaccia 1998). **Epistemic caveat:** this is a
//!    reduced-order 16-shell complex triad ODE proxy for turbulent modulation and
//!    intermittency, **not** a full 3D Navier-Stokes PDE solver.
//! 4. [`KuramotoGrooveEngine`] — 5-musician coupled-oscillator groove entrainment with
//!    adaptive coupling `K(t)`, polymetric subdivision ratios, external pulse grounding,
//!    collective rubato, and controlled fragmentation -> coordinated drop reunification.
//! 5. [`CrossCoupledOrchestra`] — Full stereo musical synthesis engine uniting all four
//!    mathematical systems with [`crate::desk::ModalChamber`] and [`crate::dsp::MasterGlue`],
//!    explicit toggleable cross-coupling ([`CouplingConfig`]), [`render_living_orchestra`],
//!    and matched-seed ablation runner [`run_living_math_ablation`].

use crate::{
    analysis::{self, AudioStats},
    check_rate,
    desk::ModalChamber,
    dsp::{MasterGlue, Stereo},
    export,
    frontier::lab_math::{
        dissonance_curve, find_local_consonance_minima, sethares_dissonance,
        wasserstein_distance_1d, wasserstein_morph_1d, KuramotoEnsemble, SabraCascade,
        SABRA_SHELLS,
    },
    require,
    rng::{derive, Rng},
    save_json, Result, SCHEMA,
};
use rustfft::num_complex::Complex64;
use serde::{Deserialize, Serialize};
use std::{
    f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU},
    fs,
    path::Path,
};

/// Strict Nyquist guard ratio aligned with BangerLab's numerical policy.
pub const NYQUIST_GUARD_RATIO: f64 = 0.45;
const NYQUIST_TAPER_START_RATIO: f64 = 0.41;

/// Fixed 5-musician ensemble size for [`KuramotoGrooveEngine`].
pub const GROOVE_MUSICIANS: usize = 5;

/// Control sub-block length (samples) for phase-continuous block-invariant synthesis.
const VOICE_CTRL_BLOCK: usize = 32;

/// Maximum simultaneous transport paths / oscillators inside [`WassersteinMorphVoice`].
const MAX_MORPH_PATHS: usize = 64;

/// Explicit scientific disclaimer recorded in manifests and ablation reports.
pub const SABRA_REDUCED_ORDER_CAVEAT: &str =
    "SabraTurbulenceEngine uses a reduced-order 16-shell helical Sabra triad cascade \
     (Lvov, Podivilov & Procaccia 1998) as a deterministic turbulent modulation and \
     intermittency proxy; it is NOT a 3D Navier-Stokes PDE simulation.";

#[inline]
fn flush_f64(x: f64) -> f64 {
    if x.abs() < 1e-30 {
        0.0
    } else {
        x
    }
}

#[inline]
fn smoothstep_f64(x: f64) -> f64 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn wrap_pi(angle: f64) -> f64 {
    (angle + PI).rem_euclid(TAU) - PI
}

#[inline]
fn midi_to_hz(midi: u8) -> f64 {
    440.0 * 2.0_f64.powf((f64::from(midi) - 69.0) / 12.0)
}

#[inline]
fn nyquist_taper(hz: f64, rate: f64) -> f64 {
    let lo = NYQUIST_TAPER_START_RATIO * rate;
    let hi = NYQUIST_GUARD_RATIO * rate;
    if !hz.is_finite() || hz <= 0.0 || hz >= hi {
        0.0
    } else if hz <= lo {
        1.0
    } else {
        let u = (hz - lo) / (hi - lo);
        0.5 * (1.0 + (PI * u).cos())
    }
}

/// BangerLab canonical smooth headroom knee above 0.80, strictly bounded below full scale.
#[inline]
fn master_soft_knee(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let mag = x.abs();
    let excess = (mag - 0.80).max(0.0);
    if excess == 0.0 {
        x
    } else {
        (0.80 + excess / (1.0 + excess * 5.5)).copysign(x)
    }
}

/// Inductive exact-L2 phase assignment for `m` equal-frequency sinusoids with
/// amplitudes `amps[k] = sqrt(power_k)`.
///
/// Places each successive phasor perpendicular to the running complex sum so that
/// `|sum_k amps[k] * exp(i * phases[k])|^2 == sum_k amps[k]^2` holds to machine
/// precision (`< 1e-14`), preventing both coherent amplification surges and
/// destructive cancellation when optimal-transport paths split or converge.
fn exact_l2_cluster_phases(amps: &[f64]) -> Vec<f64> {
    let mut phases = vec![0.0; amps.len()];
    let mut sum = Complex64::new(0.0, 0.0);
    for (idx, &a) in amps.iter().enumerate() {
        if a <= 0.0 || !a.is_finite() {
            continue;
        }
        let theta = if sum.norm_sqr() <= 1e-30 {
            0.0
        } else {
            (sum.arg() + FRAC_PI_2).rem_euclid(TAU)
        };
        phases[idx] = theta;
        let (s, c) = theta.sin_cos();
        sum += Complex64::new(a * c, a * s);
    }
    phases
}

// ============================================================================
// 1. AdaptiveTuningEngine (Sethares / Plomp-Levelt + ModalChamber resonances)
// ============================================================================

/// Configuration for [`AdaptiveTuningEngine`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdaptiveTuningConfig {
    /// Preserves unison (`deg 0`), perfect fifth (`deg 7`), and octave (`2.0`) tonal anchors.
    /// `0.0` allows full timbre-driven stretching; `1.0` locks unison, fifth, and octave exactly.
    pub anchor_strength: f64,
    /// `0.0` tunes each degree to local Sethares consonance minima; `1.0` moves smoothly
    /// up the local sensory roughness slope for controlled harmonic tension.
    pub target_roughness: f64,
    /// Maximum microtonal pull for interior chromatic degrees in cents (`1.0..=180.0`).
    pub max_shift_cents: f64,
    /// Grid resolution passed to [`dissonance_curve`] (`64..=10_000`).
    pub curve_steps: usize,
    /// Upper ratio bound of the Sethares dissonance curve (`2.0..=4.0`).
    /// Values `> 2.0` (default `2.6`) capture stretched pseudo-octaves of inharmonic timbres.
    pub ratio_max: f64,
    /// Relative spectral weight (`0.0..=1.0`) given to `ModalChamber` resonances when coupled.
    pub chamber_weight: f64,
    /// Optional render sample rate for strict `< 0.45 * rate` partial pruning.
    pub sample_rate: u32,
}

impl Default for AdaptiveTuningConfig {
    fn default() -> Self {
        Self {
            anchor_strength: 0.72,
            target_roughness: 0.0,
            max_shift_cents: 65.0,
            curve_steps: 481,
            ratio_max: 2.6,
            chamber_weight: 0.35,
            sample_rate: 48_000,
        }
    }
}

impl AdaptiveTuningConfig {
    pub fn validate(&self) -> Result<()> {
        check_rate(self.sample_rate)?;
        require(
            self.anchor_strength.is_finite() && (0.0..=1.0).contains(&self.anchor_strength),
            "AdaptiveTuningConfig: anchor_strength must be finite and in 0.0..=1.0",
        )?;
        require(
            self.target_roughness.is_finite() && (0.0..=1.0).contains(&self.target_roughness),
            "AdaptiveTuningConfig: target_roughness must be finite and in 0.0..=1.0",
        )?;
        require(
            self.max_shift_cents.is_finite() && (1.0..=180.0).contains(&self.max_shift_cents),
            "AdaptiveTuningConfig: max_shift_cents must be finite and in 1.0..=180.0",
        )?;
        require(
            (64..=10_000).contains(&self.curve_steps),
            "AdaptiveTuningConfig: curve_steps must be in 64..=10000",
        )?;
        require(
            self.ratio_max.is_finite() && (2.0..=4.0).contains(&self.ratio_max),
            "AdaptiveTuningConfig: ratio_max must be finite and in 2.0..=4.0",
        )?;
        require(
            self.chamber_weight.is_finite() && (0.0..=1.0).contains(&self.chamber_weight),
            "AdaptiveTuningConfig: chamber_weight must be finite and in 0.0..=1.0",
        )?;
        Ok(())
    }
}

/// Immutable snapshot of an adaptive microtonal scale produced by [`AdaptiveTuningEngine`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TuningSnapshot {
    pub root_hz: f64,
    /// Per-chromatic-degree microtonal offset relative to 12-TET in cents (`offsets_cents[0] == 0.0`).
    pub offsets_cents: [f64; 12],
    /// Effective octave / pseudo-octave frequency ratio (`2.0` when `anchor_strength == 1.0`).
    pub octave_ratio: f64,
    /// Shift of `octave_ratio` relative to `2.0` in cents.
    pub octave_shift_cents: f64,
    pub anchor_strength: f64,
    pub target_roughness: f64,
    /// Mean Sethares curve dissonance evaluated across the 12 tuned scale degrees.
    pub mean_dissonance: f64,
    /// Extracted local consonance minima ratios from [`find_local_consonance_minima`].
    pub minima_ratios: Vec<f64>,
    pub chamber_coupled: bool,
}

impl TuningSnapshot {
    /// Neutral 12-TET control snapshot (zero microtonal offsets, exact `2.0` octave).
    pub fn equal_temperament(root_hz: f64) -> Self {
        Self {
            root_hz: if root_hz.is_finite() && root_hz > 0.0 {
                root_hz
            } else {
                220.0
            },
            offsets_cents: [0.0; 12],
            octave_ratio: 2.0,
            octave_shift_cents: 0.0,
            anchor_strength: 1.0,
            target_roughness: 0.0,
            mean_dissonance: 0.0,
            minima_ratios: vec![1.0, 1.25, 4.0 / 3.0, 1.5, 2.0],
            chamber_coupled: false,
        }
    }

    /// Maps a MIDI note relative to `root_midi` to its timbre-adapted frequency in Hz.
    pub fn freq_for_midi(&self, root_midi: u8, midi: u8) -> f64 {
        let delta = i32::from(midi) - i32::from(root_midi);
        let oct = delta.div_euclid(12);
        let deg = delta.rem_euclid(12) as usize;
        let cents = 100.0 * deg as f64 + self.offsets_cents[deg];
        self.root_hz * self.octave_ratio.powi(oct) * 2.0_f64.powf(cents / 1200.0)
    }

    /// Mean absolute microtonal deviation across degrees `1..12` in cents.
    pub fn mean_abs_offset_cents(&self) -> f64 {
        self.offsets_cents[1..].iter().map(|x| x.abs()).sum::<f64>() / 11.0
    }

    /// Evaluates exact pairwise Sethares sensory dissonance of a tuned MIDI chord using
    /// [`sethares_dissonance`], applying partial ratios/amplitudes and Nyquist pruning.
    pub fn chord_dissonance(
        &self,
        root_midi: u8,
        midis: &[u8],
        partial_ratios: &[f64],
        partial_amps: &[f64],
        rate: u32,
    ) -> Result<f64> {
        check_rate(rate)?;
        require(!midis.is_empty(), "chord_dissonance: empty chord")?;
        require(
            !partial_ratios.is_empty() && partial_ratios.len() == partial_amps.len(),
            "chord_dissonance: mismatched or empty partial specification",
        )?;
        let nyq = NYQUIST_GUARD_RATIO * f64::from(rate);
        let mut freqs = Vec::with_capacity(midis.len() * partial_ratios.len());
        let mut amps = Vec::with_capacity(freqs.capacity());
        for &m in midis {
            let f0 = self.freq_for_midi(root_midi, m);
            for (&r, &a) in partial_ratios.iter().zip(partial_amps) {
                require(
                    r.is_finite() && r > 0.0 && a.is_finite() && a >= 0.0,
                    "chord_dissonance: partial ratios/amps must be finite and valid",
                )?;
                let hz = f0 * r;
                if hz > 0.0 && hz < nyq && a > 0.0 {
                    freqs.push(hz);
                    amps.push(a);
                }
            }
        }
        require(!freqs.is_empty(), "chord_dissonance: all partials pruned")?;
        sethares_dissonance(&freqs, &amps)
    }
}

/// Timbre-adapted microtonal tuning engine driven by Sethares / Plomp-Levelt
/// dissonance curves and live [`ModalChamber`] sympathetic resonances.
#[derive(Clone, Debug)]
pub struct AdaptiveTuningEngine {
    config: AdaptiveTuningConfig,
    snapshot: TuningSnapshot,
}

impl AdaptiveTuningEngine {
    pub fn new(root_hz: f64, config: AdaptiveTuningConfig) -> Result<Self> {
        config.validate()?;
        require(
            root_hz.is_finite()
                && root_hz > 16.0
                && root_hz < NYQUIST_GUARD_RATIO * f64::from(config.sample_rate),
            "AdaptiveTuningEngine: root_hz must be finite and within playable Nyquist bounds",
        )?;
        Ok(Self {
            config,
            snapshot: TuningSnapshot::equal_temperament(root_hz),
        })
    }

    pub fn config(&self) -> &AdaptiveTuningConfig {
        &self.config
    }

    pub fn snapshot(&self) -> &TuningSnapshot {
        &self.snapshot
    }

    pub fn set_anchor_strength(&mut self, anchor_strength: f64) -> Result<()> {
        require(
            anchor_strength.is_finite() && (0.0..=1.0).contains(&anchor_strength),
            "AdaptiveTuningEngine: anchor_strength must be in 0.0..=1.0",
        )?;
        self.config.anchor_strength = anchor_strength;
        Ok(())
    }

    pub fn set_target_roughness(&mut self, target_roughness: f64) -> Result<()> {
        require(
            target_roughness.is_finite() && (0.0..=1.0).contains(&target_roughness),
            "AdaptiveTuningEngine: target_roughness must be in 0.0..=1.0",
        )?;
        self.config.target_roughness = target_roughness;
        Ok(())
    }

    pub fn set_chamber_weight(&mut self, chamber_weight: f64) -> Result<()> {
        require(
            chamber_weight.is_finite() && (0.0..=1.0).contains(&chamber_weight),
            "AdaptiveTuningEngine: chamber_weight must be in 0.0..=1.0",
        )?;
        self.config.chamber_weight = chamber_weight;
        Ok(())
    }

    /// Recomputes the adaptive microtonal scale from an active instrument partial
    /// spectrum `(inst_freqs_hz, inst_amps)` and optional [`ModalChamber`] mode
    /// frequencies (`chamber_modes_hz`).
    pub fn update_from_spectra(
        &mut self,
        root_hz: f64,
        inst_freqs_hz: &[f64],
        inst_amps: &[f64],
        chamber_modes_hz: Option<&[f64]>,
    ) -> Result<&TuningSnapshot> {
        let nyq = NYQUIST_GUARD_RATIO * f64::from(self.config.sample_rate);
        require(
            root_hz.is_finite() && root_hz > 16.0 && root_hz < nyq,
            "AdaptiveTuningEngine: invalid root_hz",
        )?;
        require(
            !inst_freqs_hz.is_empty() && inst_freqs_hz.len() == inst_amps.len(),
            "AdaptiveTuningEngine: instrument freqs and amps must be non-empty and equal length",
        )?;

        let mut inst_pairs: Vec<(f64, f64)> = Vec::with_capacity(inst_freqs_hz.len());
        for (&f, &a) in inst_freqs_hz.iter().zip(inst_amps) {
            require(
                f.is_finite() && f > 0.0 && a.is_finite() && a >= 0.0,
                "AdaptiveTuningEngine: instrument partials must be finite and valid",
            )?;
            if f < nyq && a > 0.0 {
                inst_pairs.push((f, a));
            }
        }
        require(
            !inst_pairs.is_empty(),
            "AdaptiveTuningEngine: no positive instrument partials below Nyquist guard",
        )?;
        // Keep up to 12 strongest instrument partials for bounded deterministic runtime.
        inst_pairs.sort_by(|x, y| y.1.total_cmp(&x.1).then_with(|| x.0.total_cmp(&y.0)));
        inst_pairs.truncate(12);
        let inst_sum: f64 = inst_pairs.iter().map(|&(_, a)| a).sum();
        require(inst_sum > 0.0, "AdaptiveTuningEngine: zero instrument mass")?;

        let mut chamber_pairs: Vec<(f64, f64)> = Vec::new();
        if let Some(modes) = chamber_modes_hz {
            if self.config.chamber_weight > 0.0 && !modes.is_empty() {
                for (idx, &hz) in modes.iter().take(12).enumerate() {
                    if hz.is_finite() && hz > 16.0 && hz < nyq {
                        let w = 1.0 / (1.0 + idx as f64).powf(0.55);
                        chamber_pairs.push((hz, w));
                    }
                }
            }
        }
        let chamber_coupled = !chamber_pairs.is_empty();
        let w_ch = if chamber_coupled {
            self.config.chamber_weight
        } else {
            0.0
        };
        let w_inst = 1.0 - w_ch;

        let mut combined_f = Vec::with_capacity(inst_pairs.len() + chamber_pairs.len());
        let mut combined_a = Vec::with_capacity(combined_f.capacity());
        for (f, a) in inst_pairs {
            combined_f.push(f);
            combined_a.push((a / inst_sum) * w_inst);
        }
        if chamber_coupled {
            let ch_sum: f64 = chamber_pairs.iter().map(|&(_, a)| a).sum();
            for (f, a) in chamber_pairs {
                combined_f.push(f);
                combined_a.push((a / ch_sum) * w_ch);
            }
        }

        let curve = dissonance_curve(
            &combined_f,
            &combined_a,
            1.0,
            self.config.ratio_max,
            self.config.curve_steps,
        )?;
        let minima = find_local_consonance_minima(&curve, 24);

        let anchor = self.config.anchor_strength;
        let roughness = self.config.target_roughness;
        let max_shift = self.config.max_shift_cents;

        // 1. Resolve octave / stretched pseudo-octave minimum in [1.75, ratio_max].
        let oct_min_ratio = minima
            .iter()
            .copied()
            .filter(|&(r, _)| r >= 1.75 && r <= self.config.ratio_max)
            .min_by(|a, b| {
                a.1.total_cmp(&b.1)
                    .then_with(|| (a.0 - 2.0).abs().total_cmp(&(b.0 - 2.0).abs()))
            })
            .map(|(r, _)| r)
            .unwrap_or_else(|| {
                curve
                    .iter()
                    .copied()
                    .filter(|&(r, _)| r >= 1.75 && r <= self.config.ratio_max)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or(2.0, |(r, _)| r)
            });
        let raw_oct_cents = (1200.0 * (oct_min_ratio / 2.0).log2()).clamp(-360.0, 420.0);
        let octave_shift_cents = (1.0 - anchor) * raw_oct_cents;
        let octave_ratio = 2.0 * 2.0_f64.powf(octave_shift_cents / 1200.0);

        // 2. Resolve each interior chromatic degree `1..12` from curve + minima + roughness target.
        let mut offsets_cents = [0.0; 12];
        let mut dissonance_sum = Self::sample_curve(&curve, 1.0);

        for (deg, offset_slot) in offsets_cents.iter_mut().enumerate().skip(1) {
            let nominal_cents = 100.0 * deg as f64;
            let r_nom = 2.0_f64.powf(nominal_cents / 1200.0);
            let r_lo = (2.0_f64.powf((nominal_cents - max_shift) / 1200.0)).max(1.0);
            let r_hi =
                (2.0_f64.powf((nominal_cents + max_shift) / 1200.0)).min(self.config.ratio_max);

            let window: Vec<(f64, f64)> = curve
                .iter()
                .copied()
                .filter(|&(r, _)| r >= r_lo && r <= r_hi)
                .collect();
            if window.is_empty() {
                dissonance_sum += Self::sample_curve(&curve, r_nom);
                continue;
            }

            // Consonance ratio prefers an extracted local minimum inside the degree window.
            let (r_cons, d_min) = minima
                .iter()
                .copied()
                .filter(|&(r, _)| r >= r_lo && r <= r_hi)
                .min_by(|a, b| {
                    a.1.total_cmp(&b.1)
                        .then_with(|| (a.0 - r_nom).abs().total_cmp(&(b.0 - r_nom).abs()))
                })
                .unwrap_or_else(|| {
                    window
                        .iter()
                        .copied()
                        .min_by(|a, b| {
                            a.1.total_cmp(&b.1)
                                .then_with(|| (a.0 - r_nom).abs().total_cmp(&(b.0 - r_nom).abs()))
                        })
                        .unwrap()
                });

            let (r_rough, d_max) = window
                .iter()
                .copied()
                .max_by(|a, b| {
                    a.1.total_cmp(&b.1)
                        .then_with(|| (b.0 - r_nom).abs().total_cmp(&(a.0 - r_nom).abs()))
                })
                .unwrap();

            // Select ratio tracking desired sensory roughness along the local curve.
            let chosen_ratio = if roughness <= 1e-12 || (d_max - d_min) <= 1e-12 {
                r_cons
            } else if roughness >= 1.0 - 1e-12 {
                r_rough
            } else {
                let d_target = d_min + roughness * (d_max - d_min);
                let ref_r = r_cons + roughness * (r_rough - r_cons);
                window
                    .iter()
                    .copied()
                    .min_by(|a, b| {
                        let ea = (a.1 - d_target).abs();
                        let eb = (b.1 - d_target).abs();
                        ea.total_cmp(&eb)
                            .then_with(|| (a.0 - ref_r).abs().total_cmp(&(b.0 - ref_r).abs()))
                    })
                    .map_or(r_cons, |(r, _)| r)
            };

            let raw_shift = (1200.0 * (chosen_ratio / r_nom).log2()).clamp(-max_shift, max_shift);
            // Tonal anchor: perfect fifth (`deg == 7`) locks cleanly as `anchor_strength -> 1.0`.
            let final_shift = if deg == 7 {
                (1.0 - anchor) * raw_shift
            } else {
                raw_shift
            };
            *offset_slot = final_shift;
            let final_ratio = r_nom * 2.0_f64.powf(final_shift / 1200.0);
            dissonance_sum += Self::sample_curve(&curve, final_ratio);
        }

        self.snapshot = TuningSnapshot {
            root_hz,
            offsets_cents,
            octave_ratio,
            octave_shift_cents,
            anchor_strength: anchor,
            target_roughness: roughness,
            mean_dissonance: dissonance_sum / 12.0,
            minima_ratios: minima.into_iter().map(|(r, _)| r).collect(),
            chamber_coupled,
        };
        Ok(&self.snapshot)
    }

    /// Convenience helper combining an instrument spectrum with a live [`ModalChamber`].
    pub fn update_with_chamber(
        &mut self,
        root_hz: f64,
        inst_freqs_hz: &[f64],
        inst_amps: &[f64],
        chamber: &ModalChamber,
    ) -> Result<&TuningSnapshot> {
        let modes = chamber.mode_frequencies();
        self.update_from_spectra(root_hz, inst_freqs_hz, inst_amps, Some(&modes))
    }

    fn sample_curve(curve: &[(f64, f64)], ratio: f64) -> f64 {
        if curve.is_empty() {
            return 0.0;
        }
        let idx = curve.partition_point(|&(r, _)| r < ratio);
        if idx == 0 {
            curve[0].1
        } else if idx >= curve.len() {
            curve[curve.len() - 1].1
        } else {
            let (r0, d0) = curve[idx - 1];
            let (r1, d1) = curve[idx];
            if (r1 - r0).abs() <= 1e-15 {
                d1
            } else {
                let u = ((ratio - r0) / (r1 - r0)).clamp(0.0, 1.0);
                d0 + (d1 - d0) * u
            }
        }
    }
}

// ============================================================================
// 2. WassersteinMorphVoice (1D Optimal Transport Spectral Portamento)
// ============================================================================

/// Built-in harmonic, inharmonic, and chamber spectral archetypes for [`WassersteinMorphVoice`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpectralPreset {
    Saw,
    Choir,
    Organ,
    Bell,
    Glass,
    Chamber,
}

/// Morphing mode allowing direct A/B ablation between exact 1D Wasserstein spectral
/// transport and a matched-energy linear crossfade control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MorphMode {
    WassersteinTransport,
    LinearCrossfadeControl,
}

/// Normalized discrete spectrum `(ratios_or_hz, power_weights)` with `sum(power) == 1.0`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TimbreSpectrum {
    pub freqs: Vec<f64>,
    /// Normalized nonnegative spectral power weights (`sum == 1.0`).
    pub powers: Vec<f64>,
}

impl TimbreSpectrum {
    /// Builds a validated, sorted, coalesced, unit-power spectrum from frequencies
    /// (in Hz or relative ratios) and nonnegative power weights.
    pub fn from_powers(freqs: &[f64], powers: &[f64]) -> Result<Self> {
        require(
            !freqs.is_empty() && freqs.len() == powers.len(),
            "TimbreSpectrum: freqs and powers must be non-empty and equal length",
        )?;
        let mut pairs: Vec<(f64, f64)> = Vec::with_capacity(freqs.len());
        for (&f, &p) in freqs.iter().zip(powers) {
            require(
                f.is_finite() && f > 0.0 && p.is_finite() && p >= 0.0,
                "TimbreSpectrum: freqs must be finite > 0 and powers finite >= 0",
            )?;
            if p > 0.0 {
                pairs.push((f, p));
            }
        }
        require(!pairs.is_empty(), "TimbreSpectrum: total power must be > 0")?;
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut coalesced: Vec<(f64, f64)> = Vec::with_capacity(pairs.len());
        for (f, p) in pairs {
            if let Some(last) = coalesced.last_mut() {
                if (f - last.0).abs() <= 1e-12 * f.max(1.0) {
                    last.1 += p;
                    continue;
                }
            }
            coalesced.push((f, p));
        }
        // Cap partial count to guarantee bounded voice footprint <= MAX_MORPH_PATHS / 2.
        if coalesced.len() > 24 {
            coalesced.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.total_cmp(&b.0)));
            coalesced.truncate(24);
            coalesced.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let sum: f64 = coalesced.iter().map(|&(_, p)| p).sum();
        require(
            sum.is_finite() && sum > 0.0,
            "TimbreSpectrum: invalid total power",
        )?;
        let out_f = coalesced.iter().map(|&(f, _)| f).collect();
        let out_p = coalesced.iter().map(|&(_, p)| p / sum).collect();
        Ok(Self {
            freqs: out_f,
            powers: out_p,
        })
    }

    /// Builds a validated unit-power spectrum from partial amplitudes (`power = amp^2`).
    pub fn from_amplitudes(freqs: &[f64], amps: &[f64]) -> Result<Self> {
        require(
            !freqs.is_empty() && freqs.len() == amps.len(),
            "TimbreSpectrum::from_amplitudes: mismatched lengths",
        )?;
        let mut powers = Vec::with_capacity(amps.len());
        for &a in amps {
            require(
                a.is_finite() && a >= 0.0,
                "TimbreSpectrum::from_amplitudes: amplitudes must be finite and >= 0",
            )?;
            powers.push(a * a);
        }
        Self::from_powers(freqs, &powers)
    }

    /// Generates a built-in harmonic or inharmonic spectrum anchored at `base_hz`.
    pub fn preset(kind: SpectralPreset, base_hz: f64) -> Result<Self> {
        require(
            base_hz.is_finite() && base_hz > 16.0,
            "TimbreSpectrum::preset: base_hz must be finite and > 16 Hz",
        )?;
        match kind {
            SpectralPreset::Saw => {
                let freqs: Vec<f64> = (1..=16).map(|k| base_hz * k as f64).collect();
                let amps: Vec<f64> = (1..=16).map(|k| 1.0 / (k as f64).powf(1.08)).collect();
                Self::from_amplitudes(&freqs, &amps)
            }
            SpectralPreset::Choir => {
                // Warm vowel /ah/-/oo/ harmonic formant envelope.
                let freqs: Vec<f64> = (1..=16).map(|k| base_hz * k as f64).collect();
                let amps: Vec<f64> = freqs
                    .iter()
                    .enumerate()
                    .map(|(i, &hz)| {
                        let k = (i + 1) as f64;
                        let f1 = (-0.5 * ((hz - 620.0) / 210.0).powi(2)).exp();
                        let f2 = 0.72 * (-0.5 * ((hz - 1220.0) / 310.0).powi(2)).exp();
                        let f3 = 0.36 * (-0.5 * ((hz - 2650.0) / 480.0).powi(2)).exp();
                        (0.24 + 0.95 * f1 + f2 + f3) / k.powf(0.72)
                    })
                    .collect();
                Self::from_amplitudes(&freqs, &amps)
            }
            SpectralPreset::Organ => {
                let ratios = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 16.0];
                let amps = [1.0, 0.86, 0.52, 0.68, 0.24, 0.34, 0.42, 0.18, 0.16, 0.12];
                let freqs: Vec<f64> = ratios.iter().map(|&r| base_hz * r).collect();
                Self::from_amplitudes(&freqs, &amps)
            }
            SpectralPreset::Bell => {
                // Classic tubular/carillon inharmonic partial ratios.
                let ratios = [
                    0.50, 1.00, 1.183, 1.506, 2.00, 2.514, 2.662, 3.011, 3.685, 4.166, 5.433, 6.796,
                ];
                let amps = [
                    0.34, 0.85, 0.62, 0.48, 0.72, 0.42, 0.35, 0.38, 0.24, 0.28, 0.20, 0.15,
                ];
                let freqs: Vec<f64> = ratios.iter().map(|&r| base_hz * r).collect();
                Self::from_amplitudes(&freqs, &amps)
            }
            SpectralPreset::Glass => {
                // Bright struck-crystal / glass-armonica stretched modal ratios.
                let ratios = [
                    1.00, 2.318, 3.847, 4.915, 6.182, 7.641, 9.153, 10.89, 12.74, 14.92,
                ];
                let amps = [0.68, 0.76, 0.58, 0.46, 0.38, 0.30, 0.24, 0.19, 0.14, 0.11];
                let freqs: Vec<f64> = ratios.iter().map(|&r| base_hz * r).collect();
                Self::from_amplitudes(&freqs, &amps)
            }
            SpectralPreset::Chamber => {
                let ratios = [
                    1.0,
                    1.125,
                    4.0 / 3.0,
                    1.5,
                    2.0,
                    2.25,
                    2.5,
                    3.0,
                    3.5,
                    4.0,
                    5.0,
                    6.0,
                ];
                let amps = [
                    0.85, 0.46, 0.58, 0.72, 0.65, 0.42, 0.38, 0.44, 0.26, 0.30, 0.22, 0.16,
                ];
                let freqs: Vec<f64> = ratios.iter().map(|&r| base_hz * r).collect();
                Self::from_amplitudes(&freqs, &amps)
            }
        }
    }

    /// Builds a [`TimbreSpectrum`] directly from live [`ModalChamber::mode_frequencies`],
    /// transposed cleanly into the register of `base_hz`.
    pub fn from_chamber_modes(modes_hz: &[f64], base_hz: f64) -> Result<Self> {
        require(
            !modes_hz.is_empty() && base_hz.is_finite() && base_hz > 16.0,
            "TimbreSpectrum::from_chamber_modes: invalid chamber modes or base_hz",
        )?;
        let valid: Vec<f64> = modes_hz
            .iter()
            .copied()
            .filter(|&hz| hz.is_finite() && hz > 16.0)
            .take(16)
            .collect();
        require(
            !valid.is_empty(),
            "TimbreSpectrum::from_chamber_modes: no valid modes",
        )?;
        let chamber_root = valid[0];
        let scale = base_hz / chamber_root;
        let freqs: Vec<f64> = valid.iter().map(|&hz| (hz * scale).max(20.0)).collect();
        let amps: Vec<f64> = (0..valid.len())
            .map(|i| 1.0 / (1.0 + i as f64).powf(0.55))
            .collect();
        Self::from_amplitudes(&freqs, &amps)
    }

    /// Converts unit-power representation to partial amplitudes (`sqrt(power)`) for Sethares queries.
    pub fn amplitudes(&self) -> Vec<f64> {
        self.powers.iter().map(|&p| p.sqrt()).collect()
    }
}

/// Telemetry reported by [`WassersteinMorphVoice`] for quantitative verification and tracing.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WassersteinMorphTelemetry {
    pub mode: MorphMode,
    pub morph_t: f64,
    pub wasserstein_distance_hz: f64,
    pub active_paths: usize,
    pub spectral_l2_norm_sq: f64,
    pub power_centroid_hz: f64,
    pub log_centroid_hz: f64,
    pub transported_mass_sum: f64,
}

#[derive(Clone, Copy, Debug)]
struct MorphPath {
    f0: f64,
    f1: f64,
    power: f64,
    dest_leader: usize,
    dest_phase_offset: f64,
    pan_l: f64,
    pan_r: f64,
}

/// Phase-continuous 48 kHz stereo additive synthesizer performing exact 1D Wasserstein
/// optimal-transport spectral portamento via [`wasserstein_morph_1d`] and
/// [`wasserstein_distance_1d`], with an explicit [`MorphMode::LinearCrossfadeControl`].
pub struct WassersteinMorphVoice {
    rate: f64,
    mode: MorphMode,
    spec_a: TimbreSpectrum,
    spec_b: TimbreSpectrum,
    base_hz: f64,
    pitch_hz: f64,
    target_pitch_hz: f64,
    morph: f64,
    target_morph: f64,
    gain: f64,
    target_gain: f64,
    pan: f64,
    w1_distance_hz: f64,
    paths: Vec<MorphPath>,
    // Persistent per-oscillator state (NEVER reset during morphing or pitch changes).
    phase: [f64; MAX_MORPH_PATHS],
    osc_s: [f64; MAX_MORPH_PATHS],
    osc_c: [f64; MAX_MORPH_PATHS],
    step_s: [f64; MAX_MORPH_PATHS],
    step_c: [f64; MAX_MORPH_PATHS],
    dphi: [f64; MAX_MORPH_PATHS],
    cur_freq: [f64; MAX_MORPH_PATHS],
    cur_amp: [f64; MAX_MORPH_PATHS],
    amp_step: [f64; MAX_MORPH_PATHS],
    osc_pan_l: [f64; MAX_MORPH_PATHS],
    osc_pan_r: [f64; MAX_MORPH_PATHS],
    active_count: usize,
    render_count: usize,
    partial_motion: f64,
    motion_frame: u64,
    samples_until_ctrl: usize,
    ctrl_step_len: usize,
    // Gentle DC blocker
    dc_coeff: f64,
    dc_lp: [f64; 2],
    // Telemetry updated on each control refresh
    last_l2_sq: f64,
    last_power_centroid_hz: f64,
    last_log_centroid_hz: f64,
    last_mass_sum: f64,
}

impl WassersteinMorphVoice {
    pub fn new(
        rate: u32,
        base_hz: f64,
        spec_a: TimbreSpectrum,
        spec_b: TimbreSpectrum,
        mode: MorphMode,
        seed: u64,
    ) -> Result<Self> {
        check_rate(rate)?;
        require(
            base_hz.is_finite()
                && base_hz > 16.0
                && base_hz < NYQUIST_GUARD_RATIO * f64::from(rate),
            "WassersteinMorphVoice: base_hz must be finite and within playable Nyquist bounds",
        )?;
        let rate_f = f64::from(rate);
        let mut voice = Self {
            rate: rate_f,
            mode,
            spec_a,
            spec_b,
            base_hz,
            pitch_hz: base_hz,
            target_pitch_hz: base_hz,
            morph: 0.0,
            target_morph: 0.0,
            gain: 0.75,
            target_gain: 0.75,
            pan: 0.0,
            w1_distance_hz: 0.0,
            paths: Vec::new(),
            phase: [0.0; MAX_MORPH_PATHS],
            osc_s: [0.0; MAX_MORPH_PATHS],
            osc_c: [1.0; MAX_MORPH_PATHS],
            step_s: [0.0; MAX_MORPH_PATHS],
            step_c: [1.0; MAX_MORPH_PATHS],
            dphi: [0.0; MAX_MORPH_PATHS],
            cur_freq: [base_hz; MAX_MORPH_PATHS],
            cur_amp: [0.0; MAX_MORPH_PATHS],
            amp_step: [0.0; MAX_MORPH_PATHS],
            osc_pan_l: [FRAC_PI_4.cos(); MAX_MORPH_PATHS],
            osc_pan_r: [FRAC_PI_4.sin(); MAX_MORPH_PATHS],
            active_count: 0,
            render_count: 0,
            partial_motion: 0.0,
            motion_frame: 0,
            samples_until_ctrl: 0,
            ctrl_step_len: VOICE_CTRL_BLOCK,
            dc_coeff: 1.0 - (-TAU * 12.0 / rate_f).exp(),
            dc_lp: [0.0; 2],
            last_l2_sq: 1.0,
            last_power_centroid_hz: base_hz,
            last_log_centroid_hz: base_hz,
            last_mass_sum: 1.0,
        };
        voice.rebuild_plan(true, seed)?;
        voice.refresh_control_block(true)?;
        Ok(voice)
    }

    /// Bounded independent stereo rotation of upper paths. Zero preserves fixed pans.
    pub fn set_partial_motion(&mut self, depth: f64) -> Result<()> {
        require(
            depth.is_finite() && (0.0..=1.0).contains(&depth),
            "partial motion must be in 0..=1",
        )?;
        self.partial_motion = depth;
        self.refresh_partial_pans();
        Ok(())
    }

    fn refresh_partial_pans(&mut self) {
        let pan_ang = (self.pan + 1.0) * FRAC_PI_4;
        let voice_l = pan_ang.cos() * std::f64::consts::SQRT_2;
        let voice_r = pan_ang.sin() * std::f64::consts::SQRT_2;
        let n = self.active_count.min(MAX_MORPH_PATHS);
        let time = self.motion_frame as f64 / self.rate;
        for k in 0..n {
            let path = self.paths[k];
            let (l, r) = if self.partial_motion > 0.0 && k > 0 {
                let speed = 0.31 + 0.12 * (k % 7) as f64;
                let phase = TAU * time * speed + k as f64 * 2.4;
                let angle = 0.32 * self.partial_motion * phase.sin();
                let (s, c) = angle.sin_cos();
                (
                    path.pan_l * c - path.pan_r * s,
                    path.pan_l * s + path.pan_r * c,
                )
            } else {
                (path.pan_l, path.pan_r)
            };
            self.osc_pan_l[k] = l * voice_l;
            self.osc_pan_r[k] = r * voice_r;
        }
    }

    pub fn mode(&self) -> MorphMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: MorphMode) -> Result<()> {
        if self.mode != mode {
            self.mode = mode;
            self.rebuild_plan(false, 0x5741_5353_4552_0001)?;
        }
        Ok(())
    }

    pub fn set_morph(&mut self, t: f64) -> Result<()> {
        require(
            t.is_finite() && (0.0..=1.0).contains(&t),
            "WassersteinMorphVoice::set_morph: t must be finite and in 0.0..=1.0",
        )?;
        self.target_morph = t;
        Ok(())
    }

    /// Sets morph immediately without slew (useful at initialization or test setup before rendering).
    pub fn set_morph_immediate(&mut self, t: f64) -> Result<()> {
        self.set_morph(t)?;
        self.morph = t;
        self.refresh_control_block(true)?;
        Ok(())
    }

    pub fn set_pitch_hz(&mut self, hz: f64) -> Result<()> {
        require(
            hz.is_finite() && hz > 16.0 && hz < NYQUIST_GUARD_RATIO * self.rate,
            "WassersteinMorphVoice::set_pitch_hz: hz out of playable Nyquist bounds",
        )?;
        self.target_pitch_hz = hz;
        Ok(())
    }

    pub fn set_pitch_immediate(&mut self, hz: f64) -> Result<()> {
        self.set_pitch_hz(hz)?;
        self.pitch_hz = hz;
        Ok(())
    }

    pub fn set_gain(&mut self, gain: f64) -> Result<()> {
        require(
            gain.is_finite() && (0.0..=2.0).contains(&gain),
            "WassersteinMorphVoice::set_gain: gain must be finite and in 0.0..=2.0",
        )?;
        self.target_gain = gain;
        Ok(())
    }

    pub fn set_pan(&mut self, pan: f64) -> Result<()> {
        require(
            pan.is_finite() && (-1.0..=1.0).contains(&pan),
            "WassersteinMorphVoice::set_pan: pan must be finite and in -1.0..=1.0",
        )?;
        self.pan = pan;
        Ok(())
    }

    /// Replaces the endpoint spectra smoothly while preserving continuous oscillator phases.
    pub fn set_endpoints(
        &mut self,
        spec_a: TimbreSpectrum,
        spec_b: TimbreSpectrum,
        seed: u64,
    ) -> Result<()> {
        self.spec_a = spec_a;
        self.spec_b = spec_b;
        self.rebuild_plan(false, seed)
    }

    pub fn telemetry(&self) -> WassersteinMorphTelemetry {
        WassersteinMorphTelemetry {
            mode: self.mode,
            morph_t: self.morph,
            wasserstein_distance_hz: self.w1_distance_hz,
            active_paths: self.active_count,
            spectral_l2_norm_sq: self.last_l2_sq,
            power_centroid_hz: self.last_power_centroid_hz,
            log_centroid_hz: self.last_log_centroid_hz,
            transported_mass_sum: self.last_mass_sum,
        }
    }

    fn rebuild_plan(&mut self, initialize_phases: bool, seed: u64) -> Result<()> {
        self.w1_distance_hz = wasserstein_distance_1d(
            &self.spec_a.freqs,
            &self.spec_a.powers,
            &self.spec_b.freqs,
            &self.spec_b.powers,
        )?;
        let mut rng = Rng::new(derive(seed, &[0x5741_5353_4d4f_5250]));

        match self.mode {
            MorphMode::WassersteinTransport => {
                // Build monotone quantile coupling matching `wasserstein_morph_1d` identically.
                let mut ca = Vec::with_capacity(self.spec_a.powers.len());
                let mut acc = 0.0;
                for &p in &self.spec_a.powers {
                    acc += p;
                    ca.push(acc.min(1.0));
                }
                if let Some(last) = ca.last_mut() {
                    *last = 1.0;
                }
                let mut cb = Vec::with_capacity(self.spec_b.powers.len());
                acc = 0.0;
                for &p in &self.spec_b.powers {
                    acc += p;
                    cb.push(acc.min(1.0));
                }
                if let Some(last) = cb.last_mut() {
                    *last = 1.0;
                }

                let mut raw_paths: Vec<(f64, f64, f64)> =
                    Vec::with_capacity(self.spec_a.freqs.len() + self.spec_b.freqs.len());
                let (mut ia, mut ib, mut cu) = (0usize, 0usize, 0.0f64);
                while ia < self.spec_a.freqs.len() && ib < self.spec_b.freqs.len() {
                    let va = ca[ia];
                    let vb = cb[ib];
                    let u_next = va.min(vb);
                    let dw = u_next - cu;
                    if dw > 1e-14 {
                        raw_paths.push((self.spec_a.freqs[ia], self.spec_b.freqs[ib], dw));
                    }
                    cu = u_next;
                    if va <= vb {
                        ia += 1;
                    }
                    if vb <= va {
                        ib += 1;
                    }
                }
                if raw_paths.len() > MAX_MORPH_PATHS {
                    raw_paths.sort_by(|x, y| y.2.total_cmp(&x.2));
                    raw_paths.truncate(MAX_MORPH_PATHS);
                    raw_paths.sort_by(|x, y| x.0.total_cmp(&y.0).then_with(|| x.1.total_cmp(&y.1)));
                }
                let psum: f64 = raw_paths.iter().map(|x| x.2).sum();
                require(psum > 0.0, "WassersteinMorphVoice: empty transport plan")?;

                // Verify exact first-moment & total-mass equivalence with `lab_math::wasserstein_morph_1d`
                // at midpoint `t = 0.5` so persistent continuous-phase paths stay locked to the kernel.
                let ref_mid = wasserstein_morph_1d(
                    &self.spec_a.freqs,
                    &self.spec_a.powers,
                    &self.spec_b.freqs,
                    &self.spec_b.powers,
                    0.5,
                )?;
                let ref_mass: f64 = ref_mid.iter().map(|&(_, m)| m).sum();
                let ref_mean: f64 =
                    ref_mid.iter().map(|&(f, m)| f * m).sum::<f64>() / ref_mass.max(1e-30);
                let plan_mean: f64 = raw_paths
                    .iter()
                    .map(|&(f0, f1, dw)| 0.5 * (f0 + f1) * (dw / psum))
                    .sum();
                require(
                    (ref_mass - 1.0).abs() < 1e-9
                        && (plan_mean - ref_mean).abs() <= 1e-6 * ref_mean.max(1.0),
                    "WassersteinMorphVoice: transport plan diverged from lab_math::wasserstein_morph_1d",
                )?;
                self.last_mass_sum = ref_mass;

                self.paths.clear();
                let n = raw_paths.len();
                for (k, &(f0, f1, dw)) in raw_paths.iter().enumerate() {
                    let frac = if n > 1 {
                        k as f64 / (n - 1) as f64
                    } else {
                        0.0
                    };
                    // Low partials stay centered; upper partials spread gently across stereo field.
                    let sign = if k % 2 == 0 { -1.0 } else { 1.0 };
                    let spread = (0.08 + 0.34 * frac * (0.75 + 0.25 * f64::from(rng.unit())))
                        .clamp(0.0, 0.48);
                    let p_ang = (sign * spread + 1.0) * FRAC_PI_4;
                    self.paths.push(MorphPath {
                        f0,
                        f1,
                        power: dw / psum,
                        dest_leader: k,
                        dest_phase_offset: 0.0,
                        pan_l: p_ang.cos(),
                        pan_r: p_ang.sin(),
                    });
                }

                // Assign exact-L2 destination cluster phase offsets for converging paths (`f1`).
                let mut idx = 0;
                while idx < self.paths.len() {
                    let mut end = idx + 1;
                    while end < self.paths.len()
                        && (self.paths[end].f1 - self.paths[idx].f1).abs()
                            <= 1e-9 * self.paths[idx].f1.max(1.0)
                    {
                        end += 1;
                    }
                    if end - idx > 1 {
                        let amps: Vec<f64> = self.paths[idx..end]
                            .iter()
                            .map(|p| p.power.sqrt())
                            .collect();
                        let ph = exact_l2_cluster_phases(&amps);
                        for (off, &theta) in ph.iter().enumerate() {
                            self.paths[idx + off].dest_leader = idx;
                            self.paths[idx + off].dest_phase_offset = theta;
                        }
                    }
                    idx = end;
                }

                // Initialize exact-L2 source cluster phases on first creation so `t = 0` has
                // exact Parseval power with zero coherent overshoot or cancellation.
                if initialize_phases {
                    let mut src_idx = 0;
                    while src_idx < self.paths.len() {
                        let mut end = src_idx + 1;
                        while end < self.paths.len()
                            && (self.paths[end].f0 - self.paths[src_idx].f0).abs()
                                <= 1e-9 * self.paths[src_idx].f0.max(1.0)
                        {
                            end += 1;
                        }
                        let base_phase = f64::from(rng.unit()) * TAU;
                        let amps: Vec<f64> = self.paths[src_idx..end]
                            .iter()
                            .map(|p| p.power.sqrt())
                            .collect();
                        let ph = exact_l2_cluster_phases(&amps);
                        for (off, &theta) in ph.iter().enumerate() {
                            let p = (base_phase + theta).rem_euclid(TAU);
                            self.phase[src_idx + off] = p;
                            let (s, c) = p.sin_cos();
                            self.osc_s[src_idx + off] = s;
                            self.osc_c[src_idx + off] = c;
                        }
                        src_idx = end;
                    }
                }
                self.active_count = self.paths.len();
                self.render_count = if initialize_phases {
                    self.active_count
                } else {
                    self.render_count.max(self.active_count)
                };
            }
            MorphMode::LinearCrossfadeControl => {
                self.last_mass_sum = 1.0;
                // Source partials stay fixed at `f_a`, target partials fixed at `f_b`.
                self.paths.clear();
                let na = self.spec_a.freqs.len().min(MAX_MORPH_PATHS / 2);
                let nb = self.spec_b.freqs.len().min(MAX_MORPH_PATHS - na);
                for i in 0..na {
                    let frac = if na > 1 {
                        i as f64 / (na - 1) as f64
                    } else {
                        0.0
                    };
                    let sign = if i % 2 == 0 { -1.0 } else { 1.0 };
                    let p_ang = (sign * (0.08 + 0.34 * frac) + 1.0) * FRAC_PI_4;
                    self.paths.push(MorphPath {
                        f0: self.spec_a.freqs[i],
                        f1: self.spec_a.freqs[i],
                        power: self.spec_a.powers[i],
                        dest_leader: 0, // marker: 0 = source bank
                        dest_phase_offset: 0.0,
                        pan_l: p_ang.cos(),
                        pan_r: p_ang.sin(),
                    });
                    if initialize_phases {
                        let p = f64::from(rng.unit()) * TAU;
                        self.phase[i] = p;
                        let (s, c) = p.sin_cos();
                        self.osc_s[i] = s;
                        self.osc_c[i] = c;
                    }
                }
                for j in 0..nb {
                    let frac = if nb > 1 {
                        j as f64 / (nb - 1) as f64
                    } else {
                        0.0
                    };
                    let sign = if j % 2 == 0 { -1.0 } else { 1.0 };
                    let p_ang = (sign * (0.08 + 0.34 * frac) + 1.0) * FRAC_PI_4;
                    self.paths.push(MorphPath {
                        f0: self.spec_b.freqs[j],
                        f1: self.spec_b.freqs[j],
                        power: self.spec_b.powers[j],
                        dest_leader: 1, // marker: 1 = target bank
                        dest_phase_offset: 0.0,
                        pan_l: p_ang.cos(),
                        pan_r: p_ang.sin(),
                    });
                    if initialize_phases {
                        let p = f64::from(rng.unit()) * TAU;
                        self.phase[na + j] = p;
                        let (s, c) = p.sin_cos();
                        self.osc_s[na + j] = s;
                        self.osc_c[na + j] = c;
                    }
                }
                self.active_count = self.paths.len();
                self.render_count = if initialize_phases {
                    self.active_count
                } else {
                    self.render_count.max(self.active_count)
                };
            }
        }
        if !initialize_phases {
            self.samples_until_ctrl = 0;
        }
        Ok(())
    }

    fn refresh_control_block(&mut self, snap_amps: bool) -> Result<()> {
        let dt_block = VOICE_CTRL_BLOCK as f64 / self.rate;
        let morph_alpha = 1.0 - (-dt_block / 0.025).exp();
        let pitch_alpha = 1.0 - (-dt_block / 0.018).exp();
        let gain_alpha = 1.0 - (-dt_block / 0.012).exp();

        if snap_amps {
            self.morph = self.target_morph;
            self.pitch_hz = self.target_pitch_hz;
            self.gain = self.target_gain;
        } else {
            self.morph += morph_alpha * (self.target_morph - self.morph);
            self.pitch_hz += pitch_alpha * (self.target_pitch_hz - self.pitch_hz);
            self.gain += gain_alpha * (self.target_gain - self.gain);
        }
        let t = self.morph.clamp(0.0, 1.0);
        let pitch_scale = self.pitch_hz / self.base_hz;

        let n = self.active_count.min(MAX_MORPH_PATHS);
        let mut raw_freqs = [0.0; MAX_MORPH_PATHS];
        let mut raw_powers = [0.0; MAX_MORPH_PATHS];
        let mut active_power_sum = 0.0;

        for k in 0..n {
            let path = self.paths[k];
            let (hz, pwr) = match self.mode {
                MorphMode::WassersteinTransport => {
                    let hz = ((1.0 - t) * path.f0 + t * path.f1) * pitch_scale;
                    (hz, path.power)
                }
                MorphMode::LinearCrossfadeControl => {
                    let w = if path.dest_leader == 0 { 1.0 - t } else { t };
                    (path.f0 * pitch_scale, path.power * w)
                }
            };
            let taper = nyquist_taper(hz, self.rate);
            let p_eff = (pwr * taper).max(0.0);
            raw_freqs[k] = hz;
            raw_powers[k] = p_eff;
            active_power_sum += p_eff;
        }

        // Strict L2 energy normalization (`sum_k a_k^2 == 1.0`) whenever any partial is audible.
        let norm_scale = if active_power_sum > 1e-15 {
            1.0 / active_power_sum.sqrt()
        } else {
            0.0
        };

        let mut l2_sq = 0.0;
        let mut centroid_num = 0.0;
        let mut log_centroid_num = 0.0;
        let mut p_norm_sum = 0.0;
        let inv_block = 1.0 / VOICE_CTRL_BLOCK as f64;

        for k in 0..n {
            let mut f_eff = raw_freqs[k];
            // Smooth bounded quadrature lock for converging Wasserstein paths near `t -> 1`.
            if self.mode == MorphMode::WassersteinTransport && t > 0.65 {
                let leader = self.paths[k].dest_leader;
                if leader != k && leader < n {
                    let df = (f_eff - raw_freqs[leader]).abs();
                    let proximity = (-(df / 10.0).powi(2)).exp();
                    let blend = smoothstep_f64((t - 0.65) / 0.35);
                    let target_p = self.phase[leader] + self.paths[k].dest_phase_offset;
                    let err = wrap_pi(target_p - self.phase[k]);
                    let trim_hz = (2.5 * proximity * blend * err.sin()).clamp(-2.5, 2.5);
                    f_eff = (f_eff + trim_hz).clamp(16.0, NYQUIST_GUARD_RATIO * self.rate);
                }
            }

            let amp_norm = raw_powers[k].sqrt() * norm_scale;
            let p_norm = amp_norm * amp_norm;
            l2_sq += p_norm;
            if p_norm > 0.0 && f_eff > 0.0 {
                centroid_num += p_norm * f_eff;
                log_centroid_num += p_norm * f_eff.ln();
                p_norm_sum += p_norm;
            }

            let target_amp = amp_norm * self.gain;
            if snap_amps {
                self.cur_amp[k] = target_amp;
                self.amp_step[k] = 0.0;
            } else {
                self.amp_step[k] = (target_amp - self.cur_amp[k]) * inv_block;
            }
            self.cur_freq[k] = f_eff;

            let dphi = if f_eff > 0.0 && f_eff < NYQUIST_GUARD_RATIO * self.rate {
                TAU * f_eff / self.rate
            } else {
                0.0
            };
            self.dphi[k] = dphi;
            let (s, c) = self.phase[k].sin_cos();
            self.osc_s[k] = s;
            self.osc_c[k] = c;
            let (ss, sc) = dphi.sin_cos();
            self.step_s[k] = ss;
            self.step_c[k] = sc;
        }
        self.refresh_partial_pans();

        // Zero or smoothly ramp down any inactive/retired slots over the control block.
        let mut max_render = n;
        for k in n..MAX_MORPH_PATHS {
            if snap_amps {
                self.cur_amp[k] = 0.0;
                self.amp_step[k] = 0.0;
                self.dphi[k] = 0.0;
                self.step_s[k] = 0.0;
                self.step_c[k] = 1.0;
            } else if self.cur_amp[k].abs() > 1e-12 {
                self.amp_step[k] = -self.cur_amp[k] * inv_block;
                let (s, c) = self.phase[k].sin_cos();
                self.osc_s[k] = s;
                self.osc_c[k] = c;
                let (ss, sc) = self.dphi[k].sin_cos();
                self.step_s[k] = ss;
                self.step_c[k] = sc;
                max_render = k + 1;
            } else {
                self.cur_amp[k] = 0.0;
                self.amp_step[k] = 0.0;
                self.dphi[k] = 0.0;
                self.step_s[k] = 0.0;
                self.step_c[k] = 1.0;
            }
        }
        self.render_count = if snap_amps { n } else { max_render };

        self.last_l2_sq = l2_sq;
        if p_norm_sum > 1e-15 {
            self.last_power_centroid_hz = centroid_num / p_norm_sum;
            self.last_log_centroid_hz = (log_centroid_num / p_norm_sum).exp();
        }
        self.samples_until_ctrl = VOICE_CTRL_BLOCK;
        self.ctrl_step_len = VOICE_CTRL_BLOCK;
        Ok(())
    }

    /// Renders stereo audio into `out` (adding nothing; overwrites `out`).
    /// Bit-identical whether rendered in one contiguous call or arbitrary split chunks.
    pub fn render_block(&mut self, out: &mut [Stereo]) -> Result<()> {
        let mut cursor = 0;
        let total = out.len();
        while cursor < total {
            if self.samples_until_ctrl == 0 {
                self.refresh_control_block(false)?;
            }
            let step = (total - cursor).min(self.samples_until_ctrl);
            let render_n = self.render_count.min(MAX_MORPH_PATHS);

            for frame in &mut out[cursor..cursor + step] {
                let mut sum_l = 0.0_f64;
                let mut sum_r = 0.0_f64;
                for k in 0..render_n {
                    let a = self.cur_amp[k];
                    let y = self.osc_s[k] * a;
                    sum_l += y * self.osc_pan_l[k];
                    sum_r += y * self.osc_pan_r[k];

                    let s = self.osc_s[k];
                    let c = self.osc_c[k];
                    let ss = self.step_s[k];
                    let sc = self.step_c[k];
                    self.osc_s[k] = s * sc + c * ss;
                    self.osc_c[k] = c * sc - s * ss;
                    self.cur_amp[k] = a + self.amp_step[k];
                }
                self.dc_lp[0] = flush_f64(self.dc_lp[0] + self.dc_coeff * (sum_l - self.dc_lp[0]));
                self.dc_lp[1] = flush_f64(self.dc_lp[1] + self.dc_coeff * (sum_r - self.dc_lp[1]));
                let out_l = sum_l - self.dc_lp[0];
                let out_r = sum_r - self.dc_lp[1];
                *frame = [out_l as f32, out_r as f32];
            }

            let step_f = step as f64;
            for k in 0..render_n {
                self.phase[k] = (self.phase[k] + self.dphi[k] * step_f).rem_euclid(TAU);
            }

            cursor += step;
            self.samples_until_ctrl -= step;
            self.motion_frame += step as u64;
        }
        Ok(())
    }
}

// ============================================================================
// 3. SabraTurbulenceEngine (Reduced-Order 16-Shell Helical Cascade Proxy)
// ============================================================================

/// Configuration for [`SabraTurbulenceEngine`].
///
/// **Epistemic caveat:** This configures a reduced-order 16-shell helical Sabra
/// cascade proxy (`lab_math::SabraCascade`), **not** a 3D Navier-Stokes solver.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SabraTurbulenceConfig {
    /// Order-to-chaos control in `0.0..=1.0`.
    /// `0.0` = viscous laminar order; `1.0` = low-viscosity intermittent cascade.
    pub reynolds_drive: f64,
    /// Strength of causal acoustic-energy forcing into shells `0` and `1` (`0.0..=4.0`).
    pub acoustic_coupling: f64,
    /// Hard energy safety cap enforced on the forced-dissipative cascade (`1.0..=100.0`).
    pub energy_cap: f64,
    /// Maximum bounded stereo azimuth magnitude mapped from helicity (`0.0..=1.0`).
    pub max_azimuth: f64,
}

impl Default for SabraTurbulenceConfig {
    fn default() -> Self {
        Self {
            reynolds_drive: 0.62,
            acoustic_coupling: 1.4,
            energy_cap: 36.0,
            max_azimuth: 0.85,
        }
    }
}

impl SabraTurbulenceConfig {
    pub fn validate(&self) -> Result<()> {
        require(
            self.reynolds_drive.is_finite() && (0.0..=1.0).contains(&self.reynolds_drive),
            "SabraTurbulenceConfig: reynolds_drive must be finite and in 0.0..=1.0",
        )?;
        require(
            self.acoustic_coupling.is_finite() && (0.0..=4.0).contains(&self.acoustic_coupling),
            "SabraTurbulenceConfig: acoustic_coupling must be finite and in 0.0..=4.0",
        )?;
        require(
            self.energy_cap.is_finite() && (1.0..=100.0).contains(&self.energy_cap),
            "SabraTurbulenceConfig: energy_cap must be finite and in 1.0..=100.0",
        )?;
        require(
            self.max_azimuth.is_finite() && (0.0..=1.0).contains(&self.max_azimuth),
            "SabraTurbulenceConfig: max_azimuth must be finite and in 0.0..=1.0",
        )?;
        Ok(())
    }
}

/// Explicit energy and helicity conservation/dissipation ledger for [`SabraTurbulenceEngine`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SabraLedger {
    pub energy: f64,
    pub helicity: f64,
    /// Dimensionless helicity in `[-1.0, 1.0]` (`H / (0.5 * sum k_n |u_n|^2)`).
    pub normalized_helicity: f64,
    pub high_shell_share: f64,
    pub peak_energy: f64,
    pub cumulative_energy_injected: f64,
    pub cumulative_energy_dissipated: f64,
    pub burst_count: u64,
    pub steps: u64,
}

/// Independent inviscid conservation reference audit for the underlying Sabra triad core.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SabraConservationAudit {
    pub steps: usize,
    pub dt: f64,
    pub initial_energy: f64,
    pub initial_helicity: f64,
    pub max_energy_rel_err: f64,
    pub max_helicity_rel_err: f64,
    pub high_shell_transfer_share: f64,
}

/// Per-step modulation output emitted by [`SabraTurbulenceEngine`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SabraFrame {
    pub energy: f64,
    pub helicity: f64,
    pub normalized_helicity: f64,
    pub high_shell_share: f64,
    /// L2 shell envelopes across low (`0..4`), mid (`4..9`), and high (`9..16`) shells in `[0, 1]`.
    pub low_band: f64,
    pub mid_band: f64,
    pub high_band: f64,
    /// Smooth helicity-driven stereo azimuth in `[-max_azimuth, +max_azimuth]`.
    pub stereo_azimuth: f64,
    /// Continuous intermittency burst intensity in `[0.0, 1.0]`.
    pub burst_intensity: f64,
    /// Edge-triggered burst accent flag (cooldown-gated).
    pub burst_triggered: bool,
    pub viscosity: f64,
}

/// Reduced-order 16-shell helical Sabra turbulence engine coupled causally to acoustic
/// energy, tracking energy/helicity ledgers, low/mid/high shell envelopes, smooth
/// helicity-driven stereo azimuth, and intermittency burst detection.
///
/// **Explicit caveat:** Reduced-order shell-model turbulence proxy (`lab_math::SabraCascade`),
/// not a 3D Navier-Stokes PDE solver.
#[derive(Clone, Debug)]
pub struct SabraTurbulenceEngine {
    config: SabraTurbulenceConfig,
    cascade: SabraCascade,
    forcing_phase: f64,
    low_env: f64,
    mid_env: f64,
    high_env: f64,
    azimuth: f64,
    activity_ema: f64,
    activity_var_ema: f64,
    burst_env: f64,
    cooldown_s: f64,
    ledger: SabraLedger,
}

impl SabraTurbulenceEngine {
    pub fn new(config: SabraTurbulenceConfig, seed: u64) -> Result<Self> {
        config.validate()?;
        let viscosity = Self::viscosity_for_drive(config.reynolds_drive);
        let mut cascade = SabraCascade::new(1.0, 2.0, viscosity)?;
        cascade.energy_cap = config.energy_cap;

        let mut rng = Rng::new(derive(seed, &[0x5341_4252_4154_5552]));
        let mut init = [Complex64::new(0.0, 0.0); SABRA_SHELLS];
        for (n, slot) in init.iter_mut().take(4).enumerate() {
            let scale = 0.28 / (1.0 + n as f64);
            let re = f64::from(rng.signed()) * scale;
            let im = f64::from(rng.signed()) * scale;
            *slot = Complex64::new(re, im);
        }
        cascade.set_shells(&init)?;

        let e0 = cascade.inviscid_energy();
        let h0 = cascade.inviscid_helicity();
        let h_norm = Self::normalized_helicity_of(&cascade);
        let hi_share = cascade.high_shell_share();

        Ok(Self {
            config,
            cascade,
            forcing_phase: f64::from(rng.unit()) * TAU,
            low_env: 0.85,
            mid_env: 0.15,
            high_env: 0.0,
            azimuth: 0.0,
            activity_ema: 0.05,
            activity_var_ema: 0.01,
            burst_env: 0.0,
            cooldown_s: 0.0,
            ledger: SabraLedger {
                energy: e0,
                helicity: h0,
                normalized_helicity: h_norm,
                high_shell_share: hi_share,
                peak_energy: e0,
                cumulative_energy_injected: 0.0,
                cumulative_energy_dissipated: 0.0,
                burst_count: 0,
                steps: 0,
            },
        })
    }

    #[inline]
    fn viscosity_for_drive(reynolds_drive: f64) -> f64 {
        // Spans laminar high-viscosity (6e-2) down to turbulent low-viscosity (1e-6),
        // with inertial cascade active across mid-to-high drives.
        let d = reynolds_drive.clamp(0.0, 1.0);
        6.0e-2 * (1.0e-6 / 6.0e-2_f64).powf(d.powf(0.82))
    }

    #[inline]
    fn forcing_gain_for_drive(reynolds_drive: f64) -> f64 {
        let d = reynolds_drive.clamp(0.0, 1.0);
        0.20 + 3.25 * d.powf(1.35)
    }

    fn normalized_helicity_of(cascade: &SabraCascade) -> f64 {
        let denom: f64 = 0.5
            * cascade
                .shells
                .iter()
                .zip(&cascade.k)
                .map(|(u, &kn)| kn * u.norm_sqr())
                .sum::<f64>();
        if denom <= 1e-24 {
            0.0
        } else {
            (cascade.inviscid_helicity() / denom).clamp(-1.0, 1.0)
        }
    }

    pub fn config(&self) -> &SabraTurbulenceConfig {
        &self.config
    }

    pub fn ledger(&self) -> &SabraLedger {
        &self.ledger
    }

    pub fn set_reynolds_drive(&mut self, reynolds_drive: f64) -> Result<()> {
        require(
            reynolds_drive.is_finite() && (0.0..=1.0).contains(&reynolds_drive),
            "SabraTurbulenceEngine: reynolds_drive must be finite and in 0.0..=1.0",
        )?;
        self.config.reynolds_drive = reynolds_drive;
        self.cascade.viscosity = Self::viscosity_for_drive(reynolds_drive);
        Ok(())
    }

    /// Runs an independent inviscid (`viscosity = 0`, `forcing = 0`) conservation check on
    /// the Sabra triad core to document numerical invariant accuracy.
    pub fn inviscid_conservation_audit(
        steps: usize,
        dt: f64,
        seed: u64,
    ) -> Result<SabraConservationAudit> {
        require(
            (10..=20_000).contains(&steps),
            "inviscid audit steps must be 10..=20000",
        )?;
        require(
            dt.is_finite() && dt > 0.0 && dt <= 0.02,
            "inviscid audit dt must be in (0, 0.02]",
        )?;
        let mut s = SabraCascade::new(1.0, 2.0, 0.0)?;
        let mut rng = Rng::new(derive(seed, &[0x5341_4252_4141_5544]));
        let mut init = [Complex64::new(0.0, 0.0); SABRA_SHELLS];
        init[0] = Complex64::new(0.42 + 0.08 * f64::from(rng.signed()), 0.14);
        init[1] = Complex64::new(0.24, -0.19 + 0.06 * f64::from(rng.signed()));
        init[2] = Complex64::new(0.11, 0.07);
        s.set_shells(&init)?;
        let e0 = s.inviscid_energy();
        let h0 = s.inviscid_helicity();
        let mut max_e_rel = 0.0_f64;
        let mut max_h_rel = 0.0_f64;
        for _ in 0..steps {
            s.step_rk4(dt)?;
            max_e_rel = max_e_rel.max((s.inviscid_energy() - e0).abs() / e0.max(1e-30));
            max_h_rel = max_h_rel.max((s.inviscid_helicity() - h0).abs() / h0.abs().max(1e-30));
        }
        Ok(SabraConservationAudit {
            steps,
            dt,
            initial_energy: e0,
            initial_helicity: h0,
            max_energy_rel_err: max_e_rel,
            max_helicity_rel_err: max_h_rel,
            high_shell_transfer_share: s.high_shell_share(),
        })
    }

    /// Advances the cascade causally by `dt` seconds driven by incoming acoustic RMS
    /// and spectral/envelope onset flux (`>= 0.0`).
    pub fn step(&mut self, dt: f64, acoustic_rms: f64, acoustic_flux: f64) -> Result<SabraFrame> {
        require(
            dt.is_finite() && dt > 0.0 && dt <= 1.0,
            "SabraTurbulenceEngine::step: dt must be finite and in (0.0, 1.0]",
        )?;
        require(
            acoustic_rms.is_finite()
                && acoustic_rms >= 0.0
                && acoustic_flux.is_finite()
                && acoustic_flux >= 0.0,
            "SabraTurbulenceEngine::step: acoustic_rms and acoustic_flux must be finite and >= 0",
        )?;

        self.cascade.viscosity = Self::viscosity_for_drive(self.config.reynolds_drive);
        self.cascade.energy_cap = self.config.energy_cap;

        // Smoothly saturate acoustic forcing so extreme audio spikes stay strictly bounded.
        let rms_sat = (acoustic_rms * 2.4).tanh();
        let flux_sat = (acoustic_flux * 3.0).tanh();
        let f_gain = Self::forcing_gain_for_drive(self.config.reynolds_drive);
        let drive_amp =
            (0.28 + self.config.acoustic_coupling * (0.65 * rms_sat + 0.55 * flux_sat)) * f_gain;

        let substeps = ((dt / 0.015).ceil() as usize).clamp(1, 64);
        let sub_dt = dt / substeps as f64;
        for _ in 0..substeps {
            self.forcing_phase = (self.forcing_phase
                + sub_dt * (1.7 + 4.5 * self.config.reynolds_drive))
                .rem_euclid(TAU);
            let (s0, c0) = self.forcing_phase.sin_cos();
            let (s1, c1) = (self.forcing_phase * 1.618_033_988_75 + 0.85).sin_cos();
            let f0 = Complex64::new(drive_amp * c0, drive_amp * s0);
            let f1 = Complex64::new(0.45 * drive_amp * c1, 0.45 * drive_amp * s1);
            self.cascade.set_forcing([f0, f1])?;

            // Ledger accounting before & across step.
            let injected = ((f0 * self.cascade.shells[0].conj()).re
                + (f1 * self.cascade.shells[1].conj()).re)
                .max(0.0)
                * sub_dt;
            let dissipated: f64 = self.cascade.viscosity
                * self
                    .cascade
                    .shells
                    .iter()
                    .zip(&self.cascade.k)
                    .map(|(u, &kn)| kn * kn * u.norm_sqr())
                    .sum::<f64>()
                * sub_dt;
            self.ledger.cumulative_energy_injected += injected;
            self.ledger.cumulative_energy_dissipated += dissipated;
            self.cascade.step_rk4(sub_dt)?;
            self.ledger.steps += 1;
        }

        let energy = self.cascade.inviscid_energy();
        let helicity = self.cascade.inviscid_helicity();
        let norm_hel = Self::normalized_helicity_of(&self.cascade);
        let high_share = self.cascade.high_shell_share();
        require(
            energy.is_finite() && helicity.is_finite() && norm_hel.is_finite(),
            "SabraTurbulenceEngine::step: nonfinite physical ledger",
        )?;

        let amps = self.cascade.normalized_amplitudes();
        let low_raw = amps[0..4].iter().map(|x| x * x).sum::<f64>().sqrt();
        let mid_raw = amps[4..9].iter().map(|x| x * x).sum::<f64>().sqrt();
        let high_raw = amps[9..SABRA_SHELLS]
            .iter()
            .map(|x| x * x)
            .sum::<f64>()
            .sqrt();

        let env_alpha = 1.0 - (-dt / 0.08).exp();
        self.low_env += env_alpha * (low_raw - self.low_env);
        self.mid_env += env_alpha * (mid_raw - self.mid_env);
        self.high_env += env_alpha * (high_raw - self.high_env);

        // Helicity-driven smooth bounded stereo azimuth.
        let target_az = (norm_hel * self.config.max_azimuth)
            .clamp(-self.config.max_azimuth, self.config.max_azimuth);
        let az_alpha = 1.0 - (-dt / 0.16).exp();
        self.azimuth += az_alpha * (target_az - self.azimuth);

        // Intermittency burst detector on inertial/high-shell cascade activity.
        let inertial_energy: f64 = 0.5
            * self.cascade.shells[3..]
                .iter()
                .map(Complex64::norm_sqr)
                .sum::<f64>();
        let activity = (inertial_energy * (0.25 + high_share)).sqrt();
        let ema_alpha = 1.0 - (-dt / 0.65).exp();
        let diff = activity - self.activity_ema;
        self.activity_ema += ema_alpha * diff;
        self.activity_var_ema += ema_alpha * (diff * diff - self.activity_var_ema);
        let std_dev = self.activity_var_ema.max(1e-8).sqrt();
        let z_score = (activity - self.activity_ema) / (std_dev + 0.025);

        let raw_burst = smoothstep_f64((z_score - 0.55) / 1.35)
            * smoothstep_f64((high_share - 0.02) / 0.14)
            * (0.30 + 0.70 * self.config.reynolds_drive);
        let burst_alpha = if raw_burst > self.burst_env {
            1.0 - (-dt / 0.025).exp()
        } else {
            1.0 - (-dt / 0.18).exp()
        };
        self.burst_env += burst_alpha * (raw_burst - self.burst_env);
        self.cooldown_s = (self.cooldown_s - dt).max(0.0);

        let burst_triggered = if raw_burst > 0.32 && self.cooldown_s <= 0.0 {
            self.cooldown_s = 0.22;
            self.ledger.burst_count += 1;
            true
        } else {
            false
        };

        self.ledger.energy = energy;
        self.ledger.helicity = helicity;
        self.ledger.normalized_helicity = norm_hel;
        self.ledger.high_shell_share = high_share;
        self.ledger.peak_energy = self.ledger.peak_energy.max(energy);

        Ok(SabraFrame {
            energy,
            helicity,
            normalized_helicity: norm_hel,
            high_shell_share: high_share,
            low_band: self.low_env.clamp(0.0, 1.0),
            mid_band: self.mid_env.clamp(0.0, 1.0),
            high_band: self.high_env.clamp(0.0, 1.0),
            stereo_azimuth: self.azimuth,
            burst_intensity: self.burst_env.clamp(0.0, 1.0),
            burst_triggered,
            viscosity: self.cascade.viscosity,
        })
    }

    /// Convenience causal audio-block coupler: computes block RMS and envelope rise, then steps.
    pub fn step_from_audio(
        &mut self,
        block: &[Stereo],
        rate: u32,
        prev_rms: f64,
    ) -> Result<(SabraFrame, f64)> {
        check_rate(rate)?;
        require(
            !block.is_empty(),
            "SabraTurbulenceEngine::step_from_audio: empty block",
        )?;
        let mut sq = 0.0_f64;
        for &[l, r] in block {
            let lf = if l.is_finite() { f64::from(l) } else { 0.0 };
            let rf = if r.is_finite() { f64::from(r) } else { 0.0 };
            sq += 0.5 * (lf * lf + rf * rf);
        }
        let rms = (sq / block.len() as f64).sqrt();
        let flux = (rms - prev_rms.max(0.0)).max(0.0);
        let dt = block.len() as f64 / f64::from(rate);
        let frame = self.step(dt, rms, flux)?;
        Ok((frame, rms))
    }
}

// ============================================================================
// 4. KuramotoGrooveEngine (5-Musician Coupled-Oscillator Entrainment)
// ============================================================================

/// The five musical roles coupled in [`KuramotoGrooveEngine`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrooveMusician {
    Kick = 0,
    Bass = 1,
    Hat = 2,
    Lead = 3,
    Shimmer = 4,
}

/// Dynamical entrainment regime for controlled musical tension and drop reunification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrooveRegime {
    Grounded,
    Fragmenting,
    Reunifying,
}

/// Configuration for [`KuramotoGrooveEngine`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KuramotoGrooveConfig {
    /// Base musical tempo in BPM (`40.0..=220.0`).
    pub base_bpm: f64,
    /// Baseline Kuramoto all-to-all coupling `K` (`0.0..=30.0`).
    pub base_coupling: f64,
    /// External pulse grounding strength (`0.0..=1.0`) anchoring ensemble tempo to `base_bpm`.
    pub groove_grounding: f64,
    /// Collective zero-mean phrase rubato depth (`0.0..=0.08`, fraction of base tempo).
    pub rubato_depth: f64,
    /// Per-musician natural-frequency ratios around `1.0` (normalized internally to mean `1.0`).
    pub natural_ratios: [f64; GROOVE_MUSICIANS],
    /// Per-musician polymetric subdivision multipliers per beat cycle (e.g. `[1.0, 1.0, 2.0, 1.5, 0.5]`).
    pub polymetric_ratios: [f64; GROOVE_MUSICIANS],
    /// When `true`, locks all musicians rigidly to the external pulse (ablation baseline).
    pub rigid_clock: bool,
}

impl Default for KuramotoGrooveConfig {
    fn default() -> Self {
        Self {
            base_bpm: 116.0,
            base_coupling: 4.8,
            groove_grounding: 0.72,
            rubato_depth: 0.028,
            natural_ratios: [1.000, 0.985, 1.020, 0.975, 1.020],
            polymetric_ratios: [1.0, 1.0, 2.0, 1.5, 0.5],
            rigid_clock: false,
        }
    }
}

impl KuramotoGrooveConfig {
    /// Rigid metronomic baseline configuration for A/B ablation.
    pub fn rigid_control(base_bpm: f64) -> Self {
        Self {
            base_bpm,
            base_coupling: 0.0,
            groove_grounding: 1.0,
            rubato_depth: 0.0,
            natural_ratios: [1.0; GROOVE_MUSICIANS],
            polymetric_ratios: [1.0, 1.0, 2.0, 1.5, 0.5],
            rigid_clock: true,
        }
    }

    pub fn validate(&self) -> Result<()> {
        require(
            self.base_bpm.is_finite() && (40.0..=220.0).contains(&self.base_bpm),
            "KuramotoGrooveConfig: base_bpm must be finite and in 40.0..=220.0",
        )?;
        require(
            self.base_coupling.is_finite() && (0.0..=30.0).contains(&self.base_coupling),
            "KuramotoGrooveConfig: base_coupling must be finite and in 0.0..=30.0",
        )?;
        require(
            self.groove_grounding.is_finite() && (0.0..=1.0).contains(&self.groove_grounding),
            "KuramotoGrooveConfig: groove_grounding must be finite and in 0.0..=1.0",
        )?;
        require(
            self.rubato_depth.is_finite() && (0.0..=0.08).contains(&self.rubato_depth),
            "KuramotoGrooveConfig: rubato_depth must be finite and in 0.0..=0.08",
        )?;
        require(
            self.natural_ratios
                .iter()
                .all(|&r| r.is_finite() && (0.75..=1.25).contains(&r)),
            "KuramotoGrooveConfig: natural_ratios must be finite and in 0.75..=1.25",
        )?;
        require(
            self.polymetric_ratios
                .iter()
                .all(|&r| r.is_finite() && (0.25..=4.0).contains(&r)),
            "KuramotoGrooveConfig: polymetric_ratios must be finite and in 0.25..=4.0",
        )?;
        Ok(())
    }
}

/// Per-step entrainment telemetry and triggers from [`KuramotoGrooveEngine`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GrooveFrame {
    pub order_r: f64,
    pub mean_phase: f64,
    pub ext_phase: f64,
    pub effective_coupling: f64,
    pub effective_bpm: f64,
    pub rubato_s: f64,
    pub micro_timing_s: [f64; GROOVE_MUSICIANS],
    pub musician_phases: [f64; GROOVE_MUSICIANS],
    pub subdivision_triggers: [bool; GROOVE_MUSICIANS],
    pub regime: GrooveRegime,
}

/// Five-musician Kuramoto coupled-oscillator groove and rubato entrainment engine
/// wrapping [`KuramotoEnsemble`].
#[derive(Clone, Debug)]
pub struct KuramotoGrooveEngine {
    config: KuramotoGrooveConfig,
    ensemble: KuramotoEnsemble,
    base_omega: f64,
    norm_ratios: [f64; GROOVE_MUSICIANS],
    ext_phase: f64,
    unwrapped_ext: f64,
    unwrapped_psi: f64,
    prev_psi: f64,
    init_mean_unwrapped: f64,
    unwrapped_musicians: [f64; GROOVE_MUSICIANS],
    prev_sub_step: [i64; GROOVE_MUSICIANS],
    elapsed_s: f64,
    regime: GrooveRegime,
    turbulence_loosen: f64,
}

impl KuramotoGrooveEngine {
    pub fn new(config: KuramotoGrooveConfig, seed: u64) -> Result<Self> {
        config.validate()?;
        let base_omega = TAU * (config.base_bpm / 60.0);
        let ratio_mean = config.natural_ratios.iter().sum::<f64>() / GROOVE_MUSICIANS as f64;
        let norm_ratios = std::array::from_fn(|i| config.natural_ratios[i] / ratio_mean);

        let mut rng = Rng::new(derive(seed, &[0x4b55_5241_4d4f_544f]));
        let init_spread = if config.rigid_clock {
            0.0
        } else {
            0.85 * (1.0 - 0.65 * config.groove_grounding)
        };
        let phases: Vec<f64> = (0..GROOVE_MUSICIANS)
            .map(|_| (f64::from(rng.signed()) * init_spread).rem_euclid(TAU))
            .collect();
        let omegas: Vec<f64> = norm_ratios.iter().map(|&r| base_omega * r).collect();
        let ensemble = KuramotoEnsemble::new(phases.clone(), omegas, config.base_coupling)?;
        let (_, psi0) = ensemble.order_parameter();

        let mut unwrapped_musicians = [0.0; GROOVE_MUSICIANS];
        for (i, &p) in phases.iter().enumerate() {
            unwrapped_musicians[i] = wrap_pi(p);
        }
        let init_mean_unwrapped = unwrapped_musicians.iter().sum::<f64>() / GROOVE_MUSICIANS as f64;

        Ok(Self {
            config,
            ensemble,
            base_omega,
            norm_ratios,
            ext_phase: 0.0,
            unwrapped_ext: 0.0,
            unwrapped_psi: psi0,
            prev_psi: psi0,
            init_mean_unwrapped,
            unwrapped_musicians,
            prev_sub_step: [0; GROOVE_MUSICIANS],
            elapsed_s: 0.0,
            regime: GrooveRegime::Grounded,
            turbulence_loosen: 0.0,
        })
    }

    pub fn config(&self) -> &KuramotoGrooveConfig {
        &self.config
    }

    pub fn regime(&self) -> GrooveRegime {
        self.regime
    }

    pub fn order_parameter(&self) -> (f64, f64) {
        if self.config.rigid_clock {
            (1.0, self.ext_phase)
        } else {
            self.ensemble.order_parameter()
        }
    }

    pub fn set_coupling(&mut self, coupling: f64) -> Result<()> {
        require(
            coupling.is_finite() && (0.0..=30.0).contains(&coupling),
            "KuramotoGrooveEngine: coupling must be finite and in 0.0..=30.0",
        )?;
        self.config.base_coupling = coupling;
        self.ensemble.set_coupling(coupling)
    }

    pub fn set_regime(&mut self, regime: GrooveRegime) {
        self.regime = regime;
    }

    /// Bounded external perturbation (`0.0..=1.0`) from turbulent bursts that temporarily
    /// loosens coupling without destabilizing long-term tempo grounding.
    pub fn set_turbulence_loosen(&mut self, loosen: f64) -> Result<()> {
        require(
            loosen.is_finite() && (0.0..=1.0).contains(&loosen),
            "KuramotoGrooveEngine: turbulence_loosen must be finite and in 0.0..=1.0",
        )?;
        self.turbulence_loosen = loosen;
        Ok(())
    }

    /// Mean realized ensemble tempo (BPM) from `t = 0` to now (singularity-free
    /// average over all 5 unwrapped musician phase trajectories).
    pub fn realized_mean_bpm(&self) -> f64 {
        if self.elapsed_s <= 1e-9 {
            return self.config.base_bpm;
        }
        let mean_unwrapped = self.unwrapped_musicians.iter().sum::<f64>() / GROOVE_MUSICIANS as f64;
        60.0 * ((mean_unwrapped - self.init_mean_unwrapped) / TAU) / self.elapsed_s
    }

    /// Advances all 5 musicians by `dt` seconds using [`KuramotoEnsemble::step_rk4`].
    pub fn step(&mut self, dt: f64) -> Result<GrooveFrame> {
        require(
            dt.is_finite() && dt > 0.0 && dt <= 0.5,
            "KuramotoGrooveEngine::step: dt must be finite and in (0.0, 0.5]",
        )?;

        let beat_period_s = 60.0 / self.config.base_bpm;
        let phrase_period_s = 16.0 * beat_period_s; // 4-bar rubato breathing cycle
        let rubato_scale = if self.config.rigid_clock {
            0.0
        } else {
            let eff_depth = self.config.rubato_depth * (1.0 - 0.45 * self.config.groove_grounding);
            eff_depth * (TAU * self.elapsed_s / phrase_period_s).sin()
        };

        let ext_omega = self.base_omega * (1.0 + rubato_scale);
        let d_ext = ext_omega * dt;
        self.unwrapped_ext += d_ext;
        self.ext_phase = self.unwrapped_ext.rem_euclid(TAU);
        self.elapsed_s += dt;

        let mut triggers = [false; GROOVE_MUSICIANS];
        if self.config.rigid_clock {
            for i in 0..GROOVE_MUSICIANS {
                self.unwrapped_musicians[i] = self.unwrapped_ext;
                let sub =
                    (self.unwrapped_ext * self.config.polymetric_ratios[i] / TAU).floor() as i64;
                if sub > self.prev_sub_step[i] {
                    triggers[i] = true;
                    self.prev_sub_step[i] = sub;
                }
            }
            self.unwrapped_psi = self.unwrapped_ext;
            self.prev_psi = self.ext_phase;
            return Ok(GrooveFrame {
                order_r: 1.0,
                mean_phase: self.ext_phase,
                ext_phase: self.ext_phase,
                effective_coupling: 0.0,
                effective_bpm: self.config.base_bpm,
                rubato_s: 0.0,
                micro_timing_s: [0.0; GROOVE_MUSICIANS],
                musician_phases: [self.ext_phase; GROOVE_MUSICIANS],
                subdivision_triggers: triggers,
                regime: self.regime,
            });
        }

        // Regime-dependent coupling K(t), external pulse drive, and natural-frequency spread.
        let (k_mult, ext_mult, spread_mult) = match self.regime {
            GrooveRegime::Grounded => (
                1.0 - 0.72 * self.turbulence_loosen,
                1.0 - 0.55 * self.turbulence_loosen,
                1.0 + 1.85 * self.turbulence_loosen,
            ),
            GrooveRegime::Fragmenting => (0.06, 0.08, 4.4 + 1.6 * self.turbulence_loosen),
            GrooveRegime::Reunifying => (2.6, 2.2, 0.75),
        };
        let eff_k = (self.config.base_coupling * k_mult).clamp(0.0, 30.0);
        let eff_ext_drive = (self.config.groove_grounding * 5.2 * ext_mult).clamp(0.0, 24.0);

        self.ensemble.set_coupling(eff_k)?;
        for i in 0..GROOVE_MUSICIANS {
            let dev = (self.norm_ratios[i] - 1.0) * spread_mult;
            self.ensemble.omega[i] = ext_omega * (1.0 + dev);
        }

        let prev_phases: [f64; GROOVE_MUSICIANS] = std::array::from_fn(|i| self.ensemble.phase[i]);
        self.ensemble.step_rk4(dt, self.ext_phase, eff_ext_drive)?;

        let (order_r, psi) = self.ensemble.order_parameter();
        let d_psi_unwrapped = d_ext + wrap_pi((psi - self.prev_psi) - d_ext);
        self.unwrapped_psi += d_psi_unwrapped;
        self.prev_psi = psi;

        let mut mean_dp = 0.0;
        for i in 0..GROOVE_MUSICIANS {
            let expected_dp = self.ensemble.omega[i] * dt;
            let dp = expected_dp + wrap_pi((self.ensemble.phase[i] - prev_phases[i]) - expected_dp);
            self.unwrapped_musicians[i] += dp;
            mean_dp += dp;
            let sub = (self.unwrapped_musicians[i] * self.config.polymetric_ratios[i] / TAU).floor()
                as i64;
            if sub > self.prev_sub_step[i] {
                triggers[i] = true;
                self.prev_sub_step[i] = sub;
            }
        }
        mean_dp /= GROOVE_MUSICIANS as f64;

        let raw_offsets = self.ensemble.micro_timing_offsets_s();
        let micro_timing_s = std::array::from_fn(|i| raw_offsets[i].clamp(-0.12, 0.12));
        let musician_phases = std::array::from_fn(|i| self.ensemble.phase[i]);
        let rubato_s = wrap_pi(psi - self.ext_phase) / self.base_omega;
        let effective_bpm = (60.0 * (mean_dp / (TAU * dt))).clamp(20.0, 320.0);

        Ok(GrooveFrame {
            order_r,
            mean_phase: psi,
            ext_phase: self.ext_phase,
            effective_coupling: eff_k,
            effective_bpm,
            rubato_s,
            micro_timing_s,
            musician_phases,
            subdivision_triggers: triggers,
            regime: self.regime,
        })
    }
}

// ============================================================================
// 5. CrossCoupledOrchestra, Rendering & Matched-Seed Ablation Suite
// ============================================================================

/// Explicit, bounded, independently toggleable cross-coupling weights (`0.0..=1.0`).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CouplingConfig {
    /// Turbulent bursts temporarily loosen Kuramoto coupling before coordinated drops.
    pub sabra_to_kuramoto: f64,
    /// Kuramoto desync raises Sethares target roughness; sync resolves toward consonance minima.
    pub kuramoto_to_sethares: f64,
    /// Live `ModalChamber` resonant modes reshape the Sethares adaptive tuning scale.
    pub chamber_to_sethares: f64,
    /// Harmonic/rhythmic tension memory drives continuous Wasserstein spectral portamento.
    pub tension_to_wasserstein: f64,
}

impl CouplingConfig {
    pub fn none() -> Self {
        Self {
            sabra_to_kuramoto: 0.0,
            kuramoto_to_sethares: 0.0,
            chamber_to_sethares: 0.0,
            tension_to_wasserstein: 0.0,
        }
    }

    pub fn full() -> Self {
        Self {
            sabra_to_kuramoto: 0.78,
            kuramoto_to_sethares: 0.85,
            chamber_to_sethares: 0.42,
            tension_to_wasserstein: 0.80,
        }
    }

    pub fn validate(&self) -> Result<()> {
        for (name, val) in [
            ("sabra_to_kuramoto", self.sabra_to_kuramoto),
            ("kuramoto_to_sethares", self.kuramoto_to_sethares),
            ("chamber_to_sethares", self.chamber_to_sethares),
            ("tension_to_wasserstein", self.tension_to_wasserstein),
        ] {
            require(
                val.is_finite() && (0.0..=1.0).contains(&val),
                format!("CouplingConfig: {name} must be finite and in 0.0..=1.0"),
            )?;
        }
        Ok(())
    }
}

impl Default for CouplingConfig {
    fn default() -> Self {
        Self::full()
    }
}

/// Top-level options for [`CrossCoupledOrchestra`] and [`render_living_orchestra`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LivingMathOptions {
    pub condition_name: String,
    pub seed: u64,
    pub rate: u32,
    pub bars: u16,
    pub bpm: f64,
    /// Root MIDI note for the D-minor/Dorian harmonic foundation (default 50 = D3).
    pub root_midi: u8,
    pub sethares_enabled: bool,
    pub morph_mode: MorphMode,
    pub sabra_enabled: bool,
    pub kuramoto_enabled: bool,
    pub anchor_strength: f64,
    pub base_reynolds_drive: f64,
    pub groove_grounding: f64,
    pub chamber_mix: f64,
    pub coupling: CouplingConfig,
}

impl Default for LivingMathOptions {
    fn default() -> Self {
        Self::cross_coupled_full(2026_0502, 48_000, 16)
    }
}

impl LivingMathOptions {
    pub fn baseline(seed: u64, rate: u32, bars: u16) -> Self {
        Self {
            condition_name: "01-baseline".to_string(),
            seed,
            rate,
            bars,
            bpm: 116.0,
            root_midi: 50, // D3 (146.83 Hz)
            sethares_enabled: false,
            morph_mode: MorphMode::LinearCrossfadeControl,
            sabra_enabled: false,
            kuramoto_enabled: false,
            anchor_strength: 0.65,
            base_reynolds_drive: 0.55,
            groove_grounding: 0.72,
            chamber_mix: 0.24,
            coupling: CouplingConfig::none(),
        }
    }

    pub fn sethares_only(seed: u64, rate: u32, bars: u16) -> Self {
        let mut o = Self::baseline(seed, rate, bars);
        o.condition_name = "02-sethares-tuning".to_string();
        o.sethares_enabled = true;
        o
    }

    pub fn wasserstein_only(seed: u64, rate: u32, bars: u16) -> Self {
        let mut o = Self::baseline(seed, rate, bars);
        o.condition_name = "03-wasserstein-morph".to_string();
        o.morph_mode = MorphMode::WassersteinTransport;
        o
    }

    pub fn sabra_only(seed: u64, rate: u32, bars: u16) -> Self {
        let mut o = Self::baseline(seed, rate, bars);
        o.condition_name = "04-sabra-turbulence".to_string();
        o.sabra_enabled = true;
        o
    }

    pub fn kuramoto_only(seed: u64, rate: u32, bars: u16) -> Self {
        let mut o = Self::baseline(seed, rate, bars);
        o.condition_name = "05-kuramoto-groove".to_string();
        o.kuramoto_enabled = true;
        o
    }

    pub fn cross_coupled_full(seed: u64, rate: u32, bars: u16) -> Self {
        let mut o = Self::baseline(seed, rate, bars);
        o.condition_name = "06-cross-coupled-full".to_string();
        o.sethares_enabled = true;
        o.morph_mode = MorphMode::WassersteinTransport;
        o.sabra_enabled = true;
        o.kuramoto_enabled = true;
        o.coupling = CouplingConfig::full();
        o
    }

    pub fn validate(&self) -> Result<()> {
        check_rate(self.rate)?;
        require(
            (4..=64).contains(&self.bars),
            "LivingMathOptions: bars must be in 4..=64",
        )?;
        require(
            self.bpm.is_finite() && (40.0..=220.0).contains(&self.bpm),
            "LivingMathOptions: bpm must be finite and in 40.0..=220.0",
        )?;
        require(
            (36..=72).contains(&self.root_midi),
            "LivingMathOptions: root_midi must be in 36..=72",
        )?;
        require(
            self.anchor_strength.is_finite() && (0.0..=1.0).contains(&self.anchor_strength),
            "LivingMathOptions: anchor_strength must be in 0.0..=1.0",
        )?;
        require(
            self.base_reynolds_drive.is_finite() && (0.0..=1.0).contains(&self.base_reynolds_drive),
            "LivingMathOptions: base_reynolds_drive must be in 0.0..=1.0",
        )?;
        require(
            self.groove_grounding.is_finite() && (0.0..=1.0).contains(&self.groove_grounding),
            "LivingMathOptions: groove_grounding must be in 0.0..=1.0",
        )?;
        require(
            self.chamber_mix.is_finite() && (0.0..=1.0).contains(&self.chamber_mix),
            "LivingMathOptions: chamber_mix must be in 0.0..=1.0",
        )?;
        self.coupling.validate()?;
        Ok(())
    }
}

/// Time-series trace entry exported to `living-math-trace.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TraceSample {
    pub time_s: f64,
    pub bar_pos: f64,
    pub section: String,
    pub kuramoto_order_r: f64,
    pub kuramoto_coupling: f64,
    pub kuramoto_bpm: f64,
    pub kuramoto_regime: GrooveRegime,
    pub sabra_energy: f64,
    pub sabra_helicity: f64,
    pub sabra_normalized_helicity: f64,
    pub sabra_high_shell_share: f64,
    pub sabra_azimuth: f64,
    pub sabra_burst_intensity: f64,
    pub sethares_target_roughness: f64,
    pub sethares_mean_dissonance: f64,
    pub sethares_mean_offset_cents: f64,
    pub sethares_octave_ratio: f64,
    pub wasserstein_morph_t: f64,
    pub wasserstein_w1_hz: f64,
    pub wasserstein_log_centroid_hz: f64,
    pub tension_memory: f64,
    pub chamber_root_hz: f64,
}

/// Strict audio invariants verified over every rendered buffer.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioInvariants {
    pub frames: usize,
    pub duration_s: f64,
    pub peak: f64,
    pub rms_left: f64,
    pub rms_right: f64,
    pub dc_left: f64,
    pub dc_right: f64,
    pub clip_samples: u64,
    pub all_finite: bool,
    pub stereo_correlation: Option<f64>,
    pub spectral_centroid_hz: Option<f64>,
    pub spectral_bandwidth_hz: Option<f64>,
}

/// Quantitative mathematical summary computed across a full orchestra render.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LivingOrchestraSummary {
    pub mean_order_r: f64,
    pub min_order_r: f64,
    pub pre_drop_min_order_r: f64,
    pub post_drop_mean_order_r: f64,
    pub drop_reunification_delta_r: f64,
    pub realized_mean_bpm: f64,
    pub mean_sethares_dissonance: f64,
    pub mean_tuning_shift_cents: f64,
    pub max_tuning_shift_cents: f64,
    pub sabra_peak_energy: f64,
    pub sabra_mean_high_shell_share: f64,
    pub sabra_burst_count: u64,
    pub sabra_inviscid_audit: SabraConservationAudit,
    pub mean_wasserstein_w1_hz: f64,
    pub mean_tension_memory: f64,
}

/// Complete manifest written to `manifest.json` by [`render_living_orchestra`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LivingOrchestraReport {
    pub schema: u32,
    pub engine: String,
    pub condition_name: String,
    pub options: LivingMathOptions,
    pub reduced_order_caveat: String,
    pub invariants: AudioInvariants,
    pub summary: LivingOrchestraSummary,
    pub master_wav: String,
    pub trace_json: String,
}

// --- Compact musical synthesis voices used inside CrossCoupledOrchestra ---

struct KickVoice {
    phase: f64,
    env: f64,
    pitch_env: f64,
    click_env: f64,
    vel: f64,
    rate: f64,
}

impl KickVoice {
    fn new(rate: f64) -> Self {
        Self {
            phase: 0.0,
            env: 0.0,
            pitch_env: 0.0,
            click_env: 0.0,
            vel: 0.0,
            rate,
        }
    }

    fn trigger(&mut self, vel: f64) {
        self.env = 1.0;
        self.pitch_env = 1.0;
        self.click_env = 1.0;
        self.vel = vel.clamp(0.0, 1.2);
    }

    #[inline]
    fn next_sample(&mut self) -> f64 {
        if self.env < 1e-5 {
            self.env = 0.0;
            return 0.0;
        }
        let f = (47.0 + 108.0 * self.pitch_env).min(NYQUIST_GUARD_RATIO * self.rate);
        self.phase = (self.phase + TAU * f / self.rate).rem_euclid(TAU);
        let body = self.phase.sin() * self.env;
        let click = (2.5 * self.phase).sin() * self.click_env * 0.22;
        self.env *= (-1.0 / (0.145 * self.rate)).exp();
        self.pitch_env *= (-1.0 / (0.024 * self.rate)).exp();
        self.click_env *= (-1.0 / (0.004 * self.rate)).exp();
        ((body + click) * 1.15).tanh() * 0.42 * self.vel
    }
}

struct BassVoice {
    phase: [f64; 3],
    hz: f64,
    target_hz: f64,
    env: f64,
    vel: f64,
    lp: f64,
    rate: f64,
}

impl BassVoice {
    fn new(rate: f64, hz: f64) -> Self {
        Self {
            phase: [0.0; 3],
            hz,
            target_hz: hz,
            env: 0.0,
            vel: 0.0,
            lp: 0.0,
            rate,
        }
    }

    fn trigger(&mut self, hz: f64, vel: f64) {
        self.target_hz = hz.clamp(28.0, NYQUIST_GUARD_RATIO * self.rate * 0.25);
        self.env = 1.0;
        self.vel = vel.clamp(0.0, 1.2);
    }

    #[inline]
    fn next_sample(&mut self, duck: f64) -> f64 {
        if self.env < 1e-5 {
            self.env = 0.0;
            return 0.0;
        }
        let slew = 1.0 - (-1.0 / (0.012 * self.rate)).exp();
        self.hz += slew * (self.target_hz - self.hz);
        let nyq = NYQUIST_GUARD_RATIO * self.rate;
        let mut s = 0.0;
        let weights = [0.68, 0.28, 0.14];
        for (i, &w) in weights.iter().enumerate() {
            let fh = self.hz * (i + 1) as f64;
            self.phase[i] = (self.phase[i] + TAU * fh / self.rate).rem_euclid(TAU);
            if fh < nyq {
                s += self.phase[i].sin() * w;
            }
        }
        let cut = (160.0 + 680.0 * self.env * self.env).min(nyq * 0.5);
        let lp_c = 1.0 - (-TAU * cut / self.rate).exp();
        self.lp = flush_f64(self.lp + lp_c * (s - self.lp));
        self.env *= (-1.0 / (0.30 * self.rate)).exp();
        (self.lp * 1.25).tanh() * 0.34 * self.vel * duck
    }
}

struct HatVoice {
    rng: Rng,
    env: f64,
    vel: f64,
    hp_prev: f64,
    lp_prev: f64,
    pan: f64,
    rate: f64,
}

impl HatVoice {
    fn new(rate: f64, seed: u64) -> Self {
        Self {
            rng: Rng::new(derive(seed, &[0x4841_5450_554c_5345])),
            env: 0.0,
            vel: 0.0,
            hp_prev: 0.0,
            lp_prev: 0.0,
            pan: 0.18,
            rate,
        }
    }

    fn trigger(&mut self, vel: f64, pan: f64) {
        self.env = 1.0;
        self.vel = vel.clamp(0.0, 1.2);
        self.pan = pan.clamp(-0.6, 0.6);
    }

    #[inline]
    fn next_sample(&mut self) -> [f64; 2] {
        if self.env < 1e-5 {
            self.env = 0.0;
            return [0.0, 0.0];
        }
        let n = f64::from(self.rng.signed());
        let hp_c = 1.0 - (-TAU * 6200.0 / self.rate).exp();
        let lp_c = 1.0 - (-TAU * 13_500.0 / self.rate).exp();
        self.hp_prev = flush_f64(self.hp_prev + hp_c * (n - self.hp_prev));
        let hp = n - self.hp_prev;
        self.lp_prev = flush_f64(self.lp_prev + lp_c * (hp - self.lp_prev));
        let out = self.lp_prev * self.env * self.env * 0.14 * self.vel;
        self.env *= (-1.0 / (0.048 * self.rate)).exp();
        let ang = (self.pan + 1.0) * FRAC_PI_4;
        [out * ang.cos(), out * ang.sin()]
    }
}

const PAD_NOTES: usize = 3;
const PAD_HARMS: usize = 6;

struct HarmonicPadBank {
    rate: f64,
    cur_hz: [f64; PAD_NOTES],
    target_hz: [f64; PAD_NOTES],
    phase: [[f64; PAD_HARMS]; PAD_NOTES],
    stretch: f64,
    env: f64,
    target_env: f64,
}

impl HarmonicPadBank {
    fn new(rate: f64, initial_hz: [f64; PAD_NOTES], seed: u64) -> Self {
        let mut rng = Rng::new(derive(seed, &[0x5041_4453_594e_5448]));
        let mut phase = [[0.0; PAD_HARMS]; PAD_NOTES];
        for row in &mut phase {
            for p in row {
                *p = f64::from(rng.unit()) * TAU;
            }
        }
        Self {
            rate,
            cur_hz: initial_hz,
            target_hz: initial_hz,
            phase,
            stretch: 2.02,
            env: 0.0,
            target_env: 0.72,
        }
    }

    fn set_chord(&mut self, hz: [f64; PAD_NOTES], stretch: f64, level: f64) {
        self.target_hz = hz;
        self.stretch = stretch.clamp(1.98, 2.16);
        self.target_env = level.clamp(0.0, 1.0);
    }

    fn render_block(&mut self, out: &mut [[f64; 2]]) {
        let nyq = NYQUIST_GUARD_RATIO * self.rate;
        let hz_alpha = 1.0 - (-1.0 / (0.045 * self.rate)).exp();
        let env_alpha = 1.0 - (-1.0 / (0.065 * self.rate)).exp();
        const PANS: [f64; PAD_NOTES] = [-0.48, 0.05, 0.48];
        const AMPS: [f64; PAD_HARMS] = [0.48, 0.30, 0.21, 0.15, 0.10, 0.07];
        // Slight glassy stretch ratios so Sethares adaptive tuning has rich partials to align.
        let mut ratios = [1.0; PAD_HARMS];
        for (h, slot) in ratios.iter_mut().enumerate() {
            *slot = ((h + 1) as f64).powf(self.stretch.log2());
        }

        for frame in out.iter_mut() {
            self.env += env_alpha * (self.target_env - self.env);
            let mut l = 0.0;
            let mut r = 0.0;
            for n in 0..PAD_NOTES {
                self.cur_hz[n] += hz_alpha * (self.target_hz[n] - self.cur_hz[n]);
                let mut voice_s = 0.0;
                for h in 0..PAD_HARMS {
                    let fh = self.cur_hz[n] * ratios[h];
                    self.phase[n][h] = (self.phase[n][h] + TAU * fh / self.rate).rem_euclid(TAU);
                    let tap = nyquist_taper(fh, self.rate);
                    if tap > 0.0 && fh < nyq {
                        voice_s += self.phase[n][h].sin() * AMPS[h] * tap;
                    }
                }
                let ang = (PANS[n] + 1.0) * FRAC_PI_4;
                l += voice_s * ang.cos();
                r += voice_s * ang.sin();
            }
            let g = 0.165 * self.env;
            frame[0] += l * g;
            frame[1] += r * g;
        }
    }
}

const SHIMMER_PARTIALS: usize = 6;

struct SabraShimmerVoice {
    rate: f64,
    phase: [f64; SHIMMER_PARTIALS],
    cur_hz: [f64; SHIMMER_PARTIALS],
    target_hz: [f64; SHIMMER_PARTIALS],
    band_gains: [f64; 3],
    target_bands: [f64; 3],
    azimuth: f64,
    target_azimuth: f64,
    burst_accent: f64,
    target_burst: f64,
}

impl SabraShimmerVoice {
    fn new(rate: f64, root_hz: f64, seed: u64) -> Self {
        let mut rng = Rng::new(derive(seed, &[0x5348_494d_4d45_5201]));
        let ratios = [2.0, 3.0, 4.5, 6.0, 7.5, 9.0];
        let cur_hz =
            std::array::from_fn(|i| (root_hz * ratios[i]).min(NYQUIST_GUARD_RATIO * rate * 0.9));
        let phase = std::array::from_fn(|_| f64::from(rng.unit()) * TAU);
        Self {
            rate,
            phase,
            cur_hz,
            target_hz: cur_hz,
            band_gains: [0.4, 0.3, 0.2],
            target_bands: [0.4, 0.3, 0.2],
            azimuth: 0.0,
            target_azimuth: 0.0,
            burst_accent: 0.0,
            target_burst: 0.0,
        }
    }

    fn update(
        &mut self,
        tuned_freqs: [f64; SHIMMER_PARTIALS],
        bands: [f64; 3],
        azimuth: f64,
        burst: f64,
    ) {
        self.target_hz = tuned_freqs;
        self.target_bands = bands;
        self.target_azimuth = azimuth.clamp(-0.92, 0.92);
        self.target_burst = burst.clamp(0.0, 1.0);
    }

    fn render_block(&mut self, out: &mut [[f64; 2]], level: f64) {
        let nyq = NYQUIST_GUARD_RATIO * self.rate;
        let alpha = 1.0 - (-1.0 / (0.04 * self.rate)).exp();
        let az_alpha = 1.0 - (-1.0 / (0.05 * self.rate)).exp();

        for frame in out.iter_mut() {
            self.azimuth += az_alpha * (self.target_azimuth - self.azimuth);
            self.burst_accent += alpha * (self.target_burst - self.burst_accent);
            for b in 0..3 {
                self.band_gains[b] += alpha * (self.target_bands[b] - self.band_gains[b]);
            }
            let mut l = 0.0;
            let mut r = 0.0;
            for i in 0..SHIMMER_PARTIALS {
                self.cur_hz[i] += alpha * (self.target_hz[i] - self.cur_hz[i]);
                let fh = self.cur_hz[i];
                self.phase[i] = (self.phase[i] + TAU * fh / self.rate).rem_euclid(TAU);
                let tap = nyquist_taper(fh, self.rate);
                if tap > 0.0 && fh < nyq {
                    let b_idx = i / 2; // 0..1 -> low, 2..3 -> mid, 4..5 -> high
                    let burst_boost = if b_idx == 2 {
                        1.0 + 1.45 * self.burst_accent
                    } else if b_idx == 1 {
                        1.0 + 0.65 * self.burst_accent
                    } else {
                        1.0
                    };
                    let s = self.phase[i].sin() * tap * self.band_gains[b_idx] * burst_boost * 0.22;
                    let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                    let pan = (self.azimuth + side * 0.22 * (i as f64 / SHIMMER_PARTIALS as f64))
                        .clamp(-0.95, 0.95);
                    let ang = (pan + 1.0) * FRAC_PI_4;
                    l += s * ang.cos();
                    r += s * ang.sin();
                }
            }
            frame[0] += l * level;
            frame[1] += r * level;
        }
    }
}

/// Full stereo cross-coupled orchestra integrating [`AdaptiveTuningEngine`],
/// [`WassersteinMorphVoice`], [`SabraTurbulenceEngine`], [`KuramotoGrooveEngine`],
/// [`ModalChamber`], and [`MasterGlue`].
pub struct CrossCoupledOrchestra {
    opts: LivingMathOptions,
    tuning: AdaptiveTuningEngine,
    lead: WassersteinMorphVoice,
    sabra: SabraTurbulenceEngine,
    groove: KuramotoGrooveEngine,
    chamber: ModalChamber,
    master_glue: MasterGlue,
    kick: KickVoice,
    bass: BassVoice,
    hat: HatVoice,
    pad: HarmonicPadBank,
    shimmer: SabraShimmerVoice,
    tension_memory: f64,
    prev_audio_rms: f64,
}

impl CrossCoupledOrchestra {
    pub fn new(opts: LivingMathOptions) -> Result<Self> {
        opts.validate()?;
        let rate_f = f64::from(opts.rate);
        let root_hz = midi_to_hz(opts.root_midi);

        let tuning_cfg = AdaptiveTuningConfig {
            anchor_strength: opts.anchor_strength,
            target_roughness: 0.0,
            max_shift_cents: 58.0,
            curve_steps: 401,
            ratio_max: 2.5,
            chamber_weight: opts.coupling.chamber_to_sethares,
            sample_rate: opts.rate,
        };
        let tuning = AdaptiveTuningEngine::new(root_hz, tuning_cfg)?;

        let lead_base_hz = midi_to_hz(opts.root_midi + 12);
        let spec_a = TimbreSpectrum::preset(SpectralPreset::Choir, lead_base_hz)?;
        let spec_b = TimbreSpectrum::preset(SpectralPreset::Glass, lead_base_hz)?;
        let lead = WassersteinMorphVoice::new(
            opts.rate,
            lead_base_hz,
            spec_a,
            spec_b,
            opts.morph_mode,
            derive(opts.seed, &[0x4c45_4144_564f_4943]),
        )?;

        let sabra_cfg = SabraTurbulenceConfig {
            reynolds_drive: opts.base_reynolds_drive,
            acoustic_coupling: 1.45,
            energy_cap: 36.0,
            max_azimuth: 0.86,
        };
        let sabra =
            SabraTurbulenceEngine::new(sabra_cfg, derive(opts.seed, &[0x5341_4252_414f_5243]))?;

        let groove_cfg = if opts.kuramoto_enabled {
            KuramotoGrooveConfig {
                base_bpm: opts.bpm,
                base_coupling: 4.8,
                groove_grounding: opts.groove_grounding,
                rubato_depth: 0.026,
                natural_ratios: [1.000, 0.986, 1.018, 0.976, 1.020],
                polymetric_ratios: [1.0, 1.0, 2.0, 1.5, 0.5],
                rigid_clock: false,
            }
        } else {
            KuramotoGrooveConfig::rigid_control(opts.bpm)
        };
        let groove =
            KuramotoGrooveEngine::new(groove_cfg, derive(opts.seed, &[0x4b55_5241_4f52_4348]))?;

        let chamber = ModalChamber::new(
            opts.rate,
            root_hz,
            0.22,
            derive(opts.seed, &[0x4348_414d_4245_5231]),
        );
        let master_glue = MasterGlue::new(opts.rate);
        let kick = KickVoice::new(rate_f);
        let bass = BassVoice::new(rate_f, root_hz * 0.5);
        let hat = HatVoice::new(rate_f, opts.seed);
        let pad_init = [
            midi_to_hz(opts.root_midi),
            midi_to_hz(opts.root_midi + 3),
            midi_to_hz(opts.root_midi + 7),
        ];
        let pad = HarmonicPadBank::new(rate_f, pad_init, opts.seed);
        let shimmer = SabraShimmerVoice::new(rate_f, root_hz, opts.seed);

        Ok(Self {
            opts,
            tuning,
            lead,
            sabra,
            groove,
            chamber,
            master_glue,
            kick,
            bass,
            hat,
            pad,
            shimmer,
            tension_memory: 0.0,
            prev_audio_rms: 0.0,
        })
    }

    /// Renders the complete multi-bar stereo piece deterministically, returning the stereo
    /// master buffer, per-beat trace samples, and quantitative mathematical summary.
    pub fn render(&mut self) -> Result<(Vec<Stereo>, Vec<TraceSample>, LivingOrchestraSummary)> {
        let rate = self.opts.rate;
        let rate_f = f64::from(rate);
        let beat_s = 60.0 / self.opts.bpm;
        let bar_s = 4.0 * beat_s;
        let music_s = f64::from(self.opts.bars) * bar_s;
        let tail_s = 1.5;
        let total_frames = ((music_s + tail_s) * rate_f).round() as usize;
        let music_frames = (music_s * rate_f).round() as usize;
        let hop = 128usize;

        // 4-bar harmonic progression in D minor / Dorian (semitone offsets from root_midi):
        // Bar 0: Dm7 (0, 3, 7), Bar 1: BbMaj7 (-4, 0, 3), Bar 2: C9 (-2, 2, 5), Bar 3: Am7 (-5, -2, 2)
        const CHORDS: [[i32; 3]; 4] = [[0, 3, 7], [-4, 0, 3], [-2, 2, 5], [-5, -2, 2]];
        const BASS_ROOTS: [i32; 4] = [-12, -16, -14, -17];
        // Expressive 16-step (eighth-note per 2 bars) Dorian/minor melodic motif (Option<semitone offset>).
        const MOTIF_A: [Option<i32>; 16] = [
            Some(12),
            None,
            Some(15),
            Some(17),
            Some(19),
            None,
            Some(17),
            Some(15),
            Some(14),
            None,
            Some(12),
            Some(10),
            Some(12),
            Some(15),
            None,
            Some(14),
        ];
        const MOTIF_B: [Option<i32>; 16] = [
            Some(19),
            None,
            Some(22),
            Some(24),
            Some(22),
            Some(19),
            None,
            Some(17),
            Some(15),
            Some(17),
            Some(19),
            None,
            Some(17),
            Some(14),
            Some(12),
            None,
        ];

        // Section milestones scaled proportionally to `bars` (works for 4..=64 bars).
        let bars_f = f64::from(self.opts.bars);
        let sec_dev_bar = 0.25 * bars_f;
        let sec_turb_bar = 0.50 * bars_f;
        let frag_start_bar = 0.625 * bars_f;
        let drop_bar = 0.75 * bars_f;

        let mut master = vec![[0.0_f32; 2]; total_frames];
        let mut trace = Vec::new();
        let mut lead_buf = vec![[0.0_f32; 2]; hop];
        let mut chamber_in = vec![[0.0_f32; 2]; hop];
        let mut chamber_out = vec![[0.0_f32; 2]; hop];
        let mut mix_f64 = vec![[0.0_f64; 2]; hop];

        let mut prev_chord_idx: Option<usize> = None;
        let mut prev_melody_step: Option<usize> = None;
        let mut prev_tuning_beat: Option<usize> = None;
        let mut prev_trace_beat: Option<usize> = None;
        let mut prev_section_idx: Option<usize> = None;

        // Running summary accumulators.
        let mut order_sum = 0.0_f64;
        let mut order_count = 0usize;
        let mut min_order_r = 1.0_f64;
        let mut pre_drop_min_r = 1.0_f64;
        let mut post_drop_r_sum = 0.0_f64;
        let mut post_drop_r_count = 0usize;
        let mut diss_sum = 0.0_f64;
        let mut diss_count = 0usize;
        let mut shift_sum = 0.0_f64;
        let mut max_shift = 0.0_f64;
        let mut hi_share_sum = 0.0_f64;
        let mut hi_share_count = 0usize;
        let mut w1_sum = 0.0_f64;
        let mut w1_count = 0usize;
        let mut tension_sum = 0.0_f64;
        let mut tension_count = 0usize;

        let mut active_tuning = TuningSnapshot::equal_temperament(midi_to_hz(self.opts.root_midi));
        let mut current_chamber_root = midi_to_hz(self.opts.root_midi);
        let mut last_sabra = SabraFrame {
            energy: 0.0,
            helicity: 0.0,
            normalized_helicity: 0.0,
            high_shell_share: 0.0,
            low_band: 0.5,
            mid_band: 0.35,
            high_band: 0.15,
            stereo_azimuth: 0.0,
            burst_intensity: 0.0,
            burst_triggered: false,
            viscosity: 0.01,
        };

        let fade_frames = (0.18 * rate_f).round() as usize;
        let mut kick_duck = 1.0_f64;
        let duck_rel = 1.0 - (-1.0 / (0.14 * rate_f)).exp();

        let mut pos = 0usize;
        while pos < total_frames {
            let len = (total_frames - pos).min(hop);
            let dt = len as f64 / rate_f;
            let time_s = pos as f64 / rate_f;
            let bar_pos = time_s / bar_s;
            let beat_pos = time_s / beat_s;
            let in_music = pos < music_frames;

            let (section_idx, section_name) = if !in_music {
                (4usize, "tail")
            } else if bar_pos < sec_dev_bar {
                (0, "theme")
            } else if bar_pos < sec_turb_bar {
                (1, "bloom")
            } else if bar_pos < drop_bar {
                (2, "turbulence_fragmentation")
            } else {
                (3, "drop_reunification")
            };

            // 1. Update section spectral endpoints for WassersteinMorphVoice (phase-continuous).
            if prev_section_idx != Some(section_idx) && in_music {
                let base_hz = midi_to_hz(self.opts.root_midi + 12);
                let (spec_a, spec_b) = match section_idx {
                    0 => (
                        TimbreSpectrum::preset(SpectralPreset::Choir, base_hz)?,
                        TimbreSpectrum::preset(SpectralPreset::Glass, base_hz)?,
                    ),
                    1 => (
                        TimbreSpectrum::preset(SpectralPreset::Saw, base_hz)?,
                        TimbreSpectrum::preset(SpectralPreset::Bell, base_hz)?,
                    ),
                    2 => (
                        TimbreSpectrum::preset(SpectralPreset::Bell, base_hz)?,
                        TimbreSpectrum::from_chamber_modes(
                            &self.chamber.mode_frequencies(),
                            base_hz,
                        )?,
                    ),
                    _ => (
                        TimbreSpectrum::preset(SpectralPreset::Organ, base_hz)?,
                        TimbreSpectrum::preset(SpectralPreset::Choir, base_hz)?,
                    ),
                };
                self.lead.set_endpoints(
                    spec_a,
                    spec_b,
                    derive(self.opts.seed, &[0x5345_4354_494f_4e00, section_idx as u64]),
                )?;
                prev_section_idx = Some(section_idx);
            }

            // 2. Step Sabra 16-shell turbulence engine causally from previous hop audio RMS.
            if self.opts.sabra_enabled {
                let reynolds_arc = match section_idx {
                    0 => (self.opts.base_reynolds_drive * 0.70).clamp(0.05, 1.0),
                    1 => self.opts.base_reynolds_drive,
                    2 => (self.opts.base_reynolds_drive + 0.34).clamp(0.0, 1.0),
                    3 => (self.opts.base_reynolds_drive * 0.85).clamp(0.05, 1.0),
                    _ => 0.20,
                };
                self.sabra.set_reynolds_drive(reynolds_arc)?;
                let flux = (self.prev_audio_rms - 0.12).max(0.0);
                last_sabra = self.sabra.step(dt, self.prev_audio_rms, flux)?;
                hi_share_sum += last_sabra.high_shell_share;
                hi_share_count += 1;
            }

            // 3. Cross-coupling: `sabra_to_kuramoto` temporarily loosens coupling on bursts.
            let regime = if !in_music {
                GrooveRegime::Grounded
            } else if bar_pos >= frag_start_bar && bar_pos < drop_bar {
                GrooveRegime::Fragmenting
            } else if bar_pos >= drop_bar && bar_pos < drop_bar + 1.5 {
                GrooveRegime::Reunifying
            } else {
                GrooveRegime::Grounded
            };
            self.groove.set_regime(regime);
            let sabra_loosen = if self.opts.sabra_enabled && self.opts.kuramoto_enabled {
                let pre_drop_boost = if section_idx == 2 { 1.0 } else { 0.65 };
                let turb_drive = (0.95 * last_sabra.burst_intensity
                    + 0.45 * last_sabra.high_shell_share)
                    .clamp(0.0, 1.0);
                (self.opts.coupling.sabra_to_kuramoto * turb_drive * pre_drop_boost)
                    .clamp(0.0, 0.95)
            } else {
                0.0
            };
            self.groove.set_turbulence_loosen(sabra_loosen)?;
            let groove_frame = self.groove.step(dt)?;

            if in_music {
                order_sum += groove_frame.order_r;
                order_count += 1;
                min_order_r = min_order_r.min(groove_frame.order_r);
                if bar_pos >= frag_start_bar && bar_pos < drop_bar {
                    pre_drop_min_r = pre_drop_min_r.min(groove_frame.order_r);
                } else if bar_pos >= drop_bar + 0.35 && bar_pos < drop_bar + 2.5 {
                    post_drop_r_sum += groove_frame.order_r;
                    post_drop_r_count += 1;
                }
            }

            // 4. Update bounded tension memory (EMA of rhythmic desync + turbulent energy + phrase arc).
            let desync = (1.0 - groove_frame.order_r).clamp(0.0, 1.0);
            let phrase_arc = 0.5 - 0.5 * (TAU * (bar_pos / 4.0)).cos();
            let raw_tension = (0.55 * desync
                + 0.30
                    * if self.opts.sabra_enabled {
                        last_sabra.burst_intensity
                    } else {
                        0.0
                    }
                + 0.25 * phrase_arc * if section_idx == 2 { 1.35 } else { 0.75 })
            .clamp(0.0, 1.0);
            let mem_alpha = 1.0 - (-dt / 0.45).exp();
            self.tension_memory += mem_alpha * (raw_tension - self.tension_memory);
            if in_music {
                tension_sum += self.tension_memory;
                tension_count += 1;
            }

            // 5. Update chord & `ModalChamber` at each bar boundary.
            let bar_idx = (bar_pos.floor() as usize).min(usize::from(self.opts.bars));
            let chord_idx = bar_idx % CHORDS.len();
            if prev_chord_idx != Some(chord_idx) && in_music {
                let chord = CHORDS[chord_idx];
                let chord_root_midi =
                    (i32::from(self.opts.root_midi) + chord[0]).clamp(24, 96) as u8;
                let accent_midi =
                    (i32::from(self.opts.root_midi) + chord[2] + 12).clamp(24, 108) as u8;
                current_chamber_root =
                    active_tuning.freq_for_midi(self.opts.root_midi, chord_root_midi);
                let accent_hz = active_tuning.freq_for_midi(self.opts.root_midi, accent_midi);
                let weirdness = match section_idx {
                    0 => 0.16_f32,
                    1 => 0.34_f32,
                    2 => 0.62_f32,
                    _ => 0.22_f32,
                };
                self.chamber
                    .retune_gently(current_chamber_root, Some(accent_hz), weirdness);
                prev_chord_idx = Some(chord_idx);
            }

            // 6. Update Sethares `AdaptiveTuningEngine` twice per bar (strictly causal).
            let tuning_slot = (beat_pos * 0.5).floor() as usize;
            if prev_tuning_beat != Some(tuning_slot) && in_music {
                if self.opts.sethares_enabled {
                    // Cross-coupling: `kuramoto_to_sethares` raises target_roughness on desync,
                    // snaps back to 0.0 (consonance minima) on sync/drop!
                    let target_roughness = if self.opts.kuramoto_enabled
                        && self.opts.coupling.kuramoto_to_sethares > 0.0
                    {
                        let drop_snap = if regime == GrooveRegime::Reunifying {
                            0.15
                        } else {
                            1.0
                        };
                        (self.opts.coupling.kuramoto_to_sethares * desync * 2.2 * drop_snap)
                            .clamp(0.0, 0.92)
                    } else if section_idx == 2 {
                        0.32
                    } else {
                        0.0
                    };
                    self.tuning.set_target_roughness(target_roughness)?;
                    self.tuning
                        .set_chamber_weight(self.opts.coupling.chamber_to_sethares)?;

                    // Reference active timbre spectrum (blends slightly stretched glassy partials
                    // in development/turbulence with warm harmonic core in theme/drop).
                    let ref_root = midi_to_hz(self.opts.root_midi);
                    let stretch: f64 = if section_idx == 2 {
                        2.12
                    } else if section_idx == 1 {
                        2.06
                    } else {
                        2.03
                    };
                    let inst_f: Vec<f64> = (1..=8)
                        .map(|k| ref_root * (k as f64).powf(stretch.log2()))
                        .collect();
                    let inst_a: Vec<f64> = (1..=8).map(|k| 1.0 / (k as f64).powf(0.88)).collect();
                    let modes_opt = if self.opts.coupling.chamber_to_sethares > 0.0 {
                        Some(self.chamber.mode_frequencies())
                    } else {
                        None
                    };
                    active_tuning = self
                        .tuning
                        .update_from_spectra(ref_root, &inst_f, &inst_a, modes_opt.as_deref())?
                        .clone();
                } else {
                    active_tuning =
                        TuningSnapshot::equal_temperament(midi_to_hz(self.opts.root_midi));
                }

                // Update harmonic pad & shimmer pitches smoothly from active tuning.
                let chord = CHORDS[chord_idx];
                let pad_hz = std::array::from_fn(|i| {
                    let m = (i32::from(self.opts.root_midi) + chord[i]).clamp(24, 96) as u8;
                    active_tuning.freq_for_midi(self.opts.root_midi, m)
                });
                let pad_stretch = if section_idx == 2 { 2.09 } else { 2.02 };
                let pad_lvl = if section_idx == 3 { 0.82 } else { 0.68 };
                self.pad.set_chord(pad_hz, pad_stretch, pad_lvl);

                let shimmer_degs = [12, 15, 19, 22, 24, 27];
                let shimmer_hz = std::array::from_fn(|i| {
                    let m = (i32::from(self.opts.root_midi) + shimmer_degs[i]).clamp(36, 108) as u8;
                    active_tuning.freq_for_midi(self.opts.root_midi, m)
                });
                let (bands, az, burst) = if self.opts.sabra_enabled {
                    (
                        [
                            last_sabra.low_band,
                            last_sabra.mid_band,
                            last_sabra.high_band,
                        ],
                        last_sabra.stereo_azimuth,
                        last_sabra.burst_intensity,
                    )
                } else {
                    ([0.45, 0.35, 0.20], 0.0, 0.0)
                };
                self.shimmer.update(shimmer_hz, bands, az, burst);

                diss_sum += active_tuning.mean_dissonance;
                diss_count += 1;
                let mean_off = active_tuning.mean_abs_offset_cents();
                shift_sum += mean_off;
                max_shift = max_shift.max(
                    active_tuning
                        .offsets_cents
                        .iter()
                        .map(|x| x.abs())
                        .fold(0.0_f64, f64::max),
                );
                prev_tuning_beat = Some(tuning_slot);
            } else if self.opts.sabra_enabled && in_music {
                // Keep Sabra shimmer band/azimuth modulation responsive at hop rate.
                let shimmer_degs = [12, 15, 19, 22, 24, 27];
                let shimmer_hz = std::array::from_fn(|i| {
                    let m = (i32::from(self.opts.root_midi) + shimmer_degs[i]).clamp(36, 108) as u8;
                    active_tuning.freq_for_midi(self.opts.root_midi, m)
                });
                self.shimmer.update(
                    shimmer_hz,
                    [
                        last_sabra.low_band,
                        last_sabra.mid_band,
                        last_sabra.high_band,
                    ],
                    last_sabra.stereo_azimuth,
                    last_sabra.burst_intensity,
                );
            }

            // 7. Cross-coupling: `tension_to_wasserstein` drives lead spectral portamento!
            let base_morph = 0.10 + 0.80 * phrase_arc;
            let morph_t = if self.opts.coupling.tension_to_wasserstein > 0.0 {
                let k = self.opts.coupling.tension_to_wasserstein;
                ((1.0 - k) * base_morph + k * (0.12 + 0.85 * self.tension_memory)).clamp(0.0, 1.0)
            } else {
                base_morph.clamp(0.0, 1.0)
            };
            self.lead.set_morph(morph_t)?;
            if self.opts.sabra_enabled {
                self.lead
                    .set_pan((0.28 * last_sabra.stereo_azimuth).clamp(-0.45, 0.45))?;
            } else {
                self.lead.set_pan(0.0)?;
            }

            // 8. Melodic lead phrasing (shifted gently by Kuramoto musician 3 micro-timing).
            if in_music {
                let lead_time_s =
                    (time_s + groove_frame.micro_timing_s[GrooveMusician::Lead as usize]).max(0.0);
                let eighth_idx = (lead_time_s / (0.5 * beat_s)).floor() as usize;
                if prev_melody_step != Some(eighth_idx) {
                    let motif = if section_idx == 1 || section_idx == 3 {
                        &MOTIF_B
                    } else {
                        &MOTIF_A
                    };
                    if let Some(semi) = motif[eighth_idx % motif.len()] {
                        let m = (i32::from(self.opts.root_midi) + semi).clamp(36, 104) as u8;
                        let hz = active_tuning.freq_for_midi(self.opts.root_midi, m);
                        self.lead.set_pitch_hz(hz)?;
                        let lead_gain = if section_idx == 3 { 0.44 } else { 0.36 };
                        self.lead.set_gain(lead_gain)?;
                    } else {
                        self.lead.set_gain(0.11)?;
                    }
                    prev_melody_step = Some(eighth_idx);
                }

                // Kuramoto-entrained rhythmic triggers (kick, bass, hat).
                if groove_frame.subdivision_triggers[GrooveMusician::Kick as usize] {
                    let vel = if section_idx == 3 { 1.05 } else { 0.88 };
                    self.kick.trigger(vel);
                    kick_duck = 0.38;
                }
                if groove_frame.subdivision_triggers[GrooveMusician::Bass as usize] {
                    let root_off = BASS_ROOTS[chord_idx];
                    let bass_midi = (i32::from(self.opts.root_midi) + root_off).clamp(24, 72) as u8;
                    let bass_hz = active_tuning.freq_for_midi(self.opts.root_midi, bass_midi);
                    self.bass
                        .trigger(bass_hz, if section_idx == 3 { 0.96 } else { 0.80 });
                }
                if groove_frame.subdivision_triggers[GrooveMusician::Hat as usize] {
                    let hat_vel = if section_idx == 0 {
                        0.45
                    } else if section_idx == 2 {
                        0.72 + 0.30 * last_sabra.burst_intensity
                    } else {
                        0.78
                    };
                    let hat_pan = if self.opts.sabra_enabled {
                        (0.35 * last_sabra.stereo_azimuth).clamp(-0.5, 0.5)
                    } else {
                        0.15
                    };
                    self.hat.trigger(hat_vel, hat_pan);
                }
            } else {
                // Smooth release into the acoustic ModalChamber tail.
                self.lead.set_gain(0.0)?;
                self.pad.set_chord(
                    [
                        midi_to_hz(self.opts.root_midi),
                        midi_to_hz(self.opts.root_midi + 3),
                        midi_to_hz(self.opts.root_midi + 7),
                    ],
                    2.02,
                    0.0,
                );
            }

            // 9. Synthesize all voices for this hop.
            self.lead.render_block(&mut lead_buf[..len])?;
            let lead_telem = self.lead.telemetry();
            if in_music {
                w1_sum += lead_telem.wasserstein_distance_hz;
                w1_count += 1;
            }

            for frame in &mut mix_f64[..len] {
                *frame = [0.0, 0.0];
            }
            self.pad.render_block(&mut mix_f64[..len]);
            let shimmer_lvl = if !in_music {
                0.0
            } else if section_idx == 2 {
                0.24
            } else {
                0.16
            };
            self.shimmer.render_block(&mut mix_f64[..len], shimmer_lvl);

            for i in 0..len {
                let k = self.kick.next_sample();
                kick_duck += duck_rel * (1.0 - kick_duck);
                let b = self.bass.next_sample(kick_duck);
                let h = self.hat.next_sample();
                let lead_l = f64::from(lead_buf[i][0]);
                let lead_r = f64::from(lead_buf[i][1]);

                // Feed Lead + Pad + Shimmer into the sympathetic ModalChamber (keep kick/bass dry & punchy).
                chamber_in[i] = [
                    (0.55 * lead_l + 0.50 * mix_f64[i][0]) as f32,
                    (0.55 * lead_r + 0.50 * mix_f64[i][1]) as f32,
                ];

                mix_f64[i][0] += lead_l + k + b + h[0];
                mix_f64[i][1] += lead_r + k + b + h[1];
            }

            self.chamber
                .process_block(&chamber_in[..len], &mut chamber_out[..len]);

            let ch_mix = self.opts.chamber_mix;
            let mut hop_sq = 0.0_f64;
            for i in 0..len {
                let raw_l = (mix_f64[i][0] + ch_mix * f64::from(chamber_out[i][0])) as f32;
                let raw_r = (mix_f64[i][1] + ch_mix * f64::from(chamber_out[i][1])) as f32;
                let glued = self.master_glue.process([raw_l, raw_r]);

                let frame_idx = pos + i;
                let left_frames = total_frames - frame_idx - 1;
                let end_fade = if left_frames < fade_frames {
                    (left_frames as f32 / fade_frames.max(1) as f32).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let out_l = master_soft_knee(glued[0] * end_fade);
                let out_r = master_soft_knee(glued[1] * end_fade);
                require(
                    out_l.is_finite()
                        && out_r.is_finite()
                        && out_l.abs() < 1.0
                        && out_r.abs() < 1.0,
                    "CrossCoupledOrchestra: master audio violated finite/headroom invariant",
                )?;
                master[frame_idx] = [out_l, out_r];
                hop_sq += 0.5
                    * (f64::from(out_l) * f64::from(out_l) + f64::from(out_r) * f64::from(out_r));
            }
            self.prev_audio_rms = (hop_sq / len as f64).sqrt();

            // 10. Record trace snapshot once per beat.
            let trace_beat = beat_pos.floor() as usize;
            if prev_trace_beat != Some(trace_beat) && in_music {
                trace.push(TraceSample {
                    time_s,
                    bar_pos,
                    section: section_name.to_string(),
                    kuramoto_order_r: groove_frame.order_r,
                    kuramoto_coupling: groove_frame.effective_coupling,
                    kuramoto_bpm: groove_frame.effective_bpm,
                    kuramoto_regime: groove_frame.regime,
                    sabra_energy: last_sabra.energy,
                    sabra_helicity: last_sabra.helicity,
                    sabra_normalized_helicity: last_sabra.normalized_helicity,
                    sabra_high_shell_share: last_sabra.high_shell_share,
                    sabra_azimuth: last_sabra.stereo_azimuth,
                    sabra_burst_intensity: last_sabra.burst_intensity,
                    sethares_target_roughness: active_tuning.target_roughness,
                    sethares_mean_dissonance: active_tuning.mean_dissonance,
                    sethares_mean_offset_cents: active_tuning.mean_abs_offset_cents(),
                    sethares_octave_ratio: active_tuning.octave_ratio,
                    wasserstein_morph_t: lead_telem.morph_t,
                    wasserstein_w1_hz: lead_telem.wasserstein_distance_hz,
                    wasserstein_log_centroid_hz: lead_telem.log_centroid_hz,
                    tension_memory: self.tension_memory,
                    chamber_root_hz: current_chamber_root,
                });
                prev_trace_beat = Some(trace_beat);
            }

            pos += len;
        }

        let post_drop_mean_r = if post_drop_r_count > 0 {
            post_drop_r_sum / post_drop_r_count as f64
        } else {
            1.0
        };
        let sabra_audit =
            SabraTurbulenceEngine::inviscid_conservation_audit(400, 1e-3, self.opts.seed)?;
        let summary = LivingOrchestraSummary {
            mean_order_r: if order_count > 0 {
                order_sum / order_count as f64
            } else {
                1.0
            },
            min_order_r,
            pre_drop_min_order_r: pre_drop_min_r,
            post_drop_mean_order_r: post_drop_mean_r,
            drop_reunification_delta_r: post_drop_mean_r - pre_drop_min_r,
            realized_mean_bpm: self.groove.realized_mean_bpm(),
            mean_sethares_dissonance: if diss_count > 0 {
                diss_sum / diss_count as f64
            } else {
                0.0
            },
            mean_tuning_shift_cents: if diss_count > 0 {
                shift_sum / diss_count as f64
            } else {
                0.0
            },
            max_tuning_shift_cents: max_shift,
            sabra_peak_energy: if self.opts.sabra_enabled {
                self.sabra.ledger().peak_energy
            } else {
                0.0
            },
            sabra_mean_high_shell_share: if hi_share_count > 0 {
                hi_share_sum / hi_share_count as f64
            } else {
                0.0
            },
            sabra_burst_count: if self.opts.sabra_enabled {
                self.sabra.ledger().burst_count
            } else {
                0
            },
            sabra_inviscid_audit: sabra_audit,
            mean_wasserstein_w1_hz: if w1_count > 0 {
                w1_sum / w1_count as f64
            } else {
                0.0
            },
            mean_tension_memory: if tension_count > 0 {
                tension_sum / tension_count as f64
            } else {
                0.0
            },
        };

        Ok((master, trace, summary))
    }
}

fn invariants_from_stats(stats: &AudioStats) -> AudioInvariants {
    AudioInvariants {
        frames: stats.frames as usize,
        duration_s: f64::from(stats.frames) / f64::from(stats.sample_rate),
        peak: stats.peak,
        rms_left: stats.rms[0],
        rms_right: stats.rms[1],
        dc_left: stats.dc[0],
        dc_right: stats.dc[1],
        clip_samples: stats.clip_samples,
        all_finite: stats.peak.is_finite()
            && stats.rms[0].is_finite()
            && stats.rms[1].is_finite()
            && stats.dc[0].is_finite()
            && stats.dc[1].is_finite(),
        stereo_correlation: stats.stereo_correlation,
        spectral_centroid_hz: stats.spectral_centroid_hz,
        spectral_bandwidth_hz: stats.spectral_bandwidth_hz,
    }
}

/// Renders a stereo 48 kHz (or custom rate) multi-bar piece via [`CrossCoupledOrchestra`]
/// and exports `master.wav`, `living-math-trace.json`, and `manifest.json` into `out_dir`.
pub fn render_living_orchestra(
    opts: &LivingMathOptions,
    out_dir: &Path,
) -> Result<LivingOrchestraReport> {
    opts.validate()?;
    fs::create_dir_all(out_dir)?;

    let mut orchestra = CrossCoupledOrchestra::new(opts.clone())?;
    let (audio, trace, summary) = orchestra.render()?;

    let wav_path = out_dir.join("master.wav");
    let mut writer = export::float_wav(&wav_path, opts.rate)?;
    export::samples(&mut writer, &audio)?;
    writer.finalize()?;

    let stats = analysis::wav(&wav_path)?;
    let invariants = invariants_from_stats(&stats);
    require(
        invariants.all_finite && invariants.clip_samples == 0,
        "render_living_orchestra: exported WAV violated finite/zero-clip invariant",
    )?;

    let trace_path = out_dir.join("living-math-trace.json");
    save_json(&trace_path, &trace)?;

    let report = LivingOrchestraReport {
        schema: SCHEMA,
        engine: env!("CARGO_PKG_VERSION").to_string(),
        condition_name: opts.condition_name.clone(),
        options: opts.clone(),
        reduced_order_caveat: SABRA_REDUCED_ORDER_CAVEAT.to_string(),
        invariants,
        summary,
        master_wav: "master.wav".to_string(),
        trace_json: "living-math-trace.json".to_string(),
    };
    save_json(&out_dir.join("manifest.json"), &report)?;
    Ok(report)
}

/// Summary metrics for one condition inside [`LivingMathAblationReport`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AblationConditionSummary {
    pub condition_name: String,
    pub description: String,
    pub dir_name: String,
    pub invariants: AudioInvariants,
    pub summary: LivingOrchestraSummary,
    pub waveform_l2_diff_vs_baseline: f64,
    pub centroid_delta_hz_vs_baseline: f64,
}

/// Pairwise L2 audio divergence between `06-cross-coupled-full` and an isolated control.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrossCoupledControlDiff {
    pub control_name: String,
    pub waveform_l2_diff: f64,
    pub centroid_delta_hz: f64,
}

/// Aggregate matched-seed ablation report written to `ablation-report.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LivingMathAblationReport {
    pub schema: u32,
    pub engine: String,
    pub seed: u64,
    pub rate: u32,
    pub bars: u16,
    pub reduced_order_caveat: String,
    pub conditions: Vec<AblationConditionSummary>,
    pub cross_coupled_vs_controls: Vec<CrossCoupledControlDiff>,
}

fn stereo_l2_diff(a: &[Stereo], b: &[Stereo]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let mut sq = 0.0_f64;
    for i in 0..n {
        let dl = f64::from(a[i][0]) - f64::from(b[i][0]);
        let dr = f64::from(a[i][1]) - f64::from(b[i][1]);
        sq += 0.5 * (dl * dl + dr * dr);
    }
    (sq / n as f64).sqrt()
}

/// Runs the 6 matched-seed living-math ablation conditions (default 16 bars) into `out_dir`
/// and writes `ablation-report.json`.
pub fn run_living_math_ablation(
    out_dir: &Path,
    seed: u64,
    rate: u32,
) -> Result<LivingMathAblationReport> {
    run_living_math_ablation_with_bars(out_dir, seed, rate, 16)
}

/// Runs the 6 matched-seed living-math ablation conditions with a configurable bar count
/// (`4..=64`), exporting each condition subdirectory and `ablation-report.json`.
pub fn run_living_math_ablation_with_bars(
    out_dir: &Path,
    seed: u64,
    rate: u32,
    bars: u16,
) -> Result<LivingMathAblationReport> {
    check_rate(rate)?;
    require((4..=64).contains(&bars), "ablation bars must be in 4..=64")?;
    fs::create_dir_all(out_dir)?;

    let specs: Vec<(LivingMathOptions, &str)> = vec![
        (
            LivingMathOptions::baseline(seed, rate, bars),
            "Fixed 12-TET tuning, rigid metronomic clock, linear spectral crossfade, Sabra bypassed.",
        ),
        (
            LivingMathOptions::sethares_only(seed, rate, bars),
            "Isolated Sethares/Plomp-Levelt adaptive microtonal tuning with tonal anchors.",
        ),
        (
            LivingMathOptions::wasserstein_only(seed, rate, bars),
            "Isolated 1D Wasserstein optimal-transport spectral portamento lead.",
        ),
        (
            LivingMathOptions::sabra_only(seed, rate, bars),
            "Isolated reduced-order 16-shell helical Sabra turbulence spatial shimmer & bursts.",
        ),
        (
            LivingMathOptions::kuramoto_only(seed, rate, bars),
            "Isolated 5-musician Kuramoto entrainment with rubato & fragmentation -> drop reunification.",
        ),
        (
            LivingMathOptions::cross_coupled_full(seed, rate, bars),
            "All 4 kernels enabled with bounded cross-coupling (Sabra->Kuramoto->Sethares, Chamber->Sethares, Tension->Wasserstein).",
        ),
    ];

    let mut rendered_audio: Vec<Vec<Stereo>> = Vec::with_capacity(specs.len());
    let mut reports: Vec<(LivingOrchestraReport, &str)> = Vec::with_capacity(specs.len());

    for (opts, desc) in specs {
        let sub_dir = out_dir.join(&opts.condition_name);
        fs::create_dir_all(&sub_dir)?;

        let mut orchestra = CrossCoupledOrchestra::new(opts.clone())?;
        let (audio, trace, summary) = orchestra.render()?;

        let wav_path = sub_dir.join("master.wav");
        let mut writer = export::float_wav(&wav_path, opts.rate)?;
        export::samples(&mut writer, &audio)?;
        writer.finalize()?;

        let stats = analysis::wav(&wav_path)?;
        let invariants = invariants_from_stats(&stats);
        require(
            invariants.all_finite && invariants.clip_samples == 0,
            format!(
                "ablation {} violated finite/zero-clip invariant",
                opts.condition_name
            ),
        )?;

        save_json(&sub_dir.join("living-math-trace.json"), &trace)?;
        let report = LivingOrchestraReport {
            schema: SCHEMA,
            engine: env!("CARGO_PKG_VERSION").to_string(),
            condition_name: opts.condition_name.clone(),
            options: opts,
            reduced_order_caveat: SABRA_REDUCED_ORDER_CAVEAT.to_string(),
            invariants,
            summary,
            master_wav: "master.wav".to_string(),
            trace_json: "living-math-trace.json".to_string(),
        };
        save_json(&sub_dir.join("manifest.json"), &report)?;
        rendered_audio.push(audio);
        reports.push((report, desc));
    }

    let baseline_audio = &rendered_audio[0];
    let baseline_centroid = reports[0].0.invariants.spectral_centroid_hz.unwrap_or(0.0);
    let mut conditions = Vec::with_capacity(reports.len());

    for (idx, (rep, desc)) in reports.iter().enumerate() {
        let l2_diff = if idx == 0 {
            0.0
        } else {
            stereo_l2_diff(baseline_audio, &rendered_audio[idx])
        };
        let cent_delta = rep.invariants.spectral_centroid_hz.unwrap_or(0.0) - baseline_centroid;
        conditions.push(AblationConditionSummary {
            condition_name: rep.condition_name.clone(),
            description: (*desc).to_string(),
            dir_name: rep.condition_name.clone(),
            invariants: rep.invariants.clone(),
            summary: rep.summary.clone(),
            waveform_l2_diff_vs_baseline: l2_diff,
            centroid_delta_hz_vs_baseline: cent_delta,
        });
    }

    let full_idx = reports.len() - 1;
    let full_audio = &rendered_audio[full_idx];
    let full_centroid = reports[full_idx]
        .0
        .invariants
        .spectral_centroid_hz
        .unwrap_or(0.0);
    let mut cross_coupled_vs_controls = Vec::with_capacity(full_idx);
    for idx in 0..full_idx {
        cross_coupled_vs_controls.push(CrossCoupledControlDiff {
            control_name: reports[idx].0.condition_name.clone(),
            waveform_l2_diff: stereo_l2_diff(full_audio, &rendered_audio[idx]),
            centroid_delta_hz: full_centroid
                - reports[idx]
                    .0
                    .invariants
                    .spectral_centroid_hz
                    .unwrap_or(0.0),
        });
    }

    let ablation_report = LivingMathAblationReport {
        schema: SCHEMA,
        engine: env!("CARGO_PKG_VERSION").to_string(),
        seed,
        rate,
        bars,
        reduced_order_caveat: SABRA_REDUCED_ORDER_CAVEAT.to_string(),
        conditions,
        cross_coupled_vs_controls,
    };
    save_json(&out_dir.join("ablation-report.json"), &ablation_report)?;
    Ok(ablation_report)
}
