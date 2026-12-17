//! Foundational 23-module library for BangerLab Core v1.
//!
//! Categories:
//! - Mathematics: `add`, `multiply`, `sine_shaper`, `exp_curve`, `clamp`
//! - Generators:  `oscillator`, `noise`, `pulse`
//! - Controllers: `lfo`, `envelope`, `random_walk`, `sequencer`
//! - Processing:  `filter`, `delay`, `saturation`
//! - Analysis:    `rms`, `peak`, `spectral_energy`
//! - Routing:     `mixer`, `feedback_delay`, `control_delay`, `regulator`, `control_to_audio`

use crate::{
    modular::contract::{
        f32_bits, f32_from_bits_field, f32_vec_bits, f32_vec_from_bits_field, f64_bits,
        f64_from_bits_field, param_or_default, u64_field, usize_field, CostEstimate,
        ModulationRate, Module, ModuleBuildContext, ModuleCategory, ModuleDescriptor,
        ModuleRegistry, ObservationSpec, ParamScale, ParamSpec, PortRole, PortSpec, SignalDomain,
        MODULAR_BLOCK,
    },
    require,
    rng::Rng,
    Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    f32::consts::{PI, TAU},
    sync::OnceLock,
};

fn build_params_map(specs: &[ParamSpec], vals: &[f32]) -> BTreeMap<String, f32> {
    specs
        .iter()
        .zip(vals.iter())
        .map(|(s, &v)| (s.name.clone(), v))
        .collect()
}

fn validate_and_set(specs: &[ParamSpec], target: &mut [f32], name: &str, value: f32) -> Result<()> {
    let idx = specs
        .iter()
        .position(|s| s.name == name)
        .ok_or_else(|| format!("unknown parameter '{name}'"))?;
    specs[idx].validate_value(value)?;
    target[idx] = value;
    Ok(())
}

// ============================================================================
// 1. MATHEMATICS: add, multiply, sine_shaper, exp_curve, clamp
// ============================================================================

struct AddModule {
    desc: ModuleDescriptor,
    p: [f32; 2], // gain_a, gain_b
}

impl AddModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "add".into(),
            category: ModuleCategory::Mathematics,
            description: "Weighted sum of two audio signals".into(),
            inputs: vec![
                PortSpec::audio_in("a", true, "First audio input"),
                PortSpec::audio_in("b", false, "Second audio input"),
            ],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Summed audio output")],
            params: vec![
                ParamSpec::float("gain_a", "ratio", -4.0, 4.0, 1.0, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Block, "Gain for input a"),
                ParamSpec::float("gain_b", "ratio", -4.0, 4.0, 1.0, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Block, "Gain for input b"),
            ],
            cost: CostEstimate { cpu_units: 2, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(_rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
        ];
        Ok(Box::new(Self { desc, p }))
    }
}

impl Module for AddModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (a, b) = (inputs[0], inputs[1]);
        let out = &mut outputs[0][..len];
        for i in 0..len {
            out[i] = a[i] * self.p[0] + b[i] * self.p[1];
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({}) }
    fn restore_state(&mut self, _state: &Value) -> Result<()> { Ok(()) }
}

struct MultiplyModule {
    desc: ModuleDescriptor,
    p: [f32; 1], // scale
}

impl MultiplyModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "multiply".into(),
            category: ModuleCategory::Mathematics,
            description: "Ring-modulate / multiply two audio signals".into(),
            inputs: vec![
                PortSpec::audio_in("a", true, "First audio input"),
                PortSpec::audio_in("b", true, "Second audio input"),
            ],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Product audio output")],
            params: vec![
                ParamSpec::float("scale", "ratio", -4.0, 4.0, 1.0, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Block, "Output scaling factor"),
            ],
            cost: CostEstimate { cpu_units: 2, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(_rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [param_or_default(params, &desc.params[0])?];
        Ok(Box::new(Self { desc, p }))
    }
}

impl Module for MultiplyModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (a, b) = (inputs[0], inputs[1]);
        let out = &mut outputs[0][..len];
        for i in 0..len {
            out[i] = a[i] * b[i] * self.p[0];
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({}) }
    fn restore_state(&mut self, _state: &Value) -> Result<()> { Ok(()) }
}

struct SineShaperModule {
    desc: ModuleDescriptor,
    p: [f32; 2], // drive, mix
}

impl SineShaperModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "sine_shaper".into(),
            category: ModuleCategory::Mathematics,
            description: "Nonlinear sine wavefolder / mathematical transform".into(),
            inputs: vec![PortSpec::audio_in("in", true, "Audio input")],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Shaped audio output")],
            params: vec![
                ParamSpec::float("drive", "ratio", 0.25, 8.0, 1.5, ParamScale::Logarithmic, false, true, 0.15, ModulationRate::Block, "Sine folding drive"),
                ParamSpec::float("mix", "ratio", 0.0, 1.0, 1.0, ParamScale::Linear, false, true, 0.1, ModulationRate::Block, "Dry/wet blend"),
            ],
            cost: CostEstimate { cpu_units: 4, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(_rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
        ];
        Ok(Box::new(Self { desc, p }))
    }
}

impl Module for SineShaperModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let inp = inputs[0];
        let out = &mut outputs[0][..len];
        let (drive, mix) = (self.p[0], self.p[1]);
        for i in 0..len {
            let dry = inp[i];
            let wet = (dry * drive * PI * 0.5).sin();
            out[i] = dry * (1.0 - mix) + wet * mix;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({}) }
    fn restore_state(&mut self, _state: &Value) -> Result<()> { Ok(()) }
}

struct ExpCurveModule {
    desc: ModuleDescriptor,
    p: [f32; 3], // exponent, scale, offset
}

impl ExpCurveModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "exp_curve".into(),
            category: ModuleCategory::Mathematics,
            description: "Exponential response curve for control signals".into(),
            inputs: vec![PortSpec::control_in("in", true, 0.0, "Control input")],
            outputs: vec![PortSpec::out("out", SignalDomain::Control, "Shaped control output")],
            params: vec![
                ParamSpec::float("exponent", "ratio", -4.0, 4.0, 1.0, ParamScale::Bipolar, false, true, 0.15, ModulationRate::Control, "Exponential slope"),
                ParamSpec::float("scale", "ratio", -8.0, 8.0, 1.0, ParamScale::Bipolar, false, true, 0.15, ModulationRate::Control, "Output scale"),
                ParamSpec::float("offset", "norm", -8.0, 8.0, 0.0, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Control, "Output offset"),
            ],
            cost: CostEstimate { cpu_units: 3, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(_rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
            param_or_default(params, &desc.params[2])?,
        ];
        Ok(Box::new(Self { desc, p }))
    }
}

impl Module for ExpCurveModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let inp = inputs[0];
        let out = &mut outputs[0][..len];
        for i in 0..len {
            let x = (inp[i] * self.p[0]).clamp(-8.0, 8.0);
            out[i] = x.exp() * self.p[1] + self.p[2];
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({}) }
    fn restore_state(&mut self, _state: &Value) -> Result<()> { Ok(()) }
}

struct ClampModule {
    desc: ModuleDescriptor,
    p: [f32; 2], // min, max
}

impl ClampModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "clamp".into(),
            category: ModuleCategory::Mathematics,
            description: "Clamp a control signal into bounded limits".into(),
            inputs: vec![PortSpec::control_in("in", true, 0.0, "Control input")],
            outputs: vec![PortSpec::out("out", SignalDomain::Control, "Clamped control output")],
            params: vec![
                ParamSpec::float("min", "norm", -16.0, 16.0, -1.0, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Control, "Lower clamp bound"),
                ParamSpec::float("max", "norm", -16.0, 16.0, 1.0, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Control, "Upper clamp bound"),
            ],
            cost: CostEstimate { cpu_units: 1, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(_rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
        ];
        Ok(Box::new(Self { desc, p }))
    }
}

impl Module for ClampModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let lo = self.p[0].min(self.p[1]);
        let hi = self.p[0].max(self.p[1]);
        let inp = inputs[0];
        let out = &mut outputs[0][..len];
        for i in 0..len {
            out[i] = inp[i].clamp(lo, hi);
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({}) }
    fn restore_state(&mut self, _state: &Value) -> Result<()> { Ok(()) }
}

