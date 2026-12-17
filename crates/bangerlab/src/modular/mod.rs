//! BangerLab Core v1/v2: Universal Modular Runtime, Patch Bay Adapters & Persistent Controller Harness.

pub mod adapters;
pub mod contract;
pub mod ember;
pub mod graph;
pub mod harness;
pub mod library;
pub mod presets;

pub use contract::{
    CostEstimate, ModulationRate, Module, ModuleBuildContext, ModuleCategory, ModuleDescriptor,
    ModuleRegistry, ObservationSpec, ParamScale, ParamSpec, PortRole, PortSpec, SharedResources,
    SignalDomain, UpdateClock, MODULAR_BLOCK, RUNTIME_VERSION,
};
pub use graph::{
    CompiledGraph, Connection, GraphStateSnapshot, ModularGraph, ModuleNode, OutputBinding,
    ResourceBudget, ValidationReport,
};
pub use harness::{
    ControlEvent, ModularHarness, PersistentWorld, TelemetrySummary, WorldCheckpoint,
    WorldMetadata, WorldStatus,
};
pub use library::{default_registry, register_foundational_modules};
pub use presets::{
    ember_pulse, preset_by_name, self_regulating_synth, sympathetic_orbit, SympatheticCondition,
};
