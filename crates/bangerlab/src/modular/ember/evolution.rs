//! EMBER-04: Evolutionary Topology Search, Multi-Objective RewardVector,
//! Counterfactual Learning Progress, MAP-Elites Archive & Random-Topology Control.
//!
//! Enforces strict scientific hygiene:
//!   - Four non-overlapping partitions: Calibration, Adaptation, Validation, FinalTest.
//!   - Hard physical constraints sit OUTSIDE evolvable rewards (invalid candidates rejected).
//!   - Counterfactual learning progress `R_LP = (L_before - L_after) / (L_before + eps)`
//!     plus action-specific control `R_specific = R_LP_real - R_LP_shuffled`.
//!   - Equal evaluation budget for Evolutionary Search and Random-Topology Control,
//!     both scored against the exact same frozen reference novelty archive while
//!     populating separate independent 8x8x8 MAP-Elites discovery archives.

use super::{
    canonicalize_edges,
    controller::{build_observation, MappedControls},
    network::PartialNetwork,
    perception::{PerceptualAccumulator, PerceptualMetrics, PerceptualRewards, MASTER_GUARD_LIMIT},
    predictor::{
        AdamWConfig, DynamicsPredictor, ObsNormalizer, TinyJepaPredictor, Trajectory, Transition,
    },
    reservoir::EnergyReservoirBank,
    EmberGenome, WeightedEdge, ACTION_DIM, DEFAULT_CONTROL_HZ, MAX_PARTIAL_DEGREE,
    MAX_PARTIAL_EDGES, MAX_RESERVOIR_DEGREE, MAX_RESERVOIR_EDGES, NUM_PARTIALS, NUM_RESERVOIRS,
};
use crate::{require, rng::Rng, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const ARCHIVE_BINS: usize = 8;

/// Selectable reward profile so LegacyV1 remains reproducible alongside PerceptualV2 (EMBER-07).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RewardProfile {
    LegacyV1,
    PerceptualV2,
}

impl Default for RewardProfile {
    fn default() -> Self {
        Self::PerceptualV2
    }
}

/// Multi-objective reward vector (kept separate from hard physical constraints).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RewardVector {
    pub coherence: f32,
    pub novelty: f32,
    pub learning_progress: f32,
    pub specific_progress: f32,
    pub controllability: f32,
    pub recovery: f32,
    pub diversity: f32,
    pub efficiency: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perceptual: Option<PerceptualRewards>,
    pub preference: Option<f32>,
}

impl RewardVector {
    /// Original EMBER-04 deterministic scalar aggregation preserved for comparability.
    pub fn scalar_score(&self) -> f32 {
        let lp_pos = self.learning_progress.clamp(-0.5, 1.0);
        let sp_pos = self.specific_progress.clamp(-0.5, 1.0);
        0.22 * self.coherence
            + 0.14 * self.novelty
            + 0.18 * lp_pos
            + 0.12 * sp_pos
            + 0.14 * self.controllability
            + 0.08 * self.recovery
            + 0.07 * self.diversity
            + 0.05 * self.efficiency
    }

    /// Blended EMBER-07 score `R_v2 = 0.55 * R_existing + 0.45 * R_perceptual` (Astra §2.4).
    pub fn score_with_profile(&self, profile: RewardProfile) -> f32 {
        let base = self.scalar_score();
        match profile {
            RewardProfile::LegacyV1 => base,
            RewardProfile::PerceptualV2 => {
                let perc = self
                    .perceptual
                    .as_ref()
                    .map(|p| p.aggregate)
                    .unwrap_or(0.5);
                0.55 * base + 0.45 * perc
            }
        }
    }
}

/// 3D MAP-Elites behavior descriptor: [spectral_brightness, energy_localization, temporal_activity].
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct BehaviorDescriptor {
    pub spectral_brightness: f32,
    pub energy_localization: f32,
    pub temporal_activity: f32,
}

impl BehaviorDescriptor {
    pub fn as_array(&self) -> [f32; 3] {
        [
            self.spectral_brightness,
            self.energy_localization,
            self.temporal_activity,
        ]
    }

    pub fn distance(&self, other: &Self) -> f32 {
        let a = self.as_array();
        let b = other.as_array();
        let sq = (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2);
        sq.sqrt()
    }
}

/// Calibration-fitted descriptor bounds so archive cell binning is fixed across searches.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct DescriptorBounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Default for DescriptorBounds {
    fn default() -> Self {
        Self {
            min: [0.05, 0.02, 0.01],
            max: [0.85, 0.75, 0.65],
        }
    }
}

impl DescriptorBounds {
    pub fn from_calibration(descriptors: &[BehaviorDescriptor]) -> Self {
        if descriptors.is_empty() {
            return Self::default();
        }
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for d in descriptors {
            let a = d.as_array();
            for k in 0..3 {
                min[k] = min[k].min(a[k]);
                max[k] = max[k].max(a[k]);
            }
        }
        for k in 0..3 {
            let span = (max[k] - min[k]).max(0.10);
            min[k] = (min[k] - 0.15 * span).max(0.0);
            max[k] = (max[k] + 0.25 * span).min(1.0).max(min[k] + 0.10);
        }
        Self { min, max }
    }

    pub fn normalize(&self, d: BehaviorDescriptor) -> [f32; 3] {
        let a = d.as_array();
        let mut out = [0.0_f32; 3];
        for k in 0..3 {
            let span = (self.max[k] - self.min[k]).max(1e-4);
            out[k] = ((a[k] - self.min[k]) / span).clamp(0.0, 1.0);
        }
        out
    }

    pub fn cell_key(&self, d: BehaviorDescriptor) -> (usize, usize, usize) {
        let n = self.normalize(d);
        let bin = |x: f32| ((x * ARCHIVE_BINS as f32).floor() as usize).min(ARCHIVE_BINS - 1);
        (bin(n[0]), bin(n[1]), bin(n[2]))
    }
}

/// Complete record persisted for each evaluated candidate in the discovery archive.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ArchiveEntry {
    pub evaluation_index: usize,
    pub genome: EmberGenome,
    pub genome_digest: String,
    pub rewards: RewardVector,
    pub scalar_score: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perceptual_metrics: Option<PerceptualMetrics>,
    pub descriptor: BehaviorDescriptor,
    pub cell: (usize, usize, usize),
    pub validation_l_before: f64,
    pub validation_l_after_real: f64,
    pub validation_l_after_shuffled: f64,
    pub energy_ledger_residual: f64,
    pub max_mech_energy_residual: f64,
}

/// Persistent 8x8x8 MAP-Elites discovery archive (512 cells).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiscoveryArchive {
    pub label: String,
    pub bounds: DescriptorBounds,
    pub cells: BTreeMap<String, ArchiveEntry>,
    pub evaluated_count: usize,
    pub accepted_count: usize,
    pub rejected_count: usize,
}

impl DiscoveryArchive {
    pub fn new(label: &str, bounds: DescriptorBounds) -> Self {
        Self {
            label: label.to_string(),
            bounds,
            cells: BTreeMap::new(),
            evaluated_count: 0,
            accepted_count: 0,
            rejected_count: 0,
        }
    }

