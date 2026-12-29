#![forbid(unsafe_code)]
//! Extended Frontier Mathematical Synthesis kernels (Wave 2).
//!
//! All kernels are portable, zero-`unsafe`, zero-new-dependency, deterministic,
//! `f64`-precision, allocation-bounded, and independently callable without
//! audio-graph or CLI coupling:
//! 1. Hyperbolic geometry on the Poincaré unit disk (`PoincarePoint`,
//!    `mobius_add`, `poincare_distance`, `poincare_geodesic`).
//! 2. Exact Fisher–Rao information geometry on the positive probability simplex
//!    (`fisher_rao_distance`, `fisher_rao_geodesic`).
//! 3. Passive, energy-preserving nonlinear Port-Hamiltonian Duffing resonator
//!    via exact Gonzalez/AVF discrete gradient (`PortHamiltonianResonator`).
//! 4. Exact 0D Vietoris–Rips persistent homology via single-linkage Union-Find
//!    (`persistence_h0_bars`, `total_persistence_h0`) and a CFL-validated
//!    periodic 1D Gray–Scott reaction–diffusion ring (`GrayScottRing1D`).

use crate::{require, Result};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// 1. Hyperbolic Geometry on the Poincaré Unit Disk (K = -1)
// ---------------------------------------------------------------------------

/// Maximum Euclidean radius permitted inside the open Poincaré unit disk
/// so `1 - |z|^2` remains strictly positive and well-conditioned in `f64`.
pub const POINCARE_MAX_NORM: f64 = 1.0 - 1e-9;

/// A validated point inside the open Poincaré unit disk `{z in R^2 : |z| < 1}`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoincarePoint {
    x: f64,
    y: f64,
}

impl PoincarePoint {
    /// Constructs a point strictly inside the Poincaré disk (`|z| <= POINCARE_MAX_NORM`).
    pub fn new(x: f64, y: f64) -> Result<Self> {
        require(
            x.is_finite() && y.is_finite(),
            "PoincarePoint::new: coordinates must be finite",
        )?;
        let r = x.hypot(y);
        require(
            r.is_finite() && r <= POINCARE_MAX_NORM,
            "PoincarePoint::new: point must lie strictly inside unit disk (|z| <= POINCARE_MAX_NORM)",
        )?;
        Ok(Self { x, y })
    }

    /// Constructs a finite point clamped radially into `|z| <= POINCARE_MAX_NORM`.
    pub fn clamped(x: f64, y: f64) -> Result<Self> {
        require(
            x.is_finite() && y.is_finite(),
            "PoincarePoint::clamped: coordinates must be finite",
        )?;
        let r = x.hypot(y);
        require(r.is_finite(), "PoincarePoint::clamped: norm overflowed")?;
        if r > POINCARE_MAX_NORM {
            let scale = POINCARE_MAX_NORM / r;
            Ok(Self {
                x: x * scale,
                y: y * scale,
            })
        } else {
            Ok(Self { x, y })
        }
    }

    /// Returns the hyperbolic origin `(0, 0)`.
    #[inline]
    pub const fn origin() -> Self {
        Self { x: 0.0, y: 0.0 }
    }

    #[inline]
    pub const fn x(&self) -> f64 {
        self.x
    }

    #[inline]
    pub const fn y(&self) -> f64 {
        self.y
    }

    #[inline]
    pub const fn coords(&self) -> [f64; 2] {
        [self.x, self.y]
    }

