//! Frontier Mathematical Synthesis adapters:
//! `frontier.hopf`, `frontier.polygon`, `frontier.cascade`, `frontier.equation`.

use crate::{
    frontier::{
        equation::{Equation, Program},
        primitives::{Hopf, Polygon, PolygonTable, SpectralCascade, POLYGON},
    },
    modular::contract::{
        f64_bits, f64_from_bits_field, param_or_default, CostEstimate, ModulationRate, Module,
        ModuleBuildContext, ModuleCategory, ModuleDescriptor, ModuleRegistry, ObservationSpec,
        ParamScale, ParamSpec, PortRole, PortSpec, SignalDomain,
    },
    Result,
};
use rustfft::num_complex::Complex64;
use serde_json::{json, Value};
use std::{collections::BTreeMap, f64::consts::TAU, sync::OnceLock};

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

// ----------------------------------------------------------------------------
// frontier.hopf — Limit-cycle nonlinear oscillator
// ----------------------------------------------------------------------------
struct HopfAdapter {
    desc: ModuleDescriptor,
    p: [f32; 5], // hz, growth_per_s, shear_hz, radius, gain
    hopf: Hopf,
}

impl HopfAdapter {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "frontier.hopf".into(),
            category: ModuleCategory::Frontier,
            description: "Exact-radius Hopf bifurcation limit-cycle oscillator (x, y quadrature + amplitude)".into(),
            inputs: vec![PortSpec::control_in_role("amp_mod", PortRole::Normalized, false, 1.0, "Output amplitude scale")],
            outputs: vec![
                PortSpec::out_role("x", SignalDomain::Audio, PortRole::AudioLeft, Some("stereo"), "Quadrature X audio"),
                PortSpec::out_role("y", SignalDomain::Audio, PortRole::AudioRight, Some("stereo"), "Quadrature Y audio"),
                PortSpec::out_role("amplitude", SignalDomain::Control, PortRole::Normalized, None, "Instantaneous limit-cycle radius"),
            ],
            params: vec![
                ParamSpec::float("hz", "Hz", 20.0, 4000.0, 110.0, ParamScale::Logarithmic, false, true, 0.08, ModulationRate::Event, "Oscillation frequency"),
                ParamSpec::float("growth_per_s", "1/s", 0.05, 120.0, 6.0, ParamScale::Logarithmic, false, true, 0.2, ModulationRate::Event, "Limit-cycle attraction rate"),
                ParamSpec::float("shear_hz", "Hz", -40.0, 40.0, 12.0, ParamScale::Bipolar, false, true, 1.5, ModulationRate::Event, "Amplitude-dependent frequency shear"),
                ParamSpec::float("radius", "norm", 0.01, 1.0, 0.05, ParamScale::Logarithmic, false, true, 0.05, ModulationRate::Event, "Initial limit-cycle radius"),
                ParamSpec::float("gain", "ratio", 0.0, 2.0, 0.55, ParamScale::Linear, true, true, 0.08, ModulationRate::Control, "Output gain"),
            ],
            cost: CostEstimate { cpu_units: 6, memory_bytes: 128 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let mut p = [0.0; 5];
        for (i, s) in desc.params.iter().enumerate() {
            p[i] = param_or_default(ctx.params, s)?;
        }
        let hopf = Hopf::new(ctx.rate, f64::from(p[0]), f64::from(p[1]), f64::from(p[2]), f64::from(p[3]))?;
        Ok(Box::new(Self { desc, p, hopf }))
    }
}