    fn key_string(c: (usize, usize, usize)) -> String {
        format!("{}_{}_{}", c.0, c.1, c.2)
    }

    pub fn insert(&mut self, entry: ArchiveEntry) -> bool {
        self.accepted_count += 1;
        let k = Self::key_string(entry.cell);
        let replace = match self.cells.get(&k) {
            None => true,
            Some(prev) => entry.scalar_score > prev.scalar_score,
        };
        if replace {
            self.cells.insert(k, entry);
            true
        } else {
            false
        }
    }

    pub fn occupancy(&self) -> usize {
        self.cells.len()
    }

    pub fn best_entry(&self) -> Option<&ArchiveEntry> {
        self.cells
            .values()
            .max_by(|a, b| a.scalar_score.total_cmp(&b.scalar_score))
    }

    pub fn entries_sorted(&self) -> Vec<&ArchiveEntry> {
        let mut v: Vec<&ArchiveEntry> = self.cells.values().collect();
        v.sort_by(|a, b| b.scalar_score.total_cmp(&a.scalar_score));
        v
    }
}

// ---------------------------------------------------------------------------
// 8 Musical Founder Families & Topology Mutation Operators
// ---------------------------------------------------------------------------

fn try_add_edge(
    edges: &mut Vec<WeightedEdge>,
    seen: &mut BTreeSet<(u8, u8)>,
    deg: &mut [usize],
    a: usize,
    b: usize,
    weight: f32,
    max_edges: usize,
    max_degree: usize,
) -> bool {
    if a == b || edges.len() >= max_edges {
        return false;
    }
    let (lo, hi) = if a < b { (a as u8, b as u8) } else { (b as u8, a as u8) };
    if seen.contains(&(lo, hi)) {
        return false;
    }
    if deg[a] >= max_degree || deg[b] >= max_degree {
        return false;
    }
    seen.insert((lo, hi));
    deg[a] += 1;
    deg[b] += 1;
    edges.push(WeightedEdge::new(lo, hi, weight.clamp(0.05, 1.0)));
    true
}

fn default_reservoir_ring(weight_ring: f32, weight_chord: f32) -> Vec<WeightedEdge> {
    let mut edges = Vec::new();
    let mut seen = BTreeSet::new();
    let mut deg = vec![0usize; NUM_RESERVOIRS];
    for i in 0..NUM_RESERVOIRS {
        try_add_edge(
            &mut edges,
            &mut seen,
            &mut deg,
            i,
            (i + 1) % NUM_RESERVOIRS,
            weight_ring,
            MAX_RESERVOIR_EDGES,
            MAX_RESERVOIR_DEGREE,
        );
    }
    for i in 0..4 {
        try_add_edge(
            &mut edges,
            &mut seen,
            &mut deg,
            i * 4,
            (i * 4 + 6) % NUM_RESERVOIRS,
            weight_chord,
            MAX_RESERVOIR_EDGES,
            MAX_RESERVOIR_DEGREE,
        );
    }
    edges
}

/// Generate the 8 musical founder families recommended in Astra §4.
pub fn founding_genomes(seed: u64) -> Vec<EmberGenome> {
    let mut rng = Rng::new(seed ^ 0x464f_554e_4445_5253);
    let mut out = Vec::new();

    // 1. Nearest-neighbor chain
    {
        let mut pe = Vec::new();
        for i in 0..(NUM_PARTIALS - 1) {
            pe.push(WeightedEdge::new(i as u8, (i + 1) as u8, 0.72));
        }
        out.push(
            EmberGenome {
                id: "founder-01-chain".into(),
                parent_ids: Vec::new(),
                family: "nearest_neighbor_chain".into(),
                reservoir_edges: default_reservoir_ring(0.75, 0.35),
                partial_edges: pe,
                reservoir_rate: 2.8,
                coupling: 0.38,
                damping_base: 0.50,
                damping_slope: 2.1,
                injection_gain: 1.20,
                feedback_gain: 0.50,
                harmonic_bias: 0.12,
                bridge_bias: 0.45,
            }
            .canonicalized()
            .unwrap(),
        );
    }

    // 2. Harmonic-ratio neighborhoods (+4, +7, +16)
    {
        let mut pe = Vec::new();
        let mut seen = BTreeSet::new();
        let mut deg = vec![0usize; NUM_PARTIALS];
        for i in 0..NUM_PARTIALS {
            for &(step, w) in &[(4usize, 0.72_f32), (7, 0.58), (16, 0.80)] {
                if i + step < NUM_PARTIALS {
                    try_add_edge(
                        &mut pe,
                        &mut seen,
                        &mut deg,
                        i,
                        i + step,
                        w,
                        MAX_PARTIAL_EDGES,
                        MAX_PARTIAL_DEGREE,
                    );
                }
            }
        }
        out.push(
            EmberGenome {
                id: "founder-02-harmonic".into(),
                parent_ids: Vec::new(),
                family: "harmonic_ratio_neighborhoods".into(),
                reservoir_edges: default_reservoir_ring(0.68, 0.52),
                partial_edges: pe,
                reservoir_rate: 3.6,
                coupling: 0.46,
                damping_base: 0.44,
                damping_slope: 1.9,
                injection_gain: 1.30,
                feedback_gain: 0.58,
                harmonic_bias: 0.08,
                bridge_bias: 0.62,
            }
            .canonicalized()
            .unwrap(),
        );
    }

    // 3. Octave-linked partials (strong piano-to-Orbit sympathetic memory ladder)
    {
        let mut pe = Vec::new();
        let mut seen = BTreeSet::new();
        let mut deg = vec![0usize; NUM_PARTIALS];
        for k in 0..16 {
            try_add_edge(&mut pe, &mut seen, &mut deg, k, k + 16, 0.88, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE);
            try_add_edge(&mut pe, &mut seen, &mut deg, k + 16, k + 32, 0.82, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE);
            try_add_edge(&mut pe, &mut seen, &mut deg, k + 32, k + 48, 0.70, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE);
            if k + 1 < 16 {
                try_add_edge(&mut pe, &mut seen, &mut deg, k, k + 1, 0.55, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE);
                try_add_edge(&mut pe, &mut seen, &mut deg, k + 32, k + 33, 0.50, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE);
            }
        }
        let mut re = default_reservoir_ring(0.60, 0.70);
        let mut rseen: BTreeSet<(u8, u8)> = re.iter().map(|e| (e.a, e.b)).collect();
        let mut rdeg = vec![0usize; NUM_RESERVOIRS];
        for e in &re {
            rdeg[usize::from(e.a)] += 1;
            rdeg[usize::from(e.b)] += 1;
        }
        for i in 0..4 {
            try_add_edge(&mut re, &mut rseen, &mut rdeg, i, i + 8, 0.78, MAX_RESERVOIR_EDGES, MAX_RESERVOIR_DEGREE);
            try_add_edge(&mut re, &mut rseen, &mut rdeg, i + 4, i + 12, 0.66, MAX_RESERVOIR_EDGES, MAX_RESERVOIR_DEGREE);
        }
        out.push(
            EmberGenome {
                id: "founder-03-octave-ladder".into(),
                parent_ids: Vec::new(),
                family: "octave_linked_partials".into(),
                reservoir_edges: re,
                partial_edges: pe,
                reservoir_rate: 4.2,
                coupling: 0.54,
                damping_base: 0.42,
                damping_slope: 1.75,
                injection_gain: 1.35,
                feedback_gain: 0.64,
                harmonic_bias: 0.10,
                bridge_bias: 0.72,
            }
            .canonicalized()
            .unwrap(),
        );
    }

    // 4. Four clusters of 16 partials (reference L0 family)
    {
        let mut g = EmberGenome::reference_coupled_l0();
        g.id = "founder-04-four-clusters".into();
        out.push(g);
    }

    // 5. Sparse small-world bridges
    {
        let mut pe = Vec::new();
        let mut seen = BTreeSet::new();
        let mut deg = vec![0usize; NUM_PARTIALS];
        for i in 0..NUM_PARTIALS {
            try_add_edge(
                &mut pe,
                &mut seen,
                &mut deg,
                i,
                (i + 1) % NUM_PARTIALS,
                0.64,
                MAX_PARTIAL_EDGES,
                MAX_PARTIAL_DEGREE,
            );
        }
        for _ in 0..48 {
            let a = rng.index(NUM_PARTIALS);
            let b = rng.index(NUM_PARTIALS);
            let w = 0.28 + 0.58 * rng.unit();
            try_add_edge(&mut pe, &mut seen, &mut deg, a, b, w, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE);
        }
        out.push(
            EmberGenome {
                id: "founder-05-small-world".into(),
                parent_ids: Vec::new(),
                family: "sparse_small_world".into(),
                reservoir_edges: default_reservoir_ring(0.55, 0.68),
                partial_edges: pe,
                reservoir_rate: 4.8,
                coupling: 0.50,
                damping_base: 0.46,
                damping_slope: 2.3,
                injection_gain: 1.28,
                feedback_gain: 0.56,
                harmonic_bias: 0.24,
                bridge_bias: 0.68,
            }
            .canonicalized()
            .unwrap(),
        );
    }

    // 6. Detuned / inharmonic glassy clusters
    {
        let mut pe = Vec::new();
        let mut seen = BTreeSet::new();
        let mut deg = vec![0usize; NUM_PARTIALS];
        for c in 0..4 {
            let base = c * 16;
            for k in 0..16 {
                let a = base + k;
                let b = base + ((k + 3) % 16);
                let c2 = base + ((k + 5) % 16);
                try_add_edge(&mut pe, &mut seen, &mut deg, a, b, 0.70, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE);
                try_add_edge(&mut pe, &mut seen, &mut deg, a, c2, 0.52, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE);
            }
        }
        for k in (0..16).step_by(4) {
            try_add_edge(&mut pe, &mut seen, &mut deg, k, 32 + k, 0.65, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE);
            try_add_edge(&mut pe, &mut seen, &mut deg, 16 + k, 48 + k, 0.65, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE);
        }
        out.push(
            EmberGenome {
                id: "founder-06-inharmonic-bell".into(),
                parent_ids: Vec::new(),
                family: "detuned_inharmonic_clusters".into(),
                reservoir_edges: default_reservoir_ring(0.50, 0.72),
                partial_edges: pe,
                reservoir_rate: 5.5,
                coupling: 0.60,
                damping_base: 0.58,
                damping_slope: 2.6,
                injection_gain: 1.18,
                feedback_gain: 0.48,
                harmonic_bias: 0.68,
                bridge_bias: 0.78,
            }
            .canonicalized()
            .unwrap(),
        );
    }

    // 7. Random degree-matched sparse graph
    out.push(random_genome(&mut rng, "founder-07-random-degree", "random_degree_matched"));

    // 8. Disconnected control
    out.push(EmberGenome::independent_control());

    out
}

