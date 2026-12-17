//! BangerLab Core v1: Universal Modular Runtime & Persistent Controller Harness.

pub mod contract;
pub mod graph;
pub mod harness;
pub mod library;
pub mod presets;

pub use contract::{
    CostEstimate, ModulationRate, Module, ModuleCategory, ModuleDescriptor, ModuleRegistry,
    ParamScale, ParamSpec, PortSpec, SignalDomain, MODULAR_BLOCK,
};
pub use graph::{
    CompiledGraph, Connection, GraphStateSnapshot, ModularGraph, ModuleNode, OutputBinding,
    ResourceBudget, ValidationReport,
};
pub use harness::{
    ControlEvent, ModularHarness, PersistentWorld, TelemetrySummary, WorldCheckpoint,
    WorldMetadata, WorldStatus,
};
pub use library::default_registry;
pub use presets::{ember_pulse, preset_by_name, self_regulating_synth};
