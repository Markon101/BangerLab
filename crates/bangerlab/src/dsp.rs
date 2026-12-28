//! Prepared voice kernels. State belongs to a voice and never crosses track workers.
mod concert;
mod flue;
pub use concert::{PianoBoard, PianoModel};
mod keyboards;

use crate::{neural::WaveBank, require, rng::Rng, Result, SCHEMA};
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

use crate::frontier::primitives::{
    modular_bootstrap_lambda, triad_rhs, Polygon, PolygonTable, SpectralCurve, POLYGON,
};
use rustfft::num_complex::Complex64;
use std::sync::OnceLock;

pub type Stereo = [f32; 2];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Neural,
    Additive,
    Bass,
    Waveguide,
    Modal,
    Kick,
    Snare,
    Hat,
    Swell,
    Orbit,
    Formant,
    CrossPm,
    Crash,
    Riser,
    Cascade,
    Reese,
    PunchKick,
    CrispSnare,
    SpectralPad,
    WavePacket,
    AnalogBrass,
    PulseBass,
    GatedSnare,
    AirChoir,
    SubBoom,
    TunedDrop,
    Rumble,
    PipeOrgan,
    GrandPiano,
    FlueOrgan,
    ConcertGrand,
    HyperGlass,
    PrismPluck,
}
impl Kind {
    pub fn percussion(self) -> bool {
        matches!(
            self,
            Self::Kick
                | Self::Snare
                | Self::Hat
                | Self::Crash
                | Self::PunchKick
                | Self::CrispSnare
                | Self::GatedSnare
                | Self::SubBoom
        )
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instrument {
    pub schema: u32,
    pub kind: Kind,
    pub attack_s: f32,
    pub release_s: f32,
    pub tone: f32,
    pub motion: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piano_model: Option<PianoModel>,
}

impl Instrument {
    pub fn preset(kind: Kind) -> Self {
        let (attack_s, release_s, tone, motion) = match kind {
            Kind::Neural => (0.018, 0.39, 0.57, 0.60),
            Kind::Additive => (0.28, 0.71, 0.46, 0.53),
            Kind::Bass => (0.008, 0.11, 0.66, 0.43),
            Kind::Waveguide => (0.003, 0.58, 0.50, 0.27),
            Kind::Modal => (0.004, 0.93, 0.55, 0.35),
            Kind::Kick => (0.0015, 0.28, 0.52, 0.50),
            Kind::Snare => (0.001, 0.22, 0.55, 0.55),
            Kind::Hat => (0.001, 0.11, 0.68, 0.34),
            Kind::Formant => (0.056, 0.27, 0.52, 0.75),
            Kind::CrossPm => (0.007, 0.38, 0.48, 0.65),
            Kind::Orbit => (0.009, 0.13, 0.61, 0.68),
            Kind::Swell => (0.18, 0.34, 0.60, 0.67),
            Kind::Crash => (0.002, 1.85, 0.62, 0.55),
            Kind::Riser => (0.04, 0.045, 0.65, 0.72),
            Kind::Cascade => (0.045, 0.65, 0.62, 0.68),
            Kind::Reese => (0.012, 0.24, 0.48, 0.58),
            Kind::PunchKick => (0.001, 0.34, 0.58, 0.55),
            Kind::CrispSnare => (0.001, 0.28, 0.60, 0.55),
            Kind::SpectralPad => (0.32, 1.10, 0.50, 0.66),
            Kind::WavePacket => (0.018, 0.85, 0.54, 0.65),
            Kind::AnalogBrass => (0.038, 0.48, 0.56, 0.62),
            Kind::PulseBass => (0.002, 0.12, 0.54, 0.52),
            Kind::GatedSnare => (0.001, 0.34, 0.62, 0.58),
            Kind::AirChoir => (0.11, 0.72, 0.54, 0.68),
            Kind::SubBoom => (0.002, 1.85, 0.46, 0.58),
            Kind::TunedDrop => (0.025, 1.15, 0.42, 0.57),
            Kind::Rumble => (0.52, 1.2, 0.53, 0.53),
            Kind::PipeOrgan => (0.045, 0.32, 0.58, 0.32),
            Kind::GrandPiano => (0.003, 0.31, 0.57, 0.41),
            Kind::FlueOrgan => (0.022, 0.28, 0.52, 0.56),
            Kind::ConcertGrand => (0.008, 0.44, 0.50, 0.44),
            Kind::HyperGlass => (0.14, 1.15, 0.56, 0.64),
            Kind::PrismPluck => (0.002, 0.72, 0.60, 0.52),
        };
        Self {
            schema: SCHEMA,
            kind,
            attack_s,
            release_s,
            tone,
            motion,
            piano_model: (kind == Kind::ConcertGrand).then(PianoModel::default),
        }
    }

    pub fn validate(self) -> Result<()> {
        require(
            self.schema == SCHEMA
                && (0.0005..=5.0).contains(&self.attack_s)
                && (0.005..=5.0).contains(&self.release_s)
                && (0.0..=1.0).contains(&self.tone)
                && (0.0..=1.0).contains(&self.motion)
                && self
                    .piano_model
                    .is_none_or(|m| self.kind == Kind::ConcertGrand && m.valid()),
            "invalid instrument parameters",
        )
    }
}

#[inline]
pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[inline]
fn pole(hz: f32, rate: f32) -> f32 {
    1.0 - (-TAU * hz.min(rate * 0.44) / rate).exp()
}

#[inline]
fn wave(p: f32) -> f32 {
    (p * TAU).sin()
}

#[derive(Clone, Copy, Default)]
struct Resonator {
    sin: f32,
    cos: f32,
    step_s: f32,
    step_c: f32,
}

impl Resonator {
    fn new(hz: f32, rate: f32, decay: f32, phase: f32) -> Self {
        if hz >= rate * 0.45 {
            return Self::default();
        }
        let (sin, cos) = (phase * TAU).sin_cos();
        let (s, c) = (TAU * hz / rate).sin_cos();
        let d = (-decay / rate).exp();
        Self {
            sin,
            cos,
            step_s: s * d,
            step_c: c * d,
        }
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let y = self.sin;
        let z = self.cos;
        self.sin = y * self.step_c + z * self.step_s;
        self.cos = z * self.step_c - y * self.step_s;
        y
    }
}

struct Guide {
    ring: Vec<f32>,
    cursor: usize,
    prev: f32,
    x: f32,
    y: f32,
    a: f32,
    decay: f32,
    damping: f32,
}

impl Guide {
    fn new(rate: f32, hz: f32, instrument: Instrument, rng: &mut Rng) -> Self {
        let length = (rate / hz - 0.5).max(2.0);
        let size = length as usize;
        let frac = length - size as f32;
        let mut ring = Vec::with_capacity(size);
        let mut filtered = 0.0;
        for _ in 0..size {
            filtered += (rng.signed() - filtered) * (0.24 + 0.50 * instrument.tone);
            ring.push(filtered);
        }
        let dc = ring.iter().sum::<f32>() / size as f32;
        for x in &mut ring {
            *x -= dc;
        }
        Self {
            ring,
            cursor: 0,
            prev: 0.0,
            x: 0.0,
            y: 0.0,
            a: (1.0 - frac.max(0.001)) / (1.0 + frac.max(0.001)),
            decay: (-2.0 * size as f32 / rate).exp(),
            damping: 0.5,
        }
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let sample = self.ring[self.cursor];
        let low = self.damping * sample + (1.0 - self.damping) * self.prev;
        self.prev = sample;
        let delayed = self.a * (low - self.y) + self.x;
        self.x = low;
        self.y = delayed;
        self.ring[self.cursor] = delayed * self.decay;
        self.cursor += 1;
        if self.cursor == self.ring.len() {
            self.cursor = 0;
        }
        sample
    }
}

// These tables depend only on the fixed geometry. Each note selects a
// harmonic ceiling from its actual frequency and the render sample rate.
fn orbit_tables(rate: f32, hz: f32) -> &'static [PolygonTable; 3] {
    static BANK: OnceLock<[[PolygonTable; 3]; 7]> = OnceLock::new();
    let bank = BANK.get_or_init(|| {
        let polygon = Polygon::new(&POLYGON).expect("valid built-in orbit");
        std::array::from_fn(|level| {
            std::array::from_fn(|axis| polygon.table(axis, 1 << level).expect("valid orbit band"))
        })
    });
    let partials = (rate * 0.45 / hz).clamp(1.0, 64.0) as u32;
    &bank[partials.ilog2() as usize]
}

/// Two-pole, unit-peak bandpass driven continuously by the exciter.
#[derive(Clone, Copy, Default)]
struct Bandpass {
    b: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Bandpass {
    fn new(hz: f32, q: f32, rate: f32) -> Self {
        let angle = TAU * hz.min(rate * 0.43) / rate;
        let alpha = angle.sin() / (2.0 * q);
        Self {
            b: alpha / (1.0 + alpha),
            a1: -2.0 * angle.cos() / (1.0 + alpha),
            a2: (1.0 - alpha) / (1.0 + alpha),
            ..Self::default()
        }
    }

    fn next(&mut self, input: f32) -> f32 {
        let y = self.b * input + self.z1;
        self.z1 = self.z2 - self.a1 * y;
        self.z2 = -self.b * input - self.a2 * y;
        y
    }
}

pub struct Voice {
    instrument: Instrument,
    pub end: usize,
    start: usize,
    gate: usize,
    attack: f32,
    rate: f32,
    inverse_rate: f32,
    max_hz: f32,
    amplitude: f32,
    hz: f32,
    glide_cents: f32,
    glide_frames: f32,
    band: usize,
    seed_phase: f32,
    phase: [f32; 3],
    filter: [f32; 3],
    coefficient: [f32; 3],
    sweep: f32,
    sweep_decay: f32,
    decay: [f32; 2],
    decay_coeff: [f32; 2],
    rng: Rng,
    partials: [Resonator; 12],
    guide: Option<Guide>,
    formants: [Bandpass; 4],
    orbit: Option<&'static [PolygonTable; 3]>,
    cascade: Option<Box<CascadeState>>,
    reese: Option<Box<ReeseState>>,
    spectral_pad: Option<Box<SpectralPadState>>,
    wave_packet: Option<Box<WavePacketVoiceState>>,
    analog_brass: Option<Box<AnalogBrassState>>,
    pulse_bass: Option<Box<PulseBassState>>,
    hyper_glass: Option<Box<HyperGlassState>>,
    prism_pluck: Option<Box<PrismPluckState>>,
    piano: Option<Box<keyboards::Piano>>,
    concert: Option<Box<concert::ConcertGrand>>,
    flue: Option<Box<flue::Flue>>,
}

pub(crate) fn flue_organ_voice_bytes(rate: u32, hz: f32) -> usize {
    flue::Flue::memory_bytes(rate, hz)
}

pub(crate) fn concert_grand_voice_bytes() -> usize {
    std::mem::size_of::<concert::ConcertGrand>()
}

pub(crate) fn grand_piano_voice_bytes() -> usize {
    std::mem::size_of::<keyboards::Piano>()
}

struct ReeseState {
    phases: [f32; 5],
    detune: [f32; 5],
    sub_phase: f32,
    svf_l: [f32; 2],
    svf_r: [f32; 2],
}

pub fn reese_voice_bytes() -> usize {
    std::mem::size_of::<ReeseState>()
}

impl ReeseState {
    fn new(seed_phase: f32) -> Self {
        let mut phases = [0.0; 5];
        for (i, p) in phases.iter_mut().enumerate() {
            *p = (seed_phase + i as f32 * 0.213).fract();
        }
        Self {
            phases,
            detune: [-18.0f32, -7.0, 0.0, 7.0, 18.0].map(cents_ratio),
            sub_phase: seed_phase,
            svf_l: [0.0; 2],
            svf_r: [0.0; 2],
        }
    }

    fn next(&mut self, hz: f32, inv_rate: f32, max_hz: f32, controls: [f32; 2], t: f32) -> Stereo {
        let [tone, motion] = controls;
        const PAN: [f32; 5] = [-0.65, -0.32, 0.0, 0.32, 0.65];
        let mut sum_l = 0.0f32;
        let mut sum_r = 0.0f32;
        for (i, pan) in PAN.into_iter().enumerate() {
            let f = hz * self.detune[i];
            let dt = f * inv_rate;
            let p = self.phases[i];
            let next = p + dt;
            self.phases[i] = next - next.floor();
            let saw = if f < max_hz {
                2.0 * p - 1.0 - poly_blep(p, dt)
            } else {
                0.0
            };
            let pan_l = (1.0 - pan) * 0.5;
            let pan_r = (1.0 + pan) * 0.5;
            sum_l += saw * pan_l * 0.36;
            sum_r += saw * pan_r * 0.36;
        }
        let sub_dt = hz * inv_rate;
        let sp = self.sub_phase;
        let sn = sp + sub_dt;
        self.sub_phase = sn - sn.floor();
        let sub = wave(sp) * 0.52;

        let cut = (120.0 + 1850.0 * tone + 2800.0 * tone * (-t * 9.0).exp()).min(max_hz * 0.42);
        let f = (TAU * cut * inv_rate).min(0.85);
        let q_inv = 0.62 - 0.30 * motion;

        let hp_l = sum_l - self.svf_l[0] - q_inv * self.svf_l[1];
        self.svf_l[1] += f * hp_l;
        self.svf_l[0] += f * self.svf_l[1];

        let hp_r = sum_r - self.svf_r[0] - q_inv * self.svf_r[1];
        self.svf_r[1] += f * hp_r;
        self.svf_r[0] += f * self.svf_r[1];

        let drive = 1.15 + 1.1 * motion;
        let l = ((self.svf_l[0] + sub) * drive).tanh() * 0.85;
        let r = ((self.svf_r[0] + sub) * drive).tanh() * 0.85;
        [l, r]
    }
}

const PAD_PARTIALS: usize = 48;

fn cents_ratio(cents: f32) -> f32 {
    2.0f32.powf(cents / 1200.0)
}

struct SpectralPadState {
    phases: [f32; PAD_PARTIALS],
    detune: [f32; PAD_PARTIALS],
    amps: [f32; PAD_PARTIALS],
    falloff: &'static [f32; PAD_PARTIALS],
    stretch: f32,
    harmonics: [f32; PAD_PARTIALS],
}

pub fn spectral_pad_voice_bytes() -> usize {
    std::mem::size_of::<SpectralPadState>()
}

impl SpectralPadState {
    #[inline(never)]
    fn partial_powers(exponent: f32) -> [f32; PAD_PARTIALS] {
        // Match the original runtime powf. With constant bases LLVM may
        // fold the powers or substitute exp2f, which can round differently.
        std::array::from_fn(|i| std::hint::black_box((i + 1) as f32).powf(exponent))
    }