/// Sample a valid random topology genome within the exact same edge/degree/parameter bounds.
pub fn random_genome(rng: &mut Rng, id: &str, family: &str) -> EmberGenome {
    let target_res_edges = 14 + rng.index(22);
    let mut re = Vec::new();
    let mut rseen = BTreeSet::new();
    let mut rdeg = vec![0usize; NUM_RESERVOIRS];
    for _ in 0..(target_res_edges * 4) {
        if re.len() >= target_res_edges {
            break;
        }
        let a = rng.index(NUM_RESERVOIRS);
        let b = rng.index(NUM_RESERVOIRS);
        let w = 0.15 + 0.85 * rng.unit();
        try_add_edge(&mut re, &mut rseen, &mut rdeg, a, b, w, MAX_RESERVOIR_EDGES, MAX_RESERVOIR_DEGREE);
    }

    let target_part_edges = 56 + rng.index(88);
    let mut pe = Vec::new();
    let mut pseen = BTreeSet::new();
    let mut pdeg = vec![0usize; NUM_PARTIALS];
    for _ in 0..(target_part_edges * 4) {
        if pe.len() >= target_part_edges {
            break;
        }
        let a = rng.index(NUM_PARTIALS);
        let b = rng.index(NUM_PARTIALS);
        let w = 0.15 + 0.85 * rng.unit();
        try_add_edge(&mut pe, &mut pseen, &mut pdeg, a, b, w, MAX_PARTIAL_EDGES, MAX_PARTIAL_DEGREE);
    }

    EmberGenome {
        id: id.to_string(),
        parent_ids: Vec::new(),
        family: family.to_string(),
        reservoir_edges: re,
        partial_edges: pe,
        reservoir_rate: 0.8 + 7.2 * rng.unit(),
        coupling: 0.12 + 0.78 * rng.unit(),
        damping_base: 0.32 + 1.10 * rng.unit(),
        damping_slope: 0.6 + 3.4 * rng.unit(),
        injection_gain: 0.7 + 1.4 * rng.unit(),
        feedback_gain: 0.15 + 0.75 * rng.unit(),
        harmonic_bias: 0.04 + 0.82 * rng.unit(),
        bridge_bias: 0.15 + 0.78 * rng.unit(),
    }
    .canonicalized()
    .expect("random genome must be valid")
}

