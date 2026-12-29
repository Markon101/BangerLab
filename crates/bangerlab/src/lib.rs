pub mod afterglow;
pub mod analysis;
pub mod atlas;
pub mod band;
pub mod civilization;
pub mod composer_evo;
pub mod crosstalk;
pub mod desk;
pub mod dsp;
pub mod evolve;
pub mod export;
pub mod foundry;
pub mod frontier;
pub mod graph;
pub mod living_math;
pub mod modular;
pub mod music;
pub mod neural;
pub mod oracle;
pub mod render;
pub mod rng;
pub mod sampler;
pub mod scatter;
pub mod unified_graph;

use serde::{de::DeserializeOwned, Serialize};
use std::{error::Error, io, path::Path};

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
pub const SCHEMA: u32 = 1;

pub fn require(ok: bool, why: impl Into<String>) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidInput, why.into()).into())
    }
}

pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    // Bound inputs before parsing even when a producer changes the file during a read.
    use std::io::Read;
    const LIMIT: usize = 16 * 1024 * 1024;
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut data)?;
    require(
        data.len() <= LIMIT,
        format!("JSON exceeds 16 MiB: {}", path.display()),
    )?;
    Ok(serde_json::from_slice(&data)?)
}

pub fn save_json(path: &Path, value: &impl Serialize) -> Result<()> {
    use std::io::Write;
    let mut file = io::BufWriter::new(
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?,
    );
    serde_json::to_writer_pretty(&mut file, value)?;
    file.write_all(b"\n")?;
    file.flush()?;
    Ok(())
}

pub fn check_rate(rate: u32) -> Result<()> {
    require(
        (8_000..=192_000).contains(&rate),
        "sample rate must be 8000..=192000 Hz",
    )
}