    #[inline]
    pub fn norm_sqr(&self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    #[inline]
    pub fn norm(&self) -> f64 {
        self.x.hypot(self.y)
    }

    /// Additive inverse `-z` in the Möbius gyrogroup (`(-z) ⊕ z == 0`).
    #[inline]
    pub const fn neg(&self) -> Self {
        Self {
            x: -self.x,
            y: -self.y,
        }
    }

    fn validate(&self, label: &str) -> Result<()> {
        require(
            self.x.is_finite() && self.y.is_finite(),
            format!("{label}: coordinates must be finite"),
        )?;
        let r = self.x.hypot(self.y);
        require(
            r.is_finite() && r <= POINCARE_MAX_NORM,
            format!("{label}: point must satisfy |z| <= POINCARE_MAX_NORM"),
        )?;
        Ok(())
    }
}

/// Exact Möbius gyrovector addition `u ⊕ v` on the unit Poincaré disk (`c = 1`).
///
/// Follows Ungar's gyrovector formalism and Ganea, Bécigneul, & Hofmann
/// (`arXiv:1805.09112`, Eq. 1). On the 2D unit disk, left Möbius translation
/// `z -> a ⊕ z` is identically the holomorphic disk automorphism
/// `(z + a) / (1 + conj(a) * z)` and is an exact orientation-preserving isometry
/// of the hyperbolic metric `poincare_distance`.
pub fn mobius_add(u: PoincarePoint, v: PoincarePoint) -> Result<PoincarePoint> {
    u.validate("mobius_add(u)")?;
    v.validate("mobius_add(v)")?;
    // Algebraically identical to Ungar's formula on the 2D unit disk via
    // (u + v) / (1 + conj(u) * v), written in sum-of-squares denominator form
    // c^2 + d^2 = 1 + 2<u,v> + |u|^2|v|^2 to prevent catastrophic cancellation
    // when v ≈ -u near the ideal boundary |z| -> 1.
    let a = u.x + v.x;
    let b = u.y + v.y;
    let c = 1.0 + u.x * v.x + u.y * v.y;
    let d = u.x * v.y - u.y * v.x;
    let denom = c * c + d * d;
    require(
        denom.is_finite() && denom > 1e-30,
        "mobius_add: degenerate denominator near ideal boundary",
    )?;
    let x = (a * c + b * d) / denom;
    let y = (b * c - a * d) / denom;
    PoincarePoint::clamped(x, y)
}

/// Exact hyperbolic distance on the Poincaré unit disk (`K = -1`).
///
/// Uses the algebraically equivalent, cancellation-free form
/// `d(u, v) = 2 * asinh(||u - v|| / sqrt((1 - ||u||^2) * (1 - ||v||^2)))`,
/// matching `arcosh(1 + 2 * ||u - v||^2 / ((1 - ||u||^2) * (1 - ||v||^2)))`
/// while preserving full 53-bit precision as `u -> v`.
pub fn poincare_distance(u: PoincarePoint, v: PoincarePoint) -> Result<f64> {
    u.validate("poincare_distance(u)")?;
    v.validate("poincare_distance(v)")?;
    let diff = (u.x - v.x).hypot(u.y - v.y);
    if diff == 0.0 {
        return Ok(0.0);
    }
    let ru = u.norm();
    let rv = v.norm();
    let one_minus_u2 = (1.0 - ru) * (1.0 + ru);
    let one_minus_v2 = (1.0 - rv) * (1.0 + rv);
    let denom = (one_minus_u2 * one_minus_v2).sqrt();
    require(
        denom.is_finite() && denom > 0.0,
        "poincare_distance: point too close to ideal boundary",
    )?;
    let d = 2.0 * (diff / denom).asinh();
    require(
        d.is_finite() && d >= 0.0,
        "poincare_distance: nonfinite result",
    )?;
    Ok(d)
}

/// Exact constant-speed hyperbolic geodesic `gamma_{a -> b}(t)` on the Poincaré
/// unit disk for `t in [0.0, 1.0]`.
///
/// Computed via Möbius transport `a ⊕ (t ⊗ ((-a) ⊕ b))` (`arXiv:1805.09112`),
/// guaranteeing `d(a, gamma(t)) == t * d(a, b)` and `d(gamma(t), b) == (1 - t) * d(a, b)`.
pub fn poincare_geodesic(a: PoincarePoint, b: PoincarePoint, t: f64) -> Result<PoincarePoint> {
    a.validate("poincare_geodesic(a)")?;
    b.validate("poincare_geodesic(b)")?;
    require(
        t.is_finite() && (0.0..=1.0).contains(&t),
        "poincare_geodesic: t must be finite and in 0.0..=1.0",
    )?;
    if t == 0.0 {
        return Ok(a);
    }
    if t == 1.0 {
        return Ok(b);
    }
    let delta = mobius_add(a.neg(), b)?;
    let r = delta.norm();
    if r == 0.0 {
        return Ok(a);
    }
    let scaled_r = (t * r.atanh()).tanh();
    let factor = scaled_r / r;
    let transported = PoincarePoint::clamped(delta.x * factor, delta.y * factor)?;
    mobius_add(a, transported)
}

// ---------------------------------------------------------------------------
// 2. Fisher–Rao Information Geometry on the Positive Probability Simplex
// ---------------------------------------------------------------------------

/// Maximum simplex dimension accepted by Fisher–Rao routines.
pub const MAX_SIMPLEX_DIM: usize = 100_000;

/// Maximum permitted deviation from unit sum `|sum(p) - 1.0|` for probability inputs.
pub const SIMPLEX_SUM_TOL: f64 = 1e-9;

fn validate_simplex_pair(p: &[f64], q: &[f64], label: &str) -> Result<(Vec<f64>, Vec<f64>)> {
    require(
        !p.is_empty(),
        format!("{label}: simplex distribution is empty"),
    )?;
    require(
        p.len() <= MAX_SIMPLEX_DIM,
        format!("{label}: simplex dimension exceeds {MAX_SIMPLEX_DIM}"),
    )?;
    require(
        p.len() == q.len(),
        format!("{label}: distribution dimensions must match"),
    )?;
    let mut sum_p = 0.0;
    let mut sum_q = 0.0;
    for (&pi, &qi) in p.iter().zip(q) {
        require(
            pi.is_finite() && pi > 0.0,
            format!("{label}: entries of p must be finite and strictly positive"),
        )?;
        require(
            qi.is_finite() && qi > 0.0,
            format!("{label}: entries of q must be finite and strictly positive"),
        )?;
        sum_p += pi;
        sum_q += qi;
    }
    require(
        sum_p.is_finite() && (sum_p - 1.0).abs() <= SIMPLEX_SUM_TOL,
        format!("{label}: p must sum to 1 within {SIMPLEX_SUM_TOL:e}"),
    )?;
    require(
        sum_q.is_finite() && (sum_q - 1.0).abs() <= SIMPLEX_SUM_TOL,
        format!("{label}: q must sum to 1 within {SIMPLEX_SUM_TOL:e}"),
    )?;
    let inv_p = 1.0 / sum_p;
    let inv_q = 1.0 / sum_q;
    let xi = p.iter().map(|&pi| (pi * inv_p).sqrt()).collect();
    let eta = q.iter().map(|&qi| (qi * inv_q).sqrt()).collect();
    Ok((xi, eta))
}

/// Computes the exact spherical angle `theta in [0, pi/2)` between two unit
/// positive-orthant vectors `xi, eta` using the cancellation-free chord formula
/// `theta = 2 * atan2(||xi - eta||, ||xi + eta||)`.
fn sphere_angle(xi: &[f64], eta: &[f64]) -> f64 {
    let mut diff_sq = 0.0;
    let mut sum_sq = 0.0;
    for (&a, &b) in xi.iter().zip(eta) {
        let d = a - b;
        let s = a + b;
        diff_sq += d * d;
        sum_sq += s * s;
    }
    2.0 * diff_sq.sqrt().atan2(sum_sq.sqrt())
}

/// Exact Fisher–Rao Riemannian distance on the positive probability simplex:
/// `d_FR(p, q) = 2 * acos(sum_i sqrt(p_i * q_i))`.
///
/// Evaluated via the algebraically identical, cancellation-free spherical-chord
/// expression `4 * atan2(||sqrt(p) - sqrt(q)||, ||sqrt(p) + sqrt(q)||)` so tiny
/// spectral shifts retain full `f64` precision without `acos(1 - eps)` loss.
/// See Miyamoto et al. (`arXiv:2304.14885`) and Nielsen (`arXiv:1808.08271`).
pub fn fisher_rao_distance(p: &[f64], q: &[f64]) -> Result<f64> {
    let (xi, eta) = validate_simplex_pair(p, q, "fisher_rao_distance")?;
    let dist = 2.0 * sphere_angle(&xi, &eta);
    require(
        dist.is_finite() && dist >= 0.0,
        "fisher_rao_distance: nonfinite result",
    )?;
    Ok(dist)
}

/// Exact Fisher–Rao Riemannian geodesic on the positive probability simplex at
/// `t in [0.0, 1.0]`.
///
/// Maps `p, q` isometrically onto the positive orthant of the unit sphere via
/// `xi_i = sqrt(p_i)`, applies exact great-circle interpolation (SLERP), and
/// squares back onto the simplex. Because the positive orthant is geodesically
/// convex, every output bin remains strictly positive and sums to `1.0` to
/// machine precision, with exact constant speed `d_FR(p, gamma(t)) == t * d_FR(p, q)`.
pub fn fisher_rao_geodesic(p: &[f64], q: &[f64], t: f64) -> Result<Vec<f64>> {
    require(
        t.is_finite() && (0.0..=1.0).contains(&t),
        "fisher_rao_geodesic: t must be finite and in 0.0..=1.0",
    )?;
    let (xi, eta) = validate_simplex_pair(p, q, "fisher_rao_geodesic")?;
    if t == 0.0 {
        return Ok(xi.into_iter().map(|x| x * x).collect());
    }
    if t == 1.0 {
        return Ok(eta.into_iter().map(|x| x * x).collect());
    }

    let theta = sphere_angle(&xi, &eta);
    let (w0, w1) = if theta < 1e-8 {
        (1.0 - t, t)
    } else {
        let inv_sin = 1.0 / theta.sin();
        (
            ((1.0 - t) * theta).sin() * inv_sin,
            (t * theta).sin() * inv_sin,
        )
    };

    let mut out = Vec::with_capacity(xi.len());
    let mut norm_sq = 0.0;
    for (&a, &b) in xi.iter().zip(&eta) {
        let s = w0 * a + w1 * b;
        let prob = s * s;
        norm_sq += prob;
        out.push(prob);
    }
    require(
        norm_sq.is_finite() && norm_sq > 0.0,
        "fisher_rao_geodesic: degenerate geodesic norm",
    )?;
    let inv_norm_sq = 1.0 / norm_sq;
    for prob in &mut out {
        *prob *= inv_norm_sq;
        require(
            prob.is_finite() && *prob > 0.0,
            "fisher_rao_geodesic: output lost strict positivity",
        )?;
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// 3. Passive Port-Hamiltonian Nonlinear Duffing Resonator (Discrete Gradient)
// ---------------------------------------------------------------------------

/// Per-step output and exact discrete power-balance telemetry from
/// [`PortHamiltonianResonator::step`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortHamiltonianStep {
    /// Updated generalized displacement `q_{n+1}`.
    pub q: f64,
    /// Updated generalized momentum `p_{n+1}`.
    pub p: f64,
    /// Collocated discrete port velocity `y_bar = (p_n + p_{n+1}) / (2 * m)`.
    pub port_velocity: f64,
    /// Updated Hamiltonian stored energy `H(q_{n+1}, p_{n+1})`.
    pub energy: f64,
    /// External work supplied through the power port `dt * u * y_bar`.
    pub work_in: f64,
    /// Energy dissipated through resistive damping `dt * r * y_bar^2 >= 0`.
    pub work_dissipated: f64,
    /// Discrete balance residual `(H_{n+1} - H_n) - (work_in - work_dissipated)`.
    pub energy_residual: f64,
}

/// 1-DOF nonlinear Duffing Port-Hamiltonian resonator with exact discrete
/// energy balance and unconditional passivity.
///
/// Hamiltonian:
/// `H(q, p) = p^2 / (2 * m) + 0.5 * k_linear * q^2 + 0.25 * k_cubic * q^4`.
///
/// Port-Hamiltonian dynamics (`J = [[0, 1], [-1, 0]]`, `R = diag(0, r)`, `G = [0, 1]^T`):
/// `dq/dt =  p / m`
/// `dp/dt = -(k_linear * q + k_cubic * q^3) - r * (p / m) + u`
/// with collocated port output `y = p / m`.
///
/// Integrated with the exact Gonzalez / Average-Vector-Field discrete gradient
/// (`arXiv:1706.08621`, `hal-01390501`):
/// `dV_bar(q_n, q_{n+1}) = 0.5 * k_linear * (q_n + q_{n+1})
///                         + 0.25 * k_cubic * (q_n + q_{n+1}) * (q_n^2 + q_{n+1}^2)`,
/// which reduces every step to a strictly monotone 1D scalar root with a unique
/// real solution and satisfies `H(t+dt) - H(t) = W_in - W_dissipated` to machine
/// precision (`< 1e-13` relative error).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortHamiltonianResonator {
    mass: f64,
    k_linear: f64,
    k_cubic: f64,
    damping: f64,
    q: f64,
    p: f64,
    total_work_in: f64,
    total_work_dissipated: f64,
}

impl PortHamiltonianResonator {
    /// Creates a new passive 1-DOF Duffing Port-Hamiltonian resonator initialized at rest.
    pub fn new(mass: f64, k_linear: f64, k_cubic: f64, damping: f64) -> Result<Self> {
        require(
            mass.is_finite() && mass > 0.0 && mass <= 1e9,
            "PortHamiltonianResonator: mass must be finite and in (0, 1e9]",
        )?;
        require(
            k_linear.is_finite() && k_linear >= 0.0 && k_linear <= 1e12,
            "PortHamiltonianResonator: k_linear must be finite and in [0, 1e12]",
        )?;
        require(
            k_cubic.is_finite() && k_cubic >= 0.0 && k_cubic <= 1e12,
            "PortHamiltonianResonator: k_cubic must be finite and in [0, 1e12]",
        )?;
        require(
            k_linear + k_cubic > 0.0,
            "PortHamiltonianResonator: at least one of k_linear or k_cubic must be > 0",
        )?;
        require(
            damping.is_finite() && damping >= 0.0 && damping <= 1e9,
            "PortHamiltonianResonator: damping must be finite and in [0, 1e9]",
        )?;
        Ok(Self {
            mass,
            k_linear,
            k_cubic,
            damping,
            q: 0.0,
            p: 0.0,
            total_work_in: 0.0,
            total_work_dissipated: 0.0,
        })
    }