// ============================================================================
// 2. GENERATORS: oscillator, noise, pulse
// ============================================================================

struct OscillatorModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 6], // hz, waveform, detune_cents, pitch_range_oct, fm_index, gain
    phase: f64,
}

impl OscillatorModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "oscillator".into(),
            category: ModuleCategory::Generator,
            description: "Multi-waveform oscillator with exponential pitch modulation and phase modulation".into(),
            inputs: vec![
                PortSpec::control_in("pitch_mod", false, 0.0, "Pitch modulation in [-1..1] scaled by pitch_range_oct"),
                PortSpec::control_in("fm", false, 0.0, "Control-rate FM/phase modulation"),
                PortSpec::control_in("amp_mod", false, 1.0, "Amplitude multiplier control"),
            ],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Generated audio waveform")],
            params: vec![
                ParamSpec::float("hz", "Hz", 16.0, 12000.0, 110.0, ParamScale::Logarithmic, true, true, 0.08, ModulationRate::Sample, "Base frequency"),
                ParamSpec::discrete("waveform", "enum", 0, 4, 1, true, "0=sine, 1=saw, 2=tri, 3=square, 4=warm_fold"),
                ParamSpec::float("detune_cents", "cents", -100.0, 100.0, 0.0, ParamScale::Bipolar, true, true, 4.0, ModulationRate::Control, "Fine detune"),
                ParamSpec::float("pitch_range_oct", "oct", 0.0, 4.0, 1.0, ParamScale::Linear, false, true, 0.15, ModulationRate::Control, "Pitch modulation depth in octaves"),
                ParamSpec::float("fm_index", "rad", 0.0, 6.0, 0.0, ParamScale::Linear, true, true, 0.15, ModulationRate::Sample, "Phase modulation depth"),
                ParamSpec::float("gain", "ratio", 0.0, 2.0, 0.7, ParamScale::Linear, true, true, 0.08, ModulationRate::Control, "Output amplitude"),
            ],
            cost: CostEstimate { cpu_units: 6, memory_bytes: 128 },
            is_causal_delay: false,
        }
    }
    fn create(rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
            param_or_default(params, &desc.params[2])?,
            param_or_default(params, &desc.params[3])?,
            param_or_default(params, &desc.params[4])?,
            param_or_default(params, &desc.params[5])?,
        ];
        Ok(Box::new(Self { desc, rate, p, phase: 0.0 }))
    }
}

fn poly_blep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return 0.0;
    }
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

impl Module for OscillatorModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (pitch_mod, fm, amp_mod) = (inputs[0], inputs[1], inputs[2]);
        let out = &mut outputs[0][..len];
        let base_hz = self.p[0] * 2.0f32.powf(self.p[2] / 1200.0);
        let wf = self.p[1].round() as i32;
        let range = self.p[3];
        let fm_idx = self.p[4];
        let gain = self.p[5];
        let inv_rate = 1.0 / f64::from(self.rate);
        let nyq = self.rate as f32 * 0.45;

        for i in 0..len {
            let oct = (pitch_mod[i] * range).clamp(-4.0, 4.0);
            let hz = (base_hz * 2.0f32.powf(oct)).clamp(1.0, nyq);
            let dt = f64::from(hz) * inv_rate;
            let ph = (self.phase + f64::from(fm[i] * fm_idx) / f64::from(TAU)).rem_euclid(1.0) as f32;
            let dtf = dt as f32;
            let sample = match wf {
                0 => (ph * TAU).sin(),
                1 => (2.0 * ph - 1.0) - poly_blep(ph, dtf),
                2 => 1.0 - 4.0 * (ph - 0.5).abs(),
                3 => {
                    let sq = if ph < 0.5 { 1.0 } else { -1.0 };
                    sq + poly_blep(ph, dtf) - poly_blep((ph + 0.5) % 1.0, dtf)
                }
                _ => {
                    let s = (ph * TAU).sin() + 0.45 * (ph * TAU * 2.0).sin();
                    (s * 1.4).sin()
                }
            };
            let amp = amp_mod[i].clamp(-2.0, 2.0);
            out[i] = sample * gain * amp;
            self.phase = (self.phase + dt).rem_euclid(1.0);
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({ "phase_bits": f64_bits(self.phase) })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.phase = f64_from_bits_field(state, "phase_bits")?;
        Ok(())
    }
}

struct NoiseModule {
    desc: ModuleDescriptor,
    p: [f32; 2], // color, gain
    rng: Rng,
    pink_b: [f32; 3],
}

impl NoiseModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "noise".into(),
            category: ModuleCategory::Generator,
            description: "Deterministic white or pink noise generator".into(),
            inputs: vec![PortSpec::control_in("amp_mod", false, 1.0, "Amplitude modulation")],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Noise audio output")],
            params: vec![
                ParamSpec::discrete("color", "enum", 0, 1, 0, true, "0=white, 1=pink"),
                ParamSpec::float("gain", "ratio", 0.0, 2.0, 0.25, ParamScale::Linear, true, true, 0.05, ModulationRate::Control, "Output gain"),
            ],
            cost: CostEstimate { cpu_units: 3, memory_bytes: 96 },
            is_causal_delay: false,
        }
    }
    fn create(_rate: u32, seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
        ];
        Ok(Box::new(Self {
            desc,
            p,
            rng: Rng::new(seed),
            pink_b: [0.0; 3],
        }))
    }
}

impl Module for NoiseModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let amp = inputs[0];
        let out = &mut outputs[0][..len];
        let pink = self.p[0].round() as i32 == 1;
        let gain = self.p[1];
        for i in 0..len {
            let w = self.rng.signed();
            let s = if pink {
                self.pink_b[0] = 0.99765 * self.pink_b[0] + w * 0.0990460;
                self.pink_b[1] = 0.96300 * self.pink_b[1] + w * 0.2965164;
                self.pink_b[2] = 0.57000 * self.pink_b[2] + w * 1.0526913;
                (self.pink_b[0] + self.pink_b[1] + self.pink_b[2] + w * 0.1848) * 0.22
            } else {
                w
            };
            out[i] = s * gain * amp[i].clamp(-2.0, 2.0);
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({
            "rng_state": self.rng.state(),
            "pink_bits": f32_vec_bits(&self.pink_b),
        })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.rng = Rng::from_state(u64_field(state, "rng_state")?);
        let v = f32_vec_from_bits_field(state, "pink_bits")?;
        require(v.len() == 3, "invalid pink_bits length")?;
        self.pink_b = [v[0], v[1], v[2]];
        Ok(())
    }
}

struct PulseModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 3], // hz, width, gain
    phase: f64,
}

impl PulseModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "pulse".into(),
            category: ModuleCategory::Generator,
            description: "Variable-duty pulse oscillator with simultaneous trigger output".into(),
            inputs: vec![
                PortSpec::control_in("rate_mod", false, 0.0, "Octave pitch/rate modulation"),
                PortSpec::control_in("width_mod", false, 0.0, "Pulse width modulation [-0.4..0.4]"),
            ],
            outputs: vec![
                PortSpec::out("out", SignalDomain::Audio, "Pulse audio waveform"),
                PortSpec::out("trig", SignalDomain::Trigger, "Rising-edge cycle trigger"),
            ],
            params: vec![
                ParamSpec::float("hz", "Hz", 0.25, 8000.0, 55.0, ParamScale::Logarithmic, true, true, 0.1, ModulationRate::Sample, "Pulse frequency"),
                ParamSpec::float("width", "ratio", 0.05, 0.95, 0.35, ParamScale::Linear, true, true, 0.05, ModulationRate::Control, "Duty cycle"),
                ParamSpec::float("gain", "ratio", 0.0, 2.0, 0.6, ParamScale::Linear, true, true, 0.08, ModulationRate::Control, "Audio gain"),
            ],
            cost: CostEstimate { cpu_units: 5, memory_bytes: 96 },
            is_causal_delay: false,
        }
    }
    fn create(rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
            param_or_default(params, &desc.params[2])?,
        ];
        Ok(Box::new(Self { desc, rate, p, phase: 0.0 }))
    }
}

