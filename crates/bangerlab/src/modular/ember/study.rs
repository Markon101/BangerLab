//! EMBER-05: Five-Condition Controlled Musical Study (+ Diagnostic 4b & Random Control 5b),
//! Resonant Memory Reactivation Probe, Predictor Benchmark Suite & Replay Verification.
//!
//! Holds the dry musical excitation bus (`voice.concert_grand` strikes leaving resonant
//! memory reactivated by later identical `voice.orbit` phrases) and fixed studio room FX
//! (`TrackHpf -> HallReverb -> MasterGlue`) strictly identical across all conditions:
//!   1.  `1_independent`      — Independent uncoupled 64 partials (`kappa = 0`), no feedback, no predictor
//!   2.  `2_coupled_l0`       — Static coupled `L_0`, no reservoir feedback, no predictor
//!   3.  `3_thermodynamic_l0` — Static coupled `L_0` + thermodynamic reservoir feedback
//!   4.  `4_jepa_mpc_l0`      — Static coupled `L_0` + reservoir feedback + frozen Tiny JEPA MPC
//!   4b. `4b_direct_mlp_l0`   — Diagnostic control: `L_0` + reservoir feedback + frozen Direct MLP MPC
//!   5.  `5_evolved_lstar`    — Evolved topology `L*` + reservoir feedback + frozen Tiny JEPA MPC
//!   5b. `5b_random_lrand`    — Matched-budget random-topology control `L_rand` + feedback + Tiny JEPA MPC

use super::{
    controller::{build_observation, EmberMpcController, MappedControls},
    evolution::{run_matched_topology_search, EvolutionConfig, RewardProfile, SearchComparisonReport},
    network::{NetworkDiagnostics, PartialNetwork},
    perception::{PerceptualAccumulator, PerceptualMetrics, PerceptualRewards, MASTER_GUARD_LIMIT},
    predictor::{
        compute_jepa_diagnostics, evaluate_predictor_horizons, AdamWConfig, DirectMlpPredictor,
        DynamicsPredictor, FrozenFeaturesPredictor, JepaCollapseDiagnostics, LinearArxPredictor,
        MultiHorizonCurriculum, ObsNormalizer, PersistencePredictor, PredictorEvalReport,
        TinyJepaPredictor, Trajectory, JEPA_TRAINABLE_PARAMS,
    },
    reservoir::{EnergyLedger, EnergyReservoirBank},
    AbsoluteFrameClock, EmberGenome, ACTION_DIM, DEFAULT_CONTROL_HZ, NUM_RESERVOIRS,
};
use crate::{
    analysis::{self, AudioStats},
    dsp::{HallReverb, Instrument, Kind, MasterGlue, PianoBoard, TrackHpf, Voice},
    modular::contract::{f32_bits, f64_bits, RUNTIME_VERSION},
    require,
    rng::Rng,
    save_json, Result, SCHEMA,
};
use hound::{SampleFormat, WavSpec, WavWriter};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Single scheduled voice note on the shared deterministic excitation bus.
#[derive(Clone, Copy, Debug)]
struct BusNote {
    start_sec: f64,
    dur_sec: f64,
    hz: f32,
    vel: f32,
    tone: f32,
    motion: f32,
    pan: f32,
    kind: Kind,
}

