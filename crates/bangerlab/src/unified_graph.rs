//! Unified Musical Event and Signal Graph (Frontier 3 Vertical Slice).
//!
//! Strongly typed, multirate, deterministic graph IR and runtime with compatibility
//! adapters wrapping BangerLab's authoritative `music::Score`, `frontier::lab_math` /
//! `frontier::equation`, `dsp::Instrument` / `dsp::Voice`, causal FFT spectral
//! observation, explicit causal delay feedback breakers, and cross-boundary persistent
//! memory slots.
//!
//! See `docs/decisions/0003-unified-musical-graph.md` for the full ADR.

#![forbid(unsafe_code)]

use crate::{
    check_rate,
    dsp::{Instrument, Kind, PianoBoard, PianoModel, Stereo, Voice},
    frontier::{
        equation::{Equation, Program},
        lab_math::{KuramotoEnsemble, SabraCascade, SABRA_SHELLS},
    },
    music::{self, ComposeOptions, Composer, PhraseSearch, Score, PPQ},
    neural::{Model, WaveBank},
    require,
    rng::{derive, Rng},
    Result,
};
use rustfft::{num_complex::Complex64, Fft, FftPlanner};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    f64::consts::TAU,
    fmt,
    sync::Arc,
};

pub const UNIFIED_GRAPH_SCHEMA: u32 = 1;
pub const DEFAULT_BLOCK_FRAMES: u32 = 128;
pub const MAX_GRAPH_NODES: usize = 256;
pub const MAX_GRAPH_EDGES: usize = 1024;
pub const MAX_DELAY_BLOCKS: usize = 1024;

// ============================================================================
// Core Typed Domains, Physical/Musical Units, Execution Rates, Ownership
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortDomain {
    Audio,
    Control,
    NoteEvent,
    BeatEvent,
    SpectralObs,
    MathState,
    MemorySlot,
    AgentIntent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalUnit {
    Linear,
    Hz,
    Cents,
    Seconds,
    Db,
    Normalized,
    Radians,
    Dimensionless,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "frames", rename_all = "snake_case")]
pub enum ExecRate {
    AudioSample,
    AudioBlock(u32),
    ControlBlock(u32),
    Beat,
    Bar,
    PerformanceBoundary,
}

impl ExecRate {
    pub fn block_frames(self) -> Option<u32> {
        match self {
            Self::AudioBlock(n) | Self::ControlBlock(n) => Some(n),
            _ => None,
        }
    }

    pub fn is_valid(self) -> bool {
        match self {
            Self::AudioBlock(n) | Self::ControlBlock(n) => (1..=4096).contains(&n),
            _ => true,
        }
    }

