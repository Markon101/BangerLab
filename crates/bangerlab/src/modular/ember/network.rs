//! EMBER-02: 64-Partial Graph-Laplacian Coupled Resonator Network (`ember.partial_network`).
//!
//! Solves `q'' + D q' + (Omega^2 + kappa L_bar) q = B u` in `f64` using the
//! second-order, unconditionally linearly stable **implicit midpoint** method
//! with a cached exact skyline-accelerated 64x64 Cholesky factorization.
//!
//! Preserves exact discrete mechanical energy `E = 0.5 v^T v + 0.5 q^T K q`
//! (`E_{n+1} - E_n = h v_m^T f_m - h v_m^T D v_m`), prewarps natural partial
//! frequencies (`(2/h) tan(h w / 2)`), enforces Gershgorin frequency caps
//! (`<= 0.30 * fs`), and performs energy-conserving crossfaded topology transitions.

use super::{
    canonicalize_edges, weighted_degrees, EmberGenome, KahanSum, WeightedEdge, MAX_PARTIAL_DEGREE,
    MAX_PARTIAL_EDGES, NUM_PARTIALS,
};
use crate::{
    modular::contract::{
        f32_bits, f32_from_bits_field, f64_bits, f64_from_bits_field, f64_vec_bits,
        f64_vec_from_bits_field, param_or_default, CostEstimate, ModulationRate, Module,
        ModuleBuildContext, ModuleCategory, ModuleDescriptor, ModuleRegistry, ObservationSpec,
        ParamScale, ParamSpec, PortRole, PortSpec, SignalDomain,
    },
    require, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, f64::consts::PI};

const MAX_FREQ_NYQUIST_FRAC: f64 = 0.30;

/// Exact 64x64 Cholesky factorization (`M = L L^T`) with skyline bounds so sparse
/// and uncoupled matrices execute at minimal cost while remaining bit-exact.
/// Stores `L` on the heap (`Box<[f64]>`) so `PartialNetwork` stays lightweight on small mobile stacks.
#[derive(Clone, Debug)]
pub struct Cholesky64 {
    l: Box<[f64]>,
    inv_diag: [f64; NUM_PARTIALS],
    row_start: [usize; NUM_PARTIALS],
    col_end: [usize; NUM_PARTIALS],
    pub min_pivot: f64,
    pub max_pivot: f64,
    pub valid: bool,
}

impl Cholesky64 {
    pub fn factorize(mat: &[f64]) -> Result<Self> {
        require(
            mat.len() == NUM_PARTIALS * NUM_PARTIALS,
            "Cholesky64 expects a 64x64 matrix",
        )?;
        let mut l = vec![0.0_f64; NUM_PARTIALS * NUM_PARTIALS].into_boxed_slice();
        let mut inv_diag = [0.0_f64; NUM_PARTIALS];
        let mut row_start = [0usize; NUM_PARTIALS];
        let mut col_end = [0usize; NUM_PARTIALS];
        let mut min_pivot = f64::INFINITY;
        let mut max_pivot = 0.0_f64;

        for i in 0..NUM_PARTIALS {
            // Find first nonzero in row i of M (exact skyline property of Cholesky without pivoting)
            let mut first = i;
            for j in 0..i {
                if mat[i * NUM_PARTIALS + j] != 0.0 {
                    first = j;
                    break;
                }
            }
            for j in first..=i {
                let mut sum = mat[i * NUM_PARTIALS + j];
                let k_start = first.max(row_start[j]);
                let row_i = i * NUM_PARTIALS;
                let row_j = j * NUM_PARTIALS;
                for k in k_start..j {
                    sum -= l[row_i + k] * l[row_j + k];
                }
                if i == j {
                    require(
                        sum.is_finite() && sum > 1e-14,
                        format!("Cholesky64 failed SPD check at row {i}: pivot={sum}"),
                    )?;
                    let diag = sum.sqrt();
                    l[row_i + j] = diag;
                    inv_diag[i] = 1.0 / diag;
                    min_pivot = min_pivot.min(diag);
                    max_pivot = max_pivot.max(diag);
                } else {
                    let val = sum * inv_diag[j];
                    if val != 0.0 {
                        l[row_i + j] = val;
                    }
                }
            }
            // Exact nonzero range for row i
            let mut rs = i;
            for j in first..i {
                if l[i * NUM_PARTIALS + j] != 0.0 {
                    rs = j;
                    break;
                }
            }
            row_start[i] = rs;
        }

        for j in 0..NUM_PARTIALS {
            let mut ce = j;
            for i in (j + 1)..NUM_PARTIALS {
                if l[i * NUM_PARTIALS + j] != 0.0 {
                    ce = i;
                }
            }
            col_end[j] = ce;
        }

        Ok(Self {
            l,
            inv_diag,
            row_start,
            col_end,
            min_pivot,
            max_pivot,
            valid: true,
        })
    }

    /// Solve `L L^T x = rhs` in-place into `x` with zero heap allocations.
    #[inline]
    pub fn solve(&self, rhs: &[f64; NUM_PARTIALS], x: &mut [f64; NUM_PARTIALS]) {
        // Forward substitution: L y = rhs
        for i in 0..NUM_PARTIALS {
            let mut sum = rhs[i];
            let start = self.row_start[i];
            let row = i * NUM_PARTIALS;
            for j in start..i {
                sum -= self.l[row + j] * x[j];
            }
            x[i] = sum * self.inv_diag[i];
        }
        // Backward substitution: L^T x = y
        for j in (0..NUM_PARTIALS).rev() {
            let mut sum = x[j];
            let end = self.col_end[j];
            for i in (j + 1)..=end {
                sum -= self.l[i * NUM_PARTIALS + j] * x[i];
            }
            x[j] = sum * self.inv_diag[j];
        }
    }
}