fn mutate_edge_set(
    edges: &[WeightedEdge],
    node_count: usize,
    max_edges: usize,
    max_degree: usize,
    rng: &mut Rng,
) -> Result<Vec<WeightedEdge>> {
    let mut cur = edges.to_vec();
    // 1. Bounded log-scale weight mutations on ~25% of edges
    for e in &mut cur {
        if rng.unit() < 0.25 {
            let delta = rng.signed() * 0.40;
            e.weight = (e.weight * delta.exp()).clamp(0.06, 1.0);
        }
    }
    // 2. Remove 1..=4 random edges
    let removals = (1 + rng.index(4)).min(cur.len().saturating_sub(4));
    for _ in 0..removals {
        if !cur.is_empty() {
            let idx = rng.index(cur.len());
            cur.swap_remove(idx);
        }
    }
    let mut seen: BTreeSet<(u8, u8)> = cur.iter().map(|e| (e.a, e.b)).collect();
    let mut deg = vec![0usize; node_count];
    for e in &cur {
        deg[usize::from(e.a)] += 1;
        deg[usize::from(e.b)] += 1;
    }
    // 3. Add 1..=6 new edges (mixing local harmonic/octave steps and long-range bridges)
    let additions = 1 + rng.index(6);
    for _ in 0..(additions * 4) {
        if cur.len() >= max_edges {
            break;
        }
        let a = rng.index(node_count);
        let b = if node_count == NUM_PARTIALS && rng.unit() < 0.65 {
            // Musical structural move: octave (+16), harmonic (+4/+7), or neighbor (+1)
            let jumps = [1usize, 4, 7, 16, 32];
            let step = jumps[rng.index(jumps.len())];
            if rng.unit() < 0.5 && a + step < node_count {
                a + step
            } else {
                a.saturating_sub(step)
            }
        } else {
            rng.index(node_count)
        };
        let w = 0.20 + 0.78 * rng.unit();
        if try_add_edge(&mut cur, &mut seen, &mut deg, a, b, w, max_edges, max_degree)
            && cur.len() >= edges.len().saturating_add(additions)
        {
            break;
        }
    }
    canonicalize_edges(&cur, node_count, max_edges, max_degree)
}

/// Produce a mutated child genome with lineage tracking.
pub fn mutate_genome(parent: &EmberGenome, rng: &mut Rng, id: &str) -> Result<EmberGenome> {
    let mut child = parent.clone();
    child.id = id.to_string();
    child.parent_ids = vec![parent.id.clone()];
    child.reservoir_edges = mutate_edge_set(
        &parent.reservoir_edges,
        NUM_RESERVOIRS,
        MAX_RESERVOIR_EDGES,
        MAX_RESERVOIR_DEGREE,
        rng,
    )?;
    child.partial_edges = mutate_edge_set(
        &parent.partial_edges,
        NUM_PARTIALS,
        MAX_PARTIAL_EDGES,
        MAX_PARTIAL_DEGREE,
        rng,
    )?;
    let jitter = |val: f32, scale: f32, lo: f32, hi: f32, r: &mut Rng| -> f32 {
        (val + r.signed() * scale).clamp(lo, hi)
    };
    child.reservoir_rate = jitter(parent.reservoir_rate, 0.9, 0.2, 12.0, rng);
    child.coupling = jitter(parent.coupling, 0.14, 0.05, 0.95, rng);
    child.damping_base = jitter(parent.damping_base, 0.12, 0.25, 2.2, rng);
    child.damping_slope = jitter(parent.damping_slope, 0.45, 0.2, 5.0, rng);
    child.injection_gain = jitter(parent.injection_gain, 0.25, 0.35, 3.0, rng);
    child.feedback_gain = jitter(parent.feedback_gain, 0.16, 0.05, 0.95, rng);
    child.harmonic_bias = jitter(parent.harmonic_bias, 0.14, 0.0, 0.92, rng);
    child.bridge_bias = jitter(parent.bridge_bias, 0.16, 0.05, 0.95, rng);
    child.canonicalized()
}

// ---------------------------------------------------------------------------
// Deterministic Physical Scouting Rollouts & Counterfactual Candidate Scoring
// ---------------------------------------------------------------------------

/// Configuration for the matched-budget scouting & evolution campaign.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct EvolutionConfig {
    pub scouting_rate: u32,
    pub control_hz: u32,
    pub rollout_steps: usize,
    pub adaptation_rollouts: usize,
    pub validation_rollouts: usize,
    pub jepa_updates: usize,
    pub jepa_batch_size: usize,
    pub candidate_budget: usize,
    pub reward_profile: RewardProfile,
}

impl Default for EvolutionConfig {
    fn default() -> Self {
        Self {
            scouting_rate: 12_000, // Exact 120 samples per 100 Hz control tick
            control_hz: DEFAULT_CONTROL_HZ,
            rollout_steps: 180,    // 1.80 s with clean attack/recovery breathing tail
            adaptation_rollouts: 4,
            validation_rollouts: 2,
            jepa_updates: 32,
            jepa_batch_size: 32,
            candidate_budget: 20,  // EMBER-07 matched equal budget
            reward_profile: RewardProfile::PerceptualV2,
        }
    }
}

/// Output of one deterministic scouting rollout including streaming perceptual telemetry.
pub struct ScoutingRolloutResult {
    pub traj: Trajectory,
    pub descriptor: BehaviorDescriptor,
    pub coherence: f32,
    pub diversity: f32,
    pub ledger_residual: f64,
    pub mech_residual: f64,
    pub perceptual_metrics: PerceptualMetrics,
    pub perceptual_rewards: PerceptualRewards,
}