    fn rate_tier(self) -> u8 {
        match self {
            Self::AudioSample => 0,
            Self::AudioBlock(_) | Self::ControlBlock(_) => 1,
            Self::Beat => 2,
            Self::Bar => 3,
            Self::PerformanceBoundary => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateOwnership {
    Stateless,
    NodeLocalFast,
    NodeLocalDelayed,
    CrossBoundaryMemory,
    SharedImmutable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeCapability {
    ScoreSource,
    MathKernel,
    DspVoice,
    SpectralObserver,
    CausalDelay,
    MemorySlot,
    UnitConvert,
    RateConvert,
    AgentIntentSource,
    AudioProducer,
    AudioConsumer,
    FeedbackBreaker,
    PersistentState,
}

// ============================================================================
// Sample-Accurate + Musical Time Duality & Canonical Event Ordering
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimeContext {
    pub sample_frame: u64,
    pub sample_rate: u32,
    pub tick: u64,
    pub beat: u64,
    pub bar: u64,
    pub bpm: f64,
    pub meter: [u8; 2],
}

impl TimeContext {
    pub fn new(sample_rate: u32, bpm: f64, meter: [u8; 2]) -> Result<Self> {
        check_rate(sample_rate)?;
        require(
            bpm.is_finite() && (20.0..=300.0).contains(&bpm),
            "TimeContext bpm must be finite in 20.0..=300.0",
        )?;
        require(
            (1..=12).contains(&meter[0]) && matches!(meter[1], 2 | 4 | 8 | 16),
            "TimeContext meter must have numerator 1..=12 and denominator in {2,4,8,16}",
        )?;
        Ok(Self {
            sample_frame: 0,
            sample_rate,
            tick: 0,
            beat: 0,
            bar: 0,
            bpm,
            meter,
        })
    }

    pub fn tempo_us(&self) -> u32 {
        (60_000_000.0 / self.bpm)
            .round()
            .clamp(200_000.0, 3_000_000.0) as u32
    }

    pub fn bar_ticks(&self) -> u64 {
        u64::from(self.meter[0]) * (u64::from(PPQ) * 4 / u64::from(self.meter[1]))
    }

    pub fn seconds(&self) -> f64 {
        self.sample_frame as f64 / f64::from(self.sample_rate)
    }

    /// Update exact musical time `(tick, beat, bar)` from `sample_frame` via rational `u128` math.
    pub fn sync_from_frame(&mut self, sample_frame: u64) {
        self.sample_frame = sample_frame;
        let tempo_us = u128::from(self.tempo_us());
        let num = u128::from(sample_frame) * u128::from(PPQ) * 1_000_000;
        let den = u128::from(self.sample_rate) * tempo_us;
        self.tick = (num / den) as u64;
        self.beat = self.tick / u64::from(PPQ);
        self.bar = self.tick / self.bar_ticks().max(1);
    }

    pub fn advance_frames(&mut self, frames: u64) {
        self.sync_from_frame(self.sample_frame + frames);
    }
}

/// Canonical deterministic event tie-breaking key: `(sample_offset, node_stable_id, seq)`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EventOrderKey {
    pub sample_offset: u32,
    pub node_stable_id: String,
    pub seq: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimedNoteEvent {
    pub sample_offset: u32,
    pub node_stable_id: String,
    pub seq: u64,
    pub tick: u32,
    pub duration_frames: u32,
    pub midi: u8,
    pub cents: i16,
    pub hz: f32,
    pub velocity: u8,
    pub glide_cents: i16,
    pub glide_ms: u16,
    pub track_name: String,
}

impl TimedNoteEvent {
    pub fn order_key(&self) -> (u32, &str, u64) {
        (self.sample_offset, self.node_stable_id.as_str(), self.seq)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimedBeatEvent {
    pub sample_offset: u32,
    pub node_stable_id: String,
    pub seq: u64,
    pub beat: u64,
    pub bar: u64,
    pub beat_in_bar: u8,
    pub tick: u64,
    pub bpm: f64,
    pub meter: [u8; 2],
}

impl TimedBeatEvent {
    pub fn order_key(&self) -> (u32, &str, u64) {
        (self.sample_offset, self.node_stable_id.as_str(), self.seq)
    }
}

pub fn sort_note_events(events: &mut [TimedNoteEvent]) {
    events.sort_by(|a, b| a.order_key().cmp(&b.order_key()));
}

pub fn sort_beat_events(events: &mut [TimedBeatEvent]) {
    events.sort_by(|a, b| a.order_key().cmp(&b.order_key()));
}

// ============================================================================
// Typed Runtime Port Payloads
// ============================================================================

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioBlockData {
    pub frames: Vec<Stereo>,
}

impl AudioBlockData {
    pub fn silence(len: usize) -> Self {
        Self {
            frames: vec![[0.0, 0.0]; len],
        }
    }

    pub fn is_finite(&self) -> bool {
        self.frames
            .iter()
            .all(|&[l, r]| l.is_finite() && r.is_finite())
    }

    pub fn peak(&self) -> f32 {
        self.frames
            .iter()
            .fold(0.0f32, |acc, &[l, r]| acc.max(l.abs()).max(r.abs()))
    }

    pub fn rms_lr(&self) -> (f32, f32) {
        if self.frames.is_empty() {
            return (0.0, 0.0);
        }
        let mut sl = 0.0f64;
        let mut sr = 0.0f64;
        for &[l, r] in &self.frames {
            sl += f64::from(l) * f64::from(l);
            sr += f64::from(r) * f64::from(r);
        }
        let n = self.frames.len() as f64;
        ((sl / n).sqrt() as f32, (sr / n).sqrt() as f32)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpectralObservation {
    pub rms: f64,
    pub peak: f64,
    pub centroid_hz: f64,
    pub flux: f64,
    pub peak_hz: f64,
    pub energy_norm: f64,
    pub sub_share: f64,
    pub low_mid_share: f64,
    pub mid_share: f64,
    pub high_share: f64,
}

impl SpectralObservation {
    pub fn is_finite(&self) -> bool {
        [
            self.rms,
            self.peak,
            self.centroid_hz,
            self.flux,
            self.peak_hz,
            self.energy_norm,
            self.sub_share,
            self.low_mid_share,
            self.mid_share,
            self.high_share,
        ]
        .into_iter()
        .all(f64::is_finite)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MathStatePayload {
    pub kernel: String,
    pub primary: f64,
    pub secondary: f64,
    pub values: Vec<f64>,
}

impl MathStatePayload {
    pub fn is_finite(&self) -> bool {
        self.primary.is_finite()
            && self.secondary.is_finite()
            && self.values.iter().all(|v| v.is_finite())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MemoryPayload {
    pub updates: u64,
    pub energy_ema: f64,
    pub centroid_ema_hz: f64,
    pub math_ema: f64,
    pub recent_energies: Vec<f64>,
}

impl MemoryPayload {
    pub fn is_finite(&self) -> bool {
        self.energy_ema.is_finite()
            && self.centroid_ema_hz.is_finite()
            && self.math_ema.is_finite()
            && self.recent_energies.iter().all(|v| v.is_finite())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentIntentPayload {
    pub energy: f64,
    pub brightness: f64,
    pub tension: f64,
    pub coupling: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_hz: Option<f64>,
    pub regime: String,
}

impl Default for AgentIntentPayload {
    fn default() -> Self {
        Self {
            energy: 0.5,
            brightness: 0.5,
            tension: 0.3,
            coupling: 0.5,
            target_hz: None,
            regime: "steady".into(),
        }
    }
}

impl AgentIntentPayload {
    pub fn is_finite(&self) -> bool {
        self.energy.is_finite()
            && self.brightness.is_finite()
            && self.tension.is_finite()
            && self.coupling.is_finite()
            && self.target_hz.is_none_or(f64::is_finite)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "domain", content = "value", rename_all = "snake_case")]
pub enum PortValue {
    Audio(AudioBlockData),
    Control(f64),
    NoteEvent(Vec<TimedNoteEvent>),
    BeatEvent(Vec<TimedBeatEvent>),
    SpectralObs(SpectralObservation),
    MathState(MathStatePayload),
    MemorySlot(MemoryPayload),
    AgentIntent(AgentIntentPayload),
}

impl PortValue {
    pub fn domain(&self) -> PortDomain {
        match self {
            Self::Audio(_) => PortDomain::Audio,
            Self::Control(_) => PortDomain::Control,
            Self::NoteEvent(_) => PortDomain::NoteEvent,
            Self::BeatEvent(_) => PortDomain::BeatEvent,
            Self::SpectralObs(_) => PortDomain::SpectralObs,
            Self::MathState(_) => PortDomain::MathState,
            Self::MemorySlot(_) => PortDomain::MemorySlot,
            Self::AgentIntent(_) => PortDomain::AgentIntent,
        }
    }

    pub fn is_finite(&self) -> bool {
        match self {
            Self::Audio(a) => a.is_finite(),
            Self::Control(v) => v.is_finite(),
            Self::NoteEvent(ev) => ev.iter().all(|n| n.hz.is_finite()),
            Self::BeatEvent(ev) => ev.iter().all(|b| b.bpm.is_finite()),
            Self::SpectralObs(s) => s.is_finite(),
            Self::MathState(m) => m.is_finite(),
            Self::MemorySlot(m) => m.is_finite(),
            Self::AgentIntent(a) => a.is_finite(),
        }
    }

    fn default_for(domain: PortDomain, block_frames: usize, initial_scalar: f64) -> Self {
        match domain {
            PortDomain::Audio => Self::Audio(AudioBlockData::silence(block_frames)),
            PortDomain::Control => Self::Control(initial_scalar),
            PortDomain::NoteEvent => Self::NoteEvent(Vec::new()),
            PortDomain::BeatEvent => Self::BeatEvent(Vec::new()),
            PortDomain::SpectralObs => Self::SpectralObs(SpectralObservation::default()),
            PortDomain::MathState => Self::MathState(MathStatePayload::default()),
            PortDomain::MemorySlot => Self::MemorySlot(MemoryPayload::default()),
            PortDomain::AgentIntent => Self::AgentIntent(AgentIntentPayload::default()),
        }
    }

    fn scaled(&self, gain: f64) -> Self {
        match self {
            Self::Audio(a) => {
                let g = gain as f32;
                Self::Audio(AudioBlockData {
                    frames: a.frames.iter().map(|&[l, r]| [l * g, r * g]).collect(),
                })
            }
            Self::Control(v) => Self::Control(v * gain),
            Self::SpectralObs(s) => Self::SpectralObs(SpectralObservation {
                rms: s.rms * gain,
                peak: s.peak * gain,
                centroid_hz: s.centroid_hz,
                flux: s.flux * gain,
                peak_hz: s.peak_hz,
                energy_norm: (s.energy_norm * gain).clamp(0.0, 4.0),
                sub_share: s.sub_share,
                low_mid_share: s.low_mid_share,
                mid_share: s.mid_share,
                high_share: s.high_share,
            }),
            other => other.clone(),
        }
    }

    fn to_exact_json(&self) -> Value {
        match self {
            Self::Audio(a) => {
                let l: Vec<u32> = a.frames.iter().map(|f| f[0].to_bits()).collect();
                let r: Vec<u32> = a.frames.iter().map(|f| f[1].to_bits()).collect();
                json!({ "kind": "audio", "l_bits": l, "r_bits": r })
            }
            Self::Control(v) => json!({ "kind": "control", "bits": v.to_bits() }),
            Self::SpectralObs(s) => json!({
                "kind": "spectral_obs",
                "vals": [
                    s.rms.to_bits(), s.peak.to_bits(), s.centroid_hz.to_bits(), s.flux.to_bits(),
                    s.peak_hz.to_bits(), s.energy_norm.to_bits(), s.sub_share.to_bits(),
                    s.low_mid_share.to_bits(), s.mid_share.to_bits(), s.high_share.to_bits(),
                ]
            }),
            Self::MathState(m) => json!({
                "kind": "math_state",
                "kernel": m.kernel,
                "primary_bits": m.primary.to_bits(),
                "secondary_bits": m.secondary.to_bits(),
                "values_bits": m.values.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            }),
            Self::MemorySlot(m) => json!({
                "kind": "memory_slot",
                "updates": m.updates,
                "energy_ema_bits": m.energy_ema.to_bits(),
                "centroid_ema_bits": m.centroid_ema_hz.to_bits(),
                "math_ema_bits": m.math_ema.to_bits(),
                "recent_bits": m.recent_energies.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            }),
            Self::NoteEvent(ev) => {
                let items: Vec<Value> = ev
                    .iter()
                    .map(|n| {
                        json!({
                            "sample_offset": n.sample_offset,
                            "node_stable_id": n.node_stable_id,
                            "seq": n.seq,
                            "tick": n.tick,
                            "duration_frames": n.duration_frames,
                            "midi": n.midi,
                            "cents": n.cents,
                            "hz_bits": n.hz.to_bits(),
                            "velocity": n.velocity,
                            "glide_cents": n.glide_cents,
                            "glide_ms": n.glide_ms,
                            "track_name": n.track_name,
                        })
                    })
                    .collect();
                json!({ "kind": "note_event", "events": items })
            }
            Self::BeatEvent(ev) => {
                let items: Vec<Value> = ev
                    .iter()
                    .map(|b| {
                        json!({
                            "sample_offset": b.sample_offset,
                            "node_stable_id": b.node_stable_id,
                            "seq": b.seq,
                            "beat": b.beat,
                            "bar": b.bar,
                            "beat_in_bar": b.beat_in_bar,
                            "tick": b.tick,
                            "bpm_bits": b.bpm.to_bits(),
                            "meter": b.meter,
                        })
                    })
                    .collect();
                json!({ "kind": "beat_event", "events": items })
            }
            Self::AgentIntent(a) => json!({
                "kind": "agent_intent",
                "energy_bits": a.energy.to_bits(),
                "brightness_bits": a.brightness.to_bits(),
                "tension_bits": a.tension.to_bits(),
                "coupling_bits": a.coupling.to_bits(),
                "target_hz_bits": a.target_hz.map(f64::to_bits),
                "regime": a.regime,
            }),
        }
    }

    fn from_exact_json(v: &Value) -> Result<Self> {
        let kind = v
            .get("kind")
            .and_then(Value::as_str)
            .ok_or("missing PortValue snapshot kind")?;
        match kind {
            "audio" => {
                let lb = u32_vec_field(v, "l_bits")?;
                let rb = u32_vec_field(v, "r_bits")?;
                require(lb.len() == rb.len(), "mismatched audio bit lengths")?;
                let mut frames = Vec::with_capacity(lb.len());
                for (l, r) in lb.into_iter().zip(rb) {
                    let lf = f32::from_bits(l);
                    let rf = f32::from_bits(r);
                    require(lf.is_finite() && rf.is_finite(), "non-finite audio bits")?;
                    frames.push([lf, rf]);
                }
                Ok(Self::Audio(AudioBlockData { frames }))
            }
            "control" => {
                let x = f64_bits_field(v, "bits")?;
                Ok(Self::Control(x))
            }
            "spectral_obs" => {
                let vals = f64_vec_bits_field(v, "vals")?;
                require(vals.len() == 10, "invalid spectral_obs bit array length")?;
                Ok(Self::SpectralObs(SpectralObservation {
                    rms: vals[0],
                    peak: vals[1],
                    centroid_hz: vals[2],
                    flux: vals[3],
                    peak_hz: vals[4],
                    energy_norm: vals[5],
                    sub_share: vals[6],
                    low_mid_share: vals[7],
                    mid_share: vals[8],
                    high_share: vals[9],
                }))
            }
            "math_state" => {
                let kernel = v
                    .get("kernel")
                    .and_then(Value::as_str)
                    .ok_or("missing math_state kernel")?
                    .to_string();
                let primary = f64_bits_field(v, "primary_bits")?;
                let secondary = f64_bits_field(v, "secondary_bits")?;
                let values = f64_vec_bits_field(v, "values_bits")?;
                Ok(Self::MathState(MathStatePayload {
                    kernel,
                    primary,
                    secondary,
                    values,
                }))
            }
            "memory_slot" => {
                let updates = u64_field(v, "updates")?;
                let energy_ema = f64_bits_field(v, "energy_ema_bits")?;
                let centroid_ema_hz = f64_bits_field(v, "centroid_ema_bits")?;
                let math_ema = f64_bits_field(v, "math_ema_bits")?;
                let recent_energies = f64_vec_bits_field(v, "recent_bits")?;
                Ok(Self::MemorySlot(MemoryPayload {
                    updates,
                    energy_ema,
                    centroid_ema_hz,
                    math_ema,
                    recent_energies,
                }))
            }
            "note_event" => {
                let arr = v
                    .get("events")
                    .and_then(Value::as_array)
                    .ok_or("missing note_event events array")?;
                let mut events = Vec::with_capacity(arr.len());
                for item in arr {
                    let hz = f32_bits_field(item, "hz_bits")?;
                    events.push(TimedNoteEvent {
                        sample_offset: u32::try_from(u64_field(item, "sample_offset")?)
                            .map_err(|_| "sample_offset overflow")?,
                        node_stable_id: item
                            .get("node_stable_id")
                            .and_then(Value::as_str)
                            .ok_or("missing node_stable_id")?
                            .to_string(),
                        seq: u64_field(item, "seq")?,
                        tick: u32::try_from(u64_field(item, "tick")?)
                            .map_err(|_| "tick overflow")?,
                        duration_frames: u32::try_from(u64_field(item, "duration_frames")?)
                            .map_err(|_| "duration_frames overflow")?,
                        midi: u8::try_from(u64_field(item, "midi")?)
                            .map_err(|_| "midi overflow")?,
                        cents: item
                            .get("cents")
                            .and_then(Value::as_i64)
                            .and_then(|x| i16::try_from(x).ok())
                            .ok_or("invalid cents")?,
                        hz,
                        velocity: u8::try_from(u64_field(item, "velocity")?)
                            .map_err(|_| "velocity overflow")?,
                        glide_cents: item
                            .get("glide_cents")
                            .and_then(Value::as_i64)
                            .and_then(|x| i16::try_from(x).ok())
                            .ok_or("invalid glide_cents")?,
                        glide_ms: u16::try_from(u64_field(item, "glide_ms")?)
                            .map_err(|_| "glide_ms overflow")?,
                        track_name: item
                            .get("track_name")
                            .and_then(Value::as_str)
                            .ok_or("missing track_name")?
                            .to_string(),
                    });
                }
                Ok(Self::NoteEvent(events))
            }
            "beat_event" => {
                let arr = v
                    .get("events")
                    .and_then(Value::as_array)
                    .ok_or("missing beat_event events array")?;
                let mut events = Vec::with_capacity(arr.len());
                for item in arr {
                    let bpm = f64_bits_field(item, "bpm_bits")?;
                    let meter_arr = item
                        .get("meter")
                        .and_then(Value::as_array)
                        .ok_or("missing meter")?;
                    require(meter_arr.len() == 2, "invalid meter length")?;
                    let meter = [
                        u8::try_from(meter_arr[0].as_u64().ok_or("invalid meter[0]")?)
                            .map_err(|_| "meter[0] overflow")?,
                        u8::try_from(meter_arr[1].as_u64().ok_or("invalid meter[1]")?)
                            .map_err(|_| "meter[1] overflow")?,
                    ];
                    events.push(TimedBeatEvent {
                        sample_offset: u32::try_from(u64_field(item, "sample_offset")?)
                            .map_err(|_| "sample_offset overflow")?,
                        node_stable_id: item
                            .get("node_stable_id")
                            .and_then(Value::as_str)
                            .ok_or("missing node_stable_id")?
                            .to_string(),
                        seq: u64_field(item, "seq")?,
                        beat: u64_field(item, "beat")?,
                        bar: u64_field(item, "bar")?,
                        beat_in_bar: u8::try_from(u64_field(item, "beat_in_bar")?)
                            .map_err(|_| "beat_in_bar overflow")?,
                        tick: u64_field(item, "tick")?,
                        bpm,
                        meter,
                    });
                }
                Ok(Self::BeatEvent(events))
            }
            "agent_intent" => {
                let target_hz = match v.get("target_hz_bits") {
                    Some(Value::Null) | None => None,
                    Some(val) => {
                        let bits = val.as_u64().ok_or("invalid target_hz_bits")?;
                        let hz = f64::from_bits(bits);
                        require(hz.is_finite(), "non-finite target_hz_bits")?;
                        Some(hz)
                    }
                };
                let intent = AgentIntentPayload {
                    energy: f64_bits_field(v, "energy_bits")?,
                    brightness: f64_bits_field(v, "brightness_bits")?,
                    tension: f64_bits_field(v, "tension_bits")?,
                    coupling: f64_bits_field(v, "coupling_bits")?,
                    target_hz,
                    regime: v
                        .get("regime")
                        .and_then(Value::as_str)
                        .ok_or("missing agent_intent regime")?
                        .to_string(),
                };
                require(intent.is_finite(), "non-finite agent_intent snapshot")?;
                Ok(Self::AgentIntent(intent))
            }
            other => Err(format!("unknown PortValue snapshot kind '{other}'").into()),
        }
    }
}

// ============================================================================
// Self-Describing Descriptors & Structured Machine-Readable Diagnostics
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortDescriptor {
    pub name: String,
    pub domain: PortDomain,
    pub unit: SignalUnit,
    pub rate: ExecRate,
    pub required: bool,
    pub description: String,
}

impl PortDescriptor {
    pub fn input(
        name: &str,
        domain: PortDomain,
        unit: SignalUnit,
        rate: ExecRate,
        required: bool,
        description: &str,
    ) -> Self {
        Self {
            name: name.to_string(),
            domain,
            unit,
            rate,
            required,
            description: description.to_string(),
        }
    }

    pub fn output(
        name: &str,
        domain: PortDomain,
        unit: SignalUnit,
        rate: ExecRate,
        description: &str,
    ) -> Self {
        Self {
            name: name.to_string(),
            domain,
            unit,
            rate,
            required: false,
            description: description.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeDescriptor {
    pub kind: String,
    pub capabilities: Vec<NodeCapability>,
    pub inputs: Vec<PortDescriptor>,
    pub outputs: Vec<PortDescriptor>,
    pub state_ownership: StateOwnership,
    pub supported_rates: Vec<ExecRate>,
    pub is_causal_delay: bool,
    pub description: String,
}

impl NodeDescriptor {
    pub fn input_index(&self, name: &str) -> Option<usize> {
        self.inputs.iter().position(|p| p.name == name)
    }

    pub fn output_index(&self, name: &str) -> Option<usize> {
        self.outputs.iter().position(|p| p.name == name)
    }

    pub fn has_capability(&self, cap: NodeCapability) -> bool {
        self.capabilities.contains(&cap)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSeverity {
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCode {
    UnsupportedSchema,
    EmptyGraph,
    InvalidSampleRate,
    InvalidBlockSize,
    InvalidTimeConfig,
    InvalidNodeId,
    DuplicateNodeId,
    InvalidNodeConfig,
    UnknownSourceNode,
    UnknownTargetNode,
    UnknownSourcePort,
    UnknownTargetPort,
    InvalidEdgeGain,
    DuplicateEdge,
    DomainMismatch,
    UnitMismatch,
    InvalidRateConversion,
    MissingRequiredInput,
    InstantaneousCycle,
    UnknownOutputBinding,
    InvalidOutputDomain,
    BudgetExceeded,
    HotSwapIncompatible,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: DiagnosticCode,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge_index: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cycle_nodes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}

impl GraphDiagnostic {
    fn error(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self {
            severity: DiagnosticSeverity::Error,
            code,
            message: message.into(),
            node_id: None,
            edge_index: None,
            cycle_nodes: Vec::new(),
            suggestion: None,
        }
    }

    fn with_node(mut self, node_id: impl Into<String>) -> Self {
        self.node_id = Some(node_id.into());
        self
    }

    fn with_edge(mut self, edge_index: usize) -> Self {
        self.edge_index = Some(edge_index);
        self
    }

    fn with_cycle(mut self, cycle_nodes: Vec<String>) -> Self {
        self.cycle_nodes = cycle_nodes;
        self
    }

    fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.suggestion = Some(suggestion.into());
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphCompileError {
    pub diagnostics: Vec<GraphDiagnostic>,
}

impl GraphCompileError {
    pub fn has_code(&self, code: DiagnosticCode) -> bool {
        self.diagnostics.iter().any(|d| d.code == code)
    }
}

impl fmt::Display for GraphCompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unified graph validation failed with {} diagnostic(s):",
            self.diagnostics.len()
        )?;
        for d in &self.diagnostics {
            write!(f, " [{:?}] {}", d.code, d.message)?;
        }
        Ok(())
    }
}

impl std::error::Error for GraphCompileError {}

// ============================================================================
// Declarative Graph Specification (`UnifiedGraphSpec`)
// ============================================================================

fn default_one_f64() -> f64 {
    1.0
}

fn default_max_nodes() -> usize {
    MAX_GRAPH_NODES
}

fn default_max_edges() -> usize {
    MAX_GRAPH_EDGES
}

fn default_max_delay_blocks() -> usize {
    MAX_DELAY_BLOCKS
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphBudget {
    #[serde(default = "default_max_nodes")]
    pub max_nodes: usize,
    #[serde(default = "default_max_edges")]
    pub max_edges: usize,
    #[serde(default = "default_max_delay_blocks")]
    pub max_delay_blocks: usize,
}

impl Default for GraphBudget {
    fn default() -> Self {
        Self {
            max_nodes: MAX_GRAPH_NODES,
            max_edges: MAX_GRAPH_EDGES,
            max_delay_blocks: MAX_DELAY_BLOCKS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnifiedEdgeSpec {
    pub from_node: String,
    pub from_port: String,
    pub to_node: String,
    pub to_port: String,
    #[serde(default = "default_one_f64")]
    pub gain: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputPortRef {
    pub node: String,
    pub port: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "backend", rename_all = "snake_case", deny_unknown_fields)]
pub enum MathKernelBackend {
    Kuramoto {
        agents: usize,
        mean_omega: f64,
        spread_omega: f64,
        base_coupling: f64,
        feedback_coupling_gain: f64,
        beat_drive: f64,
        detune_span_cents: f64,
    },
    Sabra {
        k0: f64,
        lambda: f64,
        viscosity: f64,
        base_forcing: f64,
        feedback_forcing_gain: f64,
        detune_span_cents: f64,
    },
    Equation {
        equation: Equation,
        base_root_hz: f64,
        feedback_hz_span: f64,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum UnifiedNodeConfig {
    ScoreSource {
        score: Score,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track_filter: Option<String>,
        block_frames: u32,
    },
    MathKernel {
        backend: MathKernelBackend,
        block_frames: u32,
    },
    DspVoice {
        instrument: Instrument,
        max_voices: usize,
        gain: f32,
        tone_mod_depth: f32,
        motion_mod_depth: f32,
        block_frames: u32,
    },
    SpectralObserver {
        fft_size: usize,
        block_frames: u32,
    },
    CausalDelay {
        domain: PortDomain,
        unit: SignalUnit,
        rate: ExecRate,
        delay_blocks: usize,
        gain: f64,
        initial_scalar: f64,
    },
    MemorySlot {
        capacity: usize,
        decay: f64,
        rate: ExecRate,
    },
    UnitConvert {
        from_unit: SignalUnit,
        to_unit: SignalUnit,
        rate: ExecRate,
        ref_hz: f64,
        min_val: f64,
        max_val: f64,
    },
    RateConvert {
        domain: PortDomain,
        unit: SignalUnit,
        from_rate: ExecRate,
        to_rate: ExecRate,
    },
    AgentIntent {
        rate: ExecRate,
        initial_intent: AgentIntentPayload,
    },
}

impl UnifiedNodeConfig {
    pub fn kind_tag(&self) -> &'static str {
        match self {
            Self::ScoreSource { .. } => "score_source",
            Self::MathKernel { backend, .. } => match backend {
                MathKernelBackend::Kuramoto { .. } => "math_kernel.kuramoto",
                MathKernelBackend::Sabra { .. } => "math_kernel.sabra",
                MathKernelBackend::Equation { .. } => "math_kernel.equation",
            },
            Self::DspVoice { .. } => "dsp_voice",
            Self::SpectralObserver { .. } => "spectral_observer",
            Self::CausalDelay { .. } => "causal_delay",
            Self::MemorySlot { .. } => "memory_slot",
            Self::UnitConvert { .. } => "unit_convert",
            Self::RateConvert { .. } => "rate_convert",
            Self::AgentIntent { .. } => "agent_intent",
        }
    }

    pub fn descriptor(&self) -> NodeDescriptor {
        match self {
            Self::ScoreSource { block_frames, .. } => NodeDescriptor {
                kind: "score_source".into(),
                capabilities: vec![NodeCapability::ScoreSource],
                inputs: vec![],
                outputs: vec![
                    PortDescriptor::output(
                        "notes",
                        PortDomain::NoteEvent,
                        SignalUnit::Dimensionless,
                        ExecRate::AudioBlock(*block_frames),
                        "Sample-accurate note events extracted from music::Score",
                    ),
                    PortDescriptor::output(
                        "beats",
                        PortDomain::BeatEvent,
                        SignalUnit::Dimensionless,
                        ExecRate::Beat,
                        "Beat boundary events aligned to score conductor",
                    ),
                    PortDescriptor::output(
                        "bars",
                        PortDomain::BeatEvent,
                        SignalUnit::Dimensionless,
                        ExecRate::Bar,
                        "Bar boundary events aligned to score conductor",
                    ),
                ],
                state_ownership: StateOwnership::NodeLocalFast,
                supported_rates: vec![
                    ExecRate::AudioBlock(*block_frames),
                    ExecRate::Beat,
                    ExecRate::Bar,
                ],
                is_causal_delay: false,
                description: "Compatibility adapter reading an authoritative BangerLab music::Score".into(),
            },
            Self::MathKernel { block_frames, .. } => NodeDescriptor {
                kind: self.kind_tag().into(),
                capabilities: vec![NodeCapability::MathKernel],
                inputs: vec![
                    PortDescriptor::input(
                        "beat_in",
                        PortDomain::BeatEvent,
                        SignalUnit::Dimensionless,
                        ExecRate::Beat,
                        false,
                        "Optional beat clock pulses for phase entrainment / forcing",
                    ),
                    PortDescriptor::input(
                        "feedback_in",
                        PortDomain::Control,
                        SignalUnit::Normalized,
                        ExecRate::ControlBlock(*block_frames),
                        false,
                        "Optional normalized causal feedback control signal",
                    ),
                ],
                outputs: vec![
                    PortDescriptor::output(
                        "math_state",
                        PortDomain::MathState,
                        SignalUnit::Dimensionless,
                        ExecRate::ControlBlock(*block_frames),
                        "Structured mathematical kernel dynamical state",
                    ),
                    PortDescriptor::output(
                        "tone_mod",
                        PortDomain::Control,
                        SignalUnit::Normalized,
                        ExecRate::ControlBlock(*block_frames),
                        "Normalized timbral modulation control in [0, 1]",
                    ),
                    PortDescriptor::output(
                        "detune_cents",
                        PortDomain::Control,
                        SignalUnit::Cents,
                        ExecRate::ControlBlock(*block_frames),
                        "Expressive micro-detuning in cents",
                    ),
                    PortDescriptor::output(
                        "pitch_hz",
                        PortDomain::Control,
                        SignalUnit::Hz,
                        ExecRate::ControlBlock(*block_frames),
                        "Derived resonant pitch control in Hz",
                    ),
                ],
                state_ownership: StateOwnership::NodeLocalFast,
                supported_rates: vec![ExecRate::ControlBlock(*block_frames), ExecRate::Beat],
                is_causal_delay: false,
                description: "Compatibility adapter wrapping BangerLab Frontier mathematical synthesis kernels".into(),
            },
            Self::DspVoice { block_frames, .. } => NodeDescriptor {
                kind: "dsp_voice".into(),
                capabilities: vec![NodeCapability::DspVoice, NodeCapability::AudioProducer],
                inputs: vec![
                    PortDescriptor::input(
                        "notes_in",
                        PortDomain::NoteEvent,
                        SignalUnit::Dimensionless,
                        ExecRate::AudioBlock(*block_frames),
                        true,
                        "Sample-accurate note events driving the polyphonic voice pool",
                    ),
                    PortDescriptor::input(
                        "tone_mod",
                        PortDomain::Control,
                        SignalUnit::Normalized,
                        ExecRate::ControlBlock(*block_frames),
                        false,
                        "Optional normalized timbre modulation [0, 1]",
                    ),
                    PortDescriptor::input(
                        "detune_cents",
                        PortDomain::Control,
                        SignalUnit::Cents,
                        ExecRate::ControlBlock(*block_frames),
                        false,
                        "Optional pitch detune offset in cents",
                    ),
                    PortDescriptor::input(
                        "intent_in",
                        PortDomain::AgentIntent,
                        SignalUnit::Dimensionless,
                        ExecRate::ControlBlock(*block_frames),
                        false,
                        "Optional agent intent shaping voice motion and brightness",
                    ),
                ],
                outputs: vec![PortDescriptor::output(
                    "audio_out",
                    PortDomain::Audio,
                    SignalUnit::Linear,
                    ExecRate::AudioBlock(*block_frames),
                    "Stereo float32 linear audio block rendered by dsp::Voice",
                )],
                state_ownership: StateOwnership::NodeLocalFast,
                supported_rates: vec![
                    ExecRate::AudioBlock(*block_frames),
                    ExecRate::ControlBlock(*block_frames),
                ],
                is_causal_delay: false,
                description: "Polyphonic compatibility adapter wrapping authoritative BangerLab dsp::Voice kernels".into(),
            },
            Self::SpectralObserver { block_frames, .. } => NodeDescriptor {
                kind: "spectral_observer".into(),
                capabilities: vec![
                    NodeCapability::SpectralObserver,
                    NodeCapability::AudioConsumer,
                ],
                inputs: vec![PortDescriptor::input(
                    "audio_in",
                    PortDomain::Audio,
                    SignalUnit::Linear,
                    ExecRate::AudioBlock(*block_frames),
                    true,
                    "Stereo audio stream observed causally via rolling FFT",
                )],
                outputs: vec![
                    PortDescriptor::output(
                        "spectral_obs",
                        PortDomain::SpectralObs,
                        SignalUnit::Dimensionless,
                        ExecRate::ControlBlock(*block_frames),
                        "Structured causal spectral observation (RMS, centroid, flux, bands)",
                    ),
                    PortDescriptor::output(
                        "centroid_hz",
                        PortDomain::Control,
                        SignalUnit::Hz,
                        ExecRate::ControlBlock(*block_frames),
                        "Causal spectral centroid in Hz",
                    ),
                    PortDescriptor::output(
                        "energy_norm",
                        PortDomain::Control,
                        SignalUnit::Normalized,
                        ExecRate::ControlBlock(*block_frames),
                        "Causal normalized energy level in [0, 1]",
                    ),
                ],
                state_ownership: StateOwnership::NodeLocalFast,
                supported_rates: vec![
                    ExecRate::AudioBlock(*block_frames),
                    ExecRate::ControlBlock(*block_frames),
                ],
                is_causal_delay: false,
                description: "Strictly causal rolling-FFT spectral analyzer emitting typed observations".into(),
            },
            Self::CausalDelay {
                domain, unit, rate, ..
            } => NodeDescriptor {
                kind: "causal_delay".into(),
                capabilities: vec![NodeCapability::CausalDelay, NodeCapability::FeedbackBreaker],
                inputs: vec![PortDescriptor::input(
                    "in",
                    *domain,
                    *unit,
                    *rate,
                    true,
                    "Signal committed into the causal delay ring after stage evaluation",
                )],
                outputs: vec![PortDescriptor::output(
                    "out",
                    *domain,
                    *unit,
                    *rate,
                    "Delayed causal signal read at block start (breaks instantaneous cycles)",
                )],
                state_ownership: StateOwnership::NodeLocalDelayed,
                supported_rates: vec![*rate],
                is_causal_delay: true,
                description: "Explicit N-block causal delay edge breaking algebraic feedback cycles".into(),
            },
            Self::MemorySlot { rate, .. } => NodeDescriptor {
                kind: "memory_slot".into(),
                capabilities: vec![NodeCapability::MemorySlot, NodeCapability::PersistentState],
                inputs: vec![
                    PortDescriptor::input(
                        "obs_in",
                        PortDomain::SpectralObs,
                        SignalUnit::Dimensionless,
                        *rate,
                        false,
                        "Optional spectral observation folded into persistent memory",
                    ),
                    PortDescriptor::input(
                        "math_in",
                        PortDomain::MathState,
                        SignalUnit::Dimensionless,
                        *rate,
                        false,
                        "Optional mathematical kernel state folded into persistent memory",
                    ),
                    PortDescriptor::input(
                        "ctrl_in",
                        PortDomain::Control,
                        SignalUnit::Normalized,
                        *rate,
                        false,
                        "Optional normalized control folded into persistent memory",
                    ),
                ],
                outputs: vec![
                    PortDescriptor::output(
                        "memory_out",
                        PortDomain::MemorySlot,
                        SignalUnit::Dimensionless,
                        *rate,
                        "Bounded persistent memory slot surviving checkpoints and hot-swaps",
                    ),
                    PortDescriptor::output(
                        "ema_out",
                        PortDomain::Control,
                        SignalUnit::Normalized,
                        *rate,
                        "Exponential moving average of observed energy",
                    ),
                ],
                state_ownership: StateOwnership::CrossBoundaryMemory,
                supported_rates: vec![*rate, ExecRate::PerformanceBoundary],
                is_causal_delay: false,
                description: "Bounded cross-boundary memory slot persisting musical state across renders".into(),
            },
            Self::UnitConvert {
                from_unit,
                to_unit,
                rate,
                ..
            } => NodeDescriptor {
                kind: "unit_convert".into(),
                capabilities: vec![NodeCapability::UnitConvert],
                inputs: vec![PortDescriptor::input(
                    "in",
                    PortDomain::Control,
                    *from_unit,
                    *rate,
                    true,
                    "Input control value in explicit source physical/musical unit",
                )],
                outputs: vec![PortDescriptor::output(
                    "out",
                    PortDomain::Control,
                    *to_unit,
                    *rate,
                    "Converted control value in explicit target physical/musical unit",
                )],
                state_ownership: StateOwnership::Stateless,
                supported_rates: vec![*rate],
                is_causal_delay: false,
                description: "Explicit physical/musical unit converter (e.g., Hz <-> Cents, Linear <-> dB)".into(),
            },
            Self::RateConvert {
                domain,
                unit,
                from_rate,
                to_rate,
            } => NodeDescriptor {
                kind: "rate_convert".into(),
                capabilities: vec![NodeCapability::RateConvert],
                inputs: vec![PortDescriptor::input(
                    "in",
                    *domain,
                    *unit,
                    *from_rate,
                    true,
                    "Input signal at explicit source execution rate",
                )],
                outputs: vec![PortDescriptor::output(
                    "out",
                    *domain,
                    *unit,
                    *to_rate,
                    "Rate-adapted signal at explicit target execution rate",
                )],
                state_ownership: StateOwnership::NodeLocalFast,
                supported_rates: vec![*from_rate, *to_rate],
                is_causal_delay: false,
                description: "Explicit multirate sample-and-hold / decimation rate adapter".into(),
            },
            Self::AgentIntent { rate, .. } => NodeDescriptor {
                kind: "agent_intent".into(),
                capabilities: vec![NodeCapability::AgentIntentSource],
                inputs: vec![],
                outputs: vec![PortDescriptor::output(
                    "intent_out",
                    PortDomain::AgentIntent,
                    SignalUnit::Dimensionless,
                    *rate,
                    "Structured musical/control intent emitted by an autonomous or human agent",
                )],
                state_ownership: StateOwnership::NodeLocalFast,
                supported_rates: vec![*rate],
                is_causal_delay: false,
                description: "Typed musical intent source for agentic steering".into(),
            },
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnifiedNodeSpec {
    pub id: String,
    pub config: UnifiedNodeConfig,
}

impl UnifiedNodeSpec {
    pub fn descriptor(&self) -> NodeDescriptor {
        self.config.descriptor()
    }

    pub fn kind_tag(&self) -> &'static str {
        self.config.kind_tag()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnifiedGraphSpec {
    pub schema: u32,
    pub name: String,
    pub block_frames: u32,
    pub bpm: f64,
    pub meter: [u8; 2],
    pub nodes: Vec<UnifiedNodeSpec>,
    pub edges: Vec<UnifiedEdgeSpec>,
    pub audio_output: OutputPortRef,
    #[serde(default)]
    pub budgets: GraphBudget,
}

// ============================================================================
// Validation, Dependency Staging, Semantic Queries, and Mutation Types
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionStage {
    pub layer: usize,
    pub node_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationSummary {
    pub graph_digest: String,
    pub total_nodes: usize,
    pub active_nodes: usize,
    pub edge_count: usize,
    pub stages: Vec<ExecutionStage>,
    pub causal_delay_nodes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeQueryMatch {
    pub node_id: String,
    pub kind: String,
    pub state_ownership: StateOwnership,
    pub capabilities: Vec<NodeCapability>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CausalHop {
    pub from_node: String,
    pub from_port: String,
    pub to_node: String,
    pub to_port: String,
    pub domain: PortDomain,
    pub unit: SignalUnit,
    pub rate: ExecRate,
    pub crosses_causal_delay: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CausalPath {
    pub hops: Vec<CausalHop>,
    pub total_delay_blocks: usize,
    pub is_feedback_loop: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GraphMutationResult {
    pub mutated_spec: UnifiedGraphSpec,
    pub mutation_summary: String,
    pub before_digest: String,
    pub after_digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotSwapReport {
    pub swapped_node: String,
    pub old_digest: String,
    pub new_digest: String,
    pub preserved_nodes: Vec<String>,
    pub reinitialized_nodes: Vec<String>,
    pub stages: Vec<ExecutionStage>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BlockTelemetry {
    pub block_index: u64,
    pub time: TimeContext,
    pub peak: f32,
    pub rms_left: f32,
    pub rms_right: f32,
    pub notes_emitted: usize,
    pub beats_emitted: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spectral_obs: Option<SpectralObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub math_state: Option<MathStatePayload>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_state: Option<MemoryPayload>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RenderTelemetry {
    pub blocks_rendered: u64,
    pub frames_rendered: u64,
    pub peak: f32,
    pub rms_left: f32,
    pub rms_right: f32,
    pub finite: bool,
    pub notes_emitted: usize,
    pub beats_emitted: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_spectral: Option<SpectralObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_math: Option<MathStatePayload>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_memory: Option<MemoryPayload>,
    pub final_time: TimeContext,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodeStateSnapshot {
    pub kind_tag: String,
    pub ownership: StateOwnership,
    pub state: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GraphCheckpoint {
    pub schema: u32,
    pub graph_digest: String,
    pub sample_rate: u32,
    pub seed: u64,
    pub time: TimeContext,
    pub blocks_executed: u64,
    pub state_digest: String,
    pub node_states: BTreeMap<String, NodeStateSnapshot>,
}

#[derive(Clone, Debug)]
pub struct VerticalSliceDemoResult {
    pub spec_digest: String,
    pub stages: Vec<ExecutionStage>,
    pub audio: Vec<Stereo>,
    pub telemetry: RenderTelemetry,
}

// ============================================================================
// Hashing & Bit-Exact Serialization Helpers
// ============================================================================

pub fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}

fn stable_node_key(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |acc, b| {
        (acc ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

fn u64_field(val: &Value, key: &str) -> Result<u64> {
    val.get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("missing u64 field '{key}'").into())
}

fn usize_field(val: &Value, key: &str) -> Result<usize> {
    let v = u64_field(val, key)?;
    usize::try_from(v).map_err(|_| format!("field '{key}' overflows usize").into())
}

fn f32_bits_field(val: &Value, key: &str) -> Result<f32> {
    let raw = u64_field(val, key)?;
    let bits = u32::try_from(raw).map_err(|_| format!("f32 bits '{key}' exceeds u32::MAX"))?;
    let x = f32::from_bits(bits);
    require(x.is_finite(), format!("non-finite f32 in '{key}'"))?;
    Ok(x)
}

fn f64_bits_field(val: &Value, key: &str) -> Result<f64> {
    let bits = u64_field(val, key)?;
    let x = f64::from_bits(bits);
    require(x.is_finite(), format!("non-finite f64 in '{key}'"))?;
    Ok(x)
}

fn u32_vec_field(val: &Value, key: &str) -> Result<Vec<u32>> {
    let arr = val
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("missing u32 array '{key}'"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let raw = item
            .as_u64()
            .ok_or_else(|| format!("invalid integer element in '{key}'"))?;
        out.push(u32::try_from(raw).map_err(|_| format!("element in '{key}' exceeds u32::MAX"))?);
    }
    Ok(out)
}

fn f32_vec_bits_field(val: &Value, key: &str) -> Result<Vec<f32>> {
    let raw = u32_vec_field(val, key)?;
    let mut out = Vec::with_capacity(raw.len());
    for bits in raw {
        let x = f32::from_bits(bits);
        require(x.is_finite(), format!("non-finite f32 element in '{key}'"))?;
        out.push(x);
    }
    Ok(out)
}

fn f64_vec_bits_field(val: &Value, key: &str) -> Result<Vec<f64>> {
    let arr = val
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("missing f64 bit array '{key}'"))?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let bits = item
            .as_u64()
            .ok_or_else(|| format!("invalid f64 bit element in '{key}'"))?;
        let x = f64::from_bits(bits);
        require(x.is_finite(), format!("non-finite f64 element in '{key}'"))?;
        out.push(x);
    }
    Ok(out)
}

// ============================================================================
// Unit & Rate Conversion Validation Rules
// ============================================================================

fn is_supported_unit_conversion(from: SignalUnit, to: SignalUnit) -> bool {
    if from == to {
        return true;
    }
    matches!(
        (from, to),
        (SignalUnit::Hz, SignalUnit::Cents)
            | (SignalUnit::Cents, SignalUnit::Hz)
            | (SignalUnit::Linear, SignalUnit::Db)
            | (SignalUnit::Db, SignalUnit::Linear)
            | (SignalUnit::Hz, SignalUnit::Normalized)
            | (SignalUnit::Normalized, SignalUnit::Hz)
            | (SignalUnit::Cents, SignalUnit::Normalized)
            | (SignalUnit::Normalized, SignalUnit::Cents)
            | (SignalUnit::Radians, SignalUnit::Normalized)
            | (SignalUnit::Normalized, SignalUnit::Radians)
            | (SignalUnit::Seconds, SignalUnit::Normalized)
            | (SignalUnit::Normalized, SignalUnit::Seconds)
            | (SignalUnit::Linear, SignalUnit::Normalized)
            | (SignalUnit::Normalized, SignalUnit::Linear)
    )
}

fn is_supported_rate_conversion(domain: PortDomain, from: ExecRate, to: ExecRate) -> bool {
    if !from.is_valid() || !to.is_valid() {
        return false;
    }
    if from == to {
        return true;
    }
    // Raw audio buffers cannot be losslessly coerced directly to coarse musical boundaries.
    if domain == PortDomain::Audio
        && matches!(
            to,
            ExecRate::Beat | ExecRate::Bar | ExecRate::PerformanceBoundary
        )
    {
        return false;
    }
    // AudioSample-to-Block requires explicit matching sample domain; control/event/state
    // rates can be adapted cleanly across ControlBlock, Beat, Bar, PerformanceBoundary.
    !matches!(
        (domain, from, to),
        (PortDomain::Audio, _, ExecRate::ControlBlock(_))
            | (PortDomain::Audio, ExecRate::ControlBlock(_), _)
    )
}

fn convert_unit_value(
    val: f64,
    from: SignalUnit,
    to: SignalUnit,
    ref_hz: f64,
    min_val: f64,
    max_val: f64,
) -> f64 {
    if from == to {
        return val;
    }
    let span = (max_val - min_val).max(1e-9);
    match (from, to) {
        (SignalUnit::Hz, SignalUnit::Cents) => 1200.0 * (val.max(1e-3) / ref_hz.max(1e-3)).log2(),
        (SignalUnit::Cents, SignalUnit::Hz) => {
            ref_hz * 2.0f64.powf(val.clamp(-7200.0, 7200.0) / 1200.0)
        }
        (SignalUnit::Linear, SignalUnit::Db) => 20.0 * val.abs().max(1e-12).log10(),
        (SignalUnit::Db, SignalUnit::Linear) => 10.0f64.powf(val.clamp(-120.0, 36.0) / 20.0),
        (SignalUnit::Hz, SignalUnit::Normalized)
        | (SignalUnit::Cents, SignalUnit::Normalized)
        | (SignalUnit::Seconds, SignalUnit::Normalized)
        | (SignalUnit::Linear, SignalUnit::Normalized) => ((val - min_val) / span).clamp(0.0, 1.0),
        (SignalUnit::Normalized, SignalUnit::Hz)
        | (SignalUnit::Normalized, SignalUnit::Cents)
        | (SignalUnit::Normalized, SignalUnit::Seconds)
        | (SignalUnit::Normalized, SignalUnit::Linear) => min_val + val.clamp(0.0, 1.0) * span,
        (SignalUnit::Radians, SignalUnit::Normalized) => (val / TAU).rem_euclid(1.0),
        (SignalUnit::Normalized, SignalUnit::Radians) => val.clamp(0.0, 1.0) * TAU,
        _ => val,
    }
}

// ============================================================================
// Graph Spec Validation, Digest, Queries, and Deterministic Compilation
// ============================================================================

fn validate_node_config(
    node: &UnifiedNodeSpec,
    sample_rate: u32,
    graph_block_frames: u32,
    diagnostics: &mut Vec<GraphDiagnostic>,
) {
    match &node.config {
        UnifiedNodeConfig::ScoreSource {
            score,
            track_filter,
            block_frames,
        } => {
            if !(1..=4096).contains(block_frames) {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidBlockSize,
                        format!(
                            "ScoreSource '{}' has invalid block_frames {}",
                            node.id, block_frames
                        ),
                    )
                    .with_node(&node.id),
                );
            } else if *block_frames != graph_block_frames {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidRateConversion,
                        format!(
                            "ScoreSource '{}' block_frames {} does not match graph block_frames {}",
                            node.id, block_frames, graph_block_frames
                        ),
                    )
                    .with_node(&node.id)
                    .with_suggestion(format!(
                        "Set ScoreSource block_frames to {}",
                        graph_block_frames
                    )),
                );
            }
            if let Err(e) = score.validate() {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidNodeConfig,
                        format!("ScoreSource '{}' invalid score: {e}", node.id),
                    )
                    .with_node(&node.id),
                );
            }
            if let Some(tf) = track_filter {
                if !score.tracks.iter().any(|t| t.name == *tf) {
                    diagnostics.push(
                        GraphDiagnostic::error(
                            DiagnosticCode::InvalidNodeConfig,
                            format!(
                                "ScoreSource '{}' track_filter '{}' not found in score",
                                node.id, tf
                            ),
                        )
                        .with_node(&node.id),
                    );
                }
            }
        }
        UnifiedNodeConfig::MathKernel {
            backend,
            block_frames,
        } => {
            if !(1..=4096).contains(block_frames) {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidBlockSize,
                        format!(
                            "MathKernel '{}' invalid block_frames {}",
                            node.id, block_frames
                        ),
                    )
                    .with_node(&node.id),
                );
            }
            match backend {
                MathKernelBackend::Kuramoto {
                    agents,
                    mean_omega,
                    spread_omega,
                    base_coupling,
                    feedback_coupling_gain,
                    beat_drive,
                    detune_span_cents,
                } => {
                    if let Err(e) = KuramotoEnsemble::seeded(
                        *agents,
                        *mean_omega,
                        *spread_omega,
                        *base_coupling,
                        0,
                    ) {
                        diagnostics.push(
                            GraphDiagnostic::error(
                                DiagnosticCode::InvalidNodeConfig,
                                format!("MathKernel '{}' invalid Kuramoto config: {e}", node.id),
                            )
                            .with_node(&node.id),
                        );
                    }
                    if !feedback_coupling_gain.is_finite()
                        || !beat_drive.is_finite()
                        || !detune_span_cents.is_finite()
                        || *beat_drive < 0.0
                        || detune_span_cents.abs() > 1200.0
                    {
                        diagnostics.push(
                            GraphDiagnostic::error(
                                DiagnosticCode::InvalidNodeConfig,
                                format!(
                                    "MathKernel '{}' has out-of-range modulation gains",
                                    node.id
                                ),
                            )
                            .with_node(&node.id),
                        );
                    }
                }
                MathKernelBackend::Sabra {
                    k0,
                    lambda,
                    viscosity,
                    base_forcing,
                    feedback_forcing_gain,
                    detune_span_cents,
                } => {
                    if let Err(e) = SabraCascade::new(*k0, *lambda, *viscosity) {
                        diagnostics.push(
                            GraphDiagnostic::error(
                                DiagnosticCode::InvalidNodeConfig,
                                format!("MathKernel '{}' invalid Sabra config: {e}", node.id),
                            )
                            .with_node(&node.id),
                        );
                    }
                    if !base_forcing.is_finite()
                        || !feedback_forcing_gain.is_finite()
                        || !detune_span_cents.is_finite()
                        || base_forcing.abs() > 100.0
                        || detune_span_cents.abs() > 1200.0
                    {
                        diagnostics.push(
                            GraphDiagnostic::error(
                                DiagnosticCode::InvalidNodeConfig,
                                format!("MathKernel '{}' has invalid Sabra gains", node.id),
                            )
                            .with_node(&node.id),
                        );
                    }
                }
                MathKernelBackend::Equation {
                    equation,
                    base_root_hz,
                    feedback_hz_span,
                } => {
                    if let Err(e) = equation.compile(sample_rate, *base_root_hz) {
                        diagnostics.push(
                            GraphDiagnostic::error(
                                DiagnosticCode::InvalidNodeConfig,
                                format!("MathKernel '{}' invalid Equation config: {e}", node.id),
                            )
                            .with_node(&node.id),
                        );
                    }
                    if !feedback_hz_span.is_finite() || feedback_hz_span.abs() > 4000.0 {
                        diagnostics.push(
                            GraphDiagnostic::error(
                                DiagnosticCode::InvalidNodeConfig,
                                format!("MathKernel '{}' invalid feedback_hz_span", node.id),
                            )
                            .with_node(&node.id),
                        );
                    }
                }
            }
        }
        UnifiedNodeConfig::DspVoice {
            instrument,
            max_voices,
            gain,
            tone_mod_depth,
            motion_mod_depth,
            block_frames,
        } => {
            if let Err(e) = instrument.validate() {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidNodeConfig,
                        format!("DspVoice '{}' invalid instrument: {e}", node.id),
                    )
                    .with_node(&node.id),
                );
            }
            if !(1..=32).contains(max_voices)
                || !gain.is_finite()
                || !(0.0..=4.0).contains(gain)
                || !tone_mod_depth.is_finite()
                || !motion_mod_depth.is_finite()
            {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidNodeConfig,
                        format!(
                            "DspVoice '{}' invalid polyphony/gain/modulation parameters",
                            node.id
                        ),
                    )
                    .with_node(&node.id),
                );
            }
            if !(1..=4096).contains(block_frames) {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidBlockSize,
                        format!(
                            "DspVoice '{}' invalid block_frames {}",
                            node.id, block_frames
                        ),
                    )
                    .with_node(&node.id),
                );
            }
        }
        UnifiedNodeConfig::SpectralObserver {
            fft_size,
            block_frames,
        } => {
            if !fft_size.is_power_of_two() || !(64..=4096).contains(fft_size) {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidNodeConfig,
                        format!(
                            "SpectralObserver '{}' fft_size {} must be power of two in 64..=4096",
                            node.id, fft_size
                        ),
                    )
                    .with_node(&node.id),
                );
            }
            if !(1..=4096).contains(block_frames) {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidBlockSize,
                        format!(
                            "SpectralObserver '{}' invalid block_frames {}",
                            node.id, block_frames
                        ),
                    )
                    .with_node(&node.id),
                );
            }
        }
        UnifiedNodeConfig::CausalDelay {
            rate,
            delay_blocks,
            gain,
            initial_scalar,
            ..
        } => {
            if !rate.is_valid() {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidRateConversion,
                        format!("CausalDelay '{}' has invalid rate {:?}", node.id, rate),
                    )
                    .with_node(&node.id),
                );
            }
            if *delay_blocks == 0 || *delay_blocks > MAX_DELAY_BLOCKS {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidNodeConfig,
                        format!(
                            "CausalDelay '{}' delay_blocks {} must be in 1..={}",
                            node.id, delay_blocks, MAX_DELAY_BLOCKS
                        ),
                    )
                    .with_node(&node.id)
                    .with_suggestion("Use delay_blocks >= 1 to guarantee causal feedback"),
                );
            }
            if !gain.is_finite() || gain.abs() > 4.0 || !initial_scalar.is_finite() {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidNodeConfig,
                        format!(
                            "CausalDelay '{}' has non-finite or unbounded gain/initial_scalar",
                            node.id
                        ),
                    )
                    .with_node(&node.id),
                );
            }
        }
        UnifiedNodeConfig::MemorySlot {
            capacity,
            decay,
            rate,
        } => {
            if !(1..=1024).contains(capacity)
                || !decay.is_finite()
                || !(0.0..=0.9999).contains(decay)
                || !rate.is_valid()
            {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidNodeConfig,
                        format!("MemorySlot '{}' invalid capacity/decay/rate", node.id),
                    )
                    .with_node(&node.id),
                );
            }
        }
        UnifiedNodeConfig::UnitConvert {
            from_unit,
            to_unit,
            rate,
            ref_hz,
            min_val,
            max_val,
        } => {
            if !is_supported_unit_conversion(*from_unit, *to_unit) {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::UnitMismatch,
                        format!(
                            "UnitConvert '{}' unsupported conversion {:?} -> {:?}",
                            node.id, from_unit, to_unit
                        ),
                    )
                    .with_node(&node.id),
                );
            }
            if !rate.is_valid()
                || !ref_hz.is_finite()
                || *ref_hz <= 0.0
                || !min_val.is_finite()
                || !max_val.is_finite()
                || *max_val <= *min_val
            {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidNodeConfig,
                        format!(
                            "UnitConvert '{}' invalid ref_hz or [min_val, max_val]",
                            node.id
                        ),
                    )
                    .with_node(&node.id),
                );
            }
        }
        UnifiedNodeConfig::RateConvert {
            domain,
            from_rate,
            to_rate,
            ..
        } => {
            if !is_supported_rate_conversion(*domain, *from_rate, *to_rate) {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidRateConversion,
                        format!(
                            "RateConvert '{}' invalid conversion {:?} -> {:?} for domain {:?}",
                            node.id, from_rate, to_rate, domain
                        ),
                    )
                    .with_node(&node.id),
                );
            }
        }
        UnifiedNodeConfig::AgentIntent {
            rate,
            initial_intent,
        } => {
            if !rate.is_valid() || !initial_intent.is_finite() {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidNodeConfig,
                        format!(
                            "AgentIntent '{}' has invalid rate or non-finite intent",
                            node.id
                        ),
                    )
                    .with_node(&node.id),
                );
            }
        }
    }
}

/// Extract a deterministic directed cycle from the subset of nodes still having in-degree > 0.
fn find_deterministic_cycle(
    nodes: &[UnifiedNodeSpec],
    consumers: &[Vec<usize>],
    in_degree: &[usize],
) -> Vec<String> {
    let n = nodes.len();
    let mut candidates: Vec<usize> = (0..n).filter(|&i| in_degree[i] > 0).collect();
    candidates.sort_by(|&a, &b| nodes[a].id.cmp(&nodes[b].id));

    let mut state = vec![0u8; n]; // 0 = unvisited, 1 = visiting, 2 = done
    let mut stack = Vec::new();

    fn dfs(
        u: usize,
        nodes: &[UnifiedNodeSpec],
        consumers: &[Vec<usize>],
        in_degree: &[usize],
        state: &mut [u8],
        stack: &mut Vec<usize>,
    ) -> Option<Vec<String>> {
        state[u] = 1;
        stack.push(u);
        let mut nexts: Vec<usize> = consumers[u]
            .iter()
            .copied()
            .filter(|&v| in_degree[v] > 0)
            .collect();
        nexts.sort_by(|&a, &b| nodes[a].id.cmp(&nodes[b].id));
        nexts.dedup();
        for v in nexts {
            if state[v] == 1 {
                let pos = stack.iter().position(|&x| x == v).unwrap_or(0);
                let mut cycle: Vec<String> = stack[pos..]
                    .iter()
                    .map(|&idx| nodes[idx].id.clone())
                    .collect();
                cycle.push(nodes[v].id.clone());
                return Some(cycle);
            }
            if state[v] == 0 {
                if let Some(cycle) = dfs(v, nodes, consumers, in_degree, state, stack) {
                    return Some(cycle);
                }
            }
        }
        stack.pop();
        state[u] = 2;
        None
    }

    for start in candidates {
        if state[start] == 0 {
            if let Some(cycle) = dfs(start, nodes, consumers, in_degree, &mut state, &mut stack) {
                return cycle;
            }
        }
    }
    Vec::new()
}

struct PreparedTopology {
    summary: ValidationSummary,
    descs: Vec<NodeDescriptor>,
    id_to_idx: HashMap<String, usize>,
    stage_indices: Vec<Vec<usize>>,
    delay_commit_order: Vec<usize>,
    /// `input_wires[dst_idx][dst_port]` sorted canonically by `(src_node_id, src_port_name, edge_idx)`.
    input_wires: Vec<Vec<Vec<CompiledWire>>>,
    output_node_idx: usize,
    output_port_idx: usize,
}

#[derive(Clone, Debug)]
struct CompiledWire {
    src_node: usize,
    src_port: usize,
    gain: f64,
}

impl UnifiedGraphSpec {
    pub fn digest(&self) -> Result<String> {
        let bytes = serde_json::to_vec(self)?;
        Ok(fnv1a_hex(&bytes))
    }

    pub fn to_json_pretty(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn from_json(raw: &str) -> Result<Self> {
        Ok(serde_json::from_str(raw)?)
    }

    fn validate_and_plan(
        &self,
        sample_rate: u32,
    ) -> std::result::Result<PreparedTopology, GraphCompileError> {
        let mut diagnostics = Vec::new();

        if self.schema != UNIFIED_GRAPH_SCHEMA {
            diagnostics.push(GraphDiagnostic::error(
                DiagnosticCode::UnsupportedSchema,
                format!(
                    "expected unified graph schema {}, got {}",
                    UNIFIED_GRAPH_SCHEMA, self.schema
                ),
            ));
        }
        if check_rate(sample_rate).is_err() {
            diagnostics.push(GraphDiagnostic::error(
                DiagnosticCode::InvalidSampleRate,
                format!("sample rate {} outside 8000..=192000 Hz", sample_rate),
            ));
        }
        if !(1..=4096).contains(&self.block_frames) {
            diagnostics.push(GraphDiagnostic::error(
                DiagnosticCode::InvalidBlockSize,
                format!("block_frames {} outside 1..=4096", self.block_frames),
            ));
        }
        if TimeContext::new(sample_rate.clamp(8_000, 192_000), self.bpm, self.meter).is_err() {
            diagnostics.push(GraphDiagnostic::error(
                DiagnosticCode::InvalidTimeConfig,
                format!("invalid bpm {} or meter {:?}", self.bpm, self.meter),
            ));
        }
        if self.nodes.is_empty() {
            diagnostics.push(GraphDiagnostic::error(
                DiagnosticCode::EmptyGraph,
                "unified graph must contain at least one node",
            ));
        }
        if self.nodes.len() > self.budgets.max_nodes {
            diagnostics.push(GraphDiagnostic::error(
                DiagnosticCode::BudgetExceeded,
                format!(
                    "node count {} exceeds budget {}",
                    self.nodes.len(),
                    self.budgets.max_nodes
                ),
            ));
        }
        if self.edges.len() > self.budgets.max_edges {
            diagnostics.push(GraphDiagnostic::error(
                DiagnosticCode::BudgetExceeded,
                format!(
                    "edge count {} exceeds budget {}",
                    self.edges.len(),
                    self.budgets.max_edges
                ),
            ));
        }

        let n = self.nodes.len();
        let mut id_to_idx: HashMap<String, usize> = HashMap::with_capacity(n);
        let mut descs: Vec<NodeDescriptor> = Vec::with_capacity(n);
        let mut total_delay_blocks = 0usize;

        for (idx, node) in self.nodes.iter().enumerate() {
            if node.id.is_empty()
                || node.id.len() > 64
                || !node
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidNodeId,
                        format!("invalid node id '{}'", node.id),
                    )
                    .with_node(&node.id),
                );
            } else if id_to_idx.insert(node.id.clone(), idx).is_some() {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::DuplicateNodeId,
                        format!("duplicate node id '{}'", node.id),
                    )
                    .with_node(&node.id),
                );
            }
            if let UnifiedNodeConfig::CausalDelay { delay_blocks, .. } = &node.config {
                total_delay_blocks = total_delay_blocks.saturating_add(*delay_blocks);
            }
            validate_node_config(
                node,
                sample_rate.clamp(8_000, 192_000),
                self.block_frames,
                &mut diagnostics,
            );
            descs.push(node.descriptor());
        }

        if total_delay_blocks > self.budgets.max_delay_blocks {
            diagnostics.push(GraphDiagnostic::error(
                DiagnosticCode::BudgetExceeded,
                format!(
                    "total causal delay blocks {} exceeds budget {}",
                    total_delay_blocks, self.budgets.max_delay_blocks
                ),
            ));
        }

        // Validate audio output binding
        let mut output_binding: Option<(usize, usize)> = None;
        match id_to_idx.get(&self.audio_output.node).copied() {
            None => diagnostics.push(
                GraphDiagnostic::error(
                    DiagnosticCode::UnknownOutputBinding,
                    format!("unknown audio_output node '{}'", self.audio_output.node),
                )
                .with_node(&self.audio_output.node),
            ),
            Some(out_idx) => match descs[out_idx].output_index(&self.audio_output.port) {
                None => diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::UnknownOutputBinding,
                        format!(
                            "unknown audio_output port '{}.{}'",
                            self.audio_output.node, self.audio_output.port
                        ),
                    )
                    .with_node(&self.audio_output.node),
                ),
                Some(port_idx) => {
                    let port = &descs[out_idx].outputs[port_idx];
                    if port.domain != PortDomain::Audio {
                        diagnostics.push(
                            GraphDiagnostic::error(
                                DiagnosticCode::InvalidOutputDomain,
                                format!(
                                    "audio_output '{}.{}' has domain {:?}, expected Audio",
                                    self.audio_output.node, self.audio_output.port, port.domain
                                ),
                            )
                            .with_node(&self.audio_output.node),
                        );
                    } else if port.rate != ExecRate::AudioBlock(self.block_frames) {
                        diagnostics.push(
                            GraphDiagnostic::error(
                                DiagnosticCode::InvalidRateConversion,
                                format!(
                                    "audio_output '{}.{}' has rate {:?}, expected AudioBlock({})",
                                    self.audio_output.node,
                                    self.audio_output.port,
                                    port.rate,
                                    self.block_frames
                                ),
                            )
                            .with_node(&self.audio_output.node),
                        );
                    } else {
                        output_binding = Some((out_idx, port_idx));
                    }
                }
            },
        }

        // Validate all edges (collecting every domain/unit/rate mismatch rather than failing early)
        let mut raw_wires: Vec<Vec<Vec<(String, String, usize, CompiledWire)>>> = descs
            .iter()
            .map(|d| vec![Vec::new(); d.inputs.len()])
            .collect();
        let mut seen_edges: BTreeSet<(usize, usize, usize, usize)> = BTreeSet::new();
        let mut consumers: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut in_degree: Vec<usize> = vec![0; n];
        let mut all_predecessors: Vec<Vec<usize>> = vec![Vec::new(); n];

        for (edge_idx, edge) in self.edges.iter().enumerate() {
            if !edge.gain.is_finite() || edge.gain.abs() > 16.0 {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidEdgeGain,
                        format!(
                            "edge #{} ({}.{} -> {}.{}) has invalid gain {}",
                            edge_idx,
                            edge.from_node,
                            edge.from_port,
                            edge.to_node,
                            edge.to_port,
                            edge.gain
                        ),
                    )
                    .with_edge(edge_idx),
                );
            }

            let src_idx = match id_to_idx.get(&edge.from_node).copied() {
                Some(i) => i,
                None => {
                    diagnostics.push(
                        GraphDiagnostic::error(
                            DiagnosticCode::UnknownSourceNode,
                            format!(
                                "edge #{} references unknown source node '{}'",
                                edge_idx, edge.from_node
                            ),
                        )
                        .with_edge(edge_idx),
                    );
                    continue;
                }
            };
            let dst_idx = match id_to_idx.get(&edge.to_node).copied() {
                Some(i) => i,
                None => {
                    diagnostics.push(
                        GraphDiagnostic::error(
                            DiagnosticCode::UnknownTargetNode,
                            format!(
                                "edge #{} references unknown target node '{}'",
                                edge_idx, edge.to_node
                            ),
                        )
                        .with_edge(edge_idx),
                    );
                    continue;
                }
            };
            let src_port = match descs[src_idx].output_index(&edge.from_port) {
                Some(p) => p,
                None => {
                    diagnostics.push(
                        GraphDiagnostic::error(
                            DiagnosticCode::UnknownSourcePort,
                            format!(
                                "edge #{} references unknown output port '{}.{}'",
                                edge_idx, edge.from_node, edge.from_port
                            ),
                        )
                        .with_node(&edge.from_node)
                        .with_edge(edge_idx),
                    );
                    continue;
                }
            };
            let dst_port = match descs[dst_idx].input_index(&edge.to_port) {
                Some(p) => p,
                None => {
                    diagnostics.push(
                        GraphDiagnostic::error(
                            DiagnosticCode::UnknownTargetPort,
                            format!(
                                "edge #{} references unknown input port '{}.{}'",
                                edge_idx, edge.to_node, edge.to_port
                            ),
                        )
                        .with_node(&edge.to_node)
                        .with_edge(edge_idx),
                    );
                    continue;
                }
            };

            if !seen_edges.insert((src_idx, src_port, dst_idx, dst_port)) {
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::DuplicateEdge,
                        format!(
                            "duplicate edge #{} ({}.{} -> {}.{})",
                            edge_idx, edge.from_node, edge.from_port, edge.to_node, edge.to_port
                        ),
                    )
                    .with_edge(edge_idx),
                );
            }

            let src_desc = &descs[src_idx].outputs[src_port];
            let dst_desc = &descs[dst_idx].inputs[dst_port];

            let mut edge_ok = true;
            if src_desc.domain != dst_desc.domain {
                edge_ok = false;
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::DomainMismatch,
                        format!(
                            "domain mismatch on edge #{}: '{}.{}' ({:?}) -> '{}.{}' ({:?})",
                            edge_idx,
                            edge.from_node,
                            edge.from_port,
                            src_desc.domain,
                            edge.to_node,
                            edge.to_port,
                            dst_desc.domain
                        ),
                    )
                    .with_node(&edge.to_node)
                    .with_edge(edge_idx),
                );
            }
            if src_desc.domain == dst_desc.domain && src_desc.unit != dst_desc.unit {
                edge_ok = false;
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::UnitMismatch,
                        format!(
                            "unit mismatch on edge #{}: '{}.{}' ({:?}) -> '{}.{}' ({:?})",
                            edge_idx,
                            edge.from_node,
                            edge.from_port,
                            src_desc.unit,
                            edge.to_node,
                            edge.to_port,
                            dst_desc.unit
                        ),
                    )
                    .with_node(&edge.to_node)
                    .with_edge(edge_idx)
                    .with_suggestion(format!(
                        "Insert an explicit UnitConvert node ({:?} -> {:?})",
                        src_desc.unit, dst_desc.unit
                    )),
                );
            }
            if src_desc.rate != dst_desc.rate {
                edge_ok = false;
                diagnostics.push(
                    GraphDiagnostic::error(
                        DiagnosticCode::InvalidRateConversion,
                        format!(
                            "implicit rate conversion rejected on edge #{}: '{}.{}' ({:?}) -> '{}.{}' ({:?})",
                            edge_idx,
                            edge.from_node,
                            edge.from_port,
                            src_desc.rate,
                            edge.to_node,
                            edge.to_port,
                            dst_desc.rate
                        ),
                    )
                    .with_node(&edge.to_node)
                    .with_edge(edge_idx)
                    .with_suggestion(format!(
                        "Insert an explicit RateConvert node ({:?} -> {:?}) or align port rates",
                        src_desc.rate, dst_desc.rate
                    )),
                );
            }

            if edge_ok {
                raw_wires[dst_idx][dst_port].push((
                    edge.from_node.clone(),
                    edge.from_port.clone(),
                    edge_idx,
                    CompiledWire {
                        src_node: src_idx,
                        src_port,
                        gain: edge.gain,
                    },
                ));
                all_predecessors[dst_idx].push(src_idx);
                // Edges entering a CausalDelay write buffer do not create instantaneous dependencies.
                if !descs[dst_idx].is_causal_delay {
                    consumers[src_idx].push(dst_idx);
                    in_degree[dst_idx] += 1;
                }
            }
        }

        // Check required inputs on all nodes
        for (idx, desc) in descs.iter().enumerate() {
            for (p_idx, port) in desc.inputs.iter().enumerate() {
                if port.required && raw_wires[idx][p_idx].is_empty() {
                    diagnostics.push(
                        GraphDiagnostic::error(
                            DiagnosticCode::MissingRequiredInput,
                            format!(
                                "required input '{}.{}' ({:?}, {:?}, {:?}) is not connected",
                                self.nodes[idx].id, port.name, port.domain, port.unit, port.rate
                            ),
                        )
                        .with_node(&self.nodes[idx].id),
                    );
                }
            }
        }

        // Topological dependency-layer scheduling (Kahn with deterministic BTreeSet ordering)
        let mut deg = in_degree.clone();
        let mut ready: BTreeSet<(String, usize)> = BTreeSet::new();
        let mut node_layer = vec![0usize; n];
        for idx in 0..n {
            if deg[idx] == 0 {
                ready.insert((self.nodes[idx].id.clone(), idx));
            }
        }
        let mut visited = 0usize;
        while let Some((_id, idx)) = ready.pop_first() {
            visited += 1;
            let cur_layer = node_layer[idx];
            for &next in &consumers[idx] {
                node_layer[next] = node_layer[next].max(cur_layer + 1);
                deg[next] -= 1;
                if deg[next] == 0 {
                    ready.insert((self.nodes[next].id.clone(), next));
                }
            }
        }

        if visited < n {
            let cycle = find_deterministic_cycle(&self.nodes, &consumers, &deg);
            diagnostics.push(
                GraphDiagnostic::error(
                    DiagnosticCode::InstantaneousCycle,
                    format!(
                        "instantaneous algebraic dependency cycle detected: {}",
                        if cycle.is_empty() {
                            "unresolved cycle".into()
                        } else {
                            cycle.join(" -> ")
                        }
                    ),
                )
                .with_cycle(cycle)
                .with_suggestion(
                    "Insert an explicit CausalDelay node (delay_blocks >= 1) along the feedback edge",
                ),
            );
        }

        if !diagnostics.is_empty() {
            return Err(GraphCompileError { diagnostics });
        }

        let (output_node_idx, output_port_idx) = output_binding.expect("validated audio_output");

        // Reachability backward from audio_output + persistent memory + spectral observers
        // (including inputs feeding CausalDelay nodes).
        let mut active = vec![false; n];
        let mut stack = vec![output_node_idx];
        for (idx, desc) in descs.iter().enumerate() {
            if desc.state_ownership == StateOwnership::CrossBoundaryMemory
                || desc.has_capability(NodeCapability::SpectralObserver)
            {
                stack.push(idx);
            }
        }
        while let Some(idx) = stack.pop() {
            if !active[idx] {
                active[idx] = true;
                for &pred in &all_predecessors[idx] {
                    if !active[pred] {
                        stack.push(pred);
                    }
                }
            }
        }

        // Group active nodes into compact dependency-layered stages (canonical node_id order per stage).
        let mut layer_buckets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for idx in 0..n {
            if active[idx] {
                layer_buckets.entry(node_layer[idx]).or_default().push(idx);
            }
        }
        let mut stage_indices = Vec::with_capacity(layer_buckets.len());
        let mut stages = Vec::with_capacity(layer_buckets.len());
        for (compact_layer, (_raw_layer, mut bucket)) in layer_buckets.into_iter().enumerate() {
            bucket.sort_by(|&a, &b| self.nodes[a].id.cmp(&self.nodes[b].id));
            let node_ids = bucket.iter().map(|&i| self.nodes[i].id.clone()).collect();
            stages.push(ExecutionStage {
                layer: compact_layer,
                node_ids,
            });
            stage_indices.push(bucket);
        }

        // Canonical commit order for active causal delays
        let mut delay_commit_order: Vec<usize> = (0..n)
            .filter(|&i| active[i] && descs[i].is_causal_delay)
            .collect();
        delay_commit_order.sort_by(|&a, &b| self.nodes[a].id.cmp(&self.nodes[b].id));
        let causal_delay_nodes: Vec<String> = delay_commit_order
            .iter()
            .map(|&i| self.nodes[i].id.clone())
            .collect();

        // Sort input fan-in wires canonically by (from_node, from_port, edge_idx)
        let input_wires = raw_wires
            .into_iter()
            .map(|node_ports| {
                node_ports
                    .into_iter()
                    .map(|mut port_wires| {
                        port_wires.sort_by(|a, b| {
                            a.0.cmp(&b.0)
                                .then_with(|| a.1.cmp(&b.1))
                                .then_with(|| a.2.cmp(&b.2))
                        });
                        port_wires.into_iter().map(|(_, _, _, w)| w).collect()
                    })
                    .collect()
            })
            .collect();

        let graph_digest = self.digest().map_err(|e| GraphCompileError {
            diagnostics: vec![GraphDiagnostic::error(
                DiagnosticCode::InvalidNodeConfig,
                format!("failed to compute graph digest: {e}"),
            )],
        })?;

        let active_nodes: usize = stage_indices.iter().map(Vec::len).sum();
        let summary = ValidationSummary {
            graph_digest,
            total_nodes: n,
            active_nodes,
            edge_count: self.edges.len(),
            stages,
            causal_delay_nodes,
        };

        Ok(PreparedTopology {
            summary,
            descs,
            id_to_idx,
            stage_indices,
            delay_commit_order,
            input_wires,
            output_node_idx,
            output_port_idx,
        })
    }

    pub fn validate(
        &self,
        sample_rate: u32,
    ) -> std::result::Result<ValidationSummary, GraphCompileError> {
        Ok(self.validate_and_plan(sample_rate)?.summary)
    }

    pub fn compile(
        &self,
        sample_rate: u32,
        seed: u64,
    ) -> std::result::Result<CompiledUnifiedGraph, GraphCompileError> {
        let plan = self.validate_and_plan(sample_rate)?;
        let time =
            TimeContext::new(sample_rate, self.bpm, self.meter).map_err(|e| GraphCompileError {
                diagnostics: vec![GraphDiagnostic::error(
                    DiagnosticCode::InvalidTimeConfig,
                    format!("{e}"),
                )],
            })?;

        let mut runtime_nodes = Vec::with_capacity(self.nodes.len());
        let mut outputs: Vec<Vec<PortValue>> = Vec::with_capacity(self.nodes.len());

        for (idx, node) in self.nodes.iter().enumerate() {
            let desc = &plan.descs[idx];
            let node_seed = derive(seed, &[0x554e_4946_4945_4401, stable_node_key(&node.id)]);
            let runtime = build_runtime_node(
                &node.id,
                &node.config,
                sample_rate,
                self.block_frames,
                node_seed,
            )
            .map_err(|e| GraphCompileError {
                diagnostics: vec![GraphDiagnostic::error(
                    DiagnosticCode::InvalidNodeConfig,
                    format!("failed to construct node '{}': {e}", node.id),
                )
                .with_node(&node.id)],
            })?;

            let node_out: Vec<PortValue> = desc
                .outputs
                .iter()
                .map(|p| PortValue::default_for(p.domain, self.block_frames as usize, 0.0))
                .collect();
            outputs.push(node_out);
            runtime_nodes.push(CompiledNode {
                id: node.id.clone(),
                kind_tag: node.kind_tag().to_string(),
                desc: desc.clone(),
                runtime,
            });
        }

        Ok(CompiledUnifiedGraph {
            spec: self.clone(),
            sample_rate,
            seed,
            time,
            blocks_executed: 0,
            summary: plan.summary,
            id_to_idx: plan.id_to_idx,
            stage_indices: plan.stage_indices,
            delay_commit_order: plan.delay_commit_order,
            input_wires: plan.input_wires,
            output_node_idx: plan.output_node_idx,
            output_port_idx: plan.output_port_idx,
            nodes: runtime_nodes,
            outputs,
        })
    }

    pub fn query_nodes_by_capability(&self, cap: NodeCapability) -> Vec<NodeQueryMatch> {
        query_nodes_by_capability(self, cap)
    }

    pub fn trace_causal_paths(&self, from_node: &str, to_node: &str) -> Result<Vec<CausalPath>> {
        trace_causal_paths(self, from_node, to_node)
    }
}

