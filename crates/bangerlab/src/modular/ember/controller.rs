//! Project Ember Predictive Controller & Action-Selection Policy (`controller.rs`).
//!
//! Strictly separates the decision policy from both the physical sound system
//! and the predictive model (`DynamicsPredictor`):
//!   - Absolute-frame control clock (`100 Hz` default, independent of host 128-frame blocks)
//!   - Shared 64-dim observation builder and bounded 16-dim action vector
//!   - Bounded discrete Model-Predictive Control (MPC) over 13 candidate actions
//!     with a 5-step prediction horizon, smoothness penalty, and independent
//!     physical safety limiter.
//!   - Drives BOTH `TinyJepaPredictor` (Conditions 4, 5, 5b) and `DirectMlpPredictor`
//!     (diagnostic Control 4b) through the exact same interface and target arc.

use super::{
    network::PartialNetwork,
    predictor::{DynamicsPredictor, ObsNormalizer},
    reservoir::EnergyReservoirBank,
    AbsoluteFrameClock, ACTION_DIM, DEFAULT_CONTROL_HZ, NUM_RESERVOIRS, OBS_DIM,
};
use crate::{
    modular::contract::{f32_vec_bits, f32_vec_from_bits_field},
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::PI;

/// Shared deterministic target trajectory at control tick `t` (`dt = 0.01 s` at 100 Hz).
/// Slowly breathes across musical phrases so predictive control has a structured,
/// repeatable musical goal identical across Conditions 4, 4b, 5, and 5b.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ControlTarget {
    pub total_energy: f32,
    pub entropy: f32,
    pub brightness: f32,
    pub high_band_ratio: f32,
}

impl ControlTarget {
    pub fn at_time(seconds: f64) -> Self {
        let phrase = (2.0 * PI * seconds / 8.0).sin();
        let sub = (2.0 * PI * seconds / 3.2).cos();
        Self {
            total_energy: (1.6 + 0.55 * phrase + 0.20 * sub) as f32,
            entropy: (0.68 + 0.14 * phrase) as f32,
            brightness: (0.46 + 0.18 * (0.5 * (1.0 - (2.0 * PI * seconds / 6.4).cos()))) as f32,
            high_band_ratio: (0.34 + 0.14 * (0.5 + 0.5 * phrase)) as f32,
        }
    }
}

/// Bounded discrete MPC configuration (exact structure from Astra §5).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct MpcConfig {
    pub horizon: usize,
    pub plan_stride_ticks: u64,
    pub step_delta: f32,
    pub max_action_slew: f32,
    pub w_energy: f32,
    pub w_entropy: f32,
    pub w_spectral: f32,
    pub w_smooth: f32,
}

impl Default for MpcConfig {
    fn default() -> Self {
        Self {
            horizon: 5,
            plan_stride_ticks: 4, // 25 Hz MPC planning on top of 100 Hz control clock
            step_delta: 0.24,
            max_action_slew: 0.28,
            w_energy: 1.0,
            w_entropy: 1.4,
            w_spectral: 1.2,
            w_smooth: 0.18,
        }
    }
}