    /// Sets state `(q, p)` and resets cumulative work counters.
    pub fn set_state(&mut self, q: f64, p: f64) -> Result<()> {
        require(
            q.is_finite() && p.is_finite() && q.abs() <= 1e6 && p.abs() <= 1e9,
            "PortHamiltonianResonator::set_state: q and p must be finite and bounded",
        )?;
        self.q = q;
        self.p = p;
        self.total_work_in = 0.0;
        self.total_work_dissipated = 0.0;
        require(
            self.energy().is_finite(),
            "PortHamiltonianResonator::set_state: Hamiltonian energy overflowed",
        )?;
        Ok(())
    }

    #[inline]
    pub const fn mass(&self) -> f64 {
        self.mass
    }

    #[inline]
    pub const fn k_linear(&self) -> f64 {
        self.k_linear
    }

    #[inline]
    pub const fn k_cubic(&self) -> f64 {
        self.k_cubic
    }

    #[inline]
    pub const fn damping(&self) -> f64 {
        self.damping
    }

    #[inline]
    pub const fn q(&self) -> f64 {
        self.q
    }

    #[inline]
    pub const fn p(&self) -> f64 {
        self.p
    }

    /// Instantaneous collocated port output velocity `y = p / m`.
    #[inline]
    pub fn velocity(&self) -> f64 {
        self.p / self.mass
    }

