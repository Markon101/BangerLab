//! Project Ember — Phase 2 of BangerLab Genesis II.
//!
//! Strictly separates three layers that are each independently testable,
//! replaceable, and bit-exact checkpointable:
//! 1. Physical sound-producing system (`reservoir`, `network`)
//! 2. Predictive learning & control (`predictor`, `controller`)
//! 3. Evolutionary evaluation & discovery archive (`evolution`, `study`)

pub mod controller;
pub mod ecology;
pub mod evolution;
pub mod network;
pub mod perception;
pub mod predictor;
pub mod reservoir;
pub mod study;

use crate::{
    modular::contract::{f64_bits, f64_from_bits_field, ModuleRegistry, UpdateClock},
    require, Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const NUM_RESERVOIRS: usize = 16;
pub const NUM_PARTIALS: usize = 64;
pub const MAX_RESERVOIR_EDGES: usize = 48;
pub const MAX_RESERVOIR_DEGREE: usize = 6;
pub const MAX_PARTIAL_EDGES: usize = 192;
pub const MAX_PARTIAL_DEGREE: usize = 8;
pub const OBS_DIM: usize = 64;
pub const ACTION_DIM: usize = 16;
pub const LATENT_DIM: usize = 32;
pub const DEFAULT_CONTROL_HZ: u32 = 100;

/// Compensated (Kahan) accumulator for exact long-horizon physical accounting.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KahanSum {
    pub sum: f64,
    pub comp: f64,
}

impl KahanSum {
    #[inline]
    pub fn add(&mut self, value: f64) {
        let y = value - self.comp;
        let t = self.sum + y;
        self.comp = (t - self.sum) - y;
        self.sum = t;
    }

    #[inline]
    pub fn value(&self) -> f64 {
        self.sum
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "sum_bits": f64_bits(self.sum),
            "comp_bits": f64_bits(self.comp),
        })
    }

    pub fn restore(v: &Value) -> Result<Self> {
        Ok(Self {
            sum: f64_from_bits_field(v, "sum_bits")?,
            comp: f64_from_bits_field(v, "comp_bits")?,
        })
    }
}

/// Absolute-frame scheduler implementing `UpdateClock` independently of host block size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbsoluteFrameClock {
    pub rate: u32,
    pub interval_frames: u64,
    pub frame: u64,
    pub ticks: u64,
}

impl AbsoluteFrameClock {
    pub fn from_update_clock(rate: u32, clock: UpdateClock) -> Result<Self> {
        require(rate > 0, "sample rate must be > 0")?;
        let interval_frames = match clock {
            UpdateClock::Sample => 1,
            UpdateClock::FixedFrames { frames } => {
                require(frames > 0, "UpdateClock::FixedFrames requires frames > 0")?;
                u64::from(frames)
            }
            UpdateClock::BeatDivision { divisor } => {
                require(divisor > 0, "UpdateClock::BeatDivision requires divisor > 0")?;
                // Default 120 BPM (0.5 s per beat) when no external tempo map is bound.
                ((u64::from(rate) / 2) / u64::from(divisor)).max(1)
            }
            UpdateClock::Bar => (u64::from(rate) * 2).max(1),
            UpdateClock::Section => (u64::from(rate) * 8).max(1),
            UpdateClock::Generation => (u64::from(rate) * 16).max(1),
        };
        Ok(Self {
            rate,
            interval_frames,
            frame: 0,
            ticks: 0,
        })
    }

    pub fn from_control_hz(rate: u32, control_hz: u32) -> Result<Self> {
        require(
            rate > 0 && control_hz > 0 && control_hz <= rate,
            format!("invalid control_hz {control_hz} for sample rate {rate}"),
        )?;
        let frames = (rate / control_hz).max(1);
        Self::from_update_clock(rate, UpdateClock::FixedFrames { frames })
    }

    /// Control timestep in seconds corresponding to one clock tick.
    #[inline]
    pub fn dt_seconds(&self) -> f64 {
        self.interval_frames as f64 / f64::from(self.rate)
    }

    /// Advance by one audio frame; returns `true` whenever an exact control tick fires.
    #[inline]
    pub fn advance_frame(&mut self) -> bool {
        self.frame += 1;
        if self.frame % self.interval_frames == 0 {
            self.ticks += 1;
            true
        } else {
            false
        }
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "rate": self.rate,
            "interval_frames": self.interval_frames,
            "frame": self.frame,
            "ticks": self.ticks,
        })
    }

    pub fn restore(v: &Value) -> Result<Self> {
        let rate = v
            .get("rate")
            .and_then(|x| x.as_u64())
            .and_then(|x| u32::try_from(x).ok())
            .ok_or("missing/invalid clock.rate")?;
        let interval_frames = v
            .get("interval_frames")
            .and_then(|x| x.as_u64())
            .ok_or("missing clock.interval_frames")?;
        let frame = v
            .get("frame")
            .and_then(|x| x.as_u64())
            .ok_or("missing clock.frame")?;
        let ticks = v
            .get("ticks")
            .and_then(|x| x.as_u64())
            .ok_or("missing clock.ticks")?;
        require(rate > 0 && interval_frames > 0, "invalid restored clock")?;
        Ok(Self {
            rate,
            interval_frames,
            frame,
            ticks,
        })
    }
}