/// Physical diagnostics reported for `PartialNetwork` in `report.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NetworkDiagnostics {
    pub sample_rate: u32,
    pub edge_count: usize,
    pub max_weighted_degree: f64,
    pub coupling_norm: f64,
    pub kappa_requested: f64,
    pub kappa_effective: f64,
    pub stiffness_upper_bound_hz: f64,
    pub damping_min: f64,
    pub damping_max: f64,
    pub cholesky_valid: bool,
    pub cholesky_min_pivot: f64,
    pub cholesky_max_pivot: f64,
    pub mechanical_energy: f64,
    pub max_energy_residual: f64,
    pub topology_work_total: f64,
}

/// Core 64-partial coupled oscillator state with cached implicit-midpoint factorization.
#[derive(Clone, Debug)]
pub struct PartialNetworkCore {
    pub rate: u32,
    pub h: f64,
    pub base_hz: f64,
    pub harmonic_bias: f64,
    pub q: [f64; NUM_PARTIALS],
    pub v: [f64; NUM_PARTIALS],
    pub desired_hz: [f64; NUM_PARTIALS],
    pub omega_int: [f64; NUM_PARTIALS],
    pub omega_sq: [f64; NUM_PARTIALS],
    pub damping: [f64; NUM_PARTIALS],
    pub edges: Vec<WeightedEdge>,
    pub norm_edge_weights: Vec<f64>,
    pub norm_degrees: [f64; NUM_PARTIALS],
    pub max_weighted_degree: f64,
    pub coupling_norm: f64,
    pub kappa_requested: f64,
    pub kappa_effective: f64,
    pub stiffness_upper_bound: f64,
    pub factor: Cholesky64,
    // Preallocated scratch buffers
    kq_scratch: [f64; NUM_PARTIALS],
    rhs_scratch: [f64; NUM_PARTIALS],
    vm_scratch: [f64; NUM_PARTIALS],
    // Exact discrete mechanical energy verification ledger
    pub initial_energy: f64,
    pub work_in: KahanSum,
    pub work_dissipated: KahanSum,
    pub last_step_energy_residual: f64,
    pub max_step_energy_residual: f64,
    // Musical projection vectors (input coupling B and stereo readout pan)
    pub input_gain_l: [f64; NUM_PARTIALS],
    pub input_gain_r: [f64; NUM_PARTIALS],
    pub readout_pan: [f64; NUM_PARTIALS],
}

impl PartialNetworkCore {
    /// Compute 64 musically tuned partial frequencies spanning 4 registers
    /// (bass, warm mid, melodic upper-mid, shimmer), safely below `0.30 * fs`.
    pub fn build_partial_frequencies(
        rate: u32,
        base_hz: f64,
        harmonic_bias: f64,
    ) -> [f64; NUM_PARTIALS] {
        // Musical natural-minor / pentatonic harmonic ratios per 16-partial cluster
        const RATIOS: [f64; 16] = [
            1.0,
            1.125, // M2
            1.2,   // m3
            1.3333333333, // P4
            1.5,   // P5
            1.6,   // m6
            1.8,   // m7
            2.0,   // octave
            2.25,
            2.4,
            2.6666666667,
            3.0,
            3.2,
            3.6,
            4.0,
            4.5,
        ];
        let max_hz = f64::from(rate) * (MAX_FREQ_NYQUIST_FRAC * 0.85);
        let mut hz = [0.0_f64; NUM_PARTIALS];
        let hb = harmonic_bias.clamp(0.0, 1.0);
        for c in 0..4 {
            let oct = match c {
                0 => 0.5, // sub/bass piano cluster (55 Hz..247 Hz at base=110)
                1 => 1.0, // warm mid cluster (110 Hz..495 Hz)
                2 => 2.0, // Orbit melodic cluster (220 Hz..990 Hz)
                _ => 4.0, // upper sympathetic shimmer cluster (440 Hz..1980 Hz)
            };
            for k in 0..16 {
                let idx = c * 16 + k;
                let harm = base_hz * oct * RATIOS[k];
                // Controlled metallic/glassy stretch as harmonic_bias increases
                let stretch = (1.0 + 0.011 * (k as f64) * (k as f64) * hb).powf(0.5);
                let detune = 1.0 + 0.0028 * (((idx as f64) * 1.6180339887).sin()) * (0.25 + hb);
                hz[idx] = (harm * stretch * detune).clamp(28.0, max_hz);
            }
        }
        hz
    }