    /// Kinetic energy `T(p) = p^2 / (2 * m)`.
    #[inline]
    pub fn kinetic_energy(&self) -> f64 {
        0.5 * self.p * self.p / self.mass
    }

    /// Nonlinear Duffing potential energy `V(q) = 0.5 * k_linear * q^2 + 0.25 * k_cubic * q^4`.
    #[inline]
    pub fn potential_energy(&self) -> f64 {
        let q2 = self.q * self.q;
        0.5 * self.k_linear * q2 + 0.25 * self.k_cubic * q2 * q2
    }

    /// Total stored Hamiltonian energy `H(q, p) = T(p) + V(q) >= 0`.
    #[inline]
    pub fn energy(&self) -> f64 {
        self.kinetic_energy() + self.potential_energy()
    }

    /// Cumulative external work supplied since initialization or last `set_state`.
    #[inline]
    pub const fn total_work_in(&self) -> f64 {
        self.total_work_in
    }

    /// Cumulative energy dissipated by damping since initialization or last `set_state`.
    #[inline]
    pub const fn total_work_dissipated(&self) -> f64 {
        self.total_work_dissipated
    }

    /// Advances the resonator by `dt > 0` under constant-over-step external port
    /// force `input_force`, solving the exact discrete-gradient Port-Hamiltonian
    /// equation via safeguarded Newton–Raphson.
    pub fn step(&mut self, dt: f64, input_force: f64) -> Result<PortHamiltonianStep> {
        require(
            dt.is_finite() && dt > 0.0 && dt <= 10.0,
            "PortHamiltonianResonator::step: dt must be finite and in (0, 10]",
        )?;
        require(
            input_force.is_finite() && input_force.abs() <= 1e9,
            "PortHamiltonianResonator::step: input_force must be finite and bounded",
        )?;

        let h_prev = self.energy();
        let qn = self.q;
        let pn = self.p;
        let coeff_lin = (2.0 * self.mass / dt + self.damping) / dt;
        let rhs = 2.0 * pn / dt + input_force;

        // Scalar residual F(dq) = coeff_lin * dq + dV_bar(qn, qn + dq) - rhs == 0.
        // Because F'(dq) >= 2*m/dt^2 > 0 everywhere, F is strictly increasing and
        // has a unique global real root.
        let eval = |dq: f64| -> (f64, f64) {
            let q_next = qn + dq;
            let q_sum = qn + q_next;
            let q_sq_sum = qn * qn + q_next * q_next;
            let dv_bar = 0.5 * self.k_linear * q_sum + 0.25 * self.k_cubic * q_sum * q_sq_sum;
            let d_dv_bar =
                0.5 * self.k_linear + 0.25 * self.k_cubic * (q_sum * q_sum + 2.0 * q_next * q_next);
            let f = coeff_lin * dq + dv_bar - rhs;
            let df = coeff_lin + d_dv_bar;
            (f, df)
        };

        let mut dq = dt * (pn / self.mass);
        let mut lo: Option<f64> = None;
        let mut hi: Option<f64> = None;
        let f_scale = rhs.abs()
            + coeff_lin * dq.abs()
            + self.k_linear * qn.abs()
            + self.k_cubic * qn.abs().powi(3)
            + 1.0;

        let mut converged = false;
        for _ in 0..64 {
            let (f, df) = eval(dq);
            require(
                f.is_finite() && df.is_finite() && df > 0.0,
                "PortHamiltonianResonator::step: solver encountered nonfinite residual",
            )?;
            if f < 0.0 {
                lo = Some(lo.map_or(dq, |cur| cur.max(dq)));
            } else if f > 0.0 {
                hi = Some(hi.map_or(dq, |cur| cur.min(dq)));
            } else {
                converged = true;
                break;
            }

            let step_newton = f / df;
            let mut next_dq = dq - step_newton;
            if let (Some(l), Some(h)) = (lo, hi) {
                if !next_dq.is_finite() || next_dq <= l || next_dq >= h {
                    next_dq = 0.5 * (l + h);
                }
            }
            let delta = (next_dq - dq).abs();
            dq = next_dq;
            if delta <= 1e-15 * (1.0 + dq.abs()) && f.abs() <= 1e-13 * f_scale {
                converged = true;
                break;
            }
        }
        if !converged {
            let (f_final, _) = eval(dq);
            require(
                f_final.is_finite() && f_final.abs() <= 1e-11 * f_scale,
                "PortHamiltonianResonator::step: discrete-gradient solver failed to converge",
            )?;
        }

        let q_next = qn + dq;
        let port_velocity = dq / dt;
        let p_next = 2.0 * self.mass * port_velocity - pn;
        require(
            q_next.is_finite() && p_next.is_finite() && port_velocity.is_finite(),
            "PortHamiltonianResonator::step: updated state is nonfinite",
        )?;

        let q2 = q_next * q_next;
        let h_next = 0.5 * p_next * p_next / self.mass
            + 0.5 * self.k_linear * q2
            + 0.25 * self.k_cubic * q2 * q2;
        let work_in = dt * input_force * port_velocity;
        let work_dissipated = dt * self.damping * port_velocity * port_velocity;
        let energy_residual = (h_next - h_prev) - (work_in - work_dissipated);
        require(
            h_next.is_finite()
                && work_in.is_finite()
                && work_dissipated.is_finite()
                && energy_residual.is_finite(),
            "PortHamiltonianResonator::step: energy accounting overflowed",
        )?;

        self.q = q_next;
        self.p = p_next;
        self.total_work_in += work_in;
        self.total_work_dissipated += work_dissipated;

        Ok(PortHamiltonianStep {
            q: q_next,
            p: p_next,
            port_velocity,
            energy: h_next,
            work_in,
            work_dissipated,
            energy_residual,
        })
    }
}

// ---------------------------------------------------------------------------
// 4A. Exact 0D Vietoris–Rips Persistent Homology (Single-Linkage Union-Find)
// ---------------------------------------------------------------------------

/// Maximum point count for exact `O(n^2 log n)` 0D Vietoris–Rips persistence.
pub const MAX_PERSISTENCE_POINTS: usize = 4096;

/// A single finite persistence interval `[birth, death]` in a persistence diagram.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PersistenceBar {
    pub birth: f64,
    pub death: f64,
}