// ============================================================================
// Runtime Node Implementations (Compatibility Adapters)
// ============================================================================

trait RuntimeNodeImpl: Send {
    fn execute(
        &mut self,
        node_id: &str,
        time: TimeContext,
        block_frames: usize,
        inputs: &[Option<PortValue>],
        outputs: &mut [PortValue],
    ) -> Result<()>;

    fn commit_delay(&mut self, _inputs: &[Option<PortValue>]) -> Result<()> {
        Ok(())
    }

    fn snapshot_state(&self) -> Value;
    fn restore_state(&mut self, state: &Value) -> Result<()>;
}

struct CompiledNode {
    id: String,
    kind_tag: String,
    desc: NodeDescriptor,
    runtime: Box<dyn RuntimeNodeImpl>,
}

// ----------------------------------------------------------------------------
// 1. ScoreSourceNode — wraps real `music::Score`
// ----------------------------------------------------------------------------

#[derive(Clone)]
struct ScheduledNote {
    start_frame: u64,
    duration_frames: u32,
    tick: u32,
    midi: u8,
    cents: i16,
    hz: f32,
    velocity: u8,
    glide_cents: i16,
    glide_ms: u16,
    track_name: String,
}

#[derive(Clone)]
struct ScheduledBeat {
    frame: u64,
    beat: u64,
    bar: u64,
    beat_in_bar: u8,
    tick: u64,
    bpm: f64,
    meter: [u8; 2],
}

