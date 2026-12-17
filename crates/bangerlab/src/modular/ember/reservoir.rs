//! EMBER-01: Coupled Thermodynamic Energy Reservoirs (`ember.reservoir`).
//!
//! Implements 16 coupled energy reservoirs integrated in `f64` via exact
//! 6-stage symmetric Strang splitting of individually exact subflows:
//!   1. Injection (h/2)
//!   2. Dissipation (h/2) via `exp_m1`
//!   3. Pairwise exchange (h/2), canonical ascending edge order
//!   4. Pairwise exchange (h/2), canonical descending edge order
//!   5. Dissipation (h/2)
//!   6. Injection (h/2)
//!
//! Uses Kahan compensated summation in `EnergyLedger` with zero silent
//! clamping or renormalization, keeping reservoir energy strictly distinct
//! from acoustic energy.

use super::{
    canonicalize_edges, weighted_degrees, AbsoluteFrameClock, EmberGenome, KahanSum, WeightedEdge,
    DEFAULT_CONTROL_HZ, MAX_RESERVOIR_DEGREE, MAX_RESERVOIR_EDGES, NUM_RESERVOIRS,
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
use std::collections::BTreeMap;

const LN_16: f64 = 2.7725887222397812; // ln(16.0)

/// Cumulative per-reservoir accounting entry.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReservoirLedgerEntry {
    pub initial: f64,
    pub stored: f64,
    pub injected: KahanSum,
    pub transferred_in: KahanSum,
    pub transferred_out: KahanSum,
    pub dissipated: KahanSum,
}

impl ReservoirLedgerEntry {
    pub fn residual(&self) -> f64 {
        self.stored - self.initial - self.injected.value() + self.dissipated.value()
            - self.transferred_in.value()
            + self.transferred_out.value()
    }

    fn snapshot(&self) -> Value {
        json!({
            "initial_bits": f64_bits(self.initial),
            "stored_bits": f64_bits(self.stored),
            "injected": self.injected.snapshot(),
            "transferred_in": self.transferred_in.snapshot(),
            "transferred_out": self.transferred_out.snapshot(),
            "dissipated": self.dissipated.snapshot(),
        })
    }

    fn restore(v: &Value) -> Result<Self> {
        Ok(Self {
            initial: f64_from_bits_field(v, "initial_bits")?,
            stored: f64_from_bits_field(v, "stored_bits")?,
            injected: KahanSum::restore(v.get("injected").ok_or("missing ledger.injected")?)?,
            transferred_in: KahanSum::restore(
                v.get("transferred_in").ok_or("missing ledger.transferred_in")?,
            )?,
            transferred_out: KahanSum::restore(
                v.get("transferred_out").ok_or("missing ledger.transferred_out")?,
            )?,
            dissipated: KahanSum::restore(v.get("dissipated").ok_or("missing ledger.dissipated")?)?,
        })
    }
}

/// Explicit global energy ledger summary (distinct from acoustic energy).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EnergyLedger {
    pub stored: f64,
    pub initial: f64,
    pub injected: f64,
    pub transferred_in: f64,
    pub transferred_out: f64,
    pub dissipated: f64,
    pub residual: f64,
    pub max_node_residual: f64,
    pub normalized_residual: f64,
    pub min_energy: f64,
    pub max_energy: f64,
}

/// Core 16-node coupled thermodynamic energy reservoir bank in `f64`.
#[derive(Clone, Debug)]
pub struct EnergyReservoirBank {
    pub energy: [f64; NUM_RESERVOIRS],
    pub damping: [f64; NUM_RESERVOIRS],
    pub edges: Vec<WeightedEdge>,
    pub norm_edge_weights: Vec<f64>,
    pub max_weighted_degree: f64,
    pub exchange_rate: f64,
    pub e_ref: f64,
    pub entropy_floor: f64,
    pub ledger: [ReservoirLedgerEntry; NUM_RESERVOIRS],
    pub last_exchange_activity: f64,
    pub last_dissipation_rate: f64,
    pub step_count: u64,
    pub min_energy_seen: f64,
    pub max_energy_seen: f64,
}