impl Module for PulseModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (rate_mod, width_mod) = (inputs[0], inputs[1]);
        let (first, rest) = outputs.split_at_mut(1);
        let audio = &mut first[0][..len];
        let trig = &mut rest[0][..len];
        let inv_rate = 1.0 / f64::from(self.rate);
        let nyq = self.rate as f32 * 0.45;
        for i in 0..len {
            let hz = (self.p[0] * 2.0f32.powf(rate_mod[i].clamp(-4.0, 4.0))).clamp(0.1, nyq);
            let w = (self.p[1] + width_mod[i] * 0.4).clamp(0.05, 0.95);
            let dt = f64::from(hz) * inv_rate;
            let ph = self.phase as f32;
            let raw = if ph < w { 1.0 } else { -1.0 };
            audio[i] = (raw + poly_blep(ph, dt as f32) - poly_blep((ph + 1.0 - w) % 1.0, dt as f32)) * self.p[2];
            let next = self.phase + dt;
            if next >= 1.0 {
                trig[i] = 1.0;
                self.phase = next - next.floor();
            } else {
                trig[i] = 0.0;
                self.phase = next;
            }
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({ "phase_bits": f64_bits(self.phase) }) }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.phase = f64_from_bits_field(state, "phase_bits")?;
        Ok(())
    }
}

// ============================================================================
// 3. CONTROLLERS: lfo, envelope, random_walk, sequencer
// ============================================================================

struct LfoModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 6], // hz, waveform, center, depth, rate_mod_amount, depth_mod_amount
    phase: f64,
    rng: Rng,
    held: f32,
}

impl LfoModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "lfo".into(),
            category: ModuleCategory::Controller,
            description: "Low-frequency oscillator with modulatable rate and depth".into(),
            inputs: vec![
                PortSpec::control_in("rate_mod", false, 0.0, "Additive rate modulation"),
                PortSpec::control_in("depth_mod", false, 0.0, "Additive depth modulation"),
            ],
            outputs: vec![PortSpec::out("out", SignalDomain::Control, "Control modulation signal")],
            params: vec![
                ParamSpec::float("hz", "Hz", 0.01, 40.0, 0.5, ParamScale::Logarithmic, true, true, 0.1, ModulationRate::Control, "Base LFO frequency"),
                ParamSpec::discrete("waveform", "enum", 0, 3, 0, true, "0=sine, 1=tri, 2=saw, 3=sample_hold"),
                ParamSpec::float("center", "norm", -4.0, 4.0, 0.0, ParamScale::Bipolar, true, true, 0.08, ModulationRate::Control, "Output DC center"),
                ParamSpec::float("depth", "norm", 0.0, 4.0, 0.5, ParamScale::Linear, true, true, 0.08, ModulationRate::Control, "Modulation depth"),
                ParamSpec::float("rate_mod_amount", "oct", -3.0, 3.0, 1.0, ParamScale::Bipolar, false, true, 0.15, ModulationRate::Control, "Rate modulation scaling"),
                ParamSpec::float("depth_mod_amount", "ratio", -2.0, 2.0, 0.5, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Control, "Depth modulation scaling"),
            ],
            cost: CostEstimate { cpu_units: 3, memory_bytes: 96 },
            is_causal_delay: false,
        }
    }
    fn create(rate: u32, seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
            param_or_default(params, &desc.params[2])?,
            param_or_default(params, &desc.params[3])?,
            param_or_default(params, &desc.params[4])?,
            param_or_default(params, &desc.params[5])?,
        ];
        let mut rng = Rng::new(seed);
        let held = rng.signed();
        Ok(Box::new(Self { desc, rate, p, phase: 0.0, rng, held }))
    }
}

impl Module for LfoModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (rate_mod, depth_mod) = (inputs[0], inputs[1]);
        let out = &mut outputs[0][..len];
        let wf = self.p[1].round() as i32;
        let inv_rate = 1.0 / f64::from(self.rate);
        for i in 0..len {
            let hz = (self.p[0] * 2.0f32.powf((rate_mod[i] * self.p[4]).clamp(-4.0, 4.0))).clamp(0.005, 80.0);
            let depth = (self.p[3] + depth_mod[i] * self.p[5]).clamp(0.0, 4.0);
            let ph = self.phase as f32;
            let wave = match wf {
                0 => (ph * TAU).sin(),
                1 => 1.0 - 4.0 * (ph - 0.5).abs(),
                2 => 2.0 * ph - 1.0,
                _ => self.held,
            };
            out[i] = self.p[2] + depth * wave;
            let next = self.phase + f64::from(hz) * inv_rate;
            if next >= 1.0 {
                self.phase = next - next.floor();
                if wf == 3 {
                    self.held = self.rng.signed();
                }
            } else {
                self.phase = next;
            }
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({
            "phase_bits": f64_bits(self.phase),
            "rng_state": self.rng.state(),
            "held_bits": f32_bits(self.held),
        })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.phase = f64_from_bits_field(state, "phase_bits")?;
        self.rng = Rng::from_state(u64_field(state, "rng_state")?);
        self.held = f32_from_bits_field(state, "held_bits")?;
        Ok(())
    }
}

struct EnvelopeModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 5], // attack_s, decay_s, sustain, release_s, hold_s
    stage: u8,   // 0=idle, 1=attack, 2=decay, 3=hold, 4=release
    level: f32,
    hold_left: usize,
    prev_trig: f32,
}

impl EnvelopeModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "envelope".into(),
            category: ModuleCategory::Controller,
            description: "Triggered ADSR/AR contour generator".into(),
            inputs: vec![PortSpec::trigger_in("trig", false, "Rising-edge trigger (>0.5)")],
            outputs: vec![PortSpec::out("out", SignalDomain::Control, "Envelope contour [0..1]")],
            params: vec![
                ParamSpec::float("attack_s", "s", 0.001, 4.0, 0.02, ParamScale::Logarithmic, false, true, 0.02, ModulationRate::Event, "Attack time"),
                ParamSpec::float("decay_s", "s", 0.005, 6.0, 0.25, ParamScale::Logarithmic, false, true, 0.05, ModulationRate::Event, "Decay time"),
                ParamSpec::float("sustain", "norm", 0.0, 1.0, 0.45, ParamScale::Linear, false, true, 0.08, ModulationRate::Event, "Sustain level"),
                ParamSpec::float("release_s", "s", 0.005, 8.0, 0.35, ParamScale::Logarithmic, false, true, 0.05, ModulationRate::Event, "Release time"),
                ParamSpec::float("hold_s", "s", 0.0, 4.0, 0.12, ParamScale::Linear, false, true, 0.04, ModulationRate::Event, "Sustain hold before release"),
            ],
            cost: CostEstimate { cpu_units: 3, memory_bytes: 96 },
            is_causal_delay: false,
        }
    }
    fn create(rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
            param_or_default(params, &desc.params[2])?,
            param_or_default(params, &desc.params[3])?,
            param_or_default(params, &desc.params[4])?,
        ];
        Ok(Box::new(Self {
            desc,
            rate,
            p,
            stage: 1, // starts with an initial onset so unconnected envelopes still articulate
            level: 0.0,
            hold_left: 0,
            prev_trig: 0.0,
        }))
    }
}