/// Deterministic synthetic musical strike + orbit-like excitation rollout for scouting.
pub fn run_scouting_rollout_full(
    genome: &EmberGenome,
    rate: u32,
    control_hz: u32,
    steps: usize,
    rollout_seed: u64,
    forced_action: Option<[f32; ACTION_DIM]>,
) -> Result<ScoutingRolloutResult> {
    let mut rng = Rng::new(rollout_seed);
    let mut res = EnergyReservoirBank::from_genome(genome, [0.0; NUM_RESERVOIRS])?;
    let mut net = PartialNetwork::from_genome(rate, 110.0, genome)?;
    let mut perc = PerceptualAccumulator::new(rate);

    let samples_per_tick = (rate / control_hz).max(1) as usize;
    let dt = (samples_per_tick as f64) / f64::from(rate);
    let sr = f64::from(rate);

    let base_freqs = [110.0, 130.81, 164.81, 220.0, 261.63, 329.63, 440.0];
    let f_strike1 = base_freqs[rng.index(3)];
    let f_strike2 = base_freqs[3 + rng.index(4)];
    let mut phase1 = 0.0_f64;
    let mut phase2 = 0.0_f64;

    let mut action = forced_action.unwrap_or([0.0; ACTION_DIM]);
    let mut obs_seq = Vec::with_capacity(steps + 1);
    let mut act_seq = Vec::with_capacity(steps);

    let init_obs = build_observation(&res, &net, &[0.0; 8], &action);
    obs_seq.push(init_obs);

    let mut bright_sum = 0.0_f64;
    let mut loc_sum = 0.0_f64;
    let mut prev_e = 0.0_f64;
    let mut activity_sum = 0.0_f64;
    let mut e_values = Vec::with_capacity(steps);

    let alpha_low = 1.0 - (-2.0 * std::f64::consts::PI * 260.0 / sr).exp();
    let alpha_mid = 1.0 - (-2.0 * std::f64::consts::PI * 1400.0 / sr).exp();
    let mut lp_low = 0.0_f64;
    let mut lp_mid = 0.0_f64;

    // Two isolated strikes with clean >500ms recovery breathing tails (0.04s and 0.85s)
    let strike_times = [0.04_f64, 0.85_f64];

    for t in 0..steps {
        if forced_action.is_none() && t % 8 == 0 {
            for k in 0..ACTION_DIM {
                let target = rng.signed() * 0.85;
                action[k] = (0.45 * action[k] + 0.55 * target).clamp(-1.0, 1.0);
            }
        }
        act_seq.push(action);

        let mapped = MappedControls::from_action_and_reservoir(
            &action,
            &res,
            genome.feedback_gain > 0.0,
            genome.feedback_gain,
            genome.bridge_bias,
        );

        let mut acc_low = 0.0_f64;
        let mut acc_mid = 0.0_f64;
        let mut acc_high = 0.0_f64;
        let mut acc_side = 0.0_f64;
        let mut acc_dry_l = 0.0_f64;
        let mut acc_dry_r = 0.0_f64;
        let mut acc_wet_l = 0.0_f64;
        let mut acc_wet_r = 0.0_f64;

        let t_sec = (t as f64) * dt;
        let env1 = if t_sec >= strike_times[0] && t_sec < strike_times[0] + 0.55 {
            (-6.2 * (t_sec - strike_times[0])).exp()
        } else {
            0.0
        };
        let env2 = if t_sec >= strike_times[1] && t_sec < strike_times[1] + 0.55 {
            (-7.0 * (t_sec - strike_times[1])).exp()
        } else {
            0.0
        };

        for s in 0..samples_per_tick {
            phase1 += 2.0 * std::f64::consts::PI * f_strike1 / sr;
            phase2 += 2.0 * std::f64::consts::PI * f_strike2 / sr;
            let dry_l = 0.36 * env1 * (phase1.sin() + 0.4 * (2.0 * phase1).sin())
                + 0.34 * env2 * (phase2.sin() + 0.35 * (3.0 * phase2).sin());
            let dry_r = 0.32 * env1 * ((phase1 + 0.25).sin() + 0.35 * (2.0 * phase1).cos())
                + 0.38 * env2 * ((phase2 + 0.45).sin() + 0.30 * (2.0 * phase2).sin());
            let ex_l = dry_l * 1.45;
            let ex_r = dry_r * 1.45;

            let mono = 0.5 * (ex_l + ex_r);
            let side = 0.5 * (ex_l - ex_r);
            lp_low += alpha_low * (mono - lp_low);
            lp_mid += alpha_mid * (mono - lp_mid);
            let low = lp_low;
            let mid = lp_mid - lp_low;
            let high = mono - lp_mid;

            acc_low += low * low;
            acc_mid += mid * mid;
            acc_high += high * high;
            acc_side += side * side;
            acc_dry_l += dry_l * dry_l;
            acc_dry_r += dry_r * dry_r;

            let track_e = s == 0;
            let (wl_raw, wr_raw) = net.step_audio_sample(
                ex_l,
                ex_r,
                mapped.network_drive,
                mapped.network_spread,
                mapped.network_brightness,
                Some(&mapped.band_weights),
                track_e,
            )?;
            let pre_tanh_l = wl_raw * mapped.wet_gain;
            let pre_tanh_r = wr_raw * mapped.wet_gain;
            let wl = pre_tanh_l.tanh();
            let wr = pre_tanh_r.tanh();
            require(wl.is_finite() && wr.is_finite(), "non-finite scouting audio")?;
            acc_wet_l += wl * wl;
            acc_wet_r += wr * wr;

            let pre_g_l = dry_l + 0.70 * wl;
            let pre_g_r = dry_r + 0.70 * wr;
            let post_g_l = pre_g_l.clamp(-MASTER_GUARD_LIMIT, MASTER_GUARD_LIMIT);
            let post_g_r = pre_g_r.clamp(-MASTER_GUARD_LIMIT, MASTER_GUARD_LIMIT);
            perc.push_sample(
                dry_l, dry_r, pre_tanh_l, pre_tanh_r, wl, wr, pre_g_l, pre_g_r, post_g_l, post_g_r,
            );
        }

        let inv = 1.0 / (samples_per_tick as f64);
        let e_low = acc_low * inv;
        let e_mid = acc_mid * inv;
        let e_high = acc_high * inv;
        let e_side = acc_side * inv;

        let gain = f64::from(genome.injection_gain) * 28.0;
        let mut power = [0.0_f64; NUM_RESERVOIRS];
        for r_idx in 0..4 {
            let w = 0.75 + 0.15 * (r_idx as f64);
            power[r_idx] = (gain * e_low * w * mapped.reservoir_region_bias[0]).min(12.0);
            power[4 + r_idx] = (gain * e_mid * w * mapped.reservoir_region_bias[1]).min(12.0);
            power[8 + r_idx] = (gain * e_high * w * mapped.reservoir_region_bias[2]).min(12.0);
            power[12 + r_idx] =
                (gain * (0.5 * e_mid + 1.5 * e_side) * w * mapped.reservoir_region_bias[3])
                    .min(12.0);
        }
        res.step(
            dt,
            &power,
            mapped.reservoir_damping_scale,
            mapped.reservoir_rate_scale,
        )?;

        let audio_stats = [
            e_low as f32,
            e_mid as f32,
            e_high as f32,
            e_side as f32,
            (acc_dry_l * inv).sqrt() as f32,
            (acc_dry_r * inv).sqrt() as f32,
            (acc_wet_l * inv).sqrt() as f32,
            (acc_wet_r * inv).sqrt() as f32,
        ];
        let obs = build_observation(&res, &net, &audio_stats, &action);
        obs_seq.push(obs);

        let cur_e = res.total_energy();
        bright_sum += f64::from(net.spectral_brightness_norm());
        loc_sum += res.localization();
        if t > 0 {
            activity_sum += (cur_e - prev_e).abs() / (cur_e.max(prev_e).max(0.05));
        }
        prev_e = cur_e;
        e_values.push(cur_e);
    }

    let sf = steps.max(1) as f64;
    let desc = BehaviorDescriptor {
        spectral_brightness: (bright_sum / sf).clamp(0.0, 1.0) as f32,
        energy_localization: (loc_sum / sf).clamp(0.0, 1.0) as f32,
        temporal_activity: ((activity_sum / sf) * 2.5).clamp(0.0, 1.0) as f32,
    };

    let mean_e = e_values.iter().sum::<f64>() / sf;
    let var_e = e_values
        .iter()
        .map(|&e| (e - mean_e).powi(2))
        .sum::<f64>()
        / sf;
    let std_e = var_e.sqrt();
    let peak_e = e_values.iter().copied().fold(0.0_f64, f64::max);
    let ratio = if mean_e > 1e-6 { peak_e / mean_e } else { 0.0 };
    let coherence = (1.0 - ((ratio - 2.6).abs() / 3.0)).clamp(0.0, 1.0) as f32;
    let diversity = ((std_e / (mean_e + 0.15)).clamp(0.0, 1.2) / 1.2) as f32;

    let ledger = res.ledger_summary();
    let diag = net.diagnostics();
    require(
        ledger.residual.abs() < 1e-8 && diag.max_energy_residual < 1e-7,
        format!(
            "physical conservation gate failed: ledger_res={:.2e}, mech_res={:.2e}",
            ledger.residual, diag.max_energy_residual
        ),
    )?;

    let (perceptual_metrics, perceptual_rewards) = perc.finalize(&strike_times);

    Ok(ScoutingRolloutResult {
        traj: Trajectory {
            obs: obs_seq,
            actions: act_seq,
        },
        descriptor: desc,
        coherence,
        diversity,
        ledger_residual: ledger.residual,
        mech_residual: diag.max_energy_residual,
        perceptual_metrics,
        perceptual_rewards,
    })
}

