//! Reduced jet-drive model for three wind-fed flue pipes.
use super::{pole, smooth, Resonator, Stereo, TAU};

const RANKS: [f32; 3] = [0.5, 1.0, 2.0];
const MIN_RANK_HZ: f32 = 18.0;
const MAX_RANK_FRACTION: f32 = 0.16;
const PARTIALS: usize = 4;

fn jet_len(rate: f32, hz: f32, ratio: f32) -> usize {
    // The score supports a downward glide of up to two octaves.
    (0.25 * rate / (0.25 * ratio * hz).max(MIN_RANK_HZ)).ceil() as usize + 4
}

pub(super) struct Flue {
    ranks: [Pipe; 3],
    wind: f32,
    previous_air: f32,
    wind_pole: f32,
    inverse_rate: f32,
}

impl Flue {
    pub(super) fn new(rate: f32, hz: f32, phase: f32) -> Self {
        Self {
            ranks: std::array::from_fn(|i| {
                Pipe::new(jet_len(rate, hz, RANKS[i]), i == 0, phase + i as f32 * 0.29)
            }),
            wind: 0.0,
            previous_air: 0.0,
            wind_pole: pole(9.0, rate),
            inverse_rate: rate.recip(),
        }
    }

    pub(super) fn memory_bytes(rate: u32, hz: f32) -> usize {
        std::mem::size_of::<Self>()
            + RANKS
                .into_iter()
                .map(|r| jet_len(rate as f32, hz, r))
                .sum::<usize>()
                * std::mem::size_of::<f32>()
    }

    pub(super) fn process(
        &mut self,
        hz: f32,
        gated: bool,
        tone: f32,
        motion: f32,
        air: f32,
    ) -> Stereo {
        let chest = if gated { 0.87 + 0.25 * motion } else { 0.0 };
        self.wind += self.wind_pole * (chest - self.wind);
        let pressure_gap = (chest - self.wind).max(0.0);
        let chiff = 0.037
            * smooth(self.wind * 3.0)
            * smooth(pressure_gap * 2.0)
            * (air - self.previous_air);
        self.previous_air = air;
        let mut y = [0.0; 3];
        for (i, pipe) in self.ranks.iter_mut().enumerate() {
            let f = hz * RANKS[i];
            let cycles = f * self.inverse_rate;
            if cycles < MAX_RANK_FRACTION {
                y[i] = smooth((f - MIN_RANK_HZ) / 12.0)
                    * smooth((MAX_RANK_FRACTION - cycles) / 0.045)
                    * pipe.process(
                        cycles.max(MIN_RANK_HZ * self.inverse_rate),
                        self.wind,
                        tone,
                        air,
                    );
            }
        }
        let mid = 0.32 * y[0] + 0.61 * y[1] + (0.09 + 0.16 * tone) * y[2] + chiff;
        let side = (0.04 + 0.14 * motion) * y[2];
        [mid + side, mid - side]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flue_sustains_with_wind_and_decays_after_the_valve_closes() {
        let mut flue = Flue::new(24_000.0, 130.81, 0.21);
        let mut energy = |gated| {
            (0..24_000)
                .map(|i| {
                    let [sample, _] = flue.process(130.81, gated, 0.52, 0.56, 0.0);
                    assert!(sample.is_finite() && sample.abs() <= 1.2);
                    if i >= 20_000 {
                        sample * sample
                    } else {
                        0.0
                    }
                })
                .sum::<f32>()
        };
        let held = energy(true);
        let closed = energy(false);
        assert!(held > 10.0);
        assert!(closed < held * 0.03);
    }
}

struct Pipe {
    modes: [Resonator; PARTIALS],
    active: [bool; PARTIALS],
    stopped: bool,
    cycles: f32,
    scale: f32,
    jet: Vec<f32>,
    cursor: usize,
    previous_edge: f32,
}

impl Pipe {
    fn new(len: usize, stopped: bool, phase: f32) -> Self {
        let mut modes = [Resonator::default(); PARTIALS];
        let (s, c) = (phase * TAU).sin_cos();
        modes[0].sin = 0.002 * s;
        modes[0].cos = 0.002 * c;
        Self {
            modes,
            active: [false; PARTIALS],
            stopped,
            cycles: 0.0,
            scale: 0.0,
            jet: vec![0.0; len],
            cursor: 0,
            previous_edge: 0.0,
        }
    }

    fn tune(&mut self, cycles: f32) {
        self.cycles = cycles;
        self.scale = (2.0 * (std::f32::consts::PI * cycles).sin()).recip();
        for i in 0..PARTIALS {
            let n = if self.stopped {
                (2 * i + 1) as f32
            } else {
                (i + 1) as f32
            };
            let frequency = n * cycles;
            self.active[i] = frequency < 0.45;
            let (s, c) = (TAU * frequency.min(0.45)).sin_cos();
            let loss = (-(0.16 + 0.35 * (n - 1.0)) * cycles).exp();
            self.modes[i].step_s = loss * s;
            self.modes[i].step_c = loss * c;
        }
    }

    fn process(&mut self, cycles: f32, wind: f32, tone: f32, air: f32) -> f32 {
        if cycles != self.cycles {
            self.tune(cycles);
        }
        // The convective delay lets the differentiated edge flow drive the
        // fundamental in phase. The half step is the differencer's phase lag.
        let delay = (0.25 / cycles - 0.5).clamp(1.0, (self.jet.len() - 2) as f32);
        let whole = delay as usize;
        let frac = delay - whole as f32;
        let len = self.jet.len();
        let a = if self.cursor >= whole {
            self.cursor - whole
        } else {
            self.cursor + len - whole
        };
        let b = if a == 0 { len - 1 } else { a - 1 };
        let deflection = self.jet[a] + (self.jet[b] - self.jet[a]) * frac;
        let edge = ((2.65 + 0.55 * tone) * deflection + 0.35 * tone).tanh();
        let pressure = wind * (edge - self.previous_edge) * self.scale;
        self.previous_edge = edge;

        let mut output = 0.0;
        for (i, mode) in self.modes.iter_mut().enumerate() {
            if !self.active[i] {
                continue;
            }
            let weight = [0.31, 0.035, 0.021, 0.014][i];
            mode.sin += cycles * (weight * pressure + 0.023 * wind * air);
            let power = mode.sin * mode.sin + mode.cos * mode.cos;
            if power > 1.0 {
                let cap = power.sqrt().recip();
                mode.sin *= cap;
                mode.cos *= cap;
            }
            output += mode.next() * if i == 0 { 1.0 } else { 0.6 + 0.4 * tone };
        }
        self.jet[self.cursor] = output;
        self.cursor += 1;
        if self.cursor == len {
            self.cursor = 0;
        }
        output
    }
}