impl Module for EnvelopeModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let trig = inputs[0];
        let out = &mut outputs[0][..len];
        let sr = self.rate as f32;
        let atk_step = 1.0 / (self.p[0] * sr).max(1.0);
        let dec_step = (1.0 - self.p[2]).max(0.001) / (self.p[1] * sr).max(1.0);
        let rel_step = self.p[2].max(0.05) / (self.p[3] * sr).max(1.0);
        let hold_samples = (self.p[4] * sr) as usize;
        for i in 0..len {
            if trig[i] > 0.5 && self.prev_trig <= 0.5 {
                self.stage = 1;
                self.hold_left = hold_samples;
            }
            self.prev_trig = trig[i];
            match self.stage {
                1 => {
                    self.level += atk_step;
                    if self.level >= 1.0 {
                        self.level = 1.0;
                        self.stage = 2;
                    }
                }
                2 => {
                    self.level -= dec_step;
                    if self.level <= self.p[2] {
                        self.level = self.p[2];
                        self.hold_left = hold_samples;
                        self.stage = if self.hold_left > 0 { 3 } else { 4 };
                    }
                }
                3 => {
                    if self.hold_left == 0 {
                        self.stage = 4;
                    } else {
                        self.hold_left -= 1;
                    }
                }
                4 => {
                    self.level -= rel_step;
                    if self.level <= 0.0 {
                        self.level = 0.0;
                        self.stage = 0;
                    }
                }
                _ => self.level = 0.0,
            }
            out[i] = self.level;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({
            "stage": self.stage,
            "level_bits": f32_bits(self.level),
            "hold_left": self.hold_left,
            "prev_trig_bits": f32_bits(self.prev_trig),
        })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.stage = u64_field(state, "stage")? as u8;
        self.level = f32_from_bits_field(state, "level_bits")?;
        self.hold_left = usize_field(state, "hold_left")?;
        self.prev_trig = f32_from_bits_field(state, "prev_trig_bits")?;
        Ok(())
    }
}

struct RandomWalkModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 6], // step_hz, step_size, mean_revert, center, min, max
    rng: Rng,
    value: f32,
    target: f32,
    phase: f64,
}

impl RandomWalkModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "random_walk".into(),
            category: ModuleCategory::Controller,
            description: "Bounded mean-reverting stochastic drift controller".into(),
            inputs: vec![PortSpec::control_in("step_mod", false, 0.0, "Exploration intensity modulation")],
            outputs: vec![PortSpec::out("out", SignalDomain::Control, "Smoothly interpolated walk output")],
            params: vec![
                ParamSpec::float("step_hz", "Hz", 0.05, 40.0, 1.8, ParamScale::Logarithmic, false, true, 0.15, ModulationRate::Control, "Random step update rate"),
                ParamSpec::float("step_size", "norm", 0.0, 2.0, 0.22, ParamScale::Linear, true, true, 0.05, ModulationRate::Control, "Per-step drift amplitude"),
                ParamSpec::float("mean_revert", "ratio", 0.0, 0.9, 0.18, ParamScale::Linear, false, true, 0.05, ModulationRate::Control, "Pull toward center"),
                ParamSpec::float("center", "norm", -4.0, 4.0, 0.0, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Control, "Equilibrium center"),
                ParamSpec::float("min", "norm", -8.0, 8.0, -1.0, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Control, "Lower walk bound"),
                ParamSpec::float("max", "norm", -8.0, 8.0, 1.0, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Control, "Upper walk bound"),
            ],
            cost: CostEstimate { cpu_units: 3, memory_bytes: 96 },
            is_causal_delay: false,
        }
    }
    fn create(rate: u32, seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
            param_or_default(params, &desc.params[2])?,
            param_or_default(params, &desc.params[3])?,
            param_or_default(params, &desc.params[4])?,
            param_or_default(params, &desc.params[5])?,
        ];
        Ok(Box::new(Self {
            desc,
            rate,
            p,
            rng: Rng::new(seed),
            value: p[3],
            target: p[3],
            phase: 0.0,
        }))
    }
}

impl Module for RandomWalkModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let step_mod = inputs[0];
        let out = &mut outputs[0][..len];
        let lo = self.p[4].min(self.p[5]);
        let hi = self.p[4].max(self.p[5]);
        let dt = f64::from(self.p[0]) / f64::from(self.rate);
        let smooth = (self.p[0] * 6.0 / self.rate as f32).clamp(0.0001, 0.5);
        for i in 0..len {
            self.phase += dt;
            if self.phase >= 1.0 {
                self.phase -= self.phase.floor();
                let scale = (self.p[1] * (1.0 + step_mod[i]).clamp(0.0, 3.0)).clamp(0.0, 2.5);
                let delta = self.rng.signed() * scale + (self.p[3] - self.target) * self.p[2];
                self.target = (self.target + delta).clamp(lo, hi);
            }
            self.value += (self.target - self.value) * smooth;
            out[i] = self.value.clamp(lo, hi);
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({
            "rng_state": self.rng.state(),
            "value_bits": f32_bits(self.value),
            "target_bits": f32_bits(self.target),
            "phase_bits": f64_bits(self.phase),
        })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.rng = Rng::from_state(u64_field(state, "rng_state")?);
        self.value = f32_from_bits_field(state, "value_bits")?;
        self.target = f32_from_bits_field(state, "target_bits")?;
        self.phase = f64_from_bits_field(state, "phase_bits")?;
        Ok(())
    }
}

struct SequencerModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 12], // bpm, steps, slew_ms, step_0..step_7, clock_source (0=auto,1=internal,2=external)
    clock_connected: bool,
    phase: f64,
    step_idx: usize,
    slewed: f32,
    prev_clk: f32,
}

impl SequencerModule {
    fn desc() -> ModuleDescriptor {
        let defaults = [0.0, 0.25, 0.4167, 0.5833, 0.4167, 0.25, -0.1667, 0.0];
        let mut params = vec![
            ParamSpec::float("bpm", "BPM", 20.0, 300.0, 118.0, ParamScale::Linear, false, true, 4.0, ModulationRate::Control, "Internal step tempo (eighth notes)"),
            ParamSpec::discrete("steps", "count", 2, 8, 8, true, "Active pattern length"),
            ParamSpec::float("slew_ms", "ms", 0.0, 300.0, 18.0, ParamScale::Linear, false, true, 5.0, ModulationRate::Control, "Portamento glide time"),
        ];
        for (i, &d) in defaults.iter().enumerate() {
            params.push(ParamSpec::float(
                &format!("step_{i}"),
                "oct",
                -2.0,
                2.0,
                d,
                ParamScale::Bipolar,
                false,
                true,
                1.0 / 12.0,
                ModulationRate::Event,
                "Step pitch/control value in octaves",
            ));
        }
        params.push(ParamSpec::discrete(
            "clock_source",
            "enum",
            0,
            2,
            0,
            false,
            "0=auto_connected, 1=internal, 2=external",
        ));
        ModuleDescriptor {
            kind: "sequencer".into(),
            category: ModuleCategory::Controller,
            description: "8-step musical control sequencer with block-invariant internal or external clock".into(),
            inputs: vec![PortSpec::trigger_in("clock", false, "Optional external clock trigger")],
            outputs: vec![
                PortSpec::out_role("cv", SignalDomain::Control, PortRole::Normalized, None, "Slewed step control voltage"),
                PortSpec::out("trig", SignalDomain::Trigger, "Step advance trigger"),
            ],
            params,
            cost: CostEstimate { cpu_units: 3, memory_bytes: 128 },
            is_causal_delay: false,
        }
    }
    fn create_ctx(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let mut p = [0.0; 12];
        for (idx, spec) in desc.params.iter().enumerate() {
            p[idx] = param_or_default(ctx.params, spec)?;
        }
        let clock_connected = ctx.connected_inputs.first().copied().unwrap_or(false);
        Ok(Box::new(Self {
            desc,
            rate: ctx.rate,
            p,
            clock_connected,
            phase: 0.0,
            step_idx: 0,
            slewed: p[3],
            prev_clk: 0.0,
        }))
    }
}

