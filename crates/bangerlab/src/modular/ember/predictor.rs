//! EMBER-03 & EMBER-06: Tiny Action-Conditioned Latent Predictor (JEPA-inspired),
//! Multi-Horizon Latent Rollout Consistency (K-step BPTT), and Fair Baselines (P0..P6).
//!
//! Architecture (`TinyJepaPredictor`, 17,152 trainable f32 parameters):
//!   - Online encoder `E_theta`: `64 -> 96 (tanh) -> 32` (9,344 params)
//!   - EMA target encoder `E_ema`: exact shadow copy (9,344 params, `tau = 0.99`)
//!   - Action-conditioned leaky residual predictor `P_phi`:
//!       `z_{k+1} = (1 - lambda) z_k + alpha * MLP(z_k, a_k)` (`lambda = 0.025`, `alpha = 0.25`, 7,808 params)
//!   - Shared single forward path across training, evaluation, and MPC with explicit
//!     emergency finite-guard instrumentation (`±20.0`, tracking boundary hits).
//!   - Multi-horizon curriculum (`32 @ K=1`, `48 @ K=4`, `80 @ K=8` = 160 updates) over
//!     contiguous trajectory windows (`WindowRef`) with full BPTT, bounded-growth penalty
//!     `L_growth`, and VICReg anti-collapse (`L_var + 0.08 L_cov`) strictly on window starts.
//!   - Fair 7-arm benchmark (`P0..P6`) including matched multi-step `DirectMlp` (`P4`) and
//!     known normalized previous-action overwrite on slots `48..64` for observation-space rollouts.

use super::{ACTION_DIM, LATENT_DIM, OBS_DIM};
use crate::{
    modular::contract::{
        f32_bits, f32_from_bits_field, f32_vec_bits, f32_vec_from_bits_field, f64_vec_bits,
        f64_vec_from_bits_field,
    },
    require,
    rng::Rng,
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};

pub const JEPA_HIDDEN: usize = 96;
pub const JEPA_ENC_IN: usize = OBS_DIM;
pub const JEPA_PRED_IN: usize = LATENT_DIM + ACTION_DIM;
pub const JEPA_TRAINABLE_PARAMS: usize =
    (JEPA_ENC_IN * JEPA_HIDDEN + JEPA_HIDDEN + JEPA_HIDDEN * LATENT_DIM + LATENT_DIM)
        + (JEPA_PRED_IN * JEPA_HIDDEN + JEPA_HIDDEN + JEPA_HIDDEN * LATENT_DIM + LATENT_DIM);

pub const DEFAULT_LEAK: f32 = 0.025;
pub const DEFAULT_ALPHA: f32 = 0.25;
pub const SAFE_STATE_GUARD: f32 = 20.0;
pub const GROWTH_RMS_LIMIT: f32 = 3.0;

/// Indices of wide-range nonnegative energy channels receiving `ln_1p` before standardization.
pub const LOG1P_CHANNELS: [bool; OBS_DIM] = {
    let mut m = [false; OBS_DIM];
    let mut i = 0;
    while i < 16 {
        m[i] = true;
        i += 1;
    }
    m[16] = true;
    m[18] = true;
    m[19] = true;
    let mut j = 20;
    while j < 36 {
        m[j] = true;
        j += 1;
    }
    m[36] = true;
    let mut k = 40;
    while k < 48 {
        m[k] = true;
        k += 1;
    }
    m
};

/// Single causal transition at the control clock (`x_t, a_t -> x_{t+1}`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Transition {
    pub obs: Vec<f32>,
    pub action: Vec<f32>,
    pub next_obs: Vec<f32>,
}

impl Transition {
    pub fn from_arrays(
        obs: [f32; OBS_DIM],
        action: [f32; ACTION_DIM],
        next_obs: [f32; OBS_DIM],
    ) -> Self {
        Self {
            obs: obs.to_vec(),
            action: action.to_vec(),
            next_obs: next_obs.to_vec(),
        }
    }

    pub fn obs_array(&self) -> [f32; OBS_DIM] {
        let mut out = [0.0_f32; OBS_DIM];
        for (i, v) in self.obs.iter().take(OBS_DIM).enumerate() {
            out[i] = *v;
        }
        out
    }

    pub fn action_array(&self) -> [f32; ACTION_DIM] {
        let mut out = [0.0_f32; ACTION_DIM];
        for (i, v) in self.action.iter().take(ACTION_DIM).enumerate() {
            out[i] = *v;
        }
        out
    }

    pub fn next_obs_array(&self) -> [f32; OBS_DIM] {
        let mut out = [0.0_f32; OBS_DIM];
        for (i, v) in self.next_obs.iter().take(OBS_DIM).enumerate() {
            out[i] = *v;
        }
        out
    }
}

/// Trajectory of consecutive observations and actions preserving strict episode boundaries.
#[derive(Clone, Debug)]
pub struct Trajectory {
    pub obs: Vec<[f32; OBS_DIM]>,
    pub actions: Vec<[f32; ACTION_DIM]>,
}

impl Trajectory {
    pub fn step_count(&self) -> usize {
        self.actions.len().min(self.obs.len().saturating_sub(1))
    }

    pub fn to_transitions(&self) -> Vec<Transition> {
        let n = self.step_count();
        let mut out = Vec::with_capacity(n);
        for t in 0..n {
            out.push(Transition::from_arrays(
                self.obs[t],
                self.actions[t],
                self.obs[t + 1],
            ));
        }
        out
    }
}

/// Contiguous trajectory window reference guaranteeing windows never cross trajectory boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowRef {
    pub trajectory: usize,
    pub start: usize,
    pub horizon: usize,
}

/// Sample `batch_size` contiguous windows of length `horizon` from `trajectories`
/// without ever stitching across separate trajectories.
pub fn sample_windows(
    trajectories: &[Trajectory],
    horizon: usize,
    batch_size: usize,
    rng: &mut Rng,
) -> Result<Vec<WindowRef>> {
    require(horizon >= 1, "window horizon must be >= 1")?;
    let mut valid_trajs = Vec::new();
    for (ti, tr) in trajectories.iter().enumerate() {
        let steps = tr.step_count();
        if steps >= horizon {
            valid_trajs.push((ti, steps - horizon + 1));
        }
    }
    require(
        !valid_trajs.is_empty(),
        format!("no trajectory long enough for horizon {horizon}"),
    )?;
    let mut out = Vec::with_capacity(batch_size);
    for _ in 0..batch_size {
        let (ti, max_starts) = valid_trajs[rng.index(valid_trajs.len())];
        let start = rng.index(max_starts);
        out.push(WindowRef {
            trajectory: ti,
            start,
            horizon,
        });
    }
    Ok(out)
}

/// Normalized geometric + endpoint horizon weights matching Astra EMBER-06 §1.3:
/// `eff_w[k] = 0.8 * (0.95^k / sum) + 0.2 * 1_{k == K-1}`.
pub fn horizon_weights(horizon: usize) -> Vec<f64> {
    let mut g = Vec::with_capacity(horizon);
    let mut sum = 0.0_f64;
    let mut cur = 1.0_f64;
    for _ in 0..horizon {
        g.push(cur);
        sum += cur;
        cur *= 0.95;
    }
    let mut w = Vec::with_capacity(horizon);
    for (k, &val) in g.iter().enumerate() {
        let base = 0.8 * (val / sum);
        w.push(if k + 1 == horizon { base + 0.2 } else { base });
    }
    w
}

/// Calibration-fitted `f64` Welford observation normalizer with `ln_1p` transform,
/// `1e-4` std floor, ±5 clamping, and active-channel tracking.
#[derive(Clone, Debug)]
pub struct ObsNormalizer {
    pub count: u64,
    pub mean: [f64; OBS_DIM],
    pub m2: [f64; OBS_DIM],
    pub std: [f64; OBS_DIM],
    pub active: [bool; OBS_DIM],
    pub frozen: bool,
}

impl Default for ObsNormalizer {
    fn default() -> Self {
        Self::new()
    }
}

impl ObsNormalizer {
    pub fn new() -> Self {
        Self {
            count: 0,
            mean: [0.0; OBS_DIM],
            m2: [0.0; OBS_DIM],
            std: [1.0; OBS_DIM],
            active: [true; OBS_DIM],
            frozen: false,
        }
    }

    #[inline]
    fn transform_raw(idx: usize, x: f32) -> f64 {
        let v = f64::from(x);
        if LOG1P_CHANNELS[idx] {
            v.max(0.0).ln_1p()
        } else {
            v
        }
    }

    pub fn update(&mut self, raw: &[f32; OBS_DIM]) -> Result<()> {
        require(!self.frozen, "cannot update frozen ObsNormalizer")?;
        self.count += 1;
        let n = self.count as f64;
        for i in 0..OBS_DIM {
            let x = Self::transform_raw(i, raw[i]);
            require(x.is_finite(), format!("non-finite obs channel {i}"))?;
            let delta = x - self.mean[i];
            self.mean[i] += delta / n;
            let delta2 = x - self.mean[i];
            self.m2[i] += delta * delta2;
        }
        Ok(())
    }

    pub fn fit_calibration(&mut self, observations: &[[f32; OBS_DIM]]) -> Result<()> {
        for obs in observations {
            self.update(obs)?;
        }
        self.freeze();
        Ok(())
    }

    pub fn freeze(&mut self) {
        let denom = if self.count > 1 {
            (self.count - 1) as f64
        } else {
            1.0
        };
        for i in 0..OBS_DIM {
            let var = (self.m2[i] / denom).max(0.0);
            let s = var.sqrt();
            self.active[i] = s >= 1e-4;
            self.std[i] = s.max(1e-4);
        }
        self.frozen = true;
    }

    pub fn normalize(&self, raw: &[f32; OBS_DIM]) -> [f32; OBS_DIM] {
        let mut out = [0.0_f32; OBS_DIM];
        for i in 0..OBS_DIM {
            if !self.active[i] {
                out[i] = 0.0;
            } else {
                let x = Self::transform_raw(i, raw[i]);
                out[i] = ((x - self.mean[i]) / self.std[i]).clamp(-5.0, 5.0) as f32;
            }
        }
        out
    }