    pub fn new(
        rate: u32,
        base_hz: f64,
        harmonic_bias: f64,
        damping: [f64; NUM_PARTIALS],
        edges: &[WeightedEdge],
        coupling_norm: f64,
    ) -> Result<Self> {
        require(rate >= 4_000, format!("sample rate {rate} too low"))?;
        require(
            base_hz.is_finite() && base_hz >= 20.0 && base_hz <= 880.0,
            format!("invalid base_hz {base_hz}"),
        )?;
        require(
            harmonic_bias.is_finite() && (0.0..=1.0).contains(&harmonic_bias),
            format!("invalid harmonic_bias {harmonic_bias}"),
        )?;
        require(
            coupling_norm.is_finite() && coupling_norm >= 0.0,
            format!("invalid coupling_norm {coupling_norm}"),
        )?;
        for (i, &d) in damping.iter().enumerate() {
            require(
                d.is_finite() && d >= 0.0,
                format!("partial damping[{i}] = {d} must be finite and >= 0"),
            )?;
        }
        let canonical = canonicalize_edges(edges, NUM_PARTIALS, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE)?;

        let h = 1.0 / f64::from(rate);
        let desired_hz = Self::build_partial_frequencies(rate, base_hz, harmonic_bias);
        let mut omega_int = [0.0_f64; NUM_PARTIALS];
        let mut omega_sq = [0.0_f64; NUM_PARTIALS];
        let max_omega_d = 2.0 * PI * (f64::from(rate) * MAX_FREQ_NYQUIST_FRAC);
        let max_omega_int = (2.0 / h) * (0.5 * h * max_omega_d).tan();
        let max_stiffness = max_omega_int * max_omega_int;

        for i in 0..NUM_PARTIALS {
            let wd = 2.0 * PI * desired_hz[i];
            let wi = (2.0 / h) * (0.5 * h * wd).tan();
            omega_int[i] = wi;
            omega_sq[i] = wi * wi;
        }

        let (deg_vec, max_deg) = weighted_degrees(&canonical, NUM_PARTIALS);
        let scale = if max_deg > 1e-12 { 1.0 / max_deg } else { 1.0 };
        let norm_edge_weights: Vec<f64> = canonical
            .iter()
            .map(|e| f64::from(e.weight) * scale)
            .collect();
        let mut norm_degrees = [0.0_f64; NUM_PARTIALS];
        for i in 0..NUM_PARTIALS {
            norm_degrees[i] = deg_vec[i] * scale;
        }

        // Convert dimensionless coupling [0, 1] into physically audible stiffness kappa
        // proportional to mid-register omega^2, then clamp strictly via Gershgorin bound.
        let ref_omega_sq = omega_sq[20]; // ~mid cluster reference
        let kappa_requested = coupling_norm * 0.45 * ref_omega_sq;
        let mut max_safe_kappa = kappa_requested;
        for i in 0..NUM_PARTIALS {
            let d_bar = norm_degrees[i];
            if d_bar > 1e-12 {
                let headroom = (max_stiffness - omega_sq[i]).max(0.0);
                max_safe_kappa = max_safe_kappa.min(headroom / (2.0 * d_bar));
            }
        }
        let kappa_effective = if canonical.is_empty() {
            0.0
        } else {
            kappa_requested.min(max_safe_kappa).max(0.0)
        };

        let mut stiffness_upper_bound = 0.0_f64;
        for i in 0..NUM_PARTIALS {
            stiffness_upper_bound =
                stiffness_upper_bound.max(omega_sq[i] + 2.0 * kappa_effective * norm_degrees[i]);
        }

        let factor = Self::build_factor(
            h,
            &omega_sq,
            &damping,
            &canonical,
            &norm_edge_weights,
            &norm_degrees,
            kappa_effective,
        )?;

        // Deterministic input projection and stereo pan angles across clusters
        let mut input_gain_l = [0.0_f64; NUM_PARTIALS];
        let mut input_gain_r = [0.0_f64; NUM_PARTIALS];
        let mut readout_pan = [0.0_f64; NUM_PARTIALS];
        for c in 0..4 {
            for k in 0..16 {
                let idx = c * 16 + k;
                let pan = ((k as f64 / 15.0) * 2.0 - 1.0) * if c % 2 == 0 { 0.85 } else { -0.85 };
                readout_pan[idx] = pan;
                // Dimensional forcing scaling `B_i ~ omega_i` so modal velocity `v_i`
                // responds with musical loudness across all 4 octave clusters.
                let reg_w = match c {
                    0 => 0.78,
                    1 => 1.00,
                    2 => 0.94,
                    _ => 0.72,
                };
                let gain = reg_w * (omega_int[idx] * 0.052);
                input_gain_l[idx] = gain * (0.5 * (1.0 - 0.55 * pan));
                input_gain_r[idx] = gain * (0.5 * (1.0 + 0.55 * pan));
            }
        }

        Ok(Self {
            rate,
            h,
            base_hz,
            harmonic_bias,
            q: [0.0; NUM_PARTIALS],
            v: [0.0; NUM_PARTIALS],
            desired_hz,
            omega_int,
            omega_sq,
            damping,
            edges: canonical,
            norm_edge_weights,
            norm_degrees,
            max_weighted_degree: max_deg,
            coupling_norm,
            kappa_requested,
            kappa_effective,
            stiffness_upper_bound,
            factor,
            kq_scratch: [0.0; NUM_PARTIALS],
            rhs_scratch: [0.0; NUM_PARTIALS],
            vm_scratch: [0.0; NUM_PARTIALS],
            initial_energy: 0.0,
            work_in: KahanSum::default(),
            work_dissipated: KahanSum::default(),
            last_step_energy_residual: 0.0,
            max_step_energy_residual: 0.0,
            input_gain_l,
            input_gain_r,
            readout_pan,
        })
    }

    pub fn from_genome(rate: u32, base_hz: f64, genome: &EmberGenome) -> Result<Self> {
        genome.validate()?;
        let mut damping = [0.0_f64; NUM_PARTIALS];
        for (i, d) in damping.iter_mut().enumerate() {
            let frac = i as f64 / (NUM_PARTIALS - 1) as f64;
            // Acoustic partials decay in ~1.2-2.4s so direct piano tails clear out before
            // later Orbit phrases while slow thermal reservoirs retain multi-second memory.
            *d = (f64::from(genome.damping_base) * (1.25 + 1.35 * frac)
                + f64::from(genome.damping_slope) * 0.70 * frac * frac)
                .max(0.15);
        }
        Self::new(
            rate,
            base_hz,
            f64::from(genome.harmonic_bias),
            damping,
            &genome.partial_edges,
            f64::from(genome.coupling),
        )
    }

    fn build_factor(
        h: f64,
        omega_sq: &[f64; NUM_PARTIALS],
        damping: &[f64; NUM_PARTIALS],
        edges: &[WeightedEdge],
        norm_edge_weights: &[f64],
        norm_degrees: &[f64; NUM_PARTIALS],
        kappa_eff: f64,
    ) -> Result<Cholesky64> {
        let mut m = vec![0.0_f64; NUM_PARTIALS * NUM_PARTIALS];
        let hh4 = 0.25 * h * h;
        let h2 = 0.5 * h;
        for i in 0..NUM_PARTIALS {
            m[i * NUM_PARTIALS + i] =
                1.0 + h2 * damping[i] + hh4 * (omega_sq[i] + kappa_eff * norm_degrees[i]);
        }
        for (idx, e) in edges.iter().enumerate() {
            let off = -hh4 * kappa_eff * norm_edge_weights[idx];
            let a = usize::from(e.a);
            let b = usize::from(e.b);
            m[a * NUM_PARTIALS + b] += off;
            m[b * NUM_PARTIALS + a] += off;
        }
        Cholesky64::factorize(&m)
    }

