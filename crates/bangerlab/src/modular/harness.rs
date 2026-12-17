//! Persistent controller harness: deterministic scheduling, live control events, atomic checkpoints, and replay.

use crate::{
    dsp::Stereo,
    export, load_json,
    modular::{
        contract::{ModuleRegistry, MODULAR_BLOCK},
        graph::{CompiledGraph, GraphStateSnapshot, ModularGraph, ValidationReport},
    },
    require, Result, SCHEMA,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlEvent {
    pub seq: u64,
    pub frame: u64,
    pub node: String,
    pub param: String,
    pub value: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TelemetrySummary {
    pub frames_rendered: u64,
    pub total_frames: u64,
    pub peak: f32,
    pub rms_left: f32,
    pub rms_right: f32,
    pub clipped_samples: u64,
    pub events_applied_this_run: usize,
    pub control_readouts: BTreeMap<String, f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldMetadata {
    pub schema: u32,
    pub name: String,
    pub seed: u64,
    pub rate: u32,
    pub graph: ModularGraph,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldCheckpoint {
    pub schema: u32,
    pub frame: u64,
    pub applied_events: usize,
    pub state_digest: String,
    pub graph_state: GraphStateSnapshot,
    pub last_telemetry: Option<TelemetrySummary>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldStatus {
    pub world_dir: String,
    pub name: String,
    pub seed: u64,
    pub rate: u32,
    pub current_frame: u64,
    pub current_seconds: f64,
    pub total_events: usize,
    pub applied_events: usize,
    pub pending_events: usize,
    pub state_digest: String,
    pub validation: ValidationReport,
    pub last_telemetry: Option<TelemetrySummary>,
}

fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}

fn write_json_atomic(path: &Path, value: &impl Serialize) -> Result<()> {
    let tmp = path.with_extension("json.tmp");
    {
        let mut file = File::create(&tmp)?;
        serde_json::to_writer_pretty(&mut file, value)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

/// In-memory modular execution harness with exact event boundaries and checkpoint support.
pub struct ModularHarness {
    pub compiled: CompiledGraph,
    pub frame: u64,
    pub events: Vec<ControlEvent>,
    pub applied_events: usize,
}

impl ModularHarness {
    pub fn new(
        graph: &ModularGraph,
        registry: &ModuleRegistry,
        rate: u32,
        seed: u64,
    ) -> Result<Self> {
        let compiled = graph.compile(registry, rate, seed)?;
        Ok(Self {
            compiled,
            frame: 0,
            events: Vec::new(),
            applied_events: 0,
        })
    }

    /// Schedule a validated control event at `frame` (>= current frame).
    pub fn schedule_event(
        &mut self,
        frame: u64,
        node: String,
        param: String,
        value: f32,
        note: Option<String>,
    ) -> Result<ControlEvent> {
        require(
            frame >= self.frame,
            format!(
                "cannot schedule control event at past frame {} (current frame {})",
                frame, self.frame
            ),
        )?;
        // Dry-check target node and parameter bounds via a temporary snapshot/check
        let current = self.compiled.params_of(&node)?;
        let prev = *current
            .get(&param)
            .ok_or_else(|| format!("unknown parameter '{node}.{param}'"))?;
        self.compiled.set_param(&node, &param, value)?;
        self.compiled.set_param(&node, &param, prev)?;

        let seq = self.events.len() as u64 + 1;
        let ev = ControlEvent {
            seq,
            frame,
            node,
            param,
            value,
            note,
        };
        self.events.push(ev.clone());
        // Keep unapplied tail stably ordered by (frame, seq)
        let tail = &mut self.events[self.applied_events..];
        tail.sort_by_key(|e| (e.frame, e.seq));
        Ok(ev)
    }

    /// Render `frames` stereo samples, applying scheduled control events at exact frame boundaries.
    pub fn render_frames(
        &mut self,
        frames: u64,
        mut sink: impl FnMut(&[Stereo]) -> Result<()>,
    ) -> Result<TelemetrySummary> {
        let mut left = [0.0f32; MODULAR_BLOCK];
        let mut right = [0.0f32; MODULAR_BLOCK];
        let mut stereo = [[0.0f32; 2]; MODULAR_BLOCK];

        let mut remaining = frames;
        let mut peak = 0.0f32;
        let mut sum_sq_l = 0.0f64;
        let mut sum_sq_r = 0.0f64;
        let mut clipped = 0u64;
        let mut events_applied_now = 0usize;

        while remaining > 0 {
            // Apply all events scheduled at or before current frame
            while self.applied_events < self.events.len()
                && self.events[self.applied_events].frame <= self.frame
            {
                let ev = &self.events[self.applied_events];
                self.compiled.set_param(&ev.node, &ev.param, ev.value)?;
                self.applied_events += 1;
                events_applied_now += 1;
            }

            // Cap block size so we land cleanly on the next scheduled event frame
            let mut step = remaining.min(MODULAR_BLOCK as u64);
            if self.applied_events < self.events.len() {
                let next_ev_frame = self.events[self.applied_events].frame;
                if next_ev_frame > self.frame {
                    step = step.min(next_ev_frame - self.frame);
                }
            }
            let len = step as usize;
            self.compiled.process_block(&mut left[..len], &mut right[..len])?;

            for i in 0..len {
                let l = left[i];
                let r = right[i];
                stereo[i] = [l, r];
                peak = peak.max(l.abs()).max(r.abs());
                sum_sq_l += f64::from(l) * f64::from(l);
                sum_sq_r += f64::from(r) * f64::from(r);
                if l.abs() >= 1.0 {
                    clipped += 1;
                }
                if r.abs() >= 1.0 {
                    clipped += 1;
                }
            }
            sink(&stereo[..len])?;
            self.frame += step;
            remaining -= step;
        }

        // Apply any events sitting exactly on the ending frame boundary if needed?
        // Leave future/boundary events for the next step so pause/resume at exact boundary matches!
        let denom = (frames as f64).max(1.0);
        Ok(TelemetrySummary {
            frames_rendered: frames,
            total_frames: self.frame,
            peak,
            rms_left: (sum_sq_l / denom).sqrt() as f32,
            rms_right: (sum_sq_r / denom).sqrt() as f32,
            clipped_samples: clipped,
            events_applied_this_run: events_applied_now,
            control_readouts: self.compiled.readouts(),
        })
    }

    pub fn checkpoint(&self, last_telemetry: Option<TelemetrySummary>) -> Result<WorldCheckpoint> {
        let graph_state = self.compiled.snapshot_state();
        let bytes = serde_json::to_vec(&graph_state)?;
        let digest = fnv1a_hex(&bytes);
        Ok(WorldCheckpoint {
            schema: SCHEMA,
            frame: self.frame,
            applied_events: self.applied_events,
            state_digest: digest,
            graph_state,
            last_telemetry,
        })
    }

    pub fn restore(&mut self, ckpt: &WorldCheckpoint) -> Result<()> {
        require(
            ckpt.schema == SCHEMA,
            format!("unsupported checkpoint schema {}", ckpt.schema),
        )?;
        self.compiled.restore_state(&ckpt.graph_state)?;
        self.frame = ckpt.frame;
        self.applied_events = ckpt.applied_events;
        Ok(())
    }
}

/// Durable on-disk persistent world wrapping `ModularHarness`.
pub struct PersistentWorld {
    pub dir: PathBuf,
    pub meta: WorldMetadata,
}

impl PersistentWorld {
    pub fn meta_path(dir: &Path) -> PathBuf {
        dir.join("world.json")
    }
    pub fn checkpoint_path(dir: &Path) -> PathBuf {
        dir.join("checkpoint.json")
    }
    pub fn events_path(dir: &Path) -> PathBuf {
        dir.join("events.jsonl")
    }
    pub fn artifacts_dir(dir: &Path) -> PathBuf {
        dir.join("artifacts")
    }

    pub fn create(
        dir: &Path,
        name: String,
        graph: ModularGraph,
        registry: &ModuleRegistry,
        rate: u32,
        seed: u64,
    ) -> Result<Self> {
        require(
            !Self::meta_path(dir).exists(),
            format!("world already exists at {}", dir.display()),
        )?;
        // Validate and compile graph up-front before touching disk
        let harness = ModularHarness::new(&graph, registry, rate, seed)?;
        let ckpt = harness.checkpoint(None)?;

        fs::create_dir_all(Self::artifacts_dir(dir))?;
        let meta = WorldMetadata {
            schema: SCHEMA,
            name,
            seed,
            rate,
            graph,
        };
        write_json_atomic(&Self::meta_path(dir), &meta)?;
        write_json_atomic(&Self::checkpoint_path(dir), &ckpt)?;
        File::create(Self::events_path(dir))?.sync_all()?;

        Ok(Self {
            dir: dir.to_path_buf(),
            meta,
        })
    }

    pub fn open(dir: &Path) -> Result<Self> {
        let meta: WorldMetadata = load_json(&Self::meta_path(dir))?;
        require(
            meta.schema == SCHEMA,
            format!("unsupported world schema {}", meta.schema),
        )?;
        Ok(Self {
            dir: dir.to_path_buf(),
            meta,
        })
    }

    pub fn load_events(&self) -> Result<Vec<ControlEvent>> {
        let path = Self::events_path(&self.dir);
        if !path.exists() {
            return Ok(Vec::new());
        }
        let file = File::open(&path)?;
        let mut events = Vec::new();
        for line in BufReader::new(file).lines() {
            let line = line?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            events.push(serde_json::from_str::<ControlEvent>(trimmed)?);
        }
        Ok(events)
    }

    pub fn load_checkpoint(&self) -> Result<WorldCheckpoint> {
        load_json(&Self::checkpoint_path(&self.dir))
    }

    pub fn load_harness(&self, registry: &ModuleRegistry) -> Result<ModularHarness> {
        let mut harness =
            ModularHarness::new(&self.meta.graph, registry, self.meta.rate, self.meta.seed)?;
        let ckpt = self.load_checkpoint()?;
        harness.restore(&ckpt)?;
        harness.events = self.load_events()?;
        // Ensure unapplied tail is canonically ordered
        if harness.applied_events < harness.events.len() {
            harness.events[harness.applied_events..].sort_by_key(|e| (e.frame, e.seq));
        }
        Ok(harness)
    }

    /// Queue a validated live control event into `events.jsonl` (takes effect on next run/resume).
    pub fn queue_control(
        &self,
        registry: &ModuleRegistry,
        node: String,
        param: String,
        value: f32,
        at_frame: Option<u64>,
        note: Option<String>,
    ) -> Result<ControlEvent> {
        let mut harness = self.load_harness(registry)?;
        let target_frame = at_frame.unwrap_or(harness.frame);
        let ev = harness.schedule_event(target_frame, node, param, value, note)?;

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(Self::events_path(&self.dir))?;
        serde_json::to_writer(&mut file, &ev)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        Ok(ev)
    }

    /// Advance the persistent world by `seconds` (or exact `frames`), saving an atomic checkpoint
    /// and optionally writing stereo float32 WAV output.
    pub fn run(
        &self,
        registry: &ModuleRegistry,
        frames: u64,
        out_wav: Option<&Path>,
    ) -> Result<(TelemetrySummary, WorldCheckpoint)> {
        require(frames > 0, "run frames must be > 0")?;
        let mut harness = self.load_harness(registry)?;

        let summary = if let Some(wav_path) = out_wav {
            if let Some(parent) = wav_path.parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent)?;
                }
            }
            if wav_path.exists() {
                fs::remove_file(wav_path)?;
            }
            let mut wav = export::float_wav(wav_path, self.meta.rate)?;
            let res = harness.render_frames(frames, |chunk| export::samples(&mut wav, chunk))?;
            wav.finalize()?;
            res
        } else {
            harness.render_frames(frames, |_chunk| Ok(()))?
        };

        let ckpt = harness.checkpoint(Some(summary.clone()))?;
        write_json_atomic(&Self::checkpoint_path(&self.dir), &ckpt)?;
        Ok((summary, ckpt))
    }

    pub fn status(&self, registry: &ModuleRegistry) -> Result<WorldStatus> {
        let harness = self.load_harness(registry)?;
        let ckpt = self.load_checkpoint()?;
        let total_events = harness.events.len();
        let pending = total_events.saturating_sub(ckpt.applied_events);
        Ok(WorldStatus {
            world_dir: self.dir.display().to_string(),
            name: self.meta.name.clone(),
            seed: self.meta.seed,
            rate: self.meta.rate,
            current_frame: ckpt.frame,
            current_seconds: ckpt.frame as f64 / f64::from(self.meta.rate),
            total_events,
            applied_events: ckpt.applied_events,
            pending_events: pending,
            state_digest: ckpt.state_digest,
            validation: harness.compiled.report().clone(),
            last_telemetry: ckpt.last_telemetry,
        })
    }
}