    /// Overwrite observation action-echo slots `48..64` with the known applied action,
    /// transformed through the exact same normalizer statistics (Astra EMBER-06 §1.4).
    #[inline]
    pub fn overwrite_action_echo(&self, obs_norm: &mut [f32; OBS_DIM], action: &[f32; ACTION_DIM]) {
        for k in 0..ACTION_DIM {
            let i = 48 + k;
            if !self.active[i] {
                obs_norm[i] = 0.0;
            } else {
                obs_norm[i] =
                    ((f64::from(action[k]) - self.mean[i]) / self.std[i]).clamp(-5.0, 5.0) as f32;
            }
        }
    }

    pub fn denormalize(&self, norm: &[f32; OBS_DIM]) -> [f32; OBS_DIM] {
        let mut out = [0.0_f32; OBS_DIM];
        for i in 0..OBS_DIM {
            let x = f64::from(norm[i]) * self.std[i] + self.mean[i];
            out[i] = if LOG1P_CHANNELS[i] {
                x.clamp(-10.0, 12.0).exp_m1().max(0.0) as f32
            } else {
                x as f32
            };
        }
        out
    }

    pub fn active_feature_count(&self) -> usize {
        self.active.iter().filter(|&&a| a).count().max(1)
    }

    /// Normalized MSE restricted to non-constant active features (and excluding
    /// echoed previous-action channels `[48..64]` when `physical_only` is true).
    pub fn active_mse(
        &self,
        pred: &[f32; OBS_DIM],
        target: &[f32; OBS_DIM],
        physical_only: bool,
    ) -> f64 {
        let end = if physical_only { 48 } else { OBS_DIM };
        let mut sum = 0.0_f64;
        let mut cnt = 0usize;
        for i in 0..end {
            if self.active[i] {
                let d = f64::from(pred[i]) - f64::from(target[i]);
                sum += d * d;
                cnt += 1;
            }
        }
        if cnt > 0 {
            sum / (cnt as f64)
        } else {
            0.0
        }
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "count": self.count,
            "mean_bits": f64_vec_bits(&self.mean),
            "m2_bits": f64_vec_bits(&self.m2),
            "std_bits": f64_vec_bits(&self.std),
            "active": self.active.to_vec(),
            "frozen": self.frozen,
        })
    }

    pub fn restore(v: &Value) -> Result<Self> {
        let count = v
            .get("count")
            .and_then(|x| x.as_u64())
            .ok_or("missing norm.count")?;
        let mean_v = f64_vec_from_bits_field(v, "mean_bits")?;
        let m2_v = f64_vec_from_bits_field(v, "m2_bits")?;
        let std_v = f64_vec_from_bits_field(v, "std_bits")?;
        let active_v: Vec<bool> =
            serde_json::from_value(v.get("active").cloned().ok_or("missing norm.active")?)?;
        let frozen = v
            .get("frozen")
            .and_then(|x| x.as_bool())
            .ok_or("missing norm.frozen")?;
        require(
            mean_v.len() == OBS_DIM
                && m2_v.len() == OBS_DIM
                && std_v.len() == OBS_DIM
                && active_v.len() == OBS_DIM,
            "invalid restored ObsNormalizer dimensions",
        )?;
        let mut mean = [0.0_f64; OBS_DIM];
        let mut m2 = [0.0_f64; OBS_DIM];
        let mut std = [1.0_f64; OBS_DIM];
        let mut active = [true; OBS_DIM];
        mean.copy_from_slice(&mean_v);
        m2.copy_from_slice(&m2_v);
        std.copy_from_slice(&std_v);
        active.copy_from_slice(&active_v);
        Ok(Self {
            count,
            mean,
            m2,
            std,
            active,
            frozen,
        })
    }
}

/// Common action-conditioned dynamics predictor interface.
pub trait DynamicsPredictor {
    fn name(&self) -> &'static str;
    fn param_count(&self) -> usize;
    fn boundary_hits(&self) -> u64 {
        0
    }
    fn reset_boundary_hits(&self) {}

    /// Predict normalized next observation `x_hat_{t+1}` from normalized `x_t` and `a_t`.
    fn predict_obs(&self, obs_norm: &[f32; OBS_DIM], action: &[f32; ACTION_DIM]) -> [f32; OBS_DIM];

    /// Open-loop multi-step prediction over a sequence of future actions.
    /// Observation-space predictors overwrite slots `48..64` with the known normalized
    /// action via `norm` before feeding each prediction back in.
    fn rollout_obs(
        &self,
        obs_norm: &[f32; OBS_DIM],
        actions: &[[f32; ACTION_DIM]],
        norm: Option<&ObsNormalizer>,
    ) -> Vec<[f32; OBS_DIM]> {
        let mut cur = *obs_norm;
        let mut out = Vec::with_capacity(actions.len());
        for a in actions {
            cur = self.predict_obs(&cur, a);
            if let Some(nrm) = norm {
                nrm.overwrite_action_echo(&mut cur, a);
            }
            out.push(cur);
        }
        out
    }
}

/// Simple dense linear layer (`y = W x + b`) with AdamW moments.
#[derive(Clone, Debug)]
pub struct DenseLayer {
    pub in_dim: usize,
    pub out_dim: usize,
    pub w: Vec<f32>,
    pub b: Vec<f32>,
    pub mw: Vec<f32>,
    pub vw: Vec<f32>,
    pub mb: Vec<f32>,
    pub vb: Vec<f32>,
}

impl DenseLayer {
    pub fn xavier(in_dim: usize, out_dim: usize, rng: &mut Rng) -> Self {
        Self::xavier_scaled(in_dim, out_dim, 1.0, rng)
    }

    pub fn xavier_scaled(in_dim: usize, out_dim: usize, scale: f32, rng: &mut Rng) -> Self {
        let limit = (6.0_f32 / (in_dim + out_dim) as f32).sqrt() * scale;
        let mut w = Vec::with_capacity(out_dim * in_dim);
        for _ in 0..(out_dim * in_dim) {
            w.push(rng.signed() * limit);
        }
        let b = vec![0.0_f32; out_dim];
        Self {
            in_dim,
            out_dim,
            mw: vec![0.0; out_dim * in_dim],
            vw: vec![0.0; out_dim * in_dim],
            mb: vec![0.0; out_dim],
            vb: vec![0.0; out_dim],
            w,
            b,
        }
    }

    pub fn param_count(&self) -> usize {
        self.w.len() + self.b.len()
    }

    #[inline]
    pub fn forward(&self, x: &[f32], out: &mut [f32]) {
        for o in 0..self.out_dim {
            let row = o * self.in_dim;
            let mut sum = self.b[o];
            for i in 0..self.in_dim {
                sum += self.w[row + i] * x[i];
            }
            out[o] = sum;
        }
    }

    pub fn ema_update_from(&mut self, online: &Self, tau: f32) {
        let one_m = 1.0 - tau;
        for (e, &o) in self.w.iter_mut().zip(online.w.iter()) {
            *e = tau * *e + one_m * o;
        }
        for (e, &o) in self.b.iter_mut().zip(online.b.iter()) {
            *e = tau * *e + one_m * o;
        }
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "in_dim": self.in_dim,
            "out_dim": self.out_dim,
            "w_bits": f32_vec_bits(&self.w),
            "b_bits": f32_vec_bits(&self.b),
            "mw_bits": f32_vec_bits(&self.mw),
            "vw_bits": f32_vec_bits(&self.vw),
            "mb_bits": f32_vec_bits(&self.mb),
            "vb_bits": f32_vec_bits(&self.vb),
        })
    }

    pub fn restore(v: &Value) -> Result<Self> {
        let in_dim = v.get("in_dim").and_then(|x| x.as_u64()).ok_or("missing in_dim")? as usize;
        let out_dim = v.get("out_dim").and_then(|x| x.as_u64()).ok_or("missing out_dim")? as usize;
        let w = f32_vec_from_bits_field(v, "w_bits")?;
        let b = f32_vec_from_bits_field(v, "b_bits")?;
        let mw = f32_vec_from_bits_field(v, "mw_bits")?;
        let vw = f32_vec_from_bits_field(v, "vw_bits")?;
        let mb = f32_vec_from_bits_field(v, "mb_bits")?;
        let vb = f32_vec_from_bits_field(v, "vb_bits")?;
        require(
            w.len() == in_dim * out_dim
                && b.len() == out_dim
                && mw.len() == w.len()
                && vw.len() == w.len()
                && mb.len() == b.len()
                && vb.len() == b.len(),
            "restored DenseLayer dimensions mismatch",
        )?;
        Ok(Self {
            in_dim,
            out_dim,
            w,
            b,
            mw,
            vw,
            mb,
            vb,
        })
    }
}

/// AdamW optimizer hyperparameters.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct AdamWConfig {
    pub lr: f32,
    pub beta1: f32,
    pub beta2: f32,
    pub eps: f32,
    pub weight_decay: f32,
    pub grad_clip: f32,
}

impl Default for AdamWConfig {
    fn default() -> Self {
        Self {
            lr: 0.0012,
            beta1: 0.9,
            beta2: 0.999,
            eps: 1e-8,
            weight_decay: 1e-4,
            grad_clip: 1.0,
        }
    }
}

