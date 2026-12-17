//! Reduced concert-grand model with coupled strings and shared board modes.
use super::{flush, smooth, Resonator, Stereo, TAU};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PianoModel {
    pub hammer_hardness: f32,
    pub strike_position: f32,
    pub string_stiffness: f32,
    pub unison_spread: f32,
    pub bridge_coupling: f32,
    pub soundboard: f32,
}

impl Default for PianoModel {
    fn default() -> Self {
        Self {
            hammer_hardness: 0.45,
            strike_position: 0.23,
            string_stiffness: 0.21,
            unison_spread: 0.30,
            bridge_coupling: 0.46,
            soundboard: 0.54,
        }
    }
}

impl PianoModel {
    pub(super) fn valid(self) -> bool {
        [
            self.hammer_hardness,
            self.strike_position,
            self.string_stiffness,
            self.unison_spread,
            self.bridge_coupling,
            self.soundboard,
        ]
        .into_iter()
        .all(crate::music::unit)
    }
}

const MODES: usize = 18;
const STRINGS: usize = 3;

struct StringMode {
    strings: [Resonator; STRINGS],
    ratios: [f32; STRINGS],
    active: [bool; STRINGS],
    loss: f32,
    bridge: f32,
}

pub(super) struct ConcertGrand {
    modes: [StringMode; MODES],
    strings: usize,
    hz: f32,
    force: f32,
}

impl ConcertGrand {
    pub(super) fn new(hz: f32, rate: f32, velocity: u8, model: PianoModel) -> Self {
        let force = f32::from(velocity) / 127.0;
        let strings = if hz < 59.0 {
            1
        } else if hz < 119.0 {
            2
        } else {
            3
        };
        let spread = 0.25 + 14.0 * model.unison_spread.powi(2);
        let cents = [0.0, -0.62 * spread, spread];
        let detune = cents.map(|c| 2.0f32.powf(c / 1200.0));
        let stiffness = (0.00008 + 0.018 * model.string_stiffness.powi(3))
            * (hz / 220.0).powf(0.37).clamp(0.37, 3.1);
        let position = 0.10 + 0.20 * model.strike_position;
        let base_strike = (std::f32::consts::PI * position).sin();
        let register = hz / 130.81;
        let contact = (0.00017 + 0.00055 * (1.0 - (0.48 * model.hammer_hardness + 0.52 * force)))
            * register.powf(-0.88).clamp(0.24, 1.48);
        let register_decay = register.powf(0.42).clamp(0.58, 2.6);
        let modes = std::array::from_fn(|i| {
            let n = (i + 1) as f32;
            let ratio = n * ((1.0 + stiffness * n * n) / (1.0 + stiffness)).sqrt();
            let frequency = ratio * hz;
            let bandwidth = TAU * contact;
            let hammer = (-0.5 * bandwidth * bandwidth * (frequency * frequency - hz * hz)).exp();
            let position = (std::f32::consts::PI * n * position).sin() / base_strike;
            let strike = (0.61 / n.powf(0.80)) * hammer * position;
            let decay = 0.38 + 0.21 * register_decay + 0.042 * n * n;
            let bridge_decay =
                (0.40 + 2.7 * model.bridge_coupling) * register_decay * (1.0 + 0.16 * (n - 1.0));
            let mut bank = [Resonator::default(); STRINGS];
            for (s, mode) in bank.iter_mut().take(strings).enumerate() {
                mode.cos = strike * [1.0, 0.82, 0.71][s];
            }
            StringMode {
                strings: bank,
                ratios: detune.map(|d| ratio * d),
                active: [false; STRINGS],
                loss: (-decay / rate).exp(),
                bridge: 1.0 - (-bridge_decay / rate).exp(),
            }
        });
        let mut voice = Self {
            modes,
            strings,
            hz: 0.0,
            force,
        };
        voice.tune(hz, rate.recip(), rate * 0.45);
        voice
    }

    fn tune(&mut self, hz: f32, inv_rate: f32, max_hz: f32) {
        self.hz = hz;
        for mode in &mut self.modes {
            for s in 0..self.strings {
                let f = hz * mode.ratios[s];
                let (sin, cos) = (TAU * f.min(max_hz) * inv_rate).sin_cos();
                mode.strings[s].step_s = sin * mode.loss;
                mode.strings[s].step_c = cos * mode.loss;
                mode.active[s] = f < max_hz;
            }
        }
    }