/// Undirected nonnegative symmetric graph edge.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeightedEdge {
    pub a: u8,
    pub b: u8,
    pub weight: f32,
}

impl WeightedEdge {
    pub fn new(a: u8, b: u8, weight: f32) -> Self {
        if a <= b {
            Self { a, b, weight }
        } else {
            Self { a: b, b: a, weight }
        }
    }
}

/// Validate, canonicalize endpoint order, sort lexicographically, reject duplicates
/// and self-loops, and enforce edge-count and degree bounds.
pub fn canonicalize_edges(
    edges: &[WeightedEdge],
    node_count: usize,
    max_edges: usize,
    max_degree: usize,
) -> Result<Vec<WeightedEdge>> {
    require(
        edges.len() <= max_edges,
        format!("edge count {} exceeds maximum {}", edges.len(), max_edges),
    )?;
    let mut out = Vec::with_capacity(edges.len());
    for &e in edges {
        require(
            usize::from(e.a) < node_count && usize::from(e.b) < node_count,
            format!("edge ({}, {}) out of bounds for {node_count} nodes", e.a, e.b),
        )?;
        require(e.a != e.b, format!("self-loop forbidden on node {}", e.a))?;
        require(
            e.weight.is_finite() && e.weight >= 0.0 && e.weight <= 1.0,
            format!("edge weight {} must be finite in [0, 1]", e.weight),
        )?;
        if e.weight > 0.0 {
            out.push(WeightedEdge::new(e.a, e.b, e.weight));
        }
    }
    out.sort_by_key(|e| (e.a, e.b));
    let mut degrees = vec![0usize; node_count];
    for w in out.windows(2) {
        require(
            (w[0].a, w[0].b) != (w[1].a, w[1].b),
            format!("duplicate edge ({}, {})", w[0].a, w[0].b),
        )?;
    }
    for e in &out {
        degrees[usize::from(e.a)] += 1;
        degrees[usize::from(e.b)] += 1;
    }
    for (idx, &deg) in degrees.iter().enumerate() {
        require(
            deg <= max_degree,
            format!("node {idx} degree {deg} exceeds maximum {max_degree}"),
        )?;
    }
    Ok(out)
}

/// Weighted node degrees and normalization scale `max(d_max, eps)` so normalized
/// Laplacian `L_bar = L / max(d_max, eps)` has spectral radius `<= 2.0`.
pub fn weighted_degrees(edges: &[WeightedEdge], node_count: usize) -> (Vec<f64>, f64) {
    let mut deg = vec![0.0_f64; node_count];
    for e in edges {
        let w = f64::from(e.weight);
        deg[usize::from(e.a)] += w;
        deg[usize::from(e.b)] += w;
    }
    let max_deg = deg.iter().copied().fold(0.0_f64, f64::max);
    (deg, max_deg)
}

/// Compact topology and physical parameter genome for Project Ember.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EmberGenome {
    pub id: String,
    #[serde(default)]
    pub parent_ids: Vec<String>,
    #[serde(default)]
    pub family: String,
    pub reservoir_edges: Vec<WeightedEdge>,
    pub partial_edges: Vec<WeightedEdge>,
    pub reservoir_rate: f32,
    pub coupling: f32,
    pub damping_base: f32,
    pub damping_slope: f32,
    pub injection_gain: f32,
    pub feedback_gain: f32,
    pub harmonic_bias: f32,
    pub bridge_bias: f32,
}

impl EmberGenome {
    pub fn validate(&self) -> Result<()> {
        let _ = canonicalize_edges(
            &self.reservoir_edges,
            NUM_RESERVOIRS,
            MAX_RESERVOIR_EDGES,
            MAX_RESERVOIR_DEGREE,
        )?;
        let _ = canonicalize_edges(
            &self.partial_edges,
            NUM_PARTIALS,
            MAX_PARTIAL_EDGES,
            MAX_PARTIAL_DEGREE,
        )?;
        let check = |name: &str, v: f32, lo: f32, hi: f32| -> Result<()> {
            require(
                v.is_finite() && v >= lo && v <= hi,
                format!("genome.{name} = {v} out of [{lo}..={hi}]"),
            )
        };
        check("reservoir_rate", self.reservoir_rate, 0.0, 16.0)?;
        check("coupling", self.coupling, 0.0, 1.0)?;
        check("damping_base", self.damping_base, 0.2, 16.0)?;
        check("damping_slope", self.damping_slope, 0.0, 12.0)?;
        check("injection_gain", self.injection_gain, 0.05, 5.0)?;
        check("feedback_gain", self.feedback_gain, 0.0, 1.0)?;
        check("harmonic_bias", self.harmonic_bias, 0.0, 1.0)?;
        check("bridge_bias", self.bridge_bias, 0.0, 1.0)?;
        Ok(())
    }

