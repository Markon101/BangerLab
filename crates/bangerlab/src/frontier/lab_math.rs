//! Frontier synthesis and music-theory mathematical kernels.
//!
//! All kernels are portable, deterministic, `f64`-precision, allocation-bounded,
//! and independently callable without audio-graph or CLI coupling:
//! 1. Sethares (1993) / Plomp-Levelt sensory dissonance and adaptive tuning curves.
//! 2. Exact 1D Optimal Transport (Wasserstein) spectral portamento and metric.
//! 3. Sabra helical turbulence shell model (Lvov, Podivilov & Procaccia 1998).
//! 4. Kuramoto coupled-oscillator groove and rubato entrainment.

use crate::{require, rng::Rng, Result};
use rustfft::num_complex::Complex64;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

// ---------------------------------------------------------------------------
// 1. Sethares / Plomp-Levelt Sensory Dissonance & Adaptive Tuning
// ---------------------------------------------------------------------------

/// Sethares (1993) / Plomp-Levelt sensory roughness constants.
pub const SETHARES_B1: f64 = 3.5;
pub const SETHARES_B2: f64 = 5.75;
pub const SETHARES_D_STAR: f64 = 0.24;
pub const SETHARES_S1: f64 = 0.0207;
pub const SETHARES_S2: f64 = 18.96;

/// Symmetric pairwise sensory dissonance between two partials `(f1, a1)` and `(f2, a2)`.
///
/// Uses the Sethares (1993) Plomp-Levelt parameterization with loudness weight
/// `min(a1, a2)` and `exp_m1` difference for numerical accuracy near unison.
#[inline]
fn pair_dissonance(f1: f64, a1: f64, f2: f64, a2: f64) -> f64 {
    let (f_min, f_max) = if f1 <= f2 { (f1, f2) } else { (f2, f1) };
    let df = f_max - f_min;
    if df <= 0.0 {
        return 0.0;
    }
    let s = SETHARES_D_STAR / (SETHARES_S1 * f_min + SETHARES_S2);
    let x = s * df;
    let roughness = (-SETHARES_B1 * x).exp_m1() - (-SETHARES_B2 * x).exp_m1();
    a1.min(a2) * roughness.max(0.0)
}

fn validate_and_sort_partials(freqs: &[f64], amps: &[f64], label: &str) -> Result<Vec<(f64, f64)>> {
    require(!freqs.is_empty(), format!("{label}: partial list is empty"))?;
    require(
        freqs.len() == amps.len(),
        format!("{label}: freqs and amps lengths must match"),
    )?;
    let mut partials = Vec::with_capacity(freqs.len());
    for (&f, &a) in freqs.iter().zip(amps) {
        require(
            f.is_finite() && f > 0.0,
            format!("{label}: partial frequency must be finite and > 0 Hz"),
        )?;
        require(
            a.is_finite() && a >= 0.0,
            format!("{label}: partial amplitude must be finite and >= 0"),
        )?;
        partials.push((f, a));
    }
    // Sorting guarantees bit-for-bit permutation invariance in pair summation.
    partials.sort_by(|x, y| x.0.total_cmp(&y.0).then_with(|| x.1.total_cmp(&y.1)));
    Ok(partials)
}

fn intrinsic_dissonance(sorted: &[(f64, f64)]) -> f64 {
    let mut total = 0.0;
    for i in 0..sorted.len() {
        let (f1, a1) = sorted[i];
        if a1 == 0.0 {
            continue;
        }
        for &(f2, a2) in &sorted[i + 1..] {
            if a2 == 0.0 {
                continue;
            }
            total += pair_dissonance(f1, a1, f2, a2);
        }
    }
    total
}

/// Evaluates symmetric Sethares / Plomp-Levelt sensory dissonance over an arbitrary
/// partial list `(freqs_hz, amps)`.
pub fn sethares_dissonance(freqs: &[f64], amps: &[f64]) -> Result<f64> {
    let sorted = validate_and_sort_partials(freqs, amps, "sethares_dissonance")?;
    let total = intrinsic_dissonance(&sorted);
    require(total.is_finite(), "sethares_dissonance: result is nonfinite")?;
    Ok(total)
}

/// Evaluates the full Sethares dissonance curve `D(F ∪ r*F)` over an inclusive
/// grid of `steps` frequency ratios spanning `[ratio_min, ratio_max]`.
pub fn dissonance_curve(
    freqs: &[f64],
    amps: &[f64],
    ratio_min: f64,
    ratio_max: f64,
    steps: usize,
) -> Result<Vec<(f64, f64)>> {
    let base = validate_and_sort_partials(freqs, amps, "dissonance_curve")?;
    require(
        ratio_min.is_finite()
            && ratio_max.is_finite()
            && ratio_min > 0.0
            && ratio_max > ratio_min,
        "dissonance_curve: require finite 0 < ratio_min < ratio_max",
    )?;
    require(
        (2..=100_000).contains(&steps),
        "dissonance_curve: steps must be in 2..=100000",
    )?;
    let d_base = intrinsic_dissonance(&base);
    let denom = (steps - 1) as f64;
    let span = ratio_max - ratio_min;
    let mut curve = Vec::with_capacity(steps);
    for step in 0..steps {
        let ratio = ratio_min + span * (step as f64 / denom);
        let mut d_trans = 0.0;
        let mut d_cross = 0.0;
        for i in 0..base.len() {
            let (f1, a1) = base[i];
            if a1 == 0.0 {
                continue;
            }
            let rf1 = ratio * f1;
            for j in i + 1..base.len() {
                let (f2, a2) = base[j];
                if a2 == 0.0 {
                    continue;
                }
                d_trans += pair_dissonance(rf1, a1, ratio * f2, a2);
            }
            for &(f2, a2) in &base {
                if a2 == 0.0 {
                    continue;
                }
                d_cross += pair_dissonance(f1, a1, ratio * f2, a2);
            }
        }
        let d = d_base + d_trans + d_cross;
        require(d.is_finite(), "dissonance_curve: value is nonfinite")?;
        curve.push((ratio, d));
    }
    Ok(curve)
}

