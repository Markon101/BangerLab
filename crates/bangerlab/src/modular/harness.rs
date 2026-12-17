//! Persistent controller harness: deterministic scheduling, side-effect-free live control
//! validation, canonically ordered event journal, atomic verified checkpoints, and replay (CORE-02).

use crate::{
    dsp::Stereo,
    export, load_json,
    modular::{
        contract::{ModuleRegistry, MODULAR_BLOCK, RUNTIME_VERSION},
        graph::{fnv1a_hex, CompiledGraph, GraphStateSnapshot, ModularGraph, ValidationReport},
    },
    require, Result, SCHEMA,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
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
    #[serde(default = "default_runtime_ver")]
    pub runtime_version: u32,
    #[serde(default)]
    pub graph_digest: String,
    pub frame: u64,
    pub applied_events: usize,
    #[serde(default)]
    pub applied_event_seqs: Vec<u64>,
    #[serde(default)]
    pub journal_watermark: u64,
    pub state_digest: String,
    pub graph_state: GraphStateSnapshot,
    pub last_telemetry: Option<TelemetrySummary>,
}

fn default_runtime_ver() -> u32 {
    RUNTIME_VERSION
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

fn write_json_atomic(path: &Path, value: &impl Serialize) -> Result<()> {
    let tmp = path.with_extension("json.tmp");
    {
        let mut file = File::create(&tmp)?;
        serde_json::to_writer_pretty(&mut file, value)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    if let Some(parent) = path.parent() {
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}

/// Canonical order for control events: `(frame, seq)`.
fn sort_canonical(events: &mut [ControlEvent]) {
    events.sort_by_key(|e| (e.frame, e.seq));
}

fn validate_event_journal(events: &[ControlEvent]) -> Result<u64> {
    let mut seen = BTreeSet::new();
    let mut max_seq = 0u64;
    for ev in events {
        require(ev.seq > 0, "control event seq must be >= 1")?;
        require(
            seen.insert(ev.seq),
            format!("duplicate control event seq {} in journal", ev.seq),
        )?;
        max_seq = max_seq.max(ev.seq);
    }
    Ok(max_seq)
}

/// In-memory modular execution harness with exact event boundaries and verified checkpoints.
pub struct ModularHarness {
    pub compiled: CompiledGraph,
    pub frame: u64,
    pub events: Vec<ControlEvent>,
    pub applied_seqs: BTreeSet<u64>,
    next_seq: u64,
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
            applied_seqs: BTreeSet::new(),
            next_seq: 1,
        })
    }

    /// Side-effect-free validation + scheduling of a future control event at `frame >= current frame`.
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
        // Pure side-effect-free check: NEVER mutates stateful modules like delay rings!
        self.compiled.validate_param(&node, &param, value)?;

        let seq = self.next_seq;
        self.next_seq += 1;
        let ev = ControlEvent {
            seq,
            frame,
            node,
            param,
            value,
            note,
        };
        self.events.push(ev.clone());
        sort_canonical(&mut self.events);
        Ok(ev)
    }

    pub fn pending_events(&self) -> Vec<&ControlEvent> {
        self.events
            .iter()
            .filter(|e| !self.applied_seqs.contains(&e.seq))
            .collect()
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

        sort_canonical(&mut self.events);

        while remaining > 0 {
            // Apply all unapplied events due at or before current frame in canonical (frame, seq) order
            let mut next_future_frame: Option<u64> = None;
            for ev in &self.events {
                if self.applied_seqs.contains(&ev.seq) {
                    continue;
                }
                if ev.frame <= self.frame {
                    self.compiled.set_param(&ev.node, &ev.param, ev.value)?;
                    self.applied_seqs.insert(ev.seq);
                    events_applied_now += 1;
                } else {
                    next_future_frame = Some(match next_future_frame {
                        Some(f) => f.min(ev.frame),
                        None => ev.frame,
                    });
                }
            }

            let mut step = remaining.min(MODULAR_BLOCK as u64);
            if let Some(nf) = next_future_frame {
                if nf > self.frame {
                    step = step.min(nf - self.frame);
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
        let applied_event_seqs: Vec<u64> = self.applied_seqs.iter().copied().collect();
        let journal_watermark = self.events.iter().map(|e| e.seq).max().unwrap_or(0);
        Ok(WorldCheckpoint {
            schema: SCHEMA,
            runtime_version: RUNTIME_VERSION,
            graph_digest: self.compiled.graph_digest().to_string(),
            frame: self.frame,
            applied_events: applied_event_seqs.len(),
            applied_event_seqs,
            journal_watermark,
            state_digest: digest,
            graph_state,
            last_telemetry,
        })
    }

    pub fn restore(
        &mut self,
        graph: &ModularGraph,
        registry: &ModuleRegistry,
        ckpt: &WorldCheckpoint,
        journal_events: Vec<ControlEvent>,
    ) -> Result<()> {
        require(
            ckpt.schema == SCHEMA,
            format!("unsupported checkpoint schema {}", ckpt.schema),
        )?;
        require(
            ckpt.runtime_version == RUNTIME_VERSION,
            format!(
                "checkpoint runtime version mismatch: expected {}, got {}",
                RUNTIME_VERSION, ckpt.runtime_version
            ),
        )?;
        // Verify state_digest integrity before restoring
        let actual_digest = fnv1a_hex(&serde_json::to_vec(&ckpt.graph_state)?);
        require(
            actual_digest == ckpt.state_digest,
            format!(
                "checkpoint state_digest integrity mismatch: expected {}, computed {}",
                ckpt.state_digest, actual_digest
            ),
        )?;

        // Validate journal integrity and watermark
        let max_seq = validate_event_journal(&journal_events)?;
        require(
            max_seq >= ckpt.journal_watermark,
            format!(
                "event journal appears truncated: watermark {} > journal max seq {}",
                ckpt.journal_watermark, max_seq
            ),
        )?;

        let mut canonical_events = journal_events;
        sort_canonical(&mut canonical_events);

        // Determine exact applied sequence set (supports out-of-order appended future/earlier events!)
        let applied_set: BTreeSet<u64> = if !ckpt.applied_event_seqs.is_empty()
            || ckpt.applied_events == 0
        {
            require(
                ckpt.applied_event_seqs.len() == ckpt.applied_events,
                "checkpoint applied_events count disagrees with applied_event_seqs",
            )?;
            let journal_seqs: BTreeSet<u64> = canonical_events.iter().map(|e| e.seq).collect();
            for &s in &ckpt.applied_event_seqs {
                require(
                    journal_seqs.contains(&s),
                    format!("checkpoint references missing journal event seq {s}"),
                )?;
            }
            ckpt.applied_event_seqs.iter().copied().collect()
        } else {
            // Backward-compatible fallback: first N events in canonical order
            require(
                canonical_events.len() >= ckpt.applied_events,
                "journal shorter than checkpoint applied_events",
            )?;
            canonical_events
                .iter()
                .take(ckpt.applied_events)
                .map(|e| e.seq)
                .collect()
        };

        // Ensure no unapplied event was committed before current checkpoint frame unless explicitly newly queued at `frame`
        for ev in &canonical_events {
            if !applied_set.contains(&ev.seq) {
                require(
                    ev.frame >= ckpt.frame,
                    format!(
                        "unapplied journal event seq={} at frame {} precedes checkpoint frame {}",
                        ev.seq, ev.frame, ckpt.frame
                    ),
                )?;
            }
        }

        // Atomic restore: build a fresh compiled graph and swap only after full validation succeeds!
        let mut fresh = graph.compile(registry, self.compiled.rate(), self.compiled.seed())?;
        if !ckpt.graph_digest.is_empty() {
            require(
                ckpt.graph_digest == fresh.graph_digest(),
                format!(
                    "checkpoint graph_digest {} does not match world graph {}",
                    ckpt.graph_digest,
                    fresh.graph_digest()
                ),
            )?;
        }
        fresh.restore_state(&ckpt.graph_state)?;

        self.compiled = fresh;
        self.frame = ckpt.frame;
        self.events = canonical_events;
        self.applied_seqs = applied_set;
        self.next_seq = max_seq + 1;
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
        for (line_no, line) in BufReader::new(file).lines().enumerate() {
            let line = line?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let ev = serde_json::from_str::<ControlEvent>(trimmed).map_err(|e| {
                format!("corrupt event journal line {}: {e}", line_no + 1)
            })?;
            events.push(ev);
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
        let events = self.load_events()?;
        harness.restore(&self.meta.graph, registry, &ckpt, events)?;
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

    /// Advance the persistent world by `frames`, saving an atomic checkpoint and atomic WAV.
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
            let tmp_wav = wav_path.with_extension("wav.tmp");
            if tmp_wav.exists() {
                let _ = fs::remove_file(&tmp_wav);
            }
            let mut wav = export::float_wav(&tmp_wav, self.meta.rate)?;
            let res = harness.render_frames(frames, |chunk| export::samples(&mut wav, chunk));
            match res {
                Ok(summary) => {
                    wav.finalize()?;
                    fs::rename(&tmp_wav, wav_path)?;
                    summary
                }
                Err(e) => {
                    drop(wav);
                    let _ = fs::remove_file(&tmp_wav);
                    return Err(e);
                }
            }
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
        let pending = harness.pending_events().len();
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