fn adamw_step_layers(
    layers: &mut [&mut DenseLayer],
    grads_w: &[Vec<f32>],
    grads_b: &[Vec<f32>],
    step: u64,
    cfg: AdamWConfig,
    anchor: Option<(&[&DenseLayer], f32)>,
) -> Result<f32> {
    let mut sq_norm = 0.0_f64;
    for (li, (gw, gb)) in grads_w.iter().zip(grads_b.iter()).enumerate() {
        for (i, &g) in gw.iter().enumerate() {
            let mut ge = g;
            if let Some((anc, lam)) = anchor {
                ge += 2.0 * lam * (layers[li].w[i] - anc[li].w[i]);
            }
            require(ge.is_finite(), "non-finite weight gradient in AdamW")?;
            sq_norm += f64::from(ge) * f64::from(ge);
        }
        for (i, &g) in gb.iter().enumerate() {
            let mut ge = g;
            if let Some((anc, lam)) = anchor {
                ge += 2.0 * lam * (layers[li].b[i] - anc[li].b[i]);
            }
            require(ge.is_finite(), "non-finite bias gradient in AdamW")?;
            sq_norm += f64::from(ge) * f64::from(ge);
        }
    }
    let norm = sq_norm.sqrt() as f32;
    let clip_scale = if norm > cfg.grad_clip && norm > 0.0 {
        cfg.grad_clip / norm
    } else {
        1.0
    };
    let bc1 = 1.0 - cfg.beta1.powi(step.min(100_000) as i32);
    let bc2 = 1.0 - cfg.beta2.powi(step.min(100_000) as i32);

    for (li, ((layer, gw), gb)) in layers
        .iter_mut()
        .zip(grads_w.iter())
        .zip(grads_b.iter())
        .enumerate()
    {
        for i in 0..layer.w.len() {
            let mut ge = gw[i];
            if let Some((anc, lam)) = anchor {
                ge += 2.0 * lam * (layer.w[i] - anc[li].w[i]);
            }
            let g = ge * clip_scale;
            layer.mw[i] = cfg.beta1 * layer.mw[i] + (1.0 - cfg.beta1) * g;
            layer.vw[i] = cfg.beta2 * layer.vw[i] + (1.0 - cfg.beta2) * g * g;
            let m_hat = layer.mw[i] / bc1;
            let v_hat = layer.vw[i] / bc2;
            layer.w[i] -= cfg.lr * (m_hat / (v_hat.sqrt() + cfg.eps) + cfg.weight_decay * layer.w[i]);
            require(layer.w[i].is_finite(), "non-finite weight after AdamW step")?;
        }
        for i in 0..layer.b.len() {
            let mut ge = gb[i];
            if let Some((anc, lam)) = anchor {
                ge += 2.0 * lam * (layer.b[i] - anc[li].b[i]);
            }
            let g = ge * clip_scale;
            layer.mb[i] = cfg.beta1 * layer.mb[i] + (1.0 - cfg.beta1) * g;
            layer.vb[i] = cfg.beta2 * layer.vb[i] + (1.0 - cfg.beta2) * g * g;
            let m_hat = layer.mb[i] / bc1;
            let v_hat = layer.vb[i] / bc2;
            layer.b[i] -= cfg.lr * (m_hat / (v_hat.sqrt() + cfg.eps));
            require(layer.b[i].is_finite(), "non-finite bias after AdamW step")?;
        }
    }
    Ok(norm)
}

fn solve_spd_f64(a: &[f64], b: &[f64], n: usize) -> Result<Vec<f64>> {
    let mut l = vec![0.0_f64; n * n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a[i * n + j];
            for k in 0..j {
                sum -= l[i * n + k] * l[j * n + k];
            }
            if i == j {
                require(sum > 1e-14 && sum.is_finite(), "ridge SPD solve failed")?;
                l[i * n + j] = sum.sqrt();
            } else {
                l[i * n + j] = sum / l[j * n + j];
            }
        }
    }
    let mut y = vec![0.0_f64; n];
    for i in 0..n {
        let mut sum = b[i];
        for j in 0..i {
            sum -= l[i * n + j] * y[j];
        }
        y[i] = sum / l[i * n + i];
    }
    let mut x = vec![0.0_f64; n];
    for i in (0..n).rev() {
        let mut sum = y[i];
        for j in (i + 1)..n {
            sum -= l[j * n + i] * x[j];
        }
        x[i] = sum / l[i * n + i];
    }
    Ok(x)
}

/// Detached linear ridge probe `x_hat = W z + b` fitted ONLY on calibration encoded states.
#[derive(Clone, Debug)]
pub struct RidgeReadout {
    pub in_dim: usize,
    pub out_dim: usize,
    pub w: Vec<f32>,
    pub b: Vec<f32>,
    pub fitted: bool,
}

impl RidgeReadout {
    pub fn empty(in_dim: usize, out_dim: usize) -> Self {
        Self {
            in_dim,
            out_dim,
            w: vec![0.0; out_dim * in_dim],
            b: vec![0.0; out_dim],
            fitted: false,
        }
    }

    pub fn fit(&mut self, features: &[Vec<f32>], targets: &[[f32; OBS_DIM]], lambda: f64) -> Result<()> {
        require(
            !features.is_empty() && features.len() == targets.len(),
            "ridge fit requires nonempty matching features and targets",
        )?;
        let d = self.in_dim;
        let p = d + 1;
        let mut xtx = vec![0.0_f64; p * p];
        let mut xty = vec![0.0_f64; p * self.out_dim];

        for (feat, tgt) in features.iter().zip(targets.iter()) {
            for i in 0..d {
                let fi = f64::from(feat[i]);
                for j in 0..=i {
                    xtx[i * p + j] += fi * f64::from(feat[j]);
                }
                xtx[d * p + i] += fi;
                for o in 0..self.out_dim {
                    xty[i * self.out_dim + o] += fi * f64::from(tgt[o]);
                }
            }
            xtx[d * p + d] += 1.0;
            for o in 0..self.out_dim {
                xty[d * self.out_dim + o] += f64::from(tgt[o]);
            }
        }
        for i in 0..p {
            for j in 0..i {
                xtx[j * p + i] = xtx[i * p + j];
            }
            xtx[i * p + i] += if i < d { lambda } else { 1e-8 };
        }

        for o in 0..self.out_dim {
            let mut rhs = vec![0.0_f64; p];
            for i in 0..p {
                rhs[i] = xty[i * self.out_dim + o];
            }
            let sol = solve_spd_f64(&xtx, &rhs, p)?;
            for i in 0..d {
                self.w[o * d + i] = sol[i] as f32;
            }
            self.b[o] = sol[d] as f32;
        }
        self.fitted = true;
        Ok(())
    }

    pub fn predict(&self, feat: &[f32]) -> [f32; OBS_DIM] {
        let mut out = [0.0_f32; OBS_DIM];
        for o in 0..self.out_dim {
            let row = o * self.in_dim;
            let mut sum = self.b[o];
            for i in 0..self.in_dim {
                sum += self.w[row + i] * feat[i];
            }
            out[o] = sum.clamp(-SAFE_STATE_GUARD, SAFE_STATE_GUARD);
        }
        out
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "in_dim": self.in_dim,
            "out_dim": self.out_dim,
            "w_bits": f32_vec_bits(&self.w),
            "b_bits": f32_vec_bits(&self.b),
            "fitted": self.fitted,
        })
    }

    pub fn restore(v: &Value) -> Result<Self> {
        let in_dim = v.get("in_dim").and_then(|x| x.as_u64()).ok_or("missing readout.in_dim")? as usize;
        let out_dim = v.get("out_dim").and_then(|x| x.as_u64()).ok_or("missing readout.out_dim")? as usize;
        let w = f32_vec_from_bits_field(v, "w_bits")?;
        let b = f32_vec_from_bits_field(v, "b_bits")?;
        let fitted = v.get("fitted").and_then(|x| x.as_bool()).ok_or("missing readout.fitted")?;
        require(w.len() == in_dim * out_dim && b.len() == out_dim, "invalid readout dims")?;
        Ok(Self {
            in_dim,
            out_dim,
            w,
            b,
            fitted,
        })
    }
}

// ---------------------------------------------------------------------------
// P0: Persistence Predictor
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct PersistencePredictor;

impl DynamicsPredictor for PersistencePredictor {
    fn name(&self) -> &'static str {
        "persistence"
    }
    fn param_count(&self) -> usize {
        0
    }
    fn predict_obs(&self, obs_norm: &[f32; OBS_DIM], _action: &[f32; ACTION_DIM]) -> [f32; OBS_DIM] {
        *obs_norm
    }
}

// ---------------------------------------------------------------------------
// P1: Linear ARX Predictor
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct LinearArxPredictor {
    pub readout: RidgeReadout,
}

impl LinearArxPredictor {
    pub fn new() -> Self {
        Self {
            readout: RidgeReadout::empty(OBS_DIM + ACTION_DIM, OBS_DIM),
        }
    }

    pub fn fit(&mut self, transitions: &[Transition], norm: &ObsNormalizer, lambda: f64) -> Result<()> {
        let mut feats = Vec::with_capacity(transitions.len());
        let mut targets = Vec::with_capacity(transitions.len());
        for tr in transitions {
            let x = norm.normalize(&tr.obs_array());
            let nx = norm.normalize(&tr.next_obs_array());
            let a = tr.action_array();
            let mut f = Vec::with_capacity(OBS_DIM + ACTION_DIM);
            f.extend_from_slice(&x);
            f.extend_from_slice(&a);
            let mut dx = [0.0_f32; OBS_DIM];
            for i in 0..OBS_DIM {
                dx[i] = nx[i] - x[i];
            }
            feats.push(f);
            targets.push(dx);
        }
        self.readout.fit(&feats, &targets, lambda)
    }
}

impl Default for LinearArxPredictor {
    fn default() -> Self {
        Self::new()
    }
}

impl DynamicsPredictor for LinearArxPredictor {
    fn name(&self) -> &'static str {
        "linear_arx"
    }
    fn param_count(&self) -> usize {
        self.readout.w.len() + self.readout.b.len()
    }
    fn predict_obs(&self, obs_norm: &[f32; OBS_DIM], action: &[f32; ACTION_DIM]) -> [f32; OBS_DIM] {
        let mut feat = [0.0_f32; OBS_DIM + ACTION_DIM];
        feat[..OBS_DIM].copy_from_slice(obs_norm);
        feat[OBS_DIM..].copy_from_slice(action);
        let dx = self.readout.predict(&feat);
        let mut out = [0.0_f32; OBS_DIM];
        for i in 0..OBS_DIM {
            out[i] = (obs_norm[i] + dx[i]).clamp(-SAFE_STATE_GUARD, SAFE_STATE_GUARD);
        }
        out
    }
}

// ---------------------------------------------------------------------------
// P2: Random Frozen Nonlinear Features + Ridge Readout
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct FrozenFeaturesPredictor {
    pub proj: DenseLayer,
    pub readout: RidgeReadout,
}