/// Extracts up to `max_count` local consonance minima from a `(ratio, dissonance)` curve.
///
/// Handles flat minimum plateaus by selecting their midpoint sample and includes
/// boundary endpoints when strictly lower than their adjacent sample (so unison
/// `1.0` or octave `2.0` on `[1.0, 2.0]` are retained). Candidates are ranked by
/// lowest dissonance (tie-broken by ratio) and returned sorted by ascending ratio.
pub fn find_local_consonance_minima(curve: &[(f64, f64)], max_count: usize) -> Vec<(f64, f64)> {
    if max_count == 0 || curve.is_empty() {
        return Vec::new();
    }
    let finite: Vec<(f64, f64)> = curve
        .iter()
        .copied()
        .filter(|&(r, d)| r.is_finite() && d.is_finite())
        .collect();
    let n = finite.len();
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return finite;
    }

    let mut minima = Vec::new();
    let mut i = 0;
    while i < n {
        let mut end = i;
        while end + 1 < n && finite[end + 1].1 == finite[i].1 {
            end += 1;
        }
        let lower_than_left = i == 0 || finite[i].1 < finite[i - 1].1;
        let lower_than_right = end + 1 == n || finite[end].1 < finite[end + 1].1;
        // Skip degenerate all-equal curves; keep true interior and strict boundary minima.
        let is_strict = (i > 0 && finite[i].1 < finite[i - 1].1)
            || (end + 1 < n && finite[end].1 < finite[end + 1].1);
        if lower_than_left && lower_than_right && is_strict {
            let mid = i + (end - i) / 2;
            minima.push(finite[mid]);
        }
        i = end + 1;
    }

    minima.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.total_cmp(&b.0)));
    minima.truncate(max_count);
    minima.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    minima
}

// ---------------------------------------------------------------------------
// 2. 1D Optimal Transport / Wasserstein Spectral Portamento
// ---------------------------------------------------------------------------

struct DiscreteSpectrum {
    freqs: Vec<f64>,
    cum_prob: Vec<f64>,
    total_mass: f64,
    coalesced: Vec<(f64, f64)>,
}

fn prepare_spectrum(freqs: &[f64], amps: &[f64], label: &str) -> Result<DiscreteSpectrum> {
    let sorted = validate_and_sort_partials(freqs, amps, label)?;
    let mut coalesced: Vec<(f64, f64)> = Vec::with_capacity(sorted.len());
    for (f, a) in sorted {
        if a == 0.0 {
            continue;
        }
        if let Some(last) = coalesced.last_mut() {
            if last.0 == f {
                last.1 += a;
                continue;
            }
        }
        coalesced.push((f, a));
    }
    require(
        !coalesced.is_empty(),
        format!("{label}: total spectral mass must be > 0"),
    )?;
    let total_mass: f64 = coalesced.iter().map(|&(_, a)| a).sum();
    require(
        total_mass.is_finite() && total_mass > 0.0,
        format!("{label}: total spectral mass must be finite and > 0"),
    )?;
    let mut out_freqs = Vec::with_capacity(coalesced.len());
    let mut cum_prob = Vec::with_capacity(coalesced.len());
    let mut running = 0.0;
    for &(f, a) in &coalesced {
        running += a;
        out_freqs.push(f);
        cum_prob.push((running / total_mass).min(1.0));
    }
    if let Some(last) = cum_prob.last_mut() {
        *last = 1.0;
    }
    Ok(DiscreteSpectrum {
        freqs: out_freqs,
        cum_prob,
        total_mass,
        coalesced,
    })
}

/// Exact normalized 1D Wasserstein-1 distance (in Hz) between two discrete
/// nonnegative spectral distributions via linear-time quantile/CDF sweep.
///
/// Inspired by Henderson & Solomon (`arXiv:1906.06763`) *Audio Transport*.
/// Satisfies `W_1(A, A) == 0`, exact symmetry `W_1(A, B) == W_1(B, A)`, and the
/// triangle inequality across normalized distributions.
pub fn wasserstein_distance_1d(
    freqs_a: &[f64],
    amps_a: &[f64],
    freqs_b: &[f64],
    amps_b: &[f64],
) -> Result<f64> {
    let a = prepare_spectrum(freqs_a, amps_a, "wasserstein_distance_1d(A)")?;
    let b = prepare_spectrum(freqs_b, amps_b, "wasserstein_distance_1d(B)")?;
    let mut i = 0;
    let mut j = 0;
    let mut u = 0.0;
    let mut dist = 0.0;
    while i < a.freqs.len() && j < b.freqs.len() {
        let ca = a.cum_prob[i];
        let cb = b.cum_prob[j];
        let u_next = ca.min(cb);
        let dw = u_next - u;
        if dw > 0.0 {
            dist += dw * (a.freqs[i] - b.freqs[j]).abs();
        }
        u = u_next;
        if ca <= cb {
            i += 1;
        }
        if cb <= ca {
            j += 1;
        }
    }
    require(dist.is_finite(), "wasserstein_distance_1d: nonfinite result")?;
    Ok(dist)
}