    fn new(seed_phase: f32) -> Self {
        static FALLOFF: OnceLock<[f32; PAD_PARTIALS]> = OnceLock::new();
        let mut phases = [0.0; PAD_PARTIALS];
        let mut detune = [1.0; PAD_PARTIALS];
        for i in 0..PAD_PARTIALS {
            phases[i] = (seed_phase + i as f32 * 0.173).fract();
            let signed = ((i as f32 * 0.381 + seed_phase * 7.0).fract()) * 2.0 - 1.0;
            detune[i] = 2.0f32.powf((signed * 4.0) / 1200.0);
        }
        Self {
            phases,
            detune,
            amps: [0.0; PAD_PARTIALS],
            falloff: FALLOFF.get_or_init(|| Self::partial_powers(0.88)),
            stretch: 1.0,
            harmonics: std::array::from_fn(|i| (i + 1) as f32),
        }
    }

    fn next(&mut self, hz: f32, inv_rate: f32, max_hz: f32, controls: [f32; 2], t: f32) -> Stereo {
        let [tone, motion] = controls;
        let beta = 1.0 + 0.045 * (motion - 0.5) * wave(t * 0.22);
        if beta != self.stretch {
            self.harmonics = Self::partial_powers(beta);
            self.stretch = beta;
        }
        let f1 = 260.0 + 520.0 * tone + 160.0 * motion * wave(t * 0.17);
        let f2 = 950.0 + 1800.0 * tone + 420.0 * motion * wave(t * 0.11 + 0.25);
        let side = 0.80 - 0.35 * motion;
        let mut mix = [0.0f32; 2];
        for i in 0..PAD_PARTIALS {
            let partial_hz = hz * self.harmonics[i] * self.detune[i];
            let p = self.phases[i];
            let next = p + partial_hz * inv_rate;
            self.phases[i] = next - next.floor();
            if partial_hz < max_hz {
                let d1 = (partial_hz / f1).ln() / 0.55;
                let d2 = (partial_hz / f2).ln() / 0.65;
                let w = 0.35 + 0.95 * (-0.5 * d1 * d1).exp() + 0.65 * (-0.5 * d2 * d2).exp();
                let target = w / self.falloff[i];
                self.amps[i] += 0.004 * (target - self.amps[i]);
                let s = wave(p) * self.amps[i] * 0.22;
                if i % 2 == 0 {
                    mix[0] += s;
                    mix[1] += s * side;
                } else {
                    mix[0] += s * side;
                    mix[1] += s;
                }
            }
        }
        [mix[0].tanh(), mix[1].tanh()]
    }
}

const WP_MODES: usize = 16;

struct WavePacketVoiceState {
    ratios: [f64; WP_MODES],
    weights: [f64; WP_MODES],
    dirs_x: [f64; WP_MODES],
}

pub fn wave_packet_voice_bytes() -> usize {
    std::mem::size_of::<WavePacketVoiceState>()
}

struct AnalogBrassState {
    phases: [f32; 6],
    detune: [f32; 6],
    sub_phase: f32,
    svf_l: [f32; 2],
    svf_r: [f32; 2],
    seed_phase: f32,
}

pub fn analog_brass_voice_bytes() -> usize {
    std::mem::size_of::<AnalogBrassState>()
}

impl AnalogBrassState {
    fn new(seed_phase: f32) -> Self {
        let mut phases = [0.0; 6];
        for (i, p) in phases.iter_mut().enumerate() {
            *p = (seed_phase + i as f32 * 0.1618).fract();
        }
        Self {
            phases,
            detune: [-19.0f32, -9.0, -3.0, 3.0, 9.0, 19.0].map(cents_ratio),
            sub_phase: (seed_phase + 0.5).fract(),
            svf_l: [0.0; 2],
            svf_r: [0.0; 2],
            seed_phase,
        }
    }

    fn next(
        &mut self,
        hz: f32,
        inv_rate: f32,
        max_hz: f32,
        controls: [f32; 2],
        t: f32,
        amp: f32,
    ) -> Stereo {
        let [tone, motion] = controls;
        const PAN: [f32; 6] = [-0.68, -0.35, -0.10, 0.10, 0.35, 0.68];
        let drift = 1.0 + 0.0014 * wave(t * 0.37 + self.seed_phase);
        let mut sum_l = 0.0f32;
        let mut sum_r = 0.0f32;
        for (i, pan) in PAN.into_iter().enumerate() {
            let f = hz * drift * self.detune[i];
            let dt = f * inv_rate;
            let p = self.phases[i];
            let next = p + dt;
            self.phases[i] = next - next.floor();
            let saw = if f < max_hz {
                2.0 * p - 1.0 - poly_blep(p, dt)
            } else {
                0.0
            };
            let pan_l = (1.0 - pan) * 0.5;
            let pan_r = (1.0 + pan) * 0.5;
            sum_l += saw * pan_l * 0.28;
            sum_r += saw * pan_r * 0.28;
        }
        // Subtle PWM square sub one octave below for brass weight.
        let sub_f = hz * 0.5 * drift;
        let sub_dt = sub_f * inv_rate;
        let sp = self.sub_phase;
        let sn = sp + sub_dt;
        self.sub_phase = sn - sn.floor();
        let pw = 0.5 + 0.16 * wave(t * 0.45 + self.seed_phase);
        let sub = if sub_f < max_hz {
            let sq = if sp < pw { 1.0 } else { -1.0 };
            (sq + poly_blep(sp, sub_dt) - poly_blep((sp - pw).rem_euclid(1.0), sub_dt)) * 0.22
        } else {
            0.0
        };
        sum_l += sub;
        sum_r += sub;

        let env_sweep = (-t * (4.2 - 1.6 * motion)).exp();
        let cut = (180.0 + 1650.0 * tone + (1800.0 + 2200.0 * tone) * amp.max(0.25) * env_sweep)
            .min(max_hz * 0.42);
        let f = (TAU * cut * inv_rate).min(0.85);
        let q_inv = 0.72 - 0.32 * motion;

        let hp_l = sum_l - self.svf_l[0] - q_inv * self.svf_l[1];
        self.svf_l[1] += f * hp_l;
        self.svf_l[0] += f * self.svf_l[1];

        let hp_r = sum_r - self.svf_r[0] - q_inv * self.svf_r[1];
        self.svf_r[1] += f * hp_r;
        self.svf_r[0] += f * self.svf_r[1];

        let warmth = 1.25 + 0.35 * motion;
        [
            (self.svf_l[0] * warmth).tanh() * 0.80,
            (self.svf_r[0] * warmth).tanh() * 0.80,
        ]
    }
}

struct PulseBassState {
    phases: [f32; 3],
    detune: [f32; 2],
    svf_l: [f32; 2],
    svf_r: [f32; 2],
    dc_l: f32,
    dc_r: f32,
}

pub fn pulse_bass_voice_bytes() -> usize {
    std::mem::size_of::<PulseBassState>()
}

impl PulseBassState {
    fn new(seed_phase: f32) -> Self {
        Self {
            phases: [
                seed_phase,
                (seed_phase + 0.13).fract(),
                (seed_phase + 0.29).fract(),
            ],
            detune: [-3.5f32, 3.5].map(cents_ratio),
            svf_l: [0.0; 2],
            svf_r: [0.0; 2],
            dc_l: 0.0,
            dc_r: 0.0,
        }
    }

    fn next(&mut self, hz: f32, inv_rate: f32, max_hz: f32, controls: [f32; 2], t: f32) -> Stereo {
        let [tone, motion] = controls;
        let sub_dt = hz * inv_rate;
        let p0 = self.phases[0];
        let n0 = p0 + sub_dt;
        self.phases[0] = n0 - n0.floor();
        let sub = wave(p0) * 0.56;

        let mut osc_l = 0.0f32;
        let mut osc_r = 0.0f32;
        for (idx, ratio) in self.detune.into_iter().enumerate() {
            let f = hz * ratio;
            let dt = f * inv_rate;
            let p = self.phases[idx + 1];
            let next = p + dt;
            self.phases[idx + 1] = next - next.floor();
            let saw = if f < max_hz {
                2.0 * p - 1.0 - poly_blep(p, dt)
            } else {
                0.0
            };
            if idx == 0 {
                osc_l += saw * 0.54;
                osc_r += saw * 0.42;
            } else {
                osc_l += saw * 0.42;
                osc_r += saw * 0.54;
            }
        }
        let cut =
            (95.0 + 950.0 * tone + (2600.0 + 1800.0 * tone) * (-t * (16.0 - 6.0 * motion)).exp())
                .min(max_hz * 0.42);
        let f = (TAU * cut * inv_rate).min(0.85);
        let q_inv = 0.66 - 0.24 * motion;

        let hp_l = osc_l - self.svf_l[0] - q_inv * self.svf_l[1];
        self.svf_l[1] += f * hp_l;
        self.svf_l[0] += f * self.svf_l[1];

        let hp_r = osc_r - self.svf_r[0] - q_inv * self.svf_r[1];
        self.svf_r[1] += f * hp_r;
        self.svf_r[0] += f * self.svf_r[1];

        let sat = 1.25 + 0.75 * tone;
        let out_l = ((self.svf_l[0] + sub) * sat).tanh() * 0.84;
        let out_r = ((self.svf_r[0] + sub) * sat).tanh() * 0.84;
        let dc_c = (TAU * 12.0 * inv_rate).min(0.25);
        self.dc_l = flush(self.dc_l + dc_c * (out_l - self.dc_l));
        self.dc_r = flush(self.dc_r + dc_c * (out_r - self.dc_r));
        [out_l - self.dc_l, out_r - self.dc_r]
    }
}

struct HyperGlassState {
    phases: [f32; 7],
    detune: [f32; 7],
    sub_phase: f32,
    shimmer_phases: [f32; 4],
    shimmer_detune: [f32; 4],
    svf_l: [f32; 2],
    svf_r: [f32; 2],
    dc_l: f32,
    dc_r: f32,
    seed_phase: f32,
}

pub fn hyper_glass_voice_bytes() -> usize {
    std::mem::size_of::<HyperGlassState>()
}

impl HyperGlassState {
    fn new(rng: &mut Rng) -> Self {
        let mut phases = [0.0; 7];
        for p in &mut phases {
            *p = rng.unit();
        }
        let mut shimmer_phases = [0.0; 4];
        for p in &mut shimmer_phases {
            *p = rng.unit();
        }
        Self {
            phases,
            detune: [-23.5f32, -13.8, -6.1, 0.0, 6.4, 14.3, 24.2].map(cents_ratio),
            sub_phase: rng.unit(),
            shimmer_phases,
            shimmer_detune: [
                2.0 * cents_ratio(-2.6),
                2.0 * cents_ratio(2.9),
                3.0 * cents_ratio(3.4),
                3.0 * cents_ratio(-3.1),
            ],
            svf_l: [0.0; 2],
            svf_r: [0.0; 2],
            dc_l: 0.0,
            dc_r: 0.0,
            seed_phase: rng.unit(),
        }
    }