impl Module for SequencerModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let clk = inputs[0];
        let (first, rest) = outputs.split_at_mut(1);
        let cv = &mut first[0][..len];
        let trig = &mut rest[0][..len];
        let steps = (self.p[1].round() as usize).clamp(2, 8);
        let step_hz = f64::from(self.p[0]) / 30.0; // eighth notes
        let dt = step_hz / f64::from(self.rate);
        let slew_alpha = if self.p[2] <= 0.1 {
            1.0
        } else {
            (1.0 / (self.p[2] * 0.001 * self.rate as f32)).clamp(0.0001, 1.0)
        };
        let use_ext = match self.p[11].round() as i32 {
            1 => false,
            2 => true,
            _ => self.clock_connected,
        };
        for i in 0..len {
            let mut fired = false;
            let cur_clk = clk[i];
            let rising = cur_clk > 0.5 && self.prev_clk <= 0.5;
            self.prev_clk = cur_clk;
            if use_ext {
                if rising {
                    fired = true;
                }
            } else {
                self.phase += dt;
                if self.phase >= 1.0 {
                    self.phase -= self.phase.floor();
                    fired = true;
                }
            }
            if fired {
                self.step_idx = (self.step_idx + 1) % steps;
            }
            let target = self.p[3 + (self.step_idx % steps)];
            self.slewed += (target - self.slewed) * slew_alpha;
            cv[i] = self.slewed;
            trig[i] = if fired { 1.0 } else { 0.0 };
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({
            "phase_bits": f64_bits(self.phase),
            "step_idx": self.step_idx,
            "slewed_bits": f32_bits(self.slewed),
            "prev_clk_bits": f32_bits(self.prev_clk),
        })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.phase = f64_from_bits_field(state, "phase_bits")?;
        self.step_idx = usize_field(state, "step_idx")?;
        self.slewed = f32_from_bits_field(state, "slewed_bits")?;
        self.prev_clk = f32_from_bits_field(state, "prev_clk_bits")?;
        Ok(())
    }
}

// ============================================================================
// 4. PROCESSING: filter, delay, saturation
// ============================================================================

struct FilterModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 5], // cutoff, resonance, mode, cutoff_mod_oct, res_mod_amount
    ic1eq: f32,
    ic2eq: f32,
}

impl FilterModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "filter".into(),
            category: ModuleCategory::Processing,
            description: "Zero-delay-feedback TPT State-Variable Filter (LP/BP/HP)".into(),
            inputs: vec![
                PortSpec::audio_in("in", true, "Audio input"),
                PortSpec::control_in("cutoff_mod", false, 0.0, "Cutoff modulation in octaves"),
                PortSpec::control_in("res_mod", false, 0.0, "Resonance modulation"),
            ],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Filtered audio output")],
            params: vec![
                ParamSpec::float("cutoff", "Hz", 20.0, 20000.0, 1200.0, ParamScale::Logarithmic, true, true, 0.12, ModulationRate::Sample, "Filter cutoff frequency"),
                ParamSpec::float("resonance", "norm", 0.05, 0.94, 0.35, ParamScale::Linear, true, true, 0.06, ModulationRate::Control, "Filter resonance"),
                ParamSpec::discrete("mode", "enum", 0, 2, 0, true, "0=lowpass, 1=bandpass, 2=highpass"),
                ParamSpec::float("cutoff_mod_oct", "oct", -4.0, 4.0, 2.0, ParamScale::Bipolar, false, true, 0.2, ModulationRate::Control, "Cutoff modulation depth"),
                ParamSpec::float("res_mod_amount", "ratio", -0.5, 0.5, 0.15, ParamScale::Bipolar, false, true, 0.05, ModulationRate::Control, "Resonance modulation depth"),
            ],
            cost: CostEstimate { cpu_units: 8, memory_bytes: 128 },
            is_causal_delay: false,
        }
    }
    fn create(rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
            param_or_default(params, &desc.params[2])?,
            param_or_default(params, &desc.params[3])?,
            param_or_default(params, &desc.params[4])?,
        ];
        Ok(Box::new(Self { desc, rate, p, ic1eq: 0.0, ic2eq: 0.0 }))
    }
}

impl Module for FilterModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (inp, cmod, rmod) = (inputs[0], inputs[1], inputs[2]);
        let out = &mut outputs[0][..len];
        let mode = self.p[2].round() as i32;
        let sr = self.rate as f32;
        let max_fc = (sr * 0.44).min(20000.0);
        for i in 0..len {
            let fc = (self.p[0] * 2.0f32.powf((cmod[i] * self.p[3]).clamp(-5.0, 5.0))).clamp(20.0, max_fc);
            let res = (self.p[1] + rmod[i] * self.p[4]).clamp(0.05, 0.94);
            // Cytomic TPT SVF (unconditionally stable across audio range)
            let g = (PI * fc / sr).tan();
            let k = 2.0 - 2.0 * res;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            let v0 = inp[i].clamp(-8.0, 8.0);
            let v3 = v0 - self.ic2eq;
            let v1 = a1 * self.ic1eq + a2 * v3;
            let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
            self.ic1eq = (2.0 * v1 - self.ic1eq).clamp(-12.0, 12.0);
            self.ic2eq = (2.0 * v2 - self.ic2eq).clamp(-12.0, 12.0);
            out[i] = match mode {
                0 => v2,
                1 => v1,
                _ => v0 - k * v1 - v2,
            };
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({
            "ic1eq_bits": f32_bits(self.ic1eq),
            "ic2eq_bits": f32_bits(self.ic2eq),
        })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.ic1eq = f32_from_bits_field(state, "ic1eq_bits")?;
        self.ic2eq = f32_from_bits_field(state, "ic2eq_bits")?;
        Ok(())
    }
}

struct DelayModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 4], // delay_ms, feedback, mix, damp
    ring: Vec<f32>,
    cursor: usize,
    lp_state: f32,
}

impl DelayModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "delay".into(),
            category: ModuleCategory::Processing,
            description: "Damped feedback audio delay line".into(),
            inputs: vec![
                PortSpec::audio_in("in", true, "Audio input"),
                PortSpec::control_in("mix_mod", false, 0.0, "Wet mix modulation"),
            ],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Delayed audio output")],
            params: vec![
                ParamSpec::float("delay_ms", "ms", 1.0, 1500.0, 240.0, ParamScale::Logarithmic, false, true, 15.0, ModulationRate::Event, "Delay time in milliseconds"),
                ParamSpec::float("feedback", "ratio", 0.0, 0.92, 0.35, ParamScale::Linear, false, true, 0.06, ModulationRate::Control, "Internal delay feedback"),
                ParamSpec::float("mix", "ratio", 0.0, 1.0, 0.28, ParamScale::Linear, true, true, 0.06, ModulationRate::Control, "Dry/wet blend"),
                ParamSpec::float("damp", "ratio", 0.0, 0.95, 0.35, ParamScale::Linear, false, true, 0.06, ModulationRate::Control, "High-frequency feedback damping"),
            ],
            cost: CostEstimate { cpu_units: 6, memory_bytes: 288_000 },
            is_causal_delay: false,
        }
    }
    fn create(rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
            param_or_default(params, &desc.params[2])?,
            param_or_default(params, &desc.params[3])?,
        ];
        let max_samples = ((rate as f32 * 1.5) as usize).max(64) + 1;
        Ok(Box::new(Self {
            desc,
            rate,
            p,
            ring: vec![0.0; max_samples],
            cursor: 0,
            lp_state: 0.0,
        }))
    }
}

impl Module for DelayModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn runtime_cost(&self) -> CostEstimate {
        CostEstimate {
            cpu_units: self.desc.cost.cpu_units,
            memory_bytes: std::mem::size_of::<Self>() + self.ring.len() * std::mem::size_of::<f32>(),
        }
    }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (inp, mmod) = (inputs[0], inputs[1]);
        let out = &mut outputs[0][..len];
        let ring_len = self.ring.len();
        let delay_samps = ((self.p[0] * 0.001 * self.rate as f32).round() as usize).clamp(1, ring_len - 1);
        let fb = self.p[1];
        let damp = self.p[3];
        for i in 0..len {
            let read_idx = (self.cursor + ring_len - delay_samps) % ring_len;
            let delayed = self.ring[read_idx];
            self.lp_state = self.lp_state * damp + delayed * (1.0 - damp);
            let write_val = (inp[i] + self.lp_state * fb).clamp(-4.0, 4.0);
            self.ring[self.cursor] = write_val;
            self.cursor = (self.cursor + 1) % ring_len;
            let mix = (self.p[2] + mmod[i] * 0.35).clamp(0.0, 1.0);
            out[i] = inp[i] * (1.0 - mix) + self.lp_state * mix;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({
            "cursor": self.cursor,
            "lp_bits": f32_bits(self.lp_state),
            "ring_bits": f32_vec_bits(&self.ring),
        })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.cursor = usize_field(state, "cursor")?;
        self.lp_state = f32_from_bits_field(state, "lp_bits")?;
        let r = f32_vec_from_bits_field(state, "ring_bits")?;
        require(r.len() == self.ring.len(), "delay ring length mismatch")?;
        self.ring = r;
        self.cursor %= self.ring.len();
        Ok(())
    }
}