    /// Compute sparse `K q = (Omega^2 + kappa L_bar) q` into `out`.
    #[inline]
    pub fn apply_stiffness(&self, q: &[f64; NUM_PARTIALS], out: &mut [f64; NUM_PARTIALS]) {
        for i in 0..NUM_PARTIALS {
            out[i] = self.omega_sq[i] * q[i];
        }
        let k = self.kappa_effective;
        if k > 0.0 {
            for (idx, e) in self.edges.iter().enumerate() {
                let a = usize::from(e.a);
                let b = usize::from(e.b);
                let diff = k * self.norm_edge_weights[idx] * (q[a] - q[b]);
                out[a] += diff;
                out[b] -= diff;
            }
        }
    }

    /// Exact quadratic mechanical energy `E = 0.5 v^T v + 0.5 q^T K q`.
    pub fn mechanical_energy(&self) -> f64 {
        let mut kq = [0.0_f64; NUM_PARTIALS];
        self.apply_stiffness(&self.q, &mut kq);
        let mut e = 0.0_f64;
        for i in 0..NUM_PARTIALS {
            e += 0.5 * (self.v[i] * self.v[i] + self.q[i] * kq[i]);
        }
        e
    }

    /// Per-partial modal kinetic + diagonal potential energy (16 grouped bands of 4 partials).
    pub fn band_energies_16(&self) -> [f32; 16] {
        let mut bands = [0.0_f32; 16];
        for b in 0..16 {
            let mut sum = 0.0_f64;
            for k in 0..4 {
                let i = b * 4 + k;
                sum += 0.5 * (self.v[i] * self.v[i] + self.omega_sq[i] * self.q[i] * self.q[i]);
            }
            bands[b] = sum as f32;
        }
        bands
    }

    /// Documented nonnegative local per-partial mechanical energy allocation (`N = 64`),
    /// splitting each edge's coupling potential energy `0.5 * kappa * w_norm * (q_a - q_b)^2`
    /// equally (`0.25`) between its endpoints so `sum(e_local) == mechanical_energy()` identically!
    pub fn local_partial_energies_64(&self) -> [f64; NUM_PARTIALS] {
        let mut e = [0.0_f64; NUM_PARTIALS];
        for i in 0..NUM_PARTIALS {
            e[i] = 0.5 * (self.v[i] * self.v[i] + self.omega_sq[i] * self.q[i] * self.q[i]);
        }
        let k = self.kappa_effective;
        if k > 0.0 {
            for (idx, edge) in self.edges.iter().enumerate() {
                let a = usize::from(edge.a);
                let b = usize::from(edge.b);
                let dq = self.q[a] - self.q[b];
                let half_edge_e = 0.25 * k * self.norm_edge_weights[idx] * dq * dq;
                e[a] += half_edge_e;
                e[b] += half_edge_e;
            }
        }
        e
    }

    /// Build dense effective coupling operator `K_coupling = kappa_eff * L_bar` (`64x64`).
    pub fn effective_coupling_operator(&self) -> Vec<f64> {
        let mut mat = vec![0.0_f64; NUM_PARTIALS * NUM_PARTIALS];
        let k = self.kappa_effective;
        if k > 0.0 {
            for i in 0..NUM_PARTIALS {
                mat[i * NUM_PARTIALS + i] = k * self.norm_degrees[i];
            }
            for (idx, e) in self.edges.iter().enumerate() {
                let off = -k * self.norm_edge_weights[idx];
                let a = usize::from(e.a);
                let b = usize::from(e.b);
                mat[a * NUM_PARTIALS + b] += off;
                mat[b * NUM_PARTIALS + a] += off;
            }
        }
        mat
    }

    /// Exact Frobenius distance `||K_new - K_old||_F` between two effective stiffness operators
    /// (`K = Omega^2 + kappa_eff L_bar`) and its normalized relative ratio `||dK||_F / (||K_old||_F + eps)`.
    pub fn stiffness_operator_distance(&self, other: &Self) -> (f64, f64) {
        let mut ka = self.effective_coupling_operator();
        let mut kb = other.effective_coupling_operator();
        for i in 0..NUM_PARTIALS {
            ka[i * NUM_PARTIALS + i] += self.omega_sq[i];
            kb[i * NUM_PARTIALS + i] += other.omega_sq[i];
        }
        let mut diff_sq = 0.0_f64;
        let mut base_sq = 0.0_f64;
        for (x, y) in ka.iter().zip(kb.iter()) {
            let d = x - y;
            diff_sq += d * d;
            base_sq += y * y;
        }
        let frob = diff_sq.sqrt();
        let rel = frob / (base_sq.sqrt() + 1e-12);
        (frob, rel)
    }

    /// Advance one exact implicit midpoint sample with forcing vector `f_m`.
    /// When `track_energy` is true, verifies exact discrete energy identity on this step.
    pub fn step_forcing(&mut self, f_m: &[f64; NUM_PARTIALS], track_energy: bool) -> Result<()> {
        let e_before = if track_energy {
            self.mechanical_energy()
        } else {
            0.0
        };

        // Sparse K q_n
        for i in 0..NUM_PARTIALS {
            self.kq_scratch[i] = self.omega_sq[i] * self.q[i];
        }
        let k = self.kappa_effective;
        if k > 0.0 {
            for (idx, e) in self.edges.iter().enumerate() {
                let a = usize::from(e.a);
                let b = usize::from(e.b);
                let diff = k * self.norm_edge_weights[idx] * (self.q[a] - self.q[b]);
                self.kq_scratch[a] += diff;
                self.kq_scratch[b] -= diff;
            }
        }

        let h = self.h;
        let h2 = 0.5 * h;
        for i in 0..NUM_PARTIALS {
            self.rhs_scratch[i] = self.v[i] + h2 * (f_m[i] - self.kq_scratch[i]);
        }

        self.factor.solve(&self.rhs_scratch, &mut self.vm_scratch);

        let mut step_work_in = 0.0_f64;
        let mut step_work_diss = 0.0_f64;
        for i in 0..NUM_PARTIALS {
            let vm = self.vm_scratch[i];
            self.q[i] += h * vm;
            self.v[i] = 2.0 * vm - self.v[i];
            if track_energy {
                step_work_in += h * vm * f_m[i];
                step_work_diss += h * self.damping[i] * vm * vm;
            }
        }

        if track_energy {
            self.work_in.add(step_work_in);
            self.work_dissipated.add(step_work_diss);
            let e_after = self.mechanical_energy();
            let res = (e_after - e_before) - (step_work_in - step_work_diss);
            self.last_step_energy_residual = res;
            self.max_step_energy_residual = self.max_step_energy_residual.max(res.abs());
        }
        Ok(())
    }

