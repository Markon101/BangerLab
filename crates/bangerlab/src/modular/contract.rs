//! Universal module contract, typed ports, introspectable parameters, and registry.

use crate::{require, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const MODULAR_BLOCK: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalDomain {
    Audio,
    Control,
    Trigger,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PortSpec {
    pub name: String,
    pub domain: SignalDomain,
    pub required: bool,
    pub default_value: f32,
    pub description: String,
}

impl PortSpec {
    pub fn audio_in(name: &str, required: bool, description: &str) -> Self {
        Self {
            name: name.to_string(),
            domain: SignalDomain::Audio,
            required,
            default_value: 0.0,
            description: description.to_string(),
        }
    }

    pub fn control_in(name: &str, required: bool, default_value: f32, description: &str) -> Self {
        Self {
            name: name.to_string(),
            domain: SignalDomain::Control,
            required,
            default_value,
            description: description.to_string(),
        }
    }

    pub fn trigger_in(name: &str, required: bool, description: &str) -> Self {
        Self {
            name: name.to_string(),
            domain: SignalDomain::Trigger,
            required,
            default_value: 0.0,
            description: description.to_string(),
        }
    }

    pub fn out(name: &str, domain: SignalDomain, description: &str) -> Self {
        Self {
            name: name.to_string(),
            domain,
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
        )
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

/// Runtime module instance executed by the modular scheduler.
///
/// New modules only implement this trait and register in `ModuleRegistry`;
/// the core graph compiler, scheduler, and persistent harness require zero changes.
pub trait Module: Send {
    fn descriptor(&self) -> ModuleDescriptor;

    /// Update a named parameter during execution (validated against ParamSpec).
    fn set_param(&mut self, name: &str, value: f32) -> Result<()>;

    /// Read current parameter map for introspection / telemetry.
    fn params(&self) -> BTreeMap<String, f32>;

    /// Process a block of `len <= MODULAR_BLOCK` frames.
    /// For causal-delay modules (`is_causal_delay() == true`), `process()` emits delayed history
    /// BEFORE `commit_delay()` ingests the current block's input.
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

pub type ModuleFactory = fn(rate: u32, seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>>;

pub struct RegisteredModule {
    pub descriptor: ModuleDescriptor,
    pub factory: ModuleFactory,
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
                factory,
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
        let entry = self
            .entries
            .get(kind)
            .ok_or_else(|| format!("unknown module kind '{kind}'"))?;
        for (k, &v) in params {
            let spec = entry
                .descriptor
                .param_spec(k)
                .ok_or_else(|| format!("unknown parameter '{k}' for module '{kind}'"))?;
            spec.validate_value(v)?;
        }
        (entry.factory)(rate, seed, params)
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

pub fn f32_field(val: &Value, key: &str) -> Result<f32> {
    let x = val
        .get(key)
        .and_then(|v| v.as_f64())
        .ok_or_else(|| format!("missing f32 state field '{key}'"))? as f32;
    require(x.is_finite(), format!("non-finite f32 state field '{key}'"))?;
    Ok(x)
}

pub fn f64_field(val: &Value, key: &str) -> Result<f64> {
    let x = val
        .get(key)
        .and_then(|v| v.as_f64())
        .ok_or_else(|| format!("missing f64 state field '{key}'"))?;
    require(x.is_finite(), format!("non-finite f64 state field '{key}'"))?;
    Ok(x)
}

pub fn u64_field(val: &Value, key: &str) -> Result<u64> {
    val.get(key)
        .and_then(|v| v.as_u64())
        .ok_or_else(|| format!("missing u64 state field '{key}'").into())
}

pub fn usize_field(val: &Value, key: &str) -> Result<usize> {
    Ok(u64_field(val, key)? as usize)
}

pub fn f32_vec_field(val: &Value, key: &str) -> Result<Vec<f32>> {
    let arr = val
        .get(key)
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("missing array state field '{key}'"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let x = item
            .as_f64()
            .ok_or_else(|| format!("non-numeric element in state array '{key}'"))?
            as f32;
        require(x.is_finite(), format!("non-finite element in state array '{key}'"))?;
        out.push(x);
    }
    Ok(out)
}