    fn next(&mut self, hz: f32, inv_rate: f32, max_hz: f32, controls: [f32; 2], t: f32) -> Stereo {
        let tone = controls[0].clamp(0.0, 1.0);
        let motion = controls[1].clamp(0.0, 1.0);
        const PAN: [f32; 7] = [-0.92, -0.61, -0.31, 0.0, 0.31, 0.61, 0.92];
        const WEIGHT: [f32; 7] = [0.22, 0.24, 0.25, 0.28, 0.25, 0.24, 0.22];

        let drift = 1.0 + 0.0006 * motion * wave(t * 0.29 + self.seed_phase);
        let mut sum_l = 0.0f32;
        let mut sum_r = 0.0f32;
        for i in 0..7 {
            let f = hz * drift * self.detune[i];
            let dt = f * inv_rate;
            let p = self.phases[i];
            let next = p + dt;
            self.phases[i] = next - next.floor();
            let saw = if f > 0.0 && f < max_hz {
                2.0 * p - 1.0 - poly_blep(p, dt)
            } else {
                0.0
            };
            let pan = PAN[i];
            let pan_l = (1.0 - pan) * 0.5;
            let pan_r = (1.0 + pan) * 0.5;
            let w = WEIGHT[i];
            sum_l += saw * pan_l * w;
            sum_r += saw * pan_r * w;
        }

        // Gentle sub-octave pure sine anchor (0.5 * hz).
        let sub_f = hz * 0.5;
        let sub_dt = sub_f * inv_rate;
        let sp = self.sub_phase;
        let sn = sp + sub_dt;
        self.sub_phase = sn - sn.floor();
        let sub_scale = 0.5 + 0.5 * smooth((sub_f - 24.0) / 18.0);
        let sub = if sub_f > 0.0 && sub_f < max_hz {
            wave(sp) * 0.22 * sub_scale
        } else {
            0.0
        };

        // 2 stereo upper crystalline harmonic shimmer partials (2*hz, 3*hz guarded < max_hz)
        // with slow LFO bloom controlled by motion and tone.
        let shimmer_swell = smooth((t - 0.03) / (0.46 - 0.16 * motion));
        let lfo2 = 0.5 + 0.5 * wave(t * (0.36 + 0.44 * motion) + self.seed_phase);
        let lfo3 = 0.5 + 0.5 * wave(t * (0.25 + 0.37 * motion) + self.seed_phase + 0.37);
        let shimmer_lvl =
            (0.03 + 0.17 * tone) * (0.25 + 0.75 * motion) * (0.22 + 0.78 * shimmer_swell);
        let mut shim_vals = [0.0f32; 4];
        for i in 0..4 {
            let sf = hz * self.shimmer_detune[i];
            let p = self.shimmer_phases[i];
            let next = p + sf * inv_rate;
            self.shimmer_phases[i] = next - next.floor();
            if sf > 0.0 && sf < max_hz {
                shim_vals[i] = wave(p);
            }
        }
        let w2 = shimmer_lvl * (0.52 + 0.48 * lfo2) * 0.62;
        let w3 = shimmer_lvl * (0.46 + 0.54 * lfo3) * 0.42;
        let shim_l = w2 * (0.82 * shim_vals[0] + 0.18 * shim_vals[1])
            + w3 * (0.20 * shim_vals[2] + 0.80 * shim_vals[3]);
        let shim_r = w2 * (0.18 * shim_vals[0] + 0.82 * shim_vals[1])
            + w3 * (0.80 * shim_vals[2] + 0.20 * shim_vals[3]);

        // Dual stereo 2-pole SVF lowpass with smooth swell + breathing LFO.
        let swell = smooth(t / (0.34 + 0.28 * (1.0 - motion)));
        let breath_rate = 0.22 + 0.58 * motion;
        let breath_l = wave(t * breath_rate + self.seed_phase);
        let breath_r = wave(t * breath_rate + self.seed_phase + 0.19);
        let key_base = (hz * 1.6).clamp(180.0, 2600.0);
        let base_cut =
            210.0 + 0.45 * key_base + (1150.0 + 5400.0 * tone * tone) * (0.40 + 0.60 * swell);
        let breath_depth = 0.10 + 0.26 * motion;
        let cut_l = (base_cut * (1.0 + breath_depth * breath_l))
            .max(120.0)
            .min(max_hz * 0.42);
        let cut_r = (base_cut * (1.0 + breath_depth * breath_r))
            .max(120.0)
            .min(max_hz * 0.42);
        let f_l = (TAU * cut_l * inv_rate).min(0.85);
        let f_r = (TAU * cut_r * inv_rate).min(0.85);
        let q_inv = 0.82 - 0.34 * motion;

        let hp_l = sum_l - self.svf_l[0] - q_inv * self.svf_l[1];
        self.svf_l[1] = flush(self.svf_l[1] + f_l * hp_l);
        self.svf_l[0] = flush(self.svf_l[0] + f_l * self.svf_l[1]);

        let hp_r = sum_r - self.svf_r[0] - q_inv * self.svf_r[1];
        self.svf_r[1] = flush(self.svf_r[1] + f_r * hp_r);
        self.svf_r[0] = flush(self.svf_r[0] + f_r * self.svf_r[1]);

        // Warm tanh soft saturation + 12 Hz DC blocker.
        let drive = 1.15 + 0.35 * tone + 0.18 * motion;
        let sat_l = ((self.svf_l[0] + sub + shim_l) * drive).tanh() * 0.78;
        let sat_r = ((self.svf_r[0] + sub + shim_r) * drive).tanh() * 0.78;
        let dc_c = (TAU * 12.0 * inv_rate).min(0.25);
        self.dc_l = flush(self.dc_l + dc_c * (sat_l - self.dc_l));
        self.dc_r = flush(self.dc_r + dc_c * (sat_r - self.dc_r));
        [sat_l - self.dc_l, sat_r - self.dc_r]
    }
}

struct PrismPluckState {
    car_phases: [f32; 2],
    car_detune: [f32; 2],
    mod3_phases: [f32; 2],
    mod5_phase: f32,
    shim_phases: [f32; 2],
    shimmer_bloom: f32,
    svf_l: [f32; 2],
    svf_r: [f32; 2],
    dc_l: f32,
    dc_r: f32,
    seed_phase: f32,
}

pub fn prism_pluck_voice_bytes() -> usize {
    std::mem::size_of::<PrismPluckState>()
}

impl PrismPluckState {
    fn new(rng: &mut Rng) -> Self {
        Self {
            car_phases: [0.0, 0.06],
            car_detune: [-4.5f32, 4.5].map(cents_ratio),
            mod3_phases: [0.0, 0.17],
            mod5_phase: 0.0,
            shim_phases: [rng.unit(), rng.unit()],
            shimmer_bloom: 0.0,
            svf_l: [0.0; 2],
            svf_r: [0.0; 2],
            dc_l: 0.0,
            dc_r: 0.0,
            seed_phase: rng.unit(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn next(
        &mut self,
        hz: f32,
        inv_rate: f32,
        max_hz: f32,
        controls: [f32; 2],
        t: f32,
        amp: f32,
        gated: bool,
    ) -> Stereo {
        let tone = controls[0].clamp(0.0, 1.0);
        let motion = controls[1].clamp(0.0, 1.0);
        let vel = amp.clamp(0.05, 1.0);

        // Crisp stereo 2-operator FM glass strike transient (3.004/2.996 + 5.012 guarded < max_hz).
        let f_m3_l = hz * 3.004;
        let f_m3_r = hz * 2.996;
        let f_m5 = hz * 5.012;

        let p_m3_l = self.mod3_phases[0];
        let n_m3_l = p_m3_l + f_m3_l * inv_rate;
        self.mod3_phases[0] = n_m3_l - n_m3_l.floor();

        let p_m3_r = self.mod3_phases[1];
        let n_m3_r = p_m3_r + f_m3_r * inv_rate;
        self.mod3_phases[1] = n_m3_r - n_m3_r.floor();

        let p_m5 = self.mod5_phase;
        let n_m5 = p_m5 + f_m5 * inv_rate;
        self.mod5_phase = n_m5 - n_m5.floor();

        let guard = |f: f32| {
            if f > 0.0 && f < max_hz {
                ((max_hz - f) / (max_hz * 0.35)).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let g3_l = guard(f_m3_l);
        let g3_r = guard(f_m3_r);
        let g5 = guard(f_m5);

        let decay3 = 18.0 + 18.0 * (1.0 - tone) + 8.0 * (1.0 - vel);
        let decay5 = 52.0 + 34.0 * (1.0 - tone);
        let idx3 = (0.14 + 0.26 * tone) * (0.45 + 0.55 * vel) * (-t * decay3).exp()
            + (0.02 + 0.05 * tone) * (-t * (4.2 - 1.4 * motion)).exp();
        let idx5 = (0.04 + 0.12 * tone) * (0.35 + 0.65 * vel) * (-t * decay5).exp();

        let m3_l = wave(p_m3_l) * g3_l;
        let m3_r = wave(p_m3_r) * g3_r;
        let m5_l = wave(p_m5) * g5;
        let m5_r = wave(p_m5 + 0.25) * g5;

        // Warm slightly-detuned stereo bell/plucked-string carrier (±4.5 cents).
        let f_c_l = hz * self.car_detune[0];
        let f_c_r = hz * self.car_detune[1];

        let p_c_l = self.car_phases[0];
        let n_c_l = p_c_l + f_c_l * inv_rate;
        self.car_phases[0] = n_c_l - n_c_l.floor();

        let p_c_r = self.car_phases[1];
        let n_c_r = p_c_r + f_c_r * inv_rate;
        self.car_phases[1] = n_c_r - n_c_r.floor();

        let pluck_body = 0.32 + 0.68 * (-t * (4.4 - 1.8 * motion)).exp();
        let car_l = if f_c_l > 0.0 && f_c_l < max_hz {
            (0.78 * wave(p_c_l + idx3 * m3_l + idx5 * m5_l) + 0.22 * wave(p_c_l)) * pluck_body
        } else {
            0.0
        };
        let car_r = if f_c_r > 0.0 && f_c_r < max_hz {
            (0.78 * wave(p_c_r + idx3 * m3_r + idx5 * m5_r) + 0.22 * wave(p_c_r)) * pluck_body
        } else {
            0.0
        };

        // Delicate harmonic shimmer bloom if held (t > 0.18s).
        if gated && t > 0.18 {
            let target = smooth((t - 0.18) / (0.34 - 0.10 * motion));
            let up_c = (TAU * 6.0 * inv_rate).min(0.25);
            self.shimmer_bloom += up_c * (target - self.shimmer_bloom);
        }
        let f_s2 = hz * 2.002;
        let f_s3 = hz * 3.003;
        let p_s2 = self.shim_phases[0];
        let n_s2 = p_s2 + f_s2 * inv_rate;
        self.shim_phases[0] = n_s2 - n_s2.floor();
        let p_s3 = self.shim_phases[1];
        let n_s3 = p_s3 + f_s3 * inv_rate;
        self.shim_phases[1] = n_s3 - n_s3.floor();

        let (shim_l, shim_r) = if self.shimmer_bloom > 1e-5 {
            let s2 = if f_s2 > 0.0 && f_s2 < max_hz {
                wave(p_s2)
            } else {
                0.0
            };
            let s3 = if f_s3 > 0.0 && f_s3 < max_hz {
                wave(p_s3)
            } else {
                0.0
            };
            let lfo = wave(t * (2.4 + 2.8 * motion) + self.seed_phase);
            let lfo_q = wave(t * (1.8 + 2.2 * motion) + self.seed_phase + 0.25);
            let amt = self.shimmer_bloom * (0.18 + 0.30 * tone) * (0.45 + 0.55 * motion);
            (
                amt * (0.58 * s2 * (0.72 + 0.28 * lfo) + 0.48 * s3 * (0.72 - 0.28 * lfo_q)),
                amt * (0.58 * s2 * (0.72 - 0.28 * lfo) + 0.48 * s3 * (0.72 + 0.28 * lfo_q)),
            )
        } else {
            (0.0, 0.0)
        };

        // Velocity-tracked stereo 2-pole SVF lowpass filter.
        let env_cut = (-t * (11.0 - 4.0 * motion)).exp();
        let vel_scale = 0.38 + 0.62 * vel;
        let key_track = (hz * 2.2).clamp(240.0, 3600.0);
        let cut = (280.0
            + 0.55 * key_track
            + (1400.0 + 5200.0 * tone) * vel_scale * (0.28 + 0.72 * env_cut))
            .max(140.0)
            .min(max_hz * 0.42);
        let f = (TAU * cut * inv_rate).min(0.85);
        let q_inv = 0.78 - 0.28 * motion;

        let hp_l = car_l - self.svf_l[0] - q_inv * self.svf_l[1];
        self.svf_l[1] = flush(self.svf_l[1] + f * hp_l);
        self.svf_l[0] = flush(self.svf_l[0] + f * self.svf_l[1]);

        let hp_r = car_r - self.svf_r[0] - q_inv * self.svf_r[1];
        self.svf_r[1] = flush(self.svf_r[1] + f * hp_r);
        self.svf_r[0] = flush(self.svf_r[0] + f * self.svf_r[1]);

        let sat_l = ((self.svf_l[0] + shim_l) * 1.15).tanh() * 0.84;
        let sat_r = ((self.svf_r[0] + shim_r) * 1.15).tanh() * 0.84;

        // 12 Hz DC blocker.
        let dc_c = (TAU * 12.0 * inv_rate).min(0.25);
        self.dc_l = flush(self.dc_l + dc_c * (sat_l - self.dc_l));
        self.dc_r = flush(self.dc_r + dc_c * (sat_r - self.dc_r));
        [sat_l - self.dc_l, sat_r - self.dc_r]
    }
}

impl WavePacketVoiceState {
    fn new(tone: f32) -> Self {
        let cutoff = 2.2 + (modular_bootstrap_lambda() - 2.2) * f64::from(tone);
        let curve = SpectralCurve::new(1.0, cutoff, 0.25, WP_MODES)
            .expect("valid spectral curve for wave packet voice");
        let mut ratios = [1.0; WP_MODES];
        let mut weights = [0.0; WP_MODES];
        let mut dirs_x = [0.0; WP_MODES];
        for i in 0..WP_MODES {
            ratios[i] = curve.ratios[i];
            weights[i] = curve.weights[i];
            dirs_x[i] = (std::f64::consts::TAU * i as f64 / WP_MODES as f64).cos();
        }
        Self {
            ratios,
            weights,
            dirs_x,
        }
    }

    fn sample(&self, hz: f32, max_hz: f32, motion: f32, t: f32, gated: bool) -> Stereo {
        let hz_f = f64::from(hz);
        let max_f = f64::from(max_hz);
        let t_f = f64::from(t);
        let step = 0.26 - 0.10 * f64::from(motion);
        let idx = (t_f / step).floor().max(0.0);
        if !gated && idx >= 1.0 {
            return [0.0, 0.0];
        }
        let local_t = t_f - idx * step;
        let focus = 0.035;
        let spread = (idx * 0.018).min(0.08);
        let burst_amp = (-0.32 * idx).exp();
        let sigma = 0.042 + 0.028 * f64::from(motion);
        let half_sep_over_c = 0.09 / 343.0;
        let mut l = 0.0f64;
        let mut r = 0.0f64;
        for m in 0..WP_MODES {
            let f_m = hz_f * self.ratios[m];
            if f_m >= max_f {
                continue;
            }
            let frac = (m as f64 / (WP_MODES - 1) as f64 - 0.5) * 2.0;
            let center = focus + spread * frac;
            let tau = self.dirs_x[m] * half_sep_over_c;
            let dt_l = (local_t - center) + tau;
            let dt_r = (local_t - center) - tau;
            let env_l = (-0.5 * (dt_l / sigma).powi(2)).exp();
            let env_r = (-0.5 * (dt_r / sigma).powi(2)).exp();
            let phase_off = idx * 0.85 * (m as f64).powi(2);
            let w = self.weights[m] * 3.4 * burst_amp;
            l += w * env_l * (std::f64::consts::TAU * f_m * dt_l + phase_off).cos();
            r += w * env_r * (std::f64::consts::TAU * f_m * dt_r + phase_off).cos();
        }
        [l.tanh() as f32, r.tanh() as f32]
    }
}

const CASCADE_SHELLS: usize = 16;
const CASCADE_SUB_PERIOD: usize = 8;

struct CascadeState {
    u: [Complex64; CASCADE_SHELLS],
    u_prev: [Complex64; CASCADE_SHELLS],
    phases: [f64; CASCADE_SHELLS],
    sub_count: usize,
    scratch: [[Complex64; CASCADE_SHELLS]; 5],
}

pub fn cascade_voice_bytes() -> usize {
    std::mem::size_of::<CascadeState>()
}

impl CascadeState {
    fn new(seed_phase: f32) -> Self {
        let zero = [Complex64::new(0.0, 0.0); CASCADE_SHELLS];
        let mut phases = [0.0; CASCADE_SHELLS];
        for (i, p) in phases.iter_mut().enumerate() {
            *p = (f64::from(seed_phase) + i as f64 * 0.137).fract();
        }
        Self {
            u: zero,
            u_prev: zero,
            phases,
            sub_count: CASCADE_SUB_PERIOD,
            scratch: [zero; 5],
        }
    }

    fn step_dynamics(&mut self, dt: f64, tone: f32, motion: f32, t: f32, gated: bool) {
        self.u_prev = self.u;
        let tone_f = f64::from(tone);
        let motion_f = f64::from(motion);
        let nu_high = 16.0 - 10.0 * tone_f;
        for (n, u) in self.u.iter_mut().enumerate() {
            let frac = n as f64 / (CASCADE_SHELLS - 1) as f64;
            let nu = 1.2 + nu_high * frac * frac;
            *u *= (-nu * dt).exp();
        }
        if gated {
            let phase_t = std::f64::consts::TAU * f64::from(t);
            let f0 = Complex64::new(
                2.2 * (1.0 + 0.35 * motion_f * (1.8 * phase_t).sin()),
                0.35 * motion_f,
            );
            let f1 = Complex64::new(1.35 * motion_f * (0.7 * phase_t).cos(), 0.55);
            self.u[0] += f0 * dt;
            self.u[1] += f1 * dt;
        }
        let coupling = 2.0 + 26.0 * tone_f;
        let max_g = coupling * (1.0 + 0.15 * CASCADE_SHELLS as f64);
        let substeps = ((dt * max_g * 4.0).ceil() as usize).max(1);
        let h = dt / substeps as f64;
        let half = 0.5 * h;
        let sixth = h / 6.0;
        for _ in 0..substeps {
            let [k1, k2, k3, k4, tmp] = &mut self.scratch;
            triad_rhs(&self.u, coupling, 0.35, k1);
            for i in 0..CASCADE_SHELLS {
                tmp[i] = self.u[i] + k1[i] * half;
            }
            triad_rhs(tmp, coupling, 0.35, k2);
            for i in 0..CASCADE_SHELLS {
                tmp[i] = self.u[i] + k2[i] * half;
            }
            triad_rhs(tmp, coupling, 0.35, k3);
            for i in 0..CASCADE_SHELLS {
                tmp[i] = self.u[i] + k3[i] * h;
            }
            triad_rhs(tmp, coupling, 0.35, k4);
            for i in 0..CASCADE_SHELLS {
                self.u[i] += (k1[i] + k2[i] * 2.0 + k3[i] * 2.0 + k4[i]) * sixth;
            }
        }
        let energy = 0.5 * self.u.iter().map(Complex64::norm_sqr).sum::<f64>();
        const CAP: f64 = 3.5;
        if energy > CAP {
            let scale = (CAP / energy).sqrt();
            for u in &mut self.u {
                *u *= scale;
            }
        }
    }

    fn next(
        &mut self,
        hz: f32,
        inv_rate: f32,
        max_hz: f32,
        controls: [f32; 2],
        t: f32,
        gated: bool,
    ) -> Stereo {
        let [tone, motion] = controls;
        let inv_rate_f = f64::from(inv_rate);
        if self.sub_count >= CASCADE_SUB_PERIOD {
            self.sub_count = 0;
            self.step_dynamics(
                CASCADE_SUB_PERIOD as f64 * inv_rate_f,
                tone,
                motion,
                t,
                gated,
            );
        }
        self.sub_count += 1;
        let alpha = self.sub_count as f64 / CASCADE_SUB_PERIOD as f64;
        let hz_f = f64::from(hz);
        let max_f = f64::from(max_hz);
        let mut mix = [0.0f64; 2];
        let norm = 0.42;
        let side_weight = 0.72 - 0.35 * f64::from(motion);
        for n in 0..CASCADE_SHELLS {
            let shell_hz = hz_f * (n + 1) as f64;
            let phase = self.phases[n];
            self.phases[n] = (phase + shell_hz * inv_rate_f).fract();
            if shell_hz < max_f {
                let u_interp = self.u_prev[n] + (self.u[n] - self.u_prev[n]) * alpha;
                let s = (u_interp * Complex64::from_polar(1.0, std::f64::consts::TAU * phase)).re
                    * norm;
                if n % 2 == 0 {
                    mix[0] += s;
                    mix[1] += side_weight * s;
                } else {
                    mix[0] += side_weight * s;
                    mix[1] += s;
                }
            }
        }
        let soft = |x: f64| (x / (1.0 + 0.25 * x.abs())) as f32;
        [soft(mix[0]), soft(mix[1])]
    }
}

impl Voice {
    pub fn new(
        instrument: Instrument,
        rate: u32,
        hz: f32,
        start: usize,
        gate: usize,
        velocity: u8,
        seed: u64,
    ) -> Self {
        let sr = rate as f32;
        let kind = instrument.kind;
        // The pitch guard is shared by kernels; near-Nyquist fundamentals are silenced by the renderer.
        let max_hz = sr * 0.45;
        let hz = hz.min(max_hz);
        let mut rng = Rng::new(seed);
        let seed_phase = rng.unit();
        let mut partials = [Resonator::default(); 12];
        if kind == Kind::Additive {
            for (i, r) in partials.iter_mut().enumerate() {
                let harmonic = (i % 6 + 1) as f32;
                let detune = if i < 6 { 0.998 } else { 1.0022 };
                *r = Resonator::new(
                    hz * harmonic * detune,
                    sr,
                    0.034,
                    seed_phase + harmonic * 0.237,
                );
            }
        }
        if kind == Kind::Modal {
            for (i, ratio) in [1.0, 2.011, 2.764, 4.09, 5.44, 7.33]
                .into_iter()
                .enumerate()
            {
                partials[i] = Resonator::new(hz * ratio, sr, 1.9 + i as f32 * 2.6, 0.0);
            }
        }
        if kind == Kind::Crash {
            let base = 390.0 + instrument.tone * 190.0;
            for (i, ratio) in [1.0, 1.342, 1.718, 2.241, 2.863, 3.619]
                .into_iter()
                .enumerate()
            {
                partials[i] = Resonator::new(
                    base * ratio,
                    sr,
                    1.8 + i as f32 * 0.45,
                    seed_phase + i as f32 * 0.19,
                );
            }
        }
        let guide = (kind == Kind::Waveguide).then(|| Guide::new(sr, hz, instrument, &mut rng));
        let hyper_glass = (kind == Kind::HyperGlass).then(|| Box::new(HyperGlassState::new(&mut rng)));
        let prism_pluck = (kind == Kind::PrismPluck).then(|| Box::new(PrismPluckState::new(&mut rng)));
        let coefficient = match kind {
            Kind::Bass => [
                pole(260.0 + instrument.tone * 1_260.0, sr),
                pole(85.0, sr),
                0.0,
            ],
            Kind::GrandPiano => [pole(2400.0, sr), 0.0, 0.0],
            Kind::Snare => [pole(950.0, sr), pole(5500.0, sr), 0.0],
            Kind::Hat => [pole(5300.0 + instrument.tone * 2100.0, sr), 0.0, 0.0],
            Kind::Swell => [pole(260.0, sr), pole(5700.0, sr), 0.0],
            Kind::Crash => [
                pole(2600.0 + instrument.tone * 1400.0, sr),
                pole(10500.0, sr),
                0.0,
            ],
            Kind::PunchKick => [pole(1800.0, sr), 0.0, 0.0],
            Kind::CrispSnare => [pole(700.0, sr), pole(7500.0, sr), 0.0],
            Kind::GatedSnare => [pole(520.0, sr), pole(6800.0, sr), 0.0],
            Kind::SubBoom => [pole(1400.0, sr), 0.0, 0.0],
            _ => [0.0; 3],
        };
        let (decay_a, decay_b) = match kind {
            Kind::Kick => (11.0, 260.0),
            Kind::Snare => (26.0, 16.5),
            Kind::Hat => (41.0, 5.0),
            Kind::Crash => (1.55, 7.2),
            _ => (0.0, 0.0),
        };
        Self {
            instrument,
            end: gate + (instrument.release_s * sr).ceil() as usize,
            start,
            gate,
            attack: (instrument.attack_s * sr).min(((gate - start) as f32 * 0.6).max(1.0)),
            rate: sr,
            inverse_rate: 1.0 / sr,
            max_hz,
            amplitude: (f32::from(velocity) / 127.0).powf(if kind == Kind::ConcertGrand {
                0.68
            } else {
                1.35
            }),
            hz,
            glide_cents: 0.0,
            glide_frames: 0.0,
            band: WaveBank::band(hz * 1.01),
            seed_phase,
            phase: [0.0, seed_phase, 0.0],
            filter: [0.0; 3],
            coefficient,
            sweep: 1.0,
            sweep_decay: (-42.0 / sr).exp(),
            decay: [1.0; 2],
            decay_coeff: [(-decay_a / sr).exp(), (-decay_b / sr).exp()],
            rng,
            partials,
            guide,
            formants: if kind == Kind::Formant {
                let scale = 0.80 + 0.4 * instrument.tone;
                [460.0, 880.0, 750.0, 1840.0].map(|f| Bandpass::new(f * scale, 3.2, sr))
            } else if kind == Kind::AirChoir {
                let scale = 0.78 + 0.44 * instrument.tone;
                [560.0, 1020.0, 2320.0, 3100.0].map(|f| Bandpass::new(f * scale, 3.6, sr))
            } else {
                [Bandpass::default(); 4]
            },
            orbit: (kind == Kind::Orbit).then(|| orbit_tables(sr, hz)),
            cascade: (kind == Kind::Cascade).then(|| Box::new(CascadeState::new(seed_phase))),
            reese: (kind == Kind::Reese).then(|| Box::new(ReeseState::new(seed_phase))),
            spectral_pad: (kind == Kind::SpectralPad)
                .then(|| Box::new(SpectralPadState::new(seed_phase))),
            wave_packet: (kind == Kind::WavePacket)
                .then(|| Box::new(WavePacketVoiceState::new(instrument.tone))),
            analog_brass: (kind == Kind::AnalogBrass)
                .then(|| Box::new(AnalogBrassState::new(seed_phase))),
            pulse_bass: (kind == Kind::PulseBass)
                .then(|| Box::new(PulseBassState::new(seed_phase))),
            hyper_glass,
            prism_pluck,
            piano: (kind == Kind::GrandPiano)
                .then(|| Box::new(keyboards::Piano::new(sr, hz, velocity, instrument.motion))),
            concert: (kind == Kind::ConcertGrand).then(|| {
                Box::new(concert::ConcertGrand::new(
                    hz,
                    sr,
                    velocity,
                    instrument.piano_model.unwrap_or_default(),
                ))
            }),
            flue: (kind == Kind::FlueOrgan).then(|| Box::new(flue::Flue::new(sr, hz, seed_phase))),
        }
    }

    pub fn with_glide(mut self, glide_cents: i16, glide_ms: u16) -> Self {
        if glide_cents != 0 {
            let peak_hz =
                (self.hz * 2.0f32.powf(f32::from(glide_cents).max(0.0) / 1200.0)).min(self.max_hz);
            if self.instrument.kind == Kind::Orbit {
                self.orbit = Some(orbit_tables(self.rate, peak_hz));
            }
            if self.instrument.kind == Kind::Neural {
                self.band = WaveBank::band(peak_hz * 1.01);
            }
            self.glide_cents = f32::from(glide_cents);
            self.glide_frames = f32::from(glide_ms) * self.rate * 0.001;
        }
        self
    }

    #[inline]
    fn advance(&mut self, index: usize, hz: f32) -> f32 {
        let phase = self.phase[index];
        let next = phase + hz * self.inverse_rate;
        self.phase[index] = next - next.floor();
        phase
    }

    #[inline]
    fn lowpass(&mut self, index: usize, signal: f32) -> f32 {
        self.filter[index] += self.coefficient[index] * (signal - self.filter[index]);
        self.filter[index]
    }

    #[inline]
    fn decay(&mut self, i: usize) -> f32 {
        let x = self.decay[i];
        self.decay[i] *= self.decay_coeff[i];
        x
    }

    pub fn render(
        &mut self,
        start: usize,
        out: &mut [Stereo],
        gain: Stereo,
        bank: Option<&WaveBank>,
    ) {
        self.render_controlled(start, out, gain, bank, None);
    }

    pub fn render_controlled(
        &mut self,
        start: usize,
        out: &mut [Stereo],
        gain: Stereo,
        bank: Option<&WaveBank>,
        controls: Option<(&[f32], &[f32])>,
    ) {
        let lo = start.max(self.start);
        let hi = (start + out.len()).min(self.end);
        let gate_len = (self.gate - self.start) as f32;
        for sample in lo..hi {
            let rel = sample - start;
            let tone = controls.map_or(self.instrument.tone, |(t, _)| t[rel]);
            let motion = controls.map_or(self.instrument.motion, |(_, m)| m[rel]);
            let age = (sample - self.start) as f32;
            let attack = smooth((age + 1.0) / self.attack);
            let release = if sample >= self.gate {
                let progress = (self.end - sample - 1) as f32 / (self.end - self.gate) as f32;
                progress * progress
            } else {
                1.0
            };
            let env = attack * release * self.amplitude;
            let t = age * self.inverse_rate;
            let hz = if self.glide_cents != 0.0 {
                let span = if self.glide_frames > 0.0 {
                    self.glide_frames
                } else {
                    gate_len
                };
                let u = smooth(age / span);
                let cents = self.glide_cents * (1.0 - u);
                (self.hz * 2.0f32.powf(cents / 1200.0)).min(self.max_hz)
            } else {
                self.hz
            };
            let sound = match self.instrument.kind {
                Kind::Formant => {
                    let vibrato = 1.0 + 0.0027 * motion * smooth(t * 3.0) * wave(t * 4.8);
                    let fhz = hz * vibrato;
                    let p = self.advance(0, fhz);
                    let source = 2.0 * p - 1.0 - poly_blep(p, fhz * self.inverse_rate)
                        + 0.024 * self.rng.signed();
                    let [a, b, c, d] = self.formants.each_mut().map(|f| f.next(source));
                    let opening = (tone * 0.40
                        + motion
                            * (0.5 * smooth(t * 2.5) + 0.13 * wave(t * 0.8 + self.seed_phase)))
                    .clamp(0.0, 1.0);
                    let dark = a + 0.72 * b;
                    let bright = c + 0.82 * d;
                    let mid = 0.18 * wave(p) + 1.15 * (dark + (bright - dark) * opening);
                    [mid + 0.10 * d, mid - 0.10 * d]
                }
                Kind::CrossPm => {
                    let p = self.advance(0, hz);
                    let ratio = 1.0 + 1.018 * tone;
                    let q = self.advance(1, hz * ratio);
                    let index = motion
                        * (0.07 + 0.26 / (1.0 + 5.0 * t))
                        * (1.0 - hz * self.inverse_rate * ratio * 2.0).max(0.0);
                    let modulator = wave(q + index * self.filter[0]);
                    let carrier = wave(p + index * modulator);
                    self.filter[0] = carrier;
                    [
                        0.61 * carrier + 0.15 * modulator,
                        0.64 * carrier - 0.10 * modulator,
                    ]
                }
                Kind::Orbit => {
                    let phase = f64::from(self.advance(0, hz));
                    let tables = self.orbit.expect("prepared orbit tables");
                    let x = tables[0].point(phase) as f32;
                    let y = tables[1].point(phase) as f32;
                    let z = tables[2].point(phase) as f32;
                    let turn = tone
                        + motion
                            * (0.43 * smooth(t * 7.0) + 0.22 * wave(t * 1.7 + self.seed_phase));
                    let (s, c) = (turn * PI).sin_cos();
                    let mid = 0.69 * (x * c + y * s);
                    let side = motion * (0.25 * z + 0.15 * (y * c - x * s));
                    [mid + side, mid - side]
                }
                Kind::Neural => {
                    let control = (tone
                        + motion
                            * (0.22 * wave(t * 0.83 + self.seed_phase) + 0.15 * smooth(t * 4.0)))
                    .clamp(0.0, 1.0);
                    let vibrato = 1.0 + 0.0018 * smooth(t * 4.0) * wave(t * 5.1);
                    let a = self.advance(0, hz * vibrato * 0.999);
                    let b = self.advance(1, hz * vibrato * 1.001);
                    let bank = bank.expect("prepared neural bank");
                    [
                        0.63 * bank.sample(self.band, a, control) + 0.13 * wave(a),
                        0.63 * bank.sample(self.band, b, control) + 0.13 * wave(a),
                    ]
                }
                Kind::Additive => {
                    let mut stereo = [0.0; 2];
                    let drift = 0.5 + 0.5 * wave(t * 0.32 + self.seed_phase);
                    let tilt = tone * (0.68 + motion * drift * 0.55);
                    let weights = [0.58, 0.23, 0.16, 0.11, 0.066, 0.042];
                    for (i, resonator) in self.partials.iter_mut().enumerate() {
                        let amp = weights[i % 6] * if i % 6 > 1 { tilt } else { 1.0 };
                        stereo[i / 6] += amp * resonator.next();
                    }
                    [
                        0.83 * stereo[0] + 0.17 * stereo[1],
                        0.83 * stereo[1] + 0.17 * stereo[0],
                    ]
                }
                Kind::Bass => {
                    let p = self.advance(0, hz);
                    let dt = hz * self.inverse_rate;
                    let saw = 2.0 * p - 1.0 - poly_blep(p, dt);
                    let body = if controls.is_some() {
                        let c0 = pole(260.0 + tone * 1_260.0, self.rate);
                        self.filter[0] += c0 * (saw - self.filter[0]);
                        self.filter[0]
                    } else {
                        self.lowpass(0, saw)
                    };
                    let low = self.lowpass(1, body);
                    let growl = body - 0.54 * low;
                    let x = 0.62 * wave(p) + (0.44 + 0.49 * tone) * growl;
                    [x, x]
                }
                Kind::Waveguide => {
                    let x = self.guide.as_mut().expect("prepared waveguide").next();
                    let p = self.advance(0, self.hz);
                    let body = 0.17 * wave(p) / (1.0 + t * 12.0);
                    [0.70 * x + body, 0.70 * x + body]
                }
                Kind::Modal => {
                    let mut stereo = [0.0; 2];
                    for (i, r) in self.partials[..6].iter_mut().enumerate() {
                        let x = r.next() * [0.42, 0.17, 0.14, 0.10, 0.071, 0.042][i];
                        stereo[0] += if i % 2 == 0 { x } else { x * 0.78 };
                        stereo[1] += if i % 2 == 1 { x } else { x * 0.80 };
                    }
                    stereo
                }
                Kind::Kick => {
                    let p =
                        self.advance(0, 49.0 + (81.0 + self.instrument.tone * 72.0) * self.sweep);
                    self.sweep *= self.sweep_decay;
                    let body = wave(p) * self.decay(0);
                    let click = self.rng.signed() * self.decay(1);
                    let x = 0.94 * body + 0.13 * click;
                    [x, x]
                }
                Kind::Snare => {
                    let noise = self.rng.signed();
                    let low = self.lowpass(0, noise);
                    let band = self.lowpass(1, noise - low);
                    let a = self.advance(0, 177.0);
                    let b = self.advance(1, 333.0);
                    let x = (0.46 * wave(a) + 0.15 * wave(b)) * self.decay(0)
                        + band * self.decay(1) * 0.76;
                    [x, x]
                }
                Kind::Hat => {
                    let noise = self.rng.signed();
                    let high = noise - self.lowpass(0, noise);
                    let metal = (wave(self.advance(
                        0,
                        (4773.0 * self.inverse_rate).min(0.41) / self.inverse_rate,
                    )) >= 0.0)
                        != (wave(self.advance(
                            1,
                            (3371.0 * self.inverse_rate).min(0.37) / self.inverse_rate,
                        )) >= 0.0);
                    let x = (0.73 * high + if metal { 0.09 } else { -0.09 }) * self.decay(0);
                    [x, x]
                }
                Kind::Swell => {
                    let progress = smooth(age / gate_len);
                    let noise = self.rng.signed();
                    let dark = self.lowpass(0, noise);
                    let bright = self.lowpass(1, noise);
                    let sweep = 0.52 * wave(self.advance(0, self.hz * (1.0 + 0.75 * progress)));
                    let trem = 0.74 + 0.26 * wave(t * (0.9 + progress * 5.0));
                    let level = progress * trem;
                    [
                        level * (dark + bright * progress + sweep),
                        level * (dark + bright * progress - sweep * 0.74),
                    ]
                }
                Kind::Crash => {
                    let noise = self.rng.signed();
                    let high = noise - self.lowpass(0, noise);
                    let shaped = self.lowpass(1, high);
                    let body_env = 0.42 * self.decay(0) + 0.58 * self.decay(1);
                    let shimmer = 0.85 + 0.15 * motion * wave(t * 3.7 + self.seed_phase);
                    let weights = [0.16, 0.14, 0.12, 0.10, 0.08, 0.06];
                    let mut metal = [0.0; 2];
                    for (i, r) in self.partials[..6].iter_mut().enumerate() {
                        let x = r.next() * weights[i];
                        metal[0] += if i % 2 == 0 { x } else { x * 0.72 };
                        metal[1] += if i % 2 == 1 { x } else { x * 0.72 };
                    }
                    [
                        (0.56 * shaped * body_env + metal[0]) * shimmer,
                        (0.56 * shaped * body_env + metal[1]) * shimmer,
                    ]
                }
                Kind::Riser => {
                    let u = (age / gate_len).clamp(0.0, 1.0);
                    let curve = u * u;
                    let sweep_hz = (hz * 2.0f32.powf((1.0 + tone) * curve)).min(self.max_hz);
                    let p1 = self.advance(0, sweep_hz * 0.996);
                    let p2 = self.advance(1, sweep_hz * 1.004);
                    let saw1 = 2.0 * p1 - 1.0 - poly_blep(p1, sweep_hz * 0.996 * self.inverse_rate);
                    let saw2 = 2.0 * p2 - 1.0 - poly_blep(p2, sweep_hz * 1.004 * self.inverse_rate);
                    let cutoff = (260.0 * 24.0f32.powf(curve)).min(self.max_hz * 0.40);
                    let f = (TAU * cutoff * self.inverse_rate).min(0.85);
                    let q_inv = 0.55;
                    let noise = self.rng.signed();
                    let hp = noise - self.filter[0] - q_inv * self.filter[1];
                    self.filter[1] += f * hp;
                    self.filter[0] += f * self.filter[1];
                    let whoosh = self.filter[1];
                    let trem = 1.0 - motion * 0.35 * (0.5 - 0.5 * wave(t * (2.0 + 14.0 * curve)));
                    let amp = smooth(u) * trem;
                    [
                        amp * (0.36 * saw1 + 0.24 * saw2 + 0.52 * whoosh),
                        amp * (0.24 * saw1 + 0.36 * saw2 + 0.52 * whoosh),
                    ]
                }
                Kind::Cascade => self.cascade.as_mut().expect("prepared cascade state").next(
                    hz,
                    self.inverse_rate,
                    self.max_hz,
                    [tone, motion],
                    t,
                    sample < self.gate,
                ),
                Kind::Reese => self.reese.as_mut().expect("prepared reese state").next(
                    hz,
                    self.inverse_rate,
                    self.max_hz,
                    [tone, motion],
                    t,
                ),
                Kind::PunchKick => {
                    let f_inst =
                        45.0 + 260.0 * (-t * 65.0).exp() + (42.0 + 40.0 * tone) * (-t * 14.0).exp();
                    let p = self.advance(0, f_inst);
                    let body_env = (-t * (10.5 - 4.0 * motion)).exp();
                    let body = (wave(p) * body_env * (1.25 + 1.3 * tone)).tanh() * 0.82;
                    let n = self.rng.signed();
                    let click_hp = n - self.lowpass(0, n);
                    let click = click_hp * (-t * 260.0).exp() * (0.30 + 0.25 * tone);
                    let out = body + click;
                    [out, out]
                }
                Kind::CrispSnare => {
                    let p0 = self.advance(0, 185.0 + 110.0 * (-t * 48.0).exp());
                    let p1 = self.advance(1, 318.0);
                    let shell =
                        0.48 * wave(p0) * (-t * 32.0).exp() + 0.16 * wave(p1) * (-t * 24.0).exp();
                    let n = self.rng.signed();
                    let hp = n - self.lowpass(0, n);
                    let band = self.lowpass(1, hp);
                    let flam = (-t * 240.0).exp()
                        + if t >= 0.009 {
                            0.72 * (-(t - 0.009) * 240.0).exp()
                        } else {
                            0.0
                        }
                        + if t >= 0.018 {
                            0.52 * (-(t - 0.018) * 220.0).exp()
                        } else {
                            0.0
                        };
                    let tail = (-t * (13.0 - 4.5 * motion)).exp();
                    let wire = band * (0.45 * flam + 0.58 * tail) * (0.75 + 0.45 * tone);
                    let l = ((shell + wire + 0.10 * hp * flam) * 1.25).tanh() * 0.84;
                    let r = ((shell + wire - 0.10 * hp * flam) * 1.25).tanh() * 0.84;
                    [l, r]
                }
                Kind::SpectralPad => self
                    .spectral_pad
                    .as_mut()
                    .expect("prepared spectral pad state")
                    .next(hz, self.inverse_rate, self.max_hz, [tone, motion], t),
                Kind::WavePacket => self
                    .wave_packet
                    .as_ref()
                    .expect("prepared wave packet state")
                    .sample(hz, self.max_hz, motion, t, sample < self.gate),
                Kind::AnalogBrass => self
                    .analog_brass
                    .as_mut()
                    .expect("prepared analog brass state")
                    .next(
                        hz,
                        self.inverse_rate,
                        self.max_hz,
                        [tone, motion],
                        t,
                        self.amplitude,
                    ),
                Kind::PulseBass => self
                    .pulse_bass
                    .as_mut()
                    .expect("prepared pulse bass state")
                    .next(hz, self.inverse_rate, self.max_hz, [tone, motion], t),
                Kind::HyperGlass => self
                    .hyper_glass
                    .as_mut()
                    .expect("prepared hyper glass state")
                    .next(hz, self.inverse_rate, self.max_hz, [tone, motion], t),
                Kind::PrismPluck => self
                    .prism_pluck
                    .as_mut()
                    .expect("prepared prism pluck state")
                    .next(
                        hz,
                        self.inverse_rate,
                        self.max_hz,
                        [tone, motion],
                        t,
                        self.amplitude,
                        sample < self.gate,
                    ),
                Kind::GatedSnare => {
                    let p0 = self.advance(0, 178.0 + 130.0 * (-t * 52.0).exp());
                    let p1 = self.advance(1, 312.0);
                    let shell =
                        0.46 * wave(p0) * (-t * 30.0).exp() + 0.16 * wave(p1) * (-t * 24.0).exp();
                    let n = self.rng.signed();
                    let hp = n - self.lowpass(0, n);
                    let band = self.lowpass(1, hp);
                    let clap_l = (-t * 210.0).exp()
                        + if t >= 0.008 {
                            0.74 * (-(t - 0.008) * 210.0).exp()
                        } else {
                            0.0
                        }
                        + if t >= 0.017 {
                            0.58 * (-(t - 0.017) * 200.0).exp()
                        } else {
                            0.0
                        };
                    let clap_r = (-t * 210.0).exp()
                        + if t >= 0.011 {
                            0.74 * (-(t - 0.011) * 210.0).exp()
                        } else {
                            0.0
                        }
                        + if t >= 0.022 {
                            0.58 * (-(t - 0.022) * 200.0).exp()
                        } else {
                            0.0
                        };
                    // Nonlinear 80s gated plateau: holds body energy then shuts off cleanly.
                    let gate_hold = 0.17 + 0.09 * motion;
                    let gate_env = if t < gate_hold {
                        0.88 + 0.12 * (1.0 - t / gate_hold)
                    } else {
                        (-(t - gate_hold) * 48.0).exp()
                    };
                    let noise_weight = 0.62 + 0.35 * tone;
                    let l = ((shell + band * noise_weight * (0.42 * clap_l + 0.56 * gate_env))
                        * 1.28)
                        .tanh()
                        * 0.85;
                    let r = ((shell + band * noise_weight * (0.42 * clap_r + 0.56 * gate_env))
                        * 1.28)
                        .tanh()
                        * 0.85;
                    [l, r]
                }
                Kind::AirChoir => {
                    let vib_onset = smooth(((t - 0.16).max(0.0)) * 2.5);
                    let vib = 1.0 + 0.0032 * motion * vib_onset * wave(t * 5.2);
                    let f0 = hz * vib * 0.995;
                    let f1 = hz * vib;
                    let f2 = hz * vib * 1.005;
                    let p0 = self.advance(0, f0);
                    let p1 = self.advance(1, f1);
                    let p2 = self.advance(2, f2);
                    let saw = |p: f32, f: f32| 2.0 * p - 1.0 - poly_blep(p, f * self.inverse_rate);
                    let breath = 0.045 * self.rng.signed();
                    let src_l =
                        0.45 * saw(p0, f0) + 0.35 * saw(p1, f1) + 0.20 * saw(p2, f2) + breath;
                    let src_r =
                        0.20 * saw(p0, f0) + 0.35 * saw(p1, f1) + 0.45 * saw(p2, f2) - breath;
                    let [a, b, c, d] = self
                        .formants
                        .each_mut()
                        .map(|flt| flt.next(0.5 * (src_l + src_r)));
                    let morph = (tone * 0.45
                        + motion
                            * (0.40 * smooth(t * 2.0) + 0.15 * wave(t * 0.38 + self.seed_phase)))
                    .clamp(0.0, 1.0);
                    let oo = a + 0.55 * b;
                    let ah = 0.75 * b + 0.90 * c + 0.45 * d;
                    let body = 0.22 * wave(p1) + 1.05 * (oo + (ah - oo) * morph);
                    let stereo = 0.16 * (src_l - src_r) + 0.10 * c;
                    [body + stereo, body - stereo]
                }
                Kind::SubBoom => {
                    let f_sub = 33.0 + 68.0 * (-t * 28.0).exp() + 18.0 * (-t * 6.5).exp();
                    let p0 = self.advance(0, f_sub);
                    let p1 = self.advance(1, 105.0 + 40.0 * (-t * 22.0).exp());
                    let p2 = self.advance(2, 156.0);
                    let sub_env = (-t * (1.7 - 0.6 * motion)).exp();
                    let sub = (wave(p0) * (1.2 + 0.8 * tone)).tanh() * sub_env * 0.84;
                    let shell = (0.34 * wave(p1) + 0.16 * wave(p2)) * (-t * 14.0).exp();
                    let n = self.rng.signed();
                    let low_air = self.lowpass(0, n) * (-t * 8.5).exp() * (0.28 + 0.22 * tone);
                    [sub + shell + low_air, sub + shell - low_air * 0.65]
                }
                Kind::TunedDrop => {
                    let fall = 1.0 - smooth(t / (0.25 + 1.15 * motion));
                    let f = (hz * (1.0 + 0.85 * fall)).min(self.max_hz);
                    let phase = self.advance(0, f);
                    let body = 0.73 * wave(phase);
                    let edge = if 2.0 * f < self.max_hz {
                        (0.07 + 0.20 * tone) * (0.42 + 0.58 * fall) * wave(2.0 * phase)
                    } else {
                        0.0
                    };
                    let bloom = smooth(t * 4.0);
                    let contour = (0.64 + 0.36 * bloom) * (1.0 - 0.54 * smooth(age / gate_len));
                    [(body + edge) * contour; 2]
                }
                Kind::FlueOrgan => {
                    let air = self.rng.signed();
                    self.flue.as_mut().expect("prepared flue state").process(
                        hz,
                        sample < self.gate,
                        tone,
                        motion,
                        air,
                    )
                }
                Kind::PipeOrgan => {
                    let phase = self.advance(0, hz * 0.25);
                    keyboards::organ(phase, hz, self.max_hz, t, tone, motion)
                }
                Kind::ConcertGrand => self
                    .concert
                    .as_mut()
                    .expect("prepared concert piano")
                    .process(hz, self.inverse_rate, self.max_hz, tone),
                Kind::GrandPiano => {
                    let mut x = self.piano.as_mut().expect("prepared piano state").process(
                        hz,
                        self.inverse_rate,
                        self.max_hz,
                        tone,
                        self.amplitude,
                    );
                    if t < 0.036 {
                        let hit = self.rng.signed();
                        let strike = self.lowpass(0, hit)
                            * (1.0 - smooth(t / 0.036))
                            * (0.09 + 0.17 * self.amplitude)
                            * (0.55 + 0.45 * tone);
                        x[0] += strike;
                        x[1] += strike;
                    }
                    x
                }
                Kind::Rumble => {
                    let phase = self.advance(0, hz);
                    let grow = smooth(t * 0.45);
                    let drift = wave(t * (0.11 + 0.19 * motion) + self.seed_phase);
                    let center = 115.0 + 180.0 * tone + 65.0 * motion * drift;
                    let spread = 38.0 + 65.0 * tone;
                    let mut mid = 0.69 * wave(phase);
                    let mut side = 0.0;
                    for harmonic in 2..=8 {
                        let n = harmonic as f32;
                        let f = hz * n;
                        if f >= self.max_hz {
                            break;
                        }
                        let distance = (f - center) / spread;
                        let weight = (0.10 + 0.34 * tone) * grow / (1.0 + distance * distance) / n;
                        mid += weight * wave(phase * n);
                        if f >= 120.0 {
                            side += weight * 0.22 * motion * wave(phase * n + 0.25);
                        }
                    }
                    [mid + side, mid - side]
                }
            };
            let frame = &mut out[rel];
            frame[0] += sound[0] * gain[0] * env;
            frame[1] += sound[1] * gain[1] * env;
        }
    }
}

#[inline]
fn flush(x: f32) -> f32 {
    if x.abs() < 1e-20 {
        0.0
    } else {
        x
    }
}

struct Allpass {
    buf: Vec<f32>,
    cursor: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(8)],
            cursor: 0,
        }
    }

    #[inline]
    fn next(&mut self, input: f32) -> f32 {
        let buf = self.buf[self.cursor];
        let v = input - 0.52 * buf;
        let out = buf + 0.52 * v;
        self.buf[self.cursor] = flush(v);
        self.cursor += 1;
        if self.cursor == self.buf.len() {
            self.cursor = 0;
        }
        out
    }
}

/// 4-channel Hadamard FDN stereo plate/hall reverb with input highpass and per-line damping.
pub struct Reverb {
    hpf_coeff: f32,
    hpf_state: [f32; 2],
    diffusers: [[Allpass; 2]; 2],
    lines: [Vec<f32>; 4],
    cursors: [usize; 4],
    decay: [f32; 4],
    damp_coeff: f32,
    damp_state: [f32; 4],
}

impl Reverb {
    pub fn new(rate: u32) -> Self {
        Self::with_shape(rate, None, None, None)
    }

    pub(crate) fn with_shape(
        rate: u32,
        decay_s: Option<f32>,
        damping_hz: Option<f32>,
        low_cut_hz: Option<f32>,
    ) -> Self {
        let sr = rate as f32;
        let scale = sr / 48_000.0;
        let scaled = |base: f32, min: usize| ((base * scale).round() as usize).max(min);
        let diffusers = [
            [
                Allpass::new(scaled(211.0, 8)),
                Allpass::new(scaled(337.0, 8)),
            ],
            [
                Allpass::new(scaled(229.0, 8)),
                Allpass::new(scaled(353.0, 8)),
            ],
        ];
        let lengths = [
            scaled(1499.0, 16),
            scaled(1907.0, 16),
            scaled(2381.0, 16),
            scaled(2953.0, 16),
        ];
        let decay =
            lengths.map(|len| 10f32.powf(-3.0 * len as f32 / (sr * decay_s.unwrap_or(2.1))));
        let lines = lengths.map(|len| vec![0.0; len]);
        Self {
            hpf_coeff: pole(low_cut_hz.unwrap_or(160.0), sr),
            hpf_state: [0.0; 2],
            diffusers,
            lines,
            cursors: [0; 4],
            decay,
            damp_coeff: pole(damping_hz.unwrap_or(4200.0), sr),
            damp_state: [0.0; 4],
        }
    }

    pub fn memory_bytes(&self) -> usize {
        let buf_floats: usize = self
            .lines
            .iter()
            .map(Vec::len)
            .chain(self.diffusers.iter().flatten().map(|a| a.buf.len()))
            .sum();
        std::mem::size_of::<Self>() + buf_floats * std::mem::size_of::<f32>()
    }

    pub fn process(&mut self, input: &[Stereo], out: &mut [Stereo]) {
        for (x, dst) in input.iter().zip(out.iter_mut()) {
            self.hpf_state[0] += self.hpf_coeff * (x[0] - self.hpf_state[0]);
            self.hpf_state[1] += self.hpf_coeff * (x[1] - self.hpf_state[1]);
            let hp_l = x[0] - self.hpf_state[0];
            let hp_r = x[1] - self.hpf_state[1];
            let ap_l = self.diffusers[0][0].next(hp_l);
            let ap_l = self.diffusers[0][1].next(ap_l);
            let ap_r = self.diffusers[1][0].next(hp_r);
            let ap_r = self.diffusers[1][1].next(ap_r);

            let mut y = [0.0; 4];
            for i in 0..4 {
                let d = self.lines[i][self.cursors[i]];
                self.damp_state[i] += self.damp_coeff * (d - self.damp_state[i]);
                y[i] = self.damp_state[i] * self.decay[i];
            }

            let s0 = y[0] + y[1];
            let d0 = y[0] - y[1];
            let s1 = y[2] + y[3];
            let d1 = y[2] - y[3];
            let m = [
                0.5 * (s0 + s1),
                0.5 * (d0 + d1),
                0.5 * (s0 - s1),
                0.5 * (d0 - d1),
            ];
            let inject = [
                m[0] + ap_l * 0.5,
                m[1] + ap_r * 0.5,
                m[2] - ap_l * 0.5,
                m[3] - ap_r * 0.5,
            ];
            for i in 0..4 {
                self.lines[i][self.cursors[i]] = flush(inject[i]);
                self.cursors[i] += 1;
                if self.cursors[i] == self.lines[i].len() {
                    self.cursors[i] = 0;
                }
            }

            dst[0] = 0.45 * (y[0] + y[2]) + 0.18 * (y[1] - y[3]);
            dst[1] = 0.45 * (y[1] + y[3]) + 0.18 * (y[2] - y[0]);
        }
    }
}

#[inline]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

pub fn pan(gain: f32, pan: f32) -> Stereo {
    let angle = (pan + 1.0) * PI * 0.25;
    [angle.cos() * gain, angle.sin() * gain]
}

#[inline]
fn fractional_delay_taps(cursor: usize, len: usize, delay: usize) -> (usize, usize) {
    // Delay is clamped to 1..=len-3, so both taps need at most one wrap.
    let current = if cursor >= delay {
        cursor - delay
    } else {
        cursor + len - delay
    };
    let previous = if current == 0 { len - 1 } else { current - 1 };
    (current, previous)
}

/// 2nd-order Butterworth stereo highpass filter (`12 dB/oct`) for track low-cut carving.
pub struct TrackHpf {
    f: f32,
    lp: [f32; 2],
    bp: [f32; 2],
}

impl TrackHpf {
    pub fn new(hz: f32, rate: u32) -> Self {
        let sr = rate as f32;
        let cut = hz.clamp(20.0, (sr * 0.42).min(2000.0));
        Self {
            f: (TAU * cut / sr).min(0.85),
            lp: [0.0; 2],
            bp: [0.0; 2],
        }
    }

    #[inline]
    pub fn process(&mut self, sample: &mut Stereo) {
        const Q_INV: f32 = std::f32::consts::SQRT_2;
        for ch in 0..2 {
            let hp = sample[ch] - self.lp[ch] - Q_INV * self.bp[ch];
            self.bp[ch] = flush(self.bp[ch] + self.f * hp);
            self.lp[ch] = flush(self.lp[ch] + self.f * self.bp[ch]);
            sample[ch] = hp;
        }
    }

    pub(crate) fn set_hz(&mut self, hz: f32, rate: u32) {
        let sr = rate as f32;
        let cut = hz.clamp(20.0, (sr * 0.42).min(2000.0));
        self.f = (TAU * cut / sr).min(0.85);
    }

    pub(crate) fn snapshot_json(&self) -> serde_json::Value {
        use crate::modular::contract::{f32_bits, f32_vec_bits};
        serde_json::json!({
            "f_bits": f32_bits(self.f),
            "lp_bits": f32_vec_bits(&self.lp),
            "bp_bits": f32_vec_bits(&self.bp),
        })
    }

    pub(crate) fn restore_json(&mut self, v: &serde_json::Value) -> Result<()> {
        use crate::modular::contract::{f32_from_bits_field, f32_vec_from_bits_field};
        self.f = f32_from_bits_field(v, "f_bits")?;
        let lp = f32_vec_from_bits_field(v, "lp_bits")?;
        let bp = f32_vec_from_bits_field(v, "bp_bits")?;
        require(lp.len() == 2 && bp.len() == 2, "invalid TrackHpf state")?;
        self.lp = [lp[0], lp[1]];
        self.bp = [bp[0], bp[1]];
        Ok(())
    }
}

/// Analog BBD-style dual-LFO quadrature modulated stereo ensemble chorus.
pub struct Chorus {
    buf: Vec<Stereo>,
    cursor: usize,
    rate: f32,
    amount: f32,
    phase: [f32; 2],
}

impl Chorus {
    pub fn new(rate: u32, amount: f32) -> Self {
        let sr = rate as f32;
        let len = (sr * 0.032).ceil() as usize + 8;
        Self {
            buf: vec![[0.0; 2]; len],
            cursor: 0,
            rate: sr,
            amount: amount.clamp(0.0, 1.0),
            phase: [0.0, 0.25],
        }
    }

    pub fn memory_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.buf.len() * std::mem::size_of::<Stereo>()
    }

    #[inline]
    fn read_frac(&self, ch: usize, delay_samples: f32) -> f32 {
        let len = self.buf.len();
        let d = delay_samples.clamp(1.0, (len - 3) as f32);
        let i0 = d.floor() as usize;
        let frac = d - i0 as f32;
        let (idx0, idx1) = fractional_delay_taps(self.cursor, len, i0);
        let a = self.buf[idx0][ch];
        let b = self.buf[idx1][ch];
        a + (b - a) * frac
    }

    pub fn process(&mut self, sample: &mut Stereo) {
        let len = self.buf.len();
        self.buf[self.cursor] = *sample;
        let inv = 1.0 / self.rate;
        self.phase[0] = (self.phase[0] + 0.34 * inv).fract();
        self.phase[1] = (self.phase[1] + 0.51 * inv).fract();

        let lfo_l1 = wave(self.phase[0]);
        let lfo_l2 = wave((self.phase[1] + 0.37).fract());
        let lfo_r1 = wave((self.phase[0] + 0.25).fract());
        let lfo_r2 = wave((self.phase[1] + 0.62).fract());

        let d_l1 = (0.0095 + 0.0028 * lfo_l1) * self.rate;
        let d_l2 = (0.0145 + 0.0032 * lfo_l2) * self.rate;
        let d_r1 = (0.0102 + 0.0028 * lfo_r1) * self.rate;
        let d_r2 = (0.0152 + 0.0032 * lfo_r2) * self.rate;

        let wet_l = 0.5 * (self.read_frac(0, d_l1) + self.read_frac(1, d_l2));
        let wet_r = 0.5 * (self.read_frac(1, d_r1) + self.read_frac(0, d_r2));

        let dry_mix = 1.0 - 0.16 * self.amount;
        let wet_mix = 0.52 * self.amount;
        sample[0] = sample[0] * dry_mix + wet_l * wet_mix;
        sample[1] = sample[1] * dry_mix + wet_r * wet_mix;

        self.cursor += 1;
        if self.cursor == len {
            self.cursor = 0;
        }
    }

    pub(crate) fn set_amount(&mut self, amount: f32) {
        self.amount = amount.clamp(0.0, 1.0);
    }

    pub(crate) fn snapshot_json(&self) -> serde_json::Value {
        use crate::modular::contract::{f32_bits, f32_vec_bits};
        let flat: Vec<f32> = self.buf.iter().flat_map(|s| [s[0], s[1]]).collect();
        serde_json::json!({
            "cursor": self.cursor,
            "amount_bits": f32_bits(self.amount),
            "phase_bits": f32_vec_bits(&self.phase),
            "buf_bits": f32_vec_bits(&flat),
        })
    }

    pub(crate) fn restore_json(&mut self, v: &serde_json::Value) -> Result<()> {
        use crate::modular::contract::{f32_from_bits_field, f32_vec_from_bits_field, usize_field};
        let cursor = usize_field(v, "cursor")?;
        require(cursor < self.buf.len(), "Chorus cursor out of bounds")?;
        let amount = f32_from_bits_field(v, "amount_bits")?;
        let phase = f32_vec_from_bits_field(v, "phase_bits")?;
        let flat = f32_vec_from_bits_field(v, "buf_bits")?;
        require(phase.len() == 2 && flat.len() == self.buf.len() * 2, "invalid Chorus state")?;
        self.cursor = cursor;
        self.amount = amount;
        self.phase = [phase[0], phase[1]];
        for (dst, pair) in self.buf.iter_mut().zip(flat.chunks_exact(2)) {
            *dst = [pair[0], pair[1]];
        }
        Ok(())
    }
}

/// Tempo-synced stereo ping-pong tape delay with warm feedback filtering.
pub struct PingPongDelay {
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    cur_l: usize,
    cur_r: usize,
    hpf_coeff: f32,
    lpf_coeff: f32,
    hpf_state: [f32; 2],
    lpf_state: [f32; 2],
    feedback: f32,
    wet: f32,
}

impl PingPongDelay {
    pub fn new(rate: u32, tempo_us: u32, amount: f32) -> Self {
        let sr = rate as f32;
        let amount = amount.clamp(0.0, 1.0);
        let beat_s = (tempo_us as f32 / 1_000_000.0).clamp(0.25, 1.5);
        let len_l = ((0.75 * beat_s).min(1.25) * sr).round().max(16.0) as usize;
        let len_r = ((1.00 * beat_s).min(1.50) * sr).round().max(16.0) as usize;
        Self {
            buf_l: vec![0.0; len_l],
            buf_r: vec![0.0; len_r],
            cur_l: 0,
            cur_r: 0,
            hpf_coeff: pole(220.0, sr),
            lpf_coeff: pole(2800.0, sr),
            hpf_state: [0.0; 2],
            lpf_state: [0.0; 2],
            feedback: 0.28 + 0.22 * amount,
            wet: 0.44 * amount,
        }
    }