    pub(super) fn process(&mut self, hz: f32, inv_rate: f32, max_hz: f32, tone: f32) -> Stereo {
        if hz != self.hz {
            self.tune(hz, inv_rate, max_hz);
        }
        let mut mid = 0.0;
        let mut side = 0.0;
        let scale = 1.0 / self.strings as f32;
        for (i, mode) in self.modes.iter_mut().enumerate() {
            let mut projected = [0.0; STRINGS];
            let mut sin_sum = 0.0;
            let mut cos_sum = 0.0;
            for (s, p) in projected.iter_mut().enumerate().take(self.strings) {
                let x = mode.strings[s].next();
                if mode.active[s] {
                    *p = x;
                    sin_sum += mode.strings[s].sin;
                    cos_sum += mode.strings[s].cos;
                }
            }
            // Dissipate the common bridge motion. Differential motion decays
            // more slowly, and detuning feeds some of it back into the bridge.
            let loss = mode.bridge * scale;
            for (s, vel) in mode.strings.iter_mut().enumerate().take(self.strings) {
                if mode.active[s] {
                    vel.sin -= loss * sin_sum;
                    vel.cos -= loss * cos_sum;
                }
            }
            let color = if i == 0 {
                1.0
            } else {
                0.49 + 0.35 * tone + 0.24 * self.force
            };
            mid += color * scale * (projected[0] + projected[1] + projected[2]);
            side += color * 0.12 * (projected[1] - projected[2]);
        }
        [0.82 * mid + side, 0.82 * mid - side]
    }
}

/// Shared radiating modes for a track. The summed strings drive the board
/// after note reduction, allowing body energy to persist after key release.
pub struct PianoBoard {
    modes: [Resonator; 9],
    input_gain: [f32; 9],
    amount: f32,
}

impl PianoBoard {
    pub fn new(rate: u32, amount: f32) -> Self {
        let rate = rate as f32;
        const HZ: [f32; 9] = [
            74.0, 111.0, 162.0, 231.0, 319.0, 449.0, 638.0, 904.0, 1253.0,
        ];
        const DECAY: [f32; 9] = [8.0, 10.0, 12.0, 15.0, 18.0, 23.0, 27.0, 34.0, 43.0];
        Self {
            modes: std::array::from_fn(|i| {
                let mut mode = Resonator::new(HZ[i], rate, DECAY[i], 0.0);
                mode.cos = 0.0;
                mode
            }),
            input_gain: std::array::from_fn(|i| {
                (1.0 - (-DECAY[i] / rate).exp()) * (0.8 - 0.04 * i as f32)
            }),
            amount: smooth(amount),
        }
    }

    pub fn process(&mut self, sample: &mut Stereo) {
        let input = 0.5 * (sample[0] + sample[1]);
        let mut board = [0.0; 2];
        for (i, mode) in self.modes.iter_mut().enumerate() {
            mode.cos = flush(mode.cos + input * self.input_gain[i]);
            let x = mode.next();
            let pan = if i % 2 == 0 { 0.36 } else { 0.64 };
            board[0] += x * pan;
            board[1] += x * (1.0 - pan);
        }
        for ch in 0..2 {
            sample[ch] = sample[ch] * (1.0 - 0.25 * self.amount) + 0.72 * self.amount * board[ch];
        }
    }

    pub(crate) fn snapshot_json(&self) -> serde_json::Value {
        let sin_bits: Vec<u64> = self.modes.iter().map(|m| u64::from(m.sin.to_bits())).collect();
        let cos_bits: Vec<u64> = self.modes.iter().map(|m| u64::from(m.cos.to_bits())).collect();
        serde_json::json!({
            "sin_bits": sin_bits,
            "cos_bits": cos_bits,
            "amount_bits": u64::from(self.amount.to_bits()),
        })
    }

    pub(crate) fn restore_json(&mut self, v: &serde_json::Value) -> crate::Result<()> {
        use crate::modular::contract::{f32_from_bits_field, f32_vec_from_bits_field};
        let sins = f32_vec_from_bits_field(v, "sin_bits")?;
        let coss = f32_vec_from_bits_field(v, "cos_bits")?;
        crate::require(sins.len() == 9 && coss.len() == 9, "invalid PianoBoard state")?;
        for i in 0..9 {
            self.modes[i].sin = sins[i];
            self.modes[i].cos = coss[i];
        }
        self.amount = f32_from_bits_field(v, "amount_bits")?;
        Ok(())
    }
}