impl FrozenFeaturesPredictor {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ 0x4652_4f5a_454e_3031);
        Self {
            proj: DenseLayer::xavier(OBS_DIM + ACTION_DIM, JEPA_HIDDEN, &mut rng),
            readout: RidgeReadout::empty(JEPA_HIDDEN, OBS_DIM),
        }
    }

    fn features(&self, obs_norm: &[f32; OBS_DIM], action: &[f32; ACTION_DIM]) -> Vec<f32> {
        let mut inp = [0.0_f32; OBS_DIM + ACTION_DIM];
        inp[..OBS_DIM].copy_from_slice(obs_norm);
        inp[OBS_DIM..].copy_from_slice(action);
        let mut h = vec![0.0_f32; JEPA_HIDDEN];
        self.proj.forward(&inp, &mut h);
        for v in &mut h {
            *v = v.tanh();
        }
        h
    }

    pub fn fit(&mut self, transitions: &[Transition], norm: &ObsNormalizer, lambda: f64) -> Result<()> {
        let mut feats = Vec::with_capacity(transitions.len());
        let mut targets = Vec::with_capacity(transitions.len());
        for tr in transitions {
            let x = norm.normalize(&tr.obs_array());
            let nx = norm.normalize(&tr.next_obs_array());
            let a = tr.action_array();
            feats.push(self.features(&x, &a));
            let mut dx = [0.0_f32; OBS_DIM];
            for i in 0..OBS_DIM {
                dx[i] = nx[i] - x[i];
            }
            targets.push(dx);
        }
        self.readout.fit(&feats, &targets, lambda)
    }
}

impl DynamicsPredictor for FrozenFeaturesPredictor {
    fn name(&self) -> &'static str {
        "frozen_features"
    }
    fn param_count(&self) -> usize {
        self.readout.w.len() + self.readout.b.len()
    }
    fn predict_obs(&self, obs_norm: &[f32; OBS_DIM], action: &[f32; ACTION_DIM]) -> [f32; OBS_DIM] {
        let feat = self.features(obs_norm, action);
        let dx = self.readout.predict(&feat);
        let mut out = [0.0_f32; OBS_DIM];
        for i in 0..OBS_DIM {
            out[i] = (obs_norm[i] + dx[i]).clamp(-SAFE_STATE_GUARD, SAFE_STATE_GUARD);
        }
        out
    }
}

// ---------------------------------------------------------------------------
// P3 & P4: Direct Nonlinear MLP Predictor (shared leaky residual forward + K-step BPTT!)
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct DirectMlpPredictor {
    pub label: &'static str,
    pub l1: DenseLayer,
    pub l2: DenseLayer,
    pub leak: f32,
    pub alpha: f32,
    pub opt: AdamWConfig,
    pub updates: u64,
    pub transitions_seen: u64,
    guard_hits: AtomicU64,
}

impl Clone for DirectMlpPredictor {
    fn clone(&self) -> Self {
        Self {
            label: self.label,
            l1: self.l1.clone(),
            l2: self.l2.clone(),
            leak: self.leak,
            alpha: self.alpha,
            opt: self.opt,
            updates: self.updates,
            transitions_seen: self.transitions_seen,
            guard_hits: AtomicU64::new(self.guard_hits.load(Ordering::Relaxed)),
        }
    }
}

impl DirectMlpPredictor {
    pub fn new(seed: u64, opt: AdamWConfig) -> Self {
        Self::new_named("direct_mlp", seed, opt)
    }

    pub fn new_named(label: &'static str, seed: u64, opt: AdamWConfig) -> Self {
        let mut rng = Rng::new(seed ^ 0x4449_5245_4354_4d4c);
        Self {
            label,
            l1: DenseLayer::xavier(OBS_DIM + ACTION_DIM, JEPA_HIDDEN, &mut rng),
            l2: DenseLayer::xavier_scaled(JEPA_HIDDEN, OBS_DIM, 0.05, &mut rng),
            leak: DEFAULT_LEAK,
            alpha: DEFAULT_ALPHA,
            opt,
            updates: 0,
            transitions_seen: 0,
            guard_hits: AtomicU64::new(0),
        }
    }

    /// Single shared forward step used identically in training, evaluation, and MPC.
    #[inline]
    pub fn step_forward(
        &self,
        x: &[f32; OBS_DIM],
        a: &[f32; ACTION_DIM],
        h_act_out: Option<&mut [f32; JEPA_HIDDEN]>,
        raw_out: Option<&mut [f32; OBS_DIM]>,
    ) -> [f32; OBS_DIM] {
        let mut inp = [0.0_f32; OBS_DIM + ACTION_DIM];
        inp[..OBS_DIM].copy_from_slice(x);
        inp[OBS_DIM..].copy_from_slice(a);
        let mut h = [0.0_f32; JEPA_HIDDEN];
        self.l1.forward(&inp, &mut h);
        for v in &mut h {
            *v = v.tanh();
        }
        let mut f_out = [0.0_f32; OBS_DIM];
        self.l2.forward(&h, &mut f_out);
        if let Some(ha) = h_act_out {
            *ha = h;
        }
        let mut next = [0.0_f32; OBS_DIM];
        let mut raw = [0.0_f32; OBS_DIM];
        let mut hits = 0u64;
        for i in 0..OBS_DIM {
            let r = (1.0 - self.leak) * x[i] + self.alpha * f_out[i];
            raw[i] = r;
            if r.abs() > SAFE_STATE_GUARD {
                hits += 1;
            }
            next[i] = r.clamp(-SAFE_STATE_GUARD, SAFE_STATE_GUARD);
        }
        if hits > 0 {
            self.guard_hits.fetch_add(hits, Ordering::Relaxed);
        }
        if let Some(ro) = raw_out {
            *ro = raw;
        }
        next
    }

    /// Exact K-step BPTT loss and analytical gradients over contiguous normalized windows.
    /// Overwrites channels `48..64` with the known normalized applied action at every rollout step.
    pub fn compute_windows_loss_and_grads(
        &self,
        trajectories: &[Trajectory],
        windows: &[WindowRef],
        norm: &ObsNormalizer,
    ) -> Result<(f32, [Vec<f32>; 2], [Vec<f32>; 2])> {
        require(!windows.is_empty(), "empty window batch")?;
        let bs = windows.len();
        let k_len = windows[0].horizon;
        require(k_len >= 1, "horizon must be >= 1")?;
        let weights = horizon_weights(k_len);

        let mut phys_active = [false; OBS_DIM];
        let mut active_cnt = 0usize;
        for i in 0..48 {
            if norm.active[i] {
                phys_active[i] = true;
                active_cnt += 1;
            }
        }
        let active_f = active_cnt.max(1) as f64;
        let b_f = bs as f64;

        let mut gw1 = vec![0.0_f32; self.l1.w.len()];
        let mut gb1 = vec![0.0_f32; self.l1.b.len()];
        let mut gw2 = vec![0.0_f32; self.l2.w.len()];
        let mut gb2 = vec![0.0_f32; self.l2.b.len()];
        let mut total_loss = 0.0_f64;

        let mut x_in_seq = vec![[0.0_f32; OBS_DIM]; k_len];
        let mut h_seq = vec![[0.0_f32; JEPA_HIDDEN]; k_len];
        let mut raw_seq = vec![[0.0_f32; OBS_DIM]; k_len];
        let mut x_out_seq = vec![[0.0_f32; OBS_DIM]; k_len];
        let mut target_seq = vec![[0.0_f32; OBS_DIM]; k_len];

        for wref in windows {
            require(wref.horizon == k_len, "mixed window horizons in batch")?;
            let traj = &trajectories[wref.trajectory];
            let mut cur = norm.normalize(&traj.obs[wref.start]);

            for k in 0..k_len {
                let a = &traj.actions[wref.start + k];
                x_in_seq[k] = cur;
                let next_pred = self.step_forward(
                    &cur,
                    a,
                    Some(&mut h_seq[k]),
                    Some(&mut raw_seq[k]),
                );
                x_out_seq[k] = next_pred;
                target_seq[k] = norm.normalize(&traj.obs[wref.start + k + 1]);

                let mut step_mse = 0.0_f64;
                for i in 0..48 {
                    if phys_active[i] {
                        let d = f64::from(next_pred[i]) - f64::from(target_seq[k][i]);
                        step_mse += d * d;
                    }
                }
                total_loss += weights[k] * (step_mse / (b_f * active_f));

                cur = next_pred;
                norm.overwrite_action_echo(&mut cur, a);
            }

            // Full BPTT backward from k = k_len-1 down to 0
            let mut dx_carry = [0.0_f32; OBS_DIM];
            for k in (0..k_len).rev() {
                let a = &traj.actions[wref.start + k];
                let scale = (2.0 * weights[k] / (b_f * active_f)) as f32;
                let mut dx_tot = [0.0_f32; OBS_DIM];
                for i in 0..48 {
                    let direct = if phys_active[i] {
                        scale * (x_out_seq[k][i] - target_seq[k][i])
                    } else {
                        0.0
                    };
                    let grad_after = direct + dx_carry[i];
                    dx_tot[i] = if raw_seq[k][i].abs() <= SAFE_STATE_GUARD {
                        grad_after
                    } else {
                        0.0
                    };
                }
                // Channels 48..64 were overwritten by known action -> zero gradient flows back through them!

                // Layer 2 grad
                for o in 0..48 {
                    let df = self.alpha * dx_tot[o];
                    gb2[o] += df;
                    let row = o * JEPA_HIDDEN;
                    for j in 0..JEPA_HIDDEN {
                        gw2[row + j] += df * h_seq[k][j];
                    }
                }

                // Layer 1 grad + recurrent state gradient
                let mut dh = [0.0_f32; JEPA_HIDDEN];
                for j in 0..JEPA_HIDDEN {
                    let mut sum = 0.0_f32;
                    for o in 0..48 {
                        sum += self.l2.w[o * JEPA_HIDDEN + j] * (self.alpha * dx_tot[o]);
                    }
                    let g = sum * (1.0 - h_seq[k][j] * h_seq[k][j]);
                    dh[j] = g;
                    gb1[j] += g;
                    let row = j * (OBS_DIM + ACTION_DIM);
                    for i in 0..OBS_DIM {
                        gw1[row + i] += g * x_in_seq[k][i];
                    }
                    for i in 0..ACTION_DIM {
                        gw1[row + OBS_DIM + i] += g * a[i];
                    }
                }

                let mut next_carry = [0.0_f32; OBS_DIM];
                for i in 0..48 {
                    let mut from_l1 = 0.0_f32;
                    for j in 0..JEPA_HIDDEN {
                        from_l1 += self.l1.w[j * (OBS_DIM + ACTION_DIM) + i] * dh[j];
                    }
                    next_carry[i] = (1.0 - self.leak) * dx_tot[i] + from_l1;
                }
                dx_carry = next_carry;
            }
        }

        Ok((total_loss as f32, [gw1, gw2], [gb1, gb2]))
    }