    pub fn memory_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + (self.buf_l.len() + self.buf_r.len()) * std::mem::size_of::<f32>()
    }

    #[inline]
    pub fn process(&mut self, sample: &mut Stereo) {
        let tap_l = self.buf_l[self.cur_l];
        let tap_r = self.buf_r[self.cur_r];

        self.hpf_state[0] += self.hpf_coeff * (tap_l - self.hpf_state[0]);
        self.hpf_state[1] += self.hpf_coeff * (tap_r - self.hpf_state[1]);
        let hp_l = tap_l - self.hpf_state[0];
        let hp_r = tap_r - self.hpf_state[1];

        self.lpf_state[0] += self.lpf_coeff * (hp_l - self.lpf_state[0]);
        self.lpf_state[1] += self.lpf_coeff * (hp_r - self.lpf_state[1]);

        let in_l = sample[0] + self.feedback * self.lpf_state[1];
        let in_r = sample[1] + self.feedback * self.lpf_state[0];
        self.buf_l[self.cur_l] = flush(in_l);
        self.buf_r[self.cur_r] = flush(in_r);

        self.cur_l += 1;
        if self.cur_l == self.buf_l.len() {
            self.cur_l = 0;
        }
        self.cur_r += 1;
        if self.cur_r == self.buf_r.len() {
            self.cur_r = 0;
        }

        sample[0] += self.wet * tap_l;
        sample[1] += self.wet * tap_r;
    }

