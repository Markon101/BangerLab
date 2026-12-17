//! Universal Patch Bay adapters bridging BangerLab's existing DSP voices,
//! Frontier mathematical synthesis kernels/equations, and stereo FX into `Module` nodes.

pub mod effects;
pub mod frontier;
pub mod voice;

use crate::{modular::contract::ModuleRegistry, Result};

pub fn register_adapters(reg: &mut ModuleRegistry) -> Result<()> {
    voice::register_voice_adapters(reg)?;
    frontier::register_frontier_adapters(reg)?;
    effects::register_fx_adapters(reg)?;
    Ok(())
}