    pub fn train_windows_step(
        &mut self,
        trajectories: &[Trajectory],
        windows: &[WindowRef],
        norm: &ObsNormalizer,
    ) -> Result<f32> {
        let (loss, gws, gbs) = self.compute_windows_loss_and_grads(trajectories, windows, norm)?;
        self.updates += 1;
        self.transitions_seen += (windows.len() * windows[0].horizon) as u64;
        let mut layers = [&mut self.l1, &mut self.l2];
        adamw_step_layers(&mut layers, &gws, &gbs, self.updates, self.opt, None)?;
        Ok(loss)
    }

    /// Train with a pre-generated sequence of `(horizon, windows)` batches so P4 and P6
    /// consume the EXACT SAME sampled windows, order, and update count!
    pub fn train_on_window_schedule(
        &mut self,
        trajectories: &[Trajectory],
        schedule: &[Vec<WindowRef>],
        norm: &ObsNormalizer,
    ) -> Result<f32> {
        let mut last = 0.0_f32;
        for batch in schedule {
            last = self.train_windows_step(trajectories, batch, norm)?;
        }
        Ok(last)
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "l1": self.l1.snapshot(),
            "l2": self.l2.snapshot(),
            "leak_bits": f32_bits(self.leak),
            "alpha_bits": f32_bits(self.alpha),
            "updates": self.updates,
            "transitions_seen": self.transitions_seen,
        })
    }

    pub fn restore(&mut self, v: &Value) -> Result<()> {
        self.l1 = DenseLayer::restore(v.get("l1").ok_or("missing direct_mlp.l1")?)?;
        self.l2 = DenseLayer::restore(v.get("l2").ok_or("missing direct_mlp.l2")?)?;
        self.leak = f32_from_bits_field(v, "leak_bits")?;
        self.alpha = f32_from_bits_field(v, "alpha_bits")?;
        self.updates = v
            .get("updates")
            .and_then(|x| x.as_u64())
            .ok_or("missing direct_mlp.updates")?;
        self.transitions_seen = v
            .get("transitions_seen")
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        Ok(())
    }
}

impl DynamicsPredictor for DirectMlpPredictor {
    fn name(&self) -> &'static str {
        self.label
    }
    fn param_count(&self) -> usize {
        self.l1.param_count() + self.l2.param_count()
    }
    fn boundary_hits(&self) -> u64 {
        self.guard_hits.load(Ordering::Relaxed)
    }
    fn reset_boundary_hits(&self) {
        self.guard_hits.store(0, Ordering::Relaxed);
    }
    fn predict_obs(&self, obs_norm: &[f32; OBS_DIM], action: &[f32; ACTION_DIM]) -> [f32; OBS_DIM] {
        self.step_forward(obs_norm, action, None, None)
    }
}

// ---------------------------------------------------------------------------
// P5 & P6: Tiny JEPA Action-Conditioned Latent Predictor (17,152 trainable params)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct JepaLossTerms {
    pub total: f32,
    pub pred: f32,
    pub var: f32,
    pub cov: f32,
    pub growth: f32,
    pub grad_norm: f32,
}

/// Multi-horizon training curriculum (default from Astra EMBER-06 §1.3:
/// 32 @ K=1, 48 @ K=4, 80 @ K=8 = 160 total updates, batch 32).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct MultiHorizonCurriculum {
    pub batch_size: usize,
    pub stages: [(usize, usize); 3], // (updates, horizon)
}

impl MultiHorizonCurriculum {
    pub fn k8_default() -> Self {
        Self {
            batch_size: 32,
            stages: [(32, 1), (48, 4), (80, 8)],
        }
    }

    pub fn for_max_horizon(max_k: usize) -> Self {
        if max_k <= 1 {
            Self {
                batch_size: 32,
                stages: [(160, 1), (0, 1), (0, 1)],
            }
        } else {
            let mid = (max_k / 2).max(2);
            Self {
                batch_size: 32,
                stages: [(32, 1), (48, mid), (80, max_k)],
            }
        }
    }

    /// Generate a deterministic schedule of contiguous window batches reusable across
    /// both `DirectMlp` (`P4`) and `TinyJepa` (`P6`) for exact matched comparisons.
    pub fn build_schedule(
        &self,
        trajectories: &[Trajectory],
        rng: &mut Rng,
    ) -> Result<Vec<Vec<WindowRef>>> {
        let mut schedule = Vec::new();
        for &(updates, h) in &self.stages {
            for _ in 0..updates {
                schedule.push(sample_windows(trajectories, h, self.batch_size, rng)?);
            }
        }
        Ok(schedule)
    }
}

#[derive(Debug)]
pub struct TinyJepaPredictor {
    pub label: &'static str,
    pub enc1: DenseLayer,
    pub enc2: DenseLayer,
    pub ema1: DenseLayer,
    pub ema2: DenseLayer,
    pub pred1: DenseLayer,
    pub pred2: DenseLayer,
    pub readout: RidgeReadout,
    pub leak: f32,
    pub alpha: f32,
    pub opt: AdamWConfig,
    pub ema_tau: f32,
    pub var_weight: f32,
    pub cov_weight: f32,
    pub growth_weight: f32,
    pub updates: u64,
    pub transitions_seen: u64,
    guard_hits: AtomicU64,
}

impl Clone for TinyJepaPredictor {
    fn clone(&self) -> Self {
        Self {
            label: self.label,
            enc1: self.enc1.clone(),
            enc2: self.enc2.clone(),
            ema1: self.ema1.clone(),
            ema2: self.ema2.clone(),
            pred1: self.pred1.clone(),
            pred2: self.pred2.clone(),
            readout: self.readout.clone(),
            leak: self.leak,
            alpha: self.alpha,
            opt: self.opt,
            ema_tau: self.ema_tau,
            var_weight: self.var_weight,
            cov_weight: self.cov_weight,
            growth_weight: self.growth_weight,
            updates: self.updates,
            transitions_seen: self.transitions_seen,
            guard_hits: AtomicU64::new(self.guard_hits.load(Ordering::Relaxed)),
        }
    }
}

impl TinyJepaPredictor {
    pub fn new(seed: u64, opt: AdamWConfig) -> Self {
        Self::new_named("tiny_jepa", seed, opt)
    }

    pub fn new_named(label: &'static str, seed: u64, opt: AdamWConfig) -> Self {
        let mut rng = Rng::new(seed ^ 0x4a45_5041_454d_4252);
        let enc1 = DenseLayer::xavier(JEPA_ENC_IN, JEPA_HIDDEN, &mut rng);
        let enc2 = DenseLayer::xavier(JEPA_HIDDEN, LATENT_DIM, &mut rng);
        let ema1 = enc1.clone();
        let ema2 = enc2.clone();
        let pred1 = DenseLayer::xavier(JEPA_PRED_IN, JEPA_HIDDEN, &mut rng);
        let pred2 = DenseLayer::xavier_scaled(JEPA_HIDDEN, LATENT_DIM, 0.05, &mut rng);
        Self {
            label,
            enc1,
            enc2,
            ema1,
            ema2,
            pred1,
            pred2,
            readout: RidgeReadout::empty(LATENT_DIM, OBS_DIM),
            leak: DEFAULT_LEAK,
            alpha: DEFAULT_ALPHA,
            opt,
            ema_tau: 0.99,
            var_weight: 1.0,
            cov_weight: 0.08,
            growth_weight: 0.05,
            updates: 0,
            transitions_seen: 0,
            guard_hits: AtomicU64::new(0),
        }
    }

    #[inline]
    pub fn encode_online(&self, obs_norm: &[f32; OBS_DIM]) -> [f32; LATENT_DIM] {
        let mut h = [0.0_f32; JEPA_HIDDEN];
        self.enc1.forward(obs_norm, &mut h);
        for v in &mut h {
            *v = v.tanh();
        }
        let mut z = [0.0_f32; LATENT_DIM];
        self.enc2.forward(&h, &mut z);
        z
    }

    #[inline]
    pub fn encode_target(&self, obs_norm: &[f32; OBS_DIM]) -> [f32; LATENT_DIM] {
        let mut h = [0.0_f32; JEPA_HIDDEN];
        self.ema1.forward(obs_norm, &mut h);
        for v in &mut h {
            *v = v.tanh();
        }
        let mut z = [0.0_f32; LATENT_DIM];
        self.ema2.forward(&h, &mut z);
        z
    }

    /// Single shared latent transition `z_{k+1} = (1 - leak) z_k + alpha f(z_k, a_k)`
    /// used identically in training, evaluation, and MPC.
    #[inline]
    pub fn step_latent(
        &self,
        z_t: &[f32; LATENT_DIM],
        action: &[f32; ACTION_DIM],
        ph_act_out: Option<&mut [f32; JEPA_HIDDEN]>,
        raw_out: Option<&mut [f32; LATENT_DIM]>,
    ) -> [f32; LATENT_DIM] {
        let mut inp = [0.0_f32; JEPA_PRED_IN];
        inp[..LATENT_DIM].copy_from_slice(z_t);
        inp[LATENT_DIM..].copy_from_slice(action);
        let mut h = [0.0_f32; JEPA_HIDDEN];
        self.pred1.forward(&inp, &mut h);
        for v in &mut h {
            *v = v.tanh();
        }
        let mut f_out = [0.0_f32; LATENT_DIM];
        self.pred2.forward(&h, &mut f_out);
        if let Some(pa) = ph_act_out {
            *pa = h;
        }
        let mut z_next = [0.0_f32; LATENT_DIM];
        let mut z_raw = [0.0_f32; LATENT_DIM];
        let mut hits = 0u64;
        for i in 0..LATENT_DIM {
            let r = (1.0 - self.leak) * z_t[i] + self.alpha * f_out[i];
            z_raw[i] = r;
            if r.abs() > SAFE_STATE_GUARD {
                hits += 1;
            }
            z_next[i] = r.clamp(-SAFE_STATE_GUARD, SAFE_STATE_GUARD);
        }
        if hits > 0 {
            self.guard_hits.fetch_add(hits, Ordering::Relaxed);
        }
        if let Some(ro) = raw_out {
            *ro = z_raw;
        }
        z_next
    }

