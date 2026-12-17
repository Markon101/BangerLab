//! EMBER-07: Deterministic Streaming Perceptual Evaluator & Soft-Band Rewards (`perception.rs`).
//!
//! Shared across both 12 kHz scouting rollouts and 48 kHz full renders using
//! seconds-based 40 ms windows / 10 ms hops in `f64`:
//!   - Pre-guard headroom & wet saturation instrumentation (`HeadroomMetrics`)
//!   - Anti-drone & attack/recovery breathing contrast (`R_B`)
//!   - Melody-band wet/dry masking preservation (`R_M`, 200-1200 Hz band)
//!   - Centered stereo correlation & side/mid width balance (`R_S`)
//!   - Closed-loop controller velocity & acceleration smoothness (`R_C`)

use super::ACTION_DIM;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub const MASTER_GUARD_LIMIT: f64 = 0.96;

/// Soft-band reward `B(x; l, u, s) = exp(- (max(l - x, 0, x - u) / s)^2 )` in `(0, 1]`.
#[inline]
pub fn soft_band(x: f64, lo: f64, hi: f64, scale: f64) -> f64 {
    if !x.is_finite() || scale <= 0.0 {
        return 0.0;
    }
    let dist = if x < lo {
        lo - x
    } else if x > hi {
        x - hi
    } else {
        0.0
    };
    let z = dist / scale;
    (-(z * z)).exp()
}

/// Pre-guard vs post-guard headroom and wet-path saturation telemetry (Astra EMBER-07 §2.1).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct HeadroomMetrics {
    pub pre_guard_peak: f64,
    pub post_guard_peak: f64,
    pub guard_hits: u64,
    pub guard_hit_fraction: f64,
    pub guard_excess_energy: f64,
    pub wet_saturation_fraction: f64,
    pub total_samples: u64,
}

/// Raw deterministic perceptual measurements extracted from dry, wet, pre-guard,
/// final-mix audio streams, and optional closed-loop action trajectories.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PerceptualMetrics {
    pub headroom: HeadroomMetrics,
    pub mix_rms: f64,
    pub dry_rms: f64,
    pub wet_rms: f64,
    pub crest_factor_db: f64,
    pub attack_recovery_contrast_db: Option<f64>,
    pub window_dynamic_range_db: f64,
    pub breathing_occupancy: f64,
    pub melody_wet_dry_ratio_db: Option<f64>,
    pub stereo_correlation: f64,
    pub side_mid_db: f64,
    pub negative_corr_fraction: f64,
    pub mono_folddown_loss_db: f64,
    pub action_velocity_rms: Option<f64>,
    pub action_accel_rms: Option<f64>,
    pub windows_evaluated: usize,
}

/// Individual soft-band perceptual rewards kept separately for Pareto inspection.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PerceptualRewards {
    pub headroom: f32,
    pub breathing: f32,
    pub melody_preservation: f32,
    pub stereo: f32,
    pub smoothness: Option<f32>,
    pub aggregate: f32,
}

/// Streaming 10 ms hop / 40 ms window perceptual accumulator in `f64`.
#[derive(Clone, Debug)]
pub struct PerceptualAccumulator {
    rate: u32,
    hop_samples: usize,
    sample_count: u64,

    // Global audio moments
    pre_guard_peak: f64,
    post_guard_peak: f64,
    guard_hits: u64,
    guard_excess_energy: f64,
    wet_sat_hits: u64,
    mix_sq: f64,
    dry_sq: f64,
    wet_sq: f64,
    // Global stereo centered covariance
    sum_l: f64,
    sum_r: f64,
    sum_ll: f64,
    sum_rr: f64,
    sum_lr: f64,
    mid_sq: f64,
    side_sq: f64,