/// Exact 1D Wasserstein-2 displacement interpolation (spectral portamento) in Hz
/// between two discrete nonnegative spectral distributions at `t ∈ [0.0, 1.0]`.
///
/// Transports probability mass along the monotone quantile coupling
/// `f(t) = (1 - t) * f_a + t * f_b` with total mass linearly interpolated as
/// `(1 - t) * mass_a + t * mass_b` (so equal-mass inputs conserve mass to
/// machine precision without bimodal crossfading).
pub fn wasserstein_morph_1d(
    freqs_a: &[f64],
    amps_a: &[f64],
    freqs_b: &[f64],
    amps_b: &[f64],
    t: f64,
) -> Result<Vec<(f64, f64)>> {
    require(
        t.is_finite() && (0.0..=1.0).contains(&t),
        "wasserstein_morph_1d: t must be finite and in 0.0..=1.0",
    )?;
    let a = prepare_spectrum(freqs_a, amps_a, "wasserstein_morph_1d(A)")?;
    let b = prepare_spectrum(freqs_b, amps_b, "wasserstein_morph_1d(B)")?;
    if t == 0.0 {
        return Ok(a.coalesced);
    }
    if t == 1.0 {
        return Ok(b.coalesced);
    }
    let one_minus_t = 1.0 - t;
    let total_mass = one_minus_t * a.total_mass + t * b.total_mass;
    require(
        total_mass.is_finite() && total_mass > 0.0,
        "wasserstein_morph_1d: interpolated mass is nonfinite",
    )?;

    let mut out: Vec<(f64, f64)> = Vec::with_capacity(a.freqs.len() + b.freqs.len());
    let mut i = 0;
    let mut j = 0;
    let mut u = 0.0;
    while i < a.freqs.len() && j < b.freqs.len() {
        let ca = a.cum_prob[i];
        let cb = b.cum_prob[j];
        let u_next = ca.min(cb);
        let dw = u_next - u;
        if dw > 0.0 {
            let f = one_minus_t * a.freqs[i] + t * b.freqs[j];
            let m = dw * total_mass;
            require(
                f.is_finite() && f > 0.0 && m.is_finite() && m >= 0.0,
                "wasserstein_morph_1d: transported bin is nonfinite",
            )?;
            if let Some(last) = out.last_mut() {
                if (f - last.0).abs() <= 1e-12 * f.max(last.0).max(1.0) {
                    let combined = last.1 + m;
                    if combined > 0.0 {
                        last.0 = (last.0 * last.1 + f * m) / combined;
                        last.1 = combined;
                    }
                } else {
                    out.push((f, m));
                }
            } else {
                out.push((f, m));
            }
        }
        u = u_next;
        if ca <= cb {
            i += 1;
        }
        if cb <= ca {
            j += 1;
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// 3. Sabra Helical Shell Model (Lvov, Podivilov & Procaccia 1998)
// ---------------------------------------------------------------------------

/// Fixed shell count for [`SabraCascade`] modulation and excitation envelopes.
pub const SABRA_SHELLS: usize = 16;

/// Phase-conjugate Sabra shell model of turbulence (`arXiv:chao-dyn/9804036`).
///
/// With `a = 1.0`, `b = -(1 - 1/lambda)`, `c = -1/lambda` (giving
/// `a = 1.0, b = -0.5, c = -0.5` at `lambda = 2.0`), the inviscid nonlinear core
/// conserves both energy `0.5 * sum |u_n|^2` and helicity
/// `0.5 * sum (-1)^n * k_n * |u_n|^2` identically while eliminating the spurious
/// period-3 shell oscillations of GOY models.
#[derive(Clone, Debug)]
pub struct SabraCascade {
    pub shells: [Complex64; SABRA_SHELLS],
    pub k: [f64; SABRA_SHELLS],
    pub k0: f64,
    pub lambda: f64,
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub viscosity: f64,
    pub forcing: [Complex64; 2],
    pub energy_cap: f64,
}

impl SabraCascade {
    pub fn new(k0: f64, lambda: f64, viscosity: f64) -> Result<Self> {
        require(
            k0.is_finite() && (1e-4..=1e3).contains(&k0),
            "SabraCascade: k0 must be finite and in 1e-4..=1e3",
        )?;
        require(
            lambda.is_finite() && (1.2..=4.0).contains(&lambda),
            "SabraCascade: lambda must be finite and in 1.2..=4.0",
        )?;
        require(
            viscosity.is_finite() && (0.0..=1.0).contains(&viscosity),
            "SabraCascade: viscosity must be finite and in 0.0..=1.0",
        )?;
        let k = std::array::from_fn(|n| k0 * lambda.powi(n as i32));
        let inv_lambda = 1.0 / lambda;
        Ok(Self {
            shells: [Complex64::new(0.0, 0.0); SABRA_SHELLS],
            k,
            k0,
            lambda,
            a: 1.0,
            b: -(1.0 - inv_lambda),
            c: -inv_lambda,
            viscosity,
            forcing: [Complex64::new(0.0, 0.0); 2],
            energy_cap: 100.0,
        })
    }

    pub fn set_shells(&mut self, values: &[Complex64; SABRA_SHELLS]) -> Result<()> {
        require(
            values
                .iter()
                .all(|z| z.re.is_finite() && z.im.is_finite() && z.norm() <= 1e4),
            "SabraCascade: shell initialization must be finite and bounded",
        )?;
        self.shells = *values;
        Ok(())
    }

    pub fn set_forcing(&mut self, forcing: [Complex64; 2]) -> Result<()> {
        require(
            forcing
                .iter()
                .all(|z| z.re.is_finite() && z.im.is_finite() && z.norm() <= 1e3),
            "SabraCascade: forcing must be finite and bounded",
        )?;
        self.forcing = forcing;
        Ok(())
    }

    /// Inviscid kinetic energy `E = 0.5 * sum |u_n|^2`.
    pub fn inviscid_energy(&self) -> f64 {
        0.5 * self.shells.iter().map(Complex64::norm_sqr).sum::<f64>()
    }

    /// Inviscid 3D-like helicity `H = 0.5 * sum (-1)^n * k_n * |u_n|^2`.
    pub fn inviscid_helicity(&self) -> f64 {
        0.5 * self
            .shells
            .iter()
            .zip(&self.k)
            .enumerate()
            .map(|(n, (u, &kn))| {
                let sign = if n % 2 == 0 { 1.0 } else { -1.0 };
                sign * kn * u.norm_sqr()
            })
            .sum::<f64>()
    }

    /// Fraction of total energy carried in shells `2..SABRA_SHELLS`.
    pub fn high_shell_share(&self) -> f64 {
        let total = self.inviscid_energy();
        if total <= 1e-30 {
            return 0.0;
        }
        let high = 0.5 * self.shells[2..].iter().map(Complex64::norm_sqr).sum::<f64>();
        high / total
    }

    /// Pure inviscid nonlinear Sabra RHS.
    pub fn rhs(&self, u: &[Complex64; SABRA_SHELLS]) -> [Complex64; SABRA_SHELLS] {
        let i_unit = Complex64::new(0.0, 1.0);
        let mut du = [Complex64::new(0.0, 0.0); SABRA_SHELLS];
        for n in 0..SABRA_SHELLS {
            let mut sum = Complex64::new(0.0, 0.0);
            if n + 2 < SABRA_SHELLS {
                sum += self.a * self.k[n + 1] * u[n + 2] * u[n + 1].conj();
            }
            if n >= 1 && n + 1 < SABRA_SHELLS {
                sum += self.b * self.k[n] * u[n + 1] * u[n - 1].conj();
            }
            if n >= 2 {
                sum += -self.c * self.k[n - 1] * u[n - 1] * u[n - 2];
            }
            du[n] = i_unit * sum;
        }
        du
    }

    fn apply_linear_half_step(&mut self, half_dt: f64) {
        if self.viscosity > 0.0 {
            for (u, &kn) in self.shells.iter_mut().zip(&self.k) {
                let damp = (-self.viscosity * kn * kn * half_dt).exp();
                *u *= damp;
            }
        }
        if self.forcing[0] != Complex64::new(0.0, 0.0) {
            self.shells[0] += self.forcing[0] * half_dt;
        }
        if self.forcing[1] != Complex64::new(0.0, 0.0) {
            self.shells[1] += self.forcing[1] * half_dt;
        }
    }

    fn max_triad_rate(&self) -> f64 {
        let scale = self.a.abs() + self.b.abs() + self.c.abs();
        let mut peak = 0.0f64;
        for n in 0..SABRA_SHELLS - 2 {
            let m = self.shells[n]
                .norm()
                .max(self.shells[n + 1].norm())
                .max(self.shells[n + 2].norm());
            peak = peak.max(scale * self.k[n + 1] * m);
        }
        peak
    }

    /// Advances the cascade by `dt` seconds.
    ///
    /// When `viscosity == 0.0` and `forcing == 0`, performs pure classical RK4
    /// (with CFL-adaptive substepping only if high-shell triad rates require it)
    /// and applies zero artificial clamping so inviscid invariants hold cleanly.
    /// When viscous/forced, uses unconditionally stable Strang splitting for the
    /// linear decay/drive around the RK4 nonlinear core.
    pub fn step_rk4(&mut self, dt: f64) -> Result<()> {
        require(
            dt.is_finite() && dt > 0.0 && dt <= 0.1,
            "SabraCascade::step_rk4: dt must be finite and in (0.0, 0.1]",
        )?;
        let has_linear = self.viscosity > 0.0
            || self.forcing[0] != Complex64::new(0.0, 0.0)
            || self.forcing[1] != Complex64::new(0.0, 0.0);
        if has_linear {
            self.apply_linear_half_step(0.5 * dt);
        }

        let rate = self.max_triad_rate();
        let substeps = ((dt * rate * 8.0).ceil() as usize).clamp(1, 256);
        let h = dt / substeps as f64;
        let half = 0.5 * h;
        let sixth = h / 6.0;
        let mut tmp = [Complex64::new(0.0, 0.0); SABRA_SHELLS];
        for _ in 0..substeps {
            let k1 = self.rhs(&self.shells);
            for i in 0..SABRA_SHELLS {
                tmp[i] = self.shells[i] + k1[i] * half;
            }
            let k2 = self.rhs(&tmp);
            for i in 0..SABRA_SHELLS {
                tmp[i] = self.shells[i] + k2[i] * half;
            }
            let k3 = self.rhs(&tmp);
            for i in 0..SABRA_SHELLS {
                tmp[i] = self.shells[i] + k3[i] * h;
            }
            let k4 = self.rhs(&tmp);
            for i in 0..SABRA_SHELLS {
                self.shells[i] += (k1[i] + k2[i] * 2.0 + k3[i] * 2.0 + k4[i]) * sixth;
            }
        }

        if has_linear {
            self.apply_linear_half_step(0.5 * dt);
            let e = self.inviscid_energy();
            if e > self.energy_cap {
                let scale = (self.energy_cap / e).sqrt();
                for u in &mut self.shells {
                    *u *= scale;
                }
            }
        }

        require(
            self.shells.iter().all(|z| z.re.is_finite() && z.im.is_finite()),
            "SabraCascade::step_rk4: state became nonfinite",
        )?;
        Ok(())
    }

    /// Returns L2-normalized shell amplitudes in `[0.0, 1.0]` (`sum a_n^2 == 1`
    /// when nonzero, zeros when silent) for smooth turbulent modulation envelopes.
    pub fn normalized_amplitudes(&self) -> [f64; SABRA_SHELLS] {
        let norm = self
            .shells
            .iter()
            .map(Complex64::norm_sqr)
            .sum::<f64>()
            .sqrt();
        if norm <= 1e-30 {
            return [0.0; SABRA_SHELLS];
        }
        std::array::from_fn(|n| self.shells[n].norm() / norm)
    }
}

// ---------------------------------------------------------------------------
// 4. Kuramoto Coupled-Oscillator Groove & Rubato Entrainment
// ---------------------------------------------------------------------------

/// Coupled-oscillator musical ensemble with optional periodic external forcing.
///
/// Follows the mean-field reduction of
/// `dtheta_i/dt = omega_i + (K/N) sum_j sin(theta_j - theta_i) + F sin(theta_ext - theta_i)`
/// (`arXiv:1103.4966` inspired), which is algebraically identical to the all-to-all
/// sum in `O(N)` time per RK4 stage.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KuramotoEnsemble {
    pub phase: Vec<f64>,
    pub omega: Vec<f64>,
    pub coupling: f64,
}

impl KuramotoEnsemble {
    pub fn new(phases: Vec<f64>, omegas: Vec<f64>, coupling: f64) -> Result<Self> {
        require(!phases.is_empty(), "KuramotoEnsemble: empty ensemble")?;
        require(
            phases.len() <= 4096,
            "KuramotoEnsemble: ensemble size must be <= 4096",
        )?;
        require(
            phases.len() == omegas.len(),
            "KuramotoEnsemble: phase and omega lengths must match",
        )?;
        require(
            phases.iter().all(|x| x.is_finite()) && omegas.iter().all(|x| x.is_finite()),
            "KuramotoEnsemble: phases and omegas must be finite",
        )?;
        require(
            coupling.is_finite() && (0.0..=1e4).contains(&coupling),
            "KuramotoEnsemble: coupling must be finite and in 0.0..=1e4",
        )?;
        let phase = phases.into_iter().map(|p| p.rem_euclid(TAU)).collect();
        Ok(Self {
            phase,
            omega: omegas,
            coupling,
        })
    }

    /// Deterministically initializes `count` agents via `crate::rng::Rng` with
    /// phases uniform in `[0, 2*pi)` and frequencies in `mean_omega ± spread_omega`.
    pub fn seeded(
        count: usize,
        mean_omega: f64,
        spread_omega: f64,
        coupling: f64,
        seed: u64,
    ) -> Result<Self> {
        require(
            (2..=4096).contains(&count),
            "KuramotoEnsemble::seeded: count must be in 2..=4096",
        )?;
        require(
            mean_omega.is_finite() && mean_omega > 0.0,
            "KuramotoEnsemble::seeded: mean_omega must be finite and > 0",
        )?;
        require(
            spread_omega.is_finite()
                && spread_omega >= 0.0
                && spread_omega <= mean_omega * 10.0,
            "KuramotoEnsemble::seeded: invalid spread_omega",
        )?;
        let mut rng = Rng::new(seed);
        let phases = (0..count).map(|_| f64::from(rng.unit()) * TAU).collect();
        let omegas = (0..count)
            .map(|_| mean_omega + f64::from(rng.signed()) * spread_omega)
            .collect();
        Self::new(phases, omegas, coupling)
    }

    pub fn set_coupling(&mut self, coupling: f64) -> Result<()> {
        require(
            coupling.is_finite() && (0.0..=1e4).contains(&coupling),
            "KuramotoEnsemble::set_coupling: coupling must be finite and in 0.0..=1e4",
        )?;
        self.coupling = coupling;
        Ok(())
    }

    fn order_from(phases: &[f64]) -> (f64, f64) {
        let mut sum_s = 0.0;
        let mut sum_c = 0.0;
        for &theta in phases {
            let (s, c) = theta.sin_cos();
            sum_s += s;
            sum_c += c;
        }
        let inv_n = 1.0 / phases.len() as f64;
        let mean_s = sum_s * inv_n;
        let mean_c = sum_c * inv_n;
        (mean_s.hypot(mean_c).clamp(0.0, 1.0), mean_s.atan2(mean_c))
    }

    /// Returns Kuramoto order parameter `(r, psi)` where `r ∈ [0, 1]` is phase
    /// coherence and `psi ∈ (-pi, pi]` is mean phase.
    pub fn order_parameter(&self) -> (f64, f64) {
        Self::order_from(&self.phase)
    }

    fn rhs_into(&self, phases: &[f64], ext_phase: f64, ext_drive: f64, out: &mut [f64]) {
        let (r, psi) = Self::order_from(phases);
        let kr = self.coupling * r;
        for i in 0..phases.len() {
            let theta = phases[i];
            let sync = if kr == 0.0 {
                0.0
            } else {
                kr * (psi - theta).sin()
            };
            let drive = if ext_drive == 0.0 {
                0.0
            } else {
                ext_drive * (ext_phase - theta).sin()
            };
            out[i] = self.omega[i] + sync + drive;
        }
    }

    /// Advances all agents by `dt` seconds with classical RK4, holding
    /// `ext_phase` constant over the step.
    pub fn step_rk4(&mut self, dt: f64, ext_phase: f64, ext_drive: f64) -> Result<()> {
        require(
            dt.is_finite() && dt > 0.0 && dt <= 0.5,
            "KuramotoEnsemble::step_rk4: dt must be finite and in (0.0, 0.5]",
        )?;
        require(
            ext_phase.is_finite(),
            "KuramotoEnsemble::step_rk4: ext_phase must be finite",
        )?;
        require(
            ext_drive.is_finite() && (0.0..=1e4).contains(&ext_drive),
            "KuramotoEnsemble::step_rk4: ext_drive must be finite and in 0.0..=1e4",
        )?;

        let n = self.phase.len();
        let max_omega = self.omega.iter().fold(0.0f64, |acc, &w| acc.max(w.abs()));
        let substeps = ((dt * (max_omega + self.coupling + ext_drive) * 2.0).ceil() as usize)
            .clamp(1, 64);
        let h = dt / substeps as f64;
        let half = 0.5 * h;
        let sixth = h / 6.0;
        let mut k1 = vec![0.0; n];
        let mut k2 = vec![0.0; n];
        let mut k3 = vec![0.0; n];
        let mut k4 = vec![0.0; n];
        let mut tmp = vec![0.0; n];
        for _ in 0..substeps {
            self.rhs_into(&self.phase, ext_phase, ext_drive, &mut k1);
            for i in 0..n {
                tmp[i] = self.phase[i] + k1[i] * half;
            }
            self.rhs_into(&tmp, ext_phase, ext_drive, &mut k2);
            for i in 0..n {
                tmp[i] = self.phase[i] + k2[i] * half;
            }
            self.rhs_into(&tmp, ext_phase, ext_drive, &mut k3);
            for i in 0..n {
                tmp[i] = self.phase[i] + k3[i] * h;
            }
            self.rhs_into(&tmp, ext_phase, ext_drive, &mut k4);
            for i in 0..n {
                self.phase[i] =
                    (self.phase[i] + (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]) * sixth)
                        .rem_euclid(TAU);
            }
        }
        require(
            self.phase.iter().all(|x| x.is_finite()),
            "KuramotoEnsemble::step_rk4: phase became nonfinite",
        )?;
        Ok(())
    }

    /// Signed micro-timing offsets in seconds relative to the ensemble mean phase `psi`,
    /// converted using the mean natural angular frequency `mean(omega)`.
    /// Positive means ahead of the groove center; negative means behind.
    pub fn micro_timing_offsets_s(&self) -> Vec<f64> {
        let n = self.phase.len();
        let mean_omega = self.omega.iter().sum::<f64>() / n as f64;
        if mean_omega.abs() <= 1e-12 {
            return vec![0.0; n];
        }
        let (_, psi) = self.order_parameter();
        self.phase
            .iter()
            .map(|&theta| {
                let dtheta = (theta - psi + PI).rem_euclid(TAU) - PI;
                dtheta / mean_omega
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn harmonic_spectrum(f0: f64, count: usize) -> (Vec<f64>, Vec<f64>) {
        let freqs = (1..=count).map(|k| f0 * k as f64).collect();
        let amps = (1..=count).map(|k| 1.0 / k as f64).collect();
        (freqs, amps)
    }

    fn stretched_spectrum(f0: f64, stretch: f64, count: usize) -> (Vec<f64>, Vec<f64>) {
        let freqs = (0..count).map(|k| f0 * stretch.powi(k as i32)).collect();
        let amps = (0..count).map(|k| 0.85_f64.powi(k as i32)).collect();
        (freqs, amps)
    }

    fn curve_at(curve: &[(f64, f64)], target: f64) -> f64 {
        curve
            .iter()
            .min_by(|a, b| (a.0 - target).abs().total_cmp(&(b.0 - target).abs()))
            .unwrap()
            .1
    }

    fn total_mass(spec: &[(f64, f64)]) -> f64 {
        spec.iter().map(|&(_, a)| a).sum()
    }

    fn wrapped_diff(a: f64, b: f64) -> f64 {
        (a - b + PI).rem_euclid(TAU) - PI
    }

    #[test]
    fn sethares_symmetry_and_harmonic_minima() {
        let (f, a) = harmonic_spectrum(261.63, 8);
        let d_fwd = sethares_dissonance(&f, &a).unwrap();
        let mut f_rev = f.clone();
        let mut a_rev = a.clone();
        f_rev.reverse();
        a_rev.reverse();
        let d_rev = sethares_dissonance(&f_rev, &a_rev).unwrap();
        assert_eq!(d_fwd, d_rev);
        assert!(d_fwd > 0.0);

        // Single partial has zero roughness.
        assert_eq!(sethares_dissonance(&[440.0], &[1.0]).unwrap(), 0.0);

        let curve = dissonance_curve(&f, &a, 1.0, 2.0, 1001).unwrap();
        let d_unison = curve_at(&curve, 1.0);
        let d_minor_second = curve_at(&curve, 1.06);
        let d_fifth = curve_at(&curve, 1.5);
        let d_octave = curve_at(&curve, 2.0);
        assert!(d_unison < d_minor_second);
        assert!(d_fifth < d_minor_second);
        assert!(d_octave < d_minor_second);
        assert!(d_octave < d_fifth);

        let minima = find_local_consonance_minima(&curve, 8);
        assert!(
            minima.iter().any(|&(r, _)| (r - 1.5).abs() < 0.02),
            "expected fifth minimum near 1.5, got {minima:?}"
        );
        assert!(
            minima.iter().any(|&(r, _)| (r - 2.0).abs() < 0.02),
            "expected octave minimum near 2.0, got {minima:?}"
        );
    }

    #[test]
    fn sethares_stretched_spectrum_shifts_octave_to_pseudo_octave() {
        let (f, a) = stretched_spectrum(220.0, 2.4, 6);
        let curve = dissonance_curve(&f, &a, 1.0, 3.0, 2001).unwrap();
        let d_at_2_0 = curve_at(&curve, 2.0);
        let d_at_2_4 = curve_at(&curve, 2.4);
        assert!(
            d_at_2_4 < d_at_2_0,
            "expected stretched 2.4^n pseudo-octave to beat 2.0: d(2.4)={d_at_2_4}, d(2.0)={d_at_2_0}"
        );
        let minima = find_local_consonance_minima(&curve, 6);
        let nearest = minima
            .iter()
            .filter(|&&(r, _)| r > 1.2)
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .unwrap();
        assert!(
            (nearest.0 - 2.4).abs() < 0.02,
            "expected deepest non-unison minimum near 2.4, got {nearest:?} from {minima:?}"
        );
    }

    #[test]
    fn sethares_minima_handles_plateaus_and_edges() {
        assert!(find_local_consonance_minima(&[], 4).is_empty());
        assert!(find_local_consonance_minima(&[(1.0, 0.2), (1.5, 0.1)], 0).is_empty());
        assert!(find_local_consonance_minima(&[(1.0, 0.5), (1.5, 0.5), (2.0, 0.5)], 4).is_empty());
        let plateau = vec![(1.0, 1.0), (1.2, 0.2), (1.4, 0.2), (1.6, 0.2), (1.8, 1.0)];
        let mins = find_local_consonance_minima(&plateau, 3);
        assert_eq!(mins, vec![(1.4, 0.2)]);
    }

    #[test]
    fn wasserstein_transport_midpoint_mass_and_metric_axioms() {
        // Single tone glides unimodally to exact midpoint frequency (not bimodal crossfade).
        let mid = wasserstein_morph_1d(&[200.0], &[1.0], &[400.0], &[1.0], 0.5).unwrap();
        assert_eq!(mid.len(), 1);
        assert!((mid[0].0 - 300.0).abs() < 1e-12);
        assert!((mid[0].1 - 1.0).abs() < 1e-12);

        // Multi-partial distributions: endpoints, mass conservation, W1 axioms.
        let fa = [110.0, 220.0, 330.0, 660.0];
        let aa = [0.4, 0.3, 0.2, 0.1];
        let fb = [150.0, 300.0, 480.0];
        let ab = [0.5, 0.25, 0.25];
        let fc = [130.0, 260.0, 520.0, 1040.0];
        let ac = [0.2, 0.4, 0.3, 0.1];

        let m0 = wasserstein_morph_1d(&fa, &aa, &fb, &ab, 0.0).unwrap();
        let m1 = wasserstein_morph_1d(&fa, &aa, &fb, &ab, 1.0).unwrap();
        assert_eq!(m0.len(), fa.len());
        assert_eq!(m1.len(), fb.len());
        for (&(f, a), (&ef, &ea)) in m0.iter().zip(fa.iter().zip(&aa)) {
            assert!((f - ef).abs() < 1e-12 && (a - ea).abs() < 1e-12);
        }
        for (&(f, a), (&ef, &ea)) in m1.iter().zip(fb.iter().zip(&ab)) {
            assert!((f - ef).abs() < 1e-12 && (a - ea).abs() < 1e-12);
        }

        for &t in &[0.1, 0.25, 0.5, 0.73, 0.9] {
            let morphed = wasserstein_morph_1d(&fa, &aa, &fb, &ab, t).unwrap();
            assert!((total_mass(&morphed) - 1.0).abs() < 1e-12);
            assert!(morphed
                .iter()
                .all(|&(f, a)| f.is_finite() && f > 0.0 && a.is_finite() && a >= 0.0));
        }

        // Exact W1 metric axioms: identity, symmetry, triangle inequality.
        let w_aa = wasserstein_distance_1d(&fa, &aa, &fa, &aa).unwrap();
        let w_ab = wasserstein_distance_1d(&fa, &aa, &fb, &ab).unwrap();
        let w_ba = wasserstein_distance_1d(&fb, &ab, &fa, &aa).unwrap();
        let w_bc = wasserstein_distance_1d(&fb, &ab, &fc, &ac).unwrap();
        let w_ac = wasserstein_distance_1d(&fa, &aa, &fc, &ac).unwrap();
        assert_eq!(w_aa, 0.0);
        assert!(w_ab > 0.0);
        assert!((w_ab - w_ba).abs() < 1e-12);
        assert!(
            w_ac <= w_ab + w_bc + 1e-12,
            "triangle inequality failed: {w_ac} > {w_ab} + {w_bc}"
        );

        // Displacement geodesic linearity: W1(A, morph(t)) == t * W1(A, B).
        let mt = wasserstein_morph_1d(&fa, &aa, &fb, &ab, 0.35).unwrap();
        let mf: Vec<f64> = mt.iter().map(|&(f, _)| f).collect();
        let ma: Vec<f64> = mt.iter().map(|&(_, a)| a).collect();
        let w_at = wasserstein_distance_1d(&fa, &aa, &mf, &ma).unwrap();
        assert!((w_at - 0.35 * w_ab).abs() < 1e-11);
    }

    #[test]
    fn sabra_inviscid_conservation_transfer_and_forced_stability() {
        let mut s = SabraCascade::new(1.0, 2.0, 0.0).unwrap();
        assert_eq!(s.a, 1.0);
        assert_eq!(s.b, -0.5);
        assert_eq!(s.c, -0.5);

        let mut init = [Complex64::new(0.0, 0.0); SABRA_SHELLS];
        init[0] = Complex64::new(0.45, 0.12);
        init[1] = Complex64::new(0.25, -0.18);
        init[2] = Complex64::new(0.11, 0.07);
        s.set_shells(&init).unwrap();

        let e0 = s.inviscid_energy();
        let h0 = s.inviscid_helicity();
        assert!(e0 > 0.0);
        assert!(h0.abs() > 0.0);
        let mut max_e_rel = 0.0f64;
        let mut max_h_rel = 0.0f64;
        for _ in 0..500 {
            s.step_rk4(1e-3).unwrap();
            max_e_rel = max_e_rel.max((s.inviscid_energy() - e0).abs() / e0);
            max_h_rel = max_h_rel.max((s.inviscid_helicity() - h0).abs() / h0.abs());
        }
        assert!(
            max_e_rel < 1e-11,
            "inviscid energy drift too large: {max_e_rel:e}"
        );
        assert!(
            max_h_rel < 1e-10,
            "inviscid helicity drift too large: {max_h_rel:e}"
        );

        // High-shell cascade transfer vs linear uncoupled control (0% transfer).
        let mut linear = SabraCascade::new(1.0, 2.0, 0.0).unwrap();
        linear.a = 0.0;
        linear.b = 0.0;
        linear.c = 0.0;
        let mut low = [Complex64::new(0.0, 0.0); SABRA_SHELLS];
        low[0] = Complex64::new(0.6, 0.1);
        low[1] = Complex64::new(0.3, -0.2);
        let mut coupled = SabraCascade::new(1.0, 2.0, 0.0).unwrap();
        coupled.set_shells(&low).unwrap();
        linear.set_shells(&low).unwrap();
        for _ in 0..1000 {
            coupled.step_rk4(1e-3).unwrap();
            linear.step_rk4(1e-3).unwrap();
        }
        assert_eq!(linear.high_shell_share(), 0.0);
        assert!(
            coupled.high_shell_share() > 1e-3,
            "expected nonzero cascade into shells >= 2, got {}",
            coupled.high_shell_share()
        );

        // Forced-dissipative run stays strictly finite and bounded with normalized envelope.
        let mut forced = SabraCascade::new(1.0, 2.0, 1e-7).unwrap();
        forced
            .set_forcing([Complex64::new(0.5, 0.1), Complex64::new(-0.2, 0.3)])
            .unwrap();
        for _ in 0..1000 {
            forced.step_rk4(1e-3).unwrap();
        }
        assert!(forced.inviscid_energy().is_finite());
        assert!(forced.inviscid_energy() > 0.0);
        assert!(forced.inviscid_energy() <= forced.energy_cap + 1e-12);
        let env = forced.normalized_amplitudes();
        let l2: f64 = env.iter().map(|x| x * x).sum();
        assert!((l2 - 1.0).abs() < 1e-12);
        assert!(env.iter().all(|&x| (0.0..=1.0).contains(&x)));
    }

    #[test]
    fn kuramoto_desync_sync_and_external_entrainment() {
        let base_omega = TAU * 2.0; // 120 BPM beat rate
        let mut free = KuramotoEnsemble::seeded(16, base_omega, 1.5, 0.0, 42).unwrap();
        let mut coupled = KuramotoEnsemble::seeded(16, base_omega, 1.5, 8.0, 42).unwrap();
        for _ in 0..400 {
            free.step_rk4(0.01, 0.0, 0.0).unwrap();
            coupled.step_rk4(0.01, 0.0, 0.0).unwrap();
        }
        let (r_free, _) = free.order_parameter();
        let (r_sync, _) = coupled.order_parameter();
        assert!(
            r_free < 0.65,
            "expected uncoupled detuned ensemble to stay incoherent, got r={r_free}"
        );
        assert!(
            r_sync > 0.95,
            "expected strongly coupled ensemble to synchronize, got r={r_sync}"
        );
        let offsets = coupled.micro_timing_offsets_s();
        assert_eq!(offsets.len(), 16);
        assert!(
            offsets.iter().all(|x| x.abs() < 0.03),
            "expected tight synchronized micro-timing offsets, got {offsets:?}"
        );

        // Periodic external forcing entrains mean phase to the driving oscillator.
        let mut driven = KuramotoEnsemble::seeded(12, base_omega, 0.6, 4.0, 7).unwrap();
        let ext_omega = base_omega * 1.05;
        let dt = 0.01;
        let mut ext_phase = 0.9;
        for _ in 0..600 {
            driven.step_rk4(dt, ext_phase, 6.0).unwrap();
            ext_phase = (ext_phase + ext_omega * dt).rem_euclid(TAU);
        }
        let (r_drv, psi_drv) = driven.order_parameter();
        let err = wrapped_diff(psi_drv, ext_phase).abs();
        assert!(
            r_drv > 0.95 && err < 0.25,
            "expected external entrainment, got r={r_drv}, phase_err={err}"
        );

        // Determinism and exact sign convention of micro_timing_offsets_s.
        let exact = KuramotoEnsemble::new(vec![0.0, 0.5], vec![base_omega, base_omega], 0.0).unwrap();
        let exact_off = exact.micro_timing_offsets_s();
        assert!((exact_off[0] + 0.25 / base_omega).abs() < 1e-12);
        assert!((exact_off[1] - 0.25 / base_omega).abs() < 1e-12);
    }

    #[test]
    fn strict_input_validation_rejects_bad_inputs() {
        // Sethares
        assert!(sethares_dissonance(&[], &[]).is_err());
        assert!(sethares_dissonance(&[440.0], &[1.0, 0.5]).is_err());
        assert!(sethares_dissonance(&[f64::NAN], &[1.0]).is_err());
        assert!(sethares_dissonance(&[0.0], &[1.0]).is_err());
        assert!(sethares_dissonance(&[-440.0], &[1.0]).is_err());
        assert!(sethares_dissonance(&[440.0], &[-0.1]).is_err());
        assert!(sethares_dissonance(&[440.0], &[f64::INFINITY]).is_err());
        assert!(dissonance_curve(&[440.0], &[1.0], 2.0, 1.0, 100).is_err());
        assert!(dissonance_curve(&[440.0], &[1.0], 0.0, 2.0, 100).is_err());
        assert!(dissonance_curve(&[440.0], &[1.0], 1.0, 2.0, 1).is_err());

        // Wasserstein
        assert!(wasserstein_distance_1d(&[], &[], &[440.0], &[1.0]).is_err());
        assert!(wasserstein_distance_1d(&[440.0], &[0.0], &[440.0], &[1.0]).is_err());
        assert!(wasserstein_distance_1d(&[440.0], &[-1.0], &[440.0], &[1.0]).is_err());
        assert!(wasserstein_distance_1d(&[f64::NAN], &[1.0], &[440.0], &[1.0]).is_err());
        assert!(wasserstein_morph_1d(&[200.0], &[1.0], &[400.0], &[1.0], -0.01).is_err());
        assert!(wasserstein_morph_1d(&[200.0], &[1.0], &[400.0], &[1.0], 1.01).is_err());
        assert!(wasserstein_morph_1d(&[200.0], &[1.0], &[400.0], &[1.0], f64::NAN).is_err());

        // Sabra
        assert!(SabraCascade::new(0.0, 2.0, 0.0).is_err());
        assert!(SabraCascade::new(1.0, 1.0, 0.0).is_err());
        assert!(SabraCascade::new(1.0, 2.0, -1e-6).is_err());
        assert!(SabraCascade::new(f64::NAN, 2.0, 0.0).is_err());
        let mut s = SabraCascade::new(1.0, 2.0, 0.0).unwrap();
        assert!(s.step_rk4(0.0).is_err());
        assert!(s.step_rk4(-0.001).is_err());
        assert!(s.step_rk4(f64::NAN).is_err());
        let mut bad = [Complex64::new(0.0, 0.0); SABRA_SHELLS];
        bad[0] = Complex64::new(f64::NAN, 0.0);
        assert!(s.set_shells(&bad).is_err());
        assert!(s.set_forcing([Complex64::new(f64::INFINITY, 0.0), Complex64::new(0.0, 0.0)]).is_err());

        // Kuramoto
        assert!(KuramotoEnsemble::new(vec![], vec![], 1.0).is_err());
        assert!(KuramotoEnsemble::new(vec![0.0], vec![1.0, 2.0], 1.0).is_err());
        assert!(KuramotoEnsemble::new(vec![f64::NAN], vec![1.0], 1.0).is_err());
        assert!(KuramotoEnsemble::new(vec![0.0], vec![1.0], -0.5).is_err());
        assert!(KuramotoEnsemble::seeded(1, 1.0, 0.1, 1.0, 0).is_err());
        let mut k = KuramotoEnsemble::seeded(4, TAU, 0.2, 1.0, 0).unwrap();
        assert!(k.step_rk4(0.0, 0.0, 0.0).is_err());
        assert!(k.step_rk4(0.01, f64::NAN, 0.0).is_err());
        assert!(k.step_rk4(0.01, 0.0, -1.0).is_err());
        assert!(k.set_coupling(-1.0).is_err());
    }
}