    #[inline]
    pub fn predict_latent(
        &self,
        z_t: &[f32; LATENT_DIM],
        action: &[f32; ACTION_DIM],
    ) -> [f32; LATENT_DIM] {
        self.step_latent(z_t, action, None, None)
    }

    /// Exact K-step multi-horizon BPTT loss and analytical gradients over contiguous windows:
    /// `L = L_pred(K) + var_weight * L_var(z_0) + cov_weight * L_cov(z_0) + growth_weight * L_growth`.
    /// Exposed publicly so unit tests verify analytical vs central finite-difference gradients
    /// at K=1, K=2, and K=5!
    #[allow(clippy::type_complexity)]
    pub fn compute_windows_loss_and_grads(
        &self,
        trajectories: &[Trajectory],
        windows: &[WindowRef],
        norm: &ObsNormalizer,
    ) -> Result<(JepaLossTerms, [Vec<f32>; 4], [Vec<f32>; 4])> {
        let bs = windows.len();
        require(bs >= 2, "TinyJepa VICReg batch size must be >= 2")?;
        let k_len = windows[0].horizon;
        require(k_len >= 1, "window horizon must be >= 1")?;
        let weights = horizon_weights(k_len);

        let mut x0_list = vec![[0.0_f32; OBS_DIM]; bs];
        let mut eh_act = vec![[0.0_f32; JEPA_HIDDEN]; bs];
        let mut z0_list = vec![[0.0_f32; LATENT_DIM]; bs];

        // Per-window, per-step forward caches for full BPTT
        let mut z_seq = vec![vec![[0.0_f32; LATENT_DIM]; k_len + 1]; bs];
        let mut z_raw = vec![vec![[0.0_f32; LATENT_DIM]; k_len]; bs];
        let mut ph_act = vec![vec![[0.0_f32; JEPA_HIDDEN]; k_len]; bs];
        let mut z_target = vec![vec![[0.0_f32; LATENT_DIM]; k_len]; bs];

        let b_f = bs as f64;
        let bm1 = (bs - 1) as f64;
        let d_f = LATENT_DIM as f64;
        let k_f = k_len as f64;

        let mut pred_loss = 0.0_f64;
        let mut growth_loss = 0.0_f64;

        for (b, wref) in windows.iter().enumerate() {
            require(wref.horizon == k_len, "mixed window horizons in batch")?;
            let traj = &trajectories[wref.trajectory];
            let x0 = norm.normalize(&traj.obs[wref.start]);
            x0_list[b] = x0;

            let mut h = [0.0_f32; JEPA_HIDDEN];
            self.enc1.forward(&x0, &mut h);
            for i in 0..JEPA_HIDDEN {
                eh_act[b][i] = h[i].tanh();
            }
            self.enc2.forward(&eh_act[b], &mut z0_list[b]);
            z_seq[b][0] = z0_list[b];

            for k in 0..k_len {
                let a = &traj.actions[wref.start + k];
                let z_next = self.step_latent(
                    &z_seq[b][k],
                    a,
                    Some(&mut ph_act[b][k]),
                    Some(&mut z_raw[b][k]),
                );
                z_seq[b][k + 1] = z_next;

                let x_tgt = norm.normalize(&traj.obs[wref.start + k + 1]);
                let z_tgt = self.encode_target(&x_tgt);
                z_target[b][k] = z_tgt;

                let mut step_mse = 0.0_f64;
                let mut sq_mag = 0.0_f64;
                for j in 0..LATENT_DIM {
                    let diff = f64::from(z_next[j]) - f64::from(z_tgt[j]);
                    step_mse += diff * diff;
                    sq_mag += f64::from(z_next[j]) * f64::from(z_next[j]);
                }
                pred_loss += weights[k] * (step_mse / (b_f * d_f));
                let rms = (sq_mag / d_f).sqrt();
                let excess = (rms - f64::from(GROWTH_RMS_LIMIT)).max(0.0);
                growth_loss += (excess * excess) / (b_f * k_f);
            }
        }

        // VICReg variance + covariance regularization strictly on independent window starts z0!
        let mut mean = [0.0_f64; LATENT_DIM];
        for b in 0..bs {
            for j in 0..LATENT_DIM {
                mean[j] += f64::from(z0_list[b][j]);
            }
        }
        for m in &mut mean {
            *m /= b_f;
        }
        let mut u = vec![[0.0_f64; LATENT_DIM]; bs];
        for b in 0..bs {
            for j in 0..LATENT_DIM {
                u[b][j] = f64::from(z0_list[b][j]) - mean[j];
            }
        }
        let mut cov = [[0.0_f64; LATENT_DIM]; LATENT_DIM];
        for b in 0..bs {
            for i in 0..LATENT_DIM {
                let ui = u[b][i];
                for j in 0..=i {
                    cov[i][j] += ui * u[b][j];
                }
            }
        }
        for i in 0..LATENT_DIM {
            for j in 0..=i {
                cov[i][j] /= bm1;
                cov[j][i] = cov[i][j];
            }
        }

        let mut var_loss = 0.0_f64;
        let mut dz0_reg = vec![[0.0_f64; LATENT_DIM]; bs];
        let vw = f64::from(self.var_weight);
        for j in 0..LATENT_DIM {
            let std_j = (cov[j][j] + 1e-4).sqrt();
            if std_j < 1.0 {
                var_loss += 1.0 - std_j;
                let coeff = -vw / (d_f * std_j * bm1);
                for b in 0..bs {
                    dz0_reg[b][j] += coeff * u[b][j];
                }
            }
        }
        var_loss /= d_f;

        let mut cov_loss = 0.0_f64;
        let cw = f64::from(self.cov_weight);
        let cov_grad_scale = (4.0 * cw) / (d_f * bm1);
        for i in 0..LATENT_DIM {
            for j in 0..LATENT_DIM {
                if i != j {
                    let cij = cov[i][j];
                    cov_loss += cij * cij;
                    let c_scaled = cov_grad_scale * cij;
                    for b in 0..bs {
                        dz0_reg[b][i] += c_scaled * u[b][j];
                    }
                }
            }
        }
        cov_loss /= d_f;

        // Backward pass through all K recurrent transitions + encoder
        let mut gw_e1 = vec![0.0_f32; self.enc1.w.len()];
        let mut gb_e1 = vec![0.0_f32; self.enc1.b.len()];
        let mut gw_e2 = vec![0.0_f32; self.enc2.w.len()];
        let mut gb_e2 = vec![0.0_f32; self.enc2.b.len()];
        let mut gw_p1 = vec![0.0_f32; self.pred1.w.len()];
        let mut gb_p1 = vec![0.0_f32; self.pred1.b.len()];
        let mut gw_p2 = vec![0.0_f32; self.pred2.w.len()];
        let mut gb_p2 = vec![0.0_f32; self.pred2.b.len()];

        let gw_coeff = f64::from(self.growth_weight);

        for (b, wref) in windows.iter().enumerate() {
            let traj = &trajectories[wref.trajectory];
            let mut dz_carry = [0.0_f32; LATENT_DIM];

            for k in (0..k_len).rev() {
                let z_next = &z_seq[b][k + 1];
                let z_tgt = &z_target[b][k];
                let pred_scale = (2.0 * weights[k] / (b_f * d_f)) as f32;

                // Growth penalty gradient on z_next
                let mut sq_mag = 0.0_f64;
                for j in 0..LATENT_DIM {
                    sq_mag += f64::from(z_next[j]) * f64::from(z_next[j]);
                }
                let rms = (sq_mag / d_f).sqrt();
                let g_scale = if rms > f64::from(GROWTH_RMS_LIMIT) && rms > 1e-12 {
                    ((2.0 * gw_coeff * (rms - f64::from(GROWTH_RMS_LIMIT))) / (b_f * k_f * d_f * rms)) as f32
                } else {
                    0.0
                };

                let mut dz_eff = [0.0_f32; LATENT_DIM];
                for j in 0..LATENT_DIM {
                    let g_tot =
                        dz_carry[j] + pred_scale * (z_next[j] - z_tgt[j]) + g_scale * z_next[j];
                    dz_eff[j] = if z_raw[b][k][j].abs() <= SAFE_STATE_GUARD {
                        g_tot
                    } else {
                        0.0
                    };
                }

                // Predictor layer 2
                for o in 0..LATENT_DIM {
                    let df = self.alpha * dz_eff[o];
                    gb_p2[o] += df;
                    let row = o * JEPA_HIDDEN;
                    for j in 0..JEPA_HIDDEN {
                        gw_p2[row + j] += df * ph_act[b][k][j];
                    }
                }
                // Predictor layer 1
                let a = &traj.actions[wref.start + k];
                let mut dph = [0.0_f32; JEPA_HIDDEN];
                for j in 0..JEPA_HIDDEN {
                    let mut sum = 0.0_f32;
                    for o in 0..LATENT_DIM {
                        sum += self.pred2.w[o * JEPA_HIDDEN + j] * (self.alpha * dz_eff[o]);
                    }
                    let g = sum * (1.0 - ph_act[b][k][j] * ph_act[b][k][j]);
                    dph[j] = g;
                    gb_p1[j] += g;
                    let row = j * JEPA_PRED_IN;
                    for i in 0..LATENT_DIM {
                        gw_p1[row + i] += g * z_seq[b][k][i];
                    }
                    for i in 0..ACTION_DIM {
                        gw_p1[row + LATENT_DIM + i] += g * a[i];
                    }
                }

                // Propagate gradient backward to z_seq[b][k]
                let mut next_carry = [0.0_f32; LATENT_DIM];
                for i in 0..LATENT_DIM {
                    let mut from_p1 = 0.0_f32;
                    for j in 0..JEPA_HIDDEN {
                        from_p1 += self.pred1.w[j * JEPA_PRED_IN + i] * dph[j];
                    }
                    next_carry[i] = (1.0 - self.leak) * dz_eff[i] + from_p1;
                }
                dz_carry = next_carry;
            }

            // Combine BPTT gradient at z0 with VICReg gradient at z0, backprop into online encoder
            let mut dz0 = [0.0_f32; LATENT_DIM];
            for j in 0..LATENT_DIM {
                dz0[j] = dz_carry[j] + dz0_reg[b][j] as f32;
            }
            for o in 0..LATENT_DIM {
                let d = dz0[o];
                gb_e2[o] += d;
                let row = o * JEPA_HIDDEN;
                for j in 0..JEPA_HIDDEN {
                    gw_e2[row + j] += d * eh_act[b][j];
                }
            }
            for j in 0..JEPA_HIDDEN {
                let mut sum = 0.0_f32;
                for o in 0..LATENT_DIM {
                    sum += self.enc2.w[o * JEPA_HIDDEN + j] * dz0[o];
                }
                let g = sum * (1.0 - eh_act[b][j] * eh_act[b][j]);
                gb_e1[j] += g;
                let row = j * JEPA_ENC_IN;
                for i in 0..JEPA_ENC_IN {
                    gw_e1[row + i] += g * x0_list[b][i];
                }
            }
        }

        let total = pred_loss + vw * var_loss + cw * cov_loss + gw_coeff * growth_loss;
        let terms = JepaLossTerms {
            total: total as f32,
            pred: pred_loss as f32,
            var: var_loss as f32,
            cov: cov_loss as f32,
            growth: growth_loss as f32,
            grad_norm: 0.0,
        };
        Ok((terms, [gw_e1, gw_e2, gw_p1, gw_p2], [gb_e1, gb_e2, gb_p1, gb_p2]))
    }