/// Backward-compatible tuple wrapper around `run_scouting_rollout_full`.
pub fn run_scouting_rollout(
    genome: &EmberGenome,
    rate: u32,
    control_hz: u32,
    steps: usize,
    rollout_seed: u64,
    forced_action: Option<[f32; ACTION_DIM]>,
) -> Result<(Trajectory, BehaviorDescriptor, f32, f32, f64, f64)> {
    let r = run_scouting_rollout_full(genome, rate, control_hz, steps, rollout_seed, forced_action)?;
    Ok((
        r.traj,
        r.descriptor,
        r.coherence,
        r.diversity,
        r.ledger_residual,
        r.mech_residual,
    ))
}

/// Measure physical controllability (response diversity from an identical cloned state
/// under 4 distinct actions) and impulse shock recovery.
fn measure_controllability_and_recovery(
    genome: &EmberGenome,
    rate: u32,
    control_hz: u32,
) -> Result<(f32, f32)> {
    let mut base_res = EnergyReservoirBank::from_genome(genome, [0.15; NUM_RESERVOIRS])?;
    let mut base_net = PartialNetwork::from_genome(rate, 110.0, genome)?;
    let samples_per_tick = (rate / control_hz).max(1) as usize;
    let dt = (samples_per_tick as f64) / f64::from(rate);

    // Standardized excitation shock (10 ticks = 100 ms)
    let shock_power = [1.2_f64; NUM_RESERVOIRS];
    for t in 0..10 {
        for s in 0..samples_per_tick {
            let sig = if t < 3 && s < 24 { 0.75 } else { 0.0 };
            let _ = base_net.step_audio_sample(sig, -0.5 * sig, 1.0, 0.5, 0.5, None, false)?;
        }
        base_res.step(dt, &shock_power, 1.0, 1.0)?;
    }

    // 1. Recovery: let shock settle with zero input over 50 ticks (0.5 s)
    let mut rec_res = base_res.clone();
    let mut rec_net = base_net.clone();
    let e_peak = rec_res.total_energy() + 0.1 * rec_net.active.mechanical_energy();
    let zero_p = [0.0_f64; NUM_RESERVOIRS];
    for _ in 0..50 {
        for _ in 0..samples_per_tick {
            let _ = rec_net.step_audio_sample(0.0, 0.0, 1.0, 0.5, 0.5, None, false)?;
        }
        rec_res.step(dt, &zero_p, 1.0, 1.0)?;
    }
    let e_settled = rec_res.total_energy() + 0.1 * rec_net.active.mechanical_energy();
    let decay_ratio = if e_peak > 1e-9 {
        (e_settled / e_peak).clamp(0.0, 1.5)
    } else {
        1.0
    };
    // Ideal recovery retains a lingering musical tail (~25%-65%) without blowing up or dying instantly
    let recovery = (1.0 - ((decay_ratio - 0.45).abs() / 0.55)).clamp(0.0, 1.0) as f32;

    // 2. Controllability: branch 4 deliberately distinct actions from the exact cloned state
    let probe_actions: [[f32; ACTION_DIM]; 4] = [
        [0.9, -0.8, 0.85, 0.8, 0.85, 0.9, 0.7, 0.8, 0.8, 0.5, 0.9, 0.9, 0.8, 0.3, 0.2, 0.4],
        [-0.9, 0.8, -0.85, -0.8, -0.85, -0.9, -0.7, -0.8, -0.6, -0.4, -0.9, -0.9, -0.5, 0.2, 0.8, -0.3],
        [0.4, 0.5, 0.6, -0.9, 0.7, -0.4, 0.5, 0.6, 0.9, -0.7, 0.6, -0.8, -0.4, 0.9, -0.4, 0.8],
        [-0.4, -0.5, -0.6, 0.9, -0.7, 0.8, -0.5, -0.6, -0.8, 0.9, -0.6, 0.8, 0.7, -0.7, 0.9, -0.7],
    ];
    let mut final_vecs = Vec::with_capacity(4);
    for pa in &probe_actions {
        let mut r = base_res.clone();
        let mut n = base_net.clone();
        let mapped = MappedControls::from_action_and_reservoir(
            pa,
            &r,
            genome.feedback_gain > 0.0,
            genome.feedback_gain,
            genome.bridge_bias,
        );
        for t in 0..20 {
            let pulse = if t % 5 == 0 { 0.45 } else { 0.0 };
            for s in 0..samples_per_tick {
                let sig = if s < 16 { pulse } else { 0.0 };
                let _ = n.step_audio_sample(
                    sig,
                    0.8 * sig,
                    mapped.network_drive,
                    mapped.network_spread,
                    mapped.network_brightness,
                    Some(&mapped.band_weights),
                    false,
                )?;
            }
            let mut p = [0.0_f64; NUM_RESERVOIRS];
            for k in 0..4 {
                p[k] = 0.3 * mapped.reservoir_region_bias[0];
                p[4 + k] = 0.25 * mapped.reservoir_region_bias[1];
                p[8 + k] = 0.2 * mapped.reservoir_region_bias[2];
                p[12 + k] = 0.2 * mapped.reservoir_region_bias[3];
            }
            r.step(
                dt,
                &p,
                mapped.reservoir_damping_scale,
                mapped.reservoir_rate_scale,
            )?;
        }
        let bands = n.active.band_energies_16();
        let mut sig_vec = [0.0_f32; 6];
        sig_vec[0] = (r.total_energy() / 4.0) as f32;
        sig_vec[1] = r.entropy() as f32;
        sig_vec[2] = n.spectral_brightness_norm();
        sig_vec[3] = bands[0..4].iter().sum::<f32>().ln_1p();
        sig_vec[4] = bands[8..12].iter().sum::<f32>().ln_1p();
        sig_vec[5] = bands[12..16].iter().sum::<f32>().ln_1p();
        final_vecs.push(sig_vec);
    }

    let mut pair_dist = 0.0_f32;
    let mut pairs = 0usize;
    for i in 0..final_vecs.len() {
        for j in (i + 1)..final_vecs.len() {
            let mut sq = 0.0_f32;
            for k in 0..6 {
                let d = final_vecs[i][k] - final_vecs[j][k];
                sq += d * d;
            }
            pair_dist += sq.sqrt();
            pairs += 1;
        }
    }
    let controllability = ((pair_dist / (pairs.max(1) as f32)) / 1.8).clamp(0.0, 1.0);
    Ok((controllability, recovery))
}