    pub(crate) fn set_amount(&mut self, amount: f32) {
        let a = amount.clamp(0.0, 1.0);
        self.feedback = 0.28 + 0.22 * a;
        self.wet = 0.44 * a;
    }

    pub(crate) fn snapshot_json(&self) -> serde_json::Value {
        use crate::modular::contract::{f32_bits, f32_vec_bits};
        serde_json::json!({
            "cur_l": self.cur_l,
            "cur_r": self.cur_r,
            "hpf_bits": f32_vec_bits(&self.hpf_state),
            "lpf_bits": f32_vec_bits(&self.lpf_state),
            "feedback_bits": f32_bits(self.feedback),
            "wet_bits": f32_bits(self.wet),
            "buf_l_bits": f32_vec_bits(&self.buf_l),
            "buf_r_bits": f32_vec_bits(&self.buf_r),
        })
    }

    pub(crate) fn restore_json(&mut self, v: &serde_json::Value) -> Result<()> {
        use crate::modular::contract::{f32_from_bits_field, f32_vec_from_bits_field, usize_field};
        let cur_l = usize_field(v, "cur_l")?;
        let cur_r = usize_field(v, "cur_r")?;
        require(cur_l < self.buf_l.len() && cur_r < self.buf_r.len(), "PingPongDelay cursor out of bounds")?;
        let hpf = f32_vec_from_bits_field(v, "hpf_bits")?;
        let lpf = f32_vec_from_bits_field(v, "lpf_bits")?;
        let bl = f32_vec_from_bits_field(v, "buf_l_bits")?;
        let br = f32_vec_from_bits_field(v, "buf_r_bits")?;
        require(hpf.len() == 2 && lpf.len() == 2 && bl.len() == self.buf_l.len() && br.len() == self.buf_r.len(), "invalid PingPongDelay state")?;
        self.cur_l = cur_l;
        self.cur_r = cur_r;
        self.hpf_state = [hpf[0], hpf[1]];
        self.lpf_state = [lpf[0], lpf[1]];
        self.feedback = f32_from_bits_field(v, "feedback_bits")?;
        self.wet = f32_from_bits_field(v, "wet_bits")?;
        self.buf_l = bl;
        self.buf_r = br;
        Ok(())
    }
}

/// Smooth 6 kHz high-shelf air shimmer extractor with gentle soft saturation.
pub struct AirShelf {
    coeff: f32,
    lp: [f32; 2],
    amount: f32,
}

impl AirShelf {
    pub fn new(rate: u32, amount: f32) -> Self {
        Self {
            coeff: pole(6000.0, rate as f32),
            lp: [0.0; 2],
            amount: amount.clamp(0.0, 1.0),
        }
    }