    /// Readout stereo sample from current modal velocities with controllable stereo spread
    /// and brightness tilt.
    #[inline]
    pub fn readout_stereo(&self, spread: f64, brightness: f64) -> (f64, f64) {
        let sp = spread.clamp(0.0, 1.0);
        let br = brightness.clamp(0.0, 1.0);
        let mut out_l = 0.0_f64;
        let mut out_r = 0.0_f64;
        for i in 0..NUM_PARTIALS {
            let frac = i as f64 / (NUM_PARTIALS - 1) as f64;
            let tilt = (1.0 - 0.55 * frac) + (0.85 * frac) * br;
            // Velocity-weighted modal output is loudness-balanced across octaves
            let sig = self.v[i] * tilt * 0.14;
            let pan = self.readout_pan[i] * sp;
            let gl = 0.5 * (1.0 - pan);
            let gr = 0.5 * (1.0 + pan);
            out_l += sig * gl;
            out_r += sig * gr;
        }
        (out_l, out_r)
    }

    pub fn diagnostics(&self, topology_work_total: f64) -> NetworkDiagnostics {
        let d_min = self.damping.iter().copied().fold(f64::INFINITY, f64::min);
        let d_max = self.damping.iter().copied().fold(0.0_f64, f64::max);
        let omega_max_int = self.stiffness_upper_bound.sqrt();
        let omega_rendered = (2.0 / self.h) * (0.5 * self.h * omega_max_int).atan();
        NetworkDiagnostics {
            sample_rate: self.rate,
            edge_count: self.edges.len(),
            max_weighted_degree: self.max_weighted_degree,
            coupling_norm: self.coupling_norm,
            kappa_requested: self.kappa_requested,
            kappa_effective: self.kappa_effective,
            stiffness_upper_bound_hz: omega_rendered / (2.0 * PI),
            damping_min: d_min,
            damping_max: d_max,
            cholesky_valid: self.factor.valid,
            cholesky_min_pivot: self.factor.min_pivot,
            cholesky_max_pivot: self.factor.max_pivot,
            mechanical_energy: self.mechanical_energy(),
            max_energy_residual: self.max_step_energy_residual,
            topology_work_total,
        }
    }

    pub fn snapshot(&self) -> Value {
        let edges_bits: Vec<[u64; 3]> = self
            .edges
            .iter()
            .map(|e| [u64::from(e.a), u64::from(e.b), f32_bits(e.weight)])
            .collect();
        json!({
            "rate": self.rate,
            "base_hz_bits": f64_bits(self.base_hz),
            "harmonic_bias_bits": f64_bits(self.harmonic_bias),
            "q_bits": f64_vec_bits(&self.q),
            "v_bits": f64_vec_bits(&self.v),
            "damping_bits": f64_vec_bits(&self.damping),
            "edges_bits": edges_bits,
            "coupling_norm_bits": f64_bits(self.coupling_norm),
            "initial_energy_bits": f64_bits(self.initial_energy),
            "work_in": self.work_in.snapshot(),
            "work_dissipated": self.work_dissipated.snapshot(),
            "last_step_energy_residual_bits": f64_bits(self.last_step_energy_residual),
            "max_step_energy_residual_bits": f64_bits(self.max_step_energy_residual),
        })
    }

    pub fn restore_from_snapshot(state: &Value) -> Result<Self> {
        let rate = state
            .get("rate")
            .and_then(|v| v.as_u64())
            .and_then(|v| u32::try_from(v).ok())
            .ok_or("missing partial network rate")?;
        let base_hz = f64_from_bits_field(state, "base_hz_bits")?;
        let harmonic_bias = f64_from_bits_field(state, "harmonic_bias_bits")?;
        let q = f64_vec_from_bits_field(state, "q_bits")?;
        let v = f64_vec_from_bits_field(state, "v_bits")?;
        let damping = f64_vec_from_bits_field(state, "damping_bits")?;
        require(
            q.len() == NUM_PARTIALS && v.len() == NUM_PARTIALS && damping.len() == NUM_PARTIALS,
            "invalid restored partial network vector length",
        )?;
        let edges_arr = state
            .get("edges_bits")
            .and_then(|v| v.as_array())
            .ok_or("missing partial network edges_bits")?;
        let mut edges = Vec::with_capacity(edges_arr.len());
        for item in edges_arr {
            let tup = item.as_array().ok_or("invalid edge_bits tuple")?;
            require(tup.len() == 3, "edge_bits tuple must have 3 elements")?;
            let a = u8::try_from(tup[0].as_u64().ok_or("invalid edge a")?)
                .map_err(|_| "edge a out of range")?;
            let b = u8::try_from(tup[1].as_u64().ok_or("invalid edge b")?)
                .map_err(|_| "edge b out of range")?;
            let wb = u32::try_from(tup[2].as_u64().ok_or("invalid edge weight bits")?)
                .map_err(|_| "edge weight bits out of range")?;
            edges.push(WeightedEdge::new(a, b, f32::from_bits(wb)));
        }
        let coupling_norm = f64_from_bits_field(state, "coupling_norm_bits")?;
        let mut d_arr = [0.0_f64; NUM_PARTIALS];
        d_arr.copy_from_slice(&damping);

        let mut core = Self::new(rate, base_hz, harmonic_bias, d_arr, &edges, coupling_norm)?;
        core.q.copy_from_slice(&q);
        core.v.copy_from_slice(&v);
        core.initial_energy = f64_from_bits_field(state, "initial_energy_bits")?;
        core.work_in = KahanSum::restore(state.get("work_in").ok_or("missing work_in")?)?;
        core.work_dissipated =
            KahanSum::restore(state.get("work_dissipated").ok_or("missing work_dissipated")?)?;
        core.last_step_energy_residual =
            f64_from_bits_field(state, "last_step_energy_residual_bits")?;
        core.max_step_energy_residual =
            f64_from_bits_field(state, "max_step_energy_residual_bits")?;
        Ok(core)
    }
}