/// Shared frozen calibration context ensuring every candidate in Evolution and Random Search
/// starts from the exact same normalizer, reference predictor weights, and novelty baseline.
pub struct ScoutingContext {
    pub cfg: EvolutionConfig,
    pub norm: ObsNormalizer,
    pub bounds: DescriptorBounds,
    pub base_jepa: TinyJepaPredictor,
    pub reference_descriptors: Vec<BehaviorDescriptor>,
    pub adapt_seeds: Vec<u64>,
    pub val_seeds: Vec<u64>,
}

impl ScoutingContext {
    pub fn calibrate(seed: u64, cfg: EvolutionConfig) -> Result<Self> {
        let founders = founding_genomes(seed);
        let mut cal_obs = Vec::new();
        let mut cal_descs = Vec::new();
        let mut cal_transitions = Vec::new();

        for (fi, g) in founders.iter().enumerate() {
            let rseed = seed ^ 0xca11_b4a7 ^ ((fi as u64) * 0x9e37_79b9);
            let (traj, desc, _, _, _, _) =
                run_scouting_rollout(g, cfg.scouting_rate, cfg.control_hz, cfg.rollout_steps, rseed, None)?;
            cal_obs.extend_from_slice(&traj.obs);
            cal_transitions.extend(traj.to_transitions());
            cal_descs.push(desc);
        }

        let mut norm = ObsNormalizer::new();
        norm.fit_calibration(&cal_obs)?;
        let bounds = DescriptorBounds::from_calibration(&cal_descs);

        // Initialize shared reference TinyJepaPredictor with a light warmup + detached calibration readout
        // so L_before is meaningful (not artificially huge from uncalibrated weights!)
        let mut base_jepa = TinyJepaPredictor::new(seed ^ 0x5245_464a, AdamWConfig::default());
        let mut rng = Rng::new(seed ^ 0x5741_524d);
        base_jepa.train_transitions(&cal_transitions, &norm, 16, cfg.jepa_batch_size, &mut rng)?;
        base_jepa.fit_detached_readout(&cal_obs, &norm, 1.0)?;

        let adapt_seeds: Vec<u64> = (0..cfg.adaptation_rollouts)
            .map(|i| seed ^ 0xada9_7000 ^ ((i as u64 + 1) * 0x517c_c1b7))
            .collect();
        let val_seeds: Vec<u64> = (0..cfg.validation_rollouts)
            .map(|i| seed ^ 0x7a11_da7e ^ ((i as u64 + 1) * 0x2545_f491))
            .collect();

        Ok(Self {
            cfg,
            norm,
            bounds,
            base_jepa,
            reference_descriptors: cal_descs,
            adapt_seeds,
            val_seeds,
        })
    }

    fn validation_obs_loss(&self, jepa: &TinyJepaPredictor, val_transitions: &[Transition]) -> f64 {
        if val_transitions.is_empty() {
            return 0.0;
        }
        let mut sum = 0.0_f64;
        for tr in val_transitions {
            let xn = self.norm.normalize(&tr.obs_array());
            let nxn = self.norm.normalize(&tr.next_obs_array());
            let pred = jepa.predict_obs(&xn, &tr.action_array());
            sum += self.norm.active_mse(&pred, &nxn, true);
        }
        sum / (val_transitions.len() as f64)
    }

    /// Evaluate a single candidate genome using exact counterfactual learning progress
    /// (`R_LP` and action-shuffled `R_specific`) and frozen reference novelty.
    pub fn evaluate_candidate(
        &self,
        genome: &EmberGenome,
        eval_index: usize,
        train_seed: u64,
    ) -> Result<ArchiveEntry> {
        let canonical = genome.canonicalized()?;

        // 1. Collect candidate Adaptation & Validation transitions using fixed common seeds
        let mut adapt_transitions = Vec::new();
        let mut adapt_obs = Vec::new();
        let mut val_transitions = Vec::new();
        let mut desc_acc = [0.0_f32; 3];
        let mut coh_sum = 0.0_f32;
        let mut div_sum = 0.0_f32;
        let mut max_ledger_res = 0.0_f64;
        let mut max_mech_res = 0.0_f64;
        let mut perc_h_sum = 0.0_f32;
        let mut perc_b_sum = 0.0_f32;
        let mut perc_m_sum = 0.0_f32;
        let mut perc_s_sum = 0.0_f32;
        let mut perc_agg_sum = 0.0_f32;
        let mut last_perc_metrics: Option<PerceptualMetrics> = None;

        for &s in &self.adapt_seeds {
            let r = run_scouting_rollout_full(
                &canonical,
                self.cfg.scouting_rate,
                self.cfg.control_hz,
                self.cfg.rollout_steps,
                s,
                None,
            )?;
            adapt_obs.extend_from_slice(&r.traj.obs);
            adapt_transitions.extend(r.traj.to_transitions());
            max_ledger_res = max_ledger_res.max(r.ledger_residual.abs());
            max_mech_res = max_mech_res.max(r.mech_residual.abs());
        }
        for &s in &self.val_seeds {
            let r = run_scouting_rollout_full(
                &canonical,
                self.cfg.scouting_rate,
                self.cfg.control_hz,
                self.cfg.rollout_steps,
                s,
                None,
            )?;
            // Reject silent coupled candidates so anti-drone breathing cannot be gamed by silence
            if canonical.coupling > 0.0 {
                require(
                    r.perceptual_metrics.wet_rms >= 1e-4,
                    format!("coupled candidate '{}' produced silent wet path", canonical.id),
                )?;
            }
            val_transitions.extend(r.traj.to_transitions());
            let da = r.descriptor.as_array();
            for k in 0..3 {
                desc_acc[k] += da[k];
            }
            coh_sum += r.coherence;
            div_sum += r.diversity;
            max_ledger_res = max_ledger_res.max(r.ledger_residual.abs());
            max_mech_res = max_mech_res.max(r.mech_residual.abs());
            perc_h_sum += r.perceptual_rewards.headroom;
            perc_b_sum += r.perceptual_rewards.breathing;
            perc_m_sum += r.perceptual_rewards.melody_preservation;
            perc_s_sum += r.perceptual_rewards.stereo;
            perc_agg_sum += r.perceptual_rewards.aggregate;
            last_perc_metrics = Some(r.perceptual_metrics);
        }

        let vn = self.val_seeds.len().max(1) as f32;
        let descriptor = BehaviorDescriptor {
            spectral_brightness: desc_acc[0] / vn,
            energy_localization: desc_acc[1] / vn,
            temporal_activity: desc_acc[2] / vn,
        };

        // 2. Counterfactual learning progress R_LP and action-shuffled control R_specific
        let l_before = self.validation_obs_loss(&self.base_jepa, &val_transitions);

        let mut jepa_real = self.base_jepa.clone();
        let mut rng_real = Rng::new(train_seed ^ 0x5245_414c);
        jepa_real.train_transitions(
            &adapt_transitions,
            &self.norm,
            self.cfg.jepa_updates,
            self.cfg.jepa_batch_size,
            &mut rng_real,
        )?;
        jepa_real.fit_detached_readout(&adapt_obs, &self.norm, 1.0)?;
        let l_after_real = self.validation_obs_loss(&jepa_real, &val_transitions);

        // Matched-budget action-shuffled adaptation control from exact same base weights
        let n_adapt = adapt_transitions.len();
        let mut shuffled = adapt_transitions.clone();
        for i in 0..n_adapt {
            shuffled[i].action = adapt_transitions[(i + n_adapt / 2 + 7) % n_adapt].action.clone();
        }
        let mut jepa_shuf = self.base_jepa.clone();
        let mut rng_shuf = Rng::new(train_seed ^ 0x5245_414c);
        jepa_shuf.train_transitions(
            &shuffled,
            &self.norm,
            self.cfg.jepa_updates,
            self.cfg.jepa_batch_size,
            &mut rng_shuf,
        )?;
        jepa_shuf.fit_detached_readout(&adapt_obs, &self.norm, 1.0)?;
        let l_after_shuf = self.validation_obs_loss(&jepa_shuf, &val_transitions);

        let r_lp_real = ((l_before - l_after_real) / (l_before + 1e-6)) as f32;
        let r_lp_shuf = ((l_before - l_after_shuf) / (l_before + 1e-6)) as f32;
        let r_specific = r_lp_real - r_lp_shuf;

        // 3. Controllability & shock recovery
        let (controllability, recovery) =
            measure_controllability_and_recovery(&canonical, self.cfg.scouting_rate, self.cfg.control_hz)?;

        // 4. Frozen reference novelty (no search-order confound!)
        let mut dists: Vec<f32> = self
            .reference_descriptors
            .iter()
            .map(|rd| descriptor.distance(rd))
            .collect();
        dists.sort_by(|a, b| a.total_cmp(b));
        let k_nn = dists.len().min(3).max(1);
        let novelty = (dists[..k_nn].iter().sum::<f32>() / (k_nn as f32) * 2.5).clamp(0.0, 1.0);

        // 5. Efficiency relative to declared edge budget
        let edge_frac = (canonical.partial_edges.len() as f32 / MAX_PARTIAL_EDGES as f32)
            .clamp(0.0, 1.0);
        let efficiency = (1.0 - 0.5 * edge_frac).clamp(0.0, 1.0);

        let perceptual = PerceptualRewards {
            headroom: perc_h_sum / vn,
            breathing: perc_b_sum / vn,
            melody_preservation: perc_m_sum / vn,
            stereo: perc_s_sum / vn,
            smoothness: None, // Measured on closed-loop MPC finalists (not prescribed scouting actions)
            aggregate: perc_agg_sum / vn,
        };
        let rewards = RewardVector {
            coherence: coh_sum / vn,
            novelty,
            learning_progress: r_lp_real,
            specific_progress: r_specific,
            controllability,
            recovery,
            diversity: div_sum / vn,
            efficiency,
            perceptual: Some(perceptual),
            preference: None,
        };
        let scalar_score = rewards.score_with_profile(self.cfg.reward_profile);
        let cell = self.bounds.cell_key(descriptor);

        Ok(ArchiveEntry {
            evaluation_index: eval_index,
            genome_digest: canonical.digest(),
            genome: canonical,
            rewards,
            scalar_score,
            perceptual_metrics: last_perc_metrics,
            descriptor,
            cell,
            validation_l_before: l_before,
            validation_l_after_real: l_after_real,
            validation_l_after_shuffled: l_after_shuf,
            energy_ledger_residual: max_ledger_res,
            max_mech_energy_residual: max_mech_res,
        })
    }
}