impl EnergyReservoirBank {
    pub fn new(
        initial_energy: [f64; NUM_RESERVOIRS],
        damping: [f64; NUM_RESERVOIRS],
        edges: &[WeightedEdge],
        exchange_rate: f64,
        e_ref: f64,
    ) -> Result<Self> {
        let canonical = canonicalize_edges(
            edges,
            NUM_RESERVOIRS,
            MAX_RESERVOIR_EDGES,
            MAX_RESERVOIR_DEGREE,
        )?;
        require(
            exchange_rate.is_finite() && exchange_rate >= 0.0,
            format!("invalid exchange_rate {exchange_rate}"),
        )?;
        require(
            e_ref.is_finite() && e_ref > 0.0,
            format!("invalid e_ref {e_ref}"),
        )?;
        for i in 0..NUM_RESERVOIRS {
            require(
                initial_energy[i].is_finite() && initial_energy[i] >= 0.0,
                format!("initial reservoir energy[{i}] must be finite and >= 0"),
            )?;
            require(
                damping[i].is_finite() && damping[i] >= 0.0,
                format!("reservoir damping[{i}] must be finite and >= 0"),
            )?;
        }
        let (_deg, max_deg) = weighted_degrees(&canonical, NUM_RESERVOIRS);
        let scale = if max_deg > 1e-12 { 1.0 / max_deg } else { 1.0 };
        let norm_edge_weights = canonical.iter().map(|e| f64::from(e.weight) * scale).collect();

        let mut ledger = [ReservoirLedgerEntry::default(); NUM_RESERVOIRS];
        let mut min_e = f64::INFINITY;
        let mut max_e = 0.0_f64;
        for i in 0..NUM_RESERVOIRS {
            ledger[i].initial = initial_energy[i];
            ledger[i].stored = initial_energy[i];
            min_e = min_e.min(initial_energy[i]);
            max_e = max_e.max(initial_energy[i]);
        }

        Ok(Self {
            energy: initial_energy,
            damping,
            edges: canonical,
            norm_edge_weights,
            max_weighted_degree: max_deg,
            exchange_rate,
            e_ref,
            entropy_floor: 1e-12,
            ledger,
            last_exchange_activity: 0.0,
            last_dissipation_rate: 0.0,
            step_count: 0,
            min_energy_seen: min_e,
            max_energy_seen: max_e,
        })
    }

    pub fn from_genome(genome: &EmberGenome, initial_energy: [f64; NUM_RESERVOIRS]) -> Result<Self> {
        genome.validate()?;
        let mut damping = [0.0_f64; NUM_RESERVOIRS];
        for (i, d) in damping.iter_mut().enumerate() {
            let frac = i as f64 / (NUM_RESERVOIRS - 1) as f64;
            // Slow multi-second thermal memory in low reservoirs (0..3), quicker decay in upper reservoirs
            // so earlier piano strikes leave an unmistakable memory trace after direct sound fades.
            *d = f64::from(genome.damping_base) * (0.12 + 0.24 * frac)
                + f64::from(genome.damping_slope) * 0.03 * frac * frac;
        }
        Self::new(
            initial_energy,
            damping,
            &genome.reservoir_edges,
            f64::from(genome.reservoir_rate),
            0.18,
        )
    }

    /// Update topology edges while preserving stored energies and ledger history.
    pub fn set_edges(&mut self, edges: &[WeightedEdge]) -> Result<()> {
        let canonical = canonicalize_edges(
            edges,
            NUM_RESERVOIRS,
            MAX_RESERVOIR_EDGES,
            MAX_RESERVOIR_DEGREE,
        )?;
        let (_deg, max_deg) = weighted_degrees(&canonical, NUM_RESERVOIRS);
        let scale = if max_deg > 1e-12 { 1.0 / max_deg } else { 1.0 };
        self.norm_edge_weights = canonical.iter().map(|e| f64::from(e.weight) * scale).collect();
        self.edges = canonical;
        self.max_weighted_degree = max_deg;
        Ok(())
    }

