//! Prepared voice kernels. State belongs to a voice and never crosses track workers.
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
}
impl Kind {
    pub fn percussion(self) -> bool {
        matches!(
            self,
            Self::Kick | Self::Snare | Self::Hat | Self::Crash | Self::PunchKick | Self::CrispSnare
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
        };
        Self {
            schema: SCHEMA,
            kind,
            attack_s,
            release_s,
            tone,
            motion,
        }
    }

    pub fn validate(self) -> Result<()> {
        require(
            self.schema == SCHEMA
                && (0.0005..=5.0).contains(&self.attack_s)
                && (0.005..=5.0).contains(&self.release_s)
                && (0.0..=1.0).contains(&self.tone)
                && (0.0..=1.0).contains(&self.motion),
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
}

struct ReeseState {
    phases: [f32; 5],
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
            sub_phase: seed_phase,
            svf_l: [0.0; 2],
            svf_r: [0.0; 2],
        }
    }

    fn next(&mut self, hz: f32, inv_rate: f32, max_hz: f32, controls: [f32; 2], t: f32) -> Stereo {
        let [tone, motion] = controls;
        const DETUNE_CENTS: [f32; 5] = [-18.0, -7.0, 0.0, 7.0, 18.0];
        const PAN: [f32; 5] = [-0.65, -0.32, 0.0, 0.32, 0.65];
        let mut sum_l = 0.0f32;
        let mut sum_r = 0.0f32;
        for i in 0..5 {
            let f = hz * 2.0f32.powf(DETUNE_CENTS[i] / 1200.0);
            let dt = f * inv_rate;
            let p = self.phases[i];
            let next = p + dt;
            self.phases[i] = next - next.floor();
            let saw = if f < max_hz {
                2.0 * p - 1.0 - poly_blep(p, dt)
            } else {
                0.0
            };
            let pan_l = (1.0 - PAN[i]) * 0.5;
            let pan_r = (1.0 + PAN[i]) * 0.5;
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

struct SpectralPadState {
    phases: [f32; PAD_PARTIALS],
    detune: [f32; PAD_PARTIALS],
    amps: [f32; PAD_PARTIALS],
}

pub fn spectral_pad_voice_bytes() -> usize {
    std::mem::size_of::<SpectralPadState>()
}

impl SpectralPadState {
    fn new(seed_phase: f32) -> Self {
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
        }
    }

    fn next(&mut self, hz: f32, inv_rate: f32, max_hz: f32, controls: [f32; 2], t: f32) -> Stereo {
        let [tone, motion] = controls;
        let beta = 1.0 + 0.045 * (motion - 0.5) * wave(t * 0.22);
        let f1 = 260.0 + 520.0 * tone + 160.0 * motion * wave(t * 0.17);
        let f2 = 950.0 + 1800.0 * tone + 420.0 * motion * wave(t * 0.11 + 0.25);
        let mut mix = [0.0f32; 2];
        for i in 0..PAD_PARTIALS {
            let n = (i + 1) as f32;
            let partial_hz = hz * n.powf(beta) * self.detune[i];
            let p = self.phases[i];
            let next = p + partial_hz * inv_rate;
            self.phases[i] = next - next.floor();
            if partial_hz < max_hz {
                let d1 = (partial_hz / f1).ln() / 0.55;
                let d2 = (partial_hz / f2).ln() / 0.65;
                let w = 0.35 + 0.95 * (-0.5 * d1 * d1).exp() + 0.65 * (-0.5 * d2 * d2).exp();
                let target = w / n.powf(0.88);
                self.amps[i] += 0.004 * (target - self.amps[i]);
                let s = wave(p) * self.amps[i] * 0.22;
                let side = 0.80 - 0.35 * motion;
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
        let coefficient = match kind {
            Kind::Bass => [
                pole(260.0 + instrument.tone * 1_260.0, sr),
                pole(85.0, sr),
                0.0,
            ],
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
            amplitude: (f32::from(velocity) / 127.0).powf(1.35),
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
        let decay = lengths.map(|len| 10f32.powf(-3.0 * len as f32 / (sr * 2.1)));
        let lines = lengths.map(|len| vec![0.0; len]);
        Self {
            hpf_coeff: pole(160.0, sr),
            hpf_state: [0.0; 2],
            diffusers,
            lines,
            cursors: [0; 4],
            decay,
            damp_coeff: pole(4200.0, sr),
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