struct ScoreSourceRuntime {
    notes: Vec<ScheduledNote>,
    beats: Vec<ScheduledBeat>,
    note_cursor: usize,
    beat_cursor: usize,
    next_seq: u64,
}

impl ScoreSourceRuntime {
    fn new(score: &Score, track_filter: Option<&str>, sample_rate: u32) -> Result<Self> {
        score.validate()?;
        let mut notes = Vec::new();
        for track in &score.tracks {
            if let Some(filter) = track_filter {
                if track.name != filter {
                    continue;
                }
            } else if track.instrument.kind.percussion() {
                continue;
            }
            for n in &track.notes {
                let start_frame = score.frame(n.tick, sample_rate) as u64;
                let end_frame = score
                    .frame(n.tick + n.duration, sample_rate)
                    .max(start_frame as usize + 1) as u64;
                let dur = (end_frame - start_frame).min(u64::from(u32::MAX)) as u32;
                notes.push(ScheduledNote {
                    start_frame,
                    duration_frames: dur,
                    tick: n.tick,
                    midi: n.pitch.midi,
                    cents: n.pitch.cents,
                    hz: n.pitch.hz(),
                    velocity: n.velocity,
                    glide_cents: n.glide_cents,
                    glide_ms: n.glide_ms,
                    track_name: track.name.clone(),
                });
            }
        }
        notes.sort_by(|a, b| {
            a.start_frame
                .cmp(&b.start_frame)
                .then_with(|| a.track_name.cmp(&b.track_name))
                .then_with(|| a.midi.cmp(&b.midi))
                .then_with(|| a.cents.cmp(&b.cents))
        });

        // Precompute exact beat & bar events from score conductor
        let total_ticks = score.total_ticks();
        let conductor: Vec<(u32, music::TimingChange)> = score.conductor().collect();
        let mut beats = Vec::new();
        let mut beat_idx = 0u64;
        for seg_idx in 0..conductor.len() {
            let (seg_start_tick, change) = conductor[seg_idx];
            let seg_end_tick = conductor
                .get(seg_idx + 1)
                .map(|&(t, _)| t)
                .unwrap_or(total_ticks);
            let bar_ticks = change.bar_ticks().max(1);
            let beat_ticks = (PPQ * 4 / u32::from(change.meter[1])).max(1);
            let bpm = 60_000_000.0 / f64::from(change.tempo_us);
            let mut tick = seg_start_tick;
            while tick < seg_end_tick {
                let rel = tick - seg_start_tick;
                let bar = u64::from(change.bar) + u64::from(rel / bar_ticks);
                let beat_in_bar = ((rel % bar_ticks) / beat_ticks) as u8;
                let frame = score.frame(tick, sample_rate) as u64;
                beats.push(ScheduledBeat {
                    frame,
                    beat: beat_idx,
                    bar,
                    beat_in_bar,
                    tick: u64::from(tick),
                    bpm,
                    meter: change.meter,
                });
                beat_idx += 1;
                tick = tick.saturating_add(beat_ticks);
            }
        }

        Ok(Self {
            notes,
            beats,
            note_cursor: 0,
            beat_cursor: 0,
            next_seq: 1,
        })
    }
}