    /// Execute one exact 6-stage Strang-split thermodynamic step over timestep `dt`.
    pub fn step(
        &mut self,
        dt: f64,
        power: &[f64; NUM_RESERVOIRS],
        damping_scale: f64,
        rate_scale: f64,
    ) -> Result<()> {
        require(dt.is_finite() && dt > 0.0, format!("invalid reservoir dt {dt}"))?;
        require(
            damping_scale.is_finite() && damping_scale >= 0.0,
            format!("invalid damping_scale {damping_scale}"),
        )?;
        require(
            rate_scale.is_finite() && rate_scale >= 0.0,
            format!("invalid rate_scale {rate_scale}"),
        )?;
        for (i, &p) in power.iter().enumerate() {
            require(
                p.is_finite() && p >= 0.0,
                format!("reservoir injection power[{i}] = {p} must be finite and >= 0"),
            )?;
        }

        let s = 0.5 * dt;
        let eff_rate = self.exchange_rate * rate_scale;
        let mut step_dissipated = 0.0_f64;
        let mut step_exchange_abs = 0.0_f64;

        // 1. Injection (s)
        for i in 0..NUM_RESERVOIRS {
            let inj = power[i] * s;
            self.energy[i] += inj;
            self.ledger[i].injected.add(inj);
        }

        // 2. Dissipation (s) using exp_m1
        for i in 0..NUM_RESERVOIRS {
            let gamma = self.damping[i] * damping_scale;
            if gamma > 0.0 {
                let lost = self.energy[i] * -(-gamma * s).exp_m1();
                self.energy[i] -= lost;
                self.ledger[i].dissipated.add(lost);
                step_dissipated += lost;
            }
        }

        // 3. Pairwise exchange (s), canonical ascending edge order
        for (idx, e) in self.edges.iter().enumerate() {
            let k = self.norm_edge_weights[idx] * eff_rate;
            if k > 0.0 {
                let fraction = -0.5 * (-2.0 * k * s).exp_m1();
                let a = usize::from(e.a);
                let b = usize::from(e.b);
                let transfer = fraction * (self.energy[a] - self.energy[b]);
                self.energy[a] -= transfer;
                self.energy[b] += transfer;
                if transfer >= 0.0 {
                    self.ledger[a].transferred_out.add(transfer);
                    self.ledger[b].transferred_in.add(transfer);
                } else {
                    let mag = -transfer;
                    self.ledger[b].transferred_out.add(mag);
                    self.ledger[a].transferred_in.add(mag);
                }
                step_exchange_abs += transfer.abs();
            }
        }

        // 4. Pairwise exchange (s), canonical descending edge order
        for (idx, e) in self.edges.iter().enumerate().rev() {
            let k = self.norm_edge_weights[idx] * eff_rate;
            if k > 0.0 {
                let fraction = -0.5 * (-2.0 * k * s).exp_m1();
                let a = usize::from(e.a);
                let b = usize::from(e.b);
                let transfer = fraction * (self.energy[a] - self.energy[b]);
                self.energy[a] -= transfer;
                self.energy[b] += transfer;
                if transfer >= 0.0 {
                    self.ledger[a].transferred_out.add(transfer);
                    self.ledger[b].transferred_in.add(transfer);
                } else {
                    let mag = -transfer;
                    self.ledger[b].transferred_out.add(mag);
                    self.ledger[a].transferred_in.add(mag);
                }
                step_exchange_abs += transfer.abs();
            }
        }

        // 5. Dissipation (s)
        for i in 0..NUM_RESERVOIRS {
            let gamma = self.damping[i] * damping_scale;
            if gamma > 0.0 {
                let lost = self.energy[i] * -(-gamma * s).exp_m1();
                self.energy[i] -= lost;
                self.ledger[i].dissipated.add(lost);
                step_dissipated += lost;
            }
        }

        // 6. Injection (s)
        for i in 0..NUM_RESERVOIRS {
            let inj = power[i] * s;
            self.energy[i] += inj;
            self.ledger[i].injected.add(inj);
        }

        // Verify invariants strictly (no silent clamping!)
        for i in 0..NUM_RESERVOIRS {
            require(
                self.energy[i].is_finite() && self.energy[i] >= 0.0,
                format!("reservoir energy[{i}] violated nonnegativity/finiteness: {}", self.energy[i]),
            )?;
            self.ledger[i].stored = self.energy[i];
            self.min_energy_seen = self.min_energy_seen.min(self.energy[i]);
            self.max_energy_seen = self.max_energy_seen.max(self.energy[i]);
        }

        self.last_exchange_activity = step_exchange_abs / dt;
        self.last_dissipation_rate = step_dissipated / dt;
        self.step_count += 1;
        Ok(())
    }