/// Result comparing Evolutionary Search against an Equal-Budget Random-Topology Control.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchComparisonReport {
    pub budget: usize,
    pub scouting_rate: u32,
    pub reward_profile: RewardProfile,
    pub evolutionary_archive: DiscoveryArchive,
    pub random_control_archive: DiscoveryArchive,
    pub evolved_winner: ArchiveEntry,
    pub random_winner: ArchiveEntry,
}

/// Run Evolutionary Topology Search AND an Equal-Budget Random-Topology Control
/// using the exact same `ScoutingContext` and evaluation count.
pub fn run_matched_topology_search(
    seed: u64,
    cfg: EvolutionConfig,
) -> Result<SearchComparisonReport> {
    let budget = cfg.candidate_budget.max(8);
    let ctx = ScoutingContext::calibrate(seed, cfg)?;

    let mut evo_archive = DiscoveryArchive::new("evolutionary_search", ctx.bounds);
    let mut rnd_archive = DiscoveryArchive::new("random_topology_control", ctx.bounds);

    let mut evo_rng = Rng::new(seed ^ 0x4556_4f4c_5554_494f);
    let mut rnd_rng = Rng::new(seed ^ 0x5241_4e44_4f4d_4354);

    // --- A. Evolutionary Search (founders first, then elite-biased mutations) ---
    // Exclude disconnected control from founder mutations so Condition 5 stays coupled
    let founders: Vec<EmberGenome> = founding_genomes(seed)
        .into_iter()
        .filter(|g| !g.partial_edges.is_empty())
        .collect();

    for eval_idx in 0..budget {
        evo_archive.evaluated_count += 1;
        let candidate = if eval_idx < founders.len() {
            founders[eval_idx].clone()
        } else {
            let sorted = evo_archive.entries_sorted();
            let top_k = sorted.len().min(4).max(1);
            let parent = &sorted[evo_rng.index(top_k)].genome;
            mutate_genome(parent, &mut evo_rng, &format!("evo-cand-{eval_idx:03}"))?
        };
        let train_seed = seed ^ 0x1111_0000 ^ (eval_idx as u64);
        match ctx.evaluate_candidate(&candidate, eval_idx, train_seed) {
            Ok(entry) => {
                evo_archive.insert(entry);
            }
            Err(_) => {
                evo_archive.rejected_count += 1;
            }
        }
    }

    // --- B. Equal-Budget Random-Topology Control (identical evaluation count!) ---
    for eval_idx in 0..budget {
        rnd_archive.evaluated_count += 1;
        let candidate = random_genome(
            &mut rnd_rng,
            &format!("rnd-cand-{eval_idx:03}"),
            "random_control",
        );
        let train_seed = seed ^ 0x2222_0000 ^ (eval_idx as u64);
        match ctx.evaluate_candidate(&candidate, eval_idx, train_seed) {
            Ok(entry) => {
                rnd_archive.insert(entry);
            }
            Err(_) => {
                rnd_archive.rejected_count += 1;
            }
        }
    }

    let evolved_winner = evo_archive
        .best_entry()
        .cloned()
        .ok_or("evolutionary search produced no valid candidates")?;
    let random_winner = rnd_archive
        .best_entry()
        .cloned()
        .ok_or("random control produced no valid candidates")?;

    require(
        evo_archive.evaluated_count == rnd_archive.evaluated_count,
        "evolution and random control evaluation budgets must match identically",
    )?;

    Ok(SearchComparisonReport {
        budget,
        scouting_rate: cfg.scouting_rate,
        reward_profile: cfg.reward_profile,
        evolutionary_archive: evo_archive,
        random_control_archive: rnd_archive,
        evolved_winner,
        random_winner,
    })
}