    pub fn canonicalized(&self) -> Result<Self> {
        let mut g = self.clone();
        g.reservoir_edges = canonicalize_edges(
            &self.reservoir_edges,
            NUM_RESERVOIRS,
            MAX_RESERVOIR_EDGES,
            MAX_RESERVOIR_DEGREE,
        )?;
        g.partial_edges = canonicalize_edges(
            &self.partial_edges,
            NUM_PARTIALS,
            MAX_PARTIAL_EDGES,
            MAX_PARTIAL_DEGREE,
        )?;
        g.validate()?;
        Ok(g)
    }

    /// Stable deterministic FNV-1a digest over the canonical physical genome fields.
    pub fn digest(&self) -> String {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut mix = |bytes: &[u8]| {
            for &b in bytes {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x100000001b3);
            }
        };
        for e in &self.reservoir_edges {
            mix(&[e.a, e.b]);
            mix(&e.weight.to_bits().to_le_bytes());
        }
        mix(&[0xff]);
        for e in &self.partial_edges {
            mix(&[e.a, e.b]);
            mix(&e.weight.to_bits().to_le_bytes());
        }
        for v in [
            self.reservoir_rate,
            self.coupling,
            self.damping_base,
            self.damping_slope,
            self.injection_gain,
            self.feedback_gain,
            self.harmonic_bias,
            self.bridge_bias,
        ] {
            mix(&v.to_bits().to_le_bytes());
        }
        format!("{h:016x}")
    }

    /// Independent uncoupled baseline genome (Condition 1: zero edges, zero coupling).
    pub fn independent_control() -> Self {
        Self {
            id: "independent-control".into(),
            parent_ids: Vec::new(),
            family: "disconnected_control".into(),
            reservoir_edges: Vec::new(),
            partial_edges: Vec::new(),
            reservoir_rate: 0.0,
            coupling: 0.0,
            damping_base: 0.65,
            damping_slope: 2.2,
            injection_gain: 1.0,
            feedback_gain: 0.0,
            harmonic_bias: 0.14,
            bridge_bias: 0.25,
        }
    }

    /// Reference coupled static topology L0 (Conditions 2, 3, 4, 4b):
    /// 4 harmonic clusters of 16 partials with sparse octave/fifth cross-cluster bridges
    /// and a 16-node small-world reservoir ring.
    pub fn reference_coupled_l0() -> Self {
        let mut res_edges = Vec::new();
        for i in 0..NUM_RESERVOIRS {
            let next = (i + 1) % NUM_RESERVOIRS;
            res_edges.push(WeightedEdge::new(i as u8, next as u8, 0.72));
        }
        for i in 0..4 {
            let a = (i * 4) as u8;
            let b = ((i * 4 + 6) % NUM_RESERVOIRS) as u8;
            res_edges.push(WeightedEdge::new(a, b, 0.42));
        }

        let mut part_edges = Vec::new();
        // Local chains within four 16-partial clusters
        for c in 0..4 {
            let base = c * 16;
            for k in 0..15 {
                part_edges.push(WeightedEdge::new((base + k) as u8, (base + k + 1) as u8, 0.68));
            }
            // Internal harmonic skip (+4) inside cluster
            for k in 0..12 {
                if k % 3 == 0 {
                    part_edges.push(WeightedEdge::new((base + k) as u8, (base + k + 4) as u8, 0.48));
                }
            }
        }
        // Octave & sympathetic bridges across clusters (bass piano -> mid/upper Orbit register)
        for k in (0..16).step_by(2) {
            part_edges.push(WeightedEdge::new(k as u8, (16 + k) as u8, 0.76));
            part_edges.push(WeightedEdge::new((16 + k) as u8, (32 + k) as u8, 0.62));
            part_edges.push(WeightedEdge::new((32 + k) as u8, (48 + k) as u8, 0.46));
        }
        let g = Self {
            id: "reference-coupled-l0".into(),
            parent_ids: Vec::new(),
            family: "harmonic_clusters".into(),
            reservoir_edges: res_edges,
            partial_edges: part_edges,
            reservoir_rate: 3.2,
            coupling: 0.42,
            damping_base: 0.48,
            damping_slope: 2.0,
            injection_gain: 1.25,
            feedback_gain: 0.52,
            harmonic_bias: 0.14,
            bridge_bias: 0.55,
        };
        g.canonicalized().expect("reference L0 genome must be valid")
    }
}

/// Register Project Ember modules into a `ModuleRegistry`.
pub fn register_ember_modules(reg: &mut ModuleRegistry) -> Result<()> {
    reservoir::register_reservoir_module(reg)?;
    network::register_network_module(reg)?;
    Ok(())
}