struct SaturationModule {
    desc: ModuleDescriptor,
    p: [f32; 5], // drive, asymmetry, mix, output_trim, drive_mod_amount
}

impl SaturationModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "saturation".into(),
            category: ModuleCategory::Processing,
            description: "Soft-clipping harmonic saturator with modulatable drive".into(),
            inputs: vec![
                PortSpec::audio_in("in", true, "Audio input"),
                PortSpec::control_in("drive_mod", false, 0.0, "Drive modulation"),
            ],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Saturated audio output")],
            params: vec![
                ParamSpec::float("drive", "ratio", 0.2, 12.0, 2.0, ParamScale::Logarithmic, true, true, 0.2, ModulationRate::Control, "Saturation drive"),
                ParamSpec::float("asymmetry", "norm", -0.5, 0.5, 0.08, ParamScale::Bipolar, false, true, 0.05, ModulationRate::Control, "Even-harmonic bias"),
                ParamSpec::float("mix", "ratio", 0.0, 1.0, 1.0, ParamScale::Linear, false, true, 0.08, ModulationRate::Control, "Dry/wet blend"),
                ParamSpec::float("output_trim", "ratio", 0.1, 2.0, 0.72, ParamScale::Linear, false, true, 0.08, ModulationRate::Control, "Post-saturation trim"),
                ParamSpec::float("drive_mod_amount", "ratio", -4.0, 4.0, 1.2, ParamScale::Bipolar, false, true, 0.15, ModulationRate::Control, "Drive modulation depth"),
            ],
            cost: CostEstimate { cpu_units: 4, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(_rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
            param_or_default(params, &desc.params[2])?,
            param_or_default(params, &desc.params[3])?,
            param_or_default(params, &desc.params[4])?,
        ];
        Ok(Box::new(Self { desc, p }))
    }
}

impl Module for SaturationModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (inp, dmod) = (inputs[0], inputs[1]);
        let out = &mut outputs[0][..len];
        let asym = self.p[1];
        let asym_dc = asym.tanh();
        let mix = self.p[2];
        let trim = self.p[3];
        for i in 0..len {
            let drv = (self.p[0] + dmod[i] * self.p[4]).clamp(0.15, 16.0);
            let wet = (inp[i] * drv + asym).tanh() - asym_dc;
            out[i] = (inp[i] * (1.0 - mix) + wet * mix) * trim;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({}) }
    fn restore_state(&mut self, _state: &Value) -> Result<()> { Ok(()) }
}

// ============================================================================
// 5. ANALYSIS: rms, peak, spectral_energy
// ============================================================================

struct RmsModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 2], // smooth_ms, gain
    mean_sq: f32,
}

impl RmsModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "rms".into(),
            category: ModuleCategory::Analysis,
            description: "Audio-to-control smoothed RMS amplitude analyzer".into(),
            inputs: vec![PortSpec::audio_in("in", true, "Audio signal to measure")],
            outputs: vec![PortSpec::out("out", SignalDomain::Control, "Smoothed RMS control value")],
            params: vec![
                ParamSpec::float("smooth_ms", "ms", 2.0, 1000.0, 80.0, ParamScale::Logarithmic, false, true, 10.0, ModulationRate::Control, "RMS integration window"),
                ParamSpec::float("gain", "ratio", 0.1, 8.0, 1.0, ParamScale::Linear, false, true, 0.1, ModulationRate::Control, "Readout scaling"),
            ],
            cost: CostEstimate { cpu_units: 3, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
        ];
        Ok(Box::new(Self { desc, rate, p, mean_sq: 0.0 }))
    }
}

impl Module for RmsModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn observation_spec(&self) -> &[ObservationSpec] {
        static SPEC: OnceLock<Vec<ObservationSpec>> = OnceLock::new();
        SPEC.get_or_init(|| vec![ObservationSpec { name: "rms".into(), unit: "norm".into(), min: 0.0, max: 4.0 }])
    }
    fn observe(&self, destination: &mut [f32]) {
        if let Some(slot) = destination.first_mut() {
            *slot = (self.mean_sq.max(0.0).sqrt() * self.p[1]).clamp(0.0, 4.0);
        }
    }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let inp = inputs[0];
        let out = &mut outputs[0][..len];
        let alpha = (-1.0 / (self.p[0] * 0.001 * self.rate as f32).max(1.0)).exp();
        let one_m = 1.0 - alpha;
        for i in 0..len {
            let sq = inp[i] * inp[i];
            self.mean_sq = self.mean_sq * alpha + sq * one_m;
            out[i] = (self.mean_sq.max(0.0).sqrt() * self.p[1]).clamp(0.0, 4.0);
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({ "mean_sq_bits": f32_bits(self.mean_sq) }) }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.mean_sq = f32_from_bits_field(state, "mean_sq_bits")?;
        Ok(())
    }
}

struct PeakModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 2], // attack_ms, release_ms
    env: f32,
}

impl PeakModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "peak".into(),
            category: ModuleCategory::Analysis,
            description: "Audio-to-control attack/release peak follower".into(),
            inputs: vec![PortSpec::audio_in("in", true, "Audio signal to measure")],
            outputs: vec![PortSpec::out("out", SignalDomain::Control, "Peak envelope control output")],
            params: vec![
                ParamSpec::float("attack_ms", "ms", 0.5, 200.0, 4.0, ParamScale::Logarithmic, false, true, 2.0, ModulationRate::Control, "Attack time"),
                ParamSpec::float("release_ms", "ms", 5.0, 2000.0, 120.0, ParamScale::Logarithmic, false, true, 15.0, ModulationRate::Control, "Release time"),
            ],
            cost: CostEstimate { cpu_units: 3, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
        ];
        Ok(Box::new(Self { desc, rate, p, env: 0.0 }))
    }
}

impl Module for PeakModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let inp = inputs[0];
        let out = &mut outputs[0][..len];
        let a_atk = (-1.0 / (self.p[0] * 0.001 * self.rate as f32).max(1.0)).exp();
        let a_rel = (-1.0 / (self.p[1] * 0.001 * self.rate as f32).max(1.0)).exp();
        for i in 0..len {
            let x = inp[i].abs();
            let coeff = if x > self.env { a_atk } else { a_rel };
            self.env = self.env * coeff + x * (1.0 - coeff);
            out[i] = self.env.clamp(0.0, 4.0);
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({ "env_bits": f32_bits(self.env) }) }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.env = f32_from_bits_field(state, "env_bits")?;
        Ok(())
    }
}

struct SpectralEnergyModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 2], // split_hz, smooth_ms
    lp_state: f32,
    low_e: f32,
    high_e: f32,
}

impl SpectralEnergyModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "spectral_energy".into(),
            category: ModuleCategory::Analysis,
            description: "Normalized high-band spectral energy ratio [0..1] via one-pole crossover".into(),
            inputs: vec![PortSpec::audio_in("in", true, "Audio input")],
            outputs: vec![PortSpec::out("out", SignalDomain::Control, "Normalized brightness/high-band ratio [0..1]")],
            params: vec![
                ParamSpec::float("split_hz", "Hz", 150.0, 8000.0, 1200.0, ParamScale::Logarithmic, false, true, 120.0, ModulationRate::Control, "Low/high crossover frequency"),
                ParamSpec::float("smooth_ms", "ms", 5.0, 1000.0, 90.0, ParamScale::Logarithmic, false, true, 10.0, ModulationRate::Control, "Energy smoothing time"),
            ],
            cost: CostEstimate { cpu_units: 4, memory_bytes: 96 },
            is_causal_delay: false,
        }
    }
    fn create(rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
        ];
        Ok(Box::new(Self { desc, rate, p, lp_state: 0.0, low_e: 0.0, high_e: 0.0 }))
    }
}