impl PersistenceBar {
    /// Persistence lifetime `death - birth >= 0`.
    #[inline]
    pub fn lifetime(&self) -> f64 {
        self.death - self.birth
    }
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            let p = self.parent[x];
            self.parent[x] = self.parent[p];
            x = p;
        }
        x
    }

    /// Merges components containing `a` and `b` using deterministic Elder-rule
    /// tie-breaking (lowest vertex index survives). Returns `true` if a merge occurred.
    fn union(&mut self, a: usize, b: usize) -> bool {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            return false;
        }
        if ra < rb {
            self.parent[rb] = ra;
        } else {
            self.parent[ra] = rb;
        }
        true
    }
}

/// Computes the exact finite 0-dimensional Vietoris–Rips persistence diagram
/// from a row-major symmetric `n x n` distance matrix via Kruskal single-linkage
/// Union-Find (`arXiv:0808.2241`, `arXiv:1710.04019`).
///
/// Returns the `n - 1` finite merge bars `[0.0, d_k]` sorted in ascending order
/// of death scale. The single universal essential component `[0.0, +inf)` is
/// omitted so all returned bars are finite and JSON-serializable.
pub fn persistence_h0_from_distance_matrix(n: usize, dist: &[f64]) -> Result<Vec<PersistenceBar>> {
    require(
        (1..=MAX_PERSISTENCE_POINTS).contains(&n),
        format!("persistence_h0: point count must be in 1..={MAX_PERSISTENCE_POINTS}"),
    )?;
    let expected = n
        .checked_mul(n)
        .ok_or("persistence_h0: distance matrix size overflow")?;
    require(
        dist.len() == expected,
        "persistence_h0: distance matrix length must equal n * n",
    )?;
    for i in 0..n {
        let diag = dist[i * n + i];
        require(
            diag.is_finite() && diag.abs() <= 1e-12,
            "persistence_h0: distance matrix diagonal must be 0",
        )?;
        for j in (i + 1)..n {
            let dij = dist[i * n + j];
            let dji = dist[j * n + i];
            require(
                dij.is_finite() && dij >= 0.0 && dji.is_finite() && dji >= 0.0,
                "persistence_h0: distances must be finite and >= 0",
            )?;
            let scale = dij.max(dji).max(1.0);
            require(
                (dij - dji).abs() <= 1e-12 * scale,
                "persistence_h0: distance matrix must be symmetric",
            )?;
        }
    }
    if n == 1 {
        return Ok(Vec::new());
    }

    let mut edges = Vec::with_capacity(n * (n - 1) / 2);
    for i in 0..n {
        for j in (i + 1)..n {
            let d = 0.5 * (dist[i * n + j] + dist[j * n + i]);
            edges.push((d, i, j));
        }
    }
    edges.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    let mut uf = UnionFind::new(n);
    let mut bars = Vec::with_capacity(n - 1);
    for (d, i, j) in edges {
        if uf.union(i, j) {
            bars.push(PersistenceBar {
                birth: 0.0,
                death: d,
            });
            if bars.len() == n - 1 {
                break;
            }
        }
    }
    Ok(bars)
}