    // Melody-band (200-1200 Hz) 1-pole filters on dry & wet mono signals
    alpha_hp_200: f64,
    alpha_lp_1200: f64,
    dry_lp_200: f64,
    dry_lp_1200: f64,
    wet_lp_200: f64,
    wet_lp_1200: f64,
    mel_dry_sq: f64,
    mel_wet_sq: f64,
    mel_active_samples: u64,

    // 10 ms sub-hop accumulators (aggregated into overlapping 40 ms windows at finalize)
    cur_hop_n: usize,
    cur_wet_sq: f64,
    cur_dry_sq: f64,
    cur_l_sum: f64,
    cur_r_sum: f64,
    cur_ll: f64,
    cur_rr: f64,
    cur_lr: f64,
    hop_wet_sq: Vec<f64>,
    hop_dry_sq: Vec<f64>,
    hop_l_sum: Vec<f64>,
    hop_r_sum: Vec<f64>,
    hop_ll: Vec<f64>,
    hop_rr: Vec<f64>,
    hop_lr: Vec<f64>,
    hop_n: Vec<usize>,

    // Optional closed-loop controller action history
    actions: Vec<[f32; ACTION_DIM]>,
}

impl PerceptualAccumulator {
    pub fn new(rate: u32) -> Self {
        let sr = f64::from(rate.max(1));
        let hop_samples = ((0.010 * sr).round() as usize).max(16);
        let alpha_hp_200 = 1.0 - (-2.0 * PI * 200.0 / sr).exp();
        let alpha_lp_1200 = 1.0 - (-2.0 * PI * 1200.0 / sr).exp();
        Self {
            rate: rate.max(1),
            hop_samples,
            sample_count: 0,
            pre_guard_peak: 0.0,
            post_guard_peak: 0.0,
            guard_hits: 0,
            guard_excess_energy: 0.0,
            wet_sat_hits: 0,
            mix_sq: 0.0,
            dry_sq: 0.0,
            wet_sq: 0.0,
            sum_l: 0.0,
            sum_r: 0.0,
            sum_ll: 0.0,
            sum_rr: 0.0,
            sum_lr: 0.0,
            mid_sq: 0.0,
            side_sq: 0.0,
            alpha_hp_200,
            alpha_lp_1200,
            dry_lp_200: 0.0,
            dry_lp_1200: 0.0,
            wet_lp_200: 0.0,
            wet_lp_1200: 0.0,
            mel_dry_sq: 0.0,
            mel_wet_sq: 0.0,
            mel_active_samples: 0,
            cur_hop_n: 0,
            cur_wet_sq: 0.0,
            cur_dry_sq: 0.0,
            cur_l_sum: 0.0,
            cur_r_sum: 0.0,
            cur_ll: 0.0,
            cur_rr: 0.0,
            cur_lr: 0.0,
            hop_wet_sq: Vec::new(),
            hop_dry_sq: Vec::new(),
            hop_l_sum: Vec::new(),
            hop_r_sum: Vec::new(),
            hop_ll: Vec::new(),
            hop_rr: Vec::new(),
            hop_lr: Vec::new(),
            hop_n: Vec::new(),
            actions: Vec::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn push_sample(
        &mut self,
        dry_l: f64,
        dry_r: f64,
        wet_pre_tanh_l: f64,
        wet_pre_tanh_r: f64,
        wet_l: f64,
        wet_r: f64,
        pre_guard_l: f64,
        pre_guard_r: f64,
        post_guard_l: f64,
        post_guard_r: f64,
    ) {
        self.sample_count += 1;

        let pg_abs = pre_guard_l.abs().max(pre_guard_r.abs());
        let post_abs = post_guard_l.abs().max(post_guard_r.abs());
        self.pre_guard_peak = self.pre_guard_peak.max(pg_abs);
        self.post_guard_peak = self.post_guard_peak.max(post_abs);

        let ex_l = (pre_guard_l.abs() - MASTER_GUARD_LIMIT).max(0.0);
        let ex_r = (pre_guard_r.abs() - MASTER_GUARD_LIMIT).max(0.0);
        if ex_l > 0.0 || ex_r > 0.0 {
            self.guard_hits += 1;
            self.guard_excess_energy += 0.5 * (ex_l * ex_l + ex_r * ex_r);
        }
        if wet_pre_tanh_l.abs().max(wet_pre_tanh_r.abs()) > 1.2 {
            self.wet_sat_hits += 1;
        }

        let mix_e = 0.5 * (post_guard_l * post_guard_l + post_guard_r * post_guard_r);
        let dry_e = 0.5 * (dry_l * dry_l + dry_r * dry_r);
        let wet_e = 0.5 * (wet_l * wet_l + wet_r * wet_r);
        self.mix_sq += mix_e;
        self.dry_sq += dry_e;
        self.wet_sq += wet_e;

        self.sum_l += post_guard_l;
        self.sum_r += post_guard_r;
        self.sum_ll += post_guard_l * post_guard_l;
        self.sum_rr += post_guard_r * post_guard_r;
        self.sum_lr += post_guard_l * post_guard_r;

        let mid = 0.5 * (post_guard_l + post_guard_r);
        let side = 0.5 * (post_guard_l - post_guard_r);
        self.mid_sq += mid * mid;
        self.side_sq += side * side;

        // Melody band (200-1200 Hz)
        let d_mono = 0.5 * (dry_l + dry_r);
        let w_mono = 0.5 * (wet_l + wet_r);
        self.dry_lp_200 += self.alpha_hp_200 * (d_mono - self.dry_lp_200);
        self.dry_lp_1200 += self.alpha_lp_1200 * (d_mono - self.dry_lp_1200);
        self.wet_lp_200 += self.alpha_hp_200 * (w_mono - self.wet_lp_200);
        self.wet_lp_1200 += self.alpha_lp_1200 * (w_mono - self.wet_lp_1200);
        let d_mel = self.dry_lp_1200 - self.dry_lp_200;
        let w_mel = self.wet_lp_1200 - self.wet_lp_200;
        if d_mel * d_mel > 1e-6 {
            self.mel_dry_sq += d_mel * d_mel;
            self.mel_wet_sq += w_mel * w_mel;
            self.mel_active_samples += 1;
        }

        // 10 ms sub-hop accumulation
        self.cur_hop_n += 1;
        self.cur_wet_sq += wet_e;
        self.cur_dry_sq += dry_e;
        self.cur_l_sum += post_guard_l;
        self.cur_r_sum += post_guard_r;
        self.cur_ll += post_guard_l * post_guard_l;
        self.cur_rr += post_guard_r * post_guard_r;
        self.cur_lr += post_guard_l * post_guard_r;

        if self.cur_hop_n >= self.hop_samples {
            self.flush_hop();
        }
    }

    fn flush_hop(&mut self) {
        if self.cur_hop_n == 0 {
            return;
        }
        self.hop_wet_sq.push(self.cur_wet_sq);
        self.hop_dry_sq.push(self.cur_dry_sq);
        self.hop_l_sum.push(self.cur_l_sum);
        self.hop_r_sum.push(self.cur_r_sum);
        self.hop_ll.push(self.cur_ll);
        self.hop_rr.push(self.cur_rr);
        self.hop_lr.push(self.cur_lr);
        self.hop_n.push(self.cur_hop_n);
        self.cur_hop_n = 0;
        self.cur_wet_sq = 0.0;
        self.cur_dry_sq = 0.0;
        self.cur_l_sum = 0.0;
        self.cur_r_sum = 0.0;
        self.cur_ll = 0.0;
        self.cur_rr = 0.0;
        self.cur_lr = 0.0;
    }

    pub fn push_action(&mut self, action: &[f32; ACTION_DIM]) {
        self.actions.push(*action);
    }

    fn percentile(sorted: &[f64], q: f64) -> f64 {
        if sorted.is_empty() {
            return 0.0;
        }
        let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
        let lo = pos.floor() as usize;
        let hi = pos.ceil() as usize;
        let frac = pos - lo as f64;
        sorted[lo] * (1.0 - frac) + sorted[hi] * frac
    }

    /// Finalize streaming perceptual metrics and soft-band rewards.
    /// `strike_times_sec` lists known dry strike onset times so attack (`0-100ms`)
    /// and uncontaminated recovery (`250-500ms`) contrast `D_dB` can be isolated cleanly.
    pub fn finalize(mut self, strike_times_sec: &[f64]) -> (PerceptualMetrics, PerceptualRewards) {
        self.flush_hop();
        let n = self.sample_count.max(1) as f64;
        let mix_rms = (self.mix_sq / n).sqrt();
        let dry_rms = (self.dry_sq / n).sqrt();
        let wet_rms = (self.wet_sq / n).sqrt();

        let guard_hit_fraction = (self.guard_hits as f64) / n;
        let wet_saturation_fraction = (self.wet_sat_hits as f64) / n;
        let headroom = HeadroomMetrics {
            pre_guard_peak: self.pre_guard_peak,
            post_guard_peak: self.post_guard_peak,
            guard_hits: self.guard_hits,
            guard_hit_fraction,
            guard_excess_energy: self.guard_excess_energy,
            wet_saturation_fraction,
            total_samples: self.sample_count,
        };

        let crest_factor_db = 20.0 * ((self.pre_guard_peak + 1e-9) / (mix_rms + 1e-9)).log10();

        // Centered global stereo correlation & side/mid width
        let mean_l = self.sum_l / n;
        let mean_r = self.sum_r / n;
        let var_l = (self.sum_ll / n - mean_l * mean_l).max(0.0);
        let var_r = (self.sum_rr / n - mean_r * mean_r).max(0.0);
        let cov_lr = self.sum_lr / n - mean_l * mean_r;
        let stereo_correlation = cov_lr / (var_l.sqrt() * var_r.sqrt() + 1e-12);
        let side_mid_db = 10.0 * ((self.side_sq + 1e-12) / (self.mid_sq + 1e-12)).log10();
        let mono_folddown_loss_db =
            10.0 * ((self.mix_sq + 1e-12) / (self.mid_sq + 1e-12)).log10().max(0.0);

        // Build overlapping 40 ms windows (4 consecutive 10 ms hops)
        let num_hops = self.hop_n.len();
        let win_hops = 4usize;
        let mut win_wet_db = Vec::new();
        let mut neg_corr_windows = 0usize;
        let mut active_corr_windows = 0usize;

        if num_hops >= win_hops {
            for start in 0..=(num_hops - win_hops) {
                let mut wn = 0usize;
                let mut w_wet = 0.0_f64;
                let mut ls = 0.0_f64;
                let mut rs = 0.0_f64;
                let mut ll = 0.0_f64;
                let mut rr = 0.0_f64;
                let mut lr = 0.0_f64;
                for h in start..(start + win_hops) {
                    wn += self.hop_n[h];
                    w_wet += self.hop_wet_sq[h];
                    ls += self.hop_l_sum[h];
                    rs += self.hop_r_sum[h];
                    ll += self.hop_ll[h];
                    rr += self.hop_rr[h];
                    lr += self.hop_lr[h];
                }
                let wnf = wn.max(1) as f64;
                let rms_w = (w_wet / wnf).sqrt();
                win_wet_db.push(20.0 * (rms_w + 1e-7).log10());

                let ml = ls / wnf;
                let mr = rs / wnf;
                let vl = (ll / wnf - ml * ml).max(0.0);
                let vr = (rr / wnf - mr * mr).max(0.0);
                if vl + vr > 1e-6 {
                    active_corr_windows += 1;
                    let c = (lr / wnf - ml * mr) / (vl.sqrt() * vr.sqrt() + 1e-12);
                    if c < 0.0 {
                        neg_corr_windows += 1;
                    }
                }
            }
        }

        let negative_corr_fraction = if active_corr_windows > 0 {
            neg_corr_windows as f64 / active_corr_windows as f64
        } else {
            0.0
        };

        let mut sorted_db = win_wet_db.clone();
        sorted_db.sort_by(|a, b| a.total_cmp(b));
        let q90 = Self::percentile(&sorted_db, 0.90);
        let q10 = Self::percentile(&sorted_db, 0.10);
        let window_dynamic_range_db = (q90 - q10).max(0.0);

        // Breathing occupancy: fraction of windows >= 12 dB below active wet reference (q90)
        let breath_thresh = q90 - 12.0;
        let breathing_occupancy = if !win_wet_db.is_empty() {
            win_wet_db.iter().filter(|&&db| db <= breath_thresh).count() as f64
                / (win_wet_db.len() as f64)
        } else {
            0.0
        };

        // Attack (0-100ms) vs uncontaminated recovery (250-500ms) contrast D_dB
        let hop_sec = (self.hop_samples as f64) / f64::from(self.rate);
        let mut att_e = 0.0_f64;
        let mut att_n = 0usize;
        let mut rec_e = 0.0_f64;
        let mut rec_n = 0usize;

        for (si, &t_strike) in strike_times_sec.iter().enumerate() {
            let next_strike = strike_times_sec.get(si + 1).copied().unwrap_or(f64::INFINITY);
            // Only use strikes whose 250-500ms recovery window is uncontaminated by the next strike
            if next_strike < t_strike + 0.50 {
                continue;
            }
            let a0 = ((t_strike / hop_sec).round() as usize).min(num_hops);
            let a1 = (((t_strike + 0.10) / hop_sec).round() as usize).min(num_hops);
            let r0 = (((t_strike + 0.25) / hop_sec).round() as usize).min(num_hops);
            let r1 = (((t_strike + 0.50) / hop_sec).round() as usize).min(num_hops);
            if a1 > a0 && r1 > r0 {
                for h in a0..a1 {
                    att_e += self.hop_wet_sq[h];
                    att_n += self.hop_n[h];
                }
                for h in r0..r1 {
                    rec_e += self.hop_wet_sq[h];
                    rec_n += self.hop_n[h];
                }
            }
        }
        let attack_recovery_contrast_db = if att_n > 0 && rec_n > 0 {
            let e_att = att_e / (att_n as f64);
            let e_rec = rec_e / (rec_n as f64);
            Some(10.0 * ((e_att + 1e-12) / (e_rec + 1e-12)).log10())
        } else {
            None
        };

        // Melody preservation masking ratio M = 10 log10(E_wet_mel / E_dry_mel)
        let melody_wet_dry_ratio_db = if self.mel_active_samples >= 32 && self.mel_dry_sq > 1e-10 {
            Some(10.0 * ((self.mel_wet_sq + 1e-12) / (self.mel_dry_sq + 1e-12)).log10())
        } else {
            None
        };

        // Controller smoothness (normalized velocity & acceleration over closed-loop actions)
        let (action_velocity_rms, action_accel_rms, r_smooth) = if self.actions.len() >= 3 {
            let inv_sqrt_d = 1.0 / (ACTION_DIM as f64).sqrt();
            let mut v_sq = 0.0_f64;
            for t in 1..self.actions.len() {
                let mut s = 0.0_f64;
                for k in 0..ACTION_DIM {
                    let d = f64::from(self.actions[t][k]) - f64::from(self.actions[t - 1][k]);
                    s += d * d;
                }
                let vt = s.sqrt() * inv_sqrt_d;
                v_sq += vt * vt;
            }
            let v_rms = (v_sq / (self.actions.len() - 1) as f64).sqrt();

            let mut j_sq = 0.0_f64;
            for t in 2..self.actions.len() {
                let mut s = 0.0_f64;
                for k in 0..ACTION_DIM {
                    let a2 = f64::from(self.actions[t][k])
                        - 2.0 * f64::from(self.actions[t - 1][k])
                        + f64::from(self.actions[t - 2][k]);
                    s += a2 * a2;
                }
                let jt = s.sqrt() * inv_sqrt_d;
                j_sq += jt * jt;
            }
            let j_rms = (j_sq / (self.actions.len() - 2) as f64).sqrt();

            // Calibrated against accepted JEPA controller trajectories (v0=0.06, j0=0.08)
            let v0 = 0.06;
            let j0 = 0.08;
            let rc = (-(v_rms / v0).powi(2) - (j_rms / j0).powi(2)).exp();
            (Some(v_rms), Some(j_rms), Some(rc as f32))
        } else {
            (None, None, None)
        };

        // --- Soft-band perceptual rewards (Astra EMBER-07 §2.3) ---
        let r_h_base = 0.40 * soft_band(self.pre_guard_peak, 0.45, 0.88, 0.18)
            + 0.35 * soft_band(crest_factor_db, 7.0, 18.0, 4.0)
            + 0.25 * (-100.0 * guard_hit_fraction).exp();
        let wet_sat_pen = (-8.0 * wet_saturation_fraction).exp();
        let r_headroom = (r_h_base * (0.65 + 0.35 * wet_sat_pen)).clamp(0.0, 1.0) as f32;

        // Require meaningful wet activity so silent wet layers never cheat R_B!
        let r_breathing = if wet_rms < 1e-4 {
            0.0_f32
        } else {
            let d_score = attack_recovery_contrast_db
                .map(|d| soft_band(d, 5.0, 24.0, 6.0))
                .unwrap_or(0.5);
            let cw_score = soft_band(window_dynamic_range_db, 6.0, 26.0, 6.0);
            let fb_score = soft_band(breathing_occupancy, 0.15, 0.65, 0.20);
            (0.45 * d_score + 0.30 * cw_score + 0.25 * fb_score).clamp(0.0, 1.0) as f32
        };

        let r_melody = if wet_rms < 1e-4 {
            0.0_f32
        } else {
            melody_wet_dry_ratio_db
                .map(|m| soft_band(m, -24.0, -6.0, 5.0) as f32)
                .unwrap_or(0.5)
        };

        let neg_pen = (-6.0 * negative_corr_fraction).exp();
        let r_stereo = ((0.60 * soft_band(stereo_correlation, 0.65, 0.94, 0.15)
            + 0.40 * soft_band(side_mid_db, -18.0, -5.0, 5.0))
            * neg_pen)
            .clamp(0.0, 1.0) as f32;

        let aggregate = if let Some(rc) = r_smooth {
            0.20 * r_headroom + 0.25 * r_breathing + 0.25 * r_melody + 0.15 * r_stereo + 0.15 * rc
        } else {
            // Re-normalize cleanly over the 4 audio perceptual terms during open-loop scouting
            (0.20 * r_headroom + 0.25 * r_breathing + 0.25 * r_melody + 0.15 * r_stereo) / 0.85
        };

        let metrics = PerceptualMetrics {
            headroom,
            mix_rms,
            dry_rms,
            wet_rms,
            crest_factor_db,
            attack_recovery_contrast_db,
            window_dynamic_range_db,
            breathing_occupancy,
            melody_wet_dry_ratio_db,
            stereo_correlation,
            side_mid_db,
            negative_corr_fraction,
            mono_folddown_loss_db,
            action_velocity_rms,
            action_accel_rms,
            windows_evaluated: win_wet_db.len(),
        };
        let rewards = PerceptualRewards {
            headroom: r_headroom,
            breathing: r_breathing,
            melody_preservation: r_melody,
            stereo: r_stereo,
            smoothness: r_smooth,
            aggregate,
        };
        (metrics, rewards)
    }
}