impl RuntimeNodeImpl for ScoreSourceRuntime {
    fn execute(
        &mut self,
        node_id: &str,
        time: TimeContext,
        block_frames: usize,
        _inputs: &[Option<PortValue>],
        outputs: &mut [PortValue],
    ) -> Result<()> {
        let block_start = time.sample_frame;
        let block_end = block_start + block_frames as u64;

        let mut emitted_notes = Vec::new();
        while self.note_cursor < self.notes.len()
            && self.notes[self.note_cursor].start_frame < block_start
        {
            self.note_cursor += 1;
        }
        while self.note_cursor < self.notes.len()
            && self.notes[self.note_cursor].start_frame < block_end
        {
            let n = &self.notes[self.note_cursor];
            let seq = self.next_seq;
            self.next_seq += 1;
            emitted_notes.push(TimedNoteEvent {
                sample_offset: (n.start_frame - block_start) as u32,
                node_stable_id: node_id.to_string(),
                seq,
                tick: n.tick,
                duration_frames: n.duration_frames,
                midi: n.midi,
                cents: n.cents,
                hz: n.hz,
                velocity: n.velocity,
                glide_cents: n.glide_cents,
                glide_ms: n.glide_ms,
                track_name: n.track_name.clone(),
            });
            self.note_cursor += 1;
        }
        sort_note_events(&mut emitted_notes);

        let mut emitted_beats = Vec::new();
        let mut emitted_bars = Vec::new();
        while self.beat_cursor < self.beats.len()
            && self.beats[self.beat_cursor].frame < block_start
        {
            self.beat_cursor += 1;
        }
        while self.beat_cursor < self.beats.len() && self.beats[self.beat_cursor].frame < block_end
        {
            let b = &self.beats[self.beat_cursor];
            let seq = self.next_seq;
            self.next_seq += 1;
            let ev = TimedBeatEvent {
                sample_offset: (b.frame - block_start) as u32,
                node_stable_id: node_id.to_string(),
                seq,
                beat: b.beat,
                bar: b.bar,
                beat_in_bar: b.beat_in_bar,
                tick: b.tick,
                bpm: b.bpm,
                meter: b.meter,
            };
            if b.beat_in_bar == 0 {
                emitted_bars.push(ev.clone());
            }
            emitted_beats.push(ev);
            self.beat_cursor += 1;
        }
        sort_beat_events(&mut emitted_beats);
        sort_beat_events(&mut emitted_bars);

        outputs[0] = PortValue::NoteEvent(emitted_notes);
        outputs[1] = PortValue::BeatEvent(emitted_beats);
        outputs[2] = PortValue::BeatEvent(emitted_bars);
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        json!({
            "note_cursor": self.note_cursor,
            "beat_cursor": self.beat_cursor,
            "next_seq": self.next_seq,
        })
    }

    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.note_cursor = usize_field(state, "note_cursor")?;
        self.beat_cursor = usize_field(state, "beat_cursor")?;
        self.next_seq = u64_field(state, "next_seq")?;
        Ok(())
    }
}

// ----------------------------------------------------------------------------
// 2. MathKernelNode — wraps real `KuramotoEnsemble`, `SabraCascade`, `Equation`
// ----------------------------------------------------------------------------

enum MathKernelState {
    Kuramoto {
        ensemble: KuramotoEnsemble,
        base_coupling: f64,
        feedback_coupling_gain: f64,
        beat_drive: f64,
        detune_span_cents: f64,
        ext_phase: f64,
    },
    Sabra {
        cascade: SabraCascade,
        base_forcing: f64,
        feedback_forcing_gain: f64,
        detune_span_cents: f64,
        phase_acc: f64,
    },
    Equation {
        program: Program,
        base_root_hz: f64,
        feedback_hz_span: f64,
    },
}

struct MathKernelRuntime {
    sample_rate: u32,
    state: MathKernelState,
}

impl MathKernelRuntime {
    fn new(backend: &MathKernelBackend, sample_rate: u32, seed: u64) -> Result<Self> {
        let state = match backend {
            MathKernelBackend::Kuramoto {
                agents,
                mean_omega,
                spread_omega,
                base_coupling,
                feedback_coupling_gain,
                beat_drive,
                detune_span_cents,
            } => {
                let ensemble = KuramotoEnsemble::seeded(
                    *agents,
                    *mean_omega,
                    *spread_omega,
                    *base_coupling,
                    derive(seed, &[0x4b55_5241_4d4f_544f]),
                )?;
                MathKernelState::Kuramoto {
                    ensemble,
                    base_coupling: *base_coupling,
                    feedback_coupling_gain: *feedback_coupling_gain,
                    beat_drive: *beat_drive,
                    detune_span_cents: *detune_span_cents,
                    ext_phase: 0.0,
                }
            }
            MathKernelBackend::Sabra {
                k0,
                lambda,
                viscosity,
                base_forcing,
                feedback_forcing_gain,
                detune_span_cents,
            } => {
                let mut cascade = SabraCascade::new(*k0, *lambda, *viscosity)?;
                let mut rng = Rng::new(derive(seed, &[0x5341_4252_4101]));
                let mut init = [Complex64::new(0.0, 0.0); SABRA_SHELLS];
                for s in init.iter_mut().take(3) {
                    *s = Complex64::new(
                        f64::from(rng.signed()) * 0.25,
                        f64::from(rng.signed()) * 0.25,
                    );
                }
                cascade.set_shells(&init)?;
                cascade.set_forcing([
                    Complex64::new(*base_forcing, 0.1 * *base_forcing),
                    Complex64::new(-0.2 * *base_forcing, 0.15 * *base_forcing),
                ])?;
                MathKernelState::Sabra {
                    cascade,
                    base_forcing: *base_forcing,
                    feedback_forcing_gain: *feedback_forcing_gain,
                    detune_span_cents: *detune_span_cents,
                    phase_acc: 0.0,
                }
            }
            MathKernelBackend::Equation {
                equation,
                base_root_hz,
                feedback_hz_span,
            } => {
                let program = equation.compile(sample_rate, *base_root_hz)?;
                MathKernelState::Equation {
                    program,
                    base_root_hz: *base_root_hz,
                    feedback_hz_span: *feedback_hz_span,
                }
            }
        };
        Ok(Self { sample_rate, state })
    }
}

impl RuntimeNodeImpl for MathKernelRuntime {
    fn execute(
        &mut self,
        _node_id: &str,
        time: TimeContext,
        block_frames: usize,
        inputs: &[Option<PortValue>],
        outputs: &mut [PortValue],
    ) -> Result<()> {
        let beat_pulse = match inputs.first().and_then(Option::as_ref) {
            Some(PortValue::BeatEvent(ev)) => !ev.is_empty(),
            _ => false,
        };
        let feedback = match inputs.get(1).and_then(Option::as_ref) {
            Some(PortValue::Control(v)) => v.clamp(-2.0, 4.0),
            _ => 0.0,
        };
        let dt = (block_frames as f64 / f64::from(self.sample_rate)).clamp(1e-6, 0.1);

        match &mut self.state {
            MathKernelState::Kuramoto {
                ensemble,
                base_coupling,
                feedback_coupling_gain,
                beat_drive,
                detune_span_cents,
                ext_phase,
            } => {
                let coupling =
                    (*base_coupling + *feedback_coupling_gain * feedback).clamp(0.0, 200.0);
                ensemble.set_coupling(coupling)?;
                let omega_beat = TAU * (time.bpm / 60.0);
                if beat_pulse {
                    *ext_phase = 0.0;
                } else {
                    *ext_phase = (*ext_phase + omega_beat * dt).rem_euclid(TAU);
                }
                let drive = if beat_pulse {
                    *beat_drive * (1.0 + feedback.abs())
                } else {
                    *beat_drive * 0.35 * (0.25 + feedback.abs())
                };
                ensemble.step_rk4(dt, *ext_phase, drive)?;
                let (order_r, psi) = ensemble.order_parameter();
                let offsets = ensemble.micro_timing_offsets_s();
                let tone_mod =
                    (0.15 + 0.70 * order_r + 0.15 * feedback.clamp(0.0, 1.0)).clamp(0.0, 1.0);
                let detune_cents = psi.sin() * *detune_span_cents * (0.35 + 0.65 * order_r);
                let pitch_hz = (220.0 * 2.0f64.powf(detune_cents / 1200.0)).clamp(20.0, 8000.0);

                outputs[0] = PortValue::MathState(MathStatePayload {
                    kernel: "kuramoto".into(),
                    primary: order_r,
                    secondary: psi,
                    values: offsets,
                });
                outputs[1] = PortValue::Control(tone_mod);
                outputs[2] = PortValue::Control(detune_cents);
                outputs[3] = PortValue::Control(pitch_hz);
            }
            MathKernelState::Sabra {
                cascade,
                base_forcing,
                feedback_forcing_gain,
                detune_span_cents,
                phase_acc,
            } => {
                let beat_boost = if beat_pulse { 1.35 } else { 1.0 };
                let f = ((*base_forcing + *feedback_forcing_gain * feedback) * beat_boost)
                    .clamp(-50.0, 50.0);
                *phase_acc = (*phase_acc + dt * TAU * 0.5).rem_euclid(TAU);
                let (s, c) = phase_acc.sin_cos();
                cascade.set_forcing([
                    Complex64::new(f * c, f * s),
                    Complex64::new(-0.3 * f * s, 0.3 * f * c),
                ])?;
                cascade.step_rk4(dt.min(0.02))?;
                let energy = cascade.inviscid_energy();
                let high_share = cascade.high_shell_share();
                let amps = cascade.normalized_amplitudes();
                let tone_mod = (0.2 + 0.8 * high_share).clamp(0.0, 1.0);
                let detune_cents = (amps[1] - amps[2]) * *detune_span_cents;
                let pitch_hz = (220.0 * 2.0f64.powf(detune_cents / 1200.0)).clamp(20.0, 8000.0);

                outputs[0] = PortValue::MathState(MathStatePayload {
                    kernel: "sabra".into(),
                    primary: energy,
                    secondary: high_share,
                    values: amps.to_vec(),
                });
                outputs[1] = PortValue::Control(tone_mod);
                outputs[2] = PortValue::Control(detune_cents);
                outputs[3] = PortValue::Control(pitch_hz);
            }
            MathKernelState::Equation {
                program,
                base_root_hz,
                feedback_hz_span,
            } => {
                let nyq_guard = f64::from(self.sample_rate) * 0.43;
                let root = (*base_root_hz + *feedback_hz_span * feedback).clamp(16.0, nyq_guard);
                program.set_root(root)?;
                let mut buf = vec![0.0f32; block_frames];
                program.process(&mut buf)?;
                let mut sum = 0.0f64;
                let mut sq = 0.0f64;
                for &x in &buf {
                    let xf = f64::from(x);
                    sum += xf;
                    sq += xf * xf;
                }
                let n = block_frames.max(1) as f64;
                let mean = sum / n;
                let rms = (sq / n).sqrt();
                let tone_mod = (0.25 + 0.75 * rms.clamp(0.0, 1.0)).clamp(0.0, 1.0);
                let detune_cents = (mean * 40.0).clamp(-100.0, 100.0);

                outputs[0] = PortValue::MathState(MathStatePayload {
                    kernel: "equation".into(),
                    primary: rms,
                    secondary: mean,
                    values: vec![root, rms, mean],
                });
                outputs[1] = PortValue::Control(tone_mod);
                outputs[2] = PortValue::Control(detune_cents);
                outputs[3] = PortValue::Control(root);
            }
        }
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        match &self.state {
            MathKernelState::Kuramoto {
                ensemble,
                ext_phase,
                ..
            } => json!({
                "backend": "kuramoto",
                "phase_bits": ensemble.phase.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
                "omega_bits": ensemble.omega.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
                "coupling_bits": ensemble.coupling.to_bits(),
                "ext_phase_bits": ext_phase.to_bits(),
            }),
            MathKernelState::Sabra {
                cascade, phase_acc, ..
            } => json!({
                "backend": "sabra",
                "shells_re_bits": cascade.shells.iter().map(|z| z.re.to_bits()).collect::<Vec<_>>(),
                "shells_im_bits": cascade.shells.iter().map(|z| z.im.to_bits()).collect::<Vec<_>>(),
                "forcing_re_bits": cascade.forcing.iter().map(|z| z.re.to_bits()).collect::<Vec<_>>(),
                "forcing_im_bits": cascade.forcing.iter().map(|z| z.im.to_bits()).collect::<Vec<_>>(),
                "phase_acc_bits": phase_acc.to_bits(),
            }),
            MathKernelState::Equation { program, .. } => json!({
                "backend": "equation",
                "program": program.snapshot_json(),
            }),
        }
    }

    fn restore_state(&mut self, state: &Value) -> Result<()> {
        match &mut self.state {
            MathKernelState::Kuramoto {
                ensemble,
                ext_phase,
                ..
            } => {
                let phases = f64_vec_bits_field(state, "phase_bits")?;
                let omegas = f64_vec_bits_field(state, "omega_bits")?;
                let coupling = f64_bits_field(state, "coupling_bits")?;
                *ensemble = KuramotoEnsemble::new(phases, omegas, coupling)?;
                *ext_phase = f64_bits_field(state, "ext_phase_bits")?;
            }
            MathKernelState::Sabra {
                cascade, phase_acc, ..
            } => {
                let sre = f64_vec_bits_field(state, "shells_re_bits")?;
                let sim = f64_vec_bits_field(state, "shells_im_bits")?;
                let fre = f64_vec_bits_field(state, "forcing_re_bits")?;
                let fim = f64_vec_bits_field(state, "forcing_im_bits")?;
                require(
                    sre.len() == SABRA_SHELLS
                        && sim.len() == SABRA_SHELLS
                        && fre.len() == 2
                        && fim.len() == 2,
                    "invalid Sabra snapshot lengths",
                )?;
                let mut shells = [Complex64::new(0.0, 0.0); SABRA_SHELLS];
                for i in 0..SABRA_SHELLS {
                    shells[i] = Complex64::new(sre[i], sim[i]);
                }
                cascade.set_shells(&shells)?;
                cascade.set_forcing([
                    Complex64::new(fre[0], fim[0]),
                    Complex64::new(fre[1], fim[1]),
                ])?;
                *phase_acc = f64_bits_field(state, "phase_acc_bits")?;
            }
            MathKernelState::Equation { program, .. } => {
                let p = state
                    .get("program")
                    .ok_or("missing equation program snapshot")?;
                program.restore_json(p)?;
            }
        }
        Ok(())
    }
}

// ----------------------------------------------------------------------------
// 3. DspVoiceNode — wraps real `dsp::Instrument` & `dsp::Voice`
// ----------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
struct VoiceSliceControl {
    start_frame: usize,
    len: usize,
    tone_bits: u32,
    motion_bits: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct VoiceReplayRecipe {
    note_id: u64,
    instrument: Instrument,
    hz: f32,
    start_frame: usize,
    gate_frame: usize,
    velocity: u8,
    seed: u64,
    glide_cents: i16,
    glide_ms: u16,
    history: Vec<VoiceSliceControl>,
}

/// Bit-exact integer-only serialization of `VoiceReplayRecipe` so JSON round-trips
/// never suffer decimal float ULP drift in `state_digest`.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct InstrumentBits {
    schema: u32,
    kind: Kind,
    attack_s_bits: u32,
    release_s_bits: u32,
    tone_bits: u32,
    motion_bits: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    piano_model_bits: Option<[u32; 6]>,
}

impl InstrumentBits {
    fn from_instrument(inst: Instrument) -> Self {
        Self {
            schema: inst.schema,
            kind: inst.kind,
            attack_s_bits: inst.attack_s.to_bits(),
            release_s_bits: inst.release_s.to_bits(),
            tone_bits: inst.tone.to_bits(),
            motion_bits: inst.motion.to_bits(),
            piano_model_bits: inst.piano_model.map(|pm| {
                [
                    pm.hammer_hardness.to_bits(),
                    pm.strike_position.to_bits(),
                    pm.string_stiffness.to_bits(),
                    pm.unison_spread.to_bits(),
                    pm.bridge_coupling.to_bits(),
                    pm.soundboard.to_bits(),
                ]
            }),
        }
    }