/// Computes the exact finite 0-dimensional Vietoris–Rips persistence bars
/// over an arbitrary 1D or ND Euclidean point cloud.
///
/// Accepts any slice of coordinate slices/arrays/vectors (`&[[f64; 1]]`,
/// `&[[f64; D]]`, `&[Vec<f64>]`, `&[&[f64]]`). Every vertex is born at `0.0`,
/// and the `n - 1` finite death scales equal the sorted edge weights of the
/// Euclidean minimum spanning tree (quantifying motif clustering vs fragmentation).
pub fn persistence_h0_bars<P: AsRef<[f64]>>(points: &[P]) -> Result<Vec<PersistenceBar>> {
    let n = points.len();
    require(
        (1..=MAX_PERSISTENCE_POINTS).contains(&n),
        format!("persistence_h0_bars: point count must be in 1..={MAX_PERSISTENCE_POINTS}"),
    )?;
    let dim = points[0].as_ref().len();
    require(
        dim >= 1,
        "persistence_h0_bars: point dimension must be >= 1",
    )?;
    for pt in points {
        let coords = pt.as_ref();
        require(
            coords.len() == dim,
            "persistence_h0_bars: all points must have equal dimension",
        )?;
        require(
            coords.iter().all(|c| c.is_finite()),
            "persistence_h0_bars: point coordinates must be finite",
        )?;
    }
    if n == 1 {
        return Ok(Vec::new());
    }

    let mut edges = Vec::with_capacity(n * (n - 1) / 2);
    for i in 0..n {
        let pi = points[i].as_ref();
        for j in (i + 1)..n {
            let pj = points[j].as_ref();
            let mut sum_sq = 0.0;
            for (&a, &b) in pi.iter().zip(pj) {
                let d = a - b;
                sum_sq += d * d;
            }
            let dist = sum_sq.sqrt();
            require(
                dist.is_finite(),
                "persistence_h0_bars: pairwise distance overflowed",
            )?;
            edges.push((dist, i, j));
        }
    }
    edges.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });

    let mut uf = UnionFind::new(n);
    let mut bars = Vec::with_capacity(n - 1);
    for (d, i, j) in edges {
        if uf.union(i, j) {
            bars.push(PersistenceBar {
                birth: 0.0,
                death: d,
            });
            if bars.len() == n - 1 {
                break;
            }
        }
    }
    Ok(bars)
}