/// Active 64-partial resonator network supporting smooth, energy-non-increasing
/// topology transitions (`W_topology = 0.5 q^T (K_new - K_old) q`).
#[derive(Clone, Debug)]
pub struct PartialNetwork {
    pub active: PartialNetworkCore,
    pub incoming: Option<PartialNetworkCore>,
    pub fade_pos: usize,
    pub fade_len: usize,
    pub topology_work_total: f64,
}

impl PartialNetwork {
    pub fn new(core: PartialNetworkCore) -> Self {
        Self {
            active: core,
            incoming: None,
            fade_pos: 0,
            fade_len: 0,
            topology_work_total: 0.0,
        }
    }

    pub fn from_genome(rate: u32, base_hz: f64, genome: &EmberGenome) -> Result<Self> {
        Ok(Self::new(PartialNetworkCore::from_genome(
            rate, base_hz, genome,
        )?))
    }

    /// Prepare, validate, energy-cap, and begin a smooth crossfade into a new topology.
    /// Returns the explicit topology work `W_topology = 0.5 q^T (K_new - K_old) q`.
    pub fn begin_transition(
        &mut self,
        new_genome: &EmberGenome,
        crossfade_ms: f64,
    ) -> Result<f64> {
        let mut next =
            PartialNetworkCore::from_genome(self.active.rate, self.active.base_hz, new_genome)?;
        next.q = self.active.q;
        next.v = self.active.v;

        let mut kq_old = [0.0_f64; NUM_PARTIALS];
        let mut kq_new = [0.0_f64; NUM_PARTIALS];
        self.active.apply_stiffness(&self.active.q, &mut kq_old);
        next.apply_stiffness(&next.q, &mut kq_new);
        let mut w_top = 0.0_f64;
        for i in 0..NUM_PARTIALS {
            w_top += 0.5 * self.active.q[i] * (kq_new[i] - kq_old[i]);
        }

        // Prevent unintended energy manufacture on stiffer topologies
        let e_old = self.active.mechanical_energy();
        let e_new = next.mechanical_energy();
        if e_new > e_old && e_new > 1e-24 {
            let scale = (e_old / e_new).sqrt();
            for i in 0..NUM_PARTIALS {
                next.q[i] *= scale;
                next.v[i] *= scale;
            }
        }
        next.initial_energy = next.mechanical_energy();

        self.topology_work_total += w_top;
        let fade_samples = ((crossfade_ms * 0.001 * f64::from(self.active.rate)).round() as usize)
            .clamp(16, (self.active.rate as usize) / 4);
        self.incoming = Some(next);
        self.fade_pos = 0;
        self.fade_len = fade_samples;
        Ok(w_top)
    }

    /// Advance one audio sample with stereo excitation and musical controls.
    pub fn step_audio_sample(
        &mut self,
        in_l: f64,
        in_r: f64,
        drive: f64,
        spread: f64,
        brightness: f64,
        band_weights: Option<&[f64; 4]>,
        track_energy: bool,
    ) -> Result<(f64, f64)> {
        let xl = (in_l * drive).tanh() * 1.35;
        let xr = (in_r * drive).tanh() * 1.35;
        let bw = band_weights.copied().unwrap_or([1.0, 1.0, 1.0, 1.0]);

        let mut f_m = [0.0_f64; NUM_PARTIALS];
        for i in 0..NUM_PARTIALS {
            let cluster = i / 16;
            f_m[i] = (self.active.input_gain_l[i] * xl + self.active.input_gain_r[i] * xr)
                * bw[cluster];
        }
        self.active.step_forcing(&f_m, track_energy)?;
        let (al, ar) = self.active.readout_stereo(spread, brightness);

        if let Some(ref mut inc) = self.incoming {
            let mut f_inc = [0.0_f64; NUM_PARTIALS];
            for i in 0..NUM_PARTIALS {
                let cluster = i / 16;
                f_inc[i] =
                    (inc.input_gain_l[i] * xl + inc.input_gain_r[i] * xr) * bw[cluster];
            }
            inc.step_forcing(&f_inc, track_energy)?;
            let (bl, br) = inc.readout_stereo(spread, brightness);

            self.fade_pos += 1;
            let t = (self.fade_pos as f64 / self.fade_len.max(1) as f64).clamp(0.0, 1.0);
            // Smooth equal-power cosine crossfade
            let w_new = 0.5 * (1.0 - (PI * t).cos());
            let w_old = 1.0 - w_new;
            let out = (al * w_old + bl * w_new, ar * w_old + br * w_new);
            if self.fade_pos >= self.fade_len {
                if let Some(done) = self.incoming.take() {
                    self.active = done;
                }
                self.fade_pos = 0;
                self.fade_len = 0;
            }
            Ok(out)
        } else {
            Ok((al, ar))
        }
    }

    pub fn diagnostics(&self) -> NetworkDiagnostics {
        self.active.diagnostics(self.topology_work_total)
    }