    #[inline]
    pub fn process(&mut self, sample: &mut Stereo) {
        for ch in 0..2 {
            self.lp[ch] = flush(self.lp[ch] + self.coeff * (sample[ch] - self.lp[ch]));
            let hi = sample[ch] - self.lp[ch];
            let soft = hi / (1.0 + 0.35 * hi.abs());
            sample[ch] += self.amount * 0.42 * soft;
        }
    }

    pub(crate) fn set_amount(&mut self, amount: f32) {
        self.amount = amount.clamp(0.0, 1.0);
    }

    pub(crate) fn snapshot_json(&self) -> serde_json::Value {
        use crate::modular::contract::{f32_bits, f32_vec_bits};
        serde_json::json!({
            "lp_bits": f32_vec_bits(&self.lp),
            "amount_bits": f32_bits(self.amount),
        })
    }

    pub(crate) fn restore_json(&mut self, v: &serde_json::Value) -> Result<()> {
        use crate::modular::contract::{f32_from_bits_field, f32_vec_from_bits_field};
        let lp = f32_vec_from_bits_field(v, "lp_bits")?;
        require(lp.len() == 2, "invalid AirShelf state")?;
        self.lp = [lp[0], lp[1]];
        self.amount = f32_from_bits_field(v, "amount_bits")?;
        Ok(())
    }
}

/// 8-channel Walsh-Hadamard FDN modulated cathedral hall reverb for lush wide tails.
pub struct HallReverb {
    hpf_coeff: f32,
    hpf_state: [f32; 2],
    diffusers: [[Allpass; 2]; 2],
    lines: [Vec<f32>; 8],
    base_delays: [f32; 8],
    cursors: [usize; 8],
    decay: [f32; 8],
    damp_coeff: f32,
    damp_state: [f32; 8],
    lfo_phase: [f32; 8],
    lfo_inc: [f32; 8],
    mod_depth: f32,
}

impl HallReverb {
    pub fn new(rate: u32) -> Self {
        Self::with_shape(rate, None, None, None)
    }