impl Module for HopfAdapter {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { set_checked(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn observation_spec(&self) -> &[ObservationSpec] {
        static SPEC: OnceLock<Vec<ObservationSpec>> = OnceLock::new();
        SPEC.get_or_init(|| vec![ObservationSpec { name: "hopf_radius".into(), unit: "norm".into(), min: 0.0, max: 1.5 }])
    }
    fn observe(&self, dst: &mut [f32]) {
        if let Some(s) = dst.first_mut() {
            *s = self.hopf.radius() as f32;
        }
    }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let amp_mod = inputs[0];
        let (o0, r1) = outputs.split_at_mut(1);
        let (o1, o2) = r1.split_at_mut(1);
        let (ox, oy, oa) = (&mut o0[0][..len], &mut o1[0][..len], &mut o2[0][..len]);
        for i in 0..len {
            let [x, y] = self.hopf.advance();
            let g = self.p[4] * amp_mod[i].clamp(0.0, 2.0);
            ox[i] = x as f32 * g;
            oy[i] = y as f32 * g;
            oa[i] = self.hopf.radius() as f32;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { self.hopf.snapshot_json() }
    fn restore_state(&mut self, state: &Value) -> Result<()> { self.hopf.restore_json(state) }
}

// ----------------------------------------------------------------------------
// frontier.polygon — Bandlimited 3D geometric polygon orbit
// ----------------------------------------------------------------------------
struct PolygonAdapter {
    desc: ModuleDescriptor,
    rate: u32,
    p: [f32; 4], // hz, rotation_hz, pitch_range_oct, gain
    tables: [PolygonTable; 3],
    phase: f64,
    rot_phase: f64,
}

impl PolygonAdapter {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "frontier.polygon".into(),
            category: ModuleCategory::Frontier,
            description: "Bandlimited 3D geometric polygon orbit synthesizer (stereo rotation + Z)".into(),
            inputs: vec![
                PortSpec::control_in_role("pitch_mod", PortRole::Normalized, false, 0.0, "Octave pitch modulation"),
                PortSpec::control_in_role("rot_mod", PortRole::Normalized, false, 0.0, "3D spatial rotation modulation"),
            ],
            outputs: vec![
                PortSpec::out_role("left", SignalDomain::Audio, PortRole::AudioLeft, Some("stereo"), "Left rotated projection"),
                PortSpec::out_role("right", SignalDomain::Audio, PortRole::AudioRight, Some("stereo"), "Right rotated projection"),
                PortSpec::out("z", SignalDomain::Audio, "Z axis geometric projection"),
            ],
            params: vec![
                ParamSpec::float("hz", "Hz", 20.0, 4000.0, 164.81, ParamScale::Logarithmic, true, true, 0.08, ModulationRate::Sample, "Orbit frequency"),
                ParamSpec::float("rotation_hz", "Hz", 0.0, 12.0, 0.35, ParamScale::Linear, true, true, 0.08, ModulationRate::Control, "3D projection rotation rate"),
                ParamSpec::float("pitch_range_oct", "oct", 0.0, 3.0, 1.0, ParamScale::Linear, false, true, 0.1, ModulationRate::Control, "Pitch modulation range"),
                ParamSpec::float("gain", "ratio", 0.0, 2.0, 0.55, ParamScale::Linear, true, true, 0.08, ModulationRate::Control, "Output gain"),
            ],
            cost: CostEstimate { cpu_units: 7, memory_bytes: 98_304 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let mut p = [0.0; 4];
        for (i, s) in desc.params.iter().enumerate() {
            p[i] = param_or_default(ctx.params, s)?;
        }
        let poly = Polygon::new(&POLYGON)?;
        let harmonics = (ctx.rate as usize / 750).clamp(8, 128);
        let tables = [
            poly.table(0, harmonics)?,
            poly.table(1, harmonics)?,
            poly.table(2, harmonics)?,
        ];
        Ok(Box::new(Self {
            desc,
            rate: ctx.rate,
            p,
            tables,
            phase: 0.0,
            rot_phase: 0.0,
        }))
    }
}

impl Module for PolygonAdapter {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> { set_checked(&self.desc.params, &mut self.p, name, value) }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (pmod, rmod) = (inputs[0], inputs[1]);
        let (o0, r1) = outputs.split_at_mut(1);
        let (o1, o2) = r1.split_at_mut(1);
        let (ol, or, oz) = (&mut o0[0][..len], &mut o1[0][..len], &mut o2[0][..len]);
        let inv_rate = 1.0 / f64::from(self.rate);
        let nyq = self.rate as f32 * 0.44;
        for i in 0..len {
            let hz = (self.p[0] * 2.0f32.powf((pmod[i] * self.p[2]).clamp(-3.0, 3.0))).clamp(16.0, nyq);
            let x = self.tables[0].point(self.phase);
            let y = self.tables[1].point(self.phase);
            let z = self.tables[2].point(self.phase);
            let angle = (self.rot_phase + f64::from(rmod[i]) * 0.5) * TAU;
            let (s, c) = angle.sin_cos();
            let mid = 0.72 * (x * c + y * s);
            let side = 0.30 * z + 0.18 * (y * c - x * s);
            let g = f64::from(self.p[3]);
            ol[i] = ((mid + side) * g) as f32;
            or[i] = ((mid - side) * g) as f32;
            oz[i] = (z * g) as f32;
            self.phase = (self.phase + f64::from(hz) * inv_rate).rem_euclid(1.0);
            self.rot_phase = (self.rot_phase + f64::from(self.p[1]) * inv_rate).rem_euclid(1.0);
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({
            "phase_bits": f64_bits(self.phase),
            "rot_phase_bits": f64_bits(self.rot_phase),
        })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.phase = f64_from_bits_field(state, "phase_bits")?;
        self.rot_phase = f64_from_bits_field(state, "rot_phase_bits")?;
        Ok(())
    }
}

// ----------------------------------------------------------------------------
// frontier.cascade — 16-shell nonlinear triad spectral cascade
// ----------------------------------------------------------------------------
struct CascadeAdapter {
    desc: ModuleDescriptor,
    p: [f32; 6], // root_hz, stretch, coupling, forcing, gain, coupling_mod_amt
    cascade: SpectralCascade,
    t: f64,
    rate: f64,
}

impl CascadeAdapter {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "frontier.cascade".into(),
            category: ModuleCategory::Frontier,
            description: "16-shell nonlinear triad spectral energy cascade with live coupling and energy readouts".into(),
            inputs: vec![
                PortSpec::control_in_role("forcing_mod", PortRole::Normalized, false, 1.0, "Low-shell excitation forcing multiplier"),
                PortSpec::control_in_role("coupling_mod", PortRole::Normalized, false, 0.0, "Triad nonlinear coupling modulation"),
            ],
            outputs: vec![
                PortSpec::out_role("left", SignalDomain::Audio, PortRole::AudioLeft, Some("stereo"), "Left cascade audio"),
                PortSpec::out_role("right", SignalDomain::Audio, PortRole::AudioRight, Some("stereo"), "Right cascade audio"),
                PortSpec::out_role("high_share", SignalDomain::Control, PortRole::Energy, None, "High-shell energy share [0..1]"),
                PortSpec::out_role("energy", SignalDomain::Control, PortRole::Energy, None, "Total cascade energy"),
            ],
            params: vec![
                ParamSpec::float("root_hz", "Hz", 24.0, 2000.0, 110.0, ParamScale::Logarithmic, false, true, 0.08, ModulationRate::Event, "Base shell frequency"),
                ParamSpec::float("stretch", "ratio", 0.85, 1.35, 1.04, ParamScale::Linear, false, true, 0.03, ModulationRate::Event, "Shell frequency stretch exponent"),
                ParamSpec::float("coupling", "ratio", 0.0, 50.0, 14.0, ParamScale::Linear, true, true, 2.0, ModulationRate::Block, "Nonlinear triad coupling strength"),
                ParamSpec::float("forcing", "ratio", 0.0, 5.0, 1.6, ParamScale::Linear, true, true, 0.2, ModulationRate::Control, "Low-shell excitation amplitude"),
                ParamSpec::float("gain", "ratio", 0.0, 2.0, 0.65, ParamScale::Linear, true, true, 0.08, ModulationRate::Control, "Output audio gain"),
                ParamSpec::float("coupling_mod_amt", "ratio", -20.0, 20.0, 10.0, ParamScale::Bipolar, false, true, 1.5, ModulationRate::Control, "Coupling modulation depth"),
            ],
            cost: CostEstimate { cpu_units: 28, memory_bytes: 4096 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let mut p = [0.0; 6];
        for (i, s) in desc.params.iter().enumerate() {
            p[i] = param_or_default(ctx.params, s)?;
        }
        let shells = ctx
            .config
            .get("shells")
            .and_then(|v| v.as_u64())
            .map(|v| v as usize)
            .unwrap_or(16);
        let cascade = SpectralCascade::new(
            ctx.rate,
            f64::from(p[0]),
            shells,
            f64::from(p[1]),
            f64::from(p[2]),
            1.2,
            10.0,
        )?;
        Ok(Box::new(Self {
            desc,
            p,
            cascade,
            t: 0.0,
            rate: f64::from(ctx.rate),
        }))
    }
}

impl Module for CascadeAdapter {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> {
        set_checked(&self.desc.params, &mut self.p, name, value)?;
        if name == "coupling" {
            self.cascade.set_coupling(f64::from(value));
        }
        Ok(())
    }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn observation_spec(&self) -> &[ObservationSpec] {
        static SPEC: OnceLock<Vec<ObservationSpec>> = OnceLock::new();
        SPEC.get_or_init(|| {
            vec![
                ObservationSpec { name: "cascade_high_share".into(), unit: "ratio".into(), min: 0.0, max: 1.0 },
                ObservationSpec { name: "cascade_energy".into(), unit: "energy".into(), min: 0.0, max: 4.0 },
            ]
        })
    }
    fn observe(&self, dst: &mut [f32]) {
        if let Some(s) = dst.get_mut(0) {
            *s = self.cascade.high_shell_share() as f32;
        }
        if let Some(s) = dst.get_mut(1) {
            *s = self.cascade.energy() as f32;
        }
    }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (fmod, cmod) = (inputs[0], inputs[1]);
        let (o0, r1) = outputs.split_at_mut(1);
        let (o1, r2) = r1.split_at_mut(1);
        let (o2, o3) = r2.split_at_mut(1);
        let (ol, or, ohs, oe) = (&mut o0[0][..len], &mut o1[0][..len], &mut o2[0][..len], &mut o3[0][..len]);
        let c = (f64::from(self.p[2]) + f64::from(cmod[0] * self.p[5])).clamp(0.0, 60.0);
        self.cascade.set_coupling(c);
        let dt = 1.0 / self.rate;
        for i in 0..len {
            let f_scale = f64::from(self.p[3]) * f64::from(fmod[i].clamp(0.0, 3.0));
            let f0 = Complex64::new(f_scale * (1.0 + 0.25 * (TAU * 1.1 * self.t).sin()), 0.2 * f_scale);
            let f1 = Complex64::new(0.55 * f_scale * (TAU * 0.7 * self.t).cos(), 0.3 * f_scale);
            let [l, r] = self.cascade.advance([f0, f1]);
            ol[i] = l * self.p[4];
            or[i] = r * self.p[4];
            ohs[i] = self.cascade.high_shell_share() as f32;
            oe[i] = self.cascade.energy() as f32;
            self.t += dt;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({
            "t_bits": f64_bits(self.t),
            "cascade": self.cascade.snapshot_json(),
        })
    }
    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.t = f64_from_bits_field(state, "t_bits")?;
        let cv = state.get("cascade").ok_or("missing cascade state")?;
        self.cascade.restore_json(cv)
    }
}

// ----------------------------------------------------------------------------
// frontier.equation — Frontier scalar equation register VM adapter
// ----------------------------------------------------------------------------
struct EquationAdapter {
    desc: ModuleDescriptor,
    p: [f32; 3], // root_hz, pitch_range_oct, gain
    program: Program,
}

impl EquationAdapter {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "frontier.equation".into(),
            category: ModuleCategory::Frontier,
            description: "Executes a compiled Frontier mathematical Equation VM program with lag registers".into(),
            inputs: vec![
                PortSpec::control_in_role("pitch_mod", PortRole::Normalized, false, 0.0, "Octave root pitch modulation"),
                PortSpec::control_in_role("amp_mod", PortRole::Normalized, false, 1.0, "Output amplitude scale"),
            ],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Synthesized equation audio")],
            params: vec![
                ParamSpec::float("root_hz", "Hz", 16.0, 4000.0, 110.0, ParamScale::Logarithmic, true, true, 0.08, ModulationRate::Block, "Equation root frequency"),
                ParamSpec::float("pitch_range_oct", "oct", 0.0, 3.0, 1.0, ParamScale::Linear, false, true, 0.1, ModulationRate::Control, "Pitch modulation depth"),
                ParamSpec::float("gain", "ratio", 0.0, 2.0, 0.45, ParamScale::Linear, true, true, 0.08, ModulationRate::Control, "Output gain"),
            ],
            cost: CostEstimate { cpu_units: 12, memory_bytes: 2048 },
            is_causal_delay: false,
        }
    }
    fn create(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = Self::desc();
        let mut p = [0.0; 3];
        for (i, s) in desc.params.iter().enumerate() {
            p[i] = param_or_default(ctx.params, s)?;
        }
        let eq = if let Some(eq_val) = ctx.config.get("equation") {
            serde_json::from_value::<Equation>(eq_val.clone())?
        } else {
            Equation::difference_product()
        };
        let program = eq.compile(ctx.rate, f64::from(p[0]))?;
        Ok(Box::new(Self { desc, p, program }))
    }
}

