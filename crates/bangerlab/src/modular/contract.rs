//! Universal module contract, typed/semantic ports, introspectable parameters,
//! shared resources, observation hooks, and extensible registry (Core v1 + CORE-02).

use crate::{neural::{Model, WaveBank}, require, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
};

pub const MODULAR_BLOCK: usize = 128;
pub const RUNTIME_VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalDomain {
    Audio,
    Control,
    Trigger,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortRole {
    Generic,
    PitchHz,
    Gate,
    Velocity,
    Trigger,
    AudioLeft,
    AudioRight,
    Normalized,
    FrequencyHz,
    Energy,
}

impl Default for PortRole {
    fn default() -> Self {
        Self::Generic
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModuleCategory {
    Mathematics,
    Generator,
    Controller,
    Processing,
    Analysis,
    Routing,
    Instrument,
    Frontier,
    Effect,
    Ember,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamScale {
    Linear,
    Logarithmic,
    Bipolar,
    Discrete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModulationRate {
    Sample,
    Block,
    Control,
    Event,
}

/// Multi-timescale execution clock for controllers, reservoirs, and predictors (Phase 2 hook).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UpdateClock {
    Sample,
    FixedFrames { frames: u32 },
    BeatDivision { divisor: u16 },
    Bar,
    Section,
    Generation,
}

/// Bounded scalar descriptor for an observable internal state variable (Phase 2 JEPA/Ember hook).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ObservationSpec {
    pub name: String,
    pub unit: String,
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PortSpec {
    pub name: String,
    pub domain: SignalDomain,
    #[serde(default)]
    pub role: PortRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub required: bool,
    pub default_value: f32,
    pub description: String,
}

impl PortSpec {
    pub fn audio_in(name: &str, required: bool, description: &str) -> Self {
        Self {
            name: name.to_string(),
            domain: SignalDomain::Audio,
            role: PortRole::Generic,
            group: None,
            required,
            default_value: 0.0,
            description: description.to_string(),
        }
    }

    pub fn audio_in_role(
        name: &str,
        role: PortRole,
        group: Option<&str>,
        required: bool,
        description: &str,
    ) -> Self {
        Self {
            name: name.to_string(),
            domain: SignalDomain::Audio,
            role,
            group: group.map(str::to_string),
            required,
            default_value: 0.0,
            description: description.to_string(),
        }
    }

    pub fn control_in(name: &str, required: bool, default_value: f32, description: &str) -> Self {
        Self {
            name: name.to_string(),
            domain: SignalDomain::Control,
            role: PortRole::Generic,
            group: None,
            required,
            default_value,
            description: description.to_string(),
        }
    }

    pub fn control_in_role(
        name: &str,
        role: PortRole,
        required: bool,
        default_value: f32,
        description: &str,
    ) -> Self {
        Self {
            name: name.to_string(),
            domain: SignalDomain::Control,
            role,
            group: None,
            required,
            default_value,
            description: description.to_string(),
        }
    }

    pub fn trigger_in(name: &str, required: bool, description: &str) -> Self {
        Self {
            name: name.to_string(),
            domain: SignalDomain::Trigger,
            role: PortRole::Trigger,
            group: None,
            required,
            default_value: 0.0,
            description: description.to_string(),
        }
    }

    pub fn out(name: &str, domain: SignalDomain, description: &str) -> Self {
        let role = match domain {
            SignalDomain::Trigger => PortRole::Trigger,
            _ => PortRole::Generic,
        };
        Self {
            name: name.to_string(),
            domain,
            role,
            group: None,
            required: false,
            default_value: 0.0,
            description: description.to_string(),
        }
    }

    pub fn out_role(
        name: &str,
        domain: SignalDomain,
        role: PortRole,
        group: Option<&str>,
        description: &str,
    ) -> Self {
        Self {
            name: name.to_string(),
            domain,
            role,
            group: group.map(str::to_string),
            required: false,
            default_value: 0.0,
            description: description.to_string(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParamSpec {
    pub name: String,
    #[serde(rename = "type")]
    pub param_type: String,
    pub unit: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub scale: ParamScale,
    pub modulatable: bool,
    pub mutable: bool,
    pub mutation_step: f32,
    pub allowed_rate: ModulationRate,
    pub description: String,
}

impl ParamSpec {
    #[allow(clippy::too_many_arguments)]
    pub fn float(
        name: &str,
        unit: &str,
        min: f32,
        max: f32,
        default: f32,
        scale: ParamScale,
        modulatable: bool,
        mutable: bool,
        mutation_step: f32,
        allowed_rate: ModulationRate,
        description: &str,
    ) -> Self {
        Self {
            name: name.to_string(),
            param_type: "float".to_string(),
            unit: unit.to_string(),
            min,
            max,
            default,
            scale,
            modulatable,
            mutable,
            mutation_step,
            allowed_rate,
            description: description.to_string(),
        }
    }

    pub fn discrete(
        name: &str,
        unit: &str,
        min: i32,
        max: i32,
        default: i32,
        mutable: bool,
        description: &str,
    ) -> Self {
        Self {
            name: name.to_string(),
            param_type: "int".to_string(),
            unit: unit.to_string(),
            min: min as f32,
            max: max as f32,
            default: default as f32,
            scale: ParamScale::Discrete,
            modulatable: false,
            mutable,
            mutation_step: 1.0,
            allowed_rate: ModulationRate::Event,
            description: description.to_string(),
        }
    }

    pub fn validate_value(&self, value: f32) -> Result<()> {
        require(
            value.is_finite() && value >= self.min && value <= self.max,
            format!(
                "parameter '{}' value {} out of finite bounds [{}..={}]",
                self.name, value, self.min, self.max
            ),
        )?;
        if self.scale == ParamScale::Discrete {
            require(
                value.fract() == 0.0,
                format!(
                    "discrete parameter '{}' requires an integral value (got {})",
                    self.name, value
                ),
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct CostEstimate {
    pub cpu_units: u32,
    pub memory_bytes: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModuleDescriptor {
    pub kind: String,
    pub category: ModuleCategory,
    pub description: String,
    pub inputs: Vec<PortSpec>,
    pub outputs: Vec<PortSpec>,
    pub params: Vec<ParamSpec>,
    pub cost: CostEstimate,
    /// True if this module introduces an explicit causal delay (breaks feedback cycles).
    pub is_causal_delay: bool,
}

impl ModuleDescriptor {
    pub fn input_index(&self, port_name: &str) -> Option<usize> {
        self.inputs.iter().position(|p| p.name == port_name)
    }

    pub fn output_index(&self, port_name: &str) -> Option<usize> {
        self.outputs.iter().position(|p| p.name == port_name)
    }

    pub fn param_spec(&self, param_name: &str) -> Option<&ParamSpec> {
        self.params.iter().find(|p| p.name == param_name)
    }
}

/// Shared immutable assets cached across module instances within a compiled graph.
#[derive(Default)]
pub struct SharedResources {
    wave_banks: Mutex<HashMap<(u64, u32), Arc<WaveBank>>>,
}

impl SharedResources {
    pub fn new() -> Self {
        Self::default()
    }

    /// Return a cached immutable Neural `WaveBank` for `(seed, rate)`, fitting once on demand.
    pub fn neural_wave_bank(&self, seed: u64, rate: u32) -> Result<Arc<WaveBank>> {
        let mut guard = self
            .wave_banks
            .lock()
            .map_err(|_| "shared resources mutex poisoned")?;
        if let Some(bank) = guard.get(&(seed, rate)) {
            return Ok(Arc::clone(bank));
        }
        let (model, _fit) = Model::fit(seed);
        let bank = Arc::new(WaveBank::bake(&model, rate));
        guard.insert((seed, rate), Arc::clone(&bank));
        Ok(bank)
    }

    pub fn shared_memory_bytes(&self) -> usize {
        let guard = match self.wave_banks.lock() {
            Ok(g) => g,
            Err(_) => return 0,
        };
        guard.len() * (16 * 1024)
    }
}

/// Structured construction context passed to context-aware module factories.
pub struct ModuleBuildContext<'a> {
    pub rate: u32,
    pub seed: u64,
    pub node_id: &'a str,
    pub params: &'a BTreeMap<String, f32>,
    pub config: &'a Value,
    pub connected_inputs: &'a [bool],
    pub resources: &'a SharedResources,
}

/// Runtime module instance executed by the modular scheduler.
pub trait Module: Send {
    fn descriptor(&self) -> ModuleDescriptor;

    /// Side-effect-free parameter validation (used before scheduling future ControlEvents).
    fn validate_param(&self, name: &str, value: f32) -> Result<()> {
        let desc = self.descriptor();
        let spec = desc
            .param_spec(name)
            .ok_or_else(|| format!("unknown parameter '{name}' for module '{}'", desc.kind))?;
        spec.validate_value(value)
    }

    /// Update a named parameter during execution (validated against ParamSpec).
    fn set_param(&mut self, name: &str, value: f32) -> Result<()>;

    /// Read current parameter map for introspection / telemetry.
    fn params(&self) -> BTreeMap<String, f32>;

    /// Prepared runtime cost estimate accounting for sample rate and structural config.
    fn runtime_cost(&self) -> CostEstimate {
        self.descriptor().cost
    }

    /// Version tag for this module's serialized internal state schema.
    fn state_version(&self) -> u32 {
        1
    }

    /// Bounded internal state observations exposed to predictive/thermodynamic controllers.
    fn observation_spec(&self) -> &[ObservationSpec] {
        &[]
    }

    /// Populate bounded observation vector matching `observation_spec().len()`.
    fn observe(&self, _destination: &mut [f32]) {}

    /// Process a block of `len <= MODULAR_BLOCK` frames.
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()>;

    /// Commit current block input into delay buffer (called after all non-delay nodes run).
    fn commit_delay(&mut self, _inputs: &[&[f32]], _len: usize) -> Result<()> {
        Ok(())
    }

    /// Serialize complete internal runtime state (phases, filters, rings, RNG state, cursors).
    fn snapshot_state(&self) -> Value;

    /// Restore exact internal runtime state from a checkpoint snapshot.
    fn restore_state(&mut self, state: &Value) -> Result<()>;
}

pub type ModuleFactory =
    fn(rate: u32, seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>>;
pub type ContextModuleFactory = fn(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>>;

enum FactoryKind {
    Simple(ModuleFactory),
    Contextual(ContextModuleFactory),
}

pub struct RegisteredModule {
    pub descriptor: ModuleDescriptor,
    factory: FactoryKind,
}

/// Extensible registry of module descriptors and deterministic constructors.
pub struct ModuleRegistry {
    entries: BTreeMap<String, RegisteredModule>,
}

impl ModuleRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, descriptor: ModuleDescriptor, factory: ModuleFactory) -> Result<()> {
        require(
            !descriptor.kind.is_empty(),
            "module descriptor kind must not be empty",
        )?;
        require(
            !self.entries.contains_key(&descriptor.kind),
            format!("duplicate module kind '{}'", descriptor.kind),
        )?;
        self.entries.insert(
            descriptor.kind.clone(),
            RegisteredModule {
                descriptor,
                factory: FactoryKind::Simple(factory),
            },
        );
        Ok(())
    }

    pub fn register_with_context(
        &mut self,
        descriptor: ModuleDescriptor,
        factory: ContextModuleFactory,
    ) -> Result<()> {
        require(
            !descriptor.kind.is_empty(),
            "module descriptor kind must not be empty",
        )?;
        require(
            !self.entries.contains_key(&descriptor.kind),
            format!("duplicate module kind '{}'", descriptor.kind),
        )?;
        self.entries.insert(
            descriptor.kind.clone(),
            RegisteredModule {
                descriptor,
                factory: FactoryKind::Contextual(factory),
            },
        );
        Ok(())
    }

    pub fn get(&self, kind: &str) -> Option<&RegisteredModule> {
        self.entries.get(kind)
    }

    pub fn descriptor(&self, kind: &str) -> Option<&ModuleDescriptor> {
        self.entries.get(kind).map(|e| &e.descriptor)
    }

    pub fn descriptors(&self) -> Vec<ModuleDescriptor> {
        self.entries.values().map(|e| e.descriptor.clone()).collect()
    }

    pub fn create(
        &self,
        kind: &str,
        rate: u32,
        seed: u64,
        params: &BTreeMap<String, f32>,
    ) -> Result<Box<dyn Module>> {
        let resources = SharedResources::new();
        let empty = Value::Null;
        let desc = self
            .descriptor(kind)
            .ok_or_else(|| format!("unknown module kind '{kind}'"))?;
        let connected = vec![false; desc.inputs.len()];
        let ctx = ModuleBuildContext {
            rate,
            seed,
            node_id: kind,
            params,
            config: &empty,
            connected_inputs: &connected,
            resources: &resources,
        };
        self.create_with_context(kind, &ctx)
    }

    pub fn create_with_context(
        &self,
        kind: &str,
        ctx: &ModuleBuildContext<'_>,
    ) -> Result<Box<dyn Module>> {
        let entry = self
            .entries
            .get(kind)
            .ok_or_else(|| format!("unknown module kind '{kind}'"))?;
        for (k, &v) in ctx.params {
            let spec = entry
                .descriptor
                .param_spec(k)
                .ok_or_else(|| format!("unknown parameter '{k}' for module '{kind}'"))?;
            spec.validate_value(v)?;
        }
        match entry.factory {
            FactoryKind::Simple(f) => f(ctx.rate, ctx.seed, ctx.params),
            FactoryKind::Contextual(f) => f(ctx),
        }
    }
}

impl Default for ModuleRegistry {
    fn default() -> Self {
        Self::new()
    }
}

pub fn param_or_default(params: &BTreeMap<String, f32>, spec: &ParamSpec) -> Result<f32> {
    let v = params.get(&spec.name).copied().unwrap_or(spec.default);
    spec.validate_value(v)?;
    Ok(v)
}

pub fn f32_bits(x: f32) -> u64 {
    u64::from(x.to_bits())
}

pub fn f64_bits(x: f64) -> u64 {
    x.to_bits()
}

pub fn u64_field(val: &Value, key: &str) -> Result<u64> {
    val.get(key)
        .and_then(|v| v.as_u64())
        .ok_or_else(|| format!("missing u64 state field '{key}'").into())
}

pub fn usize_field(val: &Value, key: &str) -> Result<usize> {
    let v = u64_field(val, key)?;
    usize::try_from(v).map_err(|_| format!("state field '{key}' overflows usize").into())
}

pub fn f32_from_bits_field(val: &Value, key: &str) -> Result<f32> {
    let raw = u64_field(val, key)?;
    let bits = u32::try_from(raw)
        .map_err(|_| format!("f32 bit field '{key}' value {raw} exceeds u32::MAX"))?;
    let x = f32::from_bits(bits);
    require(x.is_finite(), format!("non-finite f32 bits in '{key}'"))?;
    Ok(x)
}

pub fn f64_from_bits_field(val: &Value, key: &str) -> Result<f64> {
    let bits = u64_field(val, key)?;
    let x = f64::from_bits(bits);
    require(x.is_finite(), format!("non-finite f64 bits in '{key}'"))?;
    Ok(x)
}

pub fn f32_vec_bits(v: &[f32]) -> Vec<u64> {
    v.iter().map(|&x| f32_bits(x)).collect()
}

pub fn f32_vec_from_bits_field(val: &Value, key: &str) -> Result<Vec<f32>> {
    let arr = val
        .get(key)
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("missing bits array '{key}'"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let raw = item
            .as_u64()
            .ok_or_else(|| format!("invalid bit element in '{key}'"))?;
        let bits = u32::try_from(raw)
            .map_err(|_| format!("bit element {raw} in '{key}' exceeds u32::MAX"))?;
        let x = f32::from_bits(bits);
        require(x.is_finite(), format!("non-finite sample in '{key}'"))?;
        out.push(x);
    }
    Ok(out)
}

pub fn f64_vec_bits(v: &[f64]) -> Vec<u64> {
    v.iter().map(|&x| f64_bits(x)).collect()
}

pub fn f64_vec_from_bits_field(val: &Value, key: &str) -> Result<Vec<f64>> {
    let arr = val
        .get(key)
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("missing f64 bits array '{key}'"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let bits = item
            .as_u64()
            .ok_or_else(|| format!("invalid f64 bit element in '{key}'"))?;
        let x = f64::from_bits(bits);
        require(x.is_finite(), format!("non-finite f64 sample in '{key}'"))?;
        out.push(x);
    }
    Ok(out)
}