impl Module for SpectralEnergyModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn observation_spec(&self) -> &[ObservationSpec] {
        static SPEC: OnceLock<Vec<ObservationSpec>> = OnceLock::new();
        SPEC.get_or_init(|| vec![ObservationSpec { name: "spectral_brightness".into(), unit: "ratio".into(), min: 0.0, max: 1.0 }])
    }
    fn observe(&self, destination: &mut [f32]) {
        if let Some(slot) = destination.first_mut() {
            let total = self.low_e + self.high_e + 1e-9;
            *slot = (self.high_e / total).clamp(0.0, 1.0);
        }
    }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let inp = inputs[0];
        let out = &mut outputs[0][..len];
        let lp_a = (-TAU * self.p[0] / self.rate as f32).exp();
        let sm_a = (-1.0 / (self.p[1] * 0.001 * self.rate as f32).max(1.0)).exp();
        for i in 0..len {
            let x = inp[i];
            self.lp_state = self.lp_state * lp_a + x * (1.0 - lp_a);
            let lo = self.lp_state;
            let hi = x - lo;
            self.low_e = self.low_e * sm_a + lo * lo * (1.0 - sm_a);
            self.high_e = self.high_e * sm_a + hi * hi * (1.0 - sm_a);
            let total = self.low_e + self.high_e + 1e-9;
            out[i] = (self.high_e / total).clamp(0.0, 1.0);
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({
            "lp_bits": f32_bits(self.lp_state),
            "low_e_bits": f32_bits(self.low_e),
            "high_e_bits": f32_bits(self.high_e),
        })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.lp_state = f32_from_bits_field(state, "lp_bits")?;
        self.low_e = f32_from_bits_field(state, "low_e_bits")?;
        self.high_e = f32_from_bits_field(state, "high_e_bits")?;
        Ok(())
    }
}

// ============================================================================
// 6. ROUTING & CLOSED-LOOP CONTROL:
//    mixer, feedback_delay, control_delay, regulator, control_to_audio
// ============================================================================

struct MixerModule {
    desc: ModuleDescriptor,
    p: [f32; 5], // gain_1..gain_4, master
}

impl MixerModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "mixer".into(),
            category: ModuleCategory::Routing,
            description: "4-channel weighted audio mixer with master trim".into(),
            inputs: vec![
                PortSpec::audio_in("in_1", false, "Channel 1 audio"),
                PortSpec::audio_in("in_2", false, "Channel 2 audio"),
                PortSpec::audio_in("in_3", false, "Channel 3 audio"),
                PortSpec::audio_in("in_4", false, "Channel 4 audio"),
            ],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Mixed audio output")],
            params: vec![
                ParamSpec::float("gain_1", "ratio", 0.0, 2.0, 1.0, ParamScale::Linear, false, true, 0.08, ModulationRate::Block, "Channel 1 gain"),
                ParamSpec::float("gain_2", "ratio", 0.0, 2.0, 1.0, ParamScale::Linear, false, true, 0.08, ModulationRate::Block, "Channel 2 gain"),
                ParamSpec::float("gain_3", "ratio", 0.0, 2.0, 1.0, ParamScale::Linear, false, true, 0.08, ModulationRate::Block, "Channel 3 gain"),
                ParamSpec::float("gain_4", "ratio", 0.0, 2.0, 1.0, ParamScale::Linear, false, true, 0.08, ModulationRate::Block, "Channel 4 gain"),
                ParamSpec::float("master", "ratio", 0.0, 2.0, 0.85, ParamScale::Linear, false, true, 0.05, ModulationRate::Block, "Master output gain"),
            ],
            cost: CostEstimate { cpu_units: 3, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(_rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
            param_or_default(params, &desc.params[2])?,
            param_or_default(params, &desc.params[3])?,
            param_or_default(params, &desc.params[4])?,
        ];
        Ok(Box::new(Self { desc, p }))
    }
}

impl Module for MixerModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let out = &mut outputs[0][..len];
        for i in 0..len {
            let sum = inputs[0][i] * self.p[0]
                + inputs[1][i] * self.p[1]
                + inputs[2][i] * self.p[2]
                + inputs[3][i] * self.p[3];
            out[i] = sum * self.p[4];
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({}) }
    fn restore_state(&mut self, _state: &Value) -> Result<()> { Ok(()) }
}

struct CausalDelayModule {
    desc: ModuleDescriptor,
    p: [f32; 2], // delay_blocks, gain
    ring: Vec<f32>,
    cursor: usize,
    clip_bound: f32,
}

impl CausalDelayModule {
    fn desc_audio() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "feedback_delay".into(),
            category: ModuleCategory::Routing,
            description: "Explicit causal audio feedback delay (>= 1 block) that safely breaks cycles".into(),
            inputs: vec![PortSpec::audio_in("in", true, "Audio feedback input")],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Causally delayed audio output")],
            params: vec![
                ParamSpec::discrete("delay_blocks", "blocks", 1, 64, 1, true, "Causal delay in 128-sample blocks"),
                ParamSpec::float("gain", "ratio", -0.98, 0.98, 0.5, ParamScale::Bipolar, false, true, 0.06, ModulationRate::Block, "Bounded feedback gain"),
            ],
            cost: CostEstimate { cpu_units: 2, memory_bytes: 64 * MODULAR_BLOCK * 4 },
            is_causal_delay: true,
        }
    }

    fn desc_control() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "control_delay".into(),
            category: ModuleCategory::Routing,
            description: "Explicit causal control feedback delay (>= 1 block) for closed-loop controllers".into(),
            inputs: vec![PortSpec::control_in("in", true, 0.0, "Control feedback input")],
            outputs: vec![PortSpec::out("out", SignalDomain::Control, "Causally delayed control output")],
            params: vec![
                ParamSpec::discrete("delay_blocks", "blocks", 1, 64, 1, true, "Causal delay in 128-sample blocks"),
                ParamSpec::float("gain", "ratio", -2.0, 2.0, 1.0, ParamScale::Bipolar, false, true, 0.08, ModulationRate::Block, "Feedback scaling"),
            ],
            cost: CostEstimate { cpu_units: 2, memory_bytes: 64 * MODULAR_BLOCK * 4 },
            is_causal_delay: true,
        }
    }

    fn create_audio(_rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc_audio();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
        ];
        let delay_samps = (p[0].round() as usize).clamp(1, 64) * MODULAR_BLOCK;
        Ok(Box::new(Self {
            desc,
            p,
            ring: vec![0.0; delay_samps],
            cursor: 0,
            clip_bound: 4.0,
        }))
    }

    fn create_control(_rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc_control();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
        ];
        let delay_samps = (p[0].round() as usize).clamp(1, 64) * MODULAR_BLOCK;
        Ok(Box::new(Self {
            desc,
            p,
            ring: vec![0.0; delay_samps],
            cursor: 0,
            clip_bound: 8.0,
        }))
    }
}

impl Module for CausalDelayModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> {
        validate_and_set(&self.desc.params, &mut self.p, name, value)?;
        if name == "delay_blocks" {
            let new_len = (self.p[0].round() as usize).clamp(1, 64) * MODULAR_BLOCK;
            if new_len != self.ring.len() {
                self.ring = vec![0.0; new_len];
                self.cursor = 0;
            }
        }
        Ok(())
    }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn runtime_cost(&self) -> CostEstimate {
        CostEstimate {
            cpu_units: self.desc.cost.cpu_units,
            memory_bytes: std::mem::size_of::<Self>() + self.ring.len() * std::mem::size_of::<f32>(),
        }
    }
    fn process(&mut self, _inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let out = &mut outputs[0][..len];
        let rlen = self.ring.len();
        for i in 0..len {
            out[i] = (self.ring[(self.cursor + i) % rlen] * self.p[1]).clamp(-self.clip_bound, self.clip_bound);
        }
        Ok(())
    }
    fn commit_delay(&mut self, inputs: &[&[f32]], len: usize) -> Result<()> {
        let inp = inputs[0];
        let rlen = self.ring.len();
        for &sample in &inp[..len] {
            self.ring[self.cursor] = sample.clamp(-self.clip_bound, self.clip_bound);
            self.cursor = (self.cursor + 1) % rlen;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({
            "cursor": self.cursor,
            "ring_bits": f32_vec_bits(&self.ring),
        })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        let expected = (self.p[0].round() as usize).clamp(1, 64) * MODULAR_BLOCK;
        let r = f32_vec_from_bits_field(state, "ring_bits")?;
        require(
            r.len() == expected,
            format!("causal delay ring size mismatch: expected {expected}, got {}", r.len()),
        )?;
        let cursor = usize_field(state, "cursor")?;
        require(
            cursor < expected,
            format!("causal delay cursor {cursor} out of bounds for ring {expected}"),
        )?;
        self.ring = r;
        self.cursor = cursor;
        Ok(())
    }
}