    /// Spectral brightness centroid of the 16 modal energy bands in `[0, 1]`.
    pub fn spectral_brightness_norm(&self) -> f32 {
        let bands = self.active.band_energies_16();
        let mut total = 0.0_f64;
        let mut weighted = 0.0_f64;
        for (i, &e) in bands.iter().enumerate() {
            let ef = f64::from(e.max(0.0));
            total += ef;
            weighted += ef * (i as f64 / 15.0);
        }
        if total > 1e-18 {
            (weighted / total).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    /// Fill 20 standard network observations:
    /// `[band_energy_00..15, total_mech_energy, spectral_brightness, high_band_ratio, max_residual]`.
    pub fn fill_observations(&self, dst: &mut [f32]) {
        let bands = self.active.band_energies_16();
        for i in 0..16.min(dst.len()) {
            dst[i] = bands[i];
        }
        let total = self.active.mechanical_energy();
        if dst.len() > 16 {
            dst[16] = total as f32;
        }
        if dst.len() > 17 {
            dst[17] = self.spectral_brightness_norm();
        }
        if dst.len() > 18 {
            let high: f32 = bands[8..16].iter().sum();
            let all: f32 = bands.iter().sum();
            dst[18] = if all > 1e-12 {
                (high / all).clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
        if dst.len() > 19 {
            dst[19] = self.active.max_step_energy_residual as f32;
        }
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "active": self.active.snapshot(),
            "incoming": self.incoming.as_ref().map(|c| c.snapshot()),
            "fade_pos": self.fade_pos,
            "fade_len": self.fade_len,
            "topology_work_total_bits": f64_bits(self.topology_work_total),
        })
    }

    pub fn restore(&mut self, state: &Value) -> Result<()> {
        self.active = PartialNetworkCore::restore_from_snapshot(
            state.get("active").ok_or("missing network.active")?,
        )?;
        self.incoming = match state.get("incoming") {
            Some(v) if !v.is_null() => Some(PartialNetworkCore::restore_from_snapshot(v)?),
            _ => None,
        };
        self.fade_pos = state
            .get("fade_pos")
            .and_then(|v| v.as_u64())
            .and_then(|v| usize::try_from(v).ok())
            .ok_or("missing network.fade_pos")?;
        self.fade_len = state
            .get("fade_len")
            .and_then(|v| v.as_u64())
            .and_then(|v| usize::try_from(v).ok())
            .ok_or("missing network.fade_len")?;
        self.topology_work_total = f64_from_bits_field(state, "topology_work_total_bits")?;
        Ok(())
    }
}

/// Configuration JSON accepted by `ember.partial_network` nodes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PartialNetworkConfig {
    #[serde(default)]
    pub genome: Option<EmberGenome>,
    #[serde(default)]
    pub base_hz: Option<f64>,
    #[serde(default)]
    pub track_energy: Option<bool>,
}

/// Modular runtime adapter exposing `PartialNetwork` as `ember.partial_network`.
pub struct EmberPartialNetworkModule {
    desc: ModuleDescriptor,
    obs_spec: Vec<ObservationSpec>,
    net: PartialNetwork,
    track_energy: bool,
    // Params: [drive, spread, brightness, wet_gain]
    p: [f32; 4],
    smooth_energy: f32,
    smooth_bright: f32,
}

impl EmberPartialNetworkModule {
    pub fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "ember.partial_network".into(),
            category: ModuleCategory::Ember,
            description: "64-partial graph-Laplacian coupled resonator network using exact implicit midpoint + cached Cholesky64".into(),
            inputs: vec![
                PortSpec::audio_in_role("in_l", PortRole::AudioLeft, Some("in"), true, "Left audio excitation"),
                PortSpec::audio_in_role("in_r", PortRole::AudioRight, Some("in"), false, "Right audio excitation"),
                PortSpec::control_in_role("drive_mod", PortRole::Normalized, false, 0.0, "Excitation drive modulation [-1, 1]"),
                PortSpec::control_in_role("spread_mod", PortRole::Normalized, false, 0.0, "Stereo spread modulation [-1, 1]"),
                PortSpec::control_in_role("brightness_mod", PortRole::Normalized, false, 0.0, "Modal readout brightness modulation [-1, 1]"),
                PortSpec::control_in_role("memory_mod", PortRole::Energy, false, 0.0, "Low-register sympathetic memory excitation modulation [0, 1]"),
            ],
            outputs: vec![
                PortSpec::out_role("out_l", SignalDomain::Audio, PortRole::AudioLeft, Some("out"), "Left resonator audio output"),
                PortSpec::out_role("out_r", SignalDomain::Audio, PortRole::AudioRight, Some("out"), "Right resonator audio output"),
                PortSpec::out_role("energy", SignalDomain::Control, PortRole::Energy, None, "Normalized mechanical energy readout [0, 1]"),
                PortSpec::out_role("brightness", SignalDomain::Control, PortRole::Normalized, None, "Modal spectral brightness readout [0, 1]"),
            ],
            params: vec![
                ParamSpec::float("drive", "x", 0.05, 4.0, 1.0, ParamScale::Linear, true, true, 0.12, ModulationRate::Control, "Excitation input drive"),
                ParamSpec::float("spread", "ratio", 0.0, 1.0, 0.65, ParamScale::Linear, true, true, 0.08, ModulationRate::Control, "Stereo modal spread"),
                ParamSpec::float("brightness", "ratio", 0.0, 1.0, 0.50, ParamScale::Linear, true, true, 0.08, ModulationRate::Control, "Upper-partial readout tilt"),
                ParamSpec::float("wet_gain", "x", 0.0, 2.5, 0.72, ParamScale::Linear, false, true, 0.08, ModulationRate::Control, "Output gain"),
            ],
            cost: CostEstimate {
                cpu_units: 36,
                memory_bytes: 98_304,
            },
            is_causal_delay: false,
        }
    }

    pub fn preflight_cost(config: &Value) -> Result<CostEstimate> {
        let cfg: PartialNetworkConfig = if config.is_null() || config == &json!({}) {
            PartialNetworkConfig {
                genome: None,
                base_hz: None,
                track_energy: None,
            }
        } else {
            serde_json::from_value(config.clone())?
        };
        let edges = if let Some(ref g) = cfg.genome {
            g.validate()?;
            g.partial_edges.len()
        } else {
            EmberGenome::reference_coupled_l0().partial_edges.len()
        };
        Ok(CostEstimate {
            cpu_units: 24 + (edges as u32 / 8),
            memory_bytes: std::mem::size_of::<Self>() + edges * 32,
        })
    }

    fn build_obs_spec() -> Vec<ObservationSpec> {
        let mut specs = Vec::with_capacity(20);
        for i in 0..16 {
            specs.push(ObservationSpec {
                name: format!("band_energy_{i:02}"),
                unit: "mech_e".into(),
                min: 0.0,
                max: 500.0,
            });
        }
        specs.push(ObservationSpec {
            name: "total_mech_energy".into(),
            unit: "mech_e".into(),
            min: 0.0,
            max: 5000.0,
        });
        specs.push(ObservationSpec {
            name: "spectral_brightness".into(),
            unit: "norm".into(),
            min: 0.0,
            max: 1.0,
        });
        specs.push(ObservationSpec {
            name: "high_band_ratio".into(),
            unit: "norm".into(),
            min: 0.0,
            max: 1.0,
        });
        specs.push(ObservationSpec {
            name: "max_energy_residual".into(),
            unit: "mech_e".into(),
            min: 0.0,
            max: 1.0,
        });
        specs
    }

    pub fn create_ctx(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let _preflight = Self::preflight_cost(ctx.config)?;
        let desc = Self::desc();
        let p = [
            param_or_default(ctx.params, &desc.params[0])?,
            param_or_default(ctx.params, &desc.params[1])?,
            param_or_default(ctx.params, &desc.params[2])?,
            param_or_default(ctx.params, &desc.params[3])?,
        ];
        let cfg: PartialNetworkConfig = if ctx.config.is_null() || ctx.config == &json!({}) {
            PartialNetworkConfig {
                genome: None,
                base_hz: None,
                track_energy: None,
            }
        } else {
            serde_json::from_value(ctx.config.clone())?
        };
        let genome = cfg
            .genome
            .unwrap_or_else(EmberGenome::reference_coupled_l0);
        let base_hz = cfg.base_hz.unwrap_or(110.0);
        let track_energy = cfg.track_energy.unwrap_or(false);
        let net = PartialNetwork::from_genome(ctx.rate, base_hz, &genome)?;

        Ok(Box::new(Self {
            desc,
            obs_spec: Self::build_obs_spec(),
            net,
            track_energy,
            p,
            smooth_energy: 0.0,
            smooth_bright: 0.0,
        }))
    }
}

