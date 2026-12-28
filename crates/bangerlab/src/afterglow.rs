//! BangerLab Afterglow (AFG-01): Closed-Loop Sound-to-Score Compositional Ecology.
//!
//! Composes and synthesizes in strictly causal 2-bar epochs:
//! 1. Live continuous DSP voices + per-track FX + 24-mode `ModalChamber` advance seamlessly
//!    across epoch boundaries with zero clicks.
//! 2. At the end of each epoch `e`, the real synthesized listening tail is analyzed via
//!    `desk::analyze_tail_spectrum` (excluding recently written Cantor fundamentals).
//! 3. Emergent sympathetic resonances discovered from the actual audio feed back causally
//!    into epoch `e + 1` (Scavenger replies, Loom congestion voicing/reharmonization,
//!    ModalChamber sympathetic memory) and culminate in Act III causal granular clouds
//!    and Act IV causal self-sampled central hook resynthesis built directly from the
//!    discovered acoustic pitches.
//! 4. Setting `listen_coupling == 0.0` runs a strict matched control through the identical
//!    synthesis, chamber, self-sampling, and mixing pipeline while ignoring acoustic
//!    tail observations during composition.

use crate::{
    check_rate,
    desk::{
        self, AcousticPeak, DeskOptions, DeskReport, DeskTrackInput, ModalChamber, TailObservation,
        TrackDeskTelemetry, TrackRole,
    },
    dsp::{
        pan, smooth, AirShelf, Chorus, Instrument, Kind, MasterGlue, PianoBoard, PingPongDelay,
        Stereo, TrackHpf, Voice,
    },
    export,
    music::{
        self, ControlPoint, ControlTarget, Genre, Harmony, Note, Pitch, Room, RoomMode, Score,
        Section, SectionKind, TimingChange, Track, PPQ,
    },
    require,
    rng::{derive, Rng},
    sampler::{self, CloudRegion, HookSlice, SelfSampleReport},
    save_json, Result, SCHEMA,
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

const TAIL_SECONDS: usize = 6;
const SLAB_FRAMES: usize = 4096;

// ============================================================================
// Public Configuration & Trace Types
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum AfterglowStyle {
    Velvet,
    Prism,
    Obsidian,
    Drift,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AfterglowOptions {
    pub seed: u64,
    pub bars: u32,
    pub root: Option<u8>,
    pub style: AfterglowStyle,
    pub listen_coupling: f32,
    pub weirdness: f32,
    pub sustain: f32,
    pub space: f32,
    pub desk: f32,
    pub scatter: f32,
    pub chamber: f32,
    pub binaural: bool,
    pub rate: u32,
    pub write_stems: bool,
}

impl Default for AfterglowOptions {
    fn default() -> Self {
        Self {
            seed: 1729,
            bars: 32,
            root: None,
            style: AfterglowStyle::Velvet,
            listen_coupling: 0.90,
            weirdness: 0.50,
            sustain: 0.82,
            space: 0.78,
            desk: 0.75,
            scatter: 0.48,
            chamber: 0.45,
            binaural: true,
            rate: 48_000,
            write_stems: true,
        }
    }
}

impl AfterglowOptions {
    pub fn validate(&self) -> Result<()> {
        check_rate(self.rate)?;
        require(
            (8..=64).contains(&self.bars),
            "afterglow bars must be 8..=64",
        )?;
        if let Some(root) = self.root {
            require(
                (36..=72).contains(&root),
                "afterglow root must be MIDI 36..=72",
            )?;
        }
        for (name, val) in [
            ("listen_coupling", self.listen_coupling),
            ("weirdness", self.weirdness),
            ("sustain", self.sustain),
            ("space", self.space),
            ("desk", self.desk),
            ("scatter", self.scatter),
            ("chamber", self.chamber),
        ] {
            require(
                val.is_finite() && (0.0..=1.0).contains(&val),
                format!("afterglow {name} must be finite in 0..=1"),
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AcousticDiscovery {
    pub epoch: usize,
    pub frame: usize,
    pub detected_hz: f32,
    pub midi: u8,
    pub cents: i16,
    pub prominence_db: f32,
    pub adopted_midi: u8,
    pub adopted_cents: i16,
    pub role_action: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EpochTrace {
    pub epoch: usize,
    pub act: u8,
    pub start_bar: u32,
    pub end_bar: u32,
    pub start_frame: usize,
    pub end_frame: usize,
    pub chord: String,
    pub reharmonized: bool,
    pub congestion_detected: bool,
    pub voicing_opened: bool,
    pub excluded_hz: Vec<f32>,
    pub tail_rms: f32,
    pub tail_low_mid_rms: f32,
    pub tail_mid_rms: f32,
    pub tail_centroid_hz: f32,
    pub peak_count: usize,
    pub top_peak: Option<AcousticPeak>,
    pub discovery: Option<AcousticDiscovery>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PromotedHookNote {
    pub bar_offset_beats: f32,
    pub midi: u8,
    pub cents: i16,
    pub target_hz: f32,
    pub from_discovery_epoch: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PromotedHook {
    pub mode: String,
    pub source_start: usize,
    pub source_end: usize,
    pub source_hz: f32,
    pub first_dest_frame: usize,
    pub slice_count: usize,
    pub notes: Vec<PromotedHookNote>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AfterglowTrace {
    pub schema: u32,
    pub seed: u64,
    pub bars: u32,
    pub rate: u32,
    pub frames: usize,
    pub style: AfterglowStyle,
    pub root_midi: u8,
    pub bpm: f32,
    pub options: AfterglowOptions,
    pub act_bars: [u32; 4],
    pub coda_start_bar: u32,
    pub meter_shift: Option<[u8; 2]>,
    pub epochs: Vec<EpochTrace>,
    pub discoveries: Vec<AcousticDiscovery>,
    pub primary_discovery: Option<AcousticDiscovery>,
    pub promoted_hook: Option<PromotedHook>,
    pub self_sample: SelfSampleReport,
    pub congestion_events: usize,
    pub reharmonized_epochs: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AfterglowRenderSummary {
    pub rate: u32,
    pub frames: usize,
    pub raw_peak: f32,
    pub master_peak: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AfterglowReport {
    pub schema: u32,
    pub style: AfterglowStyle,
    pub seed: u64,
    pub bars: u32,
    pub rate: u32,
    pub frames: usize,
    pub raw_peak: f32,
    pub master_peak: f32,
    pub master_rms: f32,
    pub discoveries: usize,
    pub congestion_events: usize,
    pub reharmonized_epochs: usize,
    pub promoted_hook_mode: String,
    pub avg_repulsion_deg: f32,
    pub max_track_carve_db: f32,
    pub stem_count: usize,
}

#[derive(Serialize)]
struct AfterglowManifest<'a> {
    schema: u32,
    engine: &'a str,
    generator: &'a str,
    style: AfterglowStyle,
    seed: u64,
    score: &'a str,
    midi: &'a str,
    raw: &'a str,
    master: &'a str,
    trace: &'a str,
    desk_report: &'a str,
    stems: Vec<String>,
    midi_notes_rounded: usize,
    midi_same_pitch_gates_trimmed: usize,
    render: AfterglowRenderSummary,
}

// ============================================================================
// Track Indices & Harmonic Palette
// ============================================================================

const T_CANTOR: usize = 0;
const T_TOUCH: usize = 1;
const T_SCAV: usize = 2;
const T_ORBIT: usize = 3;
const T_GLASS: usize = 4;
const T_PAD: usize = 5;
const T_BASS: usize = 6;
const T_SUB: usize = 7;
const T_KICK: usize = 8;
const T_SNARE: usize = 9;
const T_HAT: usize = 10;
const T_RISER: usize = 11;
const T_CRASH: usize = 12;
const SCORE_TRACKS: usize = 13;

#[derive(Clone, Copy)]
struct ChordColor {
    name: &'static str,
    root_off: i16,
    tones: [i16; 4],
    dark: bool,
    exotic: bool,
}

const CHORDS: [ChordColor; 10] = [
    ChordColor {
        name: "i9",
        root_off: 0,
        tones: [3, 7, 10, 14],
        dark: false,
        exotic: false,
    },
    ChordColor {
        name: "VImaj9",
        root_off: -4,
        tones: [0, 3, 7, 10],
        dark: false,
        exotic: false,
    },
    ChordColor {
        name: "IIImaj9",
        root_off: 3,
        tones: [2, 7, 10, 14],
        dark: false,
        exotic: false,
    },
    ChordColor {
        name: "iv9",
        root_off: 5,
        tones: [3, 7, 8, 12],
        dark: true,
        exotic: false,
    },
    ChordColor {
        name: "VIIadd9",
        root_off: -2,
        tones: [0, 5, 10, 14],
        dark: false,
        exotic: false,
    },
    ChordColor {
        name: "IVadd9",
        root_off: 5,
        tones: [0, 5, 9, 14],
        dark: false,
        exotic: false,
    },
    ChordColor {
        name: "v11",
        root_off: -5,
        tones: [2, 5, 10, 12],
        dark: true,
        exotic: false,
    },
    ChordColor {
        name: "bIImaj7#11",
        root_off: 1,
        tones: [0, 5, 7, 13],
        dark: true,
        exotic: true,
    },
    ChordColor {
        name: "bVImaj7#11",
        root_off: -4,
        tones: [2, 7, 8, 15],
        dark: true,
        exotic: true,
    },
    ChordColor {
        name: "i11",
        root_off: 0,
        tones: [5, 7, 10, 15],
        dark: false,
        exotic: false,
    },
];

struct StyleSpec {
    bpm: f32,
    genre_spec: &'static str,
    root_pool: [u8; 5],
    swing_ticks: u32,
    darkness: f32,
    cantor_kind: Kind,
    touch_kind: Kind,
    scav_kind: Kind,
    orbit_kind: Kind,
    glass_kind: Kind,
    pad_kind: Kind,
    bass_kind: Kind,
    snare_kind: Kind,
}

fn style_spec(style: AfterglowStyle) -> StyleSpec {
    match style {
        AfterglowStyle::Velvet => StyleSpec {
            bpm: 94.0,
            genre_spec: "ambient:0.45,hyperpop:0.35,cinematic:0.20",
            root_pool: [50, 48, 52, 53, 45], // D3, C3, E3, F3, A2
            swing_ticks: 36,
            darkness: 0.42,
            cantor_kind: Kind::AirChoir,
            touch_kind: Kind::PrismPluck,
            scav_kind: Kind::PrismPluck,
            orbit_kind: Kind::Orbit,
            glass_kind: Kind::HyperGlass,
            pad_kind: Kind::SpectralPad,
            bass_kind: Kind::Reese,
            snare_kind: Kind::CrispSnare,
        },
        AfterglowStyle::Prism => StyleSpec {
            bpm: 126.0,
            genre_spec: "hyperpop:0.70,ambient:0.15,progressive:0.15",
            root_pool: [53, 55, 50, 52, 48], // F3, G3, D3, E3, C3
            swing_ticks: 54,
            darkness: 0.22,
            cantor_kind: Kind::AirChoir,
            touch_kind: Kind::PrismPluck,
            scav_kind: Kind::PrismPluck,
            orbit_kind: Kind::Orbit,
            glass_kind: Kind::HyperGlass,
            pad_kind: Kind::SpectralPad,
            bass_kind: Kind::PulseBass,
            snare_kind: Kind::CrispSnare,
        },
        AfterglowStyle::Obsidian => StyleSpec {
            bpm: 82.0,
            genre_spec: "industrial:0.50,cinematic:0.35,ambient:0.15",
            root_pool: [45, 43, 48, 41, 46], // A2, G2, C3, F2, Bb2
            swing_ticks: 18,
            darkness: 0.80,
            cantor_kind: Kind::AirChoir,
            touch_kind: Kind::PrismPluck,
            scav_kind: Kind::WavePacket,
            orbit_kind: Kind::Cascade,
            glass_kind: Kind::AnalogBrass,
            pad_kind: Kind::HyperGlass,
            bass_kind: Kind::Reese,
            snare_kind: Kind::GatedSnare,
        },
        AfterglowStyle::Drift => StyleSpec {
            bpm: 108.0,
            genre_spec: "progressive:0.50,ambient:0.30,cinematic:0.20",
            root_pool: [52, 50, 47, 55, 48], // E3, D3, B2, G3, C3
            swing_ticks: 24,
            darkness: 0.36,
            cantor_kind: Kind::ConcertGrand,
            touch_kind: Kind::AirChoir,
            scav_kind: Kind::Orbit,
            orbit_kind: Kind::PrismPluck,
            glass_kind: Kind::HyperGlass,
            pad_kind: Kind::SpectralPad,
            bass_kind: Kind::Reese,
            snare_kind: Kind::CrispSnare,
        },
    }
}

// ============================================================================
// Live Continuous Per-Track DSP State (Causal Epoch-by-Epoch Engine)
// ============================================================================

struct LiveEvent {
    start: usize,
    gate: usize,
    pitch_hz: f32,
    velocity: u8,
    glide_cents: i16,
    glide_ms: u16,
    seed: u64,
}

struct LiveTrackState {
    instrument: Instrument,
    gain: Stereo,
    duck: f32,
    drive: f32,
    space: f32,
    rate: u32,
    events: Vec<LiveEvent>,
    next_event: usize,
    voices: Vec<Voice>,
    ring: Vec<Stereo>,
    cursor: usize,
    tap: usize,
    kick_cursor: usize,
    tone_lane: Vec<(usize, f32)>,
    motion_lane: Vec<(usize, f32)>,
    gain_lane: Vec<(usize, f32)>,
    tone_buf: Vec<f32>,
    motion_buf: Vec<f32>,
    hpf: Option<TrackHpf>,
    chorus: Option<Chorus>,
    delay_fx: Option<PingPongDelay>,
    air_shelf: Option<AirShelf>,
    piano_board: Option<PianoBoard>,
}

fn playable(rate: u32, kind: Kind, hz: f32) -> bool {
    kind.percussion() || (hz.is_finite() && hz > 12.0 && hz < rate as f32 * 0.45)
}

fn eval_lane(cursor: &mut usize, lane: &[(usize, f32)], frame: usize, fallback: f32) -> f32 {
    if lane.is_empty() {
        return fallback;
    }
    while *cursor < lane.len() && lane[*cursor].0 <= frame {
        *cursor += 1;
    }
    let idx = *cursor;
    if idx == 0 {
        lane[0].1
    } else if idx == lane.len() {
        lane[idx - 1].1
    } else {
        let (f0, v0) = lane[idx - 1];
        let (f1, v1) = lane[idx];
        if f1 <= f0 {
            v1
        } else {
            let t = (frame - f0) as f32 / (f1 - f0) as f32;
            v0 + (v1 - v0) * t
        }
    }
}

impl LiveTrackState {
    fn new(track: &Track, score: &Score, rate: u32) -> Self {
        let tap = score.frame(PPQ * 3 / 4, rate).max(1);
        let delay = score.frame(PPQ * 5 / 4, rate).max(tap + 1);
        Self {
            instrument: track.instrument,
            gain: pan(track.gain, track.pan),
            duck: track.duck,
            drive: track.drive,
            space: track.space,
            rate,
            events: Vec::new(),
            next_event: 0,
            voices: Vec::with_capacity(64),
            ring: vec![[0.0; 2]; if track.space > 0.0 { delay } else { 0 }],
            cursor: 0,
            tap,
            kick_cursor: 0,
            tone_lane: Vec::new(),
            motion_lane: Vec::new(),
            gain_lane: Vec::new(),
            tone_buf: Vec::new(),
            motion_buf: Vec::new(),
            hpf: (track.hpf_hz > 0.0).then(|| TrackHpf::new(track.hpf_hz, rate)),
            chorus: (track.chorus > 0.0).then(|| Chorus::new(rate, track.chorus)),
            delay_fx: (track.delay > 0.0)
                .then(|| PingPongDelay::new(rate, score.tempo_us, track.delay)),
            air_shelf: (track.air > 0.0).then(|| AirShelf::new(rate, track.air)),
            piano_board: (track.instrument.kind == Kind::ConcertGrand).then(|| {
                PianoBoard::new(
                    rate,
                    track.instrument.piano_model.unwrap_or_default().soundboard,
                )
            }),
        }
    }

    fn ingest_events(
        &mut self,
        score: &Score,
        track_idx: usize,
        note_start_idx: usize,
        auto_start_idx: usize,
    ) {
        let track = &score.tracks[track_idx];
        for (offset, note) in track.notes[note_start_idx..].iter().enumerate() {
            let event_idx = note_start_idx + offset;
            let hz = note.pitch.hz();
            if !playable(self.rate, self.instrument.kind, hz) {
                continue;
            }
            let start = score.frame(note.tick, self.rate);
            let gate = score
                .frame(note.tick + note.duration, self.rate)
                .max(start + 1);
            self.events.push(LiveEvent {
                start,
                gate,
                pitch_hz: hz,
                velocity: note.velocity,
                glide_cents: note.glide_cents,
                glide_ms: note.glide_ms,
                seed: derive(score.seed, &[0x564f_4943, track_idx as u64, event_idx as u64]),
            });
        }
        for pt in &track.automation[auto_start_idx..] {
            let entry = (score.frame(pt.tick, self.rate), pt.value);
            match pt.target {
                ControlTarget::Tone => self.tone_lane.push(entry),
                ControlTarget::Motion => self.motion_lane.push(entry),
                ControlTarget::Gain => self.gain_lane.push(entry),
            }
        }
    }

    fn process_span(&mut self, span_start: usize, out: &mut [Stereo], kicks: &[usize]) {
        let mut rel = 0usize;
        while rel < out.len() {
            let len = (out.len() - rel).min(SLAB_FRAMES);
            self.process_slab(span_start + rel, &mut out[rel..rel + len], kicks);
            rel += len;
        }
    }

    fn process_slab(&mut self, start: usize, out: &mut [Stereo], kicks: &[usize]) {
        out.fill([0.0; 2]);
        let has_controls = !self.tone_lane.is_empty() || !self.motion_lane.is_empty();
        if has_controls {
            let len = out.len();
            if self.tone_buf.len() < len {
                self.tone_buf.resize(len, 0.0);
                self.motion_buf.resize(len, 0.0);
            }
            let mut tone = self.tone_lane.partition_point(|p| p.0 < start);
            let mut motion = self.motion_lane.partition_point(|p| p.0 < start);
            for i in 0..len {
                let frame = start + i;
                self.tone_buf[i] =
                    eval_lane(&mut tone, &self.tone_lane, frame, self.instrument.tone);
                self.motion_buf[i] = eval_lane(
                    &mut motion,
                    &self.motion_lane,
                    frame,
                    self.instrument.motion,
                );
            }
        }
        let controls = has_controls.then(|| {
            let len = out.len();
            (&self.tone_buf[..len], &self.motion_buf[..len])
        });
        for voice in &mut self.voices {
            voice.render_controlled(start, out, self.gain, None, controls);
        }
        let stop = start + out.len();
        self.voices.retain(|voice| voice.end > stop);
        while self.next_event < self.events.len() {
            let ev = &self.events[self.next_event];
            if ev.start >= stop {
                break;
            }
            self.next_event += 1;
            let mut voice = Voice::new(
                self.instrument,
                self.rate,
                ev.pitch_hz,
                ev.start,
                ev.gate,
                ev.velocity,
                ev.seed,
            )
            .with_glide(ev.glide_cents, ev.glide_ms);
            voice.render_controlled(start, out, self.gain, None, controls);
            if voice.end > stop {
                self.voices.push(voice);
            }
        }
        if let Some(board) = &mut self.piano_board {
            for sample in out.iter_mut() {
                board.process(sample);
            }
        }
        let ring_len = self.ring.len();
        let mut kick = self.kick_cursor;
        let duck = self.duck;
        let drive = self.drive;
        let space = self.space;
        let mut gain_cursor = self.gain_lane.partition_point(|p| p.0 < start);
        let has_gain = !self.gain_lane.is_empty();
        let inv_attack = 1.0 / (self.rate as f32 * 0.005);
        let inv_recovery = 1.0 / (self.rate as f32 * 0.250);
        let drive_pre = 1.0 + 4.5 * drive;
        let drive_norm = 1.0 / drive_pre.tanh();
        let drive_trim = 1.0 - 0.18 * drive;
        for (i, sample) in out.iter_mut().enumerate() {
            let frame = start + i;
            if has_gain {
                let g = eval_lane(&mut gain_cursor, &self.gain_lane, frame, 1.0);
                sample[0] *= g;
                sample[1] *= g;
            }
            if duck > 0.0 {
                while kick < kicks.len() && kicks[kick] <= frame {
                    kick += 1;
                }
                if kick > 0 {
                    let age = (frame - kicks[kick - 1]) as f32;
                    let envelope = smooth(age * inv_attack) * (1.0 - smooth(age * inv_recovery));
                    let gain = 1.0 - duck * envelope;
                    sample[0] *= gain;
                    sample[1] *= gain;
                }
            }
            if let Some(hpf) = &mut self.hpf {
                hpf.process(sample);
            }
            if drive > 0.0 {
                for ch in sample.iter_mut() {
                    let x = *ch;
                    let sat = (x * drive_pre + 0.12 * drive * x * x).tanh() * drive_norm;
                    *ch = (x + drive * (sat - x)) * drive_trim;
                }
            }
            if let Some(chorus) = &mut self.chorus {
                chorus.process(sample);
            }
            if let Some(delay_fx) = &mut self.delay_fx {
                delay_fx.process(sample);
            }
            if let Some(air_shelf) = &mut self.air_shelf {
                air_shelf.process(sample);
            }
            if ring_len > 0 {
                let first = if self.cursor >= self.tap {
                    self.cursor - self.tap
                } else {
                    self.cursor + ring_len - self.tap
                };
                let a = self.ring[first];
                let b = self.ring[self.cursor];
                self.ring[self.cursor] = *sample;
                sample[0] += space * (0.28 * a[1] + 0.15 * b[0]);
                sample[1] += space * (0.28 * a[0] + 0.15 * b[1]);
                self.cursor += 1;
                if self.cursor == ring_len {
                    self.cursor = 0;
                }
            }
        }
        self.kick_cursor = kick;
    }
}

// ============================================================================
// Discovery Pool & Acoustic-to-Symbolic Mapping
// ============================================================================

#[derive(Default)]
struct DiscoveryPool {
    items: Vec<AcousticDiscovery>,
}

impl DiscoveryPool {
    fn push(&mut self, item: AcousticDiscovery) {
        self.items.push(item);
    }

    fn latest(&self) -> Option<&AcousticDiscovery> {
        self.items.last()
    }

    /// Selects the highest-salience emergent discovery (weighted by prominence and recurrence).
    fn primary(&self) -> Option<&AcousticDiscovery> {
        if self.items.is_empty() {
            return None;
        }
        self.items.iter().max_by(|a, b| {
            let count_a = self
                .items
                .iter()
                .filter(|x| (x.adopted_midi % 12) == (a.adopted_midi % 12))
                .count() as f32;
            let count_b = self
                .items
                .iter()
                .filter(|x| (x.adopted_midi % 12) == (b.adopted_midi % 12))
                .count() as f32;
            let score_a = a.prominence_db + 1.8 * count_a;
            let score_b = b.prominence_db + 1.8 * count_b;
            score_a
                .total_cmp(&score_b)
                .then_with(|| a.epoch.cmp(&b.epoch))
        })
    }

    /// Returns up to `max_n` distinct pitch-class discoveries ordered by salience.
    fn top_distinct(&self, max_n: usize) -> Vec<AcousticDiscovery> {
        let mut ranked = self.items.clone();
        ranked.sort_by(|a, b| {
            b.prominence_db
                .total_cmp(&a.prominence_db)
                .then_with(|| a.epoch.cmp(&b.epoch))
        });
        let mut out: Vec<AcousticDiscovery> = Vec::with_capacity(max_n);
        for d in ranked {
            if !out
                .iter()
                .any(|x| (x.adopted_midi % 12) == (d.adopted_midi % 12))
            {
                out.push(d);
                if out.len() >= max_n {
                    break;
                }
            }
        }
        out
    }
}

fn fold_midi_register(mut midi: i32, lo: i32, hi: i32) -> u8 {
    while midi < lo {
        midi += 12;
    }
    while midi > hi {
        midi -= 12;
    }
    midi.clamp(24, 108) as u8
}

/// Converts a real FFT peak into a playable `(midi, cents)` governed by `weirdness`.
fn adopt_peak_pitch(peak: &AcousticPeak, base: u8, weirdness: f32) -> (u8, i16) {
    let reg_lo = i32::from(base) + 12;
    let reg_hi = i32::from(base) + 30;
    let folded_midi = fold_midi_register(i32::from(peak.midi), reg_lo, reg_hi);
    let pc = (i32::from(folded_midi) - i32::from(base)).rem_euclid(12);

    if weirdness < 0.35 {
        // Warm consonant chord extensions: tonic, 9th, m3, 11th, 5th, m7
        const CONSONANT: [i32; 6] = [0, 2, 3, 5, 7, 10];
        let mut best_delta = 0i32;
        let mut best_dist = 99i32;
        for &target_pc in &CONSONANT {
            let mut d = (target_pc - pc).rem_euclid(12);
            if d > 6 {
                d -= 12;
            }
            if d.abs() < best_dist {
                best_dist = d.abs();
                best_delta = d;
            }
        }
        let midi = fold_midi_register(i32::from(folded_midi) + best_delta, reg_lo, reg_hi);
        let cents = (f32::from(peak.cents) * (0.16 + 0.25 * (weirdness / 0.35)))
            .round()
            .clamp(-45.0, 45.0) as i16;
        (midi, cents)
    } else if weirdness < 0.70 {
        // Adventurous upper extensions (9, #11, 13, b9, maj7) + delicate microtonal cents
        let frac = (weirdness - 0.35) / 0.35;
        let cents_scale = 0.42 + 0.30 * frac;
        let cents = (f32::from(peak.cents) * cents_scale)
            .round()
            .clamp(-48.0, 48.0) as i16;
        (folded_midi, cents)
    } else {
        // True emergent modal/microtonal pitch straight from ModalChamber!
        let frac = (weirdness - 0.70) / 0.30;
        let cents_scale = 0.80 + 0.16 * frac;
        let cents = (f32::from(peak.cents) * cents_scale)
            .round()
            .clamp(-50.0, 50.0) as i16;
        (folded_midi, cents)
    }
}

fn extract_discovery(
    obs: &TailObservation,
    epoch: usize,
    frame: usize,
    base: u8,
    weirdness: f32,
    last_adopted_pc: Option<u8>,
    act: u8,
) -> Option<AcousticDiscovery> {
    if obs.peaks.is_empty() || obs.rms < 0.0005 {
        return None;
    }
    // Prefer prominent peaks (>= 6.0 dB), with fallback to clearest salient peak >= 3.5 dB.
    let strong: Vec<&AcousticPeak> = obs
        .peaks
        .iter()
        .filter(|p| p.prominence_db >= 6.0 && p.energy_db > -82.0)
        .collect();
    let chosen = if !strong.is_empty() {
        let best_prom = strong[0].prominence_db;
        // Favor melodic discovery variety when a nearly-as-strong runner-up has a fresh pitch class.
        strong
            .iter()
            .copied()
            .find(|p| {
                let (m, _) = adopt_peak_pitch(p, base, weirdness);
                last_adopted_pc.is_none_or(|prev| (m % 12) != prev)
                    && p.prominence_db >= best_prom - 5.5
            })
            .unwrap_or(strong[0])
    } else {
        obs.peaks
            .iter()
            .find(|p| p.prominence_db >= 3.5 && p.energy_db > -82.0)?
    };

    let (adopted_midi, adopted_cents) = adopt_peak_pitch(chosen, base, weirdness);
    let role_action = match act {
        1 => "chamber_seed_for_scavenger",
        2 => "scavenger_reply_and_act3_reharm",
        3 => "act3_reharm_and_hook_pool",
        _ => "act4_counterpoint_echo",
    }
    .to_owned();

    Some(AcousticDiscovery {
        epoch,
        frame,
        detected_hz: chosen.hz,
        midi: chosen.midi,
        cents: chosen.cents,
        prominence_db: chosen.prominence_db,
        adopted_midi,
        adopted_cents,
        role_action,
    })
}

// ============================================================================
// Score Construction & Compositional Helpers
// ============================================================================

fn clamp_midi(val: i32) -> u8 {
    val.clamp(24, 108) as u8
}

fn pitch_off(base: u8, delta: i16) -> u8 {
    clamp_midi(i32::from(base) + i32::from(delta))
}

fn make_track(
    name: &str,
    kind: Kind,
    program: u8,
    gain: f32,
    pan_pos: f32,
    attack_s: f32,
    release_s: f32,
) -> Track {
    let mut inst = Instrument::preset(kind);
    inst.attack_s = attack_s;
    inst.release_s = release_s;
    Track {
        name: name.into(),
        program,
        instrument: inst,
        gain,
        pan: pan_pos,
        space: 0.0,
        duck: 0.0,
        reverb: 0.0,
        drive: 0.0,
        chorus: 0.0,
        delay: 0.0,
        hpf_hz: 0.0,
        air: 0.0,
        automation: Vec::new(),
        notes: Vec::new(),
    }
}

fn build_tracks(style: AfterglowStyle, opts: &AfterglowOptions) -> Vec<Track> {
    let spec = style_spec(style);
    let bright: f32 = match style {
        AfterglowStyle::Prism => 0.12,
        AfterglowStyle::Obsidian => -0.14,
        AfterglowStyle::Drift => 0.02,
        AfterglowStyle::Velvet => 0.0,
    };

    let mut cantor = make_track(
        "cantor-lead",
        spec.cantor_kind,
        if style == AfterglowStyle::Drift { 0 } else { 54 },
        if style == AfterglowStyle::Drift { 0.44 } else { 0.42 },
        0.0,
        if style == AfterglowStyle::Drift { 0.008 } else { 0.055 },
        if style == AfterglowStyle::Drift { 0.72 } else { 0.62 },
    );
    cantor.instrument.tone = (0.54 + bright).clamp(0.24, 0.85);
    cantor.instrument.motion = 0.58;
    cantor.delay = 0.16 + 0.10 * opts.space;
    cantor.hpf_hz = 135.0;
    cantor.air = 0.38;

    let mut touch = make_track(
        "cantor-pluck",
        spec.touch_kind,
        if style == AfterglowStyle::Drift { 54 } else { 81 },
        if style == AfterglowStyle::Prism { 0.34 } else { 0.25 },
        -0.12,
        if style == AfterglowStyle::Drift { 0.08 } else { 0.002 },
        if style == AfterglowStyle::Drift { 0.75 } else { 0.82 },
    );
    touch.instrument.tone = (0.60 + bright).clamp(0.28, 0.88);
    touch.instrument.motion = 0.54;
    touch.hpf_hz = 220.0;
    touch.air = 0.36;
    touch.delay = 0.14;

    let mut scav = make_track(
        "scavenger-reply",
        spec.scav_kind,
        88,
        0.35,
        0.24,
        if spec.scav_kind == Kind::PrismPluck { 0.002 } else { 0.015 },
        0.92,
    );
    scav.instrument.tone = (0.58 + bright).clamp(0.30, 0.86);
    scav.instrument.motion = 0.60;
    scav.hpf_hz = 220.0;
    scav.delay = 0.24 + 0.08 * opts.space;
    scav.air = 0.32;

    let mut orbit = make_track(
        "scavenger-orbit",
        spec.orbit_kind,
        98,
        0.22,
        -0.30,
        if spec.orbit_kind == Kind::PrismPluck { 0.003 } else { 0.020 },
        0.78,
    );
    orbit.instrument.tone = (0.56 + bright).clamp(0.26, 0.85);
    orbit.instrument.motion = 0.66;
    orbit.hpf_hz = 270.0;
    orbit.chorus = 0.32;
    orbit.delay = 0.26;
    orbit.air = 0.28;

    let mut glass = make_track(
        "loom-glass",
        spec.glass_kind,
        89,
        if style == AfterglowStyle::Obsidian { 0.32 } else { 0.31 },
        -0.06,
        if style == AfterglowStyle::Obsidian { 0.16 } else { 0.22 },
        1.28,
    );
    glass.instrument.tone = (0.54 + bright).clamp(0.26, 0.84);
    glass.instrument.motion = 0.62;
    glass.chorus = 0.34;
    glass.hpf_hz = 165.0;
    glass.duck = if style == AfterglowStyle::Drift { 0.36 } else { 0.50 };
    glass.air = 0.28;
    if style == AfterglowStyle::Obsidian {
        glass.drive = 0.14;
    }

    let mut pad = make_track(
        "loom-pad",
        spec.pad_kind,
        91,
        0.25,
        0.08,
        0.34,
        1.35,
    );
    pad.instrument.tone = (0.48 + bright * 0.7).clamp(0.24, 0.80);
    pad.instrument.motion = 0.66;
    pad.chorus = 0.40;
    pad.hpf_hz = 215.0;
    pad.duck = if style == AfterglowStyle::Drift { 0.30 } else { 0.42 };
    pad.air = 0.28;

    let mut bass = make_track(
        "anchor-bass",
        spec.bass_kind,
        38,
        if style == AfterglowStyle::Prism { 0.45 } else { 0.48 },
        0.0,
        if style == AfterglowStyle::Prism { 0.003 } else { 0.018 },
        if style == AfterglowStyle::Prism { 0.16 } else { 0.34 },
    );
    bass.instrument.tone = match style {
        AfterglowStyle::Prism => 0.56,
        AfterglowStyle::Obsidian => 0.44,
        _ => 0.40,
    };
    bass.instrument.motion = 0.34;
    bass.duck = if style == AfterglowStyle::Drift { 0.42 } else { 0.60 };
    bass.drive = if style == AfterglowStyle::Obsidian { 0.22 } else { 0.14 };

    let mut sub = make_track("sub-boom", Kind::SubBoom, 0, 0.56, 0.0, 0.002, 1.85);
    sub.instrument.tone = 0.46;

    let mut kick = make_track("kick-pulse", Kind::PunchKick, 0, 0.70, 0.0, 0.001, 0.34);
    kick.instrument.tone = match style {
        AfterglowStyle::Prism => 0.64,
        AfterglowStyle::Obsidian => 0.50,
        _ => 0.56,
    };

    let mut snare = make_track(
        "snare-pulse",
        spec.snare_kind,
        38,
        if style == AfterglowStyle::Obsidian { 0.58 } else { 0.54 },
        0.02,
        0.001,
        if style == AfterglowStyle::Obsidian { 0.40 } else { 0.28 },
    );
    snare.instrument.tone = 0.60;
    snare.space = 0.18;

    let mut hat = make_track("hat-pulse", Kind::Hat, 42, 0.20, -0.22, 0.001, 0.09);
    hat.instrument.tone = 0.68;
    hat.space = 0.14;

    let mut riser = make_track("fx-riser", Kind::Riser, 96, 0.24, 0.10, 0.05, 0.12);
    riser.hpf_hz = 280.0;
    riser.space = 0.24;

    let mut crash = make_track("fx-crash", Kind::Crash, 49, 0.30, 0.14, 0.002, 1.85);
    crash.hpf_hz = 340.0;
    crash.space = 0.28;

    vec![
        cantor, touch, scav, orbit, glass, pad, bass, sub, kick, snare, hat, riser, crash,
    ]
}

fn track_roles() -> [TrackRole; SCORE_TRACKS] {
    [
        TrackRole::Lead,      // cantor-lead
        TrackRole::Lead,      // cantor-pluck
        TrackRole::Scavenger, // scavenger-reply
        TrackRole::Scavenger, // scavenger-orbit
        TrackRole::Pad,       // loom-glass
        TrackRole::Pad,       // loom-pad
        TrackRole::Bass,      // anchor-bass
        TrackRole::Perc,      // sub-boom
        TrackRole::Perc,      // kick-pulse
        TrackRole::Perc,      // snare-pulse
        TrackRole::Perc,      // hat-pulse
        TrackRole::Fx,        // fx-riser
        TrackRole::Fx,        // fx-crash
    ]
}

fn push_note(
    buf: &mut [Vec<Note>; SCORE_TRACKS],
    track: usize,
    tick: u32,
    duration: u32,
    midi: u8,
    cents: i16,
    velocity: f32,
    glide_cents: i16,
    glide_ms: u16,
    total_ticks: u32,
) {
    if tick >= total_ticks || duration == 0 {
        return;
    }
    let dur = duration.min(total_ticks - tick);
    if dur == 0 {
        return;
    }
    buf[track].push(Note {
        tick,
        duration: dur,
        pitch: Pitch {
            midi: midi.min(127),
            cents: cents.clamp(-1200, 1200),
        },
        velocity: (velocity.round() as i32).clamp(1, 127) as u8,
        glide_cents: glide_cents.clamp(-2400, 2400),
        glide_ms: glide_ms.min(5000),
    });
}

fn push_auto(
    buf: &mut [Vec<ControlPoint>; SCORE_TRACKS],
    track: usize,
    tick: u32,
    target: ControlTarget,
    value: f32,
    total_ticks: u32,
) {
    if tick <= total_ticks {
        buf[track].push(ControlPoint {
            tick,
            target,
            value: value.clamp(0.0, 1.0),
        });
    }
}

/// Commits an epoch's staged notes and automation into `score`, guaranteeing strict
/// monotonicity and smooth click-free transitions across epoch boundaries.
fn commit_epoch_events(
    score: &mut Score,
    staged_notes: &mut [Vec<Note>; SCORE_TRACKS],
    staged_auto: &mut [Vec<ControlPoint>; SCORE_TRACKS],
    epoch_tick_start: u32,
    last_auto_val: &mut [[Option<f32>; 3]; SCORE_TRACKS],
) {
    let target_slot = |t: ControlTarget| -> usize {
        match t {
            ControlTarget::Tone => 0,
            ControlTarget::Motion => 1,
            ControlTarget::Gain => 2,
        }
    };
    let total_ticks = score.total_ticks();

    for t in 0..SCORE_TRACKS {
        // 1. Commit sorted notes
        let notes = &mut staged_notes[t];
        notes.sort_by_key(|n| (n.tick, n.pitch.midi));
        let prev_tick = score.tracks[t].notes.last().map_or(0, |n| n.tick);
        for mut n in notes.drain(..) {
            if n.tick < prev_tick {
                n.tick = prev_tick;
            }
            if n.tick < total_ticks {
                n.duration = n.duration.min(total_ticks - n.tick);
                if n.duration > 0 {
                    score.tracks[t].notes.push(n);
                }
            }
        }

        // 2. Commit smooth, strictly increasing per-target automation
        let raw_pts = &mut staged_auto[t];
        if raw_pts.is_empty() {
            continue;
        }
        // Keep last value for any duplicate (tick, target), and smooth first point of epoch > 0.
        raw_pts.sort_by_key(|p| (p.tick, target_slot(p.target)));
        let mut dedup: Vec<ControlPoint> = Vec::with_capacity(raw_pts.len() + 3);
        for pt in raw_pts.drain(..) {
            if let Some(last) = dedup.last_mut() {
                if last.tick == pt.tick && last.target == pt.target {
                    last.value = pt.value;
                    continue;
                }
            }
            dedup.push(pt);
        }

        // For epochs after epoch 0, anchor each newly touched target at epoch_tick_start
        // with its previous value so there is zero step discontinuity at the epoch boundary.
        let mut smoothed: Vec<ControlPoint> = Vec::with_capacity(dedup.len() + 3);
        let mut anchored = [false; 3];
        for pt in dedup {
            let slot = target_slot(pt.target);
            if epoch_tick_start > 0 && !anchored[slot] {
                anchored[slot] = true;
                if let Some(prev_v) = last_auto_val[t][slot] {
                    if pt.tick == epoch_tick_start && (pt.value - prev_v).abs() > 1e-4 {
                        smoothed.push(ControlPoint {
                            tick: epoch_tick_start,
                            target: pt.target,
                            value: prev_v,
                        });
                        let ramp_tick = (epoch_tick_start + 240).min(total_ticks);
                        if ramp_tick > epoch_tick_start {
                            smoothed.push(ControlPoint {
                                tick: ramp_tick,
                                target: pt.target,
                                value: pt.value,
                            });
                            continue;
                        }
                    }
                }
            }
            smoothed.push(pt);
        }

        smoothed.sort_by_key(|p| (p.tick, target_slot(p.target)));

        let mut last_global_tick = score.tracks[t].automation.last().map_or(0, |p| p.tick);
        let mut last_target_tick: [Option<u32>; 3] = [None; 3];
        for p in &score.tracks[t].automation {
            last_target_tick[target_slot(p.target)] = Some(p.tick);
        }

        for mut pt in smoothed {
            let slot = target_slot(pt.target);
            if pt.tick < last_global_tick {
                pt.tick = last_global_tick;
            }
            if let Some(prev_t) = last_target_tick[slot] {
                if pt.tick <= prev_t {
                    if prev_t + 1 <= total_ticks {
                        pt.tick = prev_t + 1;
                    } else {
                        continue;
                    }
                }
            }
            if pt.tick <= total_ticks {
                last_global_tick = pt.tick;
                last_target_tick[slot] = Some(pt.tick);
                last_auto_val[t][slot] = Some(pt.value);
                score.tracks[t].automation.push(pt);
            }
        }
    }
}

fn seeded_motif(style: AfterglowStyle, rng: &mut Rng) -> Vec<i16> {
    let scale: &[i16] = match style {
        AfterglowStyle::Prism => &[0, 2, 3, 5, 7, 10, 12, 14, 15, 19],
        AfterglowStyle::Obsidian => &[0, 1, 3, 5, 7, 8, 10, 12, 13, 15],
        AfterglowStyle::Drift => &[0, 2, 3, 5, 7, 9, 10, 12, 14, 17],
        AfterglowStyle::Velvet => &[0, 2, 3, 5, 7, 10, 12, 14, 15, 17],
    };
    let a = scale[2 + rng.index(3)];
    let b = scale[4 + rng.index(3)];
    let c = scale[6 + rng.index(3)];
    let d = scale[3 + rng.index(3)];
    let e = scale[1 + rng.index(3)];
    vec![a, b, c, d, e]
}

fn choose_chord(
    act: u8,
    epoch: usize,
    last_chord: usize,
    base: u8,
    style: AfterglowStyle,
    weirdness: f32,
    listen_coupling: f32,
    reharm_target_pc: Option<u8>,
    is_coda: bool,
    rng: &mut Rng,
) -> (usize, bool) {
    if epoch == 0 || is_coda {
        return (0, false);
    }
    let spec = style_spec(style);
    let mut best_score = f32::NEG_INFINITY;
    let mut best_idx = 0usize;
    let mut used_reharm = false;

    for (idx, chord) in CHORDS.iter().enumerate() {
        if idx == last_chord {
            continue;
        }
        let jitter = 0.65 * rng.unit();
        let style_bias = if chord.dark {
            spec.darkness * 0.75
        } else {
            (1.0 - spec.darkness) * 0.55
        };
        let exotic_penalty = if chord.exotic {
            0.95 - 1.15 * weirdness
        } else {
            0.0
        };
        // Smooth voice leading distance from previous chord.
        let vl_dist = chord
            .tones
            .iter()
            .zip(CHORDS[last_chord].tones)
            .map(|(a, b)| (a - b).abs())
            .sum::<i16>() as f32;
        let act_bias = match act {
            1 => if matches!(idx, 0 | 1 | 2 | 4) { 0.45 } else { 0.0 },
            2 => if matches!(idx, 1 | 3 | 4 | 5) { 0.42 } else { 0.0 },
            3 => if matches!(idx, 2 | 3 | 6 | 7 | 8 | 9) { 0.35 } else { 0.0 },
            _ => if matches!(idx, 0 | 1 | 2 | 5) { 0.48 } else { 0.0 },
        };

        // Resonant Act III (and Act IV transition) reharmonization around discovered pitch!
        let mut reharm_bonus = 0.0f32;
        if listen_coupling > 0.0 {
            if let Some(target_pc) = reharm_target_pc {
                let chord_root_pc = (i32::from(base) + i32::from(chord.root_off)).rem_euclid(12);
                let interval = (i32::from(target_pc) - chord_root_pc).rem_euclid(12);
                // Frame the discovered acoustic pitch as a glowing 9th, 7th, 3rd, or 11th!
                let color_fit = match interval {
                    2 | 11 => 2.20,  // glowing 9th or maj7!
                    10 | 3 | 4 => 1.75, // lush 7th or 3rd!
                    5 | 7 => 1.15,   // open 11th or 5th
                    6 | 9 => 0.85 * weirdness, // #11 / 13 extension
                    _ => -0.35,
                };
                reharm_bonus = listen_coupling * color_fit;
            }
        }

        let score = jitter + style_bias + act_bias + reharm_bonus - 0.035 * vl_dist - exotic_penalty;
        if score > best_score {
            best_score = score;
            best_idx = idx;
            used_reharm = reharm_bonus > 0.55;
        }
    }

    (best_idx, used_reharm)
}

fn schedule_groove_bar(
    buf: &mut [Vec<Note>; SCORE_TRACKS],
    bar_tick: u32,
    bar_ticks: u32,
    act: u8,
    bar_in_act: u32,
    style: AfterglowStyle,
    swing: u32,
    is_coda: bool,
    total_ticks: u32,
    rng: &mut Rng,
) {
    if is_coda {
        // Gentle final breathing shimmer only.
        if bar_in_act == 0 {
            push_note(buf, T_HAT, bar_tick + PPQ, 120, 42, 0, 34.0, 0, 0, total_ticks);
        }
        return;
    }

    let beat = PPQ;
    let eighth = PPQ / 2;
    let sixteenth = PPQ / 4;

    match act {
        1 => {
            // Act I: Invitation & Glow — ultra-light distant pulse in second half of Act I only.
            if bar_in_act >= 2 {
                let mut pos = eighth;
                while pos < bar_ticks {
                    if rng.unit() < 0.34 {
                        push_note(
                            buf,
                            T_HAT,
                            bar_tick + pos,
                            72,
                            42,
                            0,
                            28.0 + 18.0 * rng.unit(),
                            0,
                            0,
                            total_ticks,
                        );
                    }
                    pos += beat;
                }
            }
        }
        2 => {
            // Act II: Groove #1 (Sculpted style-distinct entrance groove)
            match style {
                AfterglowStyle::Velvet => {
                    // Cavernous halftime: kick 0, 2.75 (or 3.5), snare on beat 3 (half-time!)
                    let kicks: &[u32] = if bar_in_act % 2 == 0 {
                        &[0, 2 * beat + 3 * sixteenth]
                    } else {
                        &[0, beat + eighth, 3 * beat + eighth]
                    };
                    for &k in kicks {
                        if k < bar_ticks {
                            let vel = if k == 0 { 116.0 } else { 96.0 };
                            push_note(buf, T_KICK, bar_tick + k, 220, 36, 0, vel, 0, 0, total_ticks);
                        }
                    }
                    if 2 * beat < bar_ticks {
                        push_note(buf, T_SNARE, bar_tick + 2 * beat, 220, 38, 0, 108.0, 0, 0, total_ticks);
                    }
                    if bar_in_act % 2 == 1 && 3 * beat + 3 * sixteenth < bar_ticks {
                        push_note(
                            buf,
                            T_SNARE,
                            bar_tick + 3 * beat + 3 * sixteenth,
                            110,
                            38,
                            0,
                            44.0,
                            0,
                            0,
                            total_ticks,
                        );
                    }
                }
                AfterglowStyle::Prism => {
                    // Skippy UKG 2-step bounce
                    for &k in &[0, 2 * beat + eighth, 3 * beat + 3 * sixteenth] {
                        if k < bar_ticks && (k == 0 || rng.unit() < 0.82) {
                            push_note(
                                buf,
                                T_KICK,
                                bar_tick + k,
                                180,
                                36,
                                0,
                                if k == 0 { 114.0 } else { 92.0 },
                                0,
                                0,
                                total_ticks,
                            );
                        }
                    }
                    for &s in &[beat, 3 * beat] {
                        if s < bar_ticks {
                            push_note(buf, T_SNARE, bar_tick + s, 165, 38, 0, 102.0, 0, 0, total_ticks);
                        }
                    }
                    for &g in &[beat + 3 * sixteenth + swing / 2, 3 * beat + 3 * sixteenth] {
                        if g < bar_ticks && rng.unit() < 0.65 {
                            push_note(buf, T_SNARE, bar_tick + g, 90, 38, 0, 48.0, 0, 0, total_ticks);
                        }
                    }
                }
                AfterglowStyle::Obsidian => {
                    // Monumental dark monolith stomp + cavernous GatedSnare on beat 3
                    for &k in &[0, beat + eighth, 2 * beat + 3 * sixteenth] {
                        if k < bar_ticks && (k != beat + eighth || bar_in_act % 2 == 1) {
                            push_note(buf, T_KICK, bar_tick + k, 260, 36, 0, 120.0, 0, 0, total_ticks);
                        }
                    }
                    if 2 * beat < bar_ticks {
                        push_note(buf, T_SNARE, bar_tick + 2 * beat, 280, 38, 0, 114.0, 0, 0, total_ticks);
                    }
                }
                AfterglowStyle::Drift => {
                    // Fluid 3+3+2 progressive chamber pulse
                    for &k in &[0, beat + eighth, 3 * beat] {
                        if k < bar_ticks {
                            push_note(
                                buf,
                                T_KICK,
                                bar_tick + k,
                                190,
                                36,
                                0,
                                if k == 0 { 108.0 } else { 88.0 },
                                0,
                                0,
                                total_ticks,
                            );
                        }
                    }
                    if 2 * beat < bar_ticks {
                        push_note(buf, T_SNARE, bar_tick + 2 * beat, 180, 38, 0, 94.0, 0, 0, total_ticks);
                    }
                }
            }
            // Sculpted hats for Groove #1
            let mut step = 0u32;
            while step * eighth < bar_ticks {
                let off = step * eighth + if step % 2 == 1 { swing } else { 0 };
                if off < bar_ticks && (step % 2 == 1 || rng.unit() < 0.52) {
                    let vel = if step % 2 == 1 {
                        62.0 + 22.0 * rng.unit()
                    } else {
                        36.0 + 18.0 * rng.unit()
                    };
                    push_note(buf, T_HAT, bar_tick + off, 78, 42, 0, vel, 0, 0, total_ticks);
                }
                step += 1;
            }
        }
        3 => {
            // Act III: Metamorphosis & Granular Float — kick/snare recede, but subtle
            // pulsing hat tension + soft rim/ghost heartbeat keeps momentum alive!
            let mut step = 0u32;
            while step * eighth < bar_ticks {
                let off = step * eighth + if step % 2 == 1 { swing / 2 } else { 0 };
                if off < bar_ticks && (step % 2 == 0 || rng.unit() < 0.40) {
                    let lift = (bar_in_act as f32 * 4.5).min(24.0);
                    let vel = 30.0 + lift + 14.0 * rng.unit();
                    push_note(buf, T_HAT, bar_tick + off, 66, 42, 0, vel, 0, 0, total_ticks);
                }
                step += 1;
            }
            // Soft muted heartbeat kick on even bars in late Act III to pull into Act IV
            if bar_in_act >= 2 && bar_in_act % 2 == 0 {
                push_note(buf, T_KICK, bar_tick, 180, 36, 0, 68.0, 0, 0, total_ticks);
            }
        }
        _ => {
            // Act IV: Distinct Kinetic Groove #2 (urgent, syncopated apotheosis!)
            match style {
                AfterglowStyle::Velvet => {
                    // Euphoric syncopated double-feel surge (distinct from Act II halftime!)
                    let kicks: &[u32] = if bar_in_act % 2 == 0 {
                        &[0, beat + eighth, 2 * beat + eighth, 3 * beat + sixteenth]
                    } else {
                        &[0, 3 * sixteenth, 2 * beat, 2 * beat + 3 * sixteenth, 3 * beat + eighth]
                    };
                    for &k in kicks {
                        if k < bar_ticks {
                            push_note(
                                buf,
                                T_KICK,
                                bar_tick + k,
                                200,
                                36,
                                0,
                                if k == 0 { 122.0 } else { 102.0 },
                                0,
                                0,
                                total_ticks,
                            );
                        }
                    }
                    // Snappy backbeat on 2 & 4 (vs halftime 3 in Act II!)
                    for &s in &[beat, 3 * beat] {
                        if s < bar_ticks {
                            push_note(buf, T_SNARE, bar_tick + s, 185, 38, 0, 112.0, 0, 0, total_ticks);
                        }
                    }
                    if bar_in_act % 2 == 1 && 3 * beat + 3 * sixteenth < bar_ticks {
                        push_note(
                            buf,
                            T_SNARE,
                            bar_tick + 3 * beat + 3 * sixteenth,
                            110,
                            38,
                            0,
                            64.0,
                            0,
                            0,
                            total_ticks,
                        );
                    }
                }
                AfterglowStyle::Prism => {
                    // Full euphoric UKG/hyperpop drive
                    for &k in &[0, beat, 2 * beat + eighth, 3 * beat + sixteenth] {
                        if k < bar_ticks {
                            push_note(buf, T_KICK, bar_tick + k, 175, 36, 0, 118.0, 0, 0, total_ticks);
                        }
                    }
                    for &s in &[beat, 3 * beat, 3 * beat + 3 * sixteenth] {
                        if s < bar_ticks {
                            let vel = if s == 3 * beat + 3 * sixteenth { 66.0 } else { 108.0 };
                            push_note(buf, T_SNARE, bar_tick + s, 160, 38, 0, vel, 0, 0, total_ticks);
                        }
                    }
                }
                AfterglowStyle::Obsidian => {
                    // Relentless industrial-cinematic climax: double kicks + backbeat GatedSnare on 2 & 4
                    for &k in &[0, 3 * sixteenth, 2 * beat, 2 * beat + eighth, 3 * beat + eighth] {
                        if k < bar_ticks {
                            push_note(buf, T_KICK, bar_tick + k, 230, 36, 0, 122.0, 0, 0, total_ticks);
                        }
                    }
                    for &s in &[beat, 3 * beat] {
                        if s < bar_ticks {
                            push_note(buf, T_SNARE, bar_tick + s, 260, 38, 0, 118.0, 0, 0, total_ticks);
                        }
                    }
                }
                AfterglowStyle::Drift => {
                    // Soaring return to 4/4 with driving polyrhythmic pulse
                    for &k in &[0, beat + eighth, 2 * beat + eighth, 3 * beat + eighth] {
                        if k < bar_ticks {
                            push_note(buf, T_KICK, bar_tick + k, 190, 36, 0, 115.0, 0, 0, total_ticks);
                        }
                    }
                    for &s in &[beat, 3 * beat] {
                        if s < bar_ticks {
                            push_note(buf, T_SNARE, bar_tick + s, 180, 38, 0, 106.0, 0, 0, total_ticks);
                        }
                    }
                }
            }
            // Crisp 16th-drive hats in Act IV
            let mut step = 0u32;
            while step * sixteenth < bar_ticks {
                let off = step * sixteenth + if step % 2 == 1 { swing / 2 } else { 0 };
                let hit = step % 2 == 0 || (step % 4 == 3 && rng.unit() < 0.72);
                if off < bar_ticks && hit {
                    let vel = if step % 4 == 2 {
                        78.0 + 18.0 * rng.unit()
                    } else if step % 2 == 0 {
                        50.0 + 18.0 * rng.unit()
                    } else {
                        38.0 + 16.0 * rng.unit()
                    };
                    push_note(buf, T_HAT, bar_tick + off, 68, 42, 0, vel, 0, 0, total_ticks);
                }
                step += 1;
            }
        }
    }
}

// ============================================================================
// Static Mix Control Mastering (when opts.desk == 0.0 && opts.space == 0.0)
// ============================================================================

fn render_static_mix_control(
    raw: &[Stereo],
    stems: &[Vec<Stereo>],
    names: &[String],
    roles: &[TrackRole],
    rate: u32,
    target_peak: f32,
) -> Result<(Vec<Stereo>, DeskReport)> {
    let frames = raw.len();
    let mut glue = MasterGlue::new(rate);
    let ceiling = target_peak.clamp(0.10, 0.99);
    let knee_start = ceiling * 0.88;
    let headroom = ceiling - knee_start;
    let lim_rel = (-1.0 / (0.085 * rate as f32)).exp();
    let mut lim_env = 0.0_f32;
    let fade = (rate as usize / 20).min(frames / 4).max(1);

    let mut master = vec![[0.0_f32; 2]; frames];
    let mut raw_peak = 0.0_f32;
    let mut master_peak = 0.0_f32;
    let mut master_sq = 0.0_f64;

    for i in 0..frames {
        let r = raw[i];
        require(r[0].is_finite() && r[1].is_finite(), "nonfinite raw sample")?;
        raw_peak = raw_peak.max(r[0].abs()).max(r[1].abs());

        let mut s = glue.process(r);
        let left = frames - 1 - i;
        if left < fade {
            let fg = left as f32 / fade as f32;
            s[0] *= fg;
            s[1] *= fg;
        }
        let inst = s[0].abs().max(s[1].abs());
        if inst > lim_env {
            lim_env = inst;
        } else {
            lim_env = inst + lim_rel * (lim_env - inst);
            if lim_env.abs() < 1e-20 {
                lim_env = 0.0;
            }
        }
        let lim_gain = if lim_env > knee_start {
            let excess = lim_env - knee_start;
            let target_env = knee_start + headroom * (excess / (excess + headroom));
            target_env / lim_env
        } else {
            1.0
        };
        s[0] *= lim_gain;
        s[1] *= lim_gain;
        if left == 0 {
            s = [0.0, 0.0];
        }
        require(
            s[0].is_finite() && s[1].is_finite() && s[0].abs() < 1.0 && s[1].abs() < 1.0,
            "static master exceeded bounds",
        )?;
        master[i] = s;
        master_peak = master_peak.max(s[0].abs()).max(s[1].abs());
        master_sq += 0.5 * (f64::from(s[0]) * f64::from(s[0]) + f64::from(s[1]) * f64::from(s[1]));
    }

    let mut tracks = Vec::with_capacity(stems.len());
    for ((stem, name), &role) in stems.iter().zip(names.iter()).zip(roles.iter()) {
        let sq: f64 = stem
            .iter()
            .map(|&[l, r]| 0.5 * (f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r)))
            .sum();
        tracks.push(TrackDeskTelemetry {
            name: name.clone(),
            role,
            avg_carve_db: 0.0,
            max_carve_db: 0.0,
            mean_azimuth_deg: 0.0,
            azimuth_travel_deg: 0.0,
            mean_distance_m: 1.20,
            output_rms: (sq / frames.max(1) as f64).sqrt() as f32,
        });
    }

    // Simple low-end correlation estimate on master
    let mut p_ll = 0.0_f64;
    let mut p_rr = 0.0_f64;
    let mut p_lr = 0.0_f64;
    let c_sub = 1.0 - (-std::f64::consts::TAU * 115.0 / f64::from(rate)).exp();
    let mut lp_l = 0.0_f64;
    let mut lp_r = 0.0_f64;
    for &[l, r] in &master {
        lp_l += c_sub * (f64::from(l) - lp_l);
        lp_r += c_sub * (f64::from(r) - lp_r);
        p_ll += lp_l * lp_l;
        p_rr += lp_r * lp_r;
        p_lr += lp_l * lp_r;
    }
    let denom = (p_ll * p_rr).sqrt();
    let mono_sub_corr = if denom > 1e-18 {
        (p_lr / denom).clamp(-1.0, 1.0) as f32
    } else {
        1.0
    };

    let report = DeskReport {
        rate,
        frames,
        raw_peak,
        master_peak,
        master_rms: (master_sq / frames.max(1) as f64).sqrt() as f32,
        mono_sub_corr,
        avg_repulsion_deg: 0.0,
        tracks,
    };

    Ok((master, report))
}

// ============================================================================
// Main Closed-Loop Causal Compositional Ecology Generator
// ============================================================================

/// Composes, synthesizes in causal 2-bar epochs with live acoustic feedback,
/// self-samples causally into Act III clouds and Act IV central hook, mixes
/// via the Autonomous Spectral Mixing Desk, and exports a verified bundle to `out`.
pub fn generate(out: &Path, opts: &AfterglowOptions) -> Result<AfterglowReport> {
    opts.validate()?;
    let spec = style_spec(opts.style);
    let rate = opts.rate;

    // Named deterministic RNG streams
    let stream = |key: u64| Rng::new(derive(opts.seed, &[0x4146_5445_5247_4c4f, key]));
    let mut form_rng = stream(0x464f_524d);
    let mut melody_rng = stream(0x4d45_4c4f);
    let mut scav_rng = stream(0x5343_4156);
    let mut groove_rng = stream(0x4752_4f4f);
    let mut bass_rng = stream(0x4241_5353);

    let root_midi = opts
        .root
        .unwrap_or(spec.root_pool[form_rng.index(spec.root_pool.len())]);
    // Normalize melodic/harmonic octave center near C3..B3 (48..59)
    let base = 48 + (i32::from(root_midi) - 48).rem_euclid(12) as u8;
    let tempo_us = (60_000_000.0 / spec.bpm).round() as u32;

    // 4-Act bar partition aligned to 2-bar epochs covering 0..opts.bars for any 8..=64 bars
    let snap_even = |x: u32| -> u32 { (x / 2) * 2 };
    let act1_end = snap_even(opts.bars / 4).max(2);
    let act2_end = snap_even(opts.bars / 2)
        .max(act1_end + 2)
        .min(snap_even(opts.bars - 4));
    let act3_end = snap_even((opts.bars * 3) / 4)
        .max(act2_end + 2)
        .min(snap_even(opts.bars - 2));
    let coda_start = if opts.bars >= 10 {
        (opts.bars - 2).max(act3_end + 1)
    } else {
        opts.bars - 1
    };

    // Optional Drift Act III odd-meter tension shift (bar-aligned conductor timing)
    let mut timing = Vec::new();
    let mut meter_shift = None;
    if opts.style == AfterglowStyle::Drift && opts.weirdness >= 0.45 && opts.bars >= 16 {
        let odd_meter = if opts.weirdness >= 0.70 { [7, 8] } else { [5, 4] };
        timing.push(TimingChange {
            bar: act2_end,
            tempo_us,
            meter: odd_meter,
        });
        timing.push(TimingChange {
            bar: act3_end,
            tempo_us,
            meter: [4, 4],
        });
        meter_shift = Some(odd_meter);
    }

    // Build sections partition covering 0..opts.bars
    let mut sections = vec![
        Section {
            start_bar: 0,
            bars: act1_end,
            kind: SectionKind::Intro,
        },
        Section {
            start_bar: act1_end,
            bars: act2_end - act1_end,
            kind: SectionKind::Peak,
        },
        Section {
            start_bar: act2_end,
            bars: act3_end - act2_end,
            kind: SectionKind::Break,
        },
    ];
    if coda_start > act3_end {
        sections.push(Section {
            start_bar: act3_end,
            bars: coda_start - act3_end,
            kind: SectionKind::Return,
        });
    }
    sections.push(Section {
        start_bar: coda_start,
        bars: opts.bars - coda_start,
        kind: SectionKind::Coda,
    });

    let mut genre: Genre = music::blend(spec.genre_spec, None)?;
    genre.bpm = spec.bpm;
    genre.space = opts.space;

    let motif = seeded_motif(opts.style, &mut melody_rng);
    let tracks = build_tracks(opts.style, opts);

    let mut score = Score {
        schema: 2,
        seed: opts.seed,
        bars: opts.bars,
        tempo_us,
        meter: [4, 4],
        timing,
        genre,
        creativity: opts.weirdness,
        root_midi,
        motif: motif.clone(),
        phrases: Vec::new(),
        sections,
        harmony: Vec::new(),
        master_glue: true,
        room: Some(Room {
            mode: RoomMode::Hall,
            decay_s: Some(3.8),
            damping_hz: Some(5600.0),
            low_cut_hz: Some(220.0),
            pre_delay_ms: 36,
        }),
        tracks,
    };

    // Exact bar tick & frame grid matching Score::frame and scripts/verify-bundle.py
    let bar_ticks_bounds = score.bar_boundaries();
    let total_ticks = score.total_ticks();
    let musical_frames = score.frame(total_ticks, rate);
    let total_frames = musical_frames + rate as usize * TAIL_SECONDS;

    // Continuous DSP states across all 2-bar epochs + 6s release tail
    let mut live_tracks: Vec<LiveTrackState> = score
        .tracks
        .iter()
        .map(|tr| LiveTrackState::new(tr, &score, rate))
        .collect();

    let root_hz = f64::from(Pitch { midi: base.saturating_sub(12), cents: 0 }.hz()).clamp(45.0, 165.0);
    let mut chamber = ModalChamber::new(
        rate,
        root_hz,
        opts.weirdness,
        derive(opts.seed, &[0x4146_4743_4841_4d42]),
    );

    // Full aligned stem buffers
    let mut track_stems: Vec<Vec<Stereo>> = (0..SCORE_TRACKS)
        .map(|_| vec![[0.0_f32; 2]; total_frames])
        .collect();
    let mut chamber_stem = vec![[0.0_f32; 2]; total_frames];
    let mut self_sample_stem = vec![[0.0_f32; 2]; total_frames];

    // Causal state carried across 2-bar epochs
    let mut kicks: Vec<usize> = Vec::new();
    let mut last_auto_val: [[Option<f32>; 3]; SCORE_TRACKS] = [[None; 3]; SCORE_TRACKS];
    let mut discoveries = DiscoveryPool::default();
    let mut epoch_traces = Vec::new();
    let mut last_chord = 0usize;
    let mut prev_congested = false;
    let mut congestion_events = 0usize;
    let mut reharmonized_epochs = 0usize;
    let mut act3_primary_pc: Option<u8> = None;

    // Self-sampling artifacts collected causally in Acts III and IV
    let mut total_cloud_regions = 0usize;
    let mut total_cloud_grains = 0usize;
    let mut total_hook_slices = 0usize;
    let mut clouds_rendered = false;
    let mut hook_rendered = false;
    let mut promoted_hook: Option<PromotedHook> = None;

    // Build 2-bar epoch list covering 0..opts.bars
    let mut epoch_bars: Vec<(u32, u32)> = Vec::new();
    let mut b_cur = 0u32;
    while b_cur < opts.bars {
        let b_next = (b_cur + 2).min(opts.bars);
        epoch_bars.push((b_cur, b_next));
        b_cur = b_next;
    }

    let mut staged_notes: [Vec<Note>; SCORE_TRACKS] = std::array::from_fn(|_| Vec::new());
    let mut staged_auto: [Vec<ControlPoint>; SCORE_TRACKS] = std::array::from_fn(|_| Vec::new());

    for (epoch_idx, &(b_start, b_end)) in epoch_bars.iter().enumerate() {
        let ep_tick_start = bar_ticks_bounds[b_start as usize];
        let ep_tick_end = bar_ticks_bounds[b_end as usize];
        let ep_dur_ticks = ep_tick_end - ep_tick_start;
        let ep_frame_start = score.frame(ep_tick_start, rate);
        let ep_frame_end = score.frame(ep_tick_end, rate);

        let act: u8 = if b_start < act1_end {
            1
        } else if b_start < act2_end {
            2
        } else if b_start < act3_end {
            3
        } else {
            4
        };
        let is_coda = b_start >= coda_start;

        // Latch primary acoustic discovery upon entering Act III (strictly from Acts I-II audio!)
        if act == 3 && act3_primary_pc.is_none() && opts.listen_coupling > 0.0 {
            if let Some(primary) = discoveries.primary() {
                act3_primary_pc = Some(primary.adopted_midi % 12);
            }
        }

        // ---- 1. HARMONY & LOOM (with causal congestion opening & Act III reharmonization) ----
        let reharm_pc = if act >= 3 && !is_coda {
            act3_primary_pc
        } else {
            None
        };
        let (chord_idx, reharmonized) = choose_chord(
            act,
            epoch_idx,
            last_chord,
            base,
            opts.style,
            opts.weirdness,
            opts.listen_coupling,
            reharm_pc,
            is_coda,
            &mut form_rng,
        );
        last_chord = chord_idx;
        if reharmonized {
            reharmonized_epochs += 1;
        }
        let chord = CHORDS[chord_idx];
        let chord_root = pitch_off(base, chord.root_off);
        let mut voicing = chord.tones.map(|t| pitch_off(base, t));

        // Causal low-mid congestion relief: open upper voicing +12 st and brighten Tone!
        let voicing_opened = prev_congested && opts.listen_coupling > 0.0 && !is_coda;
        if voicing_opened {
            voicing[2] = clamp_midi(i32::from(voicing[2]) + 12);
            voicing[3] = clamp_midi(i32::from(voicing[3]) + 12);
        }

        score.harmony.push(Harmony {
            tick: ep_tick_start,
            duration: ep_dur_ticks,
            root: chord_root,
            function: chord.name.into(),
            voicing,
        });

        // Loom Glass + Loom Pad lush sustained chords across the 2-bar epoch
        let glass_dur = ep_dur_ticks.saturating_sub(96).max(PPQ);
        let glass_vel = match act {
            1 => 84.0,
            2 => 88.0,
            3 => 78.0,
            _ if is_coda => 72.0,
            _ => 92.0,
        };
        for (vi, &midi) in voicing.iter().enumerate() {
            let spread = (vi as u32) * 32;
            push_note(
                &mut staged_notes,
                T_GLASS,
                ep_tick_start + spread,
                glass_dur.saturating_sub(spread).max(PPQ / 2),
                midi,
                0,
                glass_vel - (vi as f32) * 3.0,
                0,
                0,
                total_ticks,
            );
        }
        // Loom Pad: floating upper common-tone / 9th-5th halo
        for (pi, &midi) in [voicing[1], voicing[3]].iter().enumerate() {
            let pad_midi = clamp_midi(i32::from(midi) + if act == 3 || act == 4 { 12 } else { 0 });
            push_note(
                &mut staged_notes,
                T_PAD,
                ep_tick_start + (pi as u32) * 48,
                ep_dur_ticks.saturating_sub(64).max(PPQ),
                pad_midi,
                0,
                if is_coda { 64.0 } else { 76.0 - (pi as f32) * 4.0 },
                0,
                0,
                total_ticks,
            );
        }

        // Loom & Cantor expressive automation for this epoch
        let act_open: f32 = match act {
            1 => 0.44,
            2 => 0.62,
            3 => 0.50,
            _ if is_coda => 0.36,
            _ => 0.78,
        };
        let glass_tone = (act_open + if voicing_opened { 0.14 } else { 0.0 }).clamp(0.18, 0.94);
        let glass_gain = if is_coda {
            0.52
        } else if voicing_opened {
            0.76
        } else if act == 3 {
            0.72
        } else {
            0.88
        };
        push_auto(&mut staged_auto, T_GLASS, ep_tick_start, ControlTarget::Tone, glass_tone, total_ticks);
        push_auto(&mut staged_auto, T_GLASS, ep_tick_start, ControlTarget::Motion, 0.45 + 0.32 * act_open, total_ticks);
        push_auto(&mut staged_auto, T_GLASS, ep_tick_start, ControlTarget::Gain, glass_gain, total_ticks);
        push_auto(&mut staged_auto, T_PAD, ep_tick_start, ControlTarget::Tone, (act_open * 0.85).clamp(0.20, 0.88), total_ticks);
        push_auto(&mut staged_auto, T_CANTOR, ep_tick_start, ControlTarget::Tone, (0.38 + 0.44 * act_open).clamp(0.22, 0.92), total_ticks);
        push_auto(&mut staged_auto, T_CANTOR, ep_tick_start, ControlTarget::Motion, 0.38 + 0.35 * opts.sustain, total_ticks);

        // ---- 2. CANTOR LEAD + TOUCH (Lyrical, breathing, sustained vocal phrasing) ----
        let mut cantor_epoch_hz: Vec<f32> = Vec::new();
        let mut cantor_last_end = ep_tick_start;
        if !is_coda {
            let phrase_steps: &[(u32, usize, f32)] = match act {
                1 => &[
                    // Act I: Lingering 3-note invitation leaving spacious listening tail in bar 2!
                    (0, 0, 1.35),
                    (PPQ + PPQ / 2, 1, 1.15),
                    (2 * PPQ + PPQ / 2, 2, 2.20),
                ],
                2 => &[
                    // Act II: Expressive call & sustained landing with breathing gap for Scavenger
                    (0, 0, 0.95),
                    (PPQ, 2, 0.85),
                    (2 * PPQ, 1, 1.40),
                    (3 * PPQ + PPQ / 2, 3, 2.15),
                ],
                3 => &[
                    // Act III: Delicate fragmented upper floating vocalizations over granular clouds
                    (PPQ / 2, 2, 1.80),
                    (3 * PPQ, 4, 2.30),
                ],
                _ => &[
                    // Act IV: Sparse joyful counterpoint weaving around the soaring Self-Sampled Hook!
                    (PPQ / 2, 2, 1.45),
                    (4 * PPQ + PPQ / 2, 0, 1.90),
                ],
            };
            let mut prev_midi: Option<i16> = None;
            for (ni, &(offset, m_idx, hold_beats)) in phrase_steps.iter().enumerate() {
                let tick = ep_tick_start + offset;
                if tick + PPQ / 2 >= ep_tick_end {
                    break;
                }
                let raw_step = motif[m_idx % motif.len()];
                let octave_lift: i16 = if act == 3 { 12 } else if act == 4 { 12 } else { 12 };
                // Gentle variation on odd epochs while keeping recognizable lyrical theme
                let var_shift: i16 = if epoch_idx % 2 == 1 && ni == phrase_steps.len() - 1 {
                    let chord_top = i16::from(voicing[3]) - i16::from(base);
                    chord_top - raw_step
                } else {
                    0
                };
                let midi = pitch_off(base, raw_step + octave_lift + var_shift);
                let dur_beats = hold_beats * (0.62 + 0.68 * opts.sustain);
                let max_slot = if ni + 1 < phrase_steps.len() {
                    (phrase_steps[ni + 1].0.saturating_sub(offset)).saturating_sub(80)
                } else {
                    // Leave a genuine acoustic breathing gap before epoch end!
                    ep_tick_end.saturating_sub(tick).saturating_sub(PPQ / 2)
                };
                let dur = ((dur_beats * PPQ as f32) as u32)
                    .min(max_slot.max(PPQ / 2))
                    .min(ep_tick_end.saturating_sub(tick));
                if dur < PPQ / 4 {
                    continue;
                }
                let glide_cents = prev_midi.map_or(-35, |pm| {
                    ((pm - i16::from(midi)) * 100).clamp(-300, 300)
                });
                let vel = match ni {
                    0 => 94.0,
                    1 => 84.0,
                    _ => 102.0,
                };
                push_note(
                    &mut staged_notes,
                    T_CANTOR,
                    tick,
                    dur,
                    midi,
                    0,
                    vel,
                    glide_cents,
                    if ni == 0 { 65 } else { 95 },
                    total_ticks,
                );
                cantor_epoch_hz.push(Pitch { midi, cents: 0 }.hz());
                cantor_last_end = cantor_last_end.max(tick + dur);

                // Tactile PrismPluck / AirChoir touch kiss on phrase peaks & accented arrivals
                if ni == 0 || vel >= 98.0 {
                    let touch_midi = clamp_midi(i32::from(midi) + if opts.style == AfterglowStyle::Prism { 12 } else { 0 });
                    push_note(
                        &mut staged_notes,
                        T_TOUCH,
                        tick,
                        (dur / 2).clamp(PPQ / 3, PPQ + PPQ / 2),
                        touch_midi,
                        0,
                        vel * 0.78,
                        0,
                        0,
                        total_ticks,
                    );
                }
                prev_midi = Some(i16::from(midi));
            }
        }

        // ---- 3. SCAVENGER REPLIES (Real Acoustic Discoveries vs Matched Control!) ----
        // Enters from epoch 1 onward inside Cantor's breathing gaps!
        if epoch_idx >= 1 {
            let reply_start = (cantor_last_end + PPQ / 4)
                .max(ep_tick_start + ep_dur_ticks / 2)
                .min(ep_tick_end.saturating_sub(PPQ));
            if opts.listen_coupling > 0.0 {
                if let Some(disc) = discoveries.latest().cloned() {
                    let reply_notes = if is_coda {
                        // One final delicate coda whisper of the #1 discovered resonance!
                        let primary = discoveries.primary().cloned().unwrap_or(disc.clone());
                        vec![(ep_tick_start + PPQ, PPQ * 2, primary.adopted_midi, primary.adopted_cents, 68.0)]
                    } else if act == 4 {
                        // Joyful counterpoint sparkle using top 2 discovered pitches
                        let top = discoveries.top_distinct(2);
                        let second = top.get(1).unwrap_or(&disc);
                        vec![
                            (ep_tick_start + PPQ + PPQ / 2, PPQ, disc.adopted_midi, disc.adopted_cents, 88.0),
                            (ep_tick_start + 3 * PPQ, PPQ + PPQ / 2, second.adopted_midi, second.adopted_cents, 94.0),
                            (reply_start, PPQ + PPQ / 4, clamp_midi(i32::from(disc.adopted_midi) + 12), disc.adopted_cents, 82.0),
                        ]
                    } else {
                        // Act I late / Act II / Act III: Answer real tail peak in breathing gaps!
                        let alt_step = if scav_rng.unit() < 0.55 { 7 } else { 12 };
                        let second_midi = clamp_midi(i32::from(disc.adopted_midi) + alt_step);
                        vec![
                            (reply_start, PPQ, disc.adopted_midi, disc.adopted_cents, 90.0),
                            (reply_start + PPQ / 2 + PPQ / 4, PPQ + PPQ / 2, second_midi, disc.adopted_cents, 82.0),
                        ]
                    };
                    for (rt, rdur, rmidi, rc, rvel) in reply_notes {
                        if rt < ep_tick_end {
                            push_note(
                                &mut staged_notes,
                                T_SCAV,
                                rt,
                                rdur.min(ep_tick_end - rt),
                                rmidi,
                                rc,
                                rvel,
                                0,
                                0,
                                total_ticks,
                            );
                            // Shimmering opposite-side Orbit / Cascade spectral echo
                            let echo_t = rt + PPQ / 2;
                            if echo_t + PPQ / 3 < ep_tick_end {
                                push_note(
                                    &mut staged_notes,
                                    T_ORBIT,
                                    echo_t,
                                    (rdur + PPQ / 2).min(ep_tick_end - echo_t),
                                    clamp_midi(i32::from(rmidi) + if rmidi < 78 { 12 } else { 0 }),
                                    rc,
                                    rvel * 0.72,
                                    0,
                                    0,
                                    total_ticks,
                                );
                            }
                        }
                    }
                }
            } else {
                // STRICT MATCHED CONTROL (listen_coupling == 0.0): static symbolic tonic/fifth replies
                let static_a = pitch_off(base, 12);
                let static_b = pitch_off(base, 19);
                if is_coda {
                    push_note(
                        &mut staged_notes,
                        T_SCAV,
                        ep_tick_start + PPQ,
                        (PPQ * 2).min(ep_tick_end - (ep_tick_start + PPQ)),
                        static_a,
                        0,
                        68.0,
                        0,
                        0,
                        total_ticks,
                    );
                } else {
                    push_note(
                        &mut staged_notes,
                        T_SCAV,
                        reply_start,
                        PPQ.min(ep_tick_end - reply_start),
                        static_a,
                        0,
                        86.0,
                        0,
                        0,
                        total_ticks,
                    );
                    let t2 = reply_start + PPQ / 2 + PPQ / 4;
                    if t2 < ep_tick_end {
                        push_note(
                            &mut staged_notes,
                            T_SCAV,
                            t2,
                            (PPQ + PPQ / 2).min(ep_tick_end - t2),
                            static_b,
                            0,
                            78.0,
                            0,
                            0,
                            total_ticks,
                        );
                        let et = t2 + PPQ / 2;
                        if et + PPQ / 4 < ep_tick_end {
                            push_note(
                                &mut staged_notes,
                                T_ORBIT,
                                et,
                                PPQ.min(ep_tick_end - et),
                                static_b,
                                0,
                                64.0,
                                0,
                                0,
                                total_ticks,
                            );
                        }
                    }
                }
            }
        }

        // ---- 4. ANCHOR BASS, TRANSITIONS (SubBoom / Riser / Crash) & GROOVE ----
        let bass_midi = clamp_midi(i32::from(chord_root) - 12);
        if is_coda {
            // Warm receding tonic pedal on first coda bar
            push_note(
                &mut staged_notes,
                T_BASS,
                ep_tick_start,
                (ep_dur_ticks / 2).max(PPQ),
                bass_midi,
                0,
                72.0,
                0,
                0,
                total_ticks,
            );
        } else {
            for b in b_start..b_end {
                let bt = bar_ticks_bounds[b as usize];
                let blen = bar_ticks_bounds[b as usize + 1] - bt;
                let bar_in_act = match act {
                    1 => b,
                    2 => b - act1_end,
                    3 => b - act2_end,
                    _ => b - act3_end,
                };

                // Anchor bass patterns by style & act
                match (act, opts.style) {
                    (1, _) => {
                        if b == b_start {
                            push_note(
                                &mut staged_notes,
                                T_BASS,
                                bt,
                                ep_dur_ticks.saturating_sub(140).max(PPQ),
                                bass_midi,
                                0,
                                84.0,
                                -120,
                                150,
                                total_ticks,
                            );
                        }
                    }
                    (3, _) => {
                        if b == b_start {
                            push_note(
                                &mut staged_notes,
                                T_BASS,
                                bt,
                                ep_dur_ticks.saturating_sub(180).max(PPQ),
                                bass_midi,
                                0,
                                80.0,
                                0,
                                0,
                                total_ticks,
                            );
                        }
                    }
                    (_, AfterglowStyle::Prism) => {
                        // Bouncy syncopated UKG/hyperpop PulseBass
                        let pattern: &[(u32, i16, u32)] = &[
                            (0, 0, PPQ / 2 + PPQ / 4),
                            (PPQ + PPQ / 2, 12, PPQ / 2),
                            (2 * PPQ + PPQ / 2, 0, PPQ / 2 + PPQ / 4),
                            (3 * PPQ + PPQ / 2, 7, PPQ / 2 - 40),
                        ];
                        for &(off, semi, d) in pattern {
                            if off < blen {
                                push_note(
                                    &mut staged_notes,
                                    T_BASS,
                                    bt + off,
                                    d.min(blen - off),
                                    clamp_midi(i32::from(bass_midi) + i32::from(semi)),
                                    0,
                                    if act == 4 { 104.0 } else { 96.0 },
                                    0,
                                    0,
                                    total_ticks,
                                );
                            }
                        }
                    }
                    _ => {
                        // Warm gliding Reese bass with syncopated push in Act IV
                        let split = act == 4 || bass_rng.unit() < 0.50;
                        if split && blen >= 3 * PPQ {
                            let first_dur = 2 * PPQ + PPQ / 4;
                            push_note(
                                &mut staged_notes,
                                T_BASS,
                                bt,
                                first_dur,
                                bass_midi,
                                0,
                                if act == 4 { 106.0 } else { 98.0 },
                                -140,
                                130,
                                total_ticks,
                            );
                            let second_off = 2 * PPQ + PPQ / 2;
                            let oct_jump = if act == 4 && bar_in_act % 2 == 1 { 12 } else { 0 };
                            push_note(
                                &mut staged_notes,
                                T_BASS,
                                bt + second_off,
                                blen.saturating_sub(second_off + 96).max(PPQ / 2),
                                clamp_midi(i32::from(bass_midi) + oct_jump),
                                0,
                                96.0,
                                if oct_jump > 0 { -1200 } else { -80 },
                                110,
                                total_ticks,
                            );
                        } else {
                            push_note(
                                &mut staged_notes,
                                T_BASS,
                                bt,
                                blen.saturating_sub(120).max(PPQ),
                                bass_midi,
                                0,
                                98.0,
                                -100,
                                140,
                                total_ticks,
                            );
                        }
                    }
                }

                // Drums / Groove
                schedule_groove_bar(
                    &mut staged_notes,
                    bt,
                    blen,
                    act,
                    bar_in_act,
                    opts.style,
                    spec.swing_ticks,
                    b >= coda_start,
                    total_ticks,
                    &mut groove_rng,
                );
            }
        }

        // Transitions: SubBoom impacts, Riser sweeps, and Crash arrivals
        if b_start == 0 {
            push_note(&mut staged_notes, T_SUB, ep_tick_start, PPQ * 2, bass_midi, 0, 82.0, 0, 0, total_ticks);
        }
        if b_end == act1_end || b_end == act3_end {
            // Rising anticipation across the epoch right before Act II and Act IV drops!
            let riser_start = ep_tick_start + ep_dur_ticks / 4;
            let riser_dur = ep_tick_end.saturating_sub(riser_start + 80);
            if riser_dur >= PPQ {
                push_note(
                    &mut staged_notes,
                    T_RISER,
                    riser_start,
                    riser_dur,
                    pitch_off(base, 12),
                    0,
                    if b_end == act3_end { 104.0 } else { 86.0 },
                    0,
                    0,
                    total_ticks,
                );
            }
        }
        if b_start == act1_end {
            push_note(&mut staged_notes, T_SUB, ep_tick_start, PPQ * 2, bass_midi, 0, 108.0, 0, 0, total_ticks);
            push_note(&mut staged_notes, T_CRASH, ep_tick_start, PPQ * 3, 49, 0, 86.0, 0, 0, total_ticks);
        }
        if b_start == act3_end {
            // Big apotheosis drop impact!
            push_note(&mut staged_notes, T_SUB, ep_tick_start, PPQ * 3, bass_midi, 0, 118.0, 0, 0, total_ticks);
            push_note(&mut staged_notes, T_CRASH, ep_tick_start, PPQ * 4, 49, 0, 106.0, 0, 0, total_ticks);
        } else if act == 4 && !is_coda && (b_start - act3_end) % 4 == 0 && b_start > act3_end {
            push_note(&mut staged_notes, T_SUB, ep_tick_start, PPQ * 2, bass_midi, 0, 96.0, 0, 0, total_ticks);
        }

        // ---- 5. COMMIT EPOCH EVENTS & SYNTHESIZE REAL AUDIO CONTINUOUSLY ----
        let prev_note_lens: [usize; SCORE_TRACKS] =
            std::array::from_fn(|t| score.tracks[t].notes.len());
        let prev_auto_lens: [usize; SCORE_TRACKS] =
            std::array::from_fn(|t| score.tracks[t].automation.len());

        commit_epoch_events(
            &mut score,
            &mut staged_notes,
            &mut staged_auto,
            ep_tick_start,
            &mut last_auto_val,
        );

        // Update causal sidechain kick list with newly committed kicks/sub-booms in this epoch
        let mut new_kicks = Vec::new();
        for t in [T_KICK, T_SUB] {
            for note in &score.tracks[t].notes[prev_note_lens[t]..] {
                new_kicks.push(score.frame(note.tick, rate));
            }
        }
        if !new_kicks.is_empty() {
            kicks.extend(new_kicks);
            kicks.sort_unstable();
            kicks.dedup();
        }

        // Ingest newly committed events and render exact epoch span [ep_frame_start, ep_frame_end)
        for t in 0..SCORE_TRACKS {
            live_tracks[t].ingest_events(&score, t, prev_note_lens[t], prev_auto_lens[t]);
            live_tracks[t].process_span(
                ep_frame_start,
                &mut track_stems[t][ep_frame_start..ep_frame_end],
                &kicks,
            );
        }

        // Feed harmonic/melodic stems into continuous ModalChamber
        let ep_len = ep_frame_end - ep_frame_start;
        let mut chamber_in = vec![[0.0_f32; 2]; ep_len];
        const CHAMBER_SENDS: [(usize, f32); 6] = [
            (T_CANTOR, 0.46),
            (T_TOUCH, 0.34),
            (T_SCAV, 0.44),
            (T_ORBIT, 0.36),
            (T_GLASS, 0.36),
            (T_PAD, 0.30),
        ];
        for (ti, gain) in CHAMBER_SENDS {
            let src = &track_stems[ti][ep_frame_start..ep_frame_end];
            for (dst, &[l, r]) in chamber_in.iter_mut().zip(src.iter()) {
                dst[0] += l * gain;
                dst[1] += r * gain;
            }
        }
        let mut chamber_raw = vec![[0.0_f32; 2]; ep_len];
        chamber.process_block(&chamber_in, &mut chamber_raw);
        let chamber_level = 0.44 * opts.chamber;
        for (dst, &[l, r]) in chamber_stem[ep_frame_start..ep_frame_end]
            .iter_mut()
            .zip(chamber_raw.iter())
        {
            dst[0] = l * chamber_level;
            dst[1] = r * chamber_level;
        }

        // ---- 6. STRICTLY CAUSAL SELF-SAMPLING AT ACT III & ACT IV BOUNDARIES ----
        // Act III granular shimmer clouds (reading strictly from Acts I-II: < act2_end_frame)
        if !clouds_rendered && b_start >= act2_end {
            clouds_rendered = true;
            let past_end = ep_frame_start; // exact start of Act III
            let act3_end_frame = score.frame(bar_ticks_bounds[act3_end as usize], rate);
            if past_end >= 2048 && act3_end_frame > ep_frame_start + 512 {
                let mut cloud_src = vec![[0.0_f32; 2]; past_end];
                for i in 0..past_end {
                    cloud_src[i][0] = 0.58 * track_stems[T_CANTOR][i][0]
                        + 0.28 * track_stems[T_TOUCH][i][0]
                        + 0.34 * track_stems[T_GLASS][i][0];
                    cloud_src[i][1] = 0.58 * track_stems[T_CANTOR][i][1]
                        + 0.28 * track_stems[T_TOUCH][i][1]
                        + 0.34 * track_stems[T_GLASS][i][1];
                }
                let src_win = ((1.20 * rate as f32) as usize)
                    .min(past_end / 2)
                    .max(1024)
                    .min(past_end);
                let (s0, s1) = sampler::find_richest_sustain(&cloud_src, 0, past_end, src_win)
                    .unwrap_or((past_end.saturating_sub(src_win), past_end));
                let mid_frame = ep_frame_start + (act3_end_frame - ep_frame_start) / 2;
                let shift_st = if opts.listen_coupling > 0.0 {
                    discoveries
                        .primary()
                        .map_or(0.0, |d| {
                            let pc = (i32::from(d.adopted_midi) - i32::from(base)).rem_euclid(12);
                            if pc > 6 { (pc - 12) as f32 } else { pc as f32 }
                        })
                        .clamp(-5.0, 7.0)
                } else {
                    0.0
                };
                let intensity = 0.30 + 0.20 * opts.space;
                let mut regions = Vec::new();
                if mid_frame > ep_frame_start + 256 {
                    regions.push(CloudRegion {
                        source_start: s0,
                        source_end: s1,
                        dest_start: ep_frame_start,
                        dest_end: mid_frame,
                        shift_semitones: shift_st * 0.25,
                        weirdness: opts.weirdness,
                        intensity,
                        before_drop: false,
                    });
                }
                if act3_end_frame > mid_frame + 256 {
                    regions.push(CloudRegion {
                        source_start: s0,
                        source_end: s1,
                        dest_start: mid_frame,
                        dest_end: act3_end_frame,
                        shift_semitones: 0.0,
                        weirdness: opts.weirdness,
                        intensity: intensity * 1.18,
                        before_drop: true,
                    });
                }
                let grains = sampler::render_causal_clouds(
                    &cloud_src,
                    &regions,
                    rate,
                    derive(opts.seed, &[0x434c_4f55_4453]),
                    &mut self_sample_stem,
                )?;
                total_cloud_regions += regions.len();
                total_cloud_grains += grains;
            }
        }

        // Act IV Apotheosis Central Hook (strictly causal from Acts I-II audio!)
        if !hook_rendered && b_start >= act3_end && coda_start > act3_end {
            hook_rendered = true;
            let act2_end_frame = score.frame(bar_ticks_bounds[act2_end as usize], rate);
            let past_limit = act2_end_frame.min(ep_frame_start);
            if past_limit >= 2048 {
                let mut hook_src = vec![[0.0_f32; 2]; past_limit];
                for i in 0..past_limit {
                    hook_src[i][0] = 0.72 * track_stems[T_CANTOR][i][0]
                        + 0.28 * track_stems[T_TOUCH][i][0]
                        + 0.20 * track_stems[T_GLASS][i][0];
                    hook_src[i][1] = 0.72 * track_stems[T_CANTOR][i][1]
                        + 0.28 * track_stems[T_TOUCH][i][1]
                        + 0.20 * track_stems[T_GLASS][i][1];
                }
                let win_frames = ((0.65 * rate as f32) as usize)
                    .min(past_limit / 3)
                    .max(1024)
                    .min(past_limit);
                let (h_start, h_end) =
                    sampler::find_richest_sustain(&hook_src, 0, past_limit, win_frames)
                        .unwrap_or((past_limit.saturating_sub(win_frames), past_limit));

                // Measure true fundamental pitch of chosen source slice via real FFT!
                let src_obs = desk::analyze_tail_spectrum(
                    &hook_src[h_start..h_end],
                    rate,
                    &[],
                    120.0,
                    1400.0,
                );
                let fallback_hz = Pitch {
                    midi: pitch_off(base, 12),
                    cents: 0,
                }
                .hz();
                let source_hz = src_obs
                    .peaks
                    .first()
                    .map_or(fallback_hz, |p| p.hz.clamp(120.0, 1400.0));

                // Build soaring 2-bar syncopated hook melody from discovered pitches vs control
                let (hook_mode, hook_pitches): (String, Vec<(u8, i16, Option<usize>)>) =
                    if opts.listen_coupling > 0.0 && !discoveries.items.is_empty() {
                        let top = discoveries.top_distinct(4);
                        let mut seq = Vec::with_capacity(6);
                        for k in 0..6 {
                            let d = &top[k % top.len()];
                            let lift = if k == 3 { 12 } else { 0 };
                            let m = fold_midi_register(
                                i32::from(d.adopted_midi) + lift,
                                i32::from(base) + 12,
                                i32::from(base) + 33,
                            );
                            seq.push((m, d.adopted_cents, Some(d.epoch)));
                        }
                        ("discovered_acoustic".to_owned(), seq)
                    } else {
                        let mut seq = Vec::with_capacity(6);
                        for k in 0..6 {
                            let m = pitch_off(base, 12 + motif[k % motif.len()]);
                            seq.push((m, 0, None));
                        }
                        ("seeded_motif_control".to_owned(), seq)
                    };

                // Syncopated 2-bar hook rhythm (beats within 2-bar cycle)
                const HOOK_PATTERN: [(f32, f32, f32, f32); 6] = [
                    (0.0, 1.25, -0.14, -1.0),
                    (1.5, 0.90, 0.16, 0.5),
                    (2.5, 1.35, -0.10, -0.8),
                    (4.0, 1.20, 0.18, -1.5),
                    (5.5, 0.95, -0.18, 0.6),
                    (6.5, 1.30, 0.08, -0.5),
                ];

                let mut slices = Vec::new();
                let mut promoted_notes = Vec::new();
                let mut cycle_bar = act3_end;
                while cycle_bar < coda_start {
                    let cyc_tick = bar_ticks_bounds[cycle_bar as usize];
                    let cyc_end_bar = (cycle_bar + 2).min(coda_start);
                    let cyc_end_tick = bar_ticks_bounds[cyc_end_bar as usize];
                    let is_first_cycle = cycle_bar == act3_end;

                    for (idx, &(beat_off, dur_beats, pan_pos, scoop)) in
                        HOOK_PATTERN.iter().enumerate()
                    {
                        let n_tick = cyc_tick + (beat_off * PPQ as f32).round() as u32;
                        if n_tick >= cyc_end_tick {
                            break;
                        }
                        let n_end = (n_tick + (dur_beats * PPQ as f32).round() as u32)
                            .min(cyc_end_tick);
                        let d_start = score.frame(n_tick, rate);
                        let d_end = score.frame(n_end, rate).min(total_frames);
                        if d_start < h_end || d_end <= d_start + 16 {
                            continue;
                        }
                        let (midi, cents, src_ep) = hook_pitches[idx % hook_pitches.len()];
                        let target_hz = Pitch { midi, cents }.hz();
                        if is_first_cycle {
                            promoted_notes.push(PromotedHookNote {
                                bar_offset_beats: beat_off,
                                midi,
                                cents,
                                target_hz,
                                from_discovery_epoch: src_ep,
                            });
                        }
                        slices.push(HookSlice {
                            source_start: h_start,
                            source_end: h_end,
                            source_hz,
                            dest_start: d_start,
                            dest_frames: d_end - d_start,
                            target_hz,
                            pan: pan_pos,
                            level: 0.56,
                            scoop_semitones: scoop,
                        });
                    }
                    cycle_bar += 2;
                }

                let rendered =
                    sampler::render_causal_hook(&hook_src, &slices, rate, &mut self_sample_stem)?;
                total_hook_slices += rendered;
                promoted_hook = Some(PromotedHook {
                    mode: hook_mode,
                    source_start: h_start,
                    source_end: h_end,
                    source_hz,
                    first_dest_frame: slices.first().map_or(ep_frame_start, |s| s.dest_start),
                    slice_count: rendered,
                    notes: promoted_notes,
                });
            }
        }

        // ---- 7. LISTEN TO REAL SYNTHESIZED EPOCH TAIL (Closed-Loop Observation!) ----
        let tail_frames = ((1.25 * rate as f32) as usize).min(ep_len).max(1);
        let tail_start = ep_frame_end - tail_frames;
        let mut tail_audio = vec![[0.0_f32; 2]; tail_frames];
        for i in 0..tail_frames {
            let idx = tail_start + i;
            if opts.chamber > 0.0 {
                tail_audio[i][0] = 0.78 * chamber_stem[idx][0]
                    + 0.14 * track_stems[T_GLASS][idx][0]
                    + 0.10 * track_stems[T_PAD][idx][0]
                    + 0.08 * track_stems[T_CANTOR][idx][0];
                tail_audio[i][1] = 0.78 * chamber_stem[idx][1]
                    + 0.14 * track_stems[T_GLASS][idx][1]
                    + 0.10 * track_stems[T_PAD][idx][1]
                    + 0.08 * track_stems[T_CANTOR][idx][1];
            } else {
                tail_audio[i][0] = 0.54 * track_stems[T_GLASS][idx][0]
                    + 0.30 * track_stems[T_PAD][idx][0]
                    + 0.24 * track_stems[T_CANTOR][idx][0];
                tail_audio[i][1] = 0.54 * track_stems[T_GLASS][idx][1]
                    + 0.30 * track_stems[T_PAD][idx][1]
                    + 0.24 * track_stems[T_CANTOR][idx][1];
            }
        }

        let obs = desk::analyze_tail_spectrum(&tail_audio, rate, &cantor_epoch_hz, 160.0, 2400.0);

        // Congestion detection for NEXT epoch (strictly causal)
        let congestion_detected = opts.listen_coupling > 0.0
            && obs.rms > 0.003
            && obs.low_mid_rms > obs.mid_rms * (1.28 - 0.28 * opts.listen_coupling);
        if congestion_detected {
            congestion_events += 1;
        }
        prev_congested = congestion_detected;

        // Acoustic discovery extraction & sympathetic ModalChamber retuning for NEXT epoch
        let mut epoch_discovery = None;
        if opts.listen_coupling > 0.0 {
            let last_pc = discoveries.latest().map(|d| d.adopted_midi % 12);
            if let Some(disc) = extract_discovery(
                &obs,
                epoch_idx,
                ep_frame_end,
                base,
                opts.weirdness,
                last_pc,
                act,
            ) {
                epoch_discovery = Some(disc.clone());
                discoveries.push(disc);
            }
            let next_root_hz = f64::from(
                Pitch {
                    midi: clamp_midi(i32::from(chord_root) - 12),
                    cents: 0,
                }
                .hz(),
            )
            .clamp(45.0, 165.0);
            let accent_hz = discoveries.latest().map(|d| f64::from(d.detected_hz));
            chamber.retune_gently(next_root_hz, accent_hz, opts.weirdness);
        }

        epoch_traces.push(EpochTrace {
            epoch: epoch_idx,
            act,
            start_bar: b_start,
            end_bar: b_end,
            start_frame: ep_frame_start,
            end_frame: ep_frame_end,
            chord: chord.name.into(),
            reharmonized,
            congestion_detected,
            voicing_opened,
            excluded_hz: cantor_epoch_hz,
            tail_rms: obs.rms,
            tail_low_mid_rms: obs.low_mid_rms,
            tail_mid_rms: obs.mid_rms,
            tail_centroid_hz: obs.centroid_hz,
            peak_count: obs.peaks.len(),
            top_peak: obs.peaks.first().cloned(),
            discovery: epoch_discovery,
        });
    }

    // ---- 8. RENDER FINAL 6-SECOND RELEASE TAIL CONTINUOUSLY ----
    let tail_len = total_frames - musical_frames;
    for t in 0..SCORE_TRACKS {
        live_tracks[t].process_span(
            musical_frames,
            &mut track_stems[t][musical_frames..total_frames],
            &kicks,
        );
    }
    let mut tail_chamber_in = vec![[0.0_f32; 2]; tail_len];
    const CHAMBER_SENDS: [(usize, f32); 6] = [
        (T_CANTOR, 0.46),
        (T_TOUCH, 0.34),
        (T_SCAV, 0.44),
        (T_ORBIT, 0.36),
        (T_GLASS, 0.36),
        (T_PAD, 0.30),
    ];
    for (ti, gain) in CHAMBER_SENDS {
        let src = &track_stems[ti][musical_frames..total_frames];
        for (dst, &[l, r]) in tail_chamber_in.iter_mut().zip(src.iter()) {
            dst[0] += l * gain;
            dst[1] += r * gain;
        }
    }
    let mut tail_chamber_raw = vec![[0.0_f32; 2]; tail_len];
    chamber.process_block(&tail_chamber_in, &mut tail_chamber_raw);
    let chamber_level = 0.44 * opts.chamber;
    for (dst, &[l, r]) in chamber_stem[musical_frames..total_frames]
        .iter_mut()
        .zip(tail_chamber_raw.iter())
    {
        dst[0] = l * chamber_level;
        dst[1] = r * chamber_level;
    }

    // Validate canonical Score before export
    score.validate()?;

    // ---- 9. APPLY CLEAN 0.1s END FADE TO ALL STEMS & COMPUTE EXACT CANONICAL RAW SUM ----
    let mut all_stems: Vec<Vec<Stereo>> = track_stems;
    all_stems.push(chamber_stem);
    all_stems.push(self_sample_stem);

    let mut all_names: Vec<String> = score.tracks.iter().map(|t| t.name.clone()).collect();
    all_names.push("chamber".into());
    all_names.push("self-sample".into());

    let mut all_roles: Vec<TrackRole> = track_roles().to_vec();
    all_roles.push(TrackRole::Chamber);
    all_roles.push(TrackRole::Hook);

    let mut all_pans: Vec<f32> = score.tracks.iter().map(|t| t.pan).collect();
    all_pans.push(0.0);
    all_pans.push(0.0);

    let fade = (rate as usize / 10).min(total_frames / 4).max(1);
    for stem in &mut all_stems {
        for i in (total_frames - fade)..total_frames {
            let left = total_frames - 1 - i;
            let gain = left as f32 / fade as f32;
            stem[i][0] *= gain;
            stem[i][1] *= gain;
        }
        stem[total_frames - 1] = [0.0, 0.0];
    }

    // Canonical left-to-right f32 sum matching scripts/verify-bundle.py bit-for-bit!
    let mut raw = vec![[0.0_f32; 2]; total_frames];
    for stem in &all_stems {
        for (dst, &[l, r]) in raw.iter_mut().zip(stem.iter()) {
            dst[0] += l;
            dst[1] += r;
        }
    }
    let mut raw_peak = 0.0_f32;
    for &[l, r] in &raw {
        require(l.is_finite() && r.is_finite(), "nonfinite sample in raw mix")?;
        raw_peak = raw_peak.max(l.abs()).max(r.abs());
    }

    let self_sample_report = sampler::summarize_buffer(
        all_stems.last().expect("self-sample stem"),
        total_cloud_regions,
        total_cloud_grains,
        total_hook_slices,
    )?;

    // ---- 10. AUTONOMOUS SPECTRAL MIXING DESK (OR STATIC MIX CONTROL) ----
    let (master, desk_report) = if opts.desk == 0.0 && opts.space == 0.0 {
        render_static_mix_control(&raw, &all_stems, &all_names, &all_roles, rate, 0.90)?
    } else {
        let desk_inputs: Vec<DeskTrackInput<'_>> = all_stems
            .iter()
            .enumerate()
            .map(|(i, samples)| DeskTrackInput {
                name: all_names[i].clone(),
                role: all_roles[i],
                pan_hint: all_pans[i],
                samples: samples.as_slice(),
            })
            .collect();
        let desk_opts = DeskOptions {
            carve: opts.desk,
            space: opts.space,
            scatter: opts.scatter,
            chamber: 0.0, // chamber stem is already synthesized & included explicitly
            binaural: opts.binaural,
            target_peak: 0.90,
        };
        desk::mix_stems(
            &desk_inputs,
            rate,
            derive(opts.seed, &[0x4146_4744_4553_4b01]),
            &desk_opts,
        )?
    };

    // ---- 11. EXPORT BUNDLE FILES (100% verify-bundle.py COMPLIANT) ----
    fs::create_dir_all(out)?;
    let mut stem_paths = Vec::new();
    if opts.write_stems {
        fs::create_dir_all(out.join("stems"))?;
        for (i, (name, samples)) in all_names.iter().zip(all_stems.iter()).enumerate() {
            let rel = format!("stems/{:02}-{name}.wav", i + 1);
            let mut w = export::float_wav(&out.join(&rel), rate)?;
            export::samples(&mut w, samples)?;
            w.finalize()?;
            stem_paths.push(rel);
        }
    }

    let mut raw_wav = export::float_wav(&out.join("raw.wav"), rate)?;
    export::samples(&mut raw_wav, &raw)?;
    raw_wav.finalize()?;

    let mut master_wav = export::float_wav(&out.join("master.wav"), rate)?;
    export::samples(&mut master_wav, &master)?;
    master_wav.finalize()?;

    let midi_stats = export::midi(&out.join("score.mid"), &score)?;
    save_json(&out.join("score.json"), &score)?;

    let primary_discovery = discoveries.primary().cloned();
    let promoted_hook_mode = promoted_hook
        .as_ref()
        .map_or_else(|| "none".to_owned(), |h| h.mode.clone());
    let discovery_count = discoveries.items.len();

    let trace = AfterglowTrace {
        schema: SCHEMA,
        seed: opts.seed,
        bars: opts.bars,
        rate,
        frames: total_frames,
        style: opts.style,
        root_midi,
        bpm: spec.bpm,
        options: opts.clone(),
        act_bars: [0, act1_end, act2_end, act3_end],
        coda_start_bar: coda_start,
        meter_shift,
        epochs: epoch_traces,
        discoveries: discoveries.items,
        primary_discovery,
        promoted_hook,
        self_sample: self_sample_report,
        congestion_events,
        reharmonized_epochs,
    };
    save_json(&out.join("afterglow-trace.json"), &trace)?;
    save_json(&out.join("desk-report.json"), &desk_report)?;

    let render_summary = AfterglowRenderSummary {
        rate,
        frames: total_frames,
        raw_peak,
        master_peak: desk_report.master_peak,
    };
    save_json(
        &out.join("manifest.json"),
        &AfterglowManifest {
            schema: SCHEMA,
            engine: env!("CARGO_PKG_VERSION"),
            generator: "afterglow",
            style: opts.style,
            seed: opts.seed,
            score: "score.json",
            midi: "score.mid",
            raw: "raw.wav",
            master: "master.wav",
            trace: "afterglow-trace.json",
            desk_report: "desk-report.json",
            stems: stem_paths.clone(),
            midi_notes_rounded: midi_stats.rounded,
            midi_same_pitch_gates_trimmed: midi_stats.trimmed,
            render: render_summary,
        },
    )?;

    let max_track_carve_db = desk_report
        .tracks
        .iter()
        .map(|t| t.avg_carve_db)
        .fold(0.0_f32, f32::max);

    Ok(AfterglowReport {
        schema: SCHEMA,
        style: opts.style,
        seed: opts.seed,
        bars: opts.bars,
        rate,
        frames: total_frames,
        raw_peak,
        master_peak: desk_report.master_peak,
        master_rms: desk_report.master_rms,
        discoveries: discovery_count,
        congestion_events,
        reharmonized_epochs,
        promoted_hook_mode,
        avg_repulsion_deg: desk_report.avg_repulsion_deg,
        max_track_carve_db,
        stem_count: stem_paths.len(),
    })
}