    fn to_instrument(&self) -> Result<Instrument> {
        let piano_model = match self.piano_model_bits {
            Some(bits) => {
                let vals = bits.map(f32::from_bits);
                require(
                    vals.iter().all(|x| x.is_finite()),
                    "non-finite piano_model bits in voice snapshot",
                )?;
                Some(PianoModel {
                    hammer_hardness: vals[0],
                    strike_position: vals[1],
                    string_stiffness: vals[2],
                    unison_spread: vals[3],
                    bridge_coupling: vals[4],
                    soundboard: vals[5],
                })
            }
            None => None,
        };
        let inst = Instrument {
            schema: self.schema,
            kind: self.kind,
            attack_s: f32::from_bits(self.attack_s_bits),
            release_s: f32::from_bits(self.release_s_bits),
            tone: f32::from_bits(self.tone_bits),
            motion: f32::from_bits(self.motion_bits),
            piano_model,
        };
        inst.validate()?;
        Ok(inst)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct VoiceRecipeBits {
    note_id: u64,
    instrument: InstrumentBits,
    hz_bits: u32,
    start_frame: usize,
    gate_frame: usize,
    velocity: u8,
    seed: u64,
    glide_cents: i16,
    glide_ms: u16,
    history: Vec<VoiceSliceControl>,
}

impl VoiceRecipeBits {
    fn from_recipe(r: &VoiceReplayRecipe) -> Self {
        Self {
            note_id: r.note_id,
            instrument: InstrumentBits::from_instrument(r.instrument),
            hz_bits: r.hz.to_bits(),
            start_frame: r.start_frame,
            gate_frame: r.gate_frame,
            velocity: r.velocity,
            seed: r.seed,
            glide_cents: r.glide_cents,
            glide_ms: r.glide_ms,
            history: r.history.clone(),
        }
    }

    fn to_recipe(&self) -> Result<VoiceReplayRecipe> {
        let hz = f32::from_bits(self.hz_bits);
        require(
            hz.is_finite() && hz > 0.0,
            "invalid hz_bits in voice snapshot",
        )?;
        Ok(VoiceReplayRecipe {
            note_id: self.note_id,
            instrument: self.instrument.to_instrument()?,
            hz,
            start_frame: self.start_frame,
            gate_frame: self.gate_frame,
            velocity: self.velocity,
            seed: self.seed,
            glide_cents: self.glide_cents,
            glide_ms: self.glide_ms,
            history: self.history.clone(),
        })
    }
}

struct ActiveVoiceSlot {
    recipe: VoiceReplayRecipe,
    voice: Voice,
    last_rms: f32,
}

struct DspVoiceRuntime {
    instrument: Instrument,
    sample_rate: u32,
    seed: u64,
    max_voices: usize,
    gain: f32,
    tone_mod_depth: f32,
    motion_mod_depth: f32,
    note_counter: u64,
    slots: Vec<Option<ActiveVoiceSlot>>,
    bank: Option<Arc<WaveBank>>,
    board: Option<PianoBoard>,
}

impl DspVoiceRuntime {
    fn new(
        instrument: Instrument,
        sample_rate: u32,
        seed: u64,
        max_voices: usize,
        gain: f32,
        tone_mod_depth: f32,
        motion_mod_depth: f32,
    ) -> Result<Self> {
        instrument.validate()?;
        let bank = if instrument.kind == Kind::Neural {
            let (model, _) = Model::fit(seed);
            Some(Arc::new(WaveBank::bake(&model, sample_rate)))
        } else {
            None
        };
        let board = instrument
            .piano_model
            .map(|pm| PianoBoard::new(sample_rate, pm.soundboard));
        let mut slots = Vec::with_capacity(max_voices);
        for _ in 0..max_voices {
            slots.push(None);
        }
        Ok(Self {
            instrument,
            sample_rate,
            seed,
            max_voices,
            gain,
            tone_mod_depth,
            motion_mod_depth,
            note_counter: 0,
            slots,
            bank,
            board,
        })
    }

    fn allocate_slot(&self, now_frame: usize) -> usize {
        if let Some(i) = self.slots.iter().position(Option::is_none) {
            return i;
        }
        if let Some((i, _)) = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let slot = s.as_ref()?;
                (now_frame >= slot.recipe.gate_frame).then_some((i, slot.recipe.start_frame))
            })
            .min_by_key(|&(i, start)| (start, i))
        {
            return i;
        }
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let slot = s.as_ref()?;
                Some((i, slot.last_rms.to_bits(), slot.recipe.start_frame))
            })
            .min_by_key(|&(i, rms, start)| (rms, start, i))
            .map(|(i, _, _)| i)
            .unwrap_or(0)
    }

    fn trigger(&mut self, onset_frame: usize, ev: &TimedNoteEvent, detune_cents: f64) {
        let nyq_guard = self.sample_rate as f32 * 0.45;
        let detuned_hz = ev.hz * 2.0f32.powf((detune_cents as f32) / 1200.0);
        if !self.instrument.kind.percussion()
            && (!detuned_hz.is_finite() || detuned_hz <= 16.0 || detuned_hz >= nyq_guard)
        {
            return;
        }
        let safe_hz = detuned_hz.clamp(20.0, self.sample_rate as f32 * 0.44);
        self.note_counter += 1;
        let note_id = self.note_counter;
        let gate_frame = onset_frame + (ev.duration_frames as usize).max(1);
        let note_seed = derive(self.seed, &[0x4453_5056_4f49_4345, note_id]);
        let mut voice = Voice::new(
            self.instrument,
            self.sample_rate,
            safe_hz,
            onset_frame,
            gate_frame,
            ev.velocity.clamp(1, 127),
            note_seed,
        );
        if ev.glide_cents != 0 {
            voice = voice.with_glide(ev.glide_cents, ev.glide_ms);
        }
        let recipe = VoiceReplayRecipe {
            note_id,
            instrument: self.instrument,
            hz: safe_hz,
            start_frame: onset_frame,
            gate_frame,
            velocity: ev.velocity.clamp(1, 127),
            seed: note_seed,
            glide_cents: ev.glide_cents,
            glide_ms: ev.glide_ms,
            history: Vec::new(),
        };
        let slot_idx = self.allocate_slot(onset_frame);
        self.slots[slot_idx] = Some(ActiveVoiceSlot {
            recipe,
            voice,
            last_rms: 1.0,
        });
    }
}

impl RuntimeNodeImpl for DspVoiceRuntime {
    fn execute(
        &mut self,
        _node_id: &str,
        time: TimeContext,
        block_frames: usize,
        inputs: &[Option<PortValue>],
        outputs: &mut [PortValue],
    ) -> Result<()> {
        let block_start = time.sample_frame as usize;
        let block_end = block_start + block_frames;

        let tone_mod = match inputs.get(1).and_then(Option::as_ref) {
            Some(PortValue::Control(v)) => *v as f32,
            _ => 0.5,
        };
        let detune_cents = match inputs.get(2).and_then(Option::as_ref) {
            Some(PortValue::Control(v)) => *v,
            _ => 0.0,
        };
        let (intent_bright, intent_energy) = match inputs.get(3).and_then(Option::as_ref) {
            Some(PortValue::AgentIntent(intent)) => {
                ((intent.brightness - 0.5) as f32, intent.energy as f32)
            }
            _ => (0.0, 0.5),
        };

        if let Some(PortValue::NoteEvent(events)) = inputs.first().and_then(Option::as_ref) {
            for ev in events {
                let offset = (ev.sample_offset as usize).min(block_frames.saturating_sub(1));
                self.trigger(block_start + offset, ev, detune_cents);
            }
        }

        let effective_tone =
            (self.instrument.tone + (tone_mod - 0.5) * self.tone_mod_depth + intent_bright * 0.25)
                .clamp(0.0, 1.0);
        let effective_motion = (self.instrument.motion
            + (tone_mod - 0.5) * self.motion_mod_depth
            + (intent_energy - 0.5) * 0.2)
            .clamp(0.0, 1.0);

        let tone_buf = vec![effective_tone; block_frames];
        let motion_buf = vec![effective_motion; block_frames];
        let tone_bits = effective_tone.to_bits();
        let motion_bits = effective_motion.to_bits();

        let mut mix = vec![[0.0f32; 2]; block_frames];
        let mut voice_buf = vec![[0.0f32; 2]; block_frames];
        let bank_ref = self.bank.as_deref();

        // Render voices in canonical slot order
        for slot_opt in &mut self.slots {
            let mut finished = false;
            if let Some(slot) = slot_opt.as_mut() {
                voice_buf.fill([0.0, 0.0]);
                slot.voice.render_controlled(
                    block_start,
                    &mut voice_buf,
                    [1.0, 1.0],
                    bank_ref,
                    Some((&tone_buf, &motion_buf)),
                );
                let mut sq = 0.0f32;
                for i in 0..block_frames {
                    mix[i][0] += voice_buf[i][0];
                    mix[i][1] += voice_buf[i][1];
                    sq += voice_buf[i][0] * voice_buf[i][0] + voice_buf[i][1] * voice_buf[i][1];
                }
                slot.last_rms = (sq / (2.0 * block_frames.max(1) as f32)).sqrt();
                slot.recipe.history.push(VoiceSliceControl {
                    start_frame: block_start,
                    len: block_frames,
                    tone_bits,
                    motion_bits,
                });
                if slot.voice.end <= block_end {
                    finished = true;
                }
            }
            if finished {
                *slot_opt = None;
            }
        }

        if let Some(board) = &mut self.board {
            for s in &mut mix {
                board.process(s);
            }
        }

        for s in &mut mix {
            s[0] = (s[0] * self.gain).clamp(-4.0, 4.0);
            s[1] = (s[1] * self.gain).clamp(-4.0, 4.0);
            require(
                s[0].is_finite() && s[1].is_finite(),
                "DspVoice produced non-finite audio sample",
            )?;
        }

        outputs[0] = PortValue::Audio(AudioBlockData { frames: mix });
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        let slots_json: Vec<Value> = self
            .slots
            .iter()
            .map(|opt| match opt {
                Some(s) => json!({
                    "recipe": VoiceRecipeBits::from_recipe(&s.recipe),
                    "last_rms_bits": s.last_rms.to_bits(),
                }),
                None => Value::Null,
            })
            .collect();
        json!({
            "note_counter": self.note_counter,
            "slots": slots_json,
            "board": self.board.as_ref().map(PianoBoard::snapshot_json),
        })
    }

    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.note_counter = u64_field(state, "note_counter")?;
        let arr = state
            .get("slots")
            .and_then(Value::as_array)
            .ok_or("missing DspVoice slots snapshot")?;
        require(
            arr.len() == self.max_voices,
            format!(
                "DspVoice slot count mismatch: expected {}, got {}",
                self.max_voices,
                arr.len()
            ),
        )?;

        let bank_ref = self.bank.as_deref();
        for (dst, item) in self.slots.iter_mut().zip(arr.iter()) {
            if item.is_null() {
                *dst = None;
                continue;
            }
            let recipe_bits: VoiceRecipeBits = serde_json::from_value(
                item.get("recipe")
                    .cloned()
                    .ok_or("missing DspVoice recipe")?,
            )?;
            let recipe = recipe_bits.to_recipe()?;
            let last_rms = f32_bits_field(item, "last_rms_bits")?;
            let mut voice = Voice::new(
                recipe.instrument,
                self.sample_rate,
                recipe.hz,
                recipe.start_frame,
                recipe.gate_frame,
                recipe.velocity,
                recipe.seed,
            );
            if recipe.glide_cents != 0 {
                voice = voice.with_glide(recipe.glide_cents, recipe.glide_ms);
            }
            let mut scratch = Vec::new();
            let mut t_buf = Vec::new();
            let mut m_buf = Vec::new();
            for step in &recipe.history {
                scratch.resize(step.len, [0.0, 0.0]);
                scratch.fill([0.0, 0.0]);
                t_buf.resize(step.len, 0.0);
                m_buf.resize(step.len, 0.0);
                t_buf.fill(f32::from_bits(step.tone_bits));
                m_buf.fill(f32::from_bits(step.motion_bits));
                voice.render_controlled(
                    step.start_frame,
                    &mut scratch,
                    [1.0, 1.0],
                    bank_ref,
                    Some((&t_buf, &m_buf)),
                );
            }
            *dst = Some(ActiveVoiceSlot {
                recipe,
                voice,
                last_rms,
            });
        }
        if let Some(board) = &mut self.board {
            if let Some(bv) = state.get("board").filter(|v| !v.is_null()) {
                board.restore_json(bv)?;
            }
        }
        Ok(())
    }
}

// ----------------------------------------------------------------------------
// 4. SpectralObserverNode — causal rolling-FFT energy/centroid/flux observer
// ----------------------------------------------------------------------------

struct SpectralObserverRuntime {
    sample_rate: u32,
    fft_size: usize,
    ring: Vec<f32>,
    cursor: usize,
    filled: usize,
    hann: Vec<f64>,
    fft: Arc<dyn Fft<f64>>,
    fft_buf: Vec<Complex64>,
    fft_scratch: Vec<Complex64>,
    prev_mag: Vec<f64>,
}

impl SpectralObserverRuntime {
    fn new(sample_rate: u32, fft_size: usize) -> Self {
        let mut planner = FftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(fft_size);
        let scratch_len = fft.get_inplace_scratch_len();
        let hann: Vec<f64> = (0..fft_size)
            .map(|i| 0.5 - 0.5 * (TAU * i as f64 / fft_size as f64).cos())
            .collect();
        Self {
            sample_rate,
            fft_size,
            ring: vec![0.0; fft_size],
            cursor: 0,
            filled: 0,
            hann,
            fft,
            fft_buf: vec![Complex64::new(0.0, 0.0); fft_size],
            fft_scratch: vec![Complex64::new(0.0, 0.0); scratch_len],
            prev_mag: vec![0.0; fft_size / 2 + 1],
        }
    }
}

impl RuntimeNodeImpl for SpectralObserverRuntime {
    fn execute(
        &mut self,
        _node_id: &str,
        _time: TimeContext,
        _block_frames: usize,
        inputs: &[Option<PortValue>],
        outputs: &mut [PortValue],
    ) -> Result<()> {
        let mut block_sq = 0.0f64;
        let mut block_peak = 0.0f64;
        let mut n_samples = 0usize;

        if let Some(PortValue::Audio(audio)) = inputs.first().and_then(Option::as_ref) {
            n_samples = audio.frames.len();
            for &[l, r] in &audio.frames {
                let mono = 0.5 * (l + r);
                self.ring[self.cursor] = mono;
                self.cursor = (self.cursor + 1) % self.fft_size;
                self.filled = (self.filled + 1).min(self.fft_size);
                block_sq += f64::from(mono) * f64::from(mono);
                block_peak = block_peak.max(f64::from(l.abs())).max(f64::from(r.abs()));
            }
        }

        let rms = if n_samples > 0 {
            (block_sq / n_samples as f64).sqrt()
        } else {
            0.0
        };

        for i in 0..self.fft_size {
            let idx = (self.cursor + i) % self.fft_size;
            self.fft_buf[i] = Complex64::new(f64::from(self.ring[idx]) * self.hann[i], 0.0);
        }
        self.fft
            .process_with_scratch(&mut self.fft_buf, &mut self.fft_scratch);

        let bin_hz = f64::from(self.sample_rate) / self.fft_size as f64;
        let half = self.fft_size / 2;
        let mut total_pow = 0.0f64;
        let mut weighted_hz = 0.0f64;
        let mut sub_p = 0.0f64;
        let mut low_mid_p = 0.0f64;
        let mut mid_p = 0.0f64;
        let mut high_p = 0.0f64;
        let mut flux = 0.0f64;
        let mut best_pow = 0.0f64;
        let mut peak_hz = 0.0f64;

        for k in 1..=half {
            let mag = self.fft_buf[k].norm();
            let pow = mag * mag;
            let freq = k as f64 * bin_hz;
            total_pow += pow;
            weighted_hz += pow * freq;
            if freq < 120.0 {
                sub_p += pow;
            } else if freq < 500.0 {
                low_mid_p += pow;
            } else if freq < 2500.0 {
                mid_p += pow;
            } else {
                high_p += pow;
            }
            if pow > best_pow {
                best_pow = pow;
                peak_hz = freq;
            }
            let diff = mag - self.prev_mag[k];
            if diff > 0.0 {
                flux += diff;
            }
            self.prev_mag[k] = mag;
        }

        let (centroid_hz, sub_share, low_mid_share, mid_share, high_share) = if total_pow > 1e-18 {
            (
                weighted_hz / total_pow,
                sub_p / total_pow,
                low_mid_p / total_pow,
                mid_p / total_pow,
                high_p / total_pow,
            )
        } else {
            (0.0, 0.0, 0.0, 0.0, 0.0)
        };
        let norm_flux = (flux / (self.fft_size as f64)).min(10.0);
        let energy_norm = (rms * 3.5).clamp(0.0, 1.0);

        let obs = SpectralObservation {
            rms,
            peak: block_peak,
            centroid_hz,
            flux: norm_flux,
            peak_hz,
            energy_norm,
            sub_share,
            low_mid_share,
            mid_share,
            high_share,
        };
        require(
            obs.is_finite(),
            "SpectralObserver produced non-finite observation",
        )?;

        outputs[0] = PortValue::SpectralObs(obs);
        outputs[1] = PortValue::Control(centroid_hz);
        outputs[2] = PortValue::Control(energy_norm);
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        json!({
            "ring_bits": self.ring.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            "cursor": self.cursor,
            "filled": self.filled,
            "prev_mag_bits": self.prev_mag.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        })
    }

    fn restore_state(&mut self, state: &Value) -> Result<()> {
        let ring = f32_vec_bits_field(state, "ring_bits")?;
        let prev_mag = f64_vec_bits_field(state, "prev_mag_bits")?;
        require(
            ring.len() == self.fft_size && prev_mag.len() == self.fft_size / 2 + 1,
            "SpectralObserver snapshot size mismatch",
        )?;
        self.ring = ring;
        self.cursor = usize_field(state, "cursor")? % self.fft_size;
        self.filled = usize_field(state, "filled")?.min(self.fft_size);
        self.prev_mag = prev_mag;
        Ok(())
    }
}

// ----------------------------------------------------------------------------
// 5. CausalDelayNode — explicit N-block causal delay breaking feedback cycles
// ----------------------------------------------------------------------------

struct CausalDelayRuntime {
    domain: PortDomain,
    delay_blocks: usize,
    gain: f64,
    block_frames: usize,
    initial_scalar: f64,
    queue: VecDeque<PortValue>,
}

impl CausalDelayRuntime {
    fn new(
        domain: PortDomain,
        delay_blocks: usize,
        gain: f64,
        block_frames: usize,
        initial_scalar: f64,
    ) -> Self {
        let mut queue = VecDeque::with_capacity(delay_blocks);
        for _ in 0..delay_blocks {
            queue.push_back(PortValue::default_for(domain, block_frames, initial_scalar));
        }
        Self {
            domain,
            delay_blocks,
            gain,
            block_frames,
            initial_scalar,
            queue,
        }
    }
}

impl RuntimeNodeImpl for CausalDelayRuntime {
    fn execute(
        &mut self,
        _node_id: &str,
        _time: TimeContext,
        _block_frames: usize,
        _inputs: &[Option<PortValue>],
        outputs: &mut [PortValue],
    ) -> Result<()> {
        let front = self.queue.front().cloned().unwrap_or_else(|| {
            PortValue::default_for(self.domain, self.block_frames, self.initial_scalar)
        });
        outputs[0] = front.scaled(self.gain);
        Ok(())
    }

    fn commit_delay(&mut self, inputs: &[Option<PortValue>]) -> Result<()> {
        let incoming = inputs
            .first()
            .and_then(Option::as_ref)
            .cloned()
            .unwrap_or_else(|| {
                PortValue::default_for(self.domain, self.block_frames, self.initial_scalar)
            });
        require(
            incoming.is_finite(),
            "CausalDelay received non-finite input",
        )?;
        if self.queue.len() >= self.delay_blocks {
            self.queue.pop_front();
        }
        self.queue.push_back(incoming);
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        let items: Vec<Value> = self.queue.iter().map(PortValue::to_exact_json).collect();
        json!({ "queue": items })
    }

    fn restore_state(&mut self, state: &Value) -> Result<()> {
        let arr = state
            .get("queue")
            .and_then(Value::as_array)
            .ok_or("missing CausalDelay queue snapshot")?;
        require(
            arr.len() == self.delay_blocks,
            format!(
                "CausalDelay queue length mismatch: expected {}, got {}",
                self.delay_blocks,
                arr.len()
            ),
        )?;
        let mut q = VecDeque::with_capacity(self.delay_blocks);
        for item in arr {
            let val = PortValue::from_exact_json(item)?;
            require(
                val.domain() == self.domain,
                "CausalDelay snapshot domain mismatch",
            )?;
            q.push_back(val);
        }
        self.queue = q;
        Ok(())
    }
}

// ----------------------------------------------------------------------------
// 6. MemorySlotNode — persists bounded musical state across renders/hot-swaps
// ----------------------------------------------------------------------------

struct MemorySlotRuntime {
    capacity: usize,
    decay: f64,
    updates: u64,
    energy_ema: f64,
    centroid_ema_hz: f64,
    math_ema: f64,
    recent_energies: VecDeque<f64>,
}