    pub fn total_energy(&self) -> f64 {
        let mut acc = KahanSum::default();
        for &e in &self.energy {
            acc.add(e);
        }
        acc.value()
    }

    /// Normalized activation `a_i = E_i / (E_i + E_ref)` in `[0, 1)`.
    pub fn activations(&self) -> [f32; NUM_RESERVOIRS] {
        let mut out = [0.0_f32; NUM_RESERVOIRS];
        for i in 0..NUM_RESERVOIRS {
            out[i] = (self.energy[i] / (self.energy[i] + self.e_ref)) as f32;
        }
        out
    }

    /// Normalized Shannon entropy `H = -sum(p_i ln p_i) / ln(16)` in `[0, 1]`.
    pub fn entropy(&self) -> f64 {
        let total = self.total_energy();
        if total < self.entropy_floor {
            return 0.0;
        }
        let inv = 1.0 / total;
        let mut h = 0.0_f64;
        for &e in &self.energy {
            if e > 0.0 {
                let p = e * inv;
                h -= p * p.ln();
            }
        }
        (h / LN_16).clamp(0.0, 1.0)
    }

    /// Localization index `1 - H` in `[0, 1]` (0 when empty).
    pub fn localization(&self) -> f64 {
        if self.total_energy() < self.entropy_floor {
            0.0
        } else {
            1.0 - self.entropy()
        }
    }

    pub fn ledger_summary(&self) -> EnergyLedger {
        let mut stored = KahanSum::default();
        let mut initial = KahanSum::default();
        let mut injected = KahanSum::default();
        let mut transferred_in = KahanSum::default();
        let mut transferred_out = KahanSum::default();
        let mut dissipated = KahanSum::default();
        let mut max_node_res = 0.0_f64;

        for entry in &self.ledger {
            stored.add(entry.stored);
            initial.add(entry.initial);
            injected.add(entry.injected.value());
            transferred_in.add(entry.transferred_in.value());
            transferred_out.add(entry.transferred_out.value());
            dissipated.add(entry.dissipated.value());
            max_node_res = max_node_res.max(entry.residual().abs());
        }
        let residual = stored.value() - initial.value() - injected.value() + dissipated.value();
        let scale = initial
            .value()
            .abs()
            .max(injected.value().abs())
            .max(stored.value().abs())
            .max(1.0);
        EnergyLedger {
            stored: stored.value(),
            initial: initial.value(),
            injected: injected.value(),
            transferred_in: transferred_in.value(),
            transferred_out: transferred_out.value(),
            dissipated: dissipated.value(),
            residual,
            max_node_residual: max_node_res,
            normalized_residual: residual.abs() / scale,
            min_energy: self.min_energy_seen,
            max_energy: self.max_energy_seen,
        }
    }

    /// Fill the 20 standard reservoir observations:
    /// `[energy_00..energy_15, total_energy, entropy, exchange_activity, dissipation_rate]`.
    pub fn fill_observations(&self, dst: &mut [f32]) {
        for i in 0..NUM_RESERVOIRS.min(dst.len()) {
            dst[i] = self.energy[i] as f32;
        }
        if dst.len() > 16 {
            dst[16] = self.total_energy() as f32;
        }
        if dst.len() > 17 {
            dst[17] = self.entropy() as f32;
        }
        if dst.len() > 18 {
            dst[18] = self.last_exchange_activity as f32;
        }
        if dst.len() > 19 {
            dst[19] = self.last_dissipation_rate as f32;
        }
    }

    pub fn snapshot(&self) -> Value {
        let edges_bits: Vec<[u64; 3]> = self
            .edges
            .iter()
            .map(|e| [u64::from(e.a), u64::from(e.b), f32_bits(e.weight)])
            .collect();
        json!({
            "energy_bits": f64_vec_bits(&self.energy),
            "damping_bits": f64_vec_bits(&self.damping),
            "edges_bits": edges_bits,
            "exchange_rate_bits": f64_bits(self.exchange_rate),
            "e_ref_bits": f64_bits(self.e_ref),
            "entropy_floor_bits": f64_bits(self.entropy_floor),
            "ledger": self.ledger.iter().map(|l| l.snapshot()).collect::<Vec<_>>(),
            "last_exchange_activity_bits": f64_bits(self.last_exchange_activity),
            "last_dissipation_rate_bits": f64_bits(self.last_dissipation_rate),
            "step_count": self.step_count,
            "min_energy_seen_bits": f64_bits(self.min_energy_seen),
            "max_energy_seen_bits": f64_bits(self.max_energy_seen),
        })
    }

