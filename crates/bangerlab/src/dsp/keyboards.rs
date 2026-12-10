//! Sample-free keyboard voices with bounded, note-local state.
use super::{pole, smooth, wave, Resonator, Stereo, TAU};

pub(super) fn organ(phase: f32, hz: f32, max_hz: f32, t: f32, tone: f32, motion: f32) -> Stereo {
    // Ratios are relative to the 32-foot rank, two octaves below the key.
    let ranks = [
        (1.0, 0.13 * (1.0 - tone * 0.65)),
        (2.0, 0.19),
        (4.0, 0.40),
        (8.0, 0.12 + 0.14 * tone),
        (12.0, 0.078 * tone),
        (16.0, 0.093 * tone),
        (20.0, 0.033 * tone),
        (24.0, 0.043 * tone),
        (32.0, 0.029 * tone),
    ];
    let wind = 1.0 + (0.014 + 0.03 * motion) * wave(4.7 * t);
    let mut mid = 0.0;
    let mut side = 0.0;
    for (i, (ratio, level)) in ranks.into_iter().enumerate() {
        let f = hz * (0.25 * ratio);
        if f >= max_hz {
            break;
        }
        // Fade the pedal ranks into the audible range on very low keys.
        let low = smooth((f - 16.0) / 10.0);
        let onset = smooth(t * (12.0 + 3.1 * i as f32));
        let p = phase * ratio + i as f32 * 0.137;
        mid += level * low * onset * wave(p);
        if i >= 3 {
            side += 0.17 * motion * level * onset * wave(p + 0.25);
        }
    }
    [0.89 * wind * (mid + side), 0.89 * wind * (mid - side)]
}

const MODES: usize = 10;
const STRINGS: usize = 2;

pub(super) struct Piano {
    strings: [[Resonator; MODES]; STRINGS],
    ratios: [[f32; MODES]; STRINGS],
    damping: [[f32; MODES]; STRINGS],
    active: [[bool; MODES]; STRINGS],
    hz: f32,
    body: f32,
    body_coeff: f32,
}

impl Piano {
    pub(super) fn new(rate: f32, hz: f32, velocity: u8, motion: f32) -> Self {
        let force = f32::from(velocity) / 127.0;
        let stiffness = 0.00022 + 0.00031 * (hz / 440.0).clamp(0.0, 2.5);
        let beating = (0.0005 + 0.0013 * motion) * smooth((hz - 42.0) / 120.0);
        let ratios = std::array::from_fn(|s| {
            std::array::from_fn(|i| {
                let n = (i + 1) as f32;
                // Normalize the stiff-string ratio so the fundamental stays at f0.
                let partial = n * ((1.0 + stiffness * n * n) / (1.0 + stiffness)).sqrt();
                partial * if s == 0 { 1.0 } else { 1.0 + beating }
            })
        });
        let damping = std::array::from_fn(|s| {
            std::array::from_fn(|i| {
                let n = i as f32;
                let decay = (0.63 + 0.11 * n * n + 0.36 * (hz / 440.0).sqrt())
                    * if s == 0 { 1.0 } else { 2.2 };
                (-decay / rate).exp()
            })
        });
        let mut piano = Self {
            strings: [[Resonator::default(); MODES]; STRINGS],
            ratios,
            damping,
            active: [[false; MODES]; STRINGS],
            hz: 0.0,
            body: 0.0,
            body_coeff: pole(315.0, rate),
        };
        for string in &mut piano.strings {
            for mode in string {
                mode.cos = 0.52 + 0.48 * force;
            }
        }
        piano.tune(hz, rate.recip(), rate * 0.45);
        piano
    }

    fn tune(&mut self, hz: f32, inverse_rate: f32, max_hz: f32) {
        self.hz = hz;
        for s in 0..STRINGS {
            for i in 0..MODES {
                let f = hz * self.ratios[s][i];
                let (sin, cos) = (TAU * f.min(max_hz) * inverse_rate).sin_cos();
                self.strings[s][i].step_s = sin * self.damping[s][i];
                self.strings[s][i].step_c = cos * self.damping[s][i];
                self.active[s][i] = f < max_hz;
            }
        }
    }

    pub(super) fn process(
        &mut self,
        hz: f32,
        inverse_rate: f32,
        max_hz: f32,
        tone: f32,
        force: f32,
    ) -> Stereo {
        if hz != self.hz {
            self.tune(hz, inverse_rate, max_hz);
        }
        const HAMMER: [f32; MODES] = [
            0.51, 0.29, 0.19, 0.135, 0.095, 0.053, 0.016, 0.043, 0.042, 0.031,
        ];
        let brightness = 0.25 + 0.42 * tone + 0.33 * force;
        let mut strings = [0.0; STRINGS];
        for (s, sum) in strings.iter_mut().enumerate() {
            for (i, weight) in HAMMER.into_iter().enumerate() {
                let sample = self.strings[s][i].next();
                if self.active[s][i] {
                    let shade = if i == 0 { 1.0 } else { brightness };
                    *sum += weight * shade * sample;
                }
            }
        }
        let [a, b] = strings;
        let mid = 0.64 * a + 0.36 * b;
        self.body += self.body_coeff * (mid - self.body);
        let mid = 0.77 * mid + 0.16 * self.body;
        let side = 0.13 * (a - b);
        [mid + side, mid - side]
    }
}