impl Module for EquationAdapter {
    fn descriptor(&self) -> ModuleDescriptor { self.desc.clone() }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> {
        set_checked(&self.desc.params, &mut self.p, name, value)?;
        if name == "root_hz" {
            self.program.set_root(f64::from(value))?;
        }
        Ok(())
    }
    fn params(&self) -> BTreeMap<String, f32> { map_params(&self.desc.params, &self.p) }
    fn runtime_cost(&self) -> CostEstimate {
        let c = self.program.cost();
        CostEstimate {
            cpu_units: (c.weighted_ops_per_frame as u32).max(4),
            memory_bytes: 512 + c.registers * 32,
        }
    }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let (pmod, amod) = (inputs[0], inputs[1]);
        let out = &mut outputs[0][..len];
        let hz = (f64::from(self.p[0]) * 2.0f64.powf(f64::from((pmod[0] * self.p[1]).clamp(-3.0, 3.0)))).clamp(16.0, 8000.0);
        self.program.set_root(hz)?;
        self.program.process(out)?;
        for i in 0..len {
            out[i] *= self.p[2] * amod[i].clamp(0.0, 2.0);
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value { self.program.snapshot_json() }
    fn restore_state(&mut self, state: &Value) -> Result<()> { self.program.restore_json(state) }
}

pub fn register_frontier_adapters(reg: &mut ModuleRegistry) -> Result<()> {
    reg.register_with_context(HopfAdapter::desc(), HopfAdapter::create)?;
    reg.register_with_context(PolygonAdapter::desc(), PolygonAdapter::create)?;
    reg.register_with_context(CascadeAdapter::desc(), CascadeAdapter::create)?;
    reg.register_with_context(EquationAdapter::desc(), EquationAdapter::create)?;
    Ok(())
}