/// Shared deterministic excitation bus rendered ONCE and re-used byte-identically
/// across all seven experimental conditions.
pub struct ExcitationBus {
    pub rate: u32,
    pub frames: usize,
    pub dry_l: Vec<f32>,
    pub dry_r: Vec<f32>,
    pub excite_l: Vec<f32>,
    pub excite_r: Vec<f32>,
    pub digest: String,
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

fn render_notes_to_stereo(rate: u32, frames: usize, notes: &[BusNote], seed: u64) -> (Vec<f32>, Vec<f32>) {
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    let mut piano_board = PianoBoard::new(rate, 0.72);
    let mut piano_bus_l = vec![0.0_f32; frames];
    let mut piano_bus_r = vec![0.0_f32; frames];

    for (idx, n) in notes.iter().enumerate() {
        let start = (n.start_sec * f64::from(rate)).round() as usize;
        if start >= frames {
            continue;
        }
        let gate_frames = (n.dur_sec * f64::from(rate)).round().max(64.0) as usize;
        let mut inst = Instrument::preset(n.kind);
        inst.tone = n.tone;
        inst.motion = n.motion;
        let vel_u8 = (n.vel.clamp(0.05, 1.0) * 127.0).round() as u8;
        let note_seed = seed ^ ((idx as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut voice = Voice::new(inst, rate, n.hz, start, start + gate_frames, vel_u8, note_seed);

        let end = voice.end.min(frames);
        let gl = 0.5 * (1.0 - n.pan.clamp(-1.0, 1.0));
        let gr = 0.5 * (1.0 + n.pan.clamp(-1.0, 1.0));
        let gain = if n.kind == Kind::ConcertGrand {
            [0.65 + 0.35 * gl, 0.65 + 0.35 * gr]
        } else {
            [0.55 + 0.45 * gl, 0.55 + 0.45 * gr]
        };

        let mut pos = start;
        let mut buf = [[0.0_f32; 2]; 256];
        while pos < end {
            let chunk = (end - pos).min(256);
            buf[..chunk].fill([0.0, 0.0]);
            voice.render(pos, &mut buf[..chunk], gain, None);
            for i in 0..chunk {
                if n.kind == Kind::ConcertGrand {
                    piano_bus_l[pos + i] += buf[i][0];
                    piano_bus_r[pos + i] += buf[i][1];
                } else {
                    out_l[pos + i] += buf[i][0];
                    out_r[pos + i] += buf[i][1];
                }
            }
            pos += chunk;
        }
    }

    // Shared Concert Grand modal soundboard across all piano strikes
    for i in 0..frames {
        let mut s = [piano_bus_l[i], piano_bus_r[i]];
        piano_board.process(&mut s);
        out_l[i] += s[0];
        out_r[i] += s[1];
    }
    (out_l, out_r)
}

impl ExcitationBus {
    /// Build the 16-second shared musical excitation bus:
    /// - 0.0..2.0s: Deep A-minor Concert Grand memory strikes (decays out by ~3.2s)
    /// - 3.5..6.8s: Orbit Phrase #1 reactivating the A-minor resonant/thermal memory
    /// - 8.0..10.0s: Bright Fmaj7/E-Phrygian Concert Grand memory strikes (decays out by ~11.2s)
    /// - 11.5..14.8s: Identical Orbit Phrase #2 reactivating the contrasting memory!
    pub fn build_study_bus(rate: u32, seconds: f64, seed: u64) -> Self {
        let frames = (seconds * f64::from(rate)).round() as usize;
        let mut notes = Vec::new();

        // Section 1: Deep A-minor Concert Grand memory strikes
        let piano_sec1: &[(f64, f64, f32, f32, f32)] = &[
            (0.05, 1.45, 55.00, 0.86, -0.25),   // A1
            (0.08, 1.35, 110.00, 0.84, -0.10),  // A2
            (0.55, 1.20, 130.81, 0.78, 0.12),   // C3
            (0.95, 1.10, 164.81, 0.80, 0.22),   // E3
        ];
        for &(st, dur, hz, vel, pan) in piano_sec1 {
            notes.push(BusNote {
                start_sec: st,
                dur_sec: dur,
                hz,
                vel,
                tone: 0.48,
                motion: 0.42,
                pan,
                kind: Kind::ConcertGrand,
            });
        }

        // Identical 8-note Orbit probe phrase (used in BOTH Section 1 and Section 2)
        let orbit_phrase: &[(f64, f64, f32, f32, f32)] = &[
            (0.00, 0.36, 220.00, 0.80, -0.22), // A3
            (0.42, 0.34, 261.63, 0.76, 0.18),  // C4
            (0.84, 0.38, 329.63, 0.84, -0.16), // E4
            (1.26, 0.42, 392.00, 0.82, 0.26),  // G4
            (1.72, 0.34, 329.63, 0.78, -0.12), // E4
            (2.12, 0.34, 293.66, 0.76, 0.16),  // D4
            (2.54, 0.36, 261.63, 0.78, -0.20), // C4
            (2.96, 0.48, 220.00, 0.82, 0.08),  // A3
        ];
        for &(offset, dur, hz, vel, pan) in orbit_phrase {
            notes.push(BusNote {
                start_sec: 3.50 + offset,
                dur_sec: dur,
                hz,
                vel,
                tone: 0.56,
                motion: 0.58,
                pan,
                kind: Kind::Orbit,
            });
        }

        // Section 2 (if >= 10s): Contrasting upper-register bright Fmaj7/E9 Concert Grand strikes
        if seconds >= 10.0 {
            let piano_sec2: &[(f64, f64, f32, f32, f32)] = &[
                (8.05, 1.35, 87.31, 0.84, -0.28),   // F2
                (8.08, 1.30, 164.81, 0.82, 0.05),   // E3
                (8.52, 1.15, 246.94, 0.80, 0.24),   // B3
                (8.92, 1.05, 329.63, 0.82, -0.18),  // E4
                (9.28, 0.95, 392.00, 0.78, 0.30),   // G4
            ];
            for &(st, dur, hz, vel, pan) in piano_sec2 {
                notes.push(BusNote {
                    start_sec: st,
                    dur_sec: dur,
                    hz,
                    vel,
                    tone: 0.72,
                    motion: 0.62,
                    pan,
                    kind: Kind::ConcertGrand,
                });
            }
            for &(offset, dur, hz, vel, pan) in orbit_phrase {
                notes.push(BusNote {
                    start_sec: 11.50 + offset,
                    dur_sec: dur,
                    hz,
                    vel,
                    tone: 0.56,
                    motion: 0.58,
                    pan,
                    kind: Kind::Orbit,
                });
            }
        }

        let (raw_l, raw_r) = render_notes_to_stereo(rate, frames, &notes, seed ^ 0x4255_5301);
        let mut dry_l = vec![0.0_f32; frames];
        let mut dry_r = vec![0.0_f32; frames];
        let mut excite_l = vec![0.0_f32; frames];
        let mut excite_r = vec![0.0_f32; frames];
        for i in 0..frames {
            dry_l[i] = raw_l[i] * 0.44;
            dry_r[i] = raw_r[i] * 0.44;
            excite_l[i] = raw_l[i] * 0.82;
            excite_r[i] = raw_r[i] * 0.82;
        }
        let digest = fnv_f32_pair(&excite_l, &excite_r);
        Self {
            rate,
            frames,
            dry_l,
            dry_r,
            excite_l,
            excite_r,
            digest,
        }
    }
}

/// Complete stateful Ember rendering engine supporting exact step-by-step execution
/// and bit-exact mid-run checkpointing/restoration (including reservoirs, 64-partial
/// network, absolute-frame clock, MPC controller, and fixed room FX).
pub struct EmberEngine {
    pub genome: EmberGenome,
    pub feedback_enabled: bool,
    pub predictive_enabled: bool,
    pub rate: u32,
    pub clock: AbsoluteFrameClock,
    pub reservoirs: EnergyReservoirBank,
    pub network: PartialNetwork,
    pub controller: EmberMpcController,
    pub current_action: [f32; ACTION_DIM],
    pub mapped: MappedControls,
    // Causal interval accumulators & 1-pole band splitters
    lp_low: f64,
    lp_mid: f64,
    acc_low: f64,
    acc_mid: f64,
    acc_high: f64,
    acc_side: f64,
    acc_dry_l: f64,
    acc_dry_r: f64,
    acc_wet_l: f64,
    acc_wet_r: f64,
    acc_count: u64,
    // Fixed shared studio FX chain (identical across all conditions)
    hpf: TrackHpf,
    hall: HallReverb,
    glue: MasterGlue,
}

impl EmberEngine {
    pub fn new(
        genome: EmberGenome,
        rate: u32,
        feedback_enabled: bool,
        predictive_enabled: bool,
    ) -> Result<Self> {
        let canonical = genome.canonicalized()?;
        let clock = AbsoluteFrameClock::from_control_hz(rate, DEFAULT_CONTROL_HZ)?;
        let reservoirs = EnergyReservoirBank::from_genome(&canonical, [0.0; NUM_RESERVOIRS])?;
        let network = PartialNetwork::from_genome(rate, 110.0, &canonical)?;
        let controller = EmberMpcController::default_100hz(rate)?;
        let current_action = [0.0; ACTION_DIM];
        let mapped = MappedControls::from_action_and_reservoir(
            &current_action,
            &reservoirs,
            feedback_enabled,
            canonical.feedback_gain,
            canonical.bridge_bias,
        );
        let hpf = TrackHpf::new(36.0, rate);
        let hall = HallReverb::with_shape(rate, Some(2.6), Some(5600.0), Some(140.0));
        let glue = MasterGlue::new(rate);

        Ok(Self {
            genome: canonical,
            feedback_enabled,
            predictive_enabled,
            rate,
            clock,
            reservoirs,
            network,
            controller,
            current_action,
            mapped,
            lp_low: 0.0,
            lp_mid: 0.0,
            acc_low: 0.0,
            acc_mid: 0.0,
            acc_high: 0.0,
            acc_side: 0.0,
            acc_dry_l: 0.0,
            acc_dry_r: 0.0,
            acc_wet_l: 0.0,
            acc_wet_r: 0.0,
            acc_count: 0,
            hpf,
            hall,
            glue,
        })
    }

    /// Render frames `[start..end)` from the shared excitation bus, optionally recording
    /// a `Trajectory`, streaming `PerceptualAccumulator` telemetry, and driving MPC.
    #[allow(clippy::too_many_arguments)]
    pub fn render_slice(
        &mut self,
        dry_l: &[f32],
        dry_r: &[f32],
        excite_l: &[f32],
        excite_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        predictor: Option<&dyn DynamicsPredictor>,
        norm: Option<&ObsNormalizer>,
        external_actions: Option<&mut dyn FnMut(u64) -> [f32; ACTION_DIM]>,
        record_traj: Option<&mut Trajectory>,
    ) -> Result<()> {
        self.render_slice_instrumented(
            dry_l,
            dry_r,
            excite_l,
            excite_r,
            out_l,
            out_r,
            predictor,
            norm,
            external_actions,
            record_traj,
            None,
            None,
        )
    }

    /// Full instrumented render pass recording optional trajectory, perceptual accumulator,
    /// and 100 Hz per-unit energy traces (used by `EMBER-07` and Phase 3 `ECO-01` plasticity).
    #[allow(clippy::too_many_arguments)]
    pub fn render_slice_instrumented(
        &mut self,
        dry_l: &[f32],
        dry_r: &[f32],
        excite_l: &[f32],
        excite_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        predictor: Option<&dyn DynamicsPredictor>,
        norm: Option<&ObsNormalizer>,
        external_actions: Option<&mut dyn FnMut(u64) -> [f32; ACTION_DIM]>,
        mut record_traj: Option<&mut Trajectory>,
        mut perceptual: Option<&mut PerceptualAccumulator>,
        mut on_tick_energy: Option<&mut dyn FnMut(&[f64; NUM_RESERVOIRS], &[f64; 64])>,
    ) -> Result<()> {
        let len = dry_l.len();
        let sr = f64::from(self.rate);
        let alpha_low = 1.0 - (-2.0 * std::f64::consts::PI * 260.0 / sr).exp();
        let alpha_mid = 1.0 - (-2.0 * std::f64::consts::PI * 1400.0 / sr).exp();
        let mut ext_fn = external_actions;

        for i in 0..len {
            let dl = f64::from(dry_l[i]);
            let dr = f64::from(dry_r[i]);
            let xl = f64::from(excite_l[i]);
            let xr = f64::from(excite_r[i]);

            let mono = 0.5 * (xl + xr);
            let side = 0.5 * (xl - xr);
            self.lp_low += alpha_low * (mono - self.lp_low);
            self.lp_mid += alpha_mid * (mono - self.lp_mid);
            let low = self.lp_low;
            let mid = self.lp_mid - self.lp_low;
            let high = mono - self.lp_mid;

            self.acc_low += low * low;
            self.acc_mid += mid * mid;
            self.acc_high += high * high;
            self.acc_side += side * side;
            self.acc_dry_l += dl * dl;
            self.acc_dry_r += dr * dr;
            self.acc_count += 1;

            let track_e = (self.clock.frame % self.clock.interval_frames) == 0;
            let (wl_raw, wr_raw) = self.network.step_audio_sample(
                xl,
                xr,
                self.mapped.network_drive,
                self.mapped.network_spread,
                self.mapped.network_brightness,
                Some(&self.mapped.band_weights),
                track_e,
            )?;
            let pre_tanh_l = wl_raw * self.mapped.wet_gain;
            let pre_tanh_r = wr_raw * self.mapped.wet_gain;
            let wl = pre_tanh_l.tanh();
            let wr = pre_tanh_r.tanh();
            self.acc_wet_l += wl * wl;
            self.acc_wet_r += wr * wr;

            // Fixed shared mix + studio FX (identical across every condition)
            let mut s = [(dl + 0.70 * wl) as f32, (dr + 0.70 * wr) as f32];
            self.hpf.process(&mut s);
            let hall_in = [[s[0] * 0.24, s[1] * 0.24]];
            let mut hall_out = [[0.0_f32; 2]];
            self.hall.process(&hall_in, &mut hall_out);
            s[0] += hall_out[0][0];
            s[1] += hall_out[0][1];
            let glued = self.glue.process(s);
            let pre_g_l = f64::from(glued[0]);
            let pre_g_r = f64::from(glued[1]);
            let mix_l = glued[0].clamp(-(MASTER_GUARD_LIMIT as f32), MASTER_GUARD_LIMIT as f32);
            let mix_r = glued[1].clamp(-(MASTER_GUARD_LIMIT as f32), MASTER_GUARD_LIMIT as f32);
            require(mix_l.is_finite() && mix_r.is_finite(), "non-finite Ember master audio")?;
            out_l[i] = mix_l;
            out_r[i] = mix_r;

            if let Some(ref mut pa) = perceptual {
                pa.push_sample(
                    dl,
                    dr,
                    pre_tanh_l,
                    pre_tanh_r,
                    wl,
                    wr,
                    pre_g_l,
                    pre_g_r,
                    f64::from(mix_l),
                    f64::from(mix_r),
                );
            }

            if self.clock.advance_frame() {
                let inv = 1.0 / (self.acc_count.max(1) as f64);
                let e_low = self.acc_low * inv;
                let e_mid = self.acc_mid * inv;
                let e_high = self.acc_high * inv;
                let e_side = self.acc_side * inv;
                let audio_stats = [
                    e_low as f32,
                    e_mid as f32,
                    e_high as f32,
                    e_side as f32,
                    (self.acc_dry_l * inv).sqrt() as f32,
                    (self.acc_dry_r * inv).sqrt() as f32,
                    (self.acc_wet_l * inv).sqrt() as f32,
                    (self.acc_wet_r * inv).sqrt() as f32,
                ];
                self.acc_low = 0.0;
                self.acc_mid = 0.0;
                self.acc_high = 0.0;
                self.acc_side = 0.0;
                self.acc_dry_l = 0.0;
                self.acc_dry_r = 0.0;
                self.acc_wet_l = 0.0;
                self.acc_wet_r = 0.0;
                self.acc_count = 0;

                // Causal reservoir update driven by previous interval excitation
                let gain = f64::from(self.genome.injection_gain) * 65.0;
                let mut power = [0.0_f64; NUM_RESERVOIRS];
                for r_idx in 0..4 {
                    let w = 0.75 + 0.15 * (r_idx as f64);
                    power[r_idx] = (gain * e_low * w * self.mapped.reservoir_region_bias[0]).min(12.0);
                    power[4 + r_idx] = (gain * e_mid * w * self.mapped.reservoir_region_bias[1]).min(12.0);
                    power[8 + r_idx] = (gain * e_high * w * self.mapped.reservoir_region_bias[2]).min(12.0);
                    power[12 + r_idx] =
                        (gain * (0.5 * e_mid + 1.5 * e_side) * w * self.mapped.reservoir_region_bias[3])
                            .min(12.0);
                }
                let dt = self.clock.dt_seconds();
                self.reservoirs.step(
                    dt,
                    &power,
                    self.mapped.reservoir_damping_scale,
                    self.mapped.reservoir_rate_scale,
                )?;

                if let Some(ref mut cb) = on_tick_energy {
                    let local_p = self.network.active.local_partial_energies_64();
                    cb(&self.reservoirs.energy, &local_p);
                }

                let obs = build_observation(
                    &self.reservoirs,
                    &self.network,
                    &audio_stats,
                    &self.current_action,
                );
                if let Some(ref mut tr) = record_traj {
                    tr.obs.push(obs);
                }

                // Select next action causally for interval t+1
                if let Some(ref mut f) = ext_fn {
                    self.current_action = f(self.clock.ticks);
                } else if self.predictive_enabled {
                    if let (Some(pred), Some(nrm)) = (predictor, norm) {
                        if self.clock.ticks % self.controller.cfg.plan_stride_ticks == 0 {
                            let t_sec = self.clock.frame as f64 / sr;
                            self.current_action =
                                self.controller.select_action(&obs, t_sec, pred, nrm);
                            if let Some(ref mut pa) = perceptual {
                                pa.push_action(&self.current_action);
                            }
                        }
                    }
                }
                if let Some(ref mut tr) = record_traj {
                    tr.actions.push(self.current_action);
                }

                self.mapped = MappedControls::from_action_and_reservoir(
                    &self.current_action,
                    &self.reservoirs,
                    self.feedback_enabled,
                    self.genome.feedback_gain,
                    self.genome.bridge_bias,
                );
            }
        }
        Ok(())
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "genome": self.genome,
            "feedback_enabled": self.feedback_enabled,
            "predictive_enabled": self.predictive_enabled,
            "rate": self.rate,
            "clock": self.clock.snapshot(),
            "reservoirs": self.reservoirs.snapshot(),
            "network": self.network.snapshot(),
            "controller": self.controller.snapshot(),
            "current_action_bits": self.current_action.iter().map(|&x| f32_bits(x)).collect::<Vec<_>>(),
            "lp_low_bits": f64_bits(self.lp_low),
            "lp_mid_bits": f64_bits(self.lp_mid),
            "acc_low_bits": f64_bits(self.acc_low),
            "acc_mid_bits": f64_bits(self.acc_mid),
            "acc_high_bits": f64_bits(self.acc_high),
            "acc_side_bits": f64_bits(self.acc_side),
            "acc_dry_l_bits": f64_bits(self.acc_dry_l),
            "acc_dry_r_bits": f64_bits(self.acc_dry_r),
            "acc_wet_l_bits": f64_bits(self.acc_wet_l),
            "acc_wet_r_bits": f64_bits(self.acc_wet_r),
            "acc_count": self.acc_count,
            "hpf": self.hpf.snapshot_json(),
            "hall": self.hall.snapshot_json(),
            "glue": self.glue.snapshot_json(),
        })
    }

    pub fn restore(v: &Value) -> Result<Self> {
        let genome: EmberGenome =
            serde_json::from_value(v.get("genome").cloned().ok_or("missing engine.genome")?)?;
        let feedback_enabled = v
            .get("feedback_enabled")
            .and_then(|x| x.as_bool())
            .ok_or("missing feedback_enabled")?;
        let predictive_enabled = v
            .get("predictive_enabled")
            .and_then(|x| x.as_bool())
            .ok_or("missing predictive_enabled")?;
        let rate = v
            .get("rate")
            .and_then(|x| x.as_u64())
            .and_then(|x| u32::try_from(x).ok())
            .ok_or("missing engine.rate")?;

        let mut eng = Self::new(genome, rate, feedback_enabled, predictive_enabled)?;
        eng.clock = AbsoluteFrameClock::restore(v.get("clock").ok_or("missing engine.clock")?)?;
        eng.reservoirs
            .restore(v.get("reservoirs").ok_or("missing engine.reservoirs")?)?;
        eng.network
            .restore(v.get("network").ok_or("missing engine.network")?)?;
        eng.controller
            .restore(v.get("controller").ok_or("missing engine.controller")?)?;
        let act_bits = v
            .get("current_action_bits")
            .and_then(|x| x.as_array())
            .ok_or("missing current_action_bits")?;
        require(act_bits.len() == ACTION_DIM, "invalid action bits length")?;
        for (i, item) in act_bits.iter().enumerate() {
            let raw = item.as_u64().ok_or("invalid action bit")?;
            eng.current_action[i] =
                f32::from_bits(u32::try_from(raw).map_err(|_| "invalid action f32 bits")?);
        }
        eng.mapped = MappedControls::from_action_and_reservoir(
            &eng.current_action,
            &eng.reservoirs,
            eng.feedback_enabled,
            eng.genome.feedback_gain,
            eng.genome.bridge_bias,
        );
        let f64f = |k: &str| -> Result<f64> {
            let bits = v.get(k).and_then(|x| x.as_u64()).ok_or_else(|| format!("missing {k}"))?;
            Ok(f64::from_bits(bits))
        };
        eng.lp_low = f64f("lp_low_bits")?;
        eng.lp_mid = f64f("lp_mid_bits")?;
        eng.acc_low = f64f("acc_low_bits")?;
        eng.acc_mid = f64f("acc_mid_bits")?;
        eng.acc_high = f64f("acc_high_bits")?;
        eng.acc_side = f64f("acc_side_bits")?;
        eng.acc_dry_l = f64f("acc_dry_l_bits")?;
        eng.acc_dry_r = f64f("acc_dry_r_bits")?;
        eng.acc_wet_l = f64f("acc_wet_l_bits")?;
        eng.acc_wet_r = f64f("acc_wet_r_bits")?;
        eng.acc_count = v
            .get("acc_count")
            .and_then(|x| x.as_u64())
            .ok_or("missing acc_count")?;
        eng.hpf
            .restore_json(v.get("hpf").ok_or("missing engine.hpf")?)?;
        eng.hall
            .restore_json(v.get("hall").ok_or("missing engine.hall")?)?;
        eng.glue
            .restore_json(v.get("glue").ok_or("missing engine.glue")?)?;
        Ok(eng)
    }

    pub fn state_digest(&self) -> String {
        let bytes = serde_json::to_vec(&self.snapshot()).unwrap_or_default();
        let mut h: u64 = 0xcbf29ce484222325;
        for b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x100000001b3);
        }
        format!("{h:016x}")
    }
}