struct RegulatorModule {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 7], // target, kp, ki, explore_gain, out_min, out_max, leak
    integrator: f32,
}

impl RegulatorModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "regulator".into(),
            category: ModuleCategory::Controller,
            description: "Homeostatic closed-loop PI controller with live-adjustable target and exploration bias".into(),
            inputs: vec![
                PortSpec::control_in("measure", true, 0.0, "Observed analysis metric (e.g. RMS or brightness)"),
                PortSpec::control_in("explore_in", false, 0.0, "Optional exploratory perturbation (e.g. random walk)"),
            ],
            outputs: vec![
                PortSpec::out("out", SignalDomain::Control, "Bounded regulatory control output"),
                PortSpec::out("error", SignalDomain::Control, "Instantaneous (target - measure) error"),
            ],
            params: vec![
                ParamSpec::float("target", "norm", 0.0, 1.5, 0.30, ParamScale::Linear, true, true, 0.05, ModulationRate::Control, "Target operating point"),
                ParamSpec::float("kp", "ratio", -4.0, 4.0, 1.2, ParamScale::Bipolar, false, true, 0.15, ModulationRate::Control, "Proportional gain"),
                ParamSpec::float("ki", "1/s", -4.0, 4.0, 0.65, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Control, "Integral gain"),
                ParamSpec::float("explore_gain", "ratio", 0.0, 2.0, 0.35, ParamScale::Linear, true, true, 0.08, ModulationRate::Control, "Weight of explore_in perturbation"),
                ParamSpec::float("out_min", "norm", -4.0, 4.0, -1.5, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Control, "Minimum control output"),
                ParamSpec::float("out_max", "norm", -4.0, 4.0, 1.5, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Control, "Maximum control output"),
                ParamSpec::float("leak", "1/s", 0.0, 2.0, 0.12, ParamScale::Linear, false, true, 0.04, ModulationRate::Control, "Integrator leak rate preventing windup"),
            ],
            cost: CostEstimate { cpu_units: 3, memory_bytes: 96 },
            is_causal_delay: false,
        }
    }
    fn create(rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let mut p = [0.0; 7];
        for (idx, spec) in desc.params.iter().enumerate() {
            p[idx] = param_or_default(params, spec)?;
        }
        Ok(Box::new(Self { desc, rate, p, integrator: 0.0 }))
    }
}

impl Module for RegulatorModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn observation_spec(&self) -> &[ObservationSpec] {
        static SPEC: OnceLock<Vec<ObservationSpec>> = OnceLock::new();
        SPEC.get_or_init(|| vec![ObservationSpec { name: "regulator_integrator".into(), unit: "norm".into(), min: -4.0, max: 4.0 }])
    }
    fn observe(&self, destination: &mut [f32]) {
        if let Some(slot) = destination.first_mut() {
            *slot = self.integrator;
        }
    }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (measure, explore) = (inputs[0], inputs[1]);
        let (first, rest) = outputs.split_at_mut(1);
        let out = &mut first[0][..len];
        let err_out = &mut rest[0][..len];
        let dt = 1.0 / self.rate as f32;
        let lo = self.p[4].min(self.p[5]);
        let hi = self.p[4].max(self.p[5]);
        let leak_decay = (1.0 - self.p[6] * dt).clamp(0.0, 1.0);
        for i in 0..len {
            let err = self.p[0] - measure[i];
            self.integrator = (self.integrator * leak_decay + err * self.p[2] * dt).clamp(lo, hi);
            let u = self.p[1] * err + self.integrator + explore[i] * self.p[3];
            out[i] = u.clamp(lo, hi);
            err_out[i] = err;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({ "integrator_bits": f32_bits(self.integrator) }) }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.integrator = f32_from_bits_field(state, "integrator_bits")?;
        Ok(())
    }
}

struct ControlToAudioModule {
    desc: ModuleDescriptor,
    p: [f32; 2], // gain, offset
}

impl ControlToAudioModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "control_to_audio".into(),
            category: ModuleCategory::Routing,
            description: "Explicit typed bridge converting a control signal into an audio signal".into(),
            inputs: vec![PortSpec::control_in("in", true, 0.0, "Control input")],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Audio output")],
            params: vec![
                ParamSpec::float("gain", "ratio", -4.0, 4.0, 1.0, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Block, "Bridge gain"),
                ParamSpec::float("offset", "norm", -2.0, 2.0, 0.0, ParamScale::Bipolar, false, true, 0.05, ModulationRate::Block, "Bridge DC offset"),
            ],
            cost: CostEstimate { cpu_units: 1, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(_rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(params, &desc.params[0])?,
            param_or_default(params, &desc.params[1])?,
        ];
        Ok(Box::new(Self { desc, p }))
    }
}

impl Module for ControlToAudioModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { validate_and_set(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { build_params_map(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let inp = inputs[0];
        let out = &mut outputs[0][..len];
        for i in 0..len {
            out[i] = inp[i] * self.p[0] + self.p[1];
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({}) }
    fn restore_state(&mut self, _state: &Value) -> Result<()> { Ok(()) }
}

/// Register the 23 foundational modules into a `ModuleRegistry`.
pub fn register_foundational_modules(reg: &mut ModuleRegistry) -> Result<()> {
    let specs: Vec<(ModuleDescriptor, crate::modular::contract::ModuleFactory)> = vec![
        (AddModule::desc(), AddModule::create),
        (MultiplyModule::desc(), MultiplyModule::create),
        (SineShaperModule::desc(), SineShaperModule::create),
        (ExpCurveModule::desc(), ExpCurveModule::create),
        (ClampModule::desc(), ClampModule::create),
        (OscillatorModule::desc(), OscillatorModule::create),
        (NoiseModule::desc(), NoiseModule::create),
        (PulseModule::desc(), PulseModule::create),
        (LfoModule::desc(), LfoModule::create),
        (EnvelopeModule::desc(), EnvelopeModule::create),
        (RandomWalkModule::desc(), RandomWalkModule::create),
        (FilterModule::desc(), FilterModule::create),
        (DelayModule::desc(), DelayModule::create),
        (SaturationModule::desc(), SaturationModule::create),
        (RmsModule::desc(), RmsModule::create),
        (PeakModule::desc(), PeakModule::create),
        (SpectralEnergyModule::desc(), SpectralEnergyModule::create),
        (MixerModule::desc(), MixerModule::create),
        (CausalDelayModule::desc_audio(), CausalDelayModule::create_audio),
        (CausalDelayModule::desc_control(), CausalDelayModule::create_control),
        (RegulatorModule::desc(), RegulatorModule::create),
        (ControlToAudioModule::desc(), ControlToAudioModule::create),
    ];
    for (d, f) in specs {
        reg.register(d, f)?;
    }
    reg.register_with_context(SequencerModule::desc(), SequencerModule::create_ctx)?;
    Ok(())
}

/// Build the default registry containing foundational + adapter + Ember modules.
pub fn default_registry() -> ModuleRegistry {
    let mut reg = ModuleRegistry::new();
    register_foundational_modules(&mut reg)
        .expect("foundational module registration must succeed");
    crate::modular::adapters::register_adapters(&mut reg)
        .expect("adapter module registration must succeed");
    crate::modular::ember::register_ember_modules(&mut reg)
        .expect("ember module registration must succeed");
    reg
}