impl Module for EmberPartialNetworkModule {
    fn descriptor(&self) -> ModuleDescriptor {
        self.desc.clone()
    }

    fn set_param(&mut self, name: &str, value: f32) -> Result<()> {
        let idx = self
            .desc
            .params
            .iter()
            .position(|sp| sp.name == name)
            .ok_or_else(|| format!("unknown parameter '{name}' for ember.partial_network"))?;
        self.desc.params[idx].validate_value(value)?;
        self.p[idx] = value;
        Ok(())
    }

    fn params(&self) -> BTreeMap<String, f32> {
        self.desc
            .params
            .iter()
            .enumerate()
            .map(|(i, sp)| (sp.name.clone(), self.p[i]))
            .collect()
    }

    fn runtime_cost(&self) -> CostEstimate {
        let factor_bytes = NUM_PARTIALS * NUM_PARTIALS * std::mem::size_of::<f64>()
            * if self.net.incoming.is_some() { 2 } else { 1 };
        CostEstimate {
            cpu_units: 24 + (self.net.active.edges.len() as u32 / 8),
            memory_bytes: std::mem::size_of::<Self>() + factor_bytes + self.net.active.edges.len() * 32,
        }
    }

    fn observation_spec(&self) -> &[ObservationSpec] {
        &self.obs_spec
    }

    fn observe(&self, dst: &mut [f32]) {
        self.net.fill_observations(dst);
    }

    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (in_l, in_r, drive_mod, spread_mod, bright_mod, mem_mod) = (
            inputs[0], inputs[1], inputs[2], inputs[3], inputs[4], inputs[5],
        );
        let (out_l, rest) = outputs.split_at_mut(1);
        let (out_r, rest) = rest.split_at_mut(1);
        let (out_e, out_b) = rest.split_at_mut(1);

        let sr = f64::from(self.net.active.rate);
        let alpha = (1.0 - (-1.0 / (0.030 * sr)).exp()) as f32;
        let wet = f64::from(self.p[3]);

        for i in 0..len {
            let drive =
                (f64::from(self.p[0]) * (1.0 + 0.65 * f64::from(drive_mod[i].clamp(-1.0, 1.0))))
                    .clamp(0.05, 5.0);
            let spread = (f64::from(self.p[1]) + 0.45 * f64::from(spread_mod[i])).clamp(0.0, 1.0);
            let bright = (f64::from(self.p[2]) + 0.45 * f64::from(bright_mod[i])).clamp(0.0, 1.0);
            let mem = f64::from(mem_mod[i].clamp(0.0, 1.0));
            // Low-register thermal memory sympathetically biases upper-mid and shimmer clusters
            let bw = [
                1.0 + 0.35 * mem,
                1.0 + 0.65 * mem,
                1.0 + 0.95 * mem,
                0.85 + 1.15 * mem,
            ];
            let (sl, sr_out) = self.net.step_audio_sample(
                f64::from(in_l[i]),
                f64::from(in_r[i]),
                drive,
                spread,
                bright,
                Some(&bw),
                self.track_energy,
            )?;
            out_l[0][i] = (sl * wet).tanh() as f32;
            out_r[0][i] = (sr_out * wet).tanh() as f32;

            let e = self.net.active.mechanical_energy();
            let e_norm = (e / (e + 12.0)) as f32;
            let b_norm = self.net.spectral_brightness_norm();
            self.smooth_energy += alpha * (e_norm - self.smooth_energy);
            self.smooth_bright += alpha * (b_norm - self.smooth_bright);
            out_e[0][i] = self.smooth_energy;
            out_b[0][i] = self.smooth_bright;
        }
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        json!({
            "net": self.net.snapshot(),
            "smooth_energy_bits": f32_bits(self.smooth_energy),
            "smooth_bright_bits": f32_bits(self.smooth_bright),
        })
    }

    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.net
            .restore(state.get("net").ok_or("missing partial_network.net")?)?;
        self.smooth_energy = f32_from_bits_field(state, "smooth_energy_bits")?;
        self.smooth_bright = f32_from_bits_field(state, "smooth_bright_bits")?;
        Ok(())
    }
}

pub fn register_network_module(reg: &mut ModuleRegistry) -> Result<()> {
    reg.register_with_context(
        EmberPartialNetworkModule::desc(),
        EmberPartialNetworkModule::create_ctx,
    )
}
