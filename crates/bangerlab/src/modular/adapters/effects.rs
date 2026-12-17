//! Stereo FX & routing adapters wrapping BangerLab's authoritative DSP processors:
//! `fx.hpf`, `fx.drive`, `fx.chorus`, `fx.pingpong`, `fx.air`, `fx.hall`, `fx.master_glue`,
//! `stereo.pan`, `stereo.mix`.

use crate::{
    dsp::{AirShelf, Chorus, HallReverb, MasterGlue, PingPongDelay, Stereo, TrackHpf},
    modular::contract::{
        param_or_default, CostEstimate, ModulationRate, Module, ModuleBuildContext, ModuleCategory,
        ModuleDescriptor, ModuleRegistry, ParamScale, ParamSpec, PortRole, PortSpec, SignalDomain,
        MODULAR_BLOCK,
    },
    Result,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn map_params(specs: &[ParamSpec], vals: &[f32]) -> BTreeMap<String, f32> {
    specs
        .iter()
        .zip(vals.iter())
        .map(|(s, &v)| (s.name.clone(), v))
        .collect()
}

fn set_checked(specs: &[ParamSpec], vals: &mut [f32], name: &str, value: f32) -> Result<()> {
    let idx = specs
        .iter()
        .position(|s| s.name == name)
        .ok_or_else(|| format!("unknown parameter '{name}'"))?;
    specs[idx].validate_value(value)?;
    vals[idx] = value;
    Ok(())
}

fn stereo_in_ports() -> Vec<PortSpec> {
    vec![
        PortSpec::audio_in_role("in_l", PortRole::AudioLeft, Some("stereo_in"), true, "Left audio input"),
        PortSpec::audio_in_role("in_r", PortRole::AudioRight, Some("stereo_in"), false, "Right audio input (defaults to in_l if unconnected)"),
    ]
}

fn stereo_out_ports() -> Vec<PortSpec> {
    vec![
        PortSpec::out_role("out_l", SignalDomain::Audio, PortRole::AudioLeft, Some("stereo_out"), "Left audio output"),
        PortSpec::out_role("out_r", SignalDomain::Audio, PortRole::AudioRight, Some("stereo_out"), "Right audio output"),
    ]
}

// ----------------------------------------------------------------------------
// fx.hpf — 2nd-order Butterworth stereo highpass filter
// ----------------------------------------------------------------------------
struct HpfAdapter {
    desc: ModuleDescriptor,
    rate: u32,
    r_connected: bool,
    p: [f32; 1], // hz
    hpf: TrackHpf,
}

impl HpfAdapter {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "fx.hpf".into(),
            category: ModuleCategory::Effect,
            description: "BangerLab 12 dB/oct Butterworth stereo highpass filter".into(),
            inputs: stereo_in_ports(),
            outputs: stereo_out_ports(),
            params: vec![ParamSpec::float("hz", "Hz", 20.0, 2000.0, 80.0, ParamScale::Logarithmic, false, true, 15.0, ModulationRate::Block, "Highpass cutoff")],
            cost: CostEstimate { cpu_units: 4, memory_bytes: 96 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [param_or_default(ctx.params, &desc.params[0])?];
        let hpf = TrackHpf::new(p[0], ctx.rate);
        let r_connected = ctx.connected_inputs.get(1).copied().unwrap_or(false);
        Ok(Box::new(Self { desc, rate: ctx.rate, r_connected, p, hpf }))
    }
}

impl Module for HpfAdapter {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> {
        set_checked(&self.desc.params, &mut self.p, name, value)?;
        self.hpf.set_hz(self.p[0], self.rate);
        Ok(())
    }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (il, ir) = (inputs[0], if self.r_connected { inputs[1] } else { inputs[0] });
        let (o0, o1) = outputs.split_at_mut(1);
        let (ol, or) = (&mut o0[0][..len], &mut o1[0][..len]);
        for i in 0..len {
            let mut s = [il[i], ir[i]];
            self.hpf.process(&mut s);
            ol[i] = s[0];
            or[i] = s[1];
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { self.hpf.snapshot_json() }
    fn restore_state(&mut self, state: &Value) -> Result<()> { self.hpf.restore_json(state) }
}

// ----------------------------------------------------------------------------
// fx.drive — Exact parity with render.rs stereo asymmetric drive
// ----------------------------------------------------------------------------
struct DriveAdapter {
    desc: ModuleDescriptor,
    r_connected: bool,
    p: [f32; 2], // drive, mod_amount
}

impl DriveAdapter {
    fn desc() -> ModuleDescriptor {
        let mut inputs = stereo_in_ports();
        inputs.push(PortSpec::control_in_role("drive_mod", PortRole::Normalized, false, 0.0, "Additive drive modulation"));
        ModuleDescriptor {
            kind: "fx.drive".into(),
            category: ModuleCategory::Effect,
            description: "BangerLab asymmetric tanh stereo track drive (exact render.rs parity)".into(),
            inputs,
            outputs: stereo_out_ports(),
            params: vec![
                ParamSpec::float("drive", "norm", 0.0, 1.0, 0.35, ParamScale::Linear, true, true, 0.06, ModulationRate::Control, "Drive amount"),
                ParamSpec::float("mod_amount", "ratio", -1.0, 1.0, 0.35, ParamScale::Bipolar, false, true, 0.06, ModulationRate::Control, "Modulation depth"),
            ],
            cost: CostEstimate { cpu_units: 4, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(ctx.params, &desc.params[0])?,
            param_or_default(ctx.params, &desc.params[1])?,
        ];
        let r_connected = ctx.connected_inputs.get(1).copied().unwrap_or(false);
        Ok(Box::new(Self { desc, r_connected, p }))
    }
}

impl Module for DriveAdapter {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { set_checked(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (il, ir, dmod) = (inputs[0], if self.r_connected { inputs[1] } else { inputs[0] }, inputs[2]);
        let (o0, o1) = outputs.split_at_mut(1);
        let (ol, or) = (&mut o0[0][..len], &mut o1[0][..len]);
        for i in 0..len {
            let drive = (self.p[0] + dmod[i] * self.p[1]).clamp(0.0, 1.0);
            if drive <= 0.0 {
                ol[i] = il[i];
                or[i] = ir[i];
            } else {
                let pre = 1.0 + 4.5 * drive;
                let norm = 1.0 / pre.tanh();
                let trim = 1.0 - 0.18 * drive;
                for (src, dst) in [(il[i], &mut ol[i]), (ir[i], &mut or[i])] {
                    let sat = (src * pre + 0.12 * drive * src * src).tanh() * norm;
                    *dst = (src + drive * (sat - src)) * trim;
                }
            }
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({}) }
    fn restore_state(&mut self, _state: &Value) -> Result<()> { Ok(()) }
}

// ----------------------------------------------------------------------------
// fx.chorus — Quadrature BBD stereo ensemble chorus
// ----------------------------------------------------------------------------
struct ChorusAdapter {
    desc: ModuleDescriptor,
    r_connected: bool,
    p: [f32; 2], // amount, mod_amount
    chorus: Chorus,
}

impl ChorusAdapter {
    fn desc() -> ModuleDescriptor {
        let mut inputs = stereo_in_ports();
        inputs.push(PortSpec::control_in_role("amount_mod", PortRole::Normalized, false, 0.0, "Chorus depth modulation"));
        ModuleDescriptor {
            kind: "fx.chorus".into(),
            category: ModuleCategory::Effect,
            description: "BangerLab analog BBD dual-LFO quadrature stereo ensemble chorus".into(),
            inputs,
            outputs: stereo_out_ports(),
            params: vec![
                ParamSpec::float("amount", "norm", 0.0, 1.0, 0.45, ParamScale::Linear, true, true, 0.06, ModulationRate::Block, "Chorus amount"),
                ParamSpec::float("mod_amount", "ratio", -1.0, 1.0, 0.35, ParamScale::Bipolar, false, true, 0.06, ModulationRate::Control, "Modulation depth"),
            ],
            cost: CostEstimate { cpu_units: 8, memory_bytes: 16_384 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(ctx.params, &desc.params[0])?,
            param_or_default(ctx.params, &desc.params[1])?,
        ];
        let r_connected = ctx.connected_inputs.get(1).copied().unwrap_or(false);
        let chorus = Chorus::new(ctx.rate, p[0]);
        Ok(Box::new(Self { desc, r_connected, p, chorus }))
    }
}

impl Module for ChorusAdapter {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> {
        set_checked(&self.desc.params, &mut self.p, name, value)?;
        if name == "amount" {
            self.chorus.set_amount(value);
        }
        Ok(())
    }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn runtime_cost(&self) -> CostEstimate {
        CostEstimate {
            cpu_units: self.desc.cost.cpu_units,
            memory_bytes: self.chorus.memory_bytes(),
        }
    }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (il, ir, amod) = (inputs[0], if self.r_connected { inputs[1] } else { inputs[0] }, inputs[2]);
        let (o0, o1) = outputs.split_at_mut(1);
        let (ol, or) = (&mut o0[0][..len], &mut o1[0][..len]);
        self.chorus.set_amount((self.p[0] + amod[0] * self.p[1]).clamp(0.0, 1.0));
        for i in 0..len {
            let mut s = [il[i], ir[i]];
            self.chorus.process(&mut s);
            ol[i] = s[0];
            or[i] = s[1];
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { self.chorus.snapshot_json() }
    fn restore_state(&mut self, state: &Value) -> Result<()> { self.chorus.restore_json(state) }
}

// ----------------------------------------------------------------------------
// fx.pingpong — Tempo-synced stereo ping-pong tape delay
// ----------------------------------------------------------------------------
struct PingPongAdapter {
    desc: ModuleDescriptor,
    r_connected: bool,
    p: [f32; 2], // amount, mod_amount
    delay: PingPongDelay,
}

impl PingPongAdapter {
    fn desc() -> ModuleDescriptor {
        let mut inputs = stereo_in_ports();
        inputs.push(PortSpec::control_in_role("amount_mod", PortRole::Normalized, false, 0.0, "Wet/feedback amount modulation"));
        ModuleDescriptor {
            kind: "fx.pingpong".into(),
            category: ModuleCategory::Effect,
            description: "BangerLab tempo-synced stereo ping-pong tape delay (bpm set in config)".into(),
            inputs,
            outputs: stereo_out_ports(),
            params: vec![
                ParamSpec::float("amount", "norm", 0.0, 1.0, 0.40, ParamScale::Linear, true, true, 0.06, ModulationRate::Block, "Delay wet & feedback intensity"),
                ParamSpec::float("mod_amount", "ratio", -1.0, 1.0, 0.35, ParamScale::Bipolar, false, true, 0.06, ModulationRate::Control, "Modulation depth"),
            ],
            cost: CostEstimate { cpu_units: 7, memory_bytes: 400_000 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(ctx.params, &desc.params[0])?,
            param_or_default(ctx.params, &desc.params[1])?,
        ];
        let bpm = ctx
            .config
            .get("bpm")
            .and_then(|v| v.as_f64())
            .unwrap_or(112.0)
            .clamp(40.0, 240.0);
        let tempo_us = (60_000_000.0 / bpm).round() as u32;
        let delay = PingPongDelay::new(ctx.rate, tempo_us, p[0]);
        let r_connected = ctx.connected_inputs.get(1).copied().unwrap_or(false);
        Ok(Box::new(Self { desc, r_connected, p, delay }))
    }
}

impl Module for PingPongAdapter {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> {
        set_checked(&self.desc.params, &mut self.p, name, value)?;
        if name == "amount" {
            self.delay.set_amount(value);
        }
        Ok(())
    }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn runtime_cost(&self) -> CostEstimate {
        CostEstimate {
            cpu_units: self.desc.cost.cpu_units,
            memory_bytes: self.delay.memory_bytes(),
        }
    }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (il, ir, amod) = (inputs[0], if self.r_connected { inputs[1] } else { inputs[0] }, inputs[2]);
        let (o0, o1) = outputs.split_at_mut(1);
        let (ol, or) = (&mut o0[0][..len], &mut o1[0][..len]);
        self.delay.set_amount((self.p[0] + amod[0] * self.p[1]).clamp(0.0, 1.0));
        for i in 0..len {
            let mut s = [il[i], ir[i]];
            self.delay.process(&mut s);
            ol[i] = s[0];
            or[i] = s[1];
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { self.delay.snapshot_json() }
    fn restore_state(&mut self, state: &Value) -> Result<()> { self.delay.restore_json(state) }
}

// ----------------------------------------------------------------------------
// fx.air — 6 kHz stereo air shelf shimmer
// ----------------------------------------------------------------------------
struct AirAdapter {
    desc: ModuleDescriptor,
    r_connected: bool,
    p: [f32; 2], // amount, mod_amount
    air: AirShelf,
}

impl AirAdapter {
    fn desc() -> ModuleDescriptor {
        let mut inputs = stereo_in_ports();
        inputs.push(PortSpec::control_in_role("amount_mod", PortRole::Normalized, false, 0.0, "Air shimmer modulation"));
        ModuleDescriptor {
            kind: "fx.air".into(),
            category: ModuleCategory::Effect,
            description: "BangerLab 6 kHz high-shelf air shimmer extractor".into(),
            inputs,
            outputs: stereo_out_ports(),
            params: vec![
                ParamSpec::float("amount", "norm", 0.0, 1.0, 0.35, ParamScale::Linear, true, true, 0.06, ModulationRate::Block, "Air shelf intensity"),
                ParamSpec::float("mod_amount", "ratio", -1.0, 1.0, 0.35, ParamScale::Bipolar, false, true, 0.06, ModulationRate::Control, "Modulation depth"),
            ],
            cost: CostEstimate { cpu_units: 3, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(ctx.params, &desc.params[0])?,
            param_or_default(ctx.params, &desc.params[1])?,
        ];
        let air = AirShelf::new(ctx.rate, p[0]);
        let r_connected = ctx.connected_inputs.get(1).copied().unwrap_or(false);
        Ok(Box::new(Self { desc, r_connected, p, air }))
    }
}

impl Module for AirAdapter {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> {
        set_checked(&self.desc.params, &mut self.p, name, value)?;
        if name == "amount" {
            self.air.set_amount(value);
        }
        Ok(())
    }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (il, ir, amod) = (inputs[0], if self.r_connected { inputs[1] } else { inputs[0] }, inputs[2]);
        let (o0, o1) = outputs.split_at_mut(1);
        let (ol, or) = (&mut o0[0][..len], &mut o1[0][..len]);
        self.air.set_amount((self.p[0] + amod[0] * self.p[1]).clamp(0.0, 1.0));
        for i in 0..len {
            let mut s = [il[i], ir[i]];
            self.air.process(&mut s);
            ol[i] = s[0];
            or[i] = s[1];
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { self.air.snapshot_json() }
    fn restore_state(&mut self, state: &Value) -> Result<()> { self.air.restore_json(state) }
}

// ----------------------------------------------------------------------------
// fx.hall — 8-line Walsh-Hadamard FDN modulated cathedral hall reverb
// ----------------------------------------------------------------------------
struct HallAdapter {
    desc: ModuleDescriptor,
    r_connected: bool,
    p: [f32; 2], // mix, mod_amount
    hall: HallReverb,
    in_buf: [Stereo; MODULAR_BLOCK],
    wet_buf: [Stereo; MODULAR_BLOCK],
}

impl HallAdapter {
    fn desc() -> ModuleDescriptor {
        let mut inputs = stereo_in_ports();
        inputs.push(PortSpec::control_in_role("mix_mod", PortRole::Normalized, false, 0.0, "Wet mix modulation"));
        ModuleDescriptor {
            kind: "fx.hall".into(),
            category: ModuleCategory::Effect,
            description: "BangerLab 8-line Walsh-Hadamard FDN modulated hall reverb (decay_s/damping_hz/low_cut_hz in config)".into(),
            inputs,
            outputs: stereo_out_ports(),
            params: vec![
                ParamSpec::float("mix", "ratio", 0.0, 1.0, 0.28, ParamScale::Linear, true, true, 0.06, ModulationRate::Control, "Wet reverb blend (1.0 = send/return wet-only)"),
                ParamSpec::float("mod_amount", "ratio", -0.6, 0.6, 0.25, ParamScale::Bipolar, false, true, 0.05, ModulationRate::Control, "Mix modulation depth"),
            ],
            cost: CostEstimate { cpu_units: 18, memory_bytes: 120_000 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(ctx.params, &desc.params[0])?,
            param_or_default(ctx.params, &desc.params[1])?,
        ];
        let decay_s = ctx.config.get("decay_s").and_then(|v| v.as_f64()).map(|v| v.clamp(0.4, 12.0) as f32);
        let damping_hz = ctx.config.get("damping_hz").and_then(|v| v.as_f64()).map(|v| v.clamp(800.0, 16000.0) as f32);
        let low_cut_hz = ctx.config.get("low_cut_hz").and_then(|v| v.as_f64()).map(|v| v.clamp(40.0, 1000.0) as f32);
        let hall = HallReverb::with_shape(ctx.rate, decay_s, damping_hz, low_cut_hz);
        let r_connected = ctx.connected_inputs.get(1).copied().unwrap_or(false);
        Ok(Box::new(Self {
            desc,
            r_connected,
            p,
            hall,
            in_buf: [[0.0; 2]; MODULAR_BLOCK],
            wet_buf: [[0.0; 2]; MODULAR_BLOCK],
        }))
    }
}

impl Module for HallAdapter {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { set_checked(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn runtime_cost(&self) -> CostEstimate {
        CostEstimate {
            cpu_units: self.desc.cost.cpu_units,
            memory_bytes: self.hall.memory_bytes(),
        }
    }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (il, ir, mmod) = (inputs[0], if self.r_connected { inputs[1] } else { inputs[0] }, inputs[2]);
        for i in 0..len {
            self.in_buf[i] = [il[i], ir[i]];
        }
        self.hall.process(&self.in_buf[..len], &mut self.wet_buf[..len]);
        let (o0, o1) = outputs.split_at_mut(1);
        let (ol, or) = (&mut o0[0][..len], &mut o1[0][..len]);
        for i in 0..len {
            let mix = (self.p[0] + mmod[i] * self.p[1]).clamp(0.0, 1.0);
            ol[i] = il[i] * (1.0 - mix) + self.wet_buf[i][0] * mix;
            or[i] = ir[i] * (1.0 - mix) + self.wet_buf[i][1] * mix;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { self.hall.snapshot_json() }
    fn restore_state(&mut self, state: &Value) -> Result<()> { self.hall.restore_json(state) }
}

// ----------------------------------------------------------------------------
// fx.master_glue — Sub-mono + VCA RMS glue + 8 kHz air
// ----------------------------------------------------------------------------
struct MasterGlueAdapter {
    desc: ModuleDescriptor,
    r_connected: bool,
    p: [f32; 1], // mix
    glue: MasterGlue,
}

impl MasterGlueAdapter {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "fx.master_glue".into(),
            category: ModuleCategory::Effect,
            description: "BangerLab stereo master bus glue (sub-mono <120Hz, VCA RMS comp, 8kHz air)".into(),
            inputs: stereo_in_ports(),
            outputs: stereo_out_ports(),
            params: vec![ParamSpec::float("mix", "ratio", 0.0, 1.0, 1.0, ParamScale::Linear, false, true, 0.1, ModulationRate::Block, "Dry/wet blend")],
            cost: CostEstimate { cpu_units: 6, memory_bytes: 128 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [param_or_default(ctx.params, &desc.params[0])?];
        let glue = MasterGlue::new(ctx.rate);
        let r_connected = ctx.connected_inputs.get(1).copied().unwrap_or(false);
        Ok(Box::new(Self { desc, r_connected, p, glue }))
    }
}

impl Module for MasterGlueAdapter {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { set_checked(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (il, ir) = (inputs[0], if self.r_connected { inputs[1] } else { inputs[0] });
        let (o0, o1) = outputs.split_at_mut(1);
        let (ol, or) = (&mut o0[0][..len], &mut o1[0][..len]);
        let mix = self.p[0];
        for i in 0..len {
            let wet = self.glue.process([il[i], ir[i]]);
            ol[i] = (il[i] * (1.0 - mix) + wet[0] * mix).clamp(-0.995, 0.995);
            or[i] = (ir[i] * (1.0 - mix) + wet[1] * mix).clamp(-0.995, 0.995);
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { self.glue.snapshot_json() }
    fn restore_state(&mut self, state: &Value) -> Result<()> { self.glue.restore_json(state) }
}

// ----------------------------------------------------------------------------
// stereo.pan & stereo.mix — Typed stereo routing utilities
// ----------------------------------------------------------------------------
struct StereoPanModule {
    desc: ModuleDescriptor,
    p: [f32; 3], // pan, mod_amount, gain
}

impl StereoPanModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "stereo.pan".into(),
            category: ModuleCategory::Routing,
            description: "Equal-power mono-to-stereo panner with modulation".into(),
            inputs: vec![
                PortSpec::audio_in("in", true, "Mono audio input"),
                PortSpec::control_in_role("pan_mod", PortRole::Normalized, false, 0.0, "Pan position modulation"),
            ],
            outputs: stereo_out_ports(),
            params: vec![
                ParamSpec::float("pan", "norm", -1.0, 1.0, 0.0, ParamScale::Bipolar, true, true, 0.1, ModulationRate::Control, "Pan [-1=L..+1=R]"),
                ParamSpec::float("mod_amount", "ratio", -1.0, 1.0, 0.5, ParamScale::Bipolar, false, true, 0.1, ModulationRate::Control, "Pan modulation depth"),
                ParamSpec::float("gain", "ratio", 0.0, 2.0, 1.0, ParamScale::Linear, false, true, 0.08, ModulationRate::Block, "Output gain"),
            ],
            cost: CostEstimate { cpu_units: 2, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(ctx.params, &desc.params[0])?,
            param_or_default(ctx.params, &desc.params[1])?,
            param_or_default(ctx.params, &desc.params[2])?,
        ];
        Ok(Box::new(Self { desc, p }))
    }
}

impl Module for StereoPanModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { set_checked(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (inp, pmod) = (inputs[0], inputs[1]);
        let (o0, o1) = outputs.split_at_mut(1);
        let (ol, or) = (&mut o0[0][..len], &mut o1[0][..len]);
        for i in 0..len {
            let pan = (self.p[0] + pmod[i] * self.p[1]).clamp(-1.0, 1.0);
            let [gl, gr] = crate::dsp::pan(self.p[2], pan);
            ol[i] = inp[i] * gl;
            or[i] = inp[i] * gr;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({}) }
    fn restore_state(&mut self, _state: &Value) -> Result<()> { Ok(()) }
}

struct StereoMixModule {
    desc: ModuleDescriptor,
    p: [f32; 4], // gain_1, gain_2, gain_3, master
}

impl StereoMixModule {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "stereo.mix".into(),
            category: ModuleCategory::Routing,
            description: "3-bus stereo mixer preserving L/R channel separation".into(),
            inputs: vec![
                PortSpec::audio_in_role("in1_l", PortRole::AudioLeft, Some("bus1"), false, "Bus 1 left"),
                PortSpec::audio_in_role("in1_r", PortRole::AudioRight, Some("bus1"), false, "Bus 1 right"),
                PortSpec::audio_in_role("in2_l", PortRole::AudioLeft, Some("bus2"), false, "Bus 2 left"),
                PortSpec::audio_in_role("in2_r", PortRole::AudioRight, Some("bus2"), false, "Bus 2 right"),
                PortSpec::audio_in_role("in3_l", PortRole::AudioLeft, Some("bus3"), false, "Bus 3 left"),
                PortSpec::audio_in_role("in3_r", PortRole::AudioRight, Some("bus3"), false, "Bus 3 right"),
            ],
            outputs: stereo_out_ports(),
            params: vec![
                ParamSpec::float("gain_1", "ratio", 0.0, 2.0, 1.0, ParamScale::Linear, false, true, 0.08, ModulationRate::Block, "Bus 1 gain"),
                ParamSpec::float("gain_2", "ratio", 0.0, 2.0, 1.0, ParamScale::Linear, false, true, 0.08, ModulationRate::Block, "Bus 2 gain"),
                ParamSpec::float("gain_3", "ratio", 0.0, 2.0, 1.0, ParamScale::Linear, false, true, 0.08, ModulationRate::Block, "Bus 3 gain"),
                ParamSpec::float("master", "ratio", 0.0, 2.0, 0.85, ParamScale::Linear, false, true, 0.06, ModulationRate::Block, "Master trim"),
            ],
            cost: CostEstimate { cpu_units: 3, memory_bytes: 64 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let p = [
            param_or_default(ctx.params, &desc.params[0])?,
            param_or_default(ctx.params, &desc.params[1])?,
            param_or_default(ctx.params, &desc.params[2])?,
            param_or_default(ctx.params, &desc.params[3])?,
        ];
        Ok(Box::new(Self { desc, p }))
    }
}

impl Module for StereoMixModule {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { set_checked(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (o0, o1) = outputs.split_at_mut(1);
        let (ol, or) = (&mut o0[0][..len], &mut o1[0][..len]);
        let m = self.p[3];
        for i in 0..len {
            ol[i] = (inputs[0][i] * self.p[0] + inputs[2][i] * self.p[1] + inputs[4][i] * self.p[2]) * m;
            or[i] = (inputs[1][i] * self.p[0] + inputs[3][i] * self.p[1] + inputs[5][i] * self.p[2]) * m;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { json!({}) }
    fn restore_state(&mut self, _state: &Value) -> Result<()> { Ok(()) }
}

pub fn register_fx_adapters(reg: &mut ModuleRegistry) -> Result<()> {
    reg.register_with_context(HpfAdapter::desc(), HpfAdapter::create)?;
    reg.register_with_context(DriveAdapter::desc(), DriveAdapter::create)?;
    reg.register_with_context(ChorusAdapter::desc(), ChorusAdapter::create)?;
    reg.register_with_context(PingPongAdapter::desc(), PingPongAdapter::create)?;
    reg.register_with_context(AirAdapter::desc(), AirAdapter::create)?;
    reg.register_with_context(HallAdapter::desc(), HallAdapter::create)?;
    reg.register_with_context(MasterGlueAdapter::desc(), MasterGlueAdapter::create)?;
    reg.register_with_context(StereoPanModule::desc(), StereoPanModule::create)?;
    reg.register_with_context(StereoMixModule::desc(), StereoMixModule::create)?;
    Ok(())
}