    pub fn restore(&mut self, state: &Value) -> Result<()> {
        let energy = f64_vec_from_bits_field(state, "energy_bits")?;
        let damping = f64_vec_from_bits_field(state, "damping_bits")?;
        require(
            energy.len() == NUM_RESERVOIRS && damping.len() == NUM_RESERVOIRS,
            "invalid restored reservoir array length",
        )?;
        let edges_arr = state
            .get("edges_bits")
            .and_then(|v| v.as_array())
            .ok_or("missing reservoir edges_bits")?;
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
        self.set_edges(&edges)?;
        for i in 0..NUM_RESERVOIRS {
            require(energy[i] >= 0.0 && damping[i] >= 0.0, "negative restored reservoir state")?;
            self.energy[i] = energy[i];
            self.damping[i] = damping[i];
        }
        self.exchange_rate = f64_from_bits_field(state, "exchange_rate_bits")?;
        self.e_ref = f64_from_bits_field(state, "e_ref_bits")?;
        self.entropy_floor = f64_from_bits_field(state, "entropy_floor_bits")?;
        let ledger_arr = state
            .get("ledger")
            .and_then(|v| v.as_array())
            .ok_or("missing reservoir ledger")?;
        require(
            ledger_arr.len() == NUM_RESERVOIRS,
            "invalid restored reservoir ledger length",
        )?;
        for (i, item) in ledger_arr.iter().enumerate() {
            self.ledger[i] = ReservoirLedgerEntry::restore(item)?;
        }
        self.last_exchange_activity = f64_from_bits_field(state, "last_exchange_activity_bits")?;
        self.last_dissipation_rate = f64_from_bits_field(state, "last_dissipation_rate_bits")?;
        self.step_count = state
            .get("step_count")
            .and_then(|v| v.as_u64())
            .ok_or("missing reservoir step_count")?;
        self.min_energy_seen = f64_from_bits_field(state, "min_energy_seen_bits")?;
        self.max_energy_seen = f64_from_bits_field(state, "max_energy_seen_bits")?;
        Ok(())
    }
}

/// Configuration JSON accepted by `ember.reservoir` nodes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReservoirModuleConfig {
    #[serde(default)]
    pub edges: Option<Vec<WeightedEdge>>,
    #[serde(default)]
    pub control_hz: Option<u32>,
    #[serde(default)]
    pub damping_base: Option<f32>,
    #[serde(default)]
    pub damping_slope: Option<f32>,
    #[serde(default)]
    pub e_ref: Option<f64>,
}

/// Modular runtime adapter exposing `EnergyReservoirBank` as `ember.reservoir`.
pub struct EmberReservoirModule {
    desc: ModuleDescriptor,
    obs_spec: Vec<ObservationSpec>,
    clock: AbsoluteFrameClock,
    bank: EnergyReservoirBank,
    // Params: [injection_gain, exchange_rate, damping_scale, smooth_ms]
    p: [f32; 4],
    // Causal interval accumulators (populated over interval t, injected on tick t+1)
    accum_low: f64,
    accum_mid: f64,
    accum_high: f64,
    accum_diff: f64,
    accum_count: u64,
    // Simple 1-pole band-splitting states on excitation audio (strictly causal)
    lp_low: f64,
    lp_mid: f64,
    // Smoothed musical control outputs (20-100 ms smoothing per Astra)
    smooth_act: f32,
    smooth_entropy: f32,
    smooth_flux: f32,
    smooth_mem_low: f32,
}

