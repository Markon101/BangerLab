//! Phase 3 (ECO-01..03): Persistent Musical Ecology Across Full Compositions & Sessions.
//!
//! Strictly separates three memory timescales (each independently resettable and checkpointable):
//!   1. Fast state (`PartialNetwork`, `EnergyReservoirBank`, studio FX)
//!   2. Slow relational plasticity (`PlasticityState`: time-shifted cosine co-activation affinity,
//!      homeostatic founder-anchored weight adaptation bounded within 20% L2 founder radius,
//!      applied strictly at composition boundaries with exact `Delta K = ||K_new - K_old||_F`)
//!   3. Long-term session memory (`LearnerState`: frozen calibration normalizer + immutable founder
//!      JEPA anchor + bounded replay + automatic rollback guard on `ECO-03` adaptation, plus
//!      atomic crash-safe `ecology.json` + idempotent `history.jsonl` performance ledger).

use super::{
    network::PartialNetworkCore,
    perception::{PerceptualAccumulator, PerceptualMetrics, PerceptualRewards},
    predictor::{
        compute_jepa_diagnostics, evaluate_predictor_horizons, AdamWConfig, MultiHorizonCurriculum,
        ObsNormalizer, TinyJepaPredictor, Trajectory,
    },
    study::{EmberEngine, ExcitationBus},
    EmberGenome, WeightedEdge, NUM_PARTIALS, NUM_RESERVOIRS,
};
use crate::{
    analysis::{self, AudioStats},
    modular::contract::{f64_bits, f64_from_bits_field, f64_vec_bits, f64_vec_from_bits_field},
    music::{self, atlas::Atlas, ComposeOptions, Composer, Score},
    render, require,
    rng::Rng,
    save_json, Result,
};
use hound::{SampleFormat, WavSpec, WavWriter};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

pub const ECOLOGY_SCHEMA_VERSION: u32 = 1;

/// Policy governing fast physical state at composition boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum CarryPolicy {
    Reset,
    ReservoirOnly,
    Continuous,
}