    pub(crate) fn with_shape(
        rate: u32,
        decay_s: Option<f32>,
        damping_hz: Option<f32>,
        low_cut_hz: Option<f32>,
    ) -> Self {
        let sr = rate as f32;
        let scale = sr / 48_000.0;
        let scaled = |base: f32, min: usize| ((base * scale).round() as usize).max(min);
        let diffusers = [
            [
                Allpass::new(scaled(241.0, 8)),
                Allpass::new(scaled(389.0, 8)),
            ],
            [
                Allpass::new(scaled(263.0, 8)),
                Allpass::new(scaled(419.0, 8)),
            ],
        ];
        const BASE: [f32; 8] = [
            1399.0, 1733.0, 2111.0, 2549.0, 3037.0, 3557.0, 4129.0, 4723.0,
        ];
        const LFO_HZ: [f32; 8] = [0.29, 0.37, 0.43, 0.49, 0.53, 0.59, 0.61, 0.67];
        let pad = scaled(16.0, 4);
        let lengths = BASE.map(|b| scaled(b, 24) + pad);
        let base_delays = BASE.map(|b| (b * scale).max(16.0));
        let decay = base_delays.map(|len| 10f32.powf(-3.0 * len / (sr * decay_s.unwrap_or(3.4))));
        let lines = lengths.map(|len| vec![0.0; len]);
        Self {
            hpf_coeff: pole(low_cut_hz.unwrap_or(140.0), sr),
            hpf_state: [0.0; 2],
            diffusers,
            lines,
            base_delays,
            cursors: [0; 8],
            decay,
            damp_coeff: pole(damping_hz.unwrap_or(5200.0), sr),
            damp_state: [0.0; 8],
            lfo_phase: [0.0, 0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.875],
            lfo_inc: LFO_HZ.map(|hz| hz / sr),
            mod_depth: (4.5 * scale).max(0.5),
        }
    }

    pub fn memory_bytes(&self) -> usize {
        let buf_floats: usize = self
            .lines
            .iter()
            .map(Vec::len)
            .chain(self.diffusers.iter().flatten().map(|a| a.buf.len()))
            .sum();
        std::mem::size_of::<Self>() + buf_floats * std::mem::size_of::<f32>()
    }

    pub fn process(&mut self, input: &[Stereo], out: &mut [Stereo]) {
        const HADAMARD_8: f32 = std::f32::consts::FRAC_1_SQRT_2 * 0.5;
        for (x, dst) in input.iter().zip(out.iter_mut()) {
            self.hpf_state[0] += self.hpf_coeff * (x[0] - self.hpf_state[0]);
            self.hpf_state[1] += self.hpf_coeff * (x[1] - self.hpf_state[1]);
            let hp_l = x[0] - self.hpf_state[0];
            let hp_r = x[1] - self.hpf_state[1];
            let ap_l = self.diffusers[0][0].next(hp_l);
            let ap_l = self.diffusers[0][1].next(ap_l);
            let ap_r = self.diffusers[1][0].next(hp_r);
            let ap_r = self.diffusers[1][1].next(ap_r);

            let mut y = [0.0f32; 8];
            for i in 0..8 {
                self.lfo_phase[i] = (self.lfo_phase[i] + self.lfo_inc[i]).fract();
                let len = self.lines[i].len();
                let d = (self.base_delays[i] + self.mod_depth * wave(self.lfo_phase[i]))
                    .clamp(1.0, (len - 3) as f32);
                let i0 = d.floor() as usize;
                let frac = d - i0 as f32;
                let (idx0, idx1) = fractional_delay_taps(self.cursors[i], len, i0);
                let tap = self.lines[i][idx0] + (self.lines[i][idx1] - self.lines[i][idx0]) * frac;
                self.damp_state[i] += self.damp_coeff * (tap - self.damp_state[i]);
                y[i] = self.damp_state[i] * self.decay[i];
            }

            // 8x8 fast Walsh-Hadamard transform (3 stages).
            let a = [
                y[0] + y[1],
                y[0] - y[1],
                y[2] + y[3],
                y[2] - y[3],
                y[4] + y[5],
                y[4] - y[5],
                y[6] + y[7],
                y[6] - y[7],
            ];
            let b = [
                a[0] + a[2],
                a[1] + a[3],
                a[0] - a[2],
                a[1] - a[3],
                a[4] + a[6],
                a[5] + a[7],
                a[4] - a[6],
                a[5] - a[7],
            ];
            let mut m = [
                (b[0] + b[4]) * HADAMARD_8,
                (b[1] + b[5]) * HADAMARD_8,
                (b[2] + b[6]) * HADAMARD_8,
                (b[3] + b[7]) * HADAMARD_8,
                (b[0] - b[4]) * HADAMARD_8,
                (b[1] - b[5]) * HADAMARD_8,
                (b[2] - b[6]) * HADAMARD_8,
                (b[3] - b[7]) * HADAMARD_8,
            ];
            for i in 0..8 {
                let inj = if i % 2 == 0 { ap_l } else { ap_r } * if i < 4 { 0.35 } else { -0.35 };
                m[i] += inj;
                self.lines[i][self.cursors[i]] = flush(m[i]);
                self.cursors[i] += 1;
                if self.cursors[i] == self.lines[i].len() {
                    self.cursors[i] = 0;
                }
            }

            dst[0] = 0.28 * (y[0] + y[2] + y[4] + y[6]) + 0.11 * (y[1] - y[5]);
            dst[1] = 0.28 * (y[1] + y[3] + y[5] + y[7]) + 0.11 * (y[2] - y[6]);
        }
    }

    pub(crate) fn snapshot_json(&self) -> serde_json::Value {
        use crate::modular::contract::f32_vec_bits;
        let diff_bufs: Vec<Vec<u64>> = self
            .diffusers
            .iter()
            .flatten()
            .map(|a| f32_vec_bits(&a.buf))
            .collect();
        let diff_cursors: Vec<usize> = self.diffusers.iter().flatten().map(|a| a.cursor).collect();
        let line_bufs: Vec<Vec<u64>> = self.lines.iter().map(|l| f32_vec_bits(l)).collect();
        serde_json::json!({
            "hpf_bits": f32_vec_bits(&self.hpf_state),
            "diff_bufs": diff_bufs,
            "diff_cursors": diff_cursors,
            "lines": line_bufs,
            "cursors": self.cursors,
            "damp_bits": f32_vec_bits(&self.damp_state),
            "lfo_bits": f32_vec_bits(&self.lfo_phase),
        })
    }

    pub(crate) fn restore_json(&mut self, v: &serde_json::Value) -> Result<()> {
        use crate::modular::contract::f32_vec_from_bits_field;
        let hpf = f32_vec_from_bits_field(v, "hpf_bits")?;
        let damp = f32_vec_from_bits_field(v, "damp_bits")?;
        let lfo = f32_vec_from_bits_field(v, "lfo_bits")?;
        let cursors_arr = v.get("cursors").and_then(|x| x.as_array()).ok_or("missing HallReverb cursors")?;
        let diff_bufs = v.get("diff_bufs").and_then(|x| x.as_array()).ok_or("missing HallReverb diff_bufs")?;
        let diff_cur = v.get("diff_cursors").and_then(|x| x.as_array()).ok_or("missing HallReverb diff_cursors")?;
        let lines_arr = v.get("lines").and_then(|x| x.as_array()).ok_or("missing HallReverb lines")?;
        require(
            hpf.len() == 2 && damp.len() == 8 && lfo.len() == 8
                && cursors_arr.len() == 8 && diff_bufs.len() == 4 && diff_cur.len() == 4 && lines_arr.len() == 8,
            "invalid HallReverb snapshot dimensions",
        )?;
        self.hpf_state = [hpf[0], hpf[1]];
        for i in 0..8 {
            self.damp_state[i] = damp[i];
            self.lfo_phase[i] = lfo[i];
            let cur = cursors_arr[i].as_u64().ok_or("bad cursor")? as usize;
            let row = lines_arr[i].as_array().ok_or("bad line array")?;
            require(row.len() == self.lines[i].len() && cur < self.lines[i].len(), "HallReverb line length mismatch")?;
            for (dst, item) in self.lines[i].iter_mut().zip(row.iter()) {
                let raw = item.as_u64().ok_or("bad line sample")?;
                let x = f32::from_bits(u32::try_from(raw).map_err(|_| "bad f32 bits")?);
                require(x.is_finite(), "non-finite HallReverb line sample")?;
                *dst = x;
            }
            self.cursors[i] = cur;
        }
        for (k, ap) in self.diffusers.iter_mut().flatten().enumerate() {
            let cur = diff_cur[k].as_u64().ok_or("bad diff cursor")? as usize;
            let row = diff_bufs[k].as_array().ok_or("bad diff buf")?;
            require(row.len() == ap.buf.len() && cur < ap.buf.len(), "HallReverb diffuser mismatch")?;
            for (dst, item) in ap.buf.iter_mut().zip(row.iter()) {
                let raw = item.as_u64().ok_or("bad diff sample")?;
                let x = f32::from_bits(u32::try_from(raw).map_err(|_| "bad f32 bits")?);
                require(x.is_finite(), "non-finite HallReverb diffuser sample")?;
                *dst = x;
            }
            ap.cursor = cur;
        }
        Ok(())
    }
}

/// Opt-in master bus polish: sub-mono alignment (<120 Hz), VCA RMS glue, and subtle 8 kHz air.
pub struct MasterGlue {
    low_coeff: f32,
    mid_lp: f32,
    side_lp: f32,
    rms_coeff: f32,
    rms_sq: f32,
    atk_coeff: f32,
    rel_coeff: f32,
    gain_env: f32,
    air_coeff: f32,
    air_lp: [f32; 2],
    dc_coeff: f32,
    dc_lp: [f32; 2],
}

impl MasterGlue {
    pub fn new(rate: u32) -> Self {
        let sr = rate as f32;
        Self {
            low_coeff: pole(120.0, sr),
            mid_lp: 0.0,
            side_lp: 0.0,
            rms_coeff: 1.0 - (-1.0 / (0.020 * sr)).exp(),
            rms_sq: 0.0,
            atk_coeff: 1.0 - (-1.0 / (0.015 * sr)).exp(),
            rel_coeff: 1.0 - (-1.0 / (0.140 * sr)).exp(),
            gain_env: 1.0,
            air_coeff: pole(8000.0, sr),
            air_lp: [0.0; 2],
            dc_coeff: pole(10.0, sr),
            dc_lp: [0.0; 2],
        }
    }