impl EmberReservoirModule {
    pub fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "ember.reservoir".into(),
            category: ModuleCategory::Ember,
            description: "16-node coupled thermodynamic energy reservoir bank with exact Strang-split pairwise exchange and explicit energy ledger".into(),
            inputs: vec![
                PortSpec::audio_in_role("excite_l", PortRole::AudioLeft, Some("excite"), false, "Left audio excitation feeding reservoirs"),
                PortSpec::audio_in_role("excite_r", PortRole::AudioRight, Some("excite"), false, "Right audio excitation feeding reservoirs"),
                PortSpec::control_in_role("rate_mod", PortRole::Normalized, false, 0.0, "Exchange rate modulation [-1, 1]"),
                PortSpec::control_in_role("damp_mod", PortRole::Normalized, false, 0.0, "Damping scale modulation [-1, 1]"),
            ],
            outputs: vec![
                PortSpec::out_role("activation", SignalDomain::Control, PortRole::Energy, None, "Smoothed global normalized reservoir activation [0, 1]"),
                PortSpec::out_role("entropy", SignalDomain::Control, PortRole::Normalized, None, "Smoothed normalized reservoir distribution entropy [0, 1]"),
                PortSpec::out_role("flux", SignalDomain::Control, PortRole::Normalized, None, "Smoothed inter-reservoir exchange activity [0, 1]"),
                PortSpec::out_role("memory_low", SignalDomain::Control, PortRole::Energy, None, "Smoothed low-register thermal memory activation [0, 1]"),
            ],
            params: vec![
                ParamSpec::float("injection_gain", "x", 0.0, 8.0, 1.25, ParamScale::Linear, false, true, 0.15, ModulationRate::Control, "Excitation-to-reservoir injection scale"),
                ParamSpec::float("exchange_rate", "1/s", 0.0, 16.0, 3.2, ParamScale::Linear, true, true, 0.35, ModulationRate::Control, "Base pairwise energy exchange rate"),
                ParamSpec::float("damping_scale", "x", 0.0, 4.0, 1.0, ParamScale::Linear, true, true, 0.12, ModulationRate::Control, "Global reservoir dissipation multiplier"),
                ParamSpec::float("smooth_ms", "ms", 10.0, 150.0, 45.0, ParamScale::Linear, false, true, 5.0, ModulationRate::Event, "Output control smoothing time constant"),
            ],
            cost: CostEstimate {
                cpu_units: 8,
                memory_bytes: 8_192,
            },
            is_causal_delay: false,
        }
    }

    pub fn preflight_cost(config: &Value) -> Result<CostEstimate> {
        let cfg: ReservoirModuleConfig = if config.is_null() || config == &json!({}) {
            ReservoirModuleConfig {
                edges: None,
                control_hz: None,
                damping_base: None,
                damping_slope: None,
                e_ref: None,
            }
        } else {
            serde_json::from_value(config.clone())?
        };
        if let Some(ref edges) = cfg.edges {
            let _ = canonicalize_edges(
                edges,
                NUM_RESERVOIRS,
                MAX_RESERVOIR_EDGES,
                MAX_RESERVOIR_DEGREE,
            )?;
        }
        let edge_count = cfg.edges.as_ref().map(|e| e.len()).unwrap_or(20);
        Ok(CostEstimate {
            cpu_units: 6 + (edge_count as u32 / 8),
            memory_bytes: std::mem::size_of::<Self>() + edge_count * 32,
        })
    }

    fn build_obs_spec() -> Vec<ObservationSpec> {
        let mut specs = Vec::with_capacity(20);
        for i in 0..NUM_RESERVOIRS {
            specs.push(ObservationSpec {
                name: format!("energy_{i:02}"),
                unit: "ember_e".into(),
                min: 0.0,
                max: 20.0,
            });
        }
        specs.push(ObservationSpec {
            name: "total_energy".into(),
            unit: "ember_e".into(),
            min: 0.0,
            max: 200.0,
        });
        specs.push(ObservationSpec {
            name: "entropy".into(),
            unit: "norm".into(),
            min: 0.0,
            max: 1.0,
        });
        specs.push(ObservationSpec {
            name: "exchange_activity".into(),
            unit: "ember_e/s".into(),
            min: 0.0,
            max: 50.0,
        });
        specs.push(ObservationSpec {
            name: "dissipation_rate".into(),
            unit: "ember_e/s".into(),
            min: 0.0,
            max: 50.0,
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
        let cfg: ReservoirModuleConfig = if ctx.config.is_null() || ctx.config == &json!({}) {
            ReservoirModuleConfig {
                edges: None,
                control_hz: None,
                damping_base: None,
                damping_slope: None,
                e_ref: None,
            }
        } else {
            serde_json::from_value(ctx.config.clone())?
        };
        let control_hz = cfg.control_hz.unwrap_or(DEFAULT_CONTROL_HZ);
        let clock = AbsoluteFrameClock::from_control_hz(ctx.rate, control_hz)?;

        let mut genome = EmberGenome::reference_coupled_l0();
        if let Some(edges) = cfg.edges {
            genome.reservoir_edges = edges;
        }
        if let Some(db) = cfg.damping_base {
            genome.damping_base = db;
        }
        if let Some(ds) = cfg.damping_slope {
            genome.damping_slope = ds;
        }
        genome.reservoir_rate = p[1];
        let mut bank = EnergyReservoirBank::from_genome(&genome, [0.0; NUM_RESERVOIRS])?;
        if let Some(e_ref) = cfg.e_ref {
            require(e_ref.is_finite() && e_ref > 0.0, "e_ref must be > 0")?;
            bank.e_ref = e_ref;
        }

        Ok(Box::new(Self {
            desc,
            obs_spec: Self::build_obs_spec(),
            clock,
            bank,
            p,
            accum_low: 0.0,
            accum_mid: 0.0,
            accum_high: 0.0,
            accum_diff: 0.0,
            accum_count: 0,
            lp_low: 0.0,
            lp_mid: 0.0,
            smooth_act: 0.0,
            smooth_entropy: 0.0,
            smooth_flux: 0.0,
            smooth_mem_low: 0.0,
        }))
    }
}

impl Module for EmberReservoirModule {
    fn descriptor(&self) -> ModuleDescriptor {
        self.desc.clone()
    }

    fn set_param(&mut self, name: &str, value: f32) -> Result<()> {
        let idx = self
            .desc
            .params
            .iter()
            .position(|sp| sp.name == name)
            .ok_or_else(|| format!("unknown parameter '{name}' for ember.reservoir"))?;
        self.desc.params[idx].validate_value(value)?;
        self.p[idx] = value;
        if idx == 1 {
            self.bank.exchange_rate = f64::from(value);
        }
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
        CostEstimate {
            cpu_units: 6 + (self.bank.edges.len() as u32 / 8),
            memory_bytes: std::mem::size_of::<Self>() + self.bank.edges.len() * 32,
        }
    }

    fn observation_spec(&self) -> &[ObservationSpec] {
        &self.obs_spec
    }

    fn observe(&self, dst: &mut [f32]) {
        self.bank.fill_observations(dst);
    }

    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (ex_l, ex_r, rate_mod, damp_mod) = (inputs[0], inputs[1], inputs[2], inputs[3]);
        let (out_act, rest) = outputs.split_at_mut(1);
        let (out_ent, rest) = rest.split_at_mut(1);
        let (out_flux, out_mem) = rest.split_at_mut(1);

        let sr = f64::from(self.clock.rate);
        let alpha_low = 1.0 - (-2.0 * std::f64::consts::PI * 260.0 / sr).exp();
        let alpha_mid = 1.0 - (-2.0 * std::f64::consts::PI * 1400.0 / sr).exp();
        let smooth_alpha =
            (1.0 - (-1.0 / ((f64::from(self.p[3]) * 0.001) * sr).max(1.0)).exp()) as f32;

        for i in 0..len {
            let l = f64::from(ex_l[i].clamp(-4.0, 4.0));
            let r = f64::from(ex_r[i].clamp(-4.0, 4.0));
            let mono = 0.5 * (l + r);
            let side = 0.5 * (l - r);

            self.lp_low += alpha_low * (mono - self.lp_low);
            self.lp_mid += alpha_mid * (mono - self.lp_mid);
            let low = self.lp_low;
            let mid = self.lp_mid - self.lp_low;
            let high = mono - self.lp_mid;

            self.accum_low += low * low;
            self.accum_mid += mid * mid;
            self.accum_high += high * high;
            self.accum_diff += side * side;
            self.accum_count += 1;

            if self.clock.advance_frame() {
                let inv_n = 1.0 / (self.accum_count.max(1) as f64);
                let e_low = self.accum_low * inv_n;
                let e_mid = self.accum_mid * inv_n;
                let e_high = self.accum_high * inv_n;
                let e_side = self.accum_diff * inv_n;

                self.accum_low = 0.0;
                self.accum_mid = 0.0;
                self.accum_high = 0.0;
                self.accum_diff = 0.0;
                self.accum_count = 0;

                let gain = f64::from(self.p[0]) * 55.0;
                let mut power = [0.0_f64; NUM_RESERVOIRS];
                for r_idx in 0..4 {
                    let w = 0.75 + 0.15 * (r_idx as f64);
                    power[r_idx] = (gain * e_low * w).min(12.0);
                    power[4 + r_idx] = (gain * e_mid * w).min(12.0);
                    power[8 + r_idx] = (gain * e_high * w).min(12.0);
                    power[12 + r_idx] = (gain * (0.5 * e_mid + 1.5 * e_side) * w).min(12.0);
                }

                let eff_rate_scale = (1.0 + 0.75 * f64::from(rate_mod[i].clamp(-1.0, 1.0))).max(0.0);
                let eff_damp_scale =
                    (f64::from(self.p[2]) * (1.0 + 0.65 * f64::from(damp_mod[i].clamp(-1.0, 1.0))))
                        .clamp(0.05, 5.0);
                let dt = self.clock.dt_seconds();
                self.bank.step(dt, &power, eff_damp_scale, eff_rate_scale)?;
            }

            let acts = self.bank.activations();
            let mean_act = acts.iter().sum::<f32>() / (NUM_RESERVOIRS as f32);
            let mem_low = (acts[0] + acts[1] + acts[2] + acts[3]) * 0.25;
            let ent = self.bank.entropy() as f32;
            let flux = (self.bank.last_exchange_activity / (self.bank.last_exchange_activity + 1.2))
                as f32;

            self.smooth_act += smooth_alpha * (mean_act - self.smooth_act);
            self.smooth_entropy += smooth_alpha * (ent - self.smooth_entropy);
            self.smooth_flux += smooth_alpha * (flux - self.smooth_flux);
            self.smooth_mem_low += smooth_alpha * (mem_low - self.smooth_mem_low);

            out_act[0][i] = self.smooth_act;
            out_ent[0][i] = self.smooth_entropy;
            out_flux[0][i] = self.smooth_flux;
            out_mem[0][i] = self.smooth_mem_low;
        }
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        json!({
            "clock": self.clock.snapshot(),
            "bank": self.bank.snapshot(),
            "accum_low_bits": f64_bits(self.accum_low),
            "accum_mid_bits": f64_bits(self.accum_mid),
            "accum_high_bits": f64_bits(self.accum_high),
            "accum_diff_bits": f64_bits(self.accum_diff),
            "accum_count": self.accum_count,
            "lp_low_bits": f64_bits(self.lp_low),
            "lp_mid_bits": f64_bits(self.lp_mid),
            "smooth_act_bits": f32_bits(self.smooth_act),
            "smooth_entropy_bits": f32_bits(self.smooth_entropy),
            "smooth_flux_bits": f32_bits(self.smooth_flux),
            "smooth_mem_low_bits": f32_bits(self.smooth_mem_low),
        })
    }

    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.clock = AbsoluteFrameClock::restore(state.get("clock").ok_or("missing clock")?)?;
        self.bank
            .restore(state.get("bank").ok_or("missing bank")?)?;
        self.accum_low = f64_from_bits_field(state, "accum_low_bits")?;
        self.accum_mid = f64_from_bits_field(state, "accum_mid_bits")?;
        self.accum_high = f64_from_bits_field(state, "accum_high_bits")?;
        self.accum_diff = f64_from_bits_field(state, "accum_diff_bits")?;
        self.accum_count = state
            .get("accum_count")
            .and_then(|v| v.as_u64())
            .ok_or("missing accum_count")?;
        self.lp_low = f64_from_bits_field(state, "lp_low_bits")?;
        self.lp_mid = f64_from_bits_field(state, "lp_mid_bits")?;
        self.smooth_act = f32_from_bits_field(state, "smooth_act_bits")?;
        self.smooth_entropy = f32_from_bits_field(state, "smooth_entropy_bits")?;
        self.smooth_flux = f32_from_bits_field(state, "smooth_flux_bits")?;
        self.smooth_mem_low = f32_from_bits_field(state, "smooth_mem_low_bits")?;
        Ok(())
    }
}

pub fn register_reservoir_module(reg: &mut ModuleRegistry) -> Result<()> {
    reg.register_with_context(EmberReservoirModule::desc(), EmberReservoirModule::create_ctx)
}