/// Assemble the standardized 64-dim physical + causal-action observation vector.
pub fn build_observation(
    reservoirs: &EnergyReservoirBank,
    network: &PartialNetwork,
    audio_stats: &[f32; 8],
    prev_action: &[f32; ACTION_DIM],
) -> [f32; OBS_DIM] {
    let mut obs = [0.0_f32; OBS_DIM];
    // [0..20]: 16 reservoir energies + total_energy, entropy, exchange_activity, dissipation_rate
    reservoirs.fill_observations(&mut obs[0..20]);
    // [20..40]: 16 partial band energies + total_mech_energy, spectral_brightness, high_band_ratio, residual
    network.fill_observations(&mut obs[20..40]);
    // Replace slot 39 with bounded effective coupling ratio for informative state context
    obs[39] = if network.active.kappa_requested > 1e-12 {
        (network.active.kappa_effective / network.active.kappa_requested).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    // [40..48]: 8 excitation & audio bus energy descriptors
    obs[40..48].copy_from_slice(audio_stats);
    // [48..64]: causal previous 16-dim action vector
    obs[48..64].copy_from_slice(prev_action);
    obs
}

/// Decoded bounded physical control parameters mapped from an action vector `a in [-1, 1]^16`.
#[derive(Clone, Copy, Debug)]
pub struct MappedControls {
    pub reservoir_rate_scale: f64,
    pub reservoir_damping_scale: f64,
    pub network_drive: f64,
    pub network_spread: f64,
    pub network_brightness: f64,
    pub memory_coupling: f64,
    pub wet_gain: f64,
    pub band_weights: [f64; 4],
    pub reservoir_region_bias: [f64; 4],
}

impl MappedControls {
    /// Independent physical safety limiter mapping `a in [-1, 1]^16` + optional
    /// thermodynamic reservoir feedback into strictly bounded physical parameters.
    pub fn from_action_and_reservoir(
        action: &[f32; ACTION_DIM],
        reservoirs: &EnergyReservoirBank,
        feedback_enabled: bool,
        feedback_gain: f32,
        bridge_bias: f32,
    ) -> Self {
        let a = |i: usize| f64::from(action[i].clamp(-1.0, 1.0));
        let fg = if feedback_enabled {
            f64::from(feedback_gain.clamp(0.0, 1.0))
        } else {
            0.0
        };
        let acts = reservoirs.activations();
        let mean_act = f64::from(acts.iter().sum::<f32>() / (NUM_RESERVOIRS as f32));
        let mem_low = f64::from((acts[0] + acts[1] + acts[2] + acts[3]) * 0.25);
        let mem_mid = f64::from((acts[4] + acts[5] + acts[6] + acts[7]) * 0.25);
        let mem_hi = f64::from((acts[8] + acts[9] + acts[10] + acts[11]) * 0.25);
        let ent = reservoirs.entropy();
        let flux = reservoirs.last_exchange_activity / (reservoirs.last_exchange_activity + 1.5);

        // Thermodynamic feedback rules (Astra Table §1):
        //   - Local activation -> excitation amplitude, resonance, brightness
        //   - Global entropy   -> stereo spread & cluster articulation
        //   - Exchange flux    -> transient emphasis & upper-partial shimmer
        let fb_drive = fg * (0.45 * mean_act + 0.40 * flux);
        let fb_spread = fg * (0.50 * (ent - 0.5));
        let fb_bright = fg * (0.42 * mem_hi + 0.35 * flux - 0.18 * mean_act);
        let fb_mem = fg * (0.85 * mem_low + 0.35 * mem_mid);

        let reservoir_rate_scale = (1.0 + 0.70 * a(0) + 0.35 * fg * flux).clamp(0.15, 2.5);
        let reservoir_damping_scale = (1.0 + 0.55 * a(1) + 0.30 * fg * (mean_act - 0.5)).clamp(0.30, 2.5);
        let network_drive = (1.0 + 0.55 * a(2) + fb_drive).clamp(0.35, 2.4);
        let network_spread = (0.58 + 0.32 * a(3) + fb_spread).clamp(0.10, 1.0);
        let network_brightness = (0.46 + 0.34 * a(4) + fb_bright + 0.12 * f64::from(bridge_bias))
            .clamp(0.08, 0.96);
        let memory_coupling = (fb_mem + 0.45 * (0.5 + 0.5 * a(5)) * fg.max(0.25)).clamp(0.0, 1.35);
        let wet_gain = (0.68 + 0.24 * a(6) + 0.16 * fg * mean_act).clamp(0.28, 1.15);

        let bridge_boost = 1.0 + 0.30 * a(7) + 0.45 * memory_coupling;
        let band_weights = [
            (1.0 + 0.40 * a(8) + 0.25 * fg * mem_low).clamp(0.35, 2.0),
            (1.0 + 0.40 * a(9) + 0.45 * fg * mem_low).clamp(0.35, 2.1),
            (1.0 + 0.45 * a(10) + 0.75 * memory_coupling).clamp(0.35, 2.3),
            ((0.85 + 0.45 * a(11)) * bridge_boost).clamp(0.30, 2.4),
        ];
        let reservoir_region_bias = [
            (1.0 + 0.45 * a(12)).clamp(0.30, 1.8),
            (1.0 + 0.45 * a(13)).clamp(0.30, 1.8),
            (1.0 + 0.45 * a(14)).clamp(0.30, 1.8),
            (1.0 + 0.45 * a(15)).clamp(0.30, 1.8),
        ];

        Self {
            reservoir_rate_scale,
            reservoir_damping_scale,
            network_drive,
            network_spread,
            network_brightness,
            memory_coupling,
            wet_gain,
            band_weights,
            reservoir_region_bias,
        }
    }
}

/// Stateful discrete MPC controller with bit-exact checkpointing.
#[derive(Clone, Debug)]
pub struct EmberMpcController {
    pub clock: AbsoluteFrameClock,
    pub cfg: MpcConfig,
    pub prev_action: [f32; ACTION_DIM],
    pub last_best_cost: f32,
    pub plans_executed: u64,
    pub action_change_sum: f64,
}

impl EmberMpcController {
    pub fn new(rate: u32, control_hz: u32, cfg: MpcConfig) -> Result<Self> {
        let clock = AbsoluteFrameClock::from_control_hz(rate, control_hz)?;
        Ok(Self {
            clock,
            cfg,
            prev_action: [0.0; ACTION_DIM],
            last_best_cost: 0.0,
            plans_executed: 0,
            action_change_sum: 0.0,
        })
    }

    pub fn default_100hz(rate: u32) -> Result<Self> {
        Self::new(rate, DEFAULT_CONTROL_HZ, MpcConfig::default())
    }

    /// Generate 13 bounded candidate action vectors around `prev_action`.
    pub fn candidate_actions(&self) -> [[f32; ACTION_DIM]; 13] {
        let base = self.prev_action;
        let d = self.cfg.step_delta;
        let mut cands = [base; 13];

        // 0: hold previous action
        // 1: gentle return toward neutral
        for k in 0..ACTION_DIM {
            cands[1][k] = (base[k] * 0.72).clamp(-1.0, 1.0);
        }
        // 2, 3: reservoir exchange + damping axis (faster vs calmer thermal circulation)
        cands[2][0] = (base[0] + d).clamp(-1.0, 1.0);
        cands[2][1] = (base[1] - 0.6 * d).clamp(-1.0, 1.0);
        cands[3][0] = (base[0] - d).clamp(-1.0, 1.0);
        cands[3][1] = (base[1] + 0.6 * d).clamp(-1.0, 1.0);
        // 4, 5: excitation drive & wet return boost vs restraint
        cands[4][2] = (base[2] + d).clamp(-1.0, 1.0);
        cands[4][6] = (base[6] + 0.7 * d).clamp(-1.0, 1.0);
        cands[5][2] = (base[2] - d).clamp(-1.0, 1.0);
        cands[5][6] = (base[6] - 0.7 * d).clamp(-1.0, 1.0);
        // 6, 7: brightness + shimmer tilt up vs warm darkening
        cands[6][4] = (base[4] + d).clamp(-1.0, 1.0);
        cands[6][10] = (base[10] + 0.8 * d).clamp(-1.0, 1.0);
        cands[6][11] = (base[11] + d).clamp(-1.0, 1.0);
        cands[7][4] = (base[4] - d).clamp(-1.0, 1.0);
        cands[7][8] = (base[8] + 0.8 * d).clamp(-1.0, 1.0);
        cands[7][11] = (base[11] - d).clamp(-1.0, 1.0);
        // 8, 9: stereo spread + bridge emphasis wider vs focused
        cands[8][3] = (base[3] + d).clamp(-1.0, 1.0);
        cands[8][7] = (base[7] + 0.8 * d).clamp(-1.0, 1.0);
        cands[8][15] = (base[15] + 0.6 * d).clamp(-1.0, 1.0);
        cands[9][3] = (base[3] - d).clamp(-1.0, 1.0);
        cands[9][7] = (base[7] - 0.8 * d).clamp(-1.0, 1.0);
        // 10, 11: sympathetic low-to-high memory reactivation push vs release
        cands[10][5] = (base[5] + d).clamp(-1.0, 1.0);
        cands[10][12] = (base[12] + 0.8 * d).clamp(-1.0, 1.0);
        cands[10][10] = (base[10] + 0.7 * d).clamp(-1.0, 1.0);
        cands[11][5] = (base[5] - d).clamp(-1.0, 1.0);
        cands[11][12] = (base[12] - 0.8 * d).clamp(-1.0, 1.0);
        // 12: balanced mid-register focus + thermal recharge
        cands[12][0] = (base[0] + 0.5 * d).clamp(-1.0, 1.0);
        cands[12][5] = (base[5] + 0.6 * d).clamp(-1.0, 1.0);
        cands[12][9] = (base[9] + 0.7 * d).clamp(-1.0, 1.0);
        cands[12][13] = (base[13] + 0.7 * d).clamp(-1.0, 1.0);

        cands
    }

    /// Evaluate the 5-step MPC objective `J(a)` using the supplied predictor and frozen normalizer,
    /// select the minimum-cost action, apply the independent safety slew limiter, and update state.
    pub fn select_action(
        &mut self,
        obs_raw: &[f32; OBS_DIM],
        time_seconds: f64,
        predictor: &dyn DynamicsPredictor,
        norm: &ObsNormalizer,
    ) -> [f32; ACTION_DIM] {
        let obs_norm = norm.normalize(obs_raw);
        let cands = self.candidate_actions();
        let h = self.cfg.horizon.max(1);
        let dt = self.clock.dt_seconds();

        let mut best_idx = 0usize;
        let mut best_cost = f64::INFINITY;

        for (ci, cand) in cands.iter().enumerate() {
            let seq = vec![*cand; h];
            let preds = predictor.rollout_obs(&obs_norm, &seq, Some(norm));
            let mut cost = 0.0_f64;

            for (step_idx, p_norm) in preds.iter().enumerate() {
                let p_raw = norm.denormalize(p_norm);
                let tgt = ControlTarget::at_time(time_seconds + (step_idx + 1) as f64 * dt);

                let e_hat = f64::from(p_raw[16].max(0.0));
                let h_hat = f64::from(p_raw[17].clamp(0.0, 1.0));
                let b_hat = f64::from(p_raw[37].clamp(0.0, 1.0));
                let hi_hat = f64::from(p_raw[38].clamp(0.0, 1.0));

                let e_err = (e_hat - f64::from(tgt.total_energy)) / 2.0;
                let h_err = h_hat - f64::from(tgt.entropy);
                let b_err = b_hat - f64::from(tgt.brightness);
                let hi_err = hi_hat - f64::from(tgt.high_band_ratio);

                cost += f64::from(self.cfg.w_energy) * e_err * e_err
                    + f64::from(self.cfg.w_entropy) * h_err * h_err
                    + f64::from(self.cfg.w_spectral) * (b_err * b_err + hi_err * hi_err);
            }
            cost /= h as f64;

            // Smoothness penalty `w4 * ||a - a_prev||^2`
            let mut da_sq = 0.0_f64;
            for k in 0..ACTION_DIM {
                let d = f64::from(cand[k] - self.prev_action[k]);
                da_sq += d * d;
            }
            cost += f64::from(self.cfg.w_smooth) * (da_sq / (ACTION_DIM as f64));

            if cost.is_finite() && cost < best_cost {
                best_cost = cost;
                best_idx = ci;
            }
        }

        // Independent physical safety slew limiter
        let chosen = cands[best_idx];
        let mut next_action = [0.0_f32; ACTION_DIM];
        let mut delta_l2 = 0.0_f64;
        for k in 0..ACTION_DIM {
            let diff = (chosen[k] - self.prev_action[k])
                .clamp(-self.cfg.max_action_slew, self.cfg.max_action_slew);
            next_action[k] = (self.prev_action[k] + diff).clamp(-1.0, 1.0);
            delta_l2 += f64::from(diff) * f64::from(diff);
        }

        self.prev_action = next_action;
        self.last_best_cost = best_cost as f32;
        self.plans_executed += 1;
        self.action_change_sum += delta_l2.sqrt();
        next_action
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "clock": self.clock.snapshot(),
            "prev_action_bits": f32_vec_bits(&self.prev_action),
            "last_best_cost_bits": u64::from(self.last_best_cost.to_bits()),
            "plans_executed": self.plans_executed,
            "action_change_sum_bits": self.action_change_sum.to_bits(),
        })
    }

    pub fn restore(&mut self, v: &Value) -> Result<()> {
        self.clock = AbsoluteFrameClock::restore(v.get("clock").ok_or("missing ctrl.clock")?)?;
        let pa = f32_vec_from_bits_field(v, "prev_action_bits")?;
        if pa.len() != ACTION_DIM {
            return Err("invalid restored prev_action length".into());
        }
        self.prev_action.copy_from_slice(&pa);
        let c_bits = v
            .get("last_best_cost_bits")
            .and_then(|x| x.as_u64())
            .ok_or("missing ctrl.last_best_cost_bits")?;
        self.last_best_cost = f32::from_bits(u32::try_from(c_bits).map_err(|_| "invalid f32 bits")?);
        self.plans_executed = v
            .get("plans_executed")
            .and_then(|x| x.as_u64())
            .ok_or("missing ctrl.plans_executed")?;
        let ac_bits = v
            .get("action_change_sum_bits")
            .and_then(|x| x.as_u64())
            .ok_or("missing ctrl.action_change_sum_bits")?;
        self.action_change_sum = f64::from_bits(ac_bits);
        Ok(())
    }
}