    pub fn train_windows_step(
        &mut self,
        trajectories: &[Trajectory],
        windows: &[WindowRef],
        norm: &ObsNormalizer,
        anchor: Option<(&Self, f32)>,
    ) -> Result<JepaLossTerms> {
        let (mut terms, gws, gbs) = self.compute_windows_loss_and_grads(trajectories, windows, norm)?;
        self.updates += 1;
        self.transitions_seen += (windows.len() * windows[0].horizon) as u64;
        let mut layers = [&mut self.enc1, &mut self.enc2, &mut self.pred1, &mut self.pred2];
        let gnorm = if let Some((anc, lam)) = anchor {
            let anc_layers = [&anc.enc1, &anc.enc2, &anc.pred1, &anc.pred2];
            adamw_step_layers(&mut layers, &gws, &gbs, self.updates, self.opt, Some((&anc_layers, lam)))?
        } else {
            adamw_step_layers(&mut layers, &gws, &gbs, self.updates, self.opt, None)?
        };
        terms.grad_norm = gnorm;
        self.ema1.ema_update_from(&self.enc1, self.ema_tau);
        self.ema2.ema_update_from(&self.enc2, self.ema_tau);
        Ok(terms)
    }

    pub fn train_on_window_schedule(
        &mut self,
        trajectories: &[Trajectory],
        schedule: &[Vec<WindowRef>],
        norm: &ObsNormalizer,
        anchor: Option<(&Self, f32)>,
    ) -> Result<JepaLossTerms> {
        let mut last = JepaLossTerms {
            total: 0.0,
            pred: 0.0,
            var: 0.0,
            cov: 0.0,
            growth: 0.0,
            grad_norm: 0.0,
        };
        for batch in schedule {
            last = self.train_windows_step(trajectories, batch, norm, anchor)?;
        }
        Ok(last)
    }

    /// Convenience 1-step transition trainer (used by fast scouting candidate evaluation).
    pub fn train_transitions(
        &mut self,
        transitions: &[Transition],
        norm: &ObsNormalizer,
        updates: usize,
        batch_size: usize,
        rng: &mut Rng,
    ) -> Result<JepaLossTerms> {
        require(transitions.len() >= 2, "TinyJepa requires >= 2 transitions")?;
        let trajs: Vec<Trajectory> = transitions
            .iter()
            .map(|t| Trajectory {
                obs: vec![t.obs_array(), t.next_obs_array()],
                actions: vec![t.action_array()],
            })
            .collect();
        let bsz = batch_size.min(trajs.len()).max(2);
        let mut last = JepaLossTerms {
            total: 0.0,
            pred: 0.0,
            var: 0.0,
            cov: 0.0,
            growth: 0.0,
            grad_norm: 0.0,
        };
        for _ in 0..updates {
            let wins = sample_windows(&trajs, 1, bsz, rng)?;
            last = self.train_windows_step(&trajs, &wins, norm, None)?;
        }
        Ok(last)
    }

    /// Fit detached linear ridge readout probe strictly on a separate calibration dataset.
    pub fn fit_detached_readout(
        &mut self,
        calibration_obs: &[[f32; OBS_DIM]],
        norm: &ObsNormalizer,
        lambda: f64,
    ) -> Result<()> {
        let mut feats = Vec::with_capacity(calibration_obs.len());
        let mut targets = Vec::with_capacity(calibration_obs.len());
        for obs in calibration_obs {
            let xn = norm.normalize(obs);
            let z = self.encode_online(&xn);
            feats.push(z.to_vec());
            targets.push(xn);
        }
        self.readout.fit(&feats, &targets, lambda)
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "enc1": self.enc1.snapshot(),
            "enc2": self.enc2.snapshot(),
            "ema1": self.ema1.snapshot(),
            "ema2": self.ema2.snapshot(),
            "pred1": self.pred1.snapshot(),
            "pred2": self.pred2.snapshot(),
            "readout": self.readout.snapshot(),
            "leak_bits": f32_bits(self.leak),
            "alpha_bits": f32_bits(self.alpha),
            "ema_tau_bits": f32_bits(self.ema_tau),
            "var_weight_bits": f32_bits(self.var_weight),
            "cov_weight_bits": f32_bits(self.cov_weight),
            "growth_weight_bits": f32_bits(self.growth_weight),
            "updates": self.updates,
            "transitions_seen": self.transitions_seen,
        })
    }

    pub fn restore(&mut self, v: &Value) -> Result<()> {
        self.enc1 = DenseLayer::restore(v.get("enc1").ok_or("missing jepa.enc1")?)?;
        self.enc2 = DenseLayer::restore(v.get("enc2").ok_or("missing jepa.enc2")?)?;
        self.ema1 = DenseLayer::restore(v.get("ema1").ok_or("missing jepa.ema1")?)?;
        self.ema2 = DenseLayer::restore(v.get("ema2").ok_or("missing jepa.ema2")?)?;
        self.pred1 = DenseLayer::restore(v.get("pred1").ok_or("missing jepa.pred1")?)?;
        self.pred2 = DenseLayer::restore(v.get("pred2").ok_or("missing jepa.pred2")?)?;
        self.readout = RidgeReadout::restore(v.get("readout").ok_or("missing jepa.readout")?)?;
        self.leak = f32_from_bits_field(v, "leak_bits")?;
        self.alpha = f32_from_bits_field(v, "alpha_bits")?;
        self.ema_tau = f32_from_bits_field(v, "ema_tau_bits")?;
        self.var_weight = f32_from_bits_field(v, "var_weight_bits")?;
        self.cov_weight = f32_from_bits_field(v, "cov_weight_bits")?;
        self.growth_weight = f32_from_bits_field(v, "growth_weight_bits")?;
        self.updates = v
            .get("updates")
            .and_then(|x| x.as_u64())
            .ok_or("missing jepa.updates")?;
        self.transitions_seen = v
            .get("transitions_seen")
            .and_then(|x| x.as_u64())
            .unwrap_or(0);
        Ok(())
    }
}