/// Policy governing slow structural and predictor plasticity at composition boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum PlasticityMode {
    Off,
    Weights,
    WeightsAndLearner,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EcologyIdentity {
    pub name: String,
    pub seed: u64,
    pub sample_rate: u32,
    pub founder_genome_digest: String,
    pub parent_checkpoint_digest: Option<String>,
    pub checkpoint_digest: String,
    pub performances_committed: u64,
    pub total_frames_experienced: u64,
    pub committed_performance_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlasticityConfig {
    pub beta: f64,
    pub eta: f64,
    pub mu: f64,
    pub max_step_delta: f64,
    pub max_founder_l2_rel: f64,
    pub adapt_reservoirs: bool,
    pub adapt_partials: bool,
}

impl Default for PlasticityConfig {
    fn default() -> Self {
        Self {
            beta: 0.20,
            eta: 0.025,
            mu: 0.05,
            max_step_delta: 0.02,
            max_founder_l2_rel: 0.20,
            adapt_reservoirs: true,
            adapt_partials: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlasticityState {
    pub cfg: PlasticityConfig,
    pub res_affinity_trace: Vec<f64>,
    pub res_affinity_target: Vec<f64>,
    pub part_affinity_trace: Vec<f64>,
    pub part_affinity_target: Vec<f64>,
    pub cumulative_topology_work: f64,
    pub last_applied_l2_delta: f64,
    pub last_effective_operator_delta_k: f64,
    pub last_affinity_change_rms: f64,
}

impl PlasticityState {
    pub fn from_founder(genome: &EmberGenome, cfg: PlasticityConfig) -> Self {
        Self {
            cfg,
            res_affinity_trace: vec![0.0; genome.reservoir_edges.len()],
            res_affinity_target: vec![0.0; genome.reservoir_edges.len()],
            part_affinity_trace: vec![0.0; genome.partial_edges.len()],
            part_affinity_target: vec![0.0; genome.partial_edges.len()],
            cumulative_topology_work: 0.0,
            last_applied_l2_delta: 0.0,
            last_effective_operator_delta_k: 0.0,
            last_affinity_change_rms: 0.0,
        }
    }

    pub fn snapshot_bits(&self) -> Value {
        json!({
            "beta_bits": f64_bits(self.cfg.beta),
            "eta_bits": f64_bits(self.cfg.eta),
            "mu_bits": f64_bits(self.cfg.mu),
            "max_step_delta_bits": f64_bits(self.cfg.max_step_delta),
            "max_founder_l2_rel_bits": f64_bits(self.cfg.max_founder_l2_rel),
            "adapt_reservoirs": self.cfg.adapt_reservoirs,
            "adapt_partials": self.cfg.adapt_partials,
            "res_affinity_trace_bits": f64_vec_bits(&self.res_affinity_trace),
            "res_affinity_target_bits": f64_vec_bits(&self.res_affinity_target),
            "part_affinity_trace_bits": f64_vec_bits(&self.part_affinity_trace),
            "part_affinity_target_bits": f64_vec_bits(&self.part_affinity_target),
            "cumulative_topology_work_bits": f64_bits(self.cumulative_topology_work),
            "last_applied_l2_delta_bits": f64_bits(self.last_applied_l2_delta),
            "last_effective_operator_delta_k_bits": f64_bits(self.last_effective_operator_delta_k),
            "last_affinity_change_rms_bits": f64_bits(self.last_affinity_change_rms),
        })
    }

    pub fn restore_bits(v: &Value) -> Result<Self> {
        let cfg = PlasticityConfig {
            beta: f64_from_bits_field(v, "beta_bits")?,
            eta: f64_from_bits_field(v, "eta_bits")?,
            mu: f64_from_bits_field(v, "mu_bits")?,
            max_step_delta: f64_from_bits_field(v, "max_step_delta_bits")?,
            max_founder_l2_rel: f64_from_bits_field(v, "max_founder_l2_rel_bits")?,
            adapt_reservoirs: v
                .get("adapt_reservoirs")
                .and_then(|x| x.as_bool())
                .ok_or("missing plasticity.adapt_reservoirs")?,
            adapt_partials: v
                .get("adapt_partials")
                .and_then(|x| x.as_bool())
                .ok_or("missing plasticity.adapt_partials")?,
        };
        Ok(Self {
            cfg,
            res_affinity_trace: f64_vec_from_bits_field(v, "res_affinity_trace_bits")?,
            res_affinity_target: f64_vec_from_bits_field(v, "res_affinity_target_bits")?,
            part_affinity_trace: f64_vec_from_bits_field(v, "part_affinity_trace_bits")?,
            part_affinity_target: f64_vec_from_bits_field(v, "part_affinity_target_bits")?,
            cumulative_topology_work: f64_from_bits_field(v, "cumulative_topology_work_bits")?,
            last_applied_l2_delta: f64_from_bits_field(v, "last_applied_l2_delta_bits")?,
            last_effective_operator_delta_k: f64_from_bits_field(
                v,
                "last_effective_operator_delta_k_bits",
            )?,
            last_affinity_change_rms: f64_from_bits_field(v, "last_affinity_change_rms_bits")?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct ThermalState {
    pub retention_ratio: f64,
    pub reservoir_energies: [f64; NUM_RESERVOIRS],
    pub total_dissipated_carryover: f64,
    pub last_dissipated_carryover: f64,
}

impl Default for ThermalState {
    fn default() -> Self {
        Self {
            retention_ratio: 0.20,
            reservoir_energies: [0.0; NUM_RESERVOIRS],
            total_dissipated_carryover: 0.0,
            last_dissipated_carryover: 0.0,
        }
    }
}

impl ThermalState {
    pub fn snapshot(&self) -> Value {
        json!({
            "retention_ratio_bits": f64_bits(self.retention_ratio),
            "reservoir_energies_bits": f64_vec_bits(&self.reservoir_energies),
            "total_dissipated_carryover_bits": f64_bits(self.total_dissipated_carryover),
            "last_dissipated_carryover_bits": f64_bits(self.last_dissipated_carryover),
        })
    }

    pub fn restore(v: &Value) -> Result<Self> {
        let e = f64_vec_from_bits_field(v, "reservoir_energies_bits")?;
        require(e.len() == NUM_RESERVOIRS, "invalid thermal reservoir_energies length")?;
        let mut arr = [0.0_f64; NUM_RESERVOIRS];
        arr.copy_from_slice(&e);
        Ok(Self {
            retention_ratio: f64_from_bits_field(v, "retention_ratio_bits")?,
            reservoir_energies: arr,
            total_dissipated_carryover: f64_from_bits_field(v, "total_dissipated_carryover_bits")?,
            last_dissipated_carryover: f64_from_bits_field(v, "last_dissipated_carryover_bits")?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct LearnerState {
    pub norm: ObsNormalizer,
    pub founder_jepa: TinyJepaPredictor,
    pub active_jepa: TinyJepaPredictor,
    pub founder_val_baseline_nmse: f64,
    pub anchor_lambda: f32,
    pub adapt_updates: usize,
    pub adapt_lr: f32,
    pub adaptations_accepted: u64,
    pub adaptations_rejected: u64,
    pub last_adaptation_note: String,
    pub founder_replay: Vec<Trajectory>,
    pub session_replay: Vec<Trajectory>,
    pub max_session_replay: usize,
}

impl LearnerState {
    pub fn calibrate_founder(founder: &EmberGenome, rate: u32, seed: u64) -> Result<Self> {
        let cal_secs = 2.4;
        let cal_frames = (cal_secs * f64::from(rate)).round() as usize;
        let bus1 = ExcitationBus::build_study_bus(rate, cal_secs, seed ^ 0xec01_0001);
        let bus2 = ExcitationBus::build_study_bus(rate, cal_secs, seed ^ 0xec01_0002);

        let collect = |b: &ExcitationBus, s: u64| -> Result<Trajectory> {
            let mut eng = EmberEngine::new(founder.clone(), rate, true, false)?;
            let mut rng = Rng::new(s);
            let mut cur = [0.0_f32; super::ACTION_DIM];
            let mut act_fn = |tick: u64| -> [f32; super::ACTION_DIM] {
                if tick % 8 == 0 {
                    for k in 0..super::ACTION_DIM {
                        cur[k] = (0.45 * cur[k] + 0.55 * rng.signed() * 0.85).clamp(-1.0, 1.0);
                    }
                }
                cur
            };
            let mut ol = vec![0.0_f32; cal_frames];
            let mut or = vec![0.0_f32; cal_frames];
            let mut tr = Trajectory {
                obs: Vec::new(),
                actions: Vec::new(),
            };
            eng.render_slice(
                &b.dry_l[..cal_frames],
                &b.dry_r[..cal_frames],
                &b.excite_l[..cal_frames],
                &b.excite_r[..cal_frames],
                &mut ol,
                &mut or,
                None,
                None,
                Some(&mut act_fn),
                Some(&mut tr),
            )?;
            Ok(tr)
        };

        let t1 = collect(&bus1, seed ^ 0xec01_1001)?;
        let t2 = collect(&bus2, seed ^ 0xec01_1002)?;
        let mut cal_obs = t1.obs.clone();
        cal_obs.extend_from_slice(&t2.obs);
        let mut norm = ObsNormalizer::new();
        norm.fit_calibration(&cal_obs)?;

        let trajs = vec![t1, t2];
        let mut rng = Rng::new(seed ^ 0xec01_5555);
        let sched = MultiHorizonCurriculum {
            batch_size: 24,
            stages: [(16, 1), (24, 4), (32, 8)],
        }
        .build_schedule(&trajs, &mut rng)?;

        let mut jepa = TinyJepaPredictor::new_named(
            "ecology_jepa",
            seed ^ 0xec01_7777,
            AdamWConfig {
                lr: 0.0008,
                ..AdamWConfig::default()
            },
        );
        jepa.train_on_window_schedule(&trajs, &sched, &norm, None)?;
        jepa.fit_detached_readout(&cal_obs, &norm, 2.0)?;

        let base_eval = evaluate_predictor_horizons(&jepa, &trajs, &norm, &[1, 5]);
        let baseline = base_eval.teacher_forced_1step_nmse;

        Ok(Self {
            norm,
            founder_jepa: jepa.clone(),
            active_jepa: jepa,
            founder_val_baseline_nmse: baseline,
            anchor_lambda: 0.02,
            adapt_updates: 8,
            adapt_lr: 2e-5,
            adaptations_accepted: 0,
            adaptations_rejected: 0,
            last_adaptation_note: "founder_calibrated".into(),
            founder_replay: trajs,
            session_replay: Vec::new(),
            max_session_replay: 4,
        })
    }

    /// Bounded ECO-03 predictor adaptation with anchor penalty `lambda ||theta - theta_0||^2`
    /// and automatic rollback if effective rank drops or founder validation degrades > 10%.
    pub fn try_bounded_adapt(&mut self, current_traj: &Trajectory, seed: u64) -> Result<bool> {
        if current_traj.step_count() < 16 {
            self.adaptations_rejected += 1;
            self.last_adaptation_note = "rejected: trajectory shorter than 16 steps".into();
            return Ok(false);
        }

        // Mix 50% current trajectory, 25% historical session replay, 25% immutable founder replay
        let mut pool = Vec::new();
        pool.push(current_traj.clone());
        pool.push(current_traj.clone());
        if let Some(hist) = self.session_replay.last() {
            pool.push(hist.clone());
        } else {
            pool.push(current_traj.clone());
        }
        if let Some(fnd) = self.founder_replay.first() {
            pool.push(fnd.clone());
        }

        let mut candidate = self.active_jepa.clone();
        candidate.opt.lr = self.adapt_lr;
        let mut rng = Rng::new(seed ^ 0xec03_ada9);
        let sched = MultiHorizonCurriculum {
            batch_size: 16,
            stages: [(self.adapt_updates, 4), (0, 1), (0, 1)],
        }
        .build_schedule(&pool, &mut rng)?;
        candidate.train_on_window_schedule(
            &pool,
            &sched,
            &self.norm,
            Some((&self.founder_jepa, self.anchor_lambda)),
        )?;

        // Rollback gates (Astra §3.5):
        // 1. Effective rank >= 8.0 on founder validation
        // 2. Founder validation error deteriorates by <= 10%
        let mut founder_trans = Vec::new();
        for tr in &self.founder_replay {
            founder_trans.extend(tr.to_transitions());
        }
        let diag = compute_jepa_diagnostics(&candidate, &founder_trans, &self.norm);
        let eval_after = evaluate_predictor_horizons(&candidate, &self.founder_replay, &self.norm, &[1, 5]);
        let max_allowed = self.founder_val_baseline_nmse * 1.10 + 1e-4;

        let accepted = diag.effective_rank >= 8.0
            && eval_after.teacher_forced_1step_nmse.is_finite()
            && eval_after.teacher_forced_1step_nmse <= max_allowed;

        if accepted {
            self.active_jepa = candidate;
            self.adaptations_accepted += 1;
            self.last_adaptation_note = format!(
                "accepted: r_eff={:.2}, founder_tf1={:.4} (limit={:.4})",
                diag.effective_rank, eval_after.teacher_forced_1step_nmse, max_allowed
            );
            if self.session_replay.len() >= self.max_session_replay {
                self.session_replay.remove(0);
            }
            self.session_replay.push(current_traj.clone());
        } else {
            self.adaptations_rejected += 1;
            self.last_adaptation_note = format!(
                "rolled_back: r_eff={:.2}, founder_tf1={:.4} > limit={:.4}",
                diag.effective_rank, eval_after.teacher_forced_1step_nmse, max_allowed
            );
        }
        Ok(accepted)
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "norm": self.norm.snapshot(),
            "founder_jepa": self.founder_jepa.snapshot(),
            "active_jepa": self.active_jepa.snapshot(),
            "founder_val_baseline_nmse_bits": f64_bits(self.founder_val_baseline_nmse),
            "anchor_lambda_bits": u64::from(self.anchor_lambda.to_bits()),
            "adapt_updates": self.adapt_updates,
            "adapt_lr_bits": u64::from(self.adapt_lr.to_bits()),
            "adaptations_accepted": self.adaptations_accepted,
            "adaptations_rejected": self.adaptations_rejected,
            "last_adaptation_note": self.last_adaptation_note,
        })
    }

    pub fn restore(v: &Value) -> Result<Self> {
        let norm = ObsNormalizer::restore(v.get("norm").ok_or("missing learner.norm")?)?;
        let mut founder_jepa = TinyJepaPredictor::new(0, AdamWConfig::default());
        founder_jepa.restore(v.get("founder_jepa").ok_or("missing learner.founder_jepa")?)?;
        let mut active_jepa = TinyJepaPredictor::new(0, AdamWConfig::default());
        active_jepa.restore(v.get("active_jepa").ok_or("missing learner.active_jepa")?)?;
        let founder_val_baseline_nmse = f64_from_bits_field(v, "founder_val_baseline_nmse_bits")?;
        let anchor_lambda = f32::from_bits(
            u32::try_from(
                v.get("anchor_lambda_bits")
                    .and_then(|x| x.as_u64())
                    .ok_or("missing anchor_lambda_bits")?,
            )
            .map_err(|_| "invalid anchor_lambda_bits")?,
        );
        let adapt_updates = v
            .get("adapt_updates")
            .and_then(|x| x.as_u64())
            .ok_or("missing adapt_updates")? as usize;
        let adapt_lr = f32::from_bits(
            u32::try_from(
                v.get("adapt_lr_bits")
                    .and_then(|x| x.as_u64())
                    .ok_or("missing adapt_lr_bits")?,
            )
            .map_err(|_| "invalid adapt_lr_bits")?,
        );
        let adaptations_accepted = v
            .get("adaptations_accepted")
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        let adaptations_rejected = v
            .get("adaptations_rejected")
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        let last_adaptation_note = v
            .get("last_adaptation_note")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        Ok(Self {
            norm,
            founder_jepa,
            active_jepa,
            founder_val_baseline_nmse,
            anchor_lambda,
            adapt_updates,
            adapt_lr,
            adaptations_accepted,
            adaptations_rejected,
            last_adaptation_note,
            founder_replay: Vec::new(),
            session_replay: Vec::new(),
            max_session_replay: 4,
        })
    }
}

/// Append-only ledger record for each committed composition performance.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PerformanceLedgerEntry {
    pub performance_id: String,
    pub status: String,
    pub source_label: String,
    pub input_digest: String,
    pub output_digest: String,
    pub frames: usize,
    pub plasticity_mode: PlasticityMode,
    pub carry_policy: CarryPolicy,
    pub virtual_gap_seconds: f64,
    pub founder_l2_distance: f64,
    pub effective_operator_delta_k: f64,
    pub affinity_change_rms: f64,
    pub carryover_dissipated: f64,
    pub learner_accepted: Option<bool>,
    pub pre_checkpoint_digest: String,
    pub post_checkpoint_digest: String,
}

/// Full persistent musical ecology with separated fast/slow/long-term state.
#[derive(Clone, Debug)]
pub struct EmberEcology {
    pub schema_version: u32,
    pub identity: EcologyIdentity,
    pub founder_genome: EmberGenome,
    pub active_genome: EmberGenome,
    pub plasticity: PlasticityState,
    pub thermal: ThermalState,
    pub learner: LearnerState,
}

fn fnv_bytes(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn fnv_f32_pair(a: &[f32], b: &[f32]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for (&x, &y) in a.iter().zip(b.iter()) {
        for byte in x.to_bits().to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x100000001b3);
        }
        for byte in y.to_bits().to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    format!("{h:016x}")
}

fn write_wav_atomic(path: &Path, rate: u32, left: &[f32], right: &[f32]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("wav.tmp");
    let spec = WavSpec {
        channels: 2,
        sample_rate: rate,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    {
        let mut writer = WavWriter::create(&tmp, spec)?;
        for (&l, &r) in left.iter().zip(right.iter()) {
            writer.write_sample(l)?;
            writer.write_sample(r)?;
        }
        writer.finalize()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Compute signed time-shifted cosine co-activation `C_ij = A_aligned - A_shifted`
/// over 100 Hz nonnegative per-unit energy traces (Astra §3.2).
pub fn compute_signed_affinities(
    traces: &[Vec<f64>],
    edges: &[WeightedEdge],
    node_count: usize,
) -> Vec<f64> {
    if edges.is_empty() {
        return Vec::new();
    }
    // Filter to active ticks and compute normalized u_i(t) = sqrt(E_i / (sum E + eps))
    let mut active_u: Vec<Vec<f64>> = Vec::new();
    for frame_e in traces {
        if frame_e.len() != node_count {
            continue;
        }
        let total: f64 = frame_e.iter().map(|&x| x.max(0.0)).sum();
        if total <= 1e-6 {
            continue;
        }
        let inv = 1.0 / (total + 1e-12);
        let u: Vec<f64> = frame_e.iter().map(|&e| (e.max(0.0) * inv).sqrt()).collect();
        active_u.push(u);
    }

    let t_len = active_u.len();
    if t_len < 20 {
        return vec![0.0; edges.len()];
    }

    // Deterministic multi-shift control at 0.37s, 0.73s, 1.31s (37, 73, 131 ticks @ 100 Hz)
    const SHIFTS: [usize; 3] = [37, 73, 131];
    let mut out = Vec::with_capacity(edges.len());

    for e in edges {
        let a = usize::from(e.a);
        let b = usize::from(e.b);

        let mut dot = 0.0_f64;
        let mut na = 0.0_f64;
        let mut nb = 0.0_f64;
        for u in &active_u {
            let ua = u[a];
            let ub = u[b];
            dot += ua * ub;
            na += ua * ua;
            nb += ub * ub;
        }
        let a_aligned = dot / ((na * nb).sqrt() + 1e-12);

        let mut sh_sum = 0.0_f64;
        let mut sh_cnt = 0usize;
        for &sh in &SHIFTS {
            if t_len > sh + 8 {
                let mut sd = 0.0_f64;
                let mut sna = 0.0_f64;
                let mut snb = 0.0_f64;
                for t in 0..(t_len - sh) {
                    let ua = active_u[t][a];
                    let ub = active_u[t + sh][b];
                    sd += ua * ub;
                    sna += ua * ua;
                    snb += ub * ub;
                }
                sh_sum += sd / ((sna * snb).sqrt() + 1e-12);
                sh_cnt += 1;
            }
        }
        let a_shifted = if sh_cnt > 0 {
            sh_sum / (sh_cnt as f64)
        } else {
            0.0
        };
        out.push((a_aligned - a_shifted).clamp(-1.0, 1.0));
    }
    out
}

/// Apply bounded homeostatic founder-anchored weight plasticity with joint L2 founder-radius
/// projection (Astra §3.2). Returns `(updated_edges, applied_l2_delta, affinity_change_rms)`.
fn apply_edge_plasticity(
    founder_edges: &[WeightedEdge],
    active_edges: &[WeightedEdge],
    trace: &mut [f64],
    target: &[f64],
    signed_c: &[f64],
    cfg: &PlasticityConfig,
) -> (Vec<WeightedEdge>, f64, f64) {
    let n = active_edges.len();
    if n == 0 {
        return (Vec::new(), 0.0, 0.0);
    }
    let mut aff_sq = 0.0_f64;
    let mut cand_w = Vec::with_capacity(n);
    for i in 0..n {
        let prev_c = trace[i];
        let next_c = (1.0 - cfg.beta) * prev_c + cfg.beta * signed_c[i];
        trace[i] = next_c;
        let dc = next_c - prev_c;
        aff_sq += dc * dc;

        let w0 = f64::from(founder_edges[i].weight);
        let w = f64::from(active_edges[i].weight);
        let step = (cfg.eta * (next_c - target[i]) - cfg.mu * (w - w0))
            .clamp(-cfg.max_step_delta, cfg.max_step_delta);
        cand_w.push((w + step).clamp(0.05, 1.0));
    }

    // Joint projection onto L2 ball around founder weights (`<= max_founder_l2_rel * ||w0||_2`)
    let w0_norm = founder_edges
        .iter()
        .map(|e| f64::from(e.weight).powi(2))
        .sum::<f64>()
        .sqrt();
    let max_disp = cfg.max_founder_l2_rel * w0_norm;
    let disp_norm = cand_w
        .iter()
        .zip(founder_edges.iter())
        .map(|(&w, e)| (w - f64::from(e.weight)).powi(2))
        .sum::<f64>()
        .sqrt();
    if disp_norm > max_disp && disp_norm > 1e-12 {
        let scale = max_disp / disp_norm;
        for (i, w) in cand_w.iter_mut().enumerate() {
            let w0 = f64::from(founder_edges[i].weight);
            *w = (w0 + (*w - w0) * scale).clamp(0.05, 1.0);
        }
    }

    let mut applied_sq = 0.0_f64;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let old_w = f64::from(active_edges[i].weight);
        let new_w = cand_w[i] as f32;
        applied_sq += (f64::from(new_w) - old_w).powi(2);
        out.push(WeightedEdge::new(active_edges[i].a, active_edges[i].b, new_w));
    }
    (out, applied_sq.sqrt(), (aff_sq / n as f64).sqrt())
}

/// Build an equal-displacement shuffled-delta control genome (E3/E4 in Astra §4),
/// permuting signed weight deltas across existing edges while preserving edge count,
/// stability bounds, and founder L2 displacement.
pub fn shuffled_delta_control_genome(
    founder: &EmberGenome,
    learned: &EmberGenome,
    perm_seed: u64,
) -> Result<EmberGenome> {
    let mut rng = Rng::new(perm_seed);
    let permute_edges = |f_edges: &[WeightedEdge], l_edges: &[WeightedEdge], r: &mut Rng| -> Vec<WeightedEdge> {
        let n = f_edges.len();
        if n == 0 {
            return Vec::new();
        }
        let mut deltas: Vec<f64> = f_edges
            .iter()
            .zip(l_edges.iter())
            .map(|(fe, le)| f64::from(le.weight) - f64::from(fe.weight))
            .collect();
        let target_norm = deltas.iter().map(|d| d * d).sum::<f64>().sqrt();
        for i in (1..n).rev() {
            let j = r.index(i + 1);
            deltas.swap(i, j);
        }
        let mut ws: Vec<f64> = f_edges
            .iter()
            .zip(deltas.iter())
            .map(|(fe, &d)| (f64::from(fe.weight) + d).clamp(0.05, 1.0))
            .collect();
        // Re-match exact L2 displacement from founder where feasible
        let actual_norm = ws
            .iter()
            .zip(f_edges.iter())
            .map(|(&w, fe)| (w - f64::from(fe.weight)).powi(2))
            .sum::<f64>()
            .sqrt();
        if actual_norm > 1e-12 && target_norm > 1e-12 {
            let scale = (target_norm / actual_norm).min(1.5);
            for (i, w) in ws.iter_mut().enumerate() {
                let w0 = f64::from(f_edges[i].weight);
                *w = (w0 + (*w - w0) * scale).clamp(0.05, 1.0);
            }
        }
        f_edges
            .iter()
            .zip(ws.iter())
            .map(|(fe, &w)| WeightedEdge::new(fe.a, fe.b, w as f32))
            .collect()
    };

    let mut ctrl = learned.clone();
    ctrl.id = format!("{}-shuf-{:04x}", learned.id, perm_seed & 0xffff);
    ctrl.reservoir_edges = permute_edges(&founder.reservoir_edges, &learned.reservoir_edges, &mut rng);
    ctrl.partial_edges = permute_edges(&founder.partial_edges, &learned.partial_edges, &mut rng);
    ctrl.canonicalized()
}

/// Render any BangerLab symbolic `Score` through the native offline renderer into a
/// deterministic stereo `ExcitationBus` (optionally capped to `max_seconds` and RMS-matched).
pub fn render_score_to_excitation_bus(
    score: &Score,
    rate: u32,
    max_seconds: Option<f64>,
    target_rms: Option<f64>,
) -> Result<ExcitationBus> {
    let opts = render::Options {
        rate,
        threads: 2,
        memory_mib: 96,
        slab: 8192,
    };
    struct BusSink {
        raw_l: Vec<f32>,
        raw_r: Vec<f32>,
        max_frames: Option<usize>,
    }
    impl render::Sink for BusSink {
        fn mix(&mut self, _raw: &[crate::dsp::Stereo], master: &[crate::dsp::Stereo]) -> Result<()> {
            for sample in master {
                if let Some(lim) = self.max_frames {
                    if self.raw_l.len() >= lim {
                        break;
                    }
                }
                self.raw_l.push(sample[0]);
                self.raw_r.push(sample[1]);
            }
            Ok(())
        }
    }
    let mut sink = BusSink {
        raw_l: Vec::new(),
        raw_r: Vec::new(),
        max_frames: max_seconds.map(|s| (s * f64::from(rate)).round() as usize),
    };
    let _report = render::process(score, opts, &mut sink)?;
    let (raw_l, raw_r) = (sink.raw_l, sink.raw_r);
    let frames = raw_l.len();
    require(frames > 0, "rendered score produced zero frames")?;

    let mut sq = 0.0_f64;
    for (&l, &r) in raw_l.iter().zip(raw_r.iter()) {
        sq += 0.5 * (f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r));
    }
    let rms = (sq / frames as f64).sqrt();
    let norm_gain = match target_rms {
        Some(tgt) if rms > 1e-6 => (tgt / rms).clamp(0.15, 4.0) as f32,
        _ => 1.0_f32,
    };

    let dry_l: Vec<f32> = raw_l.iter().map(|&x| x * norm_gain * 0.44).collect();
    let dry_r: Vec<f32> = raw_r.iter().map(|&x| x * norm_gain * 0.44).collect();
    let excite_l: Vec<f32> = raw_l.iter().map(|&x| x * norm_gain * 0.82).collect();
    let excite_r: Vec<f32> = raw_r.iter().map(|&x| x * norm_gain * 0.82).collect();
    let digest = fnv_f32_pair(&excite_l, &excite_r);
    Ok(ExcitationBus {
        rate,
        frames,
        dry_l,
        dry_r,
        excite_l,
        excite_r,
        digest,
    })
}

/// Output returned after performing a composition through an `EmberEcology`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PerformanceReport {
    pub ecology_name: String,
    pub ledger_entry: PerformanceLedgerEntry,
    pub perceptual_metrics: PerceptualMetrics,
    pub perceptual_rewards: PerceptualRewards,
    pub audio_peak: f64,
    pub audio_rms: [f64; 2],
    pub out_wav: Option<String>,
}

impl EmberEcology {
    pub fn create(
        dir: &Path,
        name: String,
        founder_genome: EmberGenome,
        rate: u32,
        seed: u64,
    ) -> Result<Self> {
        let founder = founder_genome.canonicalized()?;
        let learner = LearnerState::calibrate_founder(&founder, rate, seed)?;
        let plasticity = PlasticityState::from_founder(&founder, PlasticityConfig::default());
        let thermal = ThermalState::default();
        let identity = EcologyIdentity {
            name,
            seed,
            sample_rate: rate,
            founder_genome_digest: founder.digest(),
            parent_checkpoint_digest: None,
            checkpoint_digest: String::new(),
            performances_committed: 0,
            total_frames_experienced: 0,
            committed_performance_ids: Vec::new(),
        };
        let mut eco = Self {
            schema_version: ECOLOGY_SCHEMA_VERSION,
            identity,
            founder_genome: founder.clone(),
            active_genome: founder,
            plasticity,
            thermal,
            learner,
        };
        eco.identity.checkpoint_digest = eco.compute_digest();
        eco.save_atomic(dir)?;
        Ok(eco)
    }

    pub fn snapshot(&self) -> Value {
        let edges_bits = |es: &[WeightedEdge]| -> Vec<[u64; 3]> {
            es.iter()
                .map(|e| [u64::from(e.a), u64::from(e.b), u64::from(e.weight.to_bits())])
                .collect()
        };
        json!({
            "schema_version": self.schema_version,
            "identity": self.identity,
            "founder_genome": self.founder_genome,
            "active_genome": self.active_genome,
            "active_res_edges_bits": edges_bits(&self.active_genome.reservoir_edges),
            "active_part_edges_bits": edges_bits(&self.active_genome.partial_edges),
            "plasticity": self.plasticity.snapshot_bits(),
            "thermal": self.thermal.snapshot(),
            "learner": self.learner.snapshot(),
        })
    }

    pub fn compute_digest(&self) -> String {
        let payload = json!({
            "schema_version": self.schema_version,
            "founder_genome": self.founder_genome.digest(),
            "active_genome": self.active_genome.digest(),
            "plasticity": self.plasticity.snapshot_bits(),
            "thermal": self.thermal.snapshot(),
            "learner": self.learner.snapshot(),
            "performances_committed": self.identity.performances_committed,
        });
        fnv_bytes(&serde_json::to_vec(&payload).unwrap_or_default())
    }

    pub fn save_atomic(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        let path = dir.join("ecology.json");
        let tmp = dir.join("ecology.json.tmp");
        let bytes = serde_json::to_vec_pretty(&self.snapshot())?;
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
        }
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn open(dir: &Path) -> Result<Self> {
        let bytes = fs::read(dir.join("ecology.json"))?;
        let v: Value = serde_json::from_slice(&bytes)?;
        let schema_version = v
            .get("schema_version")
            .and_then(|x| x.as_u64())
            .ok_or("missing ecology schema_version")? as u32;
        require(
            schema_version == ECOLOGY_SCHEMA_VERSION,
            format!("unsupported ecology schema version {schema_version}"),
        )?;
        let identity: EcologyIdentity =
            serde_json::from_value(v.get("identity").cloned().ok_or("missing identity")?)?;
        let founder_genome: EmberGenome = serde_json::from_value(
            v.get("founder_genome").cloned().ok_or("missing founder_genome")?,
        )?;
        let mut active_genome: EmberGenome = serde_json::from_value(
            v.get("active_genome").cloned().ok_or("missing active_genome")?,
        )?;
        let decode_edges = |key: &str| -> Result<Vec<WeightedEdge>> {
            let arr = v
                .get(key)
                .and_then(|x| x.as_array())
                .ok_or_else(|| format!("missing {key}"))?;
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                let tup = item.as_array().ok_or("invalid edge tuple")?;
                require(tup.len() == 3, "edge tuple must have 3 items")?;
                let a = u8::try_from(tup[0].as_u64().ok_or("bad edge a")?)
                    .map_err(|_| "edge a out of range")?;
                let b = u8::try_from(tup[1].as_u64().ok_or("bad edge b")?)
                    .map_err(|_| "edge b out of range")?;
                let wb = u32::try_from(tup[2].as_u64().ok_or("bad edge weight bits")?)
                    .map_err(|_| "edge weight bits out of range")?;
                out.push(WeightedEdge::new(a, b, f32::from_bits(wb)));
            }
            Ok(out)
        };
        active_genome.reservoir_edges = decode_edges("active_res_edges_bits")?;
        active_genome.partial_edges = decode_edges("active_part_edges_bits")?;
        let plasticity =
            PlasticityState::restore_bits(v.get("plasticity").ok_or("missing plasticity")?)?;
        let thermal = ThermalState::restore(v.get("thermal").ok_or("missing thermal")?)?;
        let learner = LearnerState::restore(v.get("learner").ok_or("missing learner")?)?;
        let eco = Self {
            schema_version,
            identity,
            founder_genome,
            active_genome,
            plasticity,
            thermal,
            learner,
        };
        let actual_digest = eco.compute_digest();
        require(
            actual_digest == eco.identity.checkpoint_digest,
            format!(
                "ecology checkpoint digest mismatch: expected {}, got {}",
                eco.identity.checkpoint_digest, actual_digest
            ),
        )?;
        Ok(eco)
    }

    pub fn branch(src_dir: &Path, dst_dir: &Path, new_name: Option<String>) -> Result<Self> {
        let mut eco = Self::open(src_dir)?;
        eco.identity.parent_checkpoint_digest = Some(eco.identity.checkpoint_digest.clone());
        if let Some(n) = new_name {
            eco.identity.name = n;
        }
        eco.identity.checkpoint_digest = eco.compute_digest();
        eco.save_atomic(dst_dir)?;
        let src_hist = src_dir.join("history.jsonl");
        if src_hist.exists() {
            fs::copy(src_hist, dst_dir.join("history.jsonl"))?;
        }
        Ok(eco)
    }

    pub fn founder_l2_distance(&self) -> f64 {
        let mut sq = 0.0_f64;
        for (a, b) in self
            .founder_genome
            .partial_edges
            .iter()
            .zip(self.active_genome.partial_edges.iter())
        {
            let d = f64::from(b.weight) - f64::from(a.weight);
            sq += d * d;
        }
        for (a, b) in self
            .founder_genome
            .reservoir_edges
            .iter()
            .zip(self.active_genome.reservoir_edges.iter())
        {
            let d = f64::from(b.weight) - f64::from(a.weight);
            sq += d * d;
        }
        sq.sqrt()
    }

    /// Perform an `ExcitationBus` inside this ecology.
    /// When `persist_dir` is `Some`, commits atomically and idempotently (rejecting duplicate
    /// `performance_id` so interrupted renders can never double-learn!).
    /// When `persist_dir` is `None`, performs in memory (used by read-only `compare` clones).
    #[allow(clippy::too_many_arguments)]
    pub fn perform_bus(
        &mut self,
        persist_dir: Option<&Path>,
        performance_id: &str,
        source_label: &str,
        bus: &ExcitationBus,
        plasticity_mode: PlasticityMode,
        carry_policy: CarryPolicy,
        virtual_gap_seconds: f64,
        out_wav: Option<&Path>,
    ) -> Result<(PerformanceReport, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Trajectory)> {
        require(
            bus.rate == self.identity.sample_rate,
            format!("bus rate {} != ecology rate {}", bus.rate, self.identity.sample_rate),
        )?;
        require(
            virtual_gap_seconds.is_finite() && virtual_gap_seconds >= 0.0,
            "virtual_gap_seconds must be finite and >= 0",
        )?;
        if persist_dir.is_some() {
            require(
                !self
                    .identity
                    .committed_performance_ids
                    .iter()
                    .any(|id| id == performance_id),
                format!(
                    "performance_id '{performance_id}' already committed (idempotency guard prevents double-learning)"
                ),
            )?;
        }

        let pre_digest = self.identity.checkpoint_digest.clone();
        let mut eng = EmberEngine::new(self.active_genome.clone(), bus.rate, true, true)?;

        // Apply explicit thermal carryover policy before performance begins
        let mut carryover_dissipated = 0.0_f64;
        match carry_policy {
            CarryPolicy::Reset => {
                carryover_dissipated = self.thermal.reservoir_energies.iter().sum::<f64>();
            }
            CarryPolicy::ReservoirOnly | CarryPolicy::Continuous => {
                let mut carry_e = [0.0_f64; NUM_RESERVOIRS];
                for i in 0..NUM_RESERVOIRS {
                    let prev = self.thermal.reservoir_energies[i];
                    let decay = (-eng.reservoirs.damping[i] * virtual_gap_seconds).exp();
                    let kept = if carry_policy == CarryPolicy::ReservoirOnly {
                        self.thermal.retention_ratio * prev * decay
                    } else {
                        prev * decay
                    };
                    carry_e[i] = kept.max(0.0);
                    carryover_dissipated += (prev - carry_e[i]).max(0.0);
                }
                eng.reservoirs = super::reservoir::EnergyReservoirBank::from_genome(
                    &self.active_genome,
                    carry_e,
                )?;
            }
        }

        let mut out_l = vec![0.0_f32; bus.frames];
        let mut out_r = vec![0.0_f32; bus.frames];
        let mut wet_only_l = vec![0.0_f32; bus.frames];
        let mut wet_only_r = vec![0.0_f32; bus.frames];
        let mut perc = PerceptualAccumulator::new(bus.rate);
        let mut traj = Trajectory {
            obs: Vec::new(),
            actions: Vec::new(),
        };
        let mut res_traces: Vec<Vec<f64>> = Vec::new();
        let mut part_traces: Vec<Vec<f64>> = Vec::new();
        let mut on_tick = |re: &[f64; NUM_RESERVOIRS], pe: &[f64; NUM_PARTIALS]| {
            res_traces.push(re.to_vec());
            part_traces.push(pe.to_vec());
        };

        eng.render_slice_instrumented(
            &bus.dry_l,
            &bus.dry_r,
            &bus.excite_l,
            &bus.excite_r,
            &mut out_l,
            &mut out_r,
            Some(&self.learner.active_jepa),
            Some(&self.learner.norm),
            None,
            Some(&mut traj),
            Some(&mut perc),
            Some(&mut on_tick),
        )?;

        for i in 0..bus.frames {
            wet_only_l[i] = out_l[i] - bus.dry_l[i];
            wet_only_r[i] = out_r[i] - bus.dry_r[i];
        }

        let (perceptual_metrics, perceptual_rewards) = perc.finalize(&[]);
        if let Some(p) = out_wav {
            write_wav_atomic(p, bus.rate, &out_l, &out_r)?;
        }

        // Persist updated thermal end-state for optional carryover into future performances
        self.thermal.reservoir_energies = eng.reservoirs.energy;
        self.thermal.last_dissipated_carryover = carryover_dissipated;
        self.thermal.total_dissipated_carryover += carryover_dissipated;

        // Apply composition-boundary slow relational plasticity
        let mut delta_k = 0.0_f64;
        let mut aff_rms = 0.0_f64;
        let mut learner_accepted = None;

        if matches!(
            plasticity_mode,
            PlasticityMode::Weights | PlasticityMode::WeightsAndLearner
        ) {
            let old_core = PartialNetworkCore::from_genome(bus.rate, 110.0, &self.active_genome)?;
            let mut total_l2 = 0.0_f64;

            if self.plasticity.cfg.adapt_partials {
                let c_part = compute_signed_affinities(
                    &part_traces,
                    &self.active_genome.partial_edges,
                    NUM_PARTIALS,
                );
                let (new_pe, dl2, arms) = apply_edge_plasticity(
                    &self.founder_genome.partial_edges,
                    &self.active_genome.partial_edges,
                    &mut self.plasticity.part_affinity_trace,
                    &self.plasticity.part_affinity_target,
                    &c_part,
                    &self.plasticity.cfg,
                );
                self.active_genome.partial_edges = new_pe;
                total_l2 += dl2 * dl2;
                aff_rms = arms;
            }
            if self.plasticity.cfg.adapt_reservoirs {
                let c_res = compute_signed_affinities(
                    &res_traces,
                    &self.active_genome.reservoir_edges,
                    NUM_RESERVOIRS,
                );
                let (new_re, dl2, _arms) = apply_edge_plasticity(
                    &self.founder_genome.reservoir_edges,
                    &self.active_genome.reservoir_edges,
                    &mut self.plasticity.res_affinity_trace,
                    &self.plasticity.res_affinity_target,
                    &c_res,
                    &self.plasticity.cfg,
                );
                self.active_genome.reservoir_edges = new_re;
                total_l2 += dl2 * dl2;
            }
            self.active_genome = self.active_genome.canonicalized()?;
            let new_core = PartialNetworkCore::from_genome(bus.rate, 110.0, &self.active_genome)?;
            let (frob_dk, _rel_dk) = new_core.stiffness_operator_distance(&old_core);
            delta_k = frob_dk;
            self.plasticity.last_applied_l2_delta = total_l2.sqrt();
            self.plasticity.last_effective_operator_delta_k = delta_k;
            self.plasticity.last_affinity_change_rms = aff_rms;
        }

        if plasticity_mode == PlasticityMode::WeightsAndLearner {
            let adapt_seed = self.identity.seed ^ self.identity.performances_committed ^ 0xec03_0001;
            learner_accepted = Some(self.learner.try_bounded_adapt(&traj, adapt_seed)?);
        }

        let output_digest = fnv_f32_pair(&out_l, &out_r);
        let mut peak = 0.0_f64;
        let mut sq_l = 0.0_f64;
        let mut sq_r = 0.0_f64;
        for (&l, &r) in out_l.iter().zip(out_r.iter()) {
            peak = peak.max(f64::from(l).abs()).max(f64::from(r).abs());
            sq_l += f64::from(l) * f64::from(l);
            sq_r += f64::from(r) * f64::from(r);
        }
        let nf = bus.frames.max(1) as f64;

        let post_digest = if persist_dir.is_some() {
            self.identity.performances_committed += 1;
            self.identity.total_frames_experienced += bus.frames as u64;
            self.identity
                .committed_performance_ids
                .push(performance_id.to_string());
            self.identity.parent_checkpoint_digest = Some(pre_digest.clone());
            self.identity.checkpoint_digest = self.compute_digest();
            self.identity.checkpoint_digest.clone()
        } else {
            self.compute_digest()
        };

        let ledger_entry = PerformanceLedgerEntry {
            performance_id: performance_id.to_string(),
            status: "committed".into(),
            source_label: source_label.to_string(),
            input_digest: bus.digest.clone(),
            output_digest,
            frames: bus.frames,
            plasticity_mode,
            carry_policy,
            virtual_gap_seconds,
            founder_l2_distance: self.founder_l2_distance(),
            effective_operator_delta_k: delta_k,
            affinity_change_rms: aff_rms,
            carryover_dissipated,
            learner_accepted,
            pre_checkpoint_digest: pre_digest,
            post_checkpoint_digest: post_digest,
        };

        if let Some(dir) = persist_dir {
            self.save_atomic(dir)?;
            let mut f = OpenOptions::new()
                .create(true)
                .append(true)
                .open(dir.join("history.jsonl"))?;
            writeln!(f, "{}", serde_json::to_string(&ledger_entry)?)?;
            f.sync_all()?;
        }

        let report = PerformanceReport {
            ecology_name: self.identity.name.clone(),
            ledger_entry,
            perceptual_metrics,
            perceptual_rewards,
            audio_peak: peak,
            audio_rms: [(sq_l / nf).sqrt(), (sq_r / nf).sqrt()],
            out_wav: out_wav.map(|p| p.display().to_string()),
        };

        Ok((report, out_l, out_r, wet_only_l, wet_only_r, traj))
    }
}

/// Read-only comparison between two saved ecologies on an identical probe bus.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EcologyCompareReport {
    pub ecology_a: String,
    pub ecology_b: String,
    pub checkpoint_a: String,
    pub checkpoint_b: String,
    pub input_digest: String,
    pub founder_distance_a: f64,
    pub founder_distance_b: f64,
    pub effective_operator_distance_frob: f64,
    pub effective_operator_distance_rel: f64,
    pub response_difference_rms: f64,
    pub wet_response_difference_rms: f64,
    pub spectral_centroid_diff_hz: f64,
    pub reservoir_trajectory_distance: f64,
    pub controller_action_distance: f64,
    pub wav_a: String,
    pub wav_b: String,
}

fn rms_diff_stereo(al: &[f32], ar: &[f32], bl: &[f32], br: &[f32]) -> f64 {
    let n = al.len().min(bl.len()).max(1);
    let mut sq = 0.0_f64;
    for i in 0..n {
        let dl = f64::from(al[i]) - f64::from(bl[i]);
        let dr = f64::from(ar[i]) - f64::from(br[i]);
        sq += 0.5 * (dl * dl + dr * dr);
    }
    (sq / n as f64).sqrt()
}

fn trajectory_distances(a: &Trajectory, b: &Trajectory) -> (f64, f64) {
    let n = a.obs.len().min(b.obs.len()).max(1);
    let mut res_sq = 0.0_f64;
    for t in 0..n {
        for k in 0..NUM_RESERVOIRS {
            let d = f64::from(a.obs[t][k]) - f64::from(b.obs[t][k]);
            res_sq += d * d;
        }
    }
    let na = a.actions.len().min(b.actions.len()).max(1);
    let mut act_sq = 0.0_f64;
    for t in 0..na {
        for k in 0..super::ACTION_DIM {
            let d = f64::from(a.actions[t][k]) - f64::from(b.actions[t][k]);
            act_sq += d * d;
        }
    }
    (
        (res_sq / (n * NUM_RESERVOIRS) as f64).sqrt(),
        (act_sq / (na * super::ACTION_DIM) as f64).sqrt(),
    )
}

/// Compare two persistent ecologies strictly read-only on cloned checkpoints.
pub fn compare_ecologies_on_bus(
    dir_a: &Path,
    dir_b: &Path,
    bus: &ExcitationBus,
    carry_policy: CarryPolicy,
    out_dir: &Path,
) -> Result<EcologyCompareReport> {
    fs::create_dir_all(out_dir)?;
    let mut eco_a = EmberEcology::open(dir_a)?;
    let mut eco_b = EmberEcology::open(dir_b)?;

    let core_a = PartialNetworkCore::from_genome(bus.rate, 110.0, &eco_a.active_genome)?;
    let core_b = PartialNetworkCore::from_genome(bus.rate, 110.0, &eco_b.active_genome)?;
    let (op_frob, op_rel) = core_a.stiffness_operator_distance(&core_b);

    let wav_a = out_dir.join(format!("compare_{}.wav", eco_a.identity.name));
    let wav_b = out_dir.join(format!("compare_{}.wav", eco_b.identity.name));

    let (_, al, ar, wal, war, traj_a) = eco_a.perform_bus(
        None,
        "compare-probe-a",
        "compare",
        bus,
        PlasticityMode::Off,
        carry_policy,
        0.0,
        Some(&wav_a),
    )?;
    let (_, bl, br, wbl, wbr, traj_b) = eco_b.perform_bus(
        None,
        "compare-probe-b",
        "compare",
        bus,
        PlasticityMode::Off,
        carry_policy,
        0.0,
        Some(&wav_b),
    )?;

    let st_a = analysis::wav(&wav_a)?;
    let st_b = analysis::wav(&wav_b)?;
    let cent_diff = (st_a.spectral_centroid_hz.unwrap_or(0.0)
        - st_b.spectral_centroid_hz.unwrap_or(0.0))
    .abs();
    let (res_dist, act_dist) = trajectory_distances(&traj_a, &traj_b);

    let report = EcologyCompareReport {
        ecology_a: eco_a.identity.name.clone(),
        ecology_b: eco_b.identity.name.clone(),
        checkpoint_a: eco_a.identity.checkpoint_digest.clone(),
        checkpoint_b: eco_b.identity.checkpoint_digest.clone(),
        input_digest: bus.digest.clone(),
        founder_distance_a: eco_a.founder_l2_distance(),
        founder_distance_b: eco_b.founder_l2_distance(),
        effective_operator_distance_frob: op_frob,
        effective_operator_distance_rel: op_rel,
        response_difference_rms: rms_diff_stereo(&al, &ar, &bl, &br),
        wet_response_difference_rms: rms_diff_stereo(&wal, &war, &wbl, &wbr),
        spectral_centroid_diff_hz: cent_diff,
        reservoir_trajectory_distance: res_dist,
        controller_action_distance: act_dist,
        wav_a: wav_a.display().to_string(),
        wav_b: wav_b.display().to_string(),
    };
    save_json(&out_dir.join("compare_report.json"), &report)?;
    Ok(report)
}

// ---------------------------------------------------------------------------
// ECO-01 Controlled Musical History Experiment (E0..E6 + Identity Retrieval + ECO-03 Check)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EcoArmReport {
    pub id: String,
    pub label: String,
    pub wav_path: String,
    pub founder_l2_distance: f64,
    pub effective_operator_distance_from_e0: f64,
    pub response_difference_vs_e0_rms: f64,
    pub wet_response_difference_vs_e0_rms: f64,
    pub spectral_centroid_hz: f64,
    pub reservoir_trajectory_dist_vs_e0: f64,
    pub controller_action_dist_vs_e0: f64,
    pub sample_mismatches_vs_e0: usize,
    pub audio: AudioStats,
    pub perceptual_rewards: PerceptualRewards,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IdentityRetrievalReport {
    pub num_a_ecologies: usize,
    pub num_c_ecologies: usize,
    pub num_probe_phrases: usize,
    pub held_out_accuracy: f64,
    pub shuffled_label_accuracy: f64,
    pub a_vs_c_centroid_distance: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EcoStudyReport {
    pub schema_version: u32,
    pub seed: u64,
    pub sample_rate: u32,
    pub probe_seconds: f64,
    pub conditioning_seconds: f64,
    pub probe_digest: String,
    pub e5_matches_e0_bit_for_bit: bool,
    pub e1_vs_e2_response_difference_rms: f64,
    pub e1_vs_e2_wet_difference_rms: f64,
    pub e1_vs_e2_effective_operator_delta_k: f64,
    pub e3_mean_shuffled_diff_from_e1_rms: f64,
    pub e4_mean_shuffled_diff_from_e2_rms: f64,
    pub e6_carryover_vs_e0_rms: f64,
    pub eco03_learner_adapt_accepted: bool,
    pub eco03_learner_adapt_note: String,
    pub identity_retrieval: IdentityRetrievalReport,
    pub arms: Vec<EcoArmReport>,
}

fn compose_conditioning_bus(
    atlas: Atlas,
    genre_str: &str,
    seed: u64,
    rate: u32,
    seconds: f64,
    target_rms: f64,
) -> Result<ExcitationBus> {
    let genre = music::blend(genre_str, None)?;
    let score = atlas.compose(ComposeOptions {
        seed,
        bars: 12,
        genre,
        creativity: 0.68,
        root: None,
    })?;
    render_score_to_excitation_bus(&score, rate, Some(seconds), Some(target_rms))
}

fn response_descriptor(
    out_l: &[f32],
    out_r: &[f32],
    wet_l: &[f32],
    wet_r: &[f32],
    traj: &Trajectory,
) -> [f64; 8] {
    let n = out_l.len().max(1) as f64;
    let mut wet_sq = 0.0_f64;
    let mut diff_sq = 0.0_f64;
    let mut side_sq = 0.0_f64;
    let mut mid_sq = 0.0_f64;
    for i in 0..out_l.len() {
        let wl = f64::from(wet_l[i]);
        let wr = f64::from(wet_r[i]);
        wet_sq += 0.5 * (wl * wl + wr * wr);
        let m = 0.5 * f64::from(out_l[i] + out_r[i]);
        let s = 0.5 * f64::from(out_l[i] - out_r[i]);
        mid_sq += m * m;
        side_sq += s * s;
        if i > 0 {
            let pm = 0.5 * f64::from(wet_l[i - 1] + wet_r[i - 1]);
            let cm = 0.5 * (wl + wr);
            let d = cm - pm;
            diff_sq += d * d;
        }
    }
    let tn = traj.obs.len().max(1) as f64;
    let mut b_low = 0.0_f64;
    let mut b_mid = 0.0_f64;
    let mut b_hi = 0.0_f64;
    let mut bright = 0.0_f64;
    let mut ent = 0.0_f64;
    for o in &traj.obs {
        b_low += f64::from(o[20] + o[21] + o[22] + o[23]);
        b_mid += f64::from(o[24] + o[25] + o[26] + o[27]);
        b_hi += f64::from(o[28] + o[29] + o[30] + o[31] + o[32] + o[33] + o[34] + o[35]);
        bright += f64::from(o[37]);
        ent += f64::from(o[17]);
    }
    [
        (wet_sq / n).sqrt(),
        (diff_sq / (wet_sq + 1e-12)).sqrt(),
        (side_sq / (mid_sq + 1e-12)).sqrt(),
        (b_low / tn).ln_1p(),
        (b_mid / tn).ln_1p(),
        (b_hi / tn).ln_1p(),
        bright / tn,
        ent / tn,
    ]
}

/// Run the full Phase 3 `ECO-01` controlled musical history experiment (`E0..E6` +
/// nearest-centroid identity retrieval + `ECO-03` bounded learner adaptation check).
pub fn run_ecology_study(
    out_dir: &Path,
    rate: u32,
    conditioning_seconds: f64,
    probe_seconds: f64,
    seed: u64,
) -> Result<EcoStudyReport> {
    fs::create_dir_all(out_dir)?;
    let founder = EmberGenome::reference_coupled_l0();

    // Shared RMS-matched conditioning compositions A (warm low Nocturne) & C (bright Kinetic)
    // Repeated 3 virtual sessions per conditioning family so bounded per-session steps (<= 0.02)
    // accumulate genuine structural divergence cleanly within the 20% founder L2 constraint!
    let target_cond_rms = 0.14;
    let bus_a1 = compose_conditioning_bus(Atlas::Nocturne, "ambient:0.75,cinematic:0.45", seed ^ 0xa001, rate, conditioning_seconds, target_cond_rms)?;
    let bus_a2 = compose_conditioning_bus(Atlas::Afterhours, "ambient:0.65,cinematic:0.55", seed ^ 0xa002, rate, conditioning_seconds, target_cond_rms)?;
    let bus_a3 = compose_conditioning_bus(Atlas::Nocturne, "ambient:0.85,cinematic:0.35", seed ^ 0xa003, rate, conditioning_seconds, target_cond_rms)?;

    let bus_c1 = compose_conditioning_bus(Atlas::Kinetic, "hyperpop:0.75,industrial:0.45", seed ^ 0xc001, rate, conditioning_seconds, target_cond_rms)?;
    let bus_c2 = compose_conditioning_bus(Atlas::Slingshot, "hyperpop:0.70,progressive:0.50", seed ^ 0xc002, rate, conditioning_seconds, target_cond_rms)?;
    let bus_c3 = compose_conditioning_bus(Atlas::Kinetic, "industrial:0.65,hyperpop:0.55", seed ^ 0xc003, rate, conditioning_seconds, target_cond_rms)?;

    // Shared unseen probe Composition B (Orbit + Concert Grand + sparse rests)
    let probe_b = ExcitationBus::build_study_bus(rate, probe_seconds, seed ^ 0xbb00_1234);

    // Create base founder ecology E0 and branch into E1 (A history), E2 (C history), E5/E6 (no plasticity)
    let dir_e0 = out_dir.join("eco_E0_clean");
    let dir_e1 = out_dir.join("eco_E1_history_A");
    let dir_e2 = out_dir.join("eco_E2_history_C");
    let dir_e5 = out_dir.join("eco_E5_disabled_A");
    let dir_e6 = out_dir.join("eco_E6_carryover_A");

    let eco_e0 = EmberEcology::create(&dir_e0, "E0_clean".into(), founder.clone(), rate, seed)?;
    let mut eco_e1 = EmberEcology::branch(&dir_e0, &dir_e1, Some("E1_history_A".into()))?;
    let mut eco_e2 = EmberEcology::branch(&dir_e0, &dir_e2, Some("E2_history_C".into()))?;
    let mut eco_e5 = EmberEcology::branch(&dir_e0, &dir_e5, Some("E5_disabled_A".into()))?;
    let mut eco_e6 = EmberEcology::branch(&dir_e0, &dir_e6, Some("E6_carryover_A".into()))?;

    // Condition E1 through 3 warm Nocturne/Afterhours performances
    for (idx, b) in [&bus_a1, &bus_a2, &bus_a3].iter().enumerate() {
        let _ = eco_e1.perform_bus(
            Some(&dir_e1),
            &format!("cond-A-{idx}"),
            "Nocturne/Afterhours",
            b,
            PlasticityMode::Weights,
            CarryPolicy::Reset,
            0.0,
            None,
        )?;
    }
    // Condition E2 through 3 bright Kinetic/Slingshot performances
    for (idx, b) in [&bus_c1, &bus_c2, &bus_c3].iter().enumerate() {
        let _ = eco_e2.perform_bus(
            Some(&dir_e2),
            &format!("cond-C-{idx}"),
            "Kinetic/Slingshot",
            b,
            PlasticityMode::Weights,
            CarryPolicy::Reset,
            0.0,
            None,
        )?;
    }
    // Condition E5 (plasticity OFF, reset) and E6 (plasticity OFF, reservoir carryover) through A
    let _ = eco_e5.perform_bus(
        Some(&dir_e5),
        "cond-A-off",
        "Nocturne",
        &bus_a1,
        PlasticityMode::Off,
        CarryPolicy::Reset,
        0.0,
        None,
    )?;
    let _ = eco_e6.perform_bus(
        Some(&dir_e6),
        "cond-A-carry",
        "Nocturne",
        &bus_a1,
        PlasticityMode::Off,
        CarryPolicy::ReservoirOnly,
        0.0,
        None,
    )?;

    // Build E3 (3 deterministic shuffled-delta controls matched to E1) & E4 (3 matched to E2)
    let mut eco_e3_list = Vec::new();
    let mut eco_e4_list = Vec::new();
    for k in 0..3u64 {
        let mut s_a = eco_e0.clone();
        s_a.identity.name = format!("E3_shuffled_A_{k}");
        s_a.active_genome = shuffled_delta_control_genome(&founder, &eco_e1.active_genome, seed ^ 0xe300 ^ k)?;
        eco_e3_list.push(s_a);

        let mut s_c = eco_e0.clone();
        s_c.identity.name = format!("E4_shuffled_C_{k}");
        s_c.active_genome = shuffled_delta_control_genome(&founder, &eco_e2.active_genome, seed ^ 0xe400 ^ k)?;
        eco_e4_list.push(s_c);
    }

    // Evaluate all arms on the EXACT SAME unseen probe Composition B!
    let core_e0 = PartialNetworkCore::from_genome(rate, 110.0, &eco_e0.active_genome)?;
    let core_e1 = PartialNetworkCore::from_genome(rate, 110.0, &eco_e1.active_genome)?;
    let core_e2 = PartialNetworkCore::from_genome(rate, 110.0, &eco_e2.active_genome)?;
    let (e1_e2_dk, _) = core_e1.stiffness_operator_distance(&core_e2);

    let eval_arm = |eco_in: &EmberEcology,
                    id: &str,
                    label: &str,
                    carry: CarryPolicy,
                    gap: f64,
                    e0_ref: Option<(&[f32], &[f32], &[f32], &[f32], &Trajectory)>|
     -> Result<(EcoArmReport, Vec<f32>, Vec<f32>, Vec<f32>, Vec<f32>, Trajectory)> {
        let mut clone = eco_in.clone();
        let wav_p = out_dir.join(format!("{id}.wav"));
        let (perf, ol, or, wl, wr, traj) = clone.perform_bus(
            None,
            &format!("probe-{id}"),
            "probe_B",
            &probe_b,
            PlasticityMode::Off,
            carry,
            gap,
            Some(&wav_p),
        )?;
        let audio = analysis::wav(&wav_p)?;
        let core = PartialNetworkCore::from_genome(rate, 110.0, &clone.active_genome)?;
        let (op_dk, _) = core.stiffness_operator_distance(&core_e0);

        let (resp_diff, wet_diff, r_dist, a_dist, mismatches) = if let Some((el, er, ewl, ewr, etr)) = e0_ref {
            let mut mm = 0usize;
            for i in 0..ol.len().min(el.len()) {
                if ol[i].to_bits() != el[i].to_bits() || or[i].to_bits() != er[i].to_bits() {
                    mm += 1;
                }
            }
            let (rd, ad) = trajectory_distances(&traj, etr);
            (
                rms_diff_stereo(&ol, &or, el, er),
                rms_diff_stereo(&wl, &wr, ewl, ewr),
                rd,
                ad,
                mm,
            )
        } else {
            (0.0, 0.0, 0.0, 0.0, 0)
        };

        let rep = EcoArmReport {
            id: id.to_string(),
            label: label.to_string(),
            wav_path: wav_p.display().to_string(),
            founder_l2_distance: clone.founder_l2_distance(),
            effective_operator_distance_from_e0: op_dk,
            response_difference_vs_e0_rms: resp_diff,
            wet_response_difference_vs_e0_rms: wet_diff,
            spectral_centroid_hz: audio.spectral_centroid_hz.unwrap_or(0.0),
            reservoir_trajectory_dist_vs_e0: r_dist,
            controller_action_dist_vs_e0: a_dist,
            sample_mismatches_vs_e0: mismatches,
            audio,
            perceptual_rewards: perf.perceptual_rewards,
        };
        Ok((rep, ol, or, wl, wr, traj))
    };

    let (rep_e0, e0_l, e0_r, e0_wl, e0_wr, e0_tr) = eval_arm(
        &eco_e0,
        "E0_clean_slate",
        "E0: Clean-slate ecology (no history, fast state reset)",
        CarryPolicy::Reset,
        0.0,
        None,
    )?;
    let e0_ref = Some((e0_l.as_slice(), e0_r.as_slice(), e0_wl.as_slice(), e0_wr.as_slice(), &e0_tr));

    let (rep_e1, e1_l, e1_r, e1_wl, e1_wr, _) = eval_arm(
        &eco_e1,
        "E1_history_A_reset",
        "E1: Nocturne/Afterhours history A + learned plasticity (fast state RESET)",
        CarryPolicy::Reset,
        0.0,
        e0_ref,
    )?;
    let (rep_e2, e2_l, e2_r, e2_wl, e2_wr, _) = eval_arm(
        &eco_e2,
        "E2_history_C_reset",
        "E2: Kinetic/Slingshot history C + learned plasticity (fast state RESET)",
        CarryPolicy::Reset,
        0.0,
        e0_ref,
    )?;

    // Shuffled controls E3 (3 permutations) and E4 (3 permutations)
    let mut e3_diff_sum = 0.0_f64;
    let mut rep_e3_first = None;
    for (k, s_a) in eco_e3_list.iter().enumerate() {
        let (rep, sl, sr, _, _, _) = eval_arm(
            s_a,
            &format!("E3_shuffled_A_{k}"),
            "E3: Matched-norm shuffled weight deltas of history A (fast state RESET)",
            CarryPolicy::Reset,
            0.0,
            e0_ref,
        )?;
        e3_diff_sum += rms_diff_stereo(&sl, &sr, &e1_l, &e1_r);
        if k == 0 {
            rep_e3_first = Some(rep);
        }
    }
    let mut e4_diff_sum = 0.0_f64;
    let mut rep_e4_first = None;
    for (k, s_c) in eco_e4_list.iter().enumerate() {
        let (rep, sl, sr, _, _, _) = eval_arm(
            s_c,
            &format!("E4_shuffled_C_{k}"),
            "E4: Matched-norm shuffled weight deltas of history C (fast state RESET)",
            CarryPolicy::Reset,
            0.0,
            e0_ref,
        )?;
        e4_diff_sum += rms_diff_stereo(&sl, &sr, &e2_l, &e2_r);
        if k == 0 {
            rep_e4_first = Some(rep);
        }
    }

    let (rep_e5, _, _, _, _, _) = eval_arm(
        &eco_e5,
        "E5_disabled_A_reset",
        "E5: Negative control — history A with plasticity DISABLED + reset (must match E0 bit-for-bit)",
        CarryPolicy::Reset,
        0.0,
        e0_ref,
    )?;
    let (rep_e6, _, _, _, _, _) = eval_arm(
        &eco_e6,
        "E6_carryover_A",
        "E6: Thermal carryover control — history A with plasticity DISABLED + reservoir carryover",
        CarryPolicy::ReservoirOnly,
        1.5, // deterministic 1.5s virtual gap
        e0_ref,
    )?;

    let e5_matches_e0_bit_for_bit = rep_e5.sample_mismatches_vs_e0 == 0;
    let e1_vs_e2_rms = rms_diff_stereo(&e1_l, &e1_r, &e2_l, &e2_r);
    let e1_vs_e2_wet_rms = rms_diff_stereo(&e1_wl, &e1_wr, &e2_wl, &e2_wr);

    // ECO-03 bounded predictor adaptation check on a clone of E1
    let mut eco_adapt_test = eco_e1.clone();
    eco_adapt_test.learner.founder_replay = eco_e0.learner.founder_replay.clone();
    let (adapt_perf, _, _, _, _, _) = eco_adapt_test.perform_bus(
        None,
        "eco03-adapt-check",
        "probe_B_adapt",
        &probe_b,
        PlasticityMode::WeightsAndLearner,
        CarryPolicy::Reset,
        0.0,
        None,
    )?;
    let eco03_accepted = adapt_perf.ledger_entry.learner_accepted.unwrap_or(false);
    let eco03_note = eco_adapt_test.learner.last_adaptation_note.clone();

    // Nearest-centroid identity retrieval across 3 A-ecologies vs 3 C-ecologies on 2 unseen probes
    let probe_p1 = ExcitationBus::build_study_bus(rate, probe_seconds.min(3.0), seed ^ 0x9001);
    let probe_p2 = ExcitationBus::build_study_bus(rate, probe_seconds.min(3.0), seed ^ 0x9002);
    let make_single_hist = |b: &ExcitationBus, tag: &str| -> Result<EmberEcology> {
        let mut e = eco_e0.clone();
        e.identity.name = tag.to_string();
        for rep in 0..2 {
            let _ = e.perform_bus(
                None,
                &format!("{tag}-{rep}"),
                tag,
                b,
                PlasticityMode::Weights,
                CarryPolicy::Reset,
                0.0,
                None,
            )?;
        }
        Ok(e)
    };
    let a_ecos = vec![
        make_single_hist(&bus_a1, "id-A1")?,
        make_single_hist(&bus_a2, "id-A2")?,
        make_single_hist(&bus_a3, "id-A3")?,
    ];
    let c_ecos = vec![
        make_single_hist(&bus_c1, "id-C1")?,
        make_single_hist(&bus_c2, "id-C2")?,
        make_single_hist(&bus_c3, "id-C3")?,
    ];
    let mut feats_a = Vec::new();
    let mut feats_c = Vec::new();
    for p in [&probe_p1, &probe_p2] {
        for e in &a_ecos {
            let mut cl = e.clone();
            let (_, ol, or, wl, wr, tr) = cl.perform_bus(
                None, "id-eval", "probe", p, PlasticityMode::Off, CarryPolicy::Reset, 0.0, None,
            )?;
            feats_a.push(response_descriptor(&ol, &or, &wl, &wr, &tr));
        }
        for e in &c_ecos {
            let mut cl = e.clone();
            let (_, ol, or, wl, wr, tr) = cl.perform_bus(
                None, "id-eval", "probe", p, PlasticityMode::Off, CarryPolicy::Reset, 0.0, None,
            )?;
            feats_c.push(response_descriptor(&ol, &or, &wl, &wr, &tr));
        }
    }

    // Leave-one-out nearest centroid classification in standardized descriptor space
    let all_feats: Vec<[f64; 8]> = feats_a.iter().chain(feats_c.iter()).copied().collect();
    let nf = all_feats.len().max(1) as f64;
    let mut mean = [0.0_f64; 8];
    for f in &all_feats {
        for k in 0..8 {
            mean[k] += f[k] / nf;
        }
    }
    let mut std = [0.0_f64; 8];
    for f in &all_feats {
        for k in 0..8 {
            std[k] += (f[k] - mean[k]).powi(2) / nf;
        }
    }
    for s in &mut std {
        *s = s.sqrt().max(1e-6);
    }
    let standardize = |x: &[f64; 8]| -> [f64; 8] {
        let mut o = [0.0_f64; 8];
        for k in 0..8 {
            o[k] = (x[k] - mean[k]) / std[k];
        }
        o
    };
    let sa: Vec<[f64; 8]> = feats_a.iter().map(standardize).collect();
    let sc: Vec<[f64; 8]> = feats_c.iter().map(standardize).collect();
    let dist_fn = |x: &[f64; 8], y: &[f64; 8]| -> f64 {
        (0..8).map(|k| (x[k] - y[k]).powi(2)).sum::<f64>().sqrt()
    };
    let centroid = |items: &[[f64; 8]], skip: Option<usize>| -> [f64; 8] {
        let mut c = [0.0_f64; 8];
        let mut cnt = 0usize;
        for (i, it) in items.iter().enumerate() {
            if skip == Some(i) {
                continue;
            }
            for k in 0..8 {
                c[k] += it[k];
            }
            cnt += 1;
        }
        if cnt > 0 {
            for v in &mut c {
                *v /= cnt as f64;
            }
        }
        c
    };

    let mut correct = 0usize;
    let total_evals = sa.len() + sc.len();
    for i in 0..sa.len() {
        let ca = centroid(&sa, Some(i));
        let cc = centroid(&sc, None);
        if dist_fn(&sa[i], &ca) < dist_fn(&sa[i], &cc) {
            correct += 1;
        }
    }
    for i in 0..sc.len() {
        let ca = centroid(&sa, None);
        let cc = centroid(&sc, Some(i));
        if dist_fn(&sc[i], &cc) < dist_fn(&sc[i], &ca) {
            correct += 1;
        }
    }
    let full_ca = centroid(&sa, None);
    let full_cc = centroid(&sc, None);
    let cent_dist = dist_fn(&full_ca, &full_cc);

    // Deterministic shuffled-label baseline
    let mut shuf_correct = 0usize;
    let mut combined: Vec<([f64; 8], bool)> = sa
        .iter()
        .map(|&x| (x, true))
        .chain(sc.iter().map(|&x| (x, false)))
        .collect();
    let mut sh_rng = Rng::new(seed ^ 0x540f_1abe);
    for i in (1..combined.len()).rev() {
        let j = sh_rng.index(i + 1);
        let tmp = combined[i].1;
        combined[i].1 = combined[j].1;
        combined[j].1 = tmp;
    }
    for i in 0..combined.len() {
        let mut c_true = [0.0_f64; 8];
        let mut n_true = 0usize;
        let mut c_false = [0.0_f64; 8];
        let mut n_false = 0usize;
        for (j, &(feat, lbl)) in combined.iter().enumerate() {
            if i == j {
                continue;
            }
            if lbl {
                for k in 0..8 { c_true[k] += feat[k]; }
                n_true += 1;
            } else {
                for k in 0..8 { c_false[k] += feat[k]; }
                n_false += 1;
            }
        }
        if n_true > 0 { for v in &mut c_true { *v /= n_true as f64; } }
        if n_false > 0 { for v in &mut c_false { *v /= n_false as f64; } }
        let pred_true = dist_fn(&combined[i].0, &c_true) < dist_fn(&combined[i].0, &c_false);
        if pred_true == combined[i].1 {
            shuf_correct += 1;
        }
    }

    let identity_retrieval = IdentityRetrievalReport {
        num_a_ecologies: a_ecos.len(),
        num_c_ecologies: c_ecos.len(),
        num_probe_phrases: 2,
        held_out_accuracy: correct as f64 / total_evals.max(1) as f64,
        shuffled_label_accuracy: shuf_correct as f64 / total_evals.max(1) as f64,
        a_vs_c_centroid_distance: cent_dist,
    };

    let arms = vec![
        rep_e0,
        rep_e1,
        rep_e2,
        rep_e3_first.unwrap(),
        rep_e4_first.unwrap(),
        rep_e5,
        rep_e6,
    ];

    let report = EcoStudyReport {
        schema_version: ECOLOGY_SCHEMA_VERSION,
        seed,
        sample_rate: rate,
        probe_seconds,
        conditioning_seconds,
        probe_digest: probe_b.digest,
        e5_matches_e0_bit_for_bit,
        e1_vs_e2_response_difference_rms: e1_vs_e2_rms,
        e1_vs_e2_wet_difference_rms: e1_vs_e2_wet_rms,
        e1_vs_e2_effective_operator_delta_k: e1_e2_dk,
        e3_mean_shuffled_diff_from_e1_rms: e3_diff_sum / 3.0,
        e4_mean_shuffled_diff_from_e2_rms: e4_diff_sum / 3.0,
        e6_carryover_vs_e0_rms: arms[6].response_difference_vs_e0_rms,
        eco03_learner_adapt_accepted: eco03_accepted,
        eco03_learner_adapt_note: eco03_note,
        identity_retrieval,
        arms,
    };
    save_json(&out_dir.join("eco_report.json"), &report)?;
    Ok(report)
}