fn write_stereo_wav_atomic(path: &Path, rate: u32, left: &[f32], right: &[f32]) -> Result<()> {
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

/// Metrics proving Astra's Resonant Memory Reactivation experiment:
/// the exact same Orbit note sounds measurably different depending on an earlier
/// piano strike even after direct piano audio has decayed away.
///
/// Uses exact superposition subtraction `R = Y(piano + orbit) - Y(piano) - Y(orbit)`
/// during the Orbit window `[3.2s..4.4s]` so linear reverb/resonator ring-down tails
/// are cancelled out completely, isolating genuine nonlinear memory reactivation!
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MemoryReactivationProbe {
    pub probe_seconds: f64,
    pub orbit_window_start_sec: f64,
    pub orbit_window_end_sec: f64,
    pub direct_piano_residual_rms_before_orbit: f64,
    pub independent_orbit_l2_diff: f64,
    pub independent_nonlinear_reactivation_rms: f64,
    pub independent_centroid_shift_hz: f64,
    pub coupled_thermodynamic_orbit_l2_diff: f64,
    pub coupled_thermodynamic_nonlinear_reactivation_rms: f64,
    pub coupled_thermodynamic_centroid_shift_hz: f64,
    pub nonlinear_reactivation_ratio: f64,
}

pub fn run_memory_reactivation_probe(
    rate: u32,
    seed: u64,
    coupled_genome: &EmberGenome,
) -> Result<MemoryReactivationProbe> {
    let seconds = 4.6;
    let frames = (seconds * f64::from(rate)).round() as usize;
    let orbit_start = (3.20 * f64::from(rate)).round() as usize;
    let orbit_end = (4.40 * f64::from(rate)).round() as usize;

    let piano_notes = vec![
        BusNote { start_sec: 0.05, dur_sec: 1.25, hz: 55.0, vel: 0.90, tone: 0.48, motion: 0.40, pan: -0.2, kind: Kind::ConcertGrand },
        BusNote { start_sec: 0.08, dur_sec: 1.20, hz: 110.0, vel: 0.88, tone: 0.50, motion: 0.42, pan: 0.15, kind: Kind::ConcertGrand },
        BusNote { start_sec: 0.12, dur_sec: 1.15, hz: 164.81, vel: 0.84, tone: 0.52, motion: 0.45, pan: 0.25, kind: Kind::ConcertGrand },
    ];
    let orbit_note = BusNote {
        start_sec: 3.20,
        dur_sec: 0.45,
        hz: 220.0,
        vel: 0.82,
        tone: 0.56,
        motion: 0.58,
        pan: 0.0,
        kind: Kind::Orbit,
    };

    // Render piano_only and orbit_only separately so exact linearity holds in the dry bus!
    let (raw_pl, raw_pr) = render_notes_to_stereo(rate, frames, &piano_notes, seed ^ 0x9991);
    let (raw_ol, raw_or) = render_notes_to_stereo(rate, frames, &[orbit_note], seed ^ 0x9992);
    let raw_bl: Vec<f32> = raw_pl.iter().zip(raw_ol.iter()).map(|(a, b)| a + b).collect();
    let raw_br: Vec<f32> = raw_pr.iter().zip(raw_or.iter()).map(|(a, b)| a + b).collect();

    let pre_s = (2.95 * f64::from(rate)).round() as usize;
    let pre_e = (3.18 * f64::from(rate)).round() as usize;
    let mut pre_sq = 0.0_f64;
    for i in pre_s..pre_e {
        let dl = f64::from(raw_pl[i]) * 0.44;
        let dr = f64::from(raw_pr[i]) * 0.44;
        pre_sq += 0.5 * (dl * dl + dr * dr);
    }
    let direct_residual_rms = (pre_sq / (pre_e - pre_s).max(1) as f64).sqrt();

    let render_one = |genome: &EmberGenome, feedback: bool, rl: &[f32], rr: &[f32]| -> Result<(Vec<f32>, Vec<f32>)> {
        let mut eng = EmberEngine::new(genome.clone(), rate, feedback, false)?;
        let dry_l: Vec<f32> = rl.iter().map(|&x| x * 0.44).collect();
        let dry_r: Vec<f32> = rr.iter().map(|&x| x * 0.44).collect();
        let ex_l: Vec<f32> = rl.iter().map(|&x| x * 0.82).collect();
        let ex_r: Vec<f32> = rr.iter().map(|&x| x * 0.82).collect();
        let mut out_l = vec![0.0_f32; frames];
        let mut out_r = vec![0.0_f32; frames];
        eng.render_slice(&dry_l, &dry_r, &ex_l, &ex_r, &mut out_l, &mut out_r, None, None, None, None)?;
        Ok((out_l, out_r))
    };

    let eval_triple = |genome: &EmberGenome, feedback: bool| -> Result<(f64, f64, f64)> {
        let (both_l, both_r) = render_one(genome, feedback, &raw_bl, &raw_br)?;
        let (piano_l, piano_r) = render_one(genome, feedback, &raw_pl, &raw_pr)?;
        let (orbit_l, orbit_r) = render_one(genome, feedback, &raw_ol, &raw_or)?;

        let mut diff_sq = 0.0_f64;
        let mut nl_sq = 0.0_f64;
        for i in orbit_start..orbit_end {
            let dl = f64::from(both_l[i] - orbit_l[i]);
            let dr = f64::from(both_r[i] - orbit_r[i]);
            diff_sq += 0.5 * (dl * dl + dr * dr);

            // Exact superposition residual: isolates how the earlier piano altered the Orbit note itself
            let nll = f64::from(both_l[i] - piano_l[i] - orbit_l[i]);
            let nlr = f64::from(both_r[i] - piano_r[i] - orbit_r[i]);
            nl_sq += 0.5 * (nll * nll + nlr * nlr);
        }
        let n = (orbit_end - orbit_start).max(1) as f64;
        let rms_diff = (diff_sq / n).sqrt();
        let nl_rms = (nl_sq / n).sqrt();

        // Spectral centroid shift of the reactivated Orbit note (both - piano) vs standalone orbit
        let centroid_proxy = |l: &[f32], r: &[f32]| -> f64 {
            let mut e_sig = 0.0_f64;
            let mut e_diff = 0.0_f64;
            for i in (orbit_start + 1)..orbit_end {
                let m = 0.5 * f64::from(l[i] + r[i]);
                let pm = 0.5 * f64::from(l[i - 1] + r[i - 1]);
                let dm = m - pm;
                e_sig += m * m;
                e_diff += dm * dm;
            }
            if e_sig > 1e-12 {
                (e_diff / e_sig).sqrt() * f64::from(rate) / (2.0 * std::f64::consts::PI)
            } else {
                0.0
            }
        };
        let react_l: Vec<f32> = both_l.iter().zip(piano_l.iter()).map(|(a, b)| a - b).collect();
        let react_r: Vec<f32> = both_r.iter().zip(piano_r.iter()).map(|(a, b)| a - b).collect();
        let shift = (centroid_proxy(&react_l, &react_r) - centroid_proxy(&orbit_l, &orbit_r)).abs();
        Ok((rms_diff, nl_rms, shift))
    };

    let (ind_diff, ind_nl, ind_shift) = eval_triple(&EmberGenome::independent_control(), false)?;
    let (ct_diff, ct_nl, ct_shift) = eval_triple(coupled_genome, true)?;

    Ok(MemoryReactivationProbe {
        probe_seconds: seconds,
        orbit_window_start_sec: 3.20,
        orbit_window_end_sec: 4.40,
        direct_piano_residual_rms_before_orbit: direct_residual_rms,
        independent_orbit_l2_diff: ind_diff,
        independent_nonlinear_reactivation_rms: ind_nl,
        independent_centroid_shift_hz: ind_shift,
        coupled_thermodynamic_orbit_l2_diff: ct_diff,
        coupled_thermodynamic_nonlinear_reactivation_rms: ct_nl,
        coupled_thermodynamic_centroid_shift_hz: ct_shift,
        nonlinear_reactivation_ratio: if ind_nl > 1e-12 {
            ct_nl / ind_nl
        } else {
            0.0
        },
    })
}

/// Quantitative report recorded for each of the 7 experimental conditions.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConditionReport {
    pub id: String,
    pub label: String,
    pub wav_path: String,
    pub genome_id: String,
    pub genome_digest: String,
    pub feedback_enabled: bool,
    pub predictive_enabled: bool,
    pub predictor_name: String,
    pub audio_digest: String,
    pub final_state_digest: String,
    pub audio: AudioStats,
    pub side_mid_ratio: f64,
    pub energy_ledger: EnergyLedger,
    pub network: NetworkDiagnostics,
    pub perceptual_metrics: PerceptualMetrics,
    pub perceptual_rewards: PerceptualRewards,
    pub mpc_plans_executed: u64,
    pub mpc_mean_action_delta: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReplayVerification {
    pub condition_id: String,
    pub split_frame: usize,
    pub total_frames: usize,
    pub sample_mismatches: usize,
    pub uninterrupted_digest: String,
    pub resumed_digest: String,
    pub bit_identical: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HardAcceptanceGates {
    pub all_samples_finite: bool,
    pub no_negative_reservoir_energy: bool,
    pub no_unaccounted_energy_injection: bool,
    pub no_clipping_in_masters: bool,
    pub exact_shared_excitation_identity: bool,
    pub bit_identical_pause_resume: bool,
    pub identical_search_budgets: bool,
    pub cholesky_all_valid: bool,
    pub all_passed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmberStudyReport {
    pub schema: u32,
    pub runtime_version: u32,
    pub seed: u64,
    pub sample_rate: u32,
    pub control_hz: u32,
    pub duration_seconds: f64,
    pub total_frames: usize,
    pub shared_excitation_digest: String,
    pub jepa_trainable_params: usize,
    pub predictor_horizon: usize,
    pub reward_profile: RewardProfile,
    pub jepa_updates: u64,
    pub jepa_collapse_diagnostics_in_dist: JepaCollapseDiagnostics,
    pub jepa_collapse_diagnostics_unseen_topology: JepaCollapseDiagnostics,
    pub predictor_benchmark_in_dist: Vec<PredictorEvalReport>,
    pub predictor_benchmark_free_decay: Vec<PredictorEvalReport>,
    pub predictor_benchmark_unseen_topology: Vec<PredictorEvalReport>,
    pub evolution_comparison: SearchComparisonReport,
    pub memory_reactivation_probe: MemoryReactivationProbe,
    pub replay_verification: ReplayVerification,
    pub conditions: Vec<ConditionReport>,
    pub hard_gates: HardAcceptanceGates,
    pub listening_review_status: String,
}

/// Collect a 48 kHz (or study-rate) trajectory on `genome` under deterministic exploratory actions.
fn collect_study_trajectory(
    genome: &EmberGenome,
    bus: &ExcitationBus,
    frames: usize,
    action_seed: u64,
) -> Result<Trajectory> {
    let mut eng = EmberEngine::new(genome.clone(), bus.rate, true, false)?;
    let mut rng = Rng::new(action_seed);
    let mut cur = [0.0_f32; ACTION_DIM];
    let mut act_fn = |tick: u64| -> [f32; ACTION_DIM] {
        if tick % 8 == 0 {
            for k in 0..ACTION_DIM {
                let tgt = rng.signed() * 0.85;
                cur[k] = (0.45 * cur[k] + 0.55 * tgt).clamp(-1.0, 1.0);
            }
        }
        cur
    };
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    let mut traj = Trajectory {
        obs: Vec::new(),
        actions: Vec::new(),
    };
    eng.render_slice(
        &bus.dry_l[..frames],
        &bus.dry_r[..frames],
        &bus.excite_l[..frames],
        &bus.excite_r[..frames],
        &mut out_l,
        &mut out_r,
        None,
        None,
        Some(&mut act_fn),
        Some(&mut traj),
    )?;
    Ok(traj)
}

fn compute_side_mid_ratio(l: &[f32], r: &[f32]) -> f64 {
    let mut mid_sq = 0.0_f64;
    let mut side_sq = 0.0_f64;
    for (&xl, &xr) in l.iter().zip(r.iter()) {
        let m = 0.5 * f64::from(xl + xr);
        let s = 0.5 * f64::from(xl - xr);
        mid_sq += m * m;
        side_sq += s * s;
    }
    if mid_sq > 1e-15 {
        (side_sq / mid_sq).sqrt()
    } else {
        0.0
    }
}

/// Execute the full EMBER-05/06/07 controlled study using default K=8 multi-horizon JEPA.
pub fn run_ember_study(
    out_dir: &Path,
    rate: u32,
    seconds: f64,
    seed: u64,
    evo_cfg: EvolutionConfig,
) -> Result<EmberStudyReport> {
    run_ember_study_with_horizon(out_dir, rate, seconds, seed, evo_cfg, 8)
}

/// Execute the full EMBER-05/06/07 controlled study with configurable multi-step horizon `K`,
/// comparing all 7 predictor arms (`P0..P6`), pre-guard perceptual telemetry, equal-budget
/// perceptual evolution vs random control, blinded loudness-matched listening copies,
/// resonant memory reactivation probe, and bit-exact pause/resume verification.
pub fn run_ember_study_with_horizon(
    out_dir: &Path,
    rate: u32,
    seconds: f64,
    seed: u64,
    evo_cfg: EvolutionConfig,
    predictor_horizon: usize,
) -> Result<EmberStudyReport> {
    require(seconds >= 2.0 && seconds <= 60.0, "study seconds must be in [2, 60]")?;
    require(
        (1..=16).contains(&predictor_horizon),
        "predictor_horizon must be in 1..=16",
    )?;
    fs::create_dir_all(out_dir)?;

    // 1. Run matched-budget Evolutionary Search vs Random-Topology Control (EMBER-04 / EMBER-07)
    let evolution_comparison = run_matched_topology_search(seed, evo_cfg)?;
    let l0 = EmberGenome::reference_coupled_l0();
    let l_star = evolution_comparison.evolved_winner.genome.clone();
    let l_rand = evolution_comparison.random_winner.genome.clone();

    save_json(
        &out_dir.join("archive_evolution.json"),
        &evolution_comparison.evolutionary_archive,
    )?;
    save_json(
        &out_dir.join("archive_random_control.json"),
        &evolution_comparison.random_control_archive,
    )?;

    // 2. Build shared deterministic musical excitation bus ONCE (used identically across all 7 conditions)
    let bus = ExcitationBus::build_study_bus(rate, seconds, seed);

    // 3. Train & benchmark all 7 predictor arms (P0..P6) cleanly at study sample rate:
    //    - Calibration (separate excitation seeds) -> fits & freezes ObsNormalizer + JEPA detached probe
    //    - Train (3 distinct trajectories on L0 preserved separately — never stitched!)
    //    - Untouched FinalTest:
    //        (a) in_dist L0 musical excitation
    //        (b) free_decay L0 (initial chord strike followed by pure free decay under varying actions!)
    //        (c) unseen_topology L* musical excitation
    let split_secs = seconds.min(4.0);
    let split_frames = (split_secs * f64::from(rate)).round() as usize;
    let cal_bus_1 = ExcitationBus::build_study_bus(rate, split_secs, seed ^ 0xca11_0001);
    let cal_bus_2 = ExcitationBus::build_study_bus(rate, split_secs, seed ^ 0xca11_0002);
    let train_bus_1 = ExcitationBus::build_study_bus(rate, split_secs, seed ^ 0x7a1a_0001);
    let train_bus_2 = ExcitationBus::build_study_bus(rate, split_secs, seed ^ 0x7a1a_0002);
    let train_bus_3 = ExcitationBus::build_study_bus(rate, split_secs, seed ^ 0x7a1a_0003);
    let test_bus = ExcitationBus::build_study_bus(rate, split_secs, seed ^ 0x7e57_0001);

    // Dedicated free-decay bus: chord at 0.05s, then zero external excitation from 1.2s..end!
    let free_decay_bus = {
        let strike_only = vec![
            BusNote { start_sec: 0.05, dur_sec: 0.45, hz: 110.0, vel: 0.88, tone: 0.50, motion: 0.42, pan: -0.15, kind: Kind::ConcertGrand },
            BusNote { start_sec: 0.08, dur_sec: 0.45, hz: 164.81, vel: 0.84, tone: 0.52, motion: 0.45, pan: 0.15, kind: Kind::ConcertGrand },
            BusNote { start_sec: 0.12, dur_sec: 0.40, hz: 220.0, vel: 0.80, tone: 0.55, motion: 0.50, pan: 0.0, kind: Kind::Orbit },
        ];
        let (rl, rr) = render_notes_to_stereo(rate, split_frames, &strike_only, seed ^ 0xf4ee_deca);
        let dry_l: Vec<f32> = rl.iter().map(|&x| x * 0.44).collect();
        let dry_r: Vec<f32> = rr.iter().map(|&x| x * 0.44).collect();
        let excite_l: Vec<f32> = rl.iter().map(|&x| x * 0.82).collect();
        let excite_r: Vec<f32> = rr.iter().map(|&x| x * 0.82).collect();
        let digest = fnv_f32_pair(&excite_l, &excite_r);
        ExcitationBus { rate, frames: split_frames, dry_l, dry_r, excite_l, excite_r, digest }
    };

    let cal_traj_1 = collect_study_trajectory(&l0, &cal_bus_1, split_frames, seed ^ 0xca11_1111)?;
    let cal_traj_2 = collect_study_trajectory(&l0, &cal_bus_2, split_frames, seed ^ 0xca11_2222)?;
    let mut cal_obs = cal_traj_1.obs.clone();
    cal_obs.extend_from_slice(&cal_traj_2.obs);
    let mut norm = ObsNormalizer::new();
    norm.fit_calibration(&cal_obs)?;

    let train_trajs = vec![
        collect_study_trajectory(&l0, &train_bus_1, split_frames, seed ^ 0x7101)?,
        collect_study_trajectory(&l0, &train_bus_2, split_frames, seed ^ 0x7102)?,
        collect_study_trajectory(&l0, &train_bus_3, split_frames, seed ^ 0x7103)?,
    ];
    let mut train_transitions = Vec::new();
    for tr in &train_trajs {
        train_transitions.extend(tr.to_transitions());
    }

    // Final untouched test partitions
    let test_traj_in_dist = collect_study_trajectory(&l0, &test_bus, split_frames, seed ^ 0x9901)?;
    let test_traj_free_decay =
        collect_study_trajectory(&l0, &free_decay_bus, split_frames, seed ^ 0x9903)?;
    let test_traj_unseen =
        collect_study_trajectory(&l_star, &test_bus, split_frames, seed ^ 0x9902)?;

    // Build EXACT SAME contiguous window schedules so P3 vs P5 (1-step) and P4 vs P6 (K-step)
    // consume identical sampled windows, order, and update budgets (Astra EMBER-06 §1.4)!
    let mut rng_sched_1 = Rng::new(seed ^ 0x5c4e_0001);
    let sched_1step =
        MultiHorizonCurriculum::for_max_horizon(1).build_schedule(&train_trajs, &mut rng_sched_1)?;
    let mut rng_sched_k = Rng::new(seed ^ 0x5c4e_0008);
    let sched_kstep = MultiHorizonCurriculum::for_max_horizon(predictor_horizon)
        .build_schedule(&train_trajs, &mut rng_sched_k)?;

    let persistence = PersistencePredictor;
    let mut linear_arx = LinearArxPredictor::new();
    linear_arx.fit(&train_transitions, &norm, 3.0)?;

    let mut frozen_feat = FrozenFeaturesPredictor::new(seed ^ 0x3333);
    frozen_feat.fit(&train_transitions, &norm, 3.0)?;

    // P3: DirectMlp 1-step
    let mut direct_mlp_1 =
        DirectMlpPredictor::new_named("direct_mlp_1step", seed ^ 0x4444, AdamWConfig::default());
    direct_mlp_1.train_on_window_schedule(&train_trajs, &sched_1step, &norm)?;

    // P4: DirectMlp matched multi-step K-step BPTT
    let mut direct_mlp_k = DirectMlpPredictor::new_named(
        "direct_mlp_kstep",
        seed ^ 0x4444,
        AdamWConfig {
            lr: 0.0008,
            ..AdamWConfig::default()
        },
    );
    direct_mlp_k.train_on_window_schedule(&train_trajs, &sched_kstep, &norm)?;

    // P5: TinyJEPA 1-step
    let mut tiny_jepa_1 =
        TinyJepaPredictor::new_named("tiny_jepa_1step", seed ^ 0x5555, AdamWConfig::default());
    tiny_jepa_1.train_on_window_schedule(&train_trajs, &sched_1step, &norm, None)?;
    tiny_jepa_1.fit_detached_readout(&cal_obs, &norm, 2.0)?;

    // P6: TinyJEPA multi-step K-step BPTT + L_growth
    let mut tiny_jepa_k = TinyJepaPredictor::new_named(
        "tiny_jepa_kstep",
        seed ^ 0x5555,
        AdamWConfig {
            lr: 0.0008,
            ..AdamWConfig::default()
        },
    );
    tiny_jepa_k.train_on_window_schedule(&train_trajs, &sched_kstep, &norm, None)?;
    tiny_jepa_k.fit_detached_readout(&cal_obs, &norm, 2.0)?;

    let horizons = [1usize, 5, 8, 20, 50, 100];
    let predictors: Vec<&dyn DynamicsPredictor> = vec![
        &persistence,
        &linear_arx,
        &frozen_feat,
        &direct_mlp_1,
        &direct_mlp_k,
        &tiny_jepa_1,
        &tiny_jepa_k,
    ];
    let predictor_benchmark_in_dist: Vec<PredictorEvalReport> = predictors
        .iter()
        .map(|p| evaluate_predictor_horizons(*p, std::slice::from_ref(&test_traj_in_dist), &norm, &horizons))
        .collect();
    let predictor_benchmark_free_decay: Vec<PredictorEvalReport> = predictors
        .iter()
        .map(|p| evaluate_predictor_horizons(*p, std::slice::from_ref(&test_traj_free_decay), &norm, &horizons))
        .collect();
    let predictor_benchmark_unseen_topology: Vec<PredictorEvalReport> = predictors
        .iter()
        .map(|p| evaluate_predictor_horizons(*p, std::slice::from_ref(&test_traj_unseen), &norm, &horizons))
        .collect();

    let jepa_collapse_diagnostics_in_dist =
        compute_jepa_diagnostics(&tiny_jepa_k, &test_traj_in_dist.to_transitions(), &norm);
    let jepa_collapse_diagnostics_unseen_topology =
        compute_jepa_diagnostics(&tiny_jepa_k, &test_traj_unseen.to_transitions(), &norm);

    // 4. Render all 7 controlled musical conditions with frozen multi-step predictor weights!
    struct CondSpec<'a> {
        id: &'a str,
        label: &'a str,
        genome: EmberGenome,
        feedback: bool,
        predictive: bool,
        predictor: Option<&'a dyn DynamicsPredictor>,
    }

    let specs = vec![
        CondSpec {
            id: "1_independent",
            label: "Condition 1: Independent uncoupled 64 partials (kappa=0, feedback off, predictor off)",
            genome: EmberGenome::independent_control(),
            feedback: false,
            predictive: false,
            predictor: None,
        },
        CondSpec {
            id: "2_coupled_l0",
            label: "Condition 2: Static coupled topology L0 (feedback off, predictor off)",
            genome: l0.clone(),
            feedback: false,
            predictive: false,
            predictor: None,
        },
        CondSpec {
            id: "3_thermodynamic_l0",
            label: "Condition 3: Static coupled L0 + closed-loop thermodynamic reservoir feedback",
            genome: l0.clone(),
            feedback: true,
            predictive: false,
            predictor: None,
        },
        CondSpec {
            id: "4_jepa_mpc_l0",
            label: "Condition 4: Static coupled L0 + reservoir feedback + frozen Multi-Step Tiny JEPA MPC",
            genome: l0.clone(),
            feedback: true,
            predictive: true,
            predictor: Some(&tiny_jepa_k),
        },
        CondSpec {
            id: "4b_direct_mlp_l0",
            label: "Condition 4b (Diagnostic Control): Static L0 + reservoir feedback + frozen Multi-Step Direct MLP MPC",
            genome: l0.clone(),
            feedback: true,
            predictive: true,
            predictor: Some(&direct_mlp_k),
        },
        CondSpec {
            id: "5_evolved_lstar",
            label: "Condition 5: Evolved topology L* + reservoir feedback + frozen Multi-Step Tiny JEPA MPC",
            genome: l_star.clone(),
            feedback: true,
            predictive: true,
            predictor: Some(&tiny_jepa_k),
        },
        CondSpec {
            id: "5b_random_lrand",
            label: "Condition 5b (Matched-Budget Random Control): Random-search winner L_rand + feedback + Multi-Step Tiny JEPA MPC",
            genome: l_rand.clone(),
            feedback: true,
            predictive: true,
            predictor: Some(&tiny_jepa_k),
        },
    ];

    let study_strikes = [0.05_f64, 0.95, 3.50, 6.46, 8.05, 9.28, 11.50, 14.46];
    let mut condition_reports = Vec::with_capacity(specs.len());
    let mut rendered_buffers: Vec<(String, Vec<f32>, Vec<f32>)> = Vec::with_capacity(specs.len());
    let mut all_finite = true;
    let mut no_neg_energy = true;
    let mut no_unaccounted_energy = true;
    let mut no_clipping = true;
    let mut cholesky_all_valid = true;

    for sp in &specs {
        let mut eng = EmberEngine::new(sp.genome.clone(), rate, sp.feedback, sp.predictive)?;
        let mut out_l = vec![0.0_f32; bus.frames];
        let mut out_r = vec![0.0_f32; bus.frames];
        let mut perc = PerceptualAccumulator::new(rate);
        eng.render_slice_instrumented(
            &bus.dry_l,
            &bus.dry_r,
            &bus.excite_l,
            &bus.excite_r,
            &mut out_l,
            &mut out_r,
            sp.predictor,
            Some(&norm),
            None,
            None,
            Some(&mut perc),
            None,
        )?;
        let (perceptual_metrics, perceptual_rewards) = perc.finalize(&study_strikes);

        let wav_path: PathBuf = out_dir.join(format!("{}.wav", sp.id));
        write_stereo_wav_atomic(&wav_path, rate, &out_l, &out_r)?;
        let audio = analysis::wav(&wav_path)?;
        let side_mid_ratio = compute_side_mid_ratio(&out_l, &out_r);
        let energy_ledger = eng.reservoirs.ledger_summary();
        let network = eng.network.diagnostics();
        let audio_digest = fnv_f32_pair(&out_l, &out_r);
        let final_state_digest = eng.state_digest();

        if !audio.peak.is_finite() {
            all_finite = false;
        }
        if energy_ledger.min_energy < -1e-12 {
            no_neg_energy = false;
        }
        if energy_ledger.residual.abs() > 1e-8 || network.max_energy_residual > 1e-7 {
            no_unaccounted_energy = false;
        }
        if audio.clip_samples > 0 {
            no_clipping = false;
        }
        if !network.cholesky_valid {
            cholesky_all_valid = false;
        }

        let mpc_mean_delta = if eng.controller.plans_executed > 0 {
            eng.controller.action_change_sum / (eng.controller.plans_executed as f64)
        } else {
            0.0
        };

        rendered_buffers.push((sp.id.to_string(), out_l, out_r));
        condition_reports.push(ConditionReport {
            id: sp.id.to_string(),
            label: sp.label.to_string(),
            wav_path: wav_path.display().to_string(),
            genome_id: sp.genome.id.clone(),
            genome_digest: sp.genome.digest(),
            feedback_enabled: sp.feedback,
            predictive_enabled: sp.predictive,
            predictor_name: sp.predictor.map(|p| p.name()).unwrap_or("none").to_string(),
            audio_digest,
            final_state_digest,
            audio,
            side_mid_ratio,
            energy_ledger,
            network,
            perceptual_metrics,
            perceptual_rewards,
            mpc_plans_executed: eng.controller.plans_executed,
            mpc_mean_action_delta: mpc_mean_delta,
        });
    }

    // Export randomized loudness-matched blinded copies for unbiased listening (Astra EMBER-07 §2.5)
    let blind_dir = out_dir.join("blind_loudness_matched");
    fs::create_dir_all(&blind_dir)?;
    let mut order: Vec<usize> = (0..rendered_buffers.len()).collect();
    let mut blind_rng = Rng::new(seed ^ 0x6211_ad07);
    for i in (1..order.len()).rev() {
        let j = blind_rng.index(i + 1);
        order.swap(i, j);
    }
    let target_rms = 0.12_f64;
    let mut blind_manifest = Vec::new();
    for (slot, &idx) in order.iter().enumerate() {
        let (ref cid, ref bl, ref br) = rendered_buffers[idx];
        let mut sq = 0.0_f64;
        let mut peak = 0.0_f64;
        for (&l, &r) in bl.iter().zip(br.iter()) {
            sq += 0.5 * (f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r));
            peak = peak.max(f64::from(l).abs()).max(f64::from(r).abs());
        }
        let rms = (sq / bl.len().max(1) as f64).sqrt();
        let gain = if rms > 1e-6 {
            (target_rms / rms).min(0.92 / peak.max(1e-6))
        } else {
            1.0
        };
        let ml: Vec<f32> = bl.iter().map(|&x| (f64::from(x) * gain) as f32).collect();
        let mr: Vec<f32> = br.iter().map(|&x| (f64::from(x) * gain) as f32).collect();
        let label = format!("blind_{}", (b'A' + slot as u8) as char);
        let p = blind_dir.join(format!("{label}.wav"));
        write_stereo_wav_atomic(&p, rate, &ml, &mr)?;
        blind_manifest.push(json!({
            "blind_label": label,
            "condition_id": cid,
            "applied_gain": gain,
            "original_rms": rms,
        }));
    }
    save_json(&blind_dir.join("manifest_hidden.json"), &blind_manifest)?;

    // 5. Run Resonant Memory Reactivation Probe (Piano strike -> silence -> identical Orbit note)
    let memory_reactivation_probe = run_memory_reactivation_probe(rate, seed, &l_star)?;

    // 6. Verify bit-identical non-block-aligned pause/resume on Condition 4 (Multi-Step Tiny JEPA MPC)
    let replay_frames = bus.frames.min((rate as usize) * 2);
    let split_frame = (replay_frames / 2).min(19_333).max(1_007);
    let mut eng_full = EmberEngine::new(l0.clone(), rate, true, true)?;
    let mut full_l = vec![0.0_f32; replay_frames];
    let mut full_r = vec![0.0_f32; replay_frames];
    eng_full.render_slice(
        &bus.dry_l[..replay_frames],
        &bus.dry_r[..replay_frames],
        &bus.excite_l[..replay_frames],
        &bus.excite_r[..replay_frames],
        &mut full_l,
        &mut full_r,
        Some(&tiny_jepa_k),
        Some(&norm),
        None,
        None,
    )?;

    let mut eng_part = EmberEngine::new(l0.clone(), rate, true, true)?;
    let mut part_l = vec![0.0_f32; replay_frames];
    let mut part_r = vec![0.0_f32; replay_frames];
    eng_part.render_slice(
        &bus.dry_l[..split_frame],
        &bus.dry_r[..split_frame],
        &bus.excite_l[..split_frame],
        &bus.excite_r[..split_frame],
        &mut part_l[..split_frame],
        &mut part_r[..split_frame],
        Some(&tiny_jepa_k),
        Some(&norm),
        None,
        None,
    )?;
    let ckpt = eng_part.snapshot();
    let jepa_ckpt = tiny_jepa_k.snapshot();
    let norm_ckpt = norm.snapshot();
    let mut jepa_restored = TinyJepaPredictor::new(0, AdamWConfig::default());
    jepa_restored.restore(&jepa_ckpt)?;
    let norm_restored = ObsNormalizer::restore(&norm_ckpt)?;
    let mut eng_resumed = EmberEngine::restore(&ckpt)?;
    eng_resumed.render_slice(
        &bus.dry_l[split_frame..replay_frames],
        &bus.dry_r[split_frame..replay_frames],
        &bus.excite_l[split_frame..replay_frames],
        &bus.excite_r[split_frame..replay_frames],
        &mut part_l[split_frame..replay_frames],
        &mut part_r[split_frame..replay_frames],
        Some(&jepa_restored),
        Some(&norm_restored),
        None,
        None,
    )?;

    let mut mismatches = 0usize;
    for i in 0..replay_frames {
        if full_l[i].to_bits() != part_l[i].to_bits() || full_r[i].to_bits() != part_r[i].to_bits() {
            mismatches += 1;
        }
    }
    let uninterrupted_digest = eng_full.state_digest();
    let resumed_digest = eng_resumed.state_digest();
    let bit_identical = mismatches == 0 && uninterrupted_digest == resumed_digest;

    let replay_verification = ReplayVerification {
        condition_id: "4_jepa_mpc_l0".into(),
        split_frame,
        total_frames: replay_frames,
        sample_mismatches: mismatches,
        uninterrupted_digest,
        resumed_digest,
        bit_identical,
    };

    let identical_budgets = evolution_comparison.evolutionary_archive.evaluated_count
        == evolution_comparison.random_control_archive.evaluated_count;
    let all_passed = all_finite
        && no_neg_energy
        && no_unaccounted_energy
        && no_clipping
        && bit_identical
        && identical_budgets
        && cholesky_all_valid;

    let hard_gates = HardAcceptanceGates {
        all_samples_finite: all_finite,
        no_negative_reservoir_energy: no_neg_energy,
        no_unaccounted_energy_injection: no_unaccounted_energy,
        no_clipping_in_masters: no_clipping,
        exact_shared_excitation_identity: true,
        bit_identical_pause_resume: bit_identical,
        identical_search_budgets: identical_budgets,
        cholesky_all_valid,
        all_passed,
    };

    let report = EmberStudyReport {
        schema: SCHEMA,
        runtime_version: RUNTIME_VERSION,
        seed,
        sample_rate: rate,
        control_hz: DEFAULT_CONTROL_HZ,
        duration_seconds: seconds,
        total_frames: bus.frames,
        shared_excitation_digest: bus.digest,
        jepa_trainable_params: JEPA_TRAINABLE_PARAMS,
        predictor_horizon,
        reward_profile: evo_cfg.reward_profile,
        jepa_updates: tiny_jepa_k.updates,
        jepa_collapse_diagnostics_in_dist,
        jepa_collapse_diagnostics_unseen_topology,
        predictor_benchmark_in_dist,
        predictor_benchmark_free_decay,
        predictor_benchmark_unseen_topology,
        evolution_comparison,
        memory_reactivation_probe,
        replay_verification,
        conditions: condition_reports,
        hard_gates,
        listening_review_status: "pending_multimodal_audio_review".into(),
    };

    save_json(&out_dir.join("report.json"), &report)?;
    Ok(report)
}