/// Degree-1 total 0D persistence `sum_{bar} (death - birth)` over finite bars
/// (equivalently the total Euclidean MST length of the point cloud).
pub fn total_persistence_h0<P: AsRef<[f64]>>(points: &[P]) -> Result<f64> {
    let bars = persistence_h0_bars(points)?;
    let total: f64 = bars.iter().map(PersistenceBar::lifetime).sum();
    require(
        total.is_finite() && total >= 0.0,
        "total_persistence_h0: nonfinite sum",
    )?;
    Ok(total)
}

// ---------------------------------------------------------------------------
// 4B. Bounded Periodic 1D Gray–Scott Reaction–Diffusion Ring
// ---------------------------------------------------------------------------

/// Maximum grid size for [`GrayScottRing1D`].
pub const MAX_GRAY_SCOTT_CELLS: usize = 4096;

/// Bounded periodic 1D Gray–Scott reaction–diffusion ring (`u, v in [0, 1]`)
/// for emergent spatial, rhythmic, and spectral modulation envelopes.
///
/// Discretizes Gray & Scott (1984) / Pearson (`arXiv:patt-sol/9304003`):
/// `du/dt = du * d^2u/dx^2 - u * v^2 + feed * (1 - u)`
/// `dv/dt = dv * d^2v/dx^2 + u * v^2 - (feed + kill) * v`
/// on a periodic 1D lattice using a 3-point central Laplacian with explicit
/// reaction-diffusion CFL validation (`dt <= max_stable_dt()`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GrayScottRing1D {
    du: f64,
    dv: f64,
    feed: f64,
    kill: f64,
    dx: f64,
    u: Vec<f64>,
    v: Vec<f64>,
    #[serde(skip)]
    scratch_u: Vec<f64>,
    #[serde(skip)]
    scratch_v: Vec<f64>,
}

impl GrayScottRing1D {
    /// Creates a periodic 1D Gray–Scott ring initialized at the uniform trivial
    /// steady state `(u = 1.0, v = 0.0)`.
    pub fn new(len: usize, du: f64, dv: f64, feed: f64, kill: f64, dx: f64) -> Result<Self> {
        require(
            (4..=MAX_GRAY_SCOTT_CELLS).contains(&len),
            format!("GrayScottRing1D::new: len must be in 4..={MAX_GRAY_SCOTT_CELLS}"),
        )?;
        require(
            du.is_finite() && du > 0.0 && dv.is_finite() && dv > 0.0,
            "GrayScottRing1D::new: diffusion rates du, dv must be finite and > 0",
        )?;
        require(
            feed.is_finite() && (0.0..=1.0).contains(&feed),
            "GrayScottRing1D::new: feed rate must be finite and in 0.0..=1.0",
        )?;
        require(
            kill.is_finite() && (0.0..=1.0).contains(&kill),
            "GrayScottRing1D::new: kill rate must be finite and in 0.0..=1.0",
        )?;
        require(
            dx.is_finite() && dx > 0.0,
            "GrayScottRing1D::new: spatial step dx must be finite and > 0",
        )?;
        Ok(Self {
            du,
            dv,
            feed,
            kill,
            dx,
            u: vec![1.0; len],
            v: vec![0.0; len],
            scratch_u: vec![0.0; len],
            scratch_v: vec![0.0; len],
        })
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.u.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.u.is_empty()
    }

    #[inline]
    pub fn u(&self) -> &[f64] {
        &self.u
    }

    #[inline]
    pub fn v(&self) -> &[f64] {
        &self.v
    }

    /// Strict explicit positivity & diffusion CFL step-size limit:
    /// `1 / max(2*du/dx^2 + feed + 1, 2*dv/dx^2 + feed + kill)`.
    ///
    /// Guarantees the explicit Euler diagonal coefficients stay nonnegative across
    /// all `u, v in [0, 1]`, guaranteeing `u_next in [0, 1]` and `v_next >= 0`
    /// together with von Neumann diffusion stability (`max(du, dv) * dt / dx^2 < 0.5`).
    pub fn max_stable_dt(&self) -> f64 {
        let inv_dx2 = 1.0 / (self.dx * self.dx);
        let rate_u = 2.0 * self.du * inv_dx2 + self.feed + 1.0;
        let rate_v = 2.0 * self.dv * inv_dx2 + self.feed + self.kill;
        1.0 / rate_u.max(rate_v)
    }

    /// Replaces `(u, v)` after verifying matching length, finiteness, and `[0, 1]` bounds.
    pub fn set_state(&mut self, u: &[f64], v: &[f64]) -> Result<()> {
        require(
            u.len() == self.u.len() && v.len() == self.v.len(),
            "GrayScottRing1D::set_state: slice lengths must match ring size",
        )?;
        require(
            u.iter().all(|&x| x.is_finite() && (0.0..=1.0).contains(&x)),
            "GrayScottRing1D::set_state: u values must be finite and in 0.0..=1.0",
        )?;
        require(
            v.iter().all(|&x| x.is_finite() && (0.0..=1.0).contains(&x)),
            "GrayScottRing1D::set_state: v values must be finite and in 0.0..=1.0",
        )?;
        self.u.copy_from_slice(u);
        self.v.copy_from_slice(v);
        Ok(())
    }