impl MemorySlotRuntime {
    fn new(capacity: usize, decay: f64) -> Self {
        Self {
            capacity,
            decay,
            updates: 0,
            energy_ema: 0.0,
            centroid_ema_hz: 0.0,
            math_ema: 0.0,
            recent_energies: VecDeque::with_capacity(capacity),
        }
    }
}

impl RuntimeNodeImpl for MemorySlotRuntime {
    fn execute(
        &mut self,
        _node_id: &str,
        _time: TimeContext,
        _block_frames: usize,
        inputs: &[Option<PortValue>],
        outputs: &mut [PortValue],
    ) -> Result<()> {
        let alpha = 1.0 - self.decay;
        let mut observed_energy: Option<f64> = None;

        if let Some(PortValue::SpectralObs(obs)) = inputs.first().and_then(Option::as_ref) {
            self.energy_ema = self.decay * self.energy_ema + alpha * obs.energy_norm;
            self.centroid_ema_hz = self.decay * self.centroid_ema_hz + alpha * obs.centroid_hz;
            observed_energy = Some(obs.energy_norm);
        }
        if let Some(PortValue::MathState(m)) = inputs.get(1).and_then(Option::as_ref) {
            self.math_ema = self.decay * self.math_ema + alpha * m.primary;
        }
        if let Some(PortValue::Control(c)) = inputs.get(2).and_then(Option::as_ref) {
            if observed_energy.is_none() {
                self.energy_ema = self.decay * self.energy_ema + alpha * c.clamp(0.0, 1.0);
                observed_energy = Some(*c);
            }
        }

        self.updates += 1;
        if let Some(e) = observed_energy {
            if self.recent_energies.len() >= self.capacity {
                self.recent_energies.pop_front();
            }
            self.recent_energies.push_back(e);
        }

        let payload = MemoryPayload {
            updates: self.updates,
            energy_ema: self.energy_ema,
            centroid_ema_hz: self.centroid_ema_hz,
            math_ema: self.math_ema,
            recent_energies: self.recent_energies.iter().copied().collect(),
        };
        require(payload.is_finite(), "MemorySlot state became non-finite")?;

        outputs[0] = PortValue::MemorySlot(payload);
        outputs[1] = PortValue::Control(self.energy_ema.clamp(0.0, 1.0));
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        json!({
            "updates": self.updates,
            "energy_ema_bits": self.energy_ema.to_bits(),
            "centroid_ema_hz_bits": self.centroid_ema_hz.to_bits(),
            "math_ema_bits": self.math_ema.to_bits(),
            "recent_bits": self.recent_energies.iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
        })
    }

    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.updates = u64_field(state, "updates")?;
        self.energy_ema = f64_bits_field(state, "energy_ema_bits")?;
        self.centroid_ema_hz = f64_bits_field(state, "centroid_ema_hz_bits")?;
        self.math_ema = f64_bits_field(state, "math_ema_bits")?;
        let recent = f64_vec_bits_field(state, "recent_bits")?;
        require(
            recent.len() <= self.capacity,
            "MemorySlot snapshot exceeds capacity",
        )?;
        self.recent_energies = recent.into_iter().collect();
        Ok(())
    }
}

// ----------------------------------------------------------------------------
// 7. UnitConvert, RateConvert, AgentIntent Nodes
// ----------------------------------------------------------------------------

struct UnitConvertRuntime {
    from_unit: SignalUnit,
    to_unit: SignalUnit,
    ref_hz: f64,
    min_val: f64,
    max_val: f64,
}

impl RuntimeNodeImpl for UnitConvertRuntime {
    fn execute(
        &mut self,
        _node_id: &str,
        _time: TimeContext,
        _block_frames: usize,
        inputs: &[Option<PortValue>],
        outputs: &mut [PortValue],
    ) -> Result<()> {
        let v = match inputs.first().and_then(Option::as_ref) {
            Some(PortValue::Control(x)) => *x,
            _ => 0.0,
        };
        let converted = convert_unit_value(
            v,
            self.from_unit,
            self.to_unit,
            self.ref_hz,
            self.min_val,
            self.max_val,
        );
        require(
            converted.is_finite(),
            "UnitConvert produced non-finite value",
        )?;
        outputs[0] = PortValue::Control(converted);
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        Value::Null
    }

    fn restore_state(&mut self, _state: &Value) -> Result<()> {
        Ok(())
    }
}

struct RateConvertRuntime {
    domain: PortDomain,
    from_rate: ExecRate,
    to_rate: ExecRate,
    block_frames: usize,
    held: PortValue,
    last_latched_index: Option<u64>,
}

impl RuntimeNodeImpl for RateConvertRuntime {
    fn execute(
        &mut self,
        _node_id: &str,
        time: TimeContext,
        _block_frames: usize,
        inputs: &[Option<PortValue>],
        outputs: &mut [PortValue],
    ) -> Result<()> {
        if let Some(val) = inputs.first().and_then(Option::as_ref) {
            let has_payload = match val {
                PortValue::BeatEvent(ev) => !ev.is_empty(),
                PortValue::NoteEvent(ev) => !ev.is_empty(),
                _ => true,
            };
            let downsampling = self.to_rate.rate_tier() > self.from_rate.rate_tier();
            let boundary_index = if downsampling {
                match self.to_rate {
                    ExecRate::Beat => Some(time.beat),
                    ExecRate::Bar => Some(time.bar),
                    ExecRate::PerformanceBoundary => Some(0),
                    _ => None,
                }
            } else {
                None
            };
            let should_update = match boundary_index {
                Some(idx) => has_payload && self.last_latched_index != Some(idx),
                None => has_payload,
            };
            if should_update {
                self.held = val.clone();
                if let Some(idx) = boundary_index {
                    self.last_latched_index = Some(idx);
                }
            }
        }
        outputs[0] = self.held.clone();
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        json!({
            "held": self.held.to_exact_json(),
            "last_latched_index": self.last_latched_index,
        })
    }

    fn restore_state(&mut self, state: &Value) -> Result<()> {
        let (held_val, latched) = if let Some(obj) = state.as_object() {
            if obj.contains_key("held") && obj.contains_key("last_latched_index") {
                let held_json = obj
                    .get("held")
                    .ok_or("RateConvert snapshot missing 'held'")?;
                let latched =
                    match obj.get("last_latched_index") {
                        Some(Value::Null) | None => None,
                        Some(v) => Some(v.as_u64().ok_or(
                            "RateConvert snapshot 'last_latched_index' must be u64 or null",
                        )?),
                    };
                (held_json, latched)
            } else {
                (state, None)
            }
        } else {
            (state, None)
        };
        let val = PortValue::from_exact_json(held_val)?;
        require(
            val.domain() == self.domain,
            "RateConvert snapshot domain mismatch",
        )?;
        let _ = self.block_frames;
        self.held = val;
        self.last_latched_index = latched;
        Ok(())
    }
}

struct AgentIntentRuntime {
    intent: AgentIntentPayload,
}

impl RuntimeNodeImpl for AgentIntentRuntime {
    fn execute(
        &mut self,
        _node_id: &str,
        _time: TimeContext,
        _block_frames: usize,
        _inputs: &[Option<PortValue>],
        outputs: &mut [PortValue],
    ) -> Result<()> {
        outputs[0] = PortValue::AgentIntent(self.intent.clone());
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        PortValue::AgentIntent(self.intent.clone()).to_exact_json()
    }

    fn restore_state(&mut self, state: &Value) -> Result<()> {
        match PortValue::from_exact_json(state)? {
            PortValue::AgentIntent(intent) => {
                require(intent.is_finite(), "non-finite AgentIntent snapshot")?;
                self.intent = intent;
                Ok(())
            }
            _ => Err("expected agent_intent snapshot payload".into()),
        }
    }
}

fn build_runtime_node(
    _id: &str,
    config: &UnifiedNodeConfig,
    sample_rate: u32,
    graph_block_frames: u32,
    seed: u64,
) -> Result<Box<dyn RuntimeNodeImpl>> {
    match config {
        UnifiedNodeConfig::ScoreSource {
            score,
            track_filter,
            ..
        } => Ok(Box::new(ScoreSourceRuntime::new(
            score,
            track_filter.as_deref(),
            sample_rate,
        )?)),
        UnifiedNodeConfig::MathKernel { backend, .. } => Ok(Box::new(MathKernelRuntime::new(
            backend,
            sample_rate,
            seed,
        )?)),
        UnifiedNodeConfig::DspVoice {
            instrument,
            max_voices,
            gain,
            tone_mod_depth,
            motion_mod_depth,
            ..
        } => Ok(Box::new(DspVoiceRuntime::new(
            *instrument,
            sample_rate,
            seed,
            *max_voices,
            *gain,
            *tone_mod_depth,
            *motion_mod_depth,
        )?)),
        UnifiedNodeConfig::SpectralObserver { fft_size, .. } => Ok(Box::new(
            SpectralObserverRuntime::new(sample_rate, *fft_size),
        )),
        UnifiedNodeConfig::CausalDelay {
            domain,
            delay_blocks,
            gain,
            initial_scalar,
            ..
        } => Ok(Box::new(CausalDelayRuntime::new(
            *domain,
            *delay_blocks,
            *gain,
            graph_block_frames as usize,
            *initial_scalar,
        ))),
        UnifiedNodeConfig::MemorySlot {
            capacity, decay, ..
        } => Ok(Box::new(MemorySlotRuntime::new(*capacity, *decay))),
        UnifiedNodeConfig::UnitConvert {
            from_unit,
            to_unit,
            ref_hz,
            min_val,
            max_val,
            ..
        } => Ok(Box::new(UnitConvertRuntime {
            from_unit: *from_unit,
            to_unit: *to_unit,
            ref_hz: *ref_hz,
            min_val: *min_val,
            max_val: *max_val,
        })),
        UnifiedNodeConfig::RateConvert {
            domain,
            from_rate,
            to_rate,
            ..
        } => Ok(Box::new(RateConvertRuntime {
            domain: *domain,
            from_rate: *from_rate,
            to_rate: *to_rate,
            block_frames: graph_block_frames as usize,
            held: PortValue::default_for(*domain, graph_block_frames as usize, 0.0),
            last_latched_index: None,
        })),
        UnifiedNodeConfig::AgentIntent { initial_intent, .. } => Ok(Box::new(AgentIntentRuntime {
            intent: initial_intent.clone(),
        })),
    }
}

// ============================================================================
// Compiled Multirate Execution Engine, Checkpoint/Restore, and Hot-Swap
// ============================================================================

pub struct CompiledUnifiedGraph {
    spec: UnifiedGraphSpec,
    sample_rate: u32,
    seed: u64,
    time: TimeContext,
    blocks_executed: u64,
    summary: ValidationSummary,
    id_to_idx: HashMap<String, usize>,
    stage_indices: Vec<Vec<usize>>,
    delay_commit_order: Vec<usize>,
    input_wires: Vec<Vec<Vec<CompiledWire>>>,
    output_node_idx: usize,
    output_port_idx: usize,
    nodes: Vec<CompiledNode>,
    outputs: Vec<Vec<PortValue>>,
}

fn gather_node_inputs(
    desc: &NodeDescriptor,
    wires_per_port: &[Vec<CompiledWire>],
    all_outputs: &[Vec<PortValue>],
    block_frames: usize,
) -> Result<Vec<Option<PortValue>>> {
    let mut gathered = Vec::with_capacity(desc.inputs.len());
    for (p_idx, port) in desc.inputs.iter().enumerate() {
        let wires = &wires_per_port[p_idx];
        if wires.is_empty() {
            gathered.push(None);
            continue;
        }
        let reduced = match port.domain {
            PortDomain::Audio => {
                let mut acc = vec![[0.0f32; 2]; block_frames];
                for w in wires {
                    if let PortValue::Audio(src) = &all_outputs[w.src_node][w.src_port] {
                        let g = w.gain as f32;
                        for (dst, &[l, r]) in acc.iter_mut().zip(src.frames.iter()) {
                            dst[0] += l * g;
                            dst[1] += r * g;
                        }
                    }
                }
                let out = AudioBlockData { frames: acc };
                require(out.is_finite(), "gathered Audio input became non-finite")?;
                PortValue::Audio(out)
            }
            PortDomain::Control => {
                let mut acc = 0.0f64;
                for w in wires {
                    if let PortValue::Control(v) = all_outputs[w.src_node][w.src_port] {
                        acc += v * w.gain;
                    }
                }
                require(acc.is_finite(), "gathered Control input became non-finite")?;
                PortValue::Control(acc)
            }
            PortDomain::NoteEvent => {
                let mut merged = Vec::new();
                for w in wires {
                    if let PortValue::NoteEvent(ev) = &all_outputs[w.src_node][w.src_port] {
                        merged.extend(ev.iter().cloned());
                    }
                }
                sort_note_events(&mut merged);
                PortValue::NoteEvent(merged)
            }
            PortDomain::BeatEvent => {
                let mut merged = Vec::new();
                for w in wires {
                    if let PortValue::BeatEvent(ev) = &all_outputs[w.src_node][w.src_port] {
                        merged.extend(ev.iter().cloned());
                    }
                }
                sort_beat_events(&mut merged);
                PortValue::BeatEvent(merged)
            }
            PortDomain::SpectralObs
            | PortDomain::MathState
            | PortDomain::MemorySlot
            | PortDomain::AgentIntent => {
                let w = wires.last().expect("non-empty wires");
                all_outputs[w.src_node][w.src_port].scaled(w.gain)
            }
        };
        gathered.push(Some(reduced));
    }
    Ok(gathered)
}

impl CompiledUnifiedGraph {
    pub fn spec(&self) -> &UnifiedGraphSpec {
        &self.spec
    }

    pub fn summary(&self) -> &ValidationSummary {
        &self.summary
    }

    pub fn stages(&self) -> &[ExecutionStage] {
        &self.summary.stages
    }

    pub fn time(&self) -> TimeContext {
        self.time
    }

    pub fn blocks_executed(&self) -> u64 {
        self.blocks_executed
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn graph_digest(&self) -> &str {
        &self.summary.graph_digest
    }

    pub fn node_output(&self, node_id: &str, port_name: &str) -> Option<&PortValue> {
        let &idx = self.id_to_idx.get(node_id)?;
        let p_idx = self.nodes[idx].desc.output_index(port_name)?;
        self.outputs[idx].get(p_idx)
    }

    pub fn node_state_snapshot(&self, node_id: &str) -> Option<NodeStateSnapshot> {
        let &idx = self.id_to_idx.get(node_id)?;
        let node = &self.nodes[idx];
        Some(NodeStateSnapshot {
            kind_tag: node.kind_tag.clone(),
            ownership: node.desc.state_ownership,
            state: node.runtime.snapshot_state(),
        })
    }

    pub fn query_nodes_by_capability(&self, cap: NodeCapability) -> Vec<NodeQueryMatch> {
        query_nodes_by_capability(&self.spec, cap)
    }

    pub fn trace_causal_paths(&self, from_node: &str, to_node: &str) -> Result<Vec<CausalPath>> {
        trace_causal_paths(&self.spec, from_node, to_node)
    }

    /// Execute one multirate audio/control block in dependency-layered stage order,
    /// followed by canonical causal delay commit.
    pub fn step_block(&mut self) -> Result<(Vec<Stereo>, BlockTelemetry)> {
        let block_frames = self.spec.block_frames as usize;
        let current_time = self.time;

        let mut notes_emitted = 0usize;
        let mut beats_emitted = 0usize;
        let mut last_spectral = None;
        let mut last_math = None;
        let mut last_memory = None;

        // Phase 1: Execute dependency-layered DAG stages.
        // Every node within a stage is mutually data-independent and reads only outputs
        // produced in strictly earlier stages (or delay-ring history).
        for stage in &self.stage_indices {
            let mut stage_results: Vec<(usize, Vec<PortValue>)> = Vec::with_capacity(stage.len());
            for &idx in stage {
                let gathered = gather_node_inputs(
                    &self.nodes[idx].desc,
                    &self.input_wires[idx],
                    &self.outputs,
                    block_frames,
                )?;
                let mut node_out: Vec<PortValue> = self.nodes[idx]
                    .desc
                    .outputs
                    .iter()
                    .map(|p| PortValue::default_for(p.domain, block_frames, 0.0))
                    .collect();
                let node = &mut self.nodes[idx];
                node.runtime.execute(
                    &node.id,
                    current_time,
                    block_frames,
                    &gathered,
                    &mut node_out,
                )?;
                for (p_idx, val) in node_out.iter().enumerate() {
                    require(
                        val.is_finite(),
                        format!(
                            "node '{}.{}' produced a non-finite value",
                            self.nodes[idx].id, self.nodes[idx].desc.outputs[p_idx].name
                        ),
                    )?;
                }
                stage_results.push((idx, node_out));
            }
            for (idx, node_out) in stage_results {
                for val in &node_out {
                    match val {
                        PortValue::NoteEvent(ev) => notes_emitted += ev.len(),
                        PortValue::BeatEvent(ev) => beats_emitted += ev.len(),
                        PortValue::SpectralObs(s) => last_spectral = Some(s.clone()),
                        PortValue::MathState(m) => last_math = Some(m.clone()),
                        PortValue::MemorySlot(m) => last_memory = Some(m.clone()),
                        _ => {}
                    }
                }
                self.outputs[idx] = node_out;
            }
        }

        // Phase 2: Commit causal delay inputs in canonical node_id order.
        for &idx in &self.delay_commit_order {
            let gathered = gather_node_inputs(
                &self.nodes[idx].desc,
                &self.input_wires[idx],
                &self.outputs,
                block_frames,
            )?;
            self.nodes[idx].runtime.commit_delay(&gathered)?;
        }

        let audio = match &self.outputs[self.output_node_idx][self.output_port_idx] {
            PortValue::Audio(a) => a.clone(),
            _ => return Err("compiled audio output port did not produce Audio payload".into()),
        };
        let peak = audio.peak();
        let (rms_left, rms_right) = audio.rms_lr();

        let block_index = self.blocks_executed;
        self.blocks_executed += 1;
        self.time.advance_frames(block_frames as u64);

        Ok((
            audio.frames,
            BlockTelemetry {
                block_index,
                time: current_time,
                peak,
                rms_left,
                rms_right,
                notes_emitted,
                beats_emitted,
                spectral_obs: last_spectral,
                math_state: last_math,
                memory_state: last_memory,
            },
        ))
    }

    pub fn render_blocks(&mut self, num_blocks: usize) -> Result<(Vec<Stereo>, RenderTelemetry)> {
        let block_frames = self.spec.block_frames as usize;
        let mut all_audio = Vec::with_capacity(num_blocks * block_frames);
        let mut peak = 0.0f32;
        let mut sq_l = 0.0f64;
        let mut sq_r = 0.0f64;
        let mut finite = true;
        let mut notes_emitted = 0usize;
        let mut beats_emitted = 0usize;
        let mut last_spectral = None;
        let mut last_math = None;
        let mut last_memory = None;

        for _ in 0..num_blocks {
            let (frames, tel) = self.step_block()?;
            for &[l, r] in &frames {
                if !l.is_finite() || !r.is_finite() {
                    finite = false;
                }
                peak = peak.max(l.abs()).max(r.abs());
                sq_l += f64::from(l) * f64::from(l);
                sq_r += f64::from(r) * f64::from(r);
            }
            all_audio.extend_from_slice(&frames);
            notes_emitted += tel.notes_emitted;
            beats_emitted += tel.beats_emitted;
            if tel.spectral_obs.is_some() {
                last_spectral = tel.spectral_obs;
            }
            if tel.math_state.is_some() {
                last_math = tel.math_state;
            }
            if tel.memory_state.is_some() {
                last_memory = tel.memory_state;
            }
        }

        let total_frames = all_audio.len() as u64;
        let denom = (total_frames as f64).max(1.0);
        Ok((
            all_audio,
            RenderTelemetry {
                blocks_rendered: num_blocks as u64,
                frames_rendered: total_frames,
                peak,
                rms_left: (sq_l / denom).sqrt() as f32,
                rms_right: (sq_r / denom).sqrt() as f32,
                finite,
                notes_emitted,
                beats_emitted,
                last_spectral,
                last_math,
                last_memory,
                final_time: self.time,
            },
        ))
    }

    pub fn checkpoint(&self) -> Result<GraphCheckpoint> {
        let mut node_states = BTreeMap::new();
        for node in &self.nodes {
            node_states.insert(
                node.id.clone(),
                NodeStateSnapshot {
                    kind_tag: node.kind_tag.clone(),
                    ownership: node.desc.state_ownership,
                    state: node.runtime.snapshot_state(),
                },
            );
        }
        let state_bytes = serde_json::to_vec(&node_states)?;
        let state_digest = fnv1a_hex(&state_bytes);
        Ok(GraphCheckpoint {
            schema: UNIFIED_GRAPH_SCHEMA,
            graph_digest: self.summary.graph_digest.clone(),
            sample_rate: self.sample_rate,
            seed: self.seed,
            time: self.time,
            blocks_executed: self.blocks_executed,
            state_digest,
            node_states,
        })
    }

    pub fn restore(&mut self, ckpt: &GraphCheckpoint) -> Result<()> {
        require(
            ckpt.schema == UNIFIED_GRAPH_SCHEMA,
            format!(
                "unsupported unified checkpoint schema {}, expected {}",
                ckpt.schema, UNIFIED_GRAPH_SCHEMA
            ),
        )?;
        require(
            ckpt.graph_digest == self.summary.graph_digest,
            format!(
                "checkpoint graph_digest mismatch: expected {}, got {}",
                self.summary.graph_digest, ckpt.graph_digest
            ),
        )?;
        require(
            ckpt.sample_rate == self.sample_rate,
            format!(
                "checkpoint sample_rate mismatch: expected {}, got {}",
                self.sample_rate, ckpt.sample_rate
            ),
        )?;
        TimeContext::new(ckpt.time.sample_rate, ckpt.time.bpm, ckpt.time.meter)?;
        require(
            ckpt.time.sample_rate == self.sample_rate
                && ckpt.time.sample_frame
                    == ckpt
                        .blocks_executed
                        .saturating_mul(u64::from(self.spec.block_frames)),
            "checkpoint TimeContext does not match sample_rate or blocks_executed",
        )?;
        let actual_digest = fnv1a_hex(&serde_json::to_vec(&ckpt.node_states)?);
        require(
            actual_digest == ckpt.state_digest,
            format!(
                "checkpoint state_digest mismatch: expected {}, computed {}",
                ckpt.state_digest, actual_digest
            ),
        )?;
        require(
            ckpt.node_states.len() == self.nodes.len(),
            "checkpoint node count mismatch",
        )?;

        // Build a fresh instance atomically so any error leaves `self` untouched.
        let mut fresh = self
            .spec
            .compile(self.sample_rate, ckpt.seed)
            .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { Box::new(e) })?;
        for node in &mut fresh.nodes {
            let snap = ckpt
                .node_states
                .get(&node.id)
                .ok_or_else(|| format!("checkpoint missing node '{}'", node.id))?;
            require(
                snap.kind_tag == node.kind_tag,
                format!(
                    "checkpoint kind mismatch for '{}': expected '{}', got '{}'",
                    node.id, node.kind_tag, snap.kind_tag
                ),
            )?;
            node.runtime.restore_state(&snap.state)?;
        }
        fresh.time = ckpt.time;
        fresh.blocks_executed = ckpt.blocks_executed;
        *self = fresh;
        Ok(())
    }