impl DynamicsPredictor for TinyJepaPredictor {
    fn name(&self) -> &'static str {
        self.label
    }

    fn param_count(&self) -> usize {
        self.enc1.param_count()
            + self.enc2.param_count()
            + self.pred1.param_count()
            + self.pred2.param_count()
    }

    fn boundary_hits(&self) -> u64 {
        self.guard_hits.load(Ordering::Relaxed)
    }

    fn reset_boundary_hits(&self) {
        self.guard_hits.store(0, Ordering::Relaxed);
    }

    fn predict_obs(&self, obs_norm: &[f32; OBS_DIM], action: &[f32; ACTION_DIM]) -> [f32; OBS_DIM] {
        let z = self.encode_online(obs_norm);
        let z_next = self.predict_latent(&z, action);
        self.readout.predict(&z_next)
    }

    fn rollout_obs(
        &self,
        obs_norm: &[f32; OBS_DIM],
        actions: &[[f32; ACTION_DIM]],
        _norm: Option<&ObsNormalizer>,
    ) -> Vec<[f32; OBS_DIM]> {
        let mut z = self.encode_online(obs_norm);
        let mut out = Vec::with_capacity(actions.len());
        for a in actions {
            z = self.predict_latent(&z, a);
            out.push(self.readout.predict(&z));
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Collapse Diagnostics & Common-Start Multi-Horizon Benchmark Suite
// ---------------------------------------------------------------------------

pub fn symmetric_eigenvalues_32(mut a: [[f64; LATENT_DIM]; LATENT_DIM]) -> [f64; LATENT_DIM] {
    for _sweep in 0..48 {
        let mut max_off = 0.0_f64;
        for p in 0..LATENT_DIM {
            for q in (p + 1)..LATENT_DIM {
                let apq = a[p][q];
                max_off = max_off.max(apq.abs());
                if apq.abs() < 1e-13 {
                    continue;
                }
                let tau = (a[q][q] - a[p][p]) / (2.0 * apq);
                let t = if tau >= 0.0 {
                    1.0 / (tau + (1.0 + tau * tau).sqrt())
                } else {
                    -1.0 / (-tau + (1.0 + tau * tau).sqrt())
                };
                let c = 1.0 / (1.0 + t * t).sqrt();
                let s = t * c;
                let app = a[p][p];
                let aqq = a[q][q];
                a[p][p] = app - t * apq;
                a[q][q] = aqq + t * apq;
                a[p][q] = 0.0;
                a[q][p] = 0.0;
                for r in 0..LATENT_DIM {
                    if r != p && r != q {
                        let arp = a[r][p];
                        let arq = a[r][q];
                        let nrp = c * arp - s * arq;
                        let nrq = s * arp + c * arq;
                        a[r][p] = nrp;
                        a[p][r] = nrp;
                        a[r][q] = nrq;
                        a[q][r] = nrq;
                    }
                }
            }
        }
        if max_off < 1e-12 {
            break;
        }
    }
    let mut eigs = [0.0_f64; LATENT_DIM];
    for i in 0..LATENT_DIM {
        eigs[i] = a[i][i].max(0.0);
    }
    eigs
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JepaCollapseDiagnostics {
    pub latent_std_min: f64,
    pub latent_std_mean: f64,
    pub latent_std_max: f64,
    pub effective_rank: f64,
    pub mean_pairwise_distance: f64,
    pub latent_pred_mse: f64,
    pub latent_persistence_mse: f64,
    pub latent_persistence_skill: f64,
    pub action_sensitivity: f64,
    pub reconstruction_nmse: f64,
    pub boundary_hits: u64,
}

pub fn compute_jepa_diagnostics(
    jepa: &TinyJepaPredictor,
    eval_transitions: &[Transition],
    norm: &ObsNormalizer,
) -> JepaCollapseDiagnostics {
    if eval_transitions.len() < 2 {
        return JepaCollapseDiagnostics {
            latent_std_min: 0.0,
            latent_std_mean: 0.0,
            latent_std_max: 0.0,
            effective_rank: 0.0,
            mean_pairwise_distance: 0.0,
            latent_pred_mse: 0.0,
            latent_persistence_mse: 0.0,
            latent_persistence_skill: 0.0,
            action_sensitivity: 0.0,
            reconstruction_nmse: 0.0,
            boundary_hits: 0,
        };
    }

    jepa.reset_boundary_hits();
    let n = eval_transitions.len();
    let mut zs = Vec::with_capacity(n);
    let mut lat_pred_mse = 0.0_f64;
    let mut lat_pers_mse = 0.0_f64;
    let mut recon_mse = 0.0_f64;
    let mut act_sens_sum = 0.0_f64;

    for (i, tr) in eval_transitions.iter().enumerate() {
        let xn = norm.normalize(&tr.obs_array());
        let nxn = norm.normalize(&tr.next_obs_array());
        let a = tr.action_array();
        let z = jepa.encode_online(&xn);
        let z_next_true = jepa.encode_target(&nxn);
        let z_next_pred = jepa.predict_latent(&z, &a);

        let a_shuf = eval_transitions[(i + n / 2) % n].action_array();
        let z_next_shuf = jepa.predict_latent(&z, &a_shuf);

        let mut p_err = 0.0_f64;
        let mut pers_err = 0.0_f64;
        let mut sens = 0.0_f64;
        for j in 0..LATENT_DIM {
            let dp = f64::from(z_next_pred[j]) - f64::from(z_next_true[j]);
            let dk = f64::from(z[j]) - f64::from(z_next_true[j]);
            let ds = f64::from(z_next_pred[j]) - f64::from(z_next_shuf[j]);
            p_err += dp * dp;
            pers_err += dk * dk;
            sens += ds * ds;
        }
        lat_pred_mse += p_err / (LATENT_DIM as f64);
        lat_pers_mse += pers_err / (LATENT_DIM as f64);
        act_sens_sum += (sens / (LATENT_DIM as f64)).sqrt();

        let x_recon = jepa.readout.predict(&z);
        recon_mse += norm.active_mse(&x_recon, &xn, true);
        zs.push(z);
    }

    let nf = n as f64;
    lat_pred_mse /= nf;
    lat_pers_mse /= nf;
    recon_mse /= nf;
    let action_sensitivity = act_sens_sum / nf;
    let latent_persistence_skill = if lat_pers_mse > 1e-12 {
        1.0 - (lat_pred_mse / lat_pers_mse)
    } else {
        0.0
    };

    let mut mean = [0.0_f64; LATENT_DIM];
    for z in &zs {
        for j in 0..LATENT_DIM {
            mean[j] += f64::from(z[j]);
        }
    }
    for m in &mut mean {
        *m /= nf;
    }
    let mut cov = [[0.0_f64; LATENT_DIM]; LATENT_DIM];
    for z in &zs {
        for i in 0..LATENT_DIM {
            let ui = f64::from(z[i]) - mean[i];
            for j in 0..=i {
                cov[i][j] += ui * (f64::from(z[j]) - mean[j]);
            }
        }
    }
    let denom = (n - 1) as f64;
    let mut std_min = f64::INFINITY;
    let mut std_max = 0.0_f64;
    let mut std_sum = 0.0_f64;
    for i in 0..LATENT_DIM {
        for j in 0..=i {
            cov[i][j] /= denom;
            cov[j][i] = cov[i][j];
        }
        let s = cov[i][i].max(0.0).sqrt();
        std_min = std_min.min(s);
        std_max = std_max.max(s);
        std_sum += s;
    }

    let eigs = symmetric_eigenvalues_32(cov);
    let eig_sum: f64 = eigs.iter().sum();
    let effective_rank = if eig_sum > 1e-15 {
        let mut h = 0.0_f64;
        for &e in &eigs {
            let p = e / eig_sum;
            if p > 1e-15 {
                h -= p * p.ln();
            }
        }
        h.exp()
    } else {
        0.0
    };

    let stride = (n / 64).max(1);
    let mut sub = Vec::new();
    let mut idx = 0;
    while idx < n && sub.len() < 64 {
        sub.push(zs[idx]);
        idx += stride;
    }
    let mut dist_sum = 0.0_f64;
    let mut pairs = 0usize;
    for i in 0..sub.len() {
        for j in (i + 1)..sub.len() {
            let mut sq = 0.0_f64;
            for k in 0..LATENT_DIM {
                let d = f64::from(sub[i][k]) - f64::from(sub[j][k]);
                sq += d * d;
            }
            dist_sum += sq.sqrt();
            pairs += 1;
        }
    }

    JepaCollapseDiagnostics {
        latent_std_min: std_min,
        latent_std_mean: std_sum / (LATENT_DIM as f64),
        latent_std_max: std_max,
        effective_rank,
        mean_pairwise_distance: if pairs > 0 { dist_sum / pairs as f64 } else { 0.0 },
        latent_pred_mse: lat_pred_mse,
        latent_persistence_mse: lat_pers_mse,
        latent_persistence_skill,
        action_sensitivity,
        reconstruction_nmse: recon_mse,
        boundary_hits: jepa.boundary_hits(),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HorizonMetrics {
    pub horizon_steps: usize,
    pub open_loop_nmse: f64,
    pub persistence_nmse: f64,
    pub persistence_skill: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PredictorEvalReport {
    pub name: String,
    pub param_count: usize,
    pub boundary_hits: u64,
    pub teacher_forced_1step_nmse: f64,
    pub horizons: Vec<HorizonMetrics>,
}

/// Evaluate any `DynamicsPredictor` on a fixed set of starting positions supporting ALL
/// requested horizons (`H = 1, 5, 8, 20, 50, 100`) using identical observation-space NMSE
/// and action-echo normalization overwrite for observation-space predictors.
pub fn evaluate_predictor_horizons(
    predictor: &dyn DynamicsPredictor,
    trajectories: &[Trajectory],
    norm: &ObsNormalizer,
    horizons: &[usize],
) -> PredictorEvalReport {
    predictor.reset_boundary_hits();
    let mut tf_sum = 0.0_f64;
    let mut tf_cnt = 0usize;

    let max_h = horizons.iter().copied().max().unwrap_or(1);
    let mut ol_sums = vec![0.0_f64; horizons.len()];
    let mut pers_sums = vec![0.0_f64; horizons.len()];
    let mut h_counts = vec![0usize; horizons.len()];

    for traj in trajectories {
        let len = traj.step_count();
        if len == 0 {
            continue;
        }
        let norm_obs: Vec<[f32; OBS_DIM]> = traj.obs.iter().map(|o| norm.normalize(o)).collect();

        for t in 0..len {
            let pred = predictor.predict_obs(&norm_obs[t], &traj.actions[t]);
            tf_sum += norm.active_mse(&pred, &norm_obs[t + 1], true);
            tf_cnt += 1;
        }

        // Fixed common starting positions supporting ALL horizons cleanly (Astra EMBER-06 §1.4)
        let max_start = len.saturating_sub(max_h);
        if max_start == 0 {
            let avail = len.min(max_h);
            let acts = &traj.actions[0..avail];
            let preds = predictor.rollout_obs(&norm_obs[0], acts, Some(norm));
            for (hi, &h) in horizons.iter().enumerate() {
                if h >= 1 && h <= avail {
                    ol_sums[hi] += norm.active_mse(&preds[h - 1], &norm_obs[h], true);
                    pers_sums[hi] += norm.active_mse(&norm_obs[0], &norm_obs[h], true);
                    h_counts[hi] += 1;
                }
            }
            continue;
        }
        let stride = (max_start / 20).max(1);
        let mut t0 = 0;
        while t0 <= max_start {
            let acts = &traj.actions[t0..(t0 + max_h)];
            let preds = predictor.rollout_obs(&norm_obs[t0], acts, Some(norm));
            for (hi, &h) in horizons.iter().enumerate() {
                if h >= 1 && h <= max_h {
                    ol_sums[hi] += norm.active_mse(&preds[h - 1], &norm_obs[t0 + h], true);
                    pers_sums[hi] += norm.active_mse(&norm_obs[t0], &norm_obs[t0 + h], true);
                    h_counts[hi] += 1;
                }
            }
            t0 += stride;
        }
    }

    let mut horizon_reports = Vec::with_capacity(horizons.len());
    for (hi, &h) in horizons.iter().enumerate() {
        let c = h_counts[hi].max(1) as f64;
        let ol = ol_sums[hi] / c;
        let pm = pers_sums[hi] / c;
        let skill = if pm > 1e-12 { 1.0 - ol / pm } else { 0.0 };
        horizon_reports.push(HorizonMetrics {
            horizon_steps: h,
            open_loop_nmse: ol,
            persistence_nmse: pm,
            persistence_skill: skill,
        });
    }

    PredictorEvalReport {
        name: predictor.name().to_string(),
        param_count: predictor.param_count(),
        boundary_hits: predictor.boundary_hits(),
        teacher_forced_1step_nmse: if tf_cnt > 0 { tf_sum / tf_cnt as f64 } else { 0.0 },
        horizons: horizon_reports,
    }
}