    /// Deterministically seeds a localized periodic patch centered at `center`
    /// covering `center - half_width ..= center + half_width` (modulo ring length).
    pub fn seed_pulse(
        &mut self,
        center: usize,
        half_width: usize,
        u_val: f64,
        v_val: f64,
    ) -> Result<()> {
        let n = self.u.len();
        require(
            center < n,
            "GrayScottRing1D::seed_pulse: center out of range",
        )?;
        require(
            half_width <= n / 2,
            "GrayScottRing1D::seed_pulse: half_width must be <= len / 2",
        )?;
        require(
            u_val.is_finite() && (0.0..=1.0).contains(&u_val),
            "GrayScottRing1D::seed_pulse: u_val must be finite and in 0.0..=1.0",
        )?;
        require(
            v_val.is_finite() && (0.0..=1.0).contains(&v_val),
            "GrayScottRing1D::seed_pulse: v_val must be finite and in 0.0..=1.0",
        )?;
        for offset in 0..=half_width {
            let right = (center + offset) % n;
            let left = (center + n - offset) % n;
            self.u[right] = u_val;
            self.v[right] = v_val;
            self.u[left] = u_val;
            self.v[left] = v_val;
        }
        Ok(())
    }

    /// Advances the periodic ring by one explicit reaction-diffusion step of size `dt`,
    /// rejecting any `dt` violating the strict CFL/positivity bound `max_stable_dt()`.
    pub fn step(&mut self, dt: f64) -> Result<()> {
        let dt_max = self.max_stable_dt();
        require(
            dt.is_finite() && dt > 0.0 && dt <= dt_max,
            format!(
                "GrayScottRing1D::step: dt ({dt}) violates CFL stability limit (0, {dt_max:.6}]"
            ),
        )?;
        let n = self.u.len();
        if self.scratch_u.len() != n {
            self.scratch_u.resize(n, 0.0);
        }
        if self.scratch_v.len() != n {
            self.scratch_v.resize(n, 0.0);
        }

        let inv_dx2 = 1.0 / (self.dx * self.dx);
        let alpha_u = self.du * dt * inv_dx2;
        let alpha_v = self.dv * dt * inv_dx2;
        let fk = self.feed + self.kill;

        for i in 0..n {
            let prev = if i == 0 { n - 1 } else { i - 1 };
            let next = if i + 1 == n { 0 } else { i + 1 };
            let ui = self.u[i];
            let vi = self.v[i];
            let lap_u = self.u[prev] - 2.0 * ui + self.u[next];
            let lap_v = self.v[prev] - 2.0 * vi + self.v[next];
            let uvv = ui * vi * vi;

            let u_next = ui + alpha_u * lap_u + dt * (-uvv + self.feed * (1.0 - ui));
            let v_next = vi + alpha_v * lap_v + dt * (uvv - fk * vi);
            require(
                u_next.is_finite() && v_next.is_finite(),
                "GrayScottRing1D::step: concentration became nonfinite",
            )?;
            // Under the CFL bound, u_next is provably in [0, 1] and v_next >= 0;
            // clamping guards extreme non-physical initial states where u + v > 1.
            self.scratch_u[i] = u_next.clamp(0.0, 1.0);
            self.scratch_v[i] = v_next.clamp(0.0, 1.0);
        }
        std::mem::swap(&mut self.u, &mut self.scratch_u);
        std::mem::swap(&mut self.v, &mut self.scratch_v);
        Ok(())
    }

    /// Advances `steps` consecutive time steps of size `dt`.
    pub fn step_n(&mut self, dt: f64, steps: usize) -> Result<()> {
        require(
            steps <= 1_000_000,
            "GrayScottRing1D::step_n: steps exceeds safety bound 1_000_000",
        )?;
        for _ in 0..steps {
            self.step(dt)?;
        }
        Ok(())
    }

    /// Spatial mean of activator `v` across the ring.
    pub fn mean_v(&self) -> f64 {
        self.v.iter().sum::<f64>() / self.v.len() as f64
    }

    /// Spatial variance of activator `v` (zero for homogeneous states, strictly
    /// positive when Turing / autosoliton symmetry breaking produces spatial patterns).
    pub fn spatial_variance_v(&self) -> f64 {
        let mu = self.mean_v();
        self.v.iter().map(|&x| (x - mu).powi(2)).sum::<f64>() / self.v.len() as f64
    }

    /// Peak-normalized activator envelope in `[0.0, 1.0]` suitable for rhythmic
    /// step gating or spectral filter-bank modulation (zeros if `v` is silent).
    pub fn pattern_envelope(&self) -> Vec<f64> {
        let peak = self.v.iter().copied().fold(0.0f64, f64::max);
        if peak <= 1e-15 {
            return vec![0.0; self.v.len()];
        }
        let inv = 1.0 / peak;
        self.v.iter().map(|&x| (x * inv).clamp(0.0, 1.0)).collect()
    }
}