    /// Incrementally hot-swap a single node by ID, preserving exact runtime state of all
    /// untouched nodes and atomically rolling back on any validation/compatibility error.
    pub fn hot_swap_node(
        &mut self,
        node_id: &str,
        replacement: UnifiedNodeSpec,
    ) -> std::result::Result<HotSwapReport, GraphCompileError> {
        if replacement.id != node_id {
            return Err(GraphCompileError {
                diagnostics: vec![GraphDiagnostic::error(
                    DiagnosticCode::HotSwapIncompatible,
                    format!(
                        "replacement node id '{}' does not match target node_id '{}'",
                        replacement.id, node_id
                    ),
                )
                .with_node(node_id)],
            });
        }
        let target_idx = match self.spec.nodes.iter().position(|n| n.id == node_id) {
            Some(i) => i,
            None => {
                return Err(GraphCompileError {
                    diagnostics: vec![GraphDiagnostic::error(
                        DiagnosticCode::HotSwapIncompatible,
                        format!("cannot hot-swap unknown node '{}'", node_id),
                    )
                    .with_node(node_id)],
                });
            }
        };

        let old_digest = self.summary.graph_digest.clone();
        let mut next_spec = self.spec.clone();
        next_spec.nodes[target_idx] = replacement;

        // Validate and compile the replacement graph first (no mutation of `self` on failure).
        let mut next_compiled = next_spec.compile(self.sample_rate, self.seed)?;

        // Transfer exact runtime state for every untouched node.
        let mut preserved_nodes = Vec::new();
        let mut reinitialized_nodes = Vec::new();

        for next_node in &mut next_compiled.nodes {
            if next_node.id == node_id {
                reinitialized_nodes.push(next_node.id.clone());
                continue;
            }
            if let Some(&old_idx) = self.id_to_idx.get(&next_node.id) {
                let old_node = &self.nodes[old_idx];
                if old_node.kind_tag == next_node.kind_tag {
                    let snap = old_node.runtime.snapshot_state();
                    if next_node.runtime.restore_state(&snap).is_ok() {
                        preserved_nodes.push(next_node.id.clone());
                        continue;
                    }
                }
            }
            reinitialized_nodes.push(next_node.id.clone());
        }

        preserved_nodes.sort();
        reinitialized_nodes.sort();

        next_compiled.time = self.time;
        next_compiled.blocks_executed = self.blocks_executed;
        let new_digest = next_compiled.summary.graph_digest.clone();
        let stages = next_compiled.summary.stages.clone();

        *self = next_compiled;
        Ok(HotSwapReport {
            swapped_node: node_id.to_string(),
            old_digest,
            new_digest,
            preserved_nodes,
            reinitialized_nodes,
            stages,
        })
    }
}

pub fn hot_swap_node(
    compiled: &mut CompiledUnifiedGraph,
    node_id: &str,
    replacement: UnifiedNodeSpec,
) -> std::result::Result<HotSwapReport, GraphCompileError> {
    compiled.hot_swap_node(node_id, replacement)
}

// ============================================================================
// Semantic Queries & Deterministic Graph Mutation
// ============================================================================

pub fn query_nodes_by_capability(
    spec: &UnifiedGraphSpec,
    cap: NodeCapability,
) -> Vec<NodeQueryMatch> {
    let mut matches: Vec<NodeQueryMatch> = spec
        .nodes
        .iter()
        .filter_map(|n| {
            let desc = n.descriptor();
            desc.has_capability(cap).then_some(NodeQueryMatch {
                node_id: n.id.clone(),
                kind: desc.kind,
                state_ownership: desc.state_ownership,
                capabilities: desc.capabilities,
            })
        })
        .collect();
    matches.sort_by(|a, b| a.node_id.cmp(&b.node_id));
    matches
}

pub fn trace_causal_paths(
    spec: &UnifiedGraphSpec,
    from_node: &str,
    to_node: &str,
) -> Result<Vec<CausalPath>> {
    let mut id_to_idx = HashMap::new();
    let mut descs = Vec::with_capacity(spec.nodes.len());
    for (idx, n) in spec.nodes.iter().enumerate() {
        id_to_idx.insert(n.id.as_str(), idx);
        descs.push(n.descriptor());
    }
    let start_idx = *id_to_idx
        .get(from_node)
        .ok_or_else(|| format!("unknown start node '{from_node}'"))?;
    let goal_idx = *id_to_idx
        .get(to_node)
        .ok_or_else(|| format!("unknown target node '{to_node}'"))?;

    let mut adj: Vec<Vec<(usize, CausalHop, usize)>> = vec![Vec::new(); spec.nodes.len()];
    for edge in &spec.edges {
        let (&s, &d) = match (
            id_to_idx.get(edge.from_node.as_str()),
            id_to_idx.get(edge.to_node.as_str()),
        ) {
            (Some(s), Some(d)) => (s, d),
            _ => continue,
        };
        let sp = match descs[s].output_index(&edge.from_port) {
            Some(p) => p,
            None => continue,
        };
        let pdesc = &descs[s].outputs[sp];
        let delay_blocks = match &spec.nodes[d].config {
            UnifiedNodeConfig::CausalDelay { delay_blocks, .. } => *delay_blocks,
            _ => 0,
        };
        adj[s].push((
            d,
            CausalHop {
                from_node: edge.from_node.clone(),
                from_port: edge.from_port.clone(),
                to_node: edge.to_node.clone(),
                to_port: edge.to_port.clone(),
                domain: pdesc.domain,
                unit: pdesc.unit,
                rate: pdesc.rate,
                crosses_causal_delay: descs[d].is_causal_delay,
            },
            delay_blocks,
        ));
    }
    for list in &mut adj {
        list.sort_by(|a, b| {
            a.1.to_node
                .cmp(&b.1.to_node)
                .then_with(|| a.1.from_port.cmp(&b.1.from_port))
                .then_with(|| a.1.to_port.cmp(&b.1.to_port))
        });
    }

    let mut results = Vec::new();
    let mut visited = vec![false; spec.nodes.len()];
    let mut path_hops: Vec<CausalHop> = Vec::new();

    #[allow(clippy::too_many_arguments)]
    fn dfs(
        curr: usize,
        start: usize,
        goal: usize,
        adj: &[Vec<(usize, CausalHop, usize)>],
        visited: &mut [bool],
        path_hops: &mut Vec<CausalHop>,
        total_delay: usize,
        results: &mut Vec<CausalPath>,
    ) {
        if results.len() >= 64 {
            return;
        }
        for (next, hop, d_blocks) in &adj[curr] {
            let next_delay = total_delay + *d_blocks;
            path_hops.push(hop.clone());
            if *next == goal {
                results.push(CausalPath {
                    hops: path_hops.clone(),
                    total_delay_blocks: next_delay,
                    is_feedback_loop: start == goal || next_delay > 0,
                });
            } else if !visited[*next] {
                visited[*next] = true;
                dfs(
                    *next, start, goal, adj, visited, path_hops, next_delay, results,
                );
                visited[*next] = false;
            }
            path_hops.pop();
        }
    }

    if start_idx != goal_idx {
        visited[start_idx] = true;
    }
    dfs(
        start_idx,
        start_idx,
        goal_idx,
        &adj,
        &mut visited,
        &mut path_hops,
        0,
        &mut results,
    );

    Ok(results)
}

/// Apply a deterministic, schema- and validity-preserving structural/parameter mutation.
pub fn mutate_graph_deterministic(
    spec: &UnifiedGraphSpec,
    seed: u64,
    step: u64,
) -> Result<GraphMutationResult> {
    let before_digest = spec.digest()?;
    let mut mutated = spec.clone();
    let mut rng = Rng::new(derive(seed, &[0x4d55_5441_5445_01, step]));

    let mut mutable_indices: Vec<usize> = mutated
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| match &n.config {
            UnifiedNodeConfig::MathKernel { .. }
            | UnifiedNodeConfig::DspVoice { .. }
            | UnifiedNodeConfig::CausalDelay { .. }
            | UnifiedNodeConfig::MemorySlot { .. } => Some(i),
            _ => None,
        })
        .collect();
    require(
        !mutable_indices.is_empty(),
        "graph contains no mutable nodes",
    )?;
    mutable_indices.sort_by(|&a, &b| mutated.nodes[a].id.cmp(&mutated.nodes[b].id));

    let chosen = mutable_indices[rng.index(mutable_indices.len())];
    let node_id = mutated.nodes[chosen].id.clone();

    let summary = match &mut mutated.nodes[chosen].config {
        UnifiedNodeConfig::MathKernel { backend, .. } => match backend {
            MathKernelBackend::Kuramoto {
                base_coupling,
                feedback_coupling_gain,
                detune_span_cents,
                ..
            } => {
                let delta_c = (f64::from(rng.signed()) * 1.5).clamp(-1.5, 1.5);
                let delta_g = (f64::from(rng.signed()) * 3.0).clamp(-3.0, 3.0);
                *base_coupling = (*base_coupling + delta_c).clamp(0.2, 24.0);
                *feedback_coupling_gain = (*feedback_coupling_gain + delta_g).clamp(0.5, 32.0);
                *detune_span_cents =
                    (*detune_span_cents + f64::from(rng.signed()) * 12.0).clamp(5.0, 120.0);
                format!(
                    "mutated Kuramoto '{node_id}': coupling={:.3}, fb_gain={:.3}, detune_cents={:.2}",
                    *base_coupling, *feedback_coupling_gain, *detune_span_cents
                )
            }
            MathKernelBackend::Sabra {
                base_forcing,
                feedback_forcing_gain,
                ..
            } => {
                *base_forcing = (*base_forcing + f64::from(rng.signed()) * 0.25).clamp(0.05, 4.0);
                *feedback_forcing_gain =
                    (*feedback_forcing_gain + f64::from(rng.signed()) * 0.5).clamp(0.1, 6.0);
                format!(
                    "mutated Sabra '{node_id}': base_forcing={:.3}, fb_gain={:.3}",
                    *base_forcing, *feedback_forcing_gain
                )
            }
            MathKernelBackend::Equation {
                base_root_hz,
                feedback_hz_span,
                ..
            } => {
                *base_root_hz =
                    (*base_root_hz * (0.9 + 0.2 * f64::from(rng.unit()))).clamp(55.0, 880.0);
                *feedback_hz_span =
                    (*feedback_hz_span + f64::from(rng.signed()) * 20.0).clamp(5.0, 240.0);
                format!(
                    "mutated Equation '{node_id}': base_root_hz={:.2}, fb_span={:.2}",
                    *base_root_hz, *feedback_hz_span
                )
            }
        },
        UnifiedNodeConfig::DspVoice {
            instrument,
            tone_mod_depth,
            motion_mod_depth,
            ..
        } => {
            instrument.tone = (instrument.tone + rng.signed() * 0.15).clamp(0.05, 0.95);
            instrument.motion = (instrument.motion + rng.signed() * 0.15).clamp(0.05, 0.95);
            *tone_mod_depth = (*tone_mod_depth + rng.signed() * 0.15).clamp(0.1, 1.0);
            *motion_mod_depth = (*motion_mod_depth + rng.signed() * 0.15).clamp(0.1, 1.0);
            format!(
                "mutated DspVoice '{node_id}': tone={:.3}, motion={:.3}, tone_depth={:.3}",
                instrument.tone, instrument.motion, *tone_mod_depth
            )
        }
        UnifiedNodeConfig::CausalDelay {
            delay_blocks, gain, ..
        } => {
            let new_blocks = 1 + rng.index(4);
            let new_gain = (*gain + f64::from(rng.signed()) * 0.25).clamp(0.1, 1.5);
            *delay_blocks = new_blocks;
            *gain = new_gain;
            format!(
                "mutated CausalDelay '{node_id}': delay_blocks={new_blocks}, gain={new_gain:.3}"
            )
        }
        UnifiedNodeConfig::MemorySlot { decay, .. } => {
            *decay = (*decay + f64::from(rng.signed()) * 0.08).clamp(0.5, 0.98);
            format!("mutated MemorySlot '{node_id}': decay={:.4}", *decay)
        }
        _ => unreachable!(),
    };

    // Ensure mutated graph remains valid at nominal 48 kHz
    mutated
        .validate(48_000)
        .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { Box::new(e) })?;
    let after_digest = mutated.digest()?;

    Ok(GraphMutationResult {
        mutated_spec: mutated,
        mutation_summary: summary,
        before_digest,
        after_digest,
    })
}

// ============================================================================
// End-to-End Closed-Loop Multirate Vertical Slice Demo
// ============================================================================

/// Builds the reference closed-loop multirate vertical slice:
/// `ScoreSource` -> `MathKernel` (Kuramoto) -> `DspVoice` -> `SpectralObserver`
/// -> `CausalDelay` -> `MathKernel` + `MemorySlot`.
///
/// Pass `delay_gain = 0.0` for the exact matched open-loop counterfactual control.
pub fn build_vertical_slice_spec(seed: u64, delay_gain: f64) -> Result<UnifiedGraphSpec> {
    let score = PhraseSearch.compose(ComposeOptions {
        seed,
        bars: 2,
        genre: music::blend("progressive", None)?,
        creativity: 0.65,
        root: Some(53),
    })?;
    let bpm = 60_000_000.0 / f64::from(score.tempo_us);
    let meter = score.meter;
    let block_frames = DEFAULT_BLOCK_FRAMES;

    let mut inst = Instrument::preset(Kind::Additive);
    inst.attack_s = 0.025;
    inst.release_s = 0.55;
    inst.validate()?;

    let spec = UnifiedGraphSpec {
        schema: UNIFIED_GRAPH_SCHEMA,
        name: "frontier3_closed_loop_vertical_slice".into(),
        block_frames,
        bpm,
        meter,
        nodes: vec![
            UnifiedNodeSpec {
                id: "score_source".into(),
                config: UnifiedNodeConfig::ScoreSource {
                    score,
                    track_filter: None,
                    block_frames,
                },
            },
            UnifiedNodeSpec {
                id: "math_kernel".into(),
                config: UnifiedNodeConfig::MathKernel {
                    backend: MathKernelBackend::Kuramoto {
                        agents: 8,
                        mean_omega: TAU * (bpm / 60.0),
                        spread_omega: 1.4,
                        base_coupling: 1.2,
                        feedback_coupling_gain: 14.0,
                        beat_drive: 3.5,
                        detune_span_cents: 45.0,
                    },
                    block_frames,
                },
            },
            UnifiedNodeSpec {
                id: "dsp_voice".into(),
                config: UnifiedNodeConfig::DspVoice {
                    instrument: inst,
                    max_voices: 8,
                    gain: 0.42,
                    tone_mod_depth: 0.90,
                    motion_mod_depth: 0.70,
                    block_frames,
                },
            },
            UnifiedNodeSpec {
                id: "spectral_observer".into(),
                config: UnifiedNodeConfig::SpectralObserver {
                    fft_size: 512,
                    block_frames,
                },
            },
            UnifiedNodeSpec {
                id: "causal_delay".into(),
                config: UnifiedNodeConfig::CausalDelay {
                    domain: PortDomain::Control,
                    unit: SignalUnit::Normalized,
                    rate: ExecRate::ControlBlock(block_frames),
                    delay_blocks: 1,
                    gain: delay_gain,
                    initial_scalar: 0.0,
                },
            },
            UnifiedNodeSpec {
                id: "memory_slot".into(),
                config: UnifiedNodeConfig::MemorySlot {
                    capacity: 32,
                    decay: 0.90,
                    rate: ExecRate::ControlBlock(block_frames),
                },
            },
        ],
        edges: vec![
            UnifiedEdgeSpec {
                from_node: "score_source".into(),
                from_port: "notes".into(),
                to_node: "dsp_voice".into(),
                to_port: "notes_in".into(),
                gain: 1.0,
            },
            UnifiedEdgeSpec {
                from_node: "score_source".into(),
                from_port: "beats".into(),
                to_node: "math_kernel".into(),
                to_port: "beat_in".into(),
                gain: 1.0,
            },
            UnifiedEdgeSpec {
                from_node: "math_kernel".into(),
                from_port: "tone_mod".into(),
                to_node: "dsp_voice".into(),
                to_port: "tone_mod".into(),
                gain: 1.0,
            },
            UnifiedEdgeSpec {
                from_node: "math_kernel".into(),
                from_port: "detune_cents".into(),
                to_node: "dsp_voice".into(),
                to_port: "detune_cents".into(),
                gain: 1.0,
            },
            UnifiedEdgeSpec {
                from_node: "dsp_voice".into(),
                from_port: "audio_out".into(),
                to_node: "spectral_observer".into(),
                to_port: "audio_in".into(),
                gain: 1.0,
            },
            UnifiedEdgeSpec {
                from_node: "spectral_observer".into(),
                from_port: "energy_norm".into(),
                to_node: "causal_delay".into(),
                to_port: "in".into(),
                gain: 1.0,
            },
            UnifiedEdgeSpec {
                from_node: "causal_delay".into(),
                from_port: "out".into(),
                to_node: "math_kernel".into(),
                to_port: "feedback_in".into(),
                gain: 1.0,
            },
            UnifiedEdgeSpec {
                from_node: "causal_delay".into(),
                from_port: "out".into(),
                to_node: "memory_slot".into(),
                to_port: "ctrl_in".into(),
                gain: 1.0,
            },
            UnifiedEdgeSpec {
                from_node: "spectral_observer".into(),
                from_port: "spectral_obs".into(),
                to_node: "memory_slot".into(),
                to_port: "obs_in".into(),
                gain: 1.0,
            },
            UnifiedEdgeSpec {
                from_node: "math_kernel".into(),
                from_port: "math_state".into(),
                to_node: "memory_slot".into(),
                to_port: "math_in".into(),
                gain: 1.0,
            },
        ],
        audio_output: OutputPortRef {
            node: "dsp_voice".into(),
            port: "audio_out".into(),
        },
        budgets: GraphBudget::default(),
    };
    Ok(spec)
}

/// Runs the closed-loop multirate vertical slice demo and returns structured telemetry + audio.
pub fn run_vertical_slice_demo(seed: u64, rate: u32) -> Result<VerticalSliceDemoResult> {
    check_rate(rate)?;
    let spec = build_vertical_slice_spec(seed, 0.85)?;
    let mut compiled = spec
        .compile(rate, seed)
        .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { Box::new(e) })?;
    let spec_digest = compiled.graph_digest().to_string();
    let stages = compiled.stages().to_vec();
    // Render 2.0 seconds (rounded up to exact block boundaries).
    let num_blocks = ((u64::from(rate) * 2) / u64::from(spec.block_frames)).max(16) as usize;
    let (audio, telemetry) = compiled.render_blocks(num_blocks)?;
    Ok(VerticalSliceDemoResult {
        spec_digest,
        stages,
        audio,
        telemetry,
    })
}