    #[inline]
    pub fn process(&mut self, sample: Stereo) -> Stereo {
        // 1. Sub-mono alignment below 120 Hz.
        let mid = 0.5 * (sample[0] + sample[1]);
        let side = 0.5 * (sample[0] - sample[1]);
        self.mid_lp = flush(self.mid_lp + self.low_coeff * (mid - self.mid_lp));
        self.side_lp = flush(self.side_lp + self.low_coeff * (side - self.side_lp));
        let side_tight = (side - self.side_lp) + 0.15 * self.side_lp;
        let mut x = [mid + side_tight, mid - side_tight];

        // 2. VCA stereo-linked RMS glue compressor (-10 dBFS threshold, 2.4:1, +1.3 dB makeup).
        let level_sq = 0.5 * (x[0] * x[0] + x[1] * x[1]);
        self.rms_sq = flush(self.rms_sq + self.rms_coeff * (level_sq - self.rms_sq));
        let rms = self.rms_sq.sqrt();
        const THRESH: f32 = 0.316;
        let target_gain = if rms > THRESH {
            let ratio_exp = 1.0 / 2.4 - 1.0;
            (rms / THRESH).powf(ratio_exp)
        } else {
            1.0
        };
        let coeff = if target_gain < self.gain_env {
            self.atk_coeff
        } else {
            self.rel_coeff
        };
        self.gain_env += coeff * (target_gain - self.gain_env);
        let g = self.gain_env * 1.16;
        x[0] *= g;
        x[1] *= g;

        // 3. Subtle 8 kHz air shelf tilt.
        for ch in 0..2 {
            self.air_lp[ch] = flush(self.air_lp[ch] + self.air_coeff * (x[ch] - self.air_lp[ch]));
            let hi = x[ch] - self.air_lp[ch];
            x[ch] += 0.12 * (hi / (1.0 + 0.25 * hi.abs()));
            self.dc_lp[ch] = flush(self.dc_lp[ch] + self.dc_coeff * (x[ch] - self.dc_lp[ch]));
            x[ch] -= self.dc_lp[ch];
        }
        x
    }

    pub(crate) fn snapshot_json(&self) -> serde_json::Value {
        use crate::modular::contract::{f32_bits, f32_vec_bits};
        serde_json::json!({
            "mid_lp_bits": f32_bits(self.mid_lp),
            "side_lp_bits": f32_bits(self.side_lp),
            "rms_sq_bits": f32_bits(self.rms_sq),
            "gain_env_bits": f32_bits(self.gain_env),
            "air_lp_bits": f32_vec_bits(&self.air_lp),
            "dc_lp_bits": f32_vec_bits(&self.dc_lp),
        })
    }

    pub(crate) fn restore_json(&mut self, v: &serde_json::Value) -> Result<()> {
        use crate::modular::contract::{f32_from_bits_field, f32_vec_from_bits_field};
        self.mid_lp = f32_from_bits_field(v, "mid_lp_bits")?;
        self.side_lp = f32_from_bits_field(v, "side_lp_bits")?;
        self.rms_sq = f32_from_bits_field(v, "rms_sq_bits")?;
        self.gain_env = f32_from_bits_field(v, "gain_env_bits")?;
        let air = f32_vec_from_bits_field(v, "air_lp_bits")?;
        let dc = f32_vec_from_bits_field(v, "dc_lp_bits")?;
        require(air.len() == 2 && dc.len() == 2, "invalid MasterGlue state")?;
        self.air_lp = [air[0], air[1]];
        self.dc_lp = [dc[0], dc[1]];
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render_voice(
        inst: Instrument,
        rate: u32,
        hz: f32,
        gate_s: f32,
        velocity: u8,
        seed: u64,
    ) -> Vec<Stereo> {
        let gate = (gate_s * rate as f32).round() as usize;
        let mut v = Voice::new(inst, rate, hz, 0, gate, velocity, seed);
        let mut out = vec![[0.0; 2]; v.end];
        v.render_controlled(0, &mut out, [1.0, 1.0], None, None);
        out
    }

    fn stats(buf: &[Stereo]) -> (f32, f32, f32, f32, f32) {
        let n = buf.len().max(1) as f32;
        let mut sum_l = 0.0f64;
        let mut sum_r = 0.0f64;
        let mut sq = 0.0f64;
        let mut mid_sq = 0.0f64;
        let mut side_sq = 0.0f64;
        let mut peak = 0.0f32;
        for &[l, r] in buf {
            assert!(l.is_finite() && r.is_finite(), "non-finite sample");
            sum_l += f64::from(l);
            sum_r += f64::from(r);
            sq += f64::from(l * l + r * r);
            let mid = 0.5 * (l + r);
            let side = 0.5 * (l - r);
            mid_sq += f64::from(mid * mid);
            side_sq += f64::from(side * side);
            peak = peak.max(l.abs()).max(r.abs());
        }
        let rms = (sq / (2.0 * f64::from(n))).sqrt() as f32;
        let dc = (sum_l.abs() / f64::from(n)).max(sum_r.abs() / f64::from(n)) as f32;
        let width = ((side_sq / f64::from(n)).sqrt()
            / ((mid_sq / f64::from(n)).sqrt() + 1e-9)) as f32;
        (rms, peak, dc, width, (mid_sq / f64::from(n)).sqrt() as f32)
    }

    fn hf_ratio(buf: &[Stereo]) -> f32 {
        let mut diff_sq = 0.0f64;
        let mut tot_sq = 0.0f64;
        for w in buf.windows(2) {
            let dl = w[1][0] - w[0][0];
            let dr = w[1][1] - w[0][1];
            diff_sq += f64::from(dl * dl + dr * dr);
            tot_sq += f64::from(w[1][0] * w[1][0] + w[1][1] * w[1][1]);
        }
        (diff_sq / (tot_sq + 1e-12)).sqrt() as f32
    }

    #[test]
    fn hyper_glass_and_prism_pluck_presets_and_serde() {
        let hg = Instrument::preset(Kind::HyperGlass);
        hg.validate().unwrap();
        assert!(!Kind::HyperGlass.percussion());
        assert_eq!((hg.attack_s, hg.release_s, hg.tone, hg.motion), (0.14, 1.15, 0.56, 0.64));
        assert_eq!(serde_json::to_string(&Kind::HyperGlass).unwrap(), "\"hyper_glass\"");
        assert_eq!(
            serde_json::from_str::<Kind>("\"hyper_glass\"").unwrap(),
            Kind::HyperGlass
        );
        assert!(hyper_glass_voice_bytes() > 0);

        let pp = Instrument::preset(Kind::PrismPluck);
        pp.validate().unwrap();
        assert!(!Kind::PrismPluck.percussion());
        assert_eq!((pp.attack_s, pp.release_s, pp.tone, pp.motion), (0.002, 0.72, 0.60, 0.52));
        assert_eq!(serde_json::to_string(&Kind::PrismPluck).unwrap(), "\"prism_pluck\"");
        assert_eq!(
            serde_json::from_str::<Kind>("\"prism_pluck\"").unwrap(),
            Kind::PrismPluck
        );
        assert!(prism_pluck_voice_bytes() > 0);
    }

    #[test]
    fn hyper_glass_and_prism_pluck_registers_dc_width_and_determinism() {
        for kind in [Kind::HyperGlass, Kind::PrismPluck] {
            let inst = Instrument::preset(kind);
            for &hz in &[55.0f32, 261.63, 1760.0, 6000.0] {
                let a = render_voice(inst, 48_000, hz, 0.85, 110, 4242);
                let b = render_voice(inst, 48_000, hz, 0.85, 110, 4242);

                // Bit-exact determinism.
                assert_eq!(a.len(), b.len());
                for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
                    assert_eq!(x[0].to_bits(), y[0].to_bits(), "{kind:?}@{hz} L mismatch at {i}");
                    assert_eq!(x[1].to_bits(), y[1].to_bits(), "{kind:?}@{hz} R mismatch at {i}");
                }

                // Split-block bit-exact invariance.
                let gate = (0.85 * 48_000.0f32).round() as usize;
                let mut v_split = Voice::new(inst, 48_000, hz, 0, gate, 110, 4242);
                let mut split_out = vec![[0.0; 2]; v_split.end];
                let mut pos = 0;
                while pos < split_out.len() {
                    let step = 127.min(split_out.len() - pos);
                    v_split.render_controlled(pos, &mut split_out[pos..pos + step], [1.0, 1.0], None, None);
                    pos += step;
                }
                for (i, (x, y)) in a.iter().zip(split_out.iter()).enumerate() {
                    assert_eq!(x[0].to_bits(), y[0].to_bits(), "{kind:?} split L mismatch at {i}");
                    assert_eq!(x[1].to_bits(), y[1].to_bits(), "{kind:?} split R mismatch at {i}");
                }

                let (rms, peak, dc, width, _) = stats(&a);
                assert!(rms > 0.02, "{kind:?}@{hz} too quiet (rms={rms})");
                assert!(peak < 1.5, "{kind:?}@{hz} unbounded peak ({peak})");
                assert!(dc < 1e-3, "{kind:?}@{hz} DC too high ({dc})");
                assert!(width > 0.08, "{kind:?}@{hz} stereo width too narrow ({width})");
            }

            // Multi-rate & near-Nyquist finiteness and DC stability check.
            for &rate in &[44_100u32, 96_000u32] {
                let near_nyq = rate as f32 * 0.445;
                let buf = render_voice(inst, rate, near_nyq, 0.35, 100, 9001);
                let (_, peak, dc, _, _) = stats(&buf);
                assert!(peak < 1.5, "{kind:?}@{rate}/{near_nyq} unbounded peak ({peak})");
                assert!(dc < 1e-3, "{kind:?}@{rate}/{near_nyq} DC too high ({dc})");
            }
        }

        // HyperGlass seeded initial phase randomization produces distinct phase realizations.
        let hg = Instrument::preset(Kind::HyperGlass);
        let s1 = render_voice(hg, 48_000, 220.0, 0.4, 100, 101);
        let s2 = render_voice(hg, 48_000, 220.0, 0.4, 100, 202);
        let max_seed_diff = s1
            .iter()
            .zip(s2.iter())
            .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
            .fold(0.0f32, f32::max);
        assert!(
            max_seed_diff > 0.05,
            "HyperGlass seeds should randomize initial phases (diff={max_seed_diff})"
        );
    }

    #[test]
    fn hyper_glass_and_prism_pluck_tone_motion_and_held_bloom_sensitivity() {
        for kind in [Kind::HyperGlass, Kind::PrismPluck] {
            let mut dark = Instrument::preset(kind);
            dark.tone = 0.12;
            let mut bright = Instrument::preset(kind);
            bright.tone = 0.92;
            let a_dark = render_voice(dark, 48_000, 261.63, 0.75, 110, 1729);
            let a_bright = render_voice(bright, 48_000, 261.63, 0.75, 110, 1729);
            let hf_dark = hf_ratio(&a_dark);
            let hf_bright = hf_ratio(&a_bright);
            assert!(
                hf_bright > hf_dark * 1.15,
                "{kind:?} tone should lift HF energy (dark={hf_dark}, bright={hf_bright})"
            );

            let mut still = Instrument::preset(kind);
            still.motion = 0.08;
            let mut lively = Instrument::preset(kind);
            lively.motion = 0.94;
            let a_still = render_voice(still, 48_000, 261.63, 0.90, 110, 1729);
            let a_lively = render_voice(lively, 48_000, 261.63, 0.90, 110, 1729);
            let motion_diff = a_still
                .iter()
                .zip(a_lively.iter())
                .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
                .fold(0.0f32, f32::max);
            assert!(
                motion_diff > 0.04,
                "{kind:?} motion should measurably alter output (diff={motion_diff})"
            );
        }

        // PrismPluck: velocity tracking & held-note shimmer bloom (t > 0.18s).
        let pp = Instrument::preset(Kind::PrismPluck);
        let soft = render_voice(pp, 48_000, 330.0, 0.6, 38, 99);
        let hard = render_voice(pp, 48_000, 330.0, 0.6, 122, 99);
        assert!(
            hf_ratio(&hard) > hf_ratio(&soft) * 1.10,
            "PrismPluck hard velocity should be brighter than soft"
        );

        let mut stac_voice = Voice::new(pp, 48_000, 440.0, 0, (0.12 * 48_000.0) as usize, 110, 77);
        let mut stac_buf = vec![[0.0; 2]; stac_voice.end];
        stac_voice.render_controlled(0, &mut stac_buf, [1.0, 1.0], None, None);
        assert_eq!(
            stac_voice.prism_pluck.as_ref().unwrap().shimmer_bloom,
            0.0,
            "staccato PrismPluck (gate <= 0.18s) must not trigger shimmer bloom"
        );

        let mut held_voice = Voice::new(pp, 48_000, 440.0, 0, (0.80 * 48_000.0) as usize, 110, 77);
        let pre_frames = (0.18 * 48_000.0) as usize;
        let mut held_buf = vec![[0.0; 2]; held_voice.end];
        held_voice.render_controlled(0, &mut held_buf[..pre_frames], [1.0, 1.0], None, None);
        assert_eq!(
            held_voice.prism_pluck.as_ref().unwrap().shimmer_bloom,
            0.0,
            "PrismPluck shimmer bloom must stay 0.0 for t <= 0.18s"
        );
        held_voice.render_controlled(
            pre_frames,
            &mut held_buf[pre_frames..],
            [1.0, 1.0],
            None,
            None,
        );
        let bloom_final = held_voice.prism_pluck.as_ref().unwrap().shimmer_bloom;
        assert!(
            bloom_final > 0.5,
            "held PrismPluck (t > 0.18s) should develop shimmer bloom (got {bloom_final})"
        );
        // Late held sustain should gain upper harmonic shimmer compared to pre-bloom settle window.
        let pre_settle = &held_buf[(0.12 * 48_000.0) as usize..pre_frames];
        let post_bloom = &held_buf[(0.45 * 48_000.0) as usize..(0.75 * 48_000.0) as usize];
        assert!(
            hf_ratio(post_bloom) > hf_ratio(pre_settle) * 1.05,
            "held PrismPluck bloom should lift late harmonic shimmer (pre={}, post={})",
            hf_ratio(pre_settle),
            hf_ratio(post_bloom)
        );
    }
}
