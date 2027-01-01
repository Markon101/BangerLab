//! BangerLab Afterglow (AFG-01): Closed-Loop Sound-to-Score Compositional Ecology.
//!
//! Composes and synthesizes in strictly causal 2-bar epochs:
//! 1. Live continuous DSP voices + per-track FX + 24-mode `ModalChamber` advance seamlessly
//!    across epoch boundaries with zero clicks.
//! 2. At the end of each epoch `e`, the real synthesized listening tail is analyzed via
//!    `desk::analyze_tail_spectrum` (excluding recently written Cantor fundamentals).
//! 3. Emergent sympathetic resonances discovered from the actual audio feed back causally
//!    into epoch `e + 1` (Scavenger replies, Loom congestion voicing/reharmonization,
//!    ModalChamber sympathetic memory) and culminate in Act III causal granular clouds +
//!    bridge preview chops and Act IV foreground causal self-sampled central hook
//!    resynthesis built directly from the discovered acoustic pitches.
//! 4. Setting `listen_coupling == 0.0` runs a strict matched control through the identical
//!    synthesis, normalization, chamber, self-sampling, and mixing pipeline while ignoring
//!    acoustic tail observations during composition.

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
// Track Indices & 3-Tier Harmonic Grammar (Grounded / Chromatic / Avant-Quartal)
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
    /// 0 = Grounded diatonic lush pop-ambient (w < 0.35)
    /// 1 = Chromatic / Lydian borrowing (0.35 <= w < 0.68)
    /// 2 = Avant quartal / tritone / suspended modal stacks (w >= 0.68)
    tier: u8,
}

const CHORDS: [ChordColor; 16] = [
    // Tier 0: Grounded lush pop-ambient (0..6)
    ChordColor {
        name: "i9",
        root_off: 0,
        tones: [3, 7, 10, 14],
        dark: false,
        tier: 0,
    },
    ChordColor {
        name: "VImaj9",
        root_off: -4,
        tones: [0, 3, 7, 10],
        dark: false,
        tier: 0,
    },
    ChordColor {
        name: "IIImaj9",
        root_off: 3,
        tones: [2, 7, 10, 14],
        dark: false,
        tier: 0,
    },
    ChordColor {
        name: "IVadd9",
        root_off: 5,
        tones: [0, 5, 9, 14],
        dark: false,
        tier: 0,
    },
    ChordColor {
        name: "VIIsus2",
        root_off: -2,
        tones: [0, 5, 10, 14],
        dark: false,
        tier: 0,
    },
    ChordColor {
        name: "iv9",
        root_off: 5,
        tones: [3, 7, 8, 12],
        dark: true,
        tier: 0,
    },
    // Tier 1: Chromatic & Lydian borrowing (6..11)
    ChordColor {
        name: "sIVm7b5",
        root_off: 6,
        tones: [0, 4, 6, 12],
        dark: true,
        tier: 1,
    },
    ChordColor {
        name: "bIIImaj9",
        root_off: 3,
        tones: [5, 7, 10, 14],
        dark: false,
        tier: 1,
    },
    ChordColor {
        name: "bVIadd#11",
        root_off: -4,
        tones: [2, 7, 8, 14],
        dark: true,
        tier: 1,
    },
    ChordColor {
        name: "v11",
        root_off: -5,
        tones: [2, 5, 10, 12],
        dark: true,
        tier: 1,
    },
    ChordColor {
        name: "II9#11",
        root_off: 2,
        tones: [4, 6, 8, 14],
        dark: false,
        tier: 1,
    },
    // Tier 2: Avant quartal / suspended / tritone-glass stacks (11..16)
    ChordColor {
        name: "i-quartal",
        root_off: 0,
        tones: [5, 10, 15, 20],
        dark: false,
        tier: 2,
    },
    ChordColor {
        name: "sus4b9",
        root_off: 0,
        tones: [1, 5, 10, 15],
        dark: true,
        tier: 2,
    },
    ChordColor {
        name: "maj7#11",
        root_off: -4,
        tones: [2, 6, 11, 14],
        dark: false,
        tier: 2,
    },
    ChordColor {
        name: "tritone-glass",
        root_off: 6,
        tones: [0, 6, 11, 17],
        dark: true,
        tier: 2,
    },
    ChordColor {
        name: "bIImaj7#11",
        root_off: 1,
        tones: [0, 5, 7, 13],
        dark: true,
        tier: 2,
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

fn style_spec(style: AfterglowStyle, weirdness: f32) -> StyleSpec {
    let high_w = weirdness >= 0.65;
    match style {
        AfterglowStyle::Velvet => StyleSpec {
            bpm: 94.0,
            genre_spec: "ambient:0.45,hyperpop:0.35,cinematic:0.20",
            root_pool: [50, 48, 52, 53, 45], // D3, C3, E3, F3, A2
            swing_ticks: 22,
            darkness: 0.42,
            cantor_kind: Kind::AirChoir,
            touch_kind: Kind::PrismPluck,
            scav_kind: if high_w { Kind::WavePacket } else { Kind::PrismPluck },
            orbit_kind: if high_w { Kind::Cascade } else { Kind::Orbit },
            glass_kind: Kind::HyperGlass,
            pad_kind: Kind::SpectralPad,
            bass_kind: Kind::Reese,
            snare_kind: Kind::CrispSnare,
        },
        AfterglowStyle::Prism => StyleSpec {
            bpm: 126.0,
            genre_spec: "hyperpop:0.70,ambient:0.15,progressive:0.15",
            root_pool: [53, 55, 50, 52, 48], // F3, G3, D3, E3, C3
            swing_ticks: 28,
            darkness: 0.22,
            cantor_kind: Kind::AirChoir,
            touch_kind: Kind::PrismPluck,
            scav_kind: if high_w { Kind::Orbit } else { Kind::PrismPluck },
            orbit_kind: if high_w { Kind::Cascade } else { Kind::Orbit },
            glass_kind: Kind::HyperGlass,
            pad_kind: Kind::SpectralPad,
            bass_kind: Kind::PulseBass,
            snare_kind: Kind::CrispSnare,
        },
        AfterglowStyle::Obsidian => StyleSpec {
            bpm: 82.0,
            genre_spec: "industrial:0.50,cinematic:0.35,ambient:0.15",
            root_pool: [45, 43, 48, 41, 46], // A2, G2, C3, F2, Bb2
            swing_ticks: 14,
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
            swing_ticks: 18,
            darkness: 0.36,
            cantor_kind: Kind::ConcertGrand,
            touch_kind: Kind::SpectralPad, // Warm halo on cadence peaks — eliminates repeating vocalic chirp!
            scav_kind: if high_w { Kind::WavePacket } else { Kind::Orbit },
            orbit_kind: if high_w { Kind::Cascade } else { Kind::PrismPluck },
            glass_kind: Kind::HyperGlass,
            pad_kind: Kind::SpectralPad,
            bass_kind: Kind::Reese,
            snare_kind: Kind::CrispSnare,
        },
    }
}

/// Style-specific dramatic macro-arc partition aligned to 2-bar epochs.
struct MacroArc {
    act1_end: u32,
    act2_end: u32,
    act3_end: u32,
    drop2_phase2: u32,
    coda_start: u32,
    drift_7_8_bar: Option<u32>,
}

fn compute_macro_arc(style: AfterglowStyle, bars: u32, weirdness: f32) -> MacroArc {
    let snap_even = |x: u32| -> u32 { (x / 2) * 2 };

    let (a1_32, a2_32, a3_32, coda_32) = match style {
        // Velvet: 6 intro -> 8 Drop 1 -> 6 break -> 10 extended Drop 2 -> 2 coda
        AfterglowStyle::Velvet => (6u32, 14u32, 20u32, 30u32),
        // Prism: 4 brisk intro -> 8 Drop 1 -> 4 vocal-chop break -> 12 double-phase Drop 2 -> 4 decay
        AfterglowStyle::Prism => (4, 12, 16, 28),
        // Obsidian: 8 dark build (+1-beat vacuum) -> 8 monolith -> 6 void -> 8 climax -> 2 sub-tail
        AfterglowStyle::Obsidian => (8, 16, 22, 30),
        // Drift: 6 intimate opening -> 8 4/4->7/8 weave -> 6 5/4 float -> 10 4/4 return -> 2 ringout
        AfterglowStyle::Drift => (6, 14, 20, 30),
    };

    let (act1_end, act2_end, act3_end, coda_start) = if bars == 32 {
        (a1_32, a2_32, a3_32, coda_32)
    } else {
        let a1 = snap_even((bars * a1_32 + 16) / 32)
            .max(2)
            .min(snap_even(bars - 6).max(2));
        let a2 = snap_even((bars * a2_32 + 16) / 32)
            .max(a1 + 2)
            .min(snap_even(bars - 4).max(a1 + 2));
        let a3 = snap_even((bars * a3_32 + 16) / 32)
            .max(a2 + 2)
            .min(snap_even(bars - 2).max(a2 + 2));
        let coda_min = a3 + if bars >= 10 { 2 } else { 1 };
        let coda = snap_even((bars * coda_32 + 16) / 32)
            .max(coda_min)
            .min(bars - 1);
        (a1, a2, a3, coda)
    };

    let drop2_span = coda_start.saturating_sub(act3_end);
    let drop2_phase2 = if drop2_span >= 6 {
        act3_end + snap_even(drop2_span / 2).max(2)
    } else if drop2_span >= 4 {
        act3_end + 2
    } else {
        coda_start
    };

    let drift_7_8_bar = if style == AfterglowStyle::Drift
        && weirdness >= 0.45
        && bars >= 16
        && act2_end >= act1_end + 4
    {
        Some(act1_end + snap_even((act2_end - act1_end) / 2).max(2))
    } else {
        None
    };

    MacroArc {
        act1_end,
        act2_end,
        act3_end,
        drop2_phase2,
        coda_start,
        drift_7_8_bar,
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
        let inv_recovery = 1.0 / (self.rate as f32 * 0.240);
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
// Strictly Causal Source Normalization & Discovery Pool
// ============================================================================

/// Normalizes a strictly-past stereo audio slice `[start..end)` to a warm controlled
/// target RMS and peak ceiling without ever inspecting any frame outside the slice.
fn normalize_causal_slice(
    buf: &mut [Stereo],
    start: usize,
    end: usize,
    target_rms: f32,
    peak_ceiling: f32,
) {
    let hi = end.min(buf.len());
    if start >= hi {
        return;
    }
    let slice = &mut buf[start..hi];
    let n = slice.len() as f64;
    let mut sum_l = 0.0_f64;
    let mut sum_r = 0.0_f64;
    for &[l, r] in slice.iter() {
        sum_l += f64::from(l);
        sum_r += f64::from(r);
    }
    let mean_l = sum_l / n;
    let mean_r = sum_r / n;
    let mut var = 0.0_f64;
    for &[l, r] in slice.iter() {
        let dl = f64::from(l) - mean_l;
        let dr = f64::from(r) - mean_r;
        var += 0.5 * (dl * dl + dr * dr);
    }
    let rms = (var / n).sqrt() as f32;
    if rms < 1e-6 || !rms.is_finite() {
        return;
    }
    let gain = (target_rms / rms).clamp(0.5, 48.0);
    let ceil = peak_ceiling.clamp(0.20, 0.85);
    for s in slice.iter_mut() {
        let xl = (s[0] - mean_l as f32) * gain;
        let xr = (s[1] - mean_r as f32) * gain;
        s[0] = ceil * (xl / ceil).tanh();
        s[1] = ceil * (xr / ceil).tanh();
    }
}

/// Renders a single strictly-causal hook slice with an extended silky cosine bloom
/// attack (`~65–85 ms`) and release (`~160–240 ms`) into `out`, preventing sharp
/// staccato brassy onset stabs while preserving strict `source_end <= dest_start`.
fn render_silky_hook_slice(
    source: &[Stereo],
    slice: &HookSlice,
    rate: u32,
    attack_s: f32,
    release_s: f32,
    out: &mut [Stereo],
) -> Result<usize> {
    require(
        slice.source_start < slice.source_end
            && slice.source_end <= slice.dest_start
            && slice.source_end <= source.len()
            && slice.dest_start + slice.dest_frames <= out.len(),
        "causal violation or out-of-bounds silky hook slice",
    )?;
    let src_sub = &source[slice.source_start..slice.source_end];
    let src_len = src_sub.len();
    let mut scratch = vec![[0.0_f32; 2]; src_len + slice.dest_frames];
    let local = HookSlice {
        source_start: 0,
        source_end: src_len,
        dest_start: src_len,
        ..slice.clone()
    };
    let rendered = sampler::render_causal_hook(src_sub, &[local], rate, &mut scratch)?;
    if rendered == 0 {
        return Ok(0);
    }
    let slice_audio = &scratch[src_len..];
    let n = slice_audio.len();
    let att = ((attack_s * rate as f32).round() as usize).clamp(1, (n / 3).max(1));
    let rel = ((release_s * rate as f32).round() as usize).clamp(1, (n / 2).max(1));
    for (k, s) in slice_audio.iter().enumerate() {
        let a_env = if k < att {
            0.5 * (1.0 - (std::f32::consts::PI * k as f32 / att as f32).cos())
        } else {
            1.0
        };
        let rem = n - 1 - k;
        let r_env = if rem < rel {
            0.5 * (1.0 - (std::f32::consts::PI * rem as f32 / rel as f32).cos())
        } else {
            1.0
        };
        let env = a_env * r_env;
        let dst = &mut out[slice.dest_start + k];
        dst[0] += s[0] * env;
        dst[1] += s[1] * env;
    }
    Ok(rendered)
}

/// Strictly causal vocal-ghost polish: 180 Hz HPF + style-matched 2-pole Butterworth
/// warmth LPF + dreamy stereo dotted-eighth whisper delay damped at 2.4 kHz.
fn apply_vocal_ghost_fx(
    buf: &mut [Stereo],
    start_frame: usize,
    rate: u32,
    style: AfterglowStyle,
    dotted_eighth_frames: usize,
) {
    if start_frame >= buf.len() {
        return;
    }
    let sr = f64::from(rate);
    let lpf_hz = match style {
        AfterglowStyle::Velvet => 3_400.0_f64,
        AfterglowStyle::Prism => 4_400.0_f64,
        AfterglowStyle::Obsidian => 2_100.0_f64,
        AfterglowStyle::Drift => 2_900.0_f64,
    }
    .min(0.42 * sr);

    // 2-pole Butterworth lowpass coefficients
    let w0 = std::f64::consts::TAU * lpf_hz / sr;
    let (sin_w0, cos_w0) = w0.sin_cos();
    let alpha = sin_w0 * std::f64::consts::FRAC_1_SQRT_2;
    let inv_a0 = 1.0 / (1.0 + alpha);
    let b0 = (1.0 - cos_w0) * 0.5 * inv_a0;
    let b1 = (1.0 - cos_w0) * inv_a0;
    let b2 = b0;
    let a1 = -2.0 * cos_w0 * inv_a0;
    let a2 = (1.0 - alpha) * inv_a0;

    let hpf_c = 1.0 - (-std::f64::consts::TAU * 180.0_f64.min(0.35 * sr) / sr).exp();
    let damp_c = 1.0 - (-std::f64::consts::TAU * 2_400.0_f64.min(0.40 * sr) / sr).exp();

    let d_l = dotted_eighth_frames.max(32);
    let d_r = ((d_l as f64 * 1.3333).round() as usize).max(d_l + 16);
    let mut ring_l = vec![0.0_f64; d_l];
    let mut ring_r = vec![0.0_f64; d_r];
    let mut cur_l = 0usize;
    let mut cur_r = 0usize;

    let mut hp_lp = [0.0_f64; 2];
    let mut x1 = [0.0_f64; 2];
    let mut x2 = [0.0_f64; 2];
    let mut y1 = [0.0_f64; 2];
    let mut y2 = [0.0_f64; 2];
    let mut fb_lp = [0.0_f64; 2];

    const WET: f64 = 0.24;
    const FB: f64 = 0.28;

    for sample in &mut buf[start_frame..] {
        let mut filtered = [0.0_f64; 2];
        for ch in 0..2 {
            let x_raw = f64::from(sample[ch]);
            // 180 Hz 1-pole HPF
            hp_lp[ch] += hpf_c * (x_raw - hp_lp[ch]);
            let x = x_raw - hp_lp[ch];
            // 2-pole Butterworth warmth LPF
            let y = b0 * x + b1 * x1[ch] + b2 * x2[ch] - a1 * y1[ch] - a2 * y2[ch];
            x2[ch] = x1[ch];
            x1[ch] = x;
            y2[ch] = y1[ch];
            y1[ch] = if y.abs() < 1e-24 { 0.0 } else { y };
            filtered[ch] = y1[ch];
        }

        // Cross-fed stereo whisper delay damped at 2.4 kHz
        let tap_l = ring_l[cur_l];
        let tap_r = ring_r[cur_r];
        fb_lp[0] += damp_c * (tap_l - fb_lp[0]);
        fb_lp[1] += damp_c * (tap_r - fb_lp[1]);
        let next_l = filtered[0] + FB * fb_lp[1];
        let next_r = filtered[1] + FB * fb_lp[0];
        ring_l[cur_l] = if next_l.abs() < 1e-24 { 0.0 } else { next_l };
        ring_r[cur_r] = if next_r.abs() < 1e-24 { 0.0 } else { next_r };
        cur_l += 1;
        if cur_l == d_l {
            cur_l = 0;
        }
        cur_r += 1;
        if cur_r == d_r {
            cur_r = 0;
        }

        sample[0] = (filtered[0] + WET * fb_lp[0]) as f32;
        sample[1] = (filtered[1] + WET * fb_lp[1]) as f32;
    }
}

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
            let score_a = a.prominence_db + 1.6 * count_a;
            let score_b = b.prominence_db + 1.6 * count_b;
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

/// Converts a real FFT peak into a playable `(midi, cents)` deeply governed by `weirdness`:
/// - `w < 0.35`: strict equal-temperament (`cents = 0`) snapped cleanly to active chord tones
/// - `0.35 <= w < 0.68`: upper extensions + delicate living microtonal shimmer (`±10..18 cents`)
/// - `w >= 0.68`: raw emergent `ModalChamber` microtonality (`±22..48 cents`) + bold leaps!
fn adopt_peak_pitch(
    peak: &AcousticPeak,
    base: u8,
    active_voicing: &[u8; 4],
    weirdness: f32,
) -> (u8, i16) {
    let reg_lo = i32::from(base) + 12;
    let reg_hi = i32::from(base) + 30;
    let folded_midi = fold_midi_register(i32::from(peak.midi), reg_lo, reg_hi);
    let pc = (i32::from(folded_midi) - i32::from(base)).rem_euclid(12);

    if weirdness < 0.35 {
        // Strict equal temperament + warm consonant chord-tone snapping!
        let mut allowed = [0i32; 6];
        for (i, &v) in active_voicing.iter().enumerate() {
            allowed[i] = (i32::from(v) - i32::from(base)).rem_euclid(12);
        }
        allowed[4] = 0; // tonic
        allowed[5] = 7; // fifth
        let mut best_delta = 0i32;
        let mut best_dist = 99i32;
        for target_pc in allowed {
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
        (midi, 0)
    } else if weirdness < 0.68 {
        // Chromatic/Lydian upper extensions + tasteful ±10..18 cents shimmer
        let frac = (weirdness - 0.35) / 0.33;
        let raw_c = f32::from(peak.cents);
        let shimmer = if raw_c.abs() >= 6.0 {
            raw_c * (0.55 + 0.25 * frac)
        } else {
            // Subtle deterministic modal color sign from frequency decimal when peak sits near 0c
            let sign = if peak.cents < 0 || ((peak.hz * 10.0) as i32) % 2 == 1 {
                -1.0
            } else {
                1.0
            };
            sign * (10.0 + 7.0 * frac)
        };
        let cents = shimmer.round().clamp(-22.0, 22.0) as i16;
        (folded_midi, cents)
    } else {
        // High weirdness: embrace raw emergent ModalChamber microtonality (±24..48c) + bold intervals!
        let frac = (weirdness - 0.68) / 0.32;
        let raw_c = f32::from(peak.cents);
        let cents_f = if raw_c.abs() >= 18.0 {
            raw_c * (0.90 + 0.10 * frac)
        } else {
            // Preserve acoustic direction while expressing modal chamber physical stretch
            let dir = if raw_c < 0.0 {
                -1.0
            } else if raw_c > 0.0 {
                1.0
            } else if ((peak.hz * 13.0) as i32) % 2 == 0 {
                1.0
            } else {
                -1.0
            };
            dir * (24.0 + 20.0 * frac) + raw_c * 0.35
        };
        // If peak landed on plain tonic/fifth, highlight an emergent upper-partial leap (+6/+11/+14)
        let wild_midi = if pc == 0 || pc == 7 {
            let leap = match (peak.midi as usize) % 3 {
                0 => 6,  // #11 tritone shimmer
                1 => 11, // maj7 tension
                _ => 2,  // high 9th
            };
            fold_midi_register(i32::from(folded_midi) + leap, reg_lo, reg_hi + 4)
        } else {
            folded_midi
        };
        (wild_midi, cents_f.round().clamp(-48.0, 48.0) as i16)
    }
}

fn extract_discovery(
    obs: &TailObservation,
    epoch: usize,
    frame: usize,
    base: u8,
    active_voicing: &[u8; 4],
    weirdness: f32,
    last_adopted_pc: Option<u8>,
    act: u8,
) -> Option<AcousticDiscovery> {
    if obs.peaks.is_empty() || obs.rms < 0.0004 {
        return None;
    }
    let candidates: Vec<&AcousticPeak> = obs
        .peaks
        .iter()
        .filter(|p| p.prominence_db >= 4.0 && p.energy_db > -84.0)
        .collect();
    if candidates.is_empty() {
        return None;
    }

    // Score peaks with weirdness-aware preference:
    // - Low weirdness prefers strongest harmonic peak
    // - High weirdness actively rewards non-diatonic / microtonally detuned emergent peaks!
    let mut best_peak = candidates[0];
    let mut best_score = f32::NEG_INFINITY;
    for &p in &candidates {
        let (m, _) = adopt_peak_pitch(p, base, active_voicing, weirdness);
        let rel_pc = (i32::from(m) - i32::from(base)).rem_euclid(12);
        let variety_bonus = if last_adopted_pc.is_none_or(|prev| (m % 12) != prev) {
            3.5
        } else {
            0.0
        };
        let exotic_bonus = if weirdness >= 0.65 {
            let non_triad = if !matches!(rel_pc, 0 | 3 | 7) { 5.5 } else { 0.0 };
            let detune_bonus = (f32::from(p.cents.abs()) / 50.0) * 6.0;
            non_triad + detune_bonus
        } else if weirdness < 0.35 {
            if matches!(rel_pc, 0 | 2 | 3 | 5 | 7 | 10) {
                3.0
            } else {
                0.0
            }
        } else {
            if matches!(rel_pc, 2 | 5 | 9 | 10 | 11) {
                2.5
            } else {
                0.0
            }
        };
        let score = p.prominence_db + variety_bonus + exotic_bonus;
        if score > best_score {
            best_score = score;
            best_peak = p;
        }
    }

    let (adopted_midi, adopted_cents) = adopt_peak_pitch(best_peak, base, active_voicing, weirdness);
    let role_action = match act {
        1 => "chamber_seed_for_scavenger",
        2 => "scavenger_reply_and_act3_reharm",
        3 => "act3_reharm_bridge_chop_and_hook_pool",
        _ => "act4_counterpoint_echo",
    }
    .to_owned();

    Some(AcousticDiscovery {
        epoch,
        frame,
        detected_hz: best_peak.hz,
        midi: best_peak.midi,
        cents: best_peak.cents,
        prominence_db: best_peak.prominence_db,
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
    let w = opts.weirdness;
    let spec = style_spec(style, w);
    let w_bright = (w - 0.35) * 0.24; // -0.04 at w=0.20, +0.12 at w=0.85

    // Style-specific warm tonal balance (de-harshing Prism's 2-5 kHz band!)
    let base_bright: f32 = match style {
        AfterglowStyle::Prism => -0.05,    // Warm analog-rounded hyperpop, zero digital harshness
        AfterglowStyle::Obsidian => -0.14,
        AfterglowStyle::Drift => 0.0,
        AfterglowStyle::Velvet => 0.0,
    };

    let mut cantor = make_track(
        "cantor-lead",
        spec.cantor_kind,
        if style == AfterglowStyle::Drift { 0 } else { 54 },
        if style == AfterglowStyle::Drift { 0.45 } else { 0.40 },
        0.0,
        if style == AfterglowStyle::Drift { 0.008 } else { 0.068 },
        if style == AfterglowStyle::Drift { 0.80 } else { 0.68 },
    );
    cantor.instrument.tone = (0.50 + base_bright + w_bright * 0.6).clamp(0.24, 0.72);
    cantor.instrument.motion = (0.48 + 0.30 * w).clamp(0.30, 0.86);
    cantor.delay = 0.16 + 0.09 * opts.space;
    cantor.hpf_hz = 140.0;
    cantor.air = if style == AfterglowStyle::Prism { 0.22 } else { 0.32 };
    if style == AfterglowStyle::Prism {
        cantor.drive = 0.10; // Soft warm analog saturation rounding
    }

    let mut touch = make_track(
        "cantor-pluck",
        spec.touch_kind,
        if style == AfterglowStyle::Drift { 89 } else { 81 },
        match style {
            AfterglowStyle::Prism => 0.24,
            AfterglowStyle::Drift => 0.20,
            _ => 0.23,
        },
        -0.14,
        if style == AfterglowStyle::Drift { 0.22 } else { 0.003 },
        if style == AfterglowStyle::Drift { 1.15 } else { 0.78 },
    );
    touch.instrument.tone = (0.50 + base_bright + w_bright * 0.5).clamp(0.26, 0.68);
    touch.instrument.motion = (0.44 + 0.32 * w).clamp(0.28, 0.85);
    touch.hpf_hz = 230.0;
    touch.air = if style == AfterglowStyle::Prism { 0.20 } else { 0.28 };
    touch.delay = 0.16;

    let mut scav = make_track(
        "scavenger-reply",
        spec.scav_kind,
        88,
        0.33 + 0.06 * w,
        0.26,
        if spec.scav_kind == Kind::PrismPluck { 0.003 } else { 0.014 },
        0.95,
    );
    scav.instrument.tone = (0.52 + base_bright + w_bright).clamp(0.28, 0.80);
    scav.instrument.motion = (0.46 + 0.40 * w).clamp(0.32, 0.90);
    scav.hpf_hz = 220.0;
    scav.delay = 0.24 + 0.08 * opts.space;
    scav.air = if style == AfterglowStyle::Prism { 0.22 } else { 0.30 };

    // Weirdness morphs scavenger-orbit strongly: subtle halo at 0.20 -> bold Cascade/WavePacket at 0.85!
    let mut orbit = make_track(
        "scavenger-orbit",
        spec.orbit_kind,
        98,
        0.14 + 0.20 * w,
        -0.32,
        if spec.orbit_kind == Kind::PrismPluck { 0.003 } else { 0.022 },
        0.88,
    );
    orbit.instrument.tone = (0.48 + base_bright + w_bright * 1.15).clamp(0.26, 0.86);
    orbit.instrument.motion = (0.42 + 0.46 * w).clamp(0.30, 0.92);
    orbit.hpf_hz = 260.0;
    orbit.chorus = 0.30 + 0.18 * w;
    orbit.delay = 0.26;
    orbit.air = if style == AfterglowStyle::Prism { 0.22 } else { 0.28 };

    let mut glass = make_track(
        "loom-glass",
        spec.glass_kind,
        89,
        if style == AfterglowStyle::Obsidian { 0.33 } else { 0.32 },
        -0.06,
        if style == AfterglowStyle::Obsidian { 0.18 } else { 0.22 },
        1.35,
    );
    glass.instrument.tone = (0.48 + base_bright + w_bright * 0.9).clamp(0.26, 0.78);
    glass.instrument.motion = (0.38 + 0.48 * w).clamp(0.28, 0.90);
    glass.chorus = 0.36;
    glass.hpf_hz = 165.0;
    glass.duck = if style == AfterglowStyle::Drift { 0.34 } else { 0.48 };
    glass.air = if style == AfterglowStyle::Prism { 0.18 } else { 0.24 };
    if style == AfterglowStyle::Obsidian {
        glass.drive = 0.15;
    } else if style == AfterglowStyle::Prism {
        glass.drive = 0.08; // Warm rounding
    }

    let mut pad = make_track("loom-pad", spec.pad_kind, 91, 0.26, 0.08, 0.36, 1.42);
    pad.instrument.tone = (0.45 + base_bright * 0.6 + w_bright * 0.7).clamp(0.24, 0.76);
    pad.instrument.motion = (0.44 + 0.42 * w).clamp(0.30, 0.90);
    pad.chorus = 0.42;
    pad.hpf_hz = 215.0;
    pad.duck = if style == AfterglowStyle::Drift { 0.28 } else { 0.40 };
    pad.air = 0.24;

    let mut bass = make_track(
        "anchor-bass",
        spec.bass_kind,
        38,
        if style == AfterglowStyle::Prism { 0.46 } else { 0.48 },
        0.0,
        if style == AfterglowStyle::Prism { 0.003 } else { 0.018 },
        if style == AfterglowStyle::Prism { 0.16 } else { 0.34 },
    );
    bass.instrument.tone = match style {
        AfterglowStyle::Prism => 0.50,
        AfterglowStyle::Obsidian => 0.44,
        _ => 0.40,
    };
    bass.instrument.motion = 0.32 + 0.20 * w;
    bass.duck = if style == AfterglowStyle::Drift { 0.40 } else { 0.58 };
    bass.drive = if style == AfterglowStyle::Obsidian { 0.22 } else { 0.13 };

    let mut sub = make_track("sub-boom", Kind::SubBoom, 0, 0.56, 0.0, 0.002, 1.85);
    sub.instrument.tone = 0.46;

    let mut kick = make_track("kick-pulse", Kind::PunchKick, 0, 0.70, 0.0, 0.001, 0.34);
    kick.instrument.tone = match style {
        AfterglowStyle::Prism => 0.58,
        AfterglowStyle::Obsidian => 0.50,
        _ => 0.54,
    };

    let mut snare = make_track(
        "snare-pulse",
        spec.snare_kind,
        38,
        if style == AfterglowStyle::Obsidian { 0.58 } else { 0.52 },
        0.02,
        0.001,
        if style == AfterglowStyle::Obsidian { 0.42 } else { 0.28 },
    );
    snare.instrument.tone = if style == AfterglowStyle::Prism { 0.54 } else { 0.58 };
    snare.space = 0.18;

    let mut hat = make_track("hat-pulse", Kind::Hat, 42, 0.19, -0.22, 0.001, 0.11);
    hat.instrument.tone = if style == AfterglowStyle::Prism { 0.55 } else { 0.62 };
    hat.space = 0.14;

    let mut riser = make_track("fx-riser", Kind::Riser, 96, 0.24, 0.10, 0.05, 0.14);
    riser.hpf_hz = 280.0;
    riser.space = 0.26;

    let mut crash = make_track("fx-crash", Kind::Crash, 49, 0.30, 0.14, 0.002, 1.95);
    crash.hpf_hz = 340.0;
    crash.space = 0.30;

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
                        // Crisp 36-tick snap-in when emerging from dead-silence vacuum, 220-tick smooth otherwise
                        let ramp = if slot == 2 && prev_v < 0.05 { 36 } else { 220 };
                        let ramp_tick = (epoch_tick_start + ramp).min(total_ticks);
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

fn seeded_motif(style: AfterglowStyle, weirdness: f32, rng: &mut Rng) -> Vec<i16> {
    let scale: &[i16] = if weirdness >= 0.70 {
        // Bold Lydian-Phrygian / quartal avant motif intervals
        &[0, 1, 5, 6, 7, 10, 11, 14, 17, 18]
    } else {
        match style {
            AfterglowStyle::Prism => &[0, 2, 3, 5, 7, 10, 12, 14, 15, 19],
            AfterglowStyle::Obsidian => &[0, 1, 3, 5, 7, 8, 10, 12, 13, 15],
            AfterglowStyle::Drift => &[0, 2, 3, 5, 7, 9, 10, 12, 14, 17],
            AfterglowStyle::Velvet => &[0, 2, 3, 5, 7, 10, 12, 14, 15, 17],
        }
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
    if epoch == 0 {
        return (if weirdness >= 0.72 { 11 } else { 0 }, false);
    }
    if is_coda {
        return (if weirdness >= 0.72 { 11 } else { 0 }, false);
    }
    let spec = style_spec(style, weirdness);
    let max_tier: u8 = if weirdness < 0.35 {
        0
    } else if weirdness < 0.68 {
        1
    } else {
        2
    };

    let mut best_score = f32::NEG_INFINITY;
    let mut best_idx = 0usize;
    let mut used_reharm = false;

    for (idx, chord) in CHORDS.iter().enumerate() {
        if idx == last_chord || chord.tier > max_tier {
            continue;
        }
        let jitter = 0.60 * rng.unit();
        let style_bias = if chord.dark {
            spec.darkness * 0.70
        } else {
            (1.0 - spec.darkness) * 0.50
        };

        // Weirdness actively pushes harmonic grammar across the 3 tiers!
        let tier_bias = match (max_tier, chord.tier) {
            (0, 0) => 0.4,
            (1, 1) => 0.85 * ((weirdness - 0.30) / 0.38).clamp(0.0, 1.0),
            (2, 2) => 2.10 * ((weirdness - 0.60) / 0.40).clamp(0.25, 1.0),
            (2, 1) => 0.90,
            _ => 0.0,
        };

        let vl_dist = chord
            .tones
            .iter()
            .zip(CHORDS[last_chord].tones)
            .map(|(a, b)| (a - b).abs())
            .sum::<i16>() as f32;
        let vl_weight = if weirdness >= 0.68 { 0.012 } else { 0.036 };

        // At high weirdness, reward surprising chromatic-mediant / tritone root motion
        let root_step = (chord.root_off - CHORDS[last_chord].root_off).rem_euclid(12);
        let root_surprise = if weirdness >= 0.68 && matches!(root_step, 1 | 4 | 6 | 8 | 11) {
            0.75
        } else {
            0.0
        };

        let act_bias = match act {
            1 => if matches!(idx, 0 | 1 | 2 | 4 | 11) { 0.40 } else { 0.0 },
            2 => if matches!(idx, 1 | 3 | 5 | 7 | 12 | 13) { 0.38 } else { 0.0 },
            3 => if matches!(idx, 2 | 5 | 6 | 8 | 9 | 13 | 14 | 15) { 0.42 } else { 0.0 },
            _ => if matches!(idx, 0 | 1 | 2 | 3 | 7 | 11 | 13) { 0.44 } else { 0.0 },
        };

        // Resonant reharmonization around discovered acoustic pitch
        let mut reharm_bonus = 0.0f32;
        if listen_coupling > 0.0 {
            if let Some(target_pc) = reharm_target_pc {
                let chord_root_pc = (i32::from(base) + i32::from(chord.root_off)).rem_euclid(12);
                let interval = (i32::from(target_pc) - chord_root_pc).rem_euclid(12);
                let color_fit = if weirdness >= 0.68 {
                    match interval {
                        6 | 11 | 1 => 2.25, // #11 / maj7 / b9 tension spotlight
                        2 | 5 | 10 => 1.55,
                        _ => -0.25,
                    }
                } else {
                    match interval {
                        2 | 11 => 2.10,
                        10 | 3 | 4 => 1.70,
                        5 | 7 => 1.10,
                        _ => -0.35,
                    }
                };
                reharm_bonus = listen_coupling * color_fit;
            }
        }

        let score = jitter
            + style_bias
            + tier_bias
            + act_bias
            + root_surprise
            + reharm_bonus
            - vl_weight * vl_dist;
        if score > best_score {
            best_score = score;
            best_idx = idx;
            used_reharm = reharm_bonus > 0.55;
        }
    }

    (best_idx, used_reharm)
}

/// Humanized drums with style-specific micro-swing, ghost percussion, Obsidian metallic
/// off-beats, explicit 1-bar turnaround fills, and Drop 1 -> Drop 2 Phase 1 -> Phase 2 escalation.
#[allow(clippy::too_many_arguments)]
fn schedule_groove_bar(
    buf: &mut [Vec<Note>; SCORE_TRACKS],
    bar_tick: u32,
    bar_ticks: u32,
    act: u8,
    bar_in_act: u32,
    drop2_phase2: bool,
    is_turnaround: bool,
    obsidian_vacuum_beats: u32,
    style: AfterglowStyle,
    swing: u32,
    weirdness: f32,
    is_coda: bool,
    total_ticks: u32,
    rng: &mut Rng,
) {
    if is_coda {
        if bar_in_act == 0 {
            push_note(buf, T_HAT, bar_tick + PPQ, 180, 42, 0, 32.0, 0, 0, total_ticks);
        }
        return;
    }

    let beat = PPQ;
    let eighth = PPQ / 2;
    let sixteenth = PPQ / 4;
    let jitter = |rng: &mut Rng, max: i32| -> i32 {
        (rng.signed() * max as f32).round() as i32
    };
    let placed = |off: u32, j: i32, limit: u32| -> Option<u32> {
        let p = (off as i32 + j).max(0) as u32;
        (p < limit).then_some(p)
    };

    // Active window stops before any Obsidian dead-silence vacuum beats!
    let active_limit = bar_ticks.saturating_sub(obsidian_vacuum_beats * beat);
    if active_limit < beat {
        return;
    }

    // Explicit 1-bar turnaround fill entering Drop 1, Drop 2, or Drop 2 Phase 2!
    if is_turnaround {
        // Keep beat 1 grounded if in groove, then accelerating snare/hat lift into drop!
        if act >= 2 {
            push_note(buf, T_KICK, bar_tick, 200, 36, 0, 112.0, 0, 0, total_ticks);
        }
        let fill_start = active_limit.saturating_sub(2 * beat);
        let fill_steps: &[(u32, f32, bool)] = &[
            (0, 52.0, false),
            (eighth, 64.0, true),
            (beat, 76.0, false),
            (beat + sixteenth, 84.0, true),
            (beat + eighth, 96.0, false),
            (beat + 3 * sixteenth, 110.0, true),
        ];
        for &(off, vel, is_hat_lift) in fill_steps {
            let pos = fill_start + off;
            if pos < active_limit {
                push_note(buf, T_SNARE, bar_tick + pos, 115, 38, 0, vel, 0, 0, total_ticks);
                if is_hat_lift {
                    push_note(buf, T_HAT, bar_tick + pos, 140, 42, 0, vel * 0.72, 0, 0, total_ticks);
                }
            }
        }
        return;
    }

    match act {
        1 => {
            // Act I: Light breathy anticipation in late intro only
            if bar_in_act >= 2 {
                let mut step = 1u32;
                while step * eighth < active_limit {
                    if rng.unit() < 0.36 {
                        if let Some(off) = placed(step * eighth + swing / 2, jitter(rng, 7), active_limit) {
                            push_note(
                                buf,
                                T_HAT,
                                bar_tick + off,
                                84,
                                42,
                                0,
                                28.0 + 18.0 * rng.unit(),
                                0,
                                0,
                                total_ticks,
                            );
                        }
                    }
                    step += 2;
                }
            }
        }
        2 => {
            // Act II: Groove #1 (Sculpted pocket, closed hats, subtle ghost snare)
            match style {
                AfterglowStyle::Velvet => {
                    let kicks: &[u32] = if bar_in_act % 2 == 0 {
                        &[0, 2 * beat + 3 * sixteenth]
                    } else {
                        &[0, beat + eighth, 3 * beat + eighth]
                    };
                    for &k in kicks {
                        if k < active_limit {
                            let vel = if k == 0 { 116.0 } else { 94.0 };
                            push_note(buf, T_KICK, bar_tick + k, 210, 36, 0, vel, 0, 0, total_ticks);
                        }
                    }
                    if 2 * beat < active_limit {
                        push_note(buf, T_SNARE, bar_tick + 2 * beat, 210, 38, 0, 106.0, 0, 0, total_ticks);
                    }
                    // Humanized ghost snare
                    let ghost = beat + 3 * sixteenth + swing;
                    if ghost < active_limit && rng.unit() < 0.58 {
                        push_note(buf, T_SNARE, bar_tick + ghost, 95, 38, 0, 42.0, 0, 0, total_ticks);
                    }
                }
                AfterglowStyle::Prism => {
                    for &k in &[0, 2 * beat + eighth, 3 * beat + 3 * sixteenth] {
                        if k < active_limit && (k == 0 || rng.unit() < 0.85) {
                            push_note(
                                buf,
                                T_KICK,
                                bar_tick + k,
                                175,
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
                        if s < active_limit {
                            push_note(buf, T_SNARE, bar_tick + s, 160, 38, 0, 102.0, 0, 0, total_ticks);
                        }
                    }
                    for &g in &[beat + 3 * sixteenth + swing, 3 * beat + 3 * sixteenth + swing / 2] {
                        if g < active_limit && rng.unit() < 0.70 {
                            push_note(buf, T_SNARE, bar_tick + g, 88, 38, 0, 44.0, 0, 0, total_ticks);
                        }
                    }
                }
                AfterglowStyle::Obsidian => {
                    // Heavy halftime monolith + industrial metallic off-beat rim/hat accents
                    for &k in &[0, beat + eighth, 2 * beat + 3 * sixteenth] {
                        if k < active_limit && (k != beat + eighth || bar_in_act % 2 == 1) {
                            push_note(buf, T_KICK, bar_tick + k, 250, 36, 0, 120.0, 0, 0, total_ticks);
                        }
                    }
                    if 2 * beat < active_limit {
                        push_note(buf, T_SNARE, bar_tick + 2 * beat, 280, 38, 0, 114.0, 0, 0, total_ticks);
                    }
                    // Industrial ghost clang accents
                    for &g in &[beat + sixteenth, 3 * beat + eighth] {
                        if g < active_limit && rng.unit() < 0.62 {
                            push_note(buf, T_SNARE, bar_tick + g, 85, 38, 0, 48.0, 0, 0, total_ticks);
                        }
                    }
                }
                AfterglowStyle::Drift => {
                    // Fluid 3+3+2 / 7/8 asymmetric chamber groove
                    let kicks: &[u32] = if bar_ticks < 4 * beat {
                        // 7/8 bar (3360 ticks): 2+2+3 sway!
                        &[0, beat, 2 * beat]
                    } else {
                        &[0, beat + eighth, 3 * beat]
                    };
                    for &k in kicks {
                        if k < active_limit {
                            push_note(
                                buf,
                                T_KICK,
                                bar_tick + k,
                                185,
                                36,
                                0,
                                if k == 0 { 108.0 } else { 86.0 },
                                0,
                                0,
                                total_ticks,
                            );
                        }
                    }
                    let snare_pos = if bar_ticks < 4 * beat {
                        beat + eighth
                    } else {
                        2 * beat
                    };
                    if snare_pos < active_limit {
                        push_note(buf, T_SNARE, bar_tick + snare_pos, 175, 38, 0, 92.0, 0, 0, total_ticks);
                    }
                }
            }
            // Velocity-tiered closed hats with micro-swing
            let mut step = 0u32;
            while step * eighth < active_limit {
                let sw = if step % 2 == 1 { swing } else { 0 };
                let off_base = step * eighth + sw;
                let extra_wild = weirdness >= 0.65 && step % 3 == 2;
                if step % 2 == 1 || extra_wild || rng.unit() < 0.48 {
                    if let Some(off) = placed(off_base, jitter(rng, 7), active_limit) {
                        let vel = if step % 2 == 1 {
                            64.0 + 20.0 * rng.unit()
                        } else {
                            34.0 + 18.0 * rng.unit()
                        };
                        push_note(buf, T_HAT, bar_tick + off, 72, 42, 0, vel, 0, 0, total_ticks);
                    }
                }
                step += 1;
            }
        }
        3 => {
            // Act III: Floating breakdown — Drift keeps continuous soft polyrhythmic pulse!
            let mut step = 0u32;
            while step * eighth < active_limit {
                let sw = if step % 2 == 1 { swing / 2 } else { 0 };
                let prob = if style == AfterglowStyle::Drift { 0.72 } else { 0.44 };
                if step % 2 == 0 || rng.unit() < prob {
                    if let Some(off) = placed(step * eighth + sw, jitter(rng, 6), active_limit) {
                        let lift = (bar_in_act as f32 * 4.0).min(24.0);
                        push_note(
                            buf,
                            T_HAT,
                            bar_tick + off,
                            68,
                            42,
                            0,
                            30.0 + lift + 14.0 * rng.unit(),
                            0,
                            0,
                            total_ticks,
                        );
                    }
                }
                step += 1;
            }
            if style == AfterglowStyle::Drift || (bar_in_act >= 2 && bar_in_act % 2 == 0) {
                push_note(buf, T_KICK, bar_tick, 175, 36, 0, 74.0, 0, 0, total_ticks);
                if style == AfterglowStyle::Drift && 3 * beat < active_limit {
                    push_note(buf, T_KICK, bar_tick + 3 * beat, 165, 36, 0, 62.0, 0, 0, total_ticks);
                }
            }
        }
        _ => {
            // Act IV: Distinct Kinetic Groove #2 + Phase 2 Euphoric Climax Escalation!
            let p2_boost = if drop2_phase2 { 8.0 } else { 0.0 };
            match style {
                AfterglowStyle::Velvet => {
                    let kicks: &[u32] = if bar_in_act % 2 == 0 {
                        &[0, beat + eighth, 2 * beat + eighth, 3 * beat + sixteenth]
                    } else {
                        &[0, 3 * sixteenth, 2 * beat, 2 * beat + 3 * sixteenth, 3 * beat + eighth]
                    };
                    for &k in kicks {
                        if k < active_limit {
                            push_note(
                                buf,
                                T_KICK,
                                bar_tick + k,
                                200,
                                36,
                                0,
                                if k == 0 { 122.0 } else { 100.0 + p2_boost * 0.5 },
                                0,
                                0,
                                total_ticks,
                            );
                        }
                    }
                    // Snappy backbeat on 2 & 4 (escalates dramatically over Act II halftime!)
                    for &s in &[beat, 3 * beat] {
                        if s < active_limit {
                            push_note(buf, T_SNARE, bar_tick + s, 185, 38, 0, 112.0 + p2_boost * 0.5, 0, 0, total_ticks);
                        }
                    }
                    for &g in &[beat + 3 * sixteenth + swing, 3 * beat + 3 * sixteenth] {
                        if g < active_limit && (drop2_phase2 || rng.unit() < 0.65) {
                            push_note(buf, T_SNARE, bar_tick + g, 100, 38, 0, 56.0, 0, 0, total_ticks);
                        }
                    }
                }
                AfterglowStyle::Prism => {
                    let kicks: &[u32] = if drop2_phase2 {
                        &[0, beat, 2 * beat, 2 * beat + 3 * sixteenth, 3 * beat + eighth]
                    } else {
                        &[0, beat, 2 * beat + eighth, 3 * beat + sixteenth]
                    };
                    for &k in kicks {
                        if k < active_limit {
                            push_note(buf, T_KICK, bar_tick + k, 175, 36, 0, 118.0, 0, 0, total_ticks);
                        }
                    }
                    for &s in &[beat, 3 * beat] {
                        if s < active_limit {
                            push_note(buf, T_SNARE, bar_tick + s, 165, 38, 0, 110.0, 0, 0, total_ticks);
                        }
                    }
                    for &g in &[eighth + swing, 2 * beat + 3 * sixteenth, 3 * beat + 3 * sixteenth] {
                        if g < active_limit && rng.unit() < if drop2_phase2 { 0.80 } else { 0.55 } {
                            push_note(buf, T_SNARE, bar_tick + g, 90, 38, 0, 52.0, 0, 0, total_ticks);
                        }
                    }
                }
                AfterglowStyle::Obsidian => {
                    let kicks: &[u32] = if drop2_phase2 {
                        &[0, 3 * sixteenth, beat + eighth, 2 * beat, 2 * beat + eighth, 3 * beat + eighth]
                    } else {
                        &[0, 3 * sixteenth, 2 * beat, 2 * beat + eighth, 3 * beat + eighth]
                    };
                    for &k in kicks {
                        if k < active_limit {
                            push_note(buf, T_KICK, bar_tick + k, 230, 36, 0, 124.0, 0, 0, total_ticks);
                        }
                    }
                    for &s in &[beat, 3 * beat] {
                        if s < active_limit {
                            push_note(buf, T_SNARE, bar_tick + s, 260, 38, 0, 118.0, 0, 0, total_ticks);
                        }
                    }
                    // Industrial metallic off-beat accents
                    for &m in &[eighth, 2 * beat + 3 * sixteenth] {
                        if m < active_limit {
                            push_note(buf, T_SNARE, bar_tick + m, 82, 38, 0, 62.0 + p2_boost, 0, 0, total_ticks);
                        }
                    }
                }
                AfterglowStyle::Drift => {
                    let kicks: &[u32] = if drop2_phase2 {
                        &[0, 3 * sixteenth, beat + eighth, 2 * beat + eighth, 3 * beat + eighth]
                    } else {
                        &[0, beat + eighth, 2 * beat + eighth, 3 * beat + eighth]
                    };
                    for &k in kicks {
                        if k < active_limit {
                            push_note(buf, T_KICK, bar_tick + k, 185, 36, 0, 114.0, 0, 0, total_ticks);
                        }
                    }
                    for &s in &[beat, 3 * beat] {
                        if s < active_limit {
                            push_note(buf, T_SNARE, bar_tick + s, 180, 38, 0, 106.0, 0, 0, total_ticks);
                        }
                    }
                }
            }

            // Escalated 16th-drive hats with off-beat open-hat shimmer (longer gate = open hat!)
            let mut step = 0u32;
            while step * sixteenth < active_limit {
                let sw = if step % 2 == 1 { swing / 2 } else { 0 };
                let off_base = step * sixteenth + sw;
                let is_open_offbeat = step % 4 == 2;
                let hit = step % 2 == 0
                    || drop2_phase2
                    || (step % 4 == 3 && rng.unit() < 0.72)
                    || (weirdness >= 0.65 && step % 5 == 3);
                if hit {
                    if let Some(off) = placed(off_base, jitter(rng, 6), active_limit) {
                        let (dur, vel) = if is_open_offbeat {
                            (
                                if drop2_phase2 { 215 } else { 170 },
                                82.0 + p2_boost + 14.0 * rng.unit(),
                            )
                        } else if step % 2 == 0 {
                            (72, 52.0 + 18.0 * rng.unit())
                        } else {
                            (58, 36.0 + 18.0 * rng.unit())
                        };
                        push_note(buf, T_HAT, bar_tick + off, dur, 42, 0, vel, 0, 0, total_ticks);
                    }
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
/// self-samples causally into Act III clouds/preview chops and Act IV foreground
/// central hook, mixes via the Autonomous Spectral Mixing Desk, and exports a
/// verified bundle to `out`.
pub fn generate(out: &Path, opts: &AfterglowOptions) -> Result<AfterglowReport> {
    generate_with_voices(out, opts, None)
}

/// Resolve an optional voice seed before the first causal listening window.
pub fn generate_with_voices(
    out: &Path,
    opts: &AfterglowOptions,
    voice_seed: Option<u64>,
) -> Result<AfterglowReport> {
    generate_with_coda(out, opts, voice_seed, false)
}

/// Optionally answer the first coda call in the remaining two-bar epochs.
/// The first call, earlier feedback, voice selection and RNG streams are unchanged.
pub fn generate_with_coda(
    out: &Path,
    opts: &AfterglowOptions,
    voice_seed: Option<u64>,
    coda_answer: bool,
) -> Result<AfterglowReport> {
    opts.validate()?;
    let w = opts.weirdness;
    let spec = style_spec(opts.style, w);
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
    let base = 48 + (i32::from(root_midi) - 48).rem_euclid(12) as u8;
    let tempo_us = (60_000_000.0 / spec.bpm).round() as u32;

    // Style-specific dramatic macro-arc aligned to 2-bar epochs
    let arc = compute_macro_arc(opts.style, opts.bars, w);
    let act1_end = arc.act1_end;
    let act2_end = arc.act2_end;
    let act3_end = arc.act3_end;
    let coda_start = arc.coda_start;

    // Drift bar-aligned odd-meter shifts (4/4 -> 7/8 -> 5/4 -> 4/4) when weirdness >= 0.45
    let mut timing = Vec::new();
    let mut meter_shift = None;
    if opts.style == AfterglowStyle::Drift && w >= 0.45 && opts.bars >= 16 {
        if let Some(bar_7_8) = arc.drift_7_8_bar {
            timing.push(TimingChange {
                bar: bar_7_8,
                tempo_us,
                meter: [7, 8],
            });
        }
        let act3_meter = if w >= 0.72 && arc.drift_7_8_bar.is_none() {
            [7, 8]
        } else {
            [5, 4]
        };
        timing.push(TimingChange {
            bar: act2_end,
            tempo_us,
            meter: act3_meter,
        });
        timing.push(TimingChange {
            bar: act3_end,
            tempo_us,
            meter: [4, 4],
        });
        meter_shift = Some(act3_meter);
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

    let motif = seeded_motif(opts.style, w, &mut melody_rng);
    let mut tracks = build_tracks(opts.style, opts);
    if let Some(seed) = voice_seed {
        music::voices::randomize(&mut tracks, seed);
    }

    let mut score = Score {
        schema: 2,
        seed: opts.seed,
        bars: opts.bars,
        tempo_us,
        meter: [4, 4],
        timing,
        genre,
        creativity: w,
        root_midi,
        motif: motif.clone(),
        phrases: Vec::new(),
        sections,
        harmony: Vec::new(),
        master_glue: true,
        room: Some(Room {
            mode: RoomMode::Hall,
            decay_s: Some(3.8),
            damping_hz: Some(5400.0),
            low_cut_hz: Some(220.0),
            pre_delay_ms: 36,
        }),
        tracks,
    };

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

    // Chamber stiffness scales smoothly from pure harmonic choir (0.08) to crystalline glass resonator (0.98)
    let chamber_weirdness = (0.06 + 0.94 * w * w.sqrt()).clamp(0.06, 0.99);
    let root_hz = f64::from(Pitch { midi: base.saturating_sub(12), cents: 0 }.hz()).clamp(45.0, 165.0);
    let mut chamber = ModalChamber::new(
        rate,
        root_hz,
        chamber_weirdness,
        derive(opts.seed, &[0x4146_4743_4841_4d42]),
    );
    let chamber_gain = (0.36 + 0.34 * w) * opts.chamber;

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
    let mut last_chord = if w >= 0.72 { 11 } else { 0 };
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
    let mut act_epoch_counter = [0usize; 5];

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
        let drop2_phase2 = act == 4 && !is_coda && b_start >= arc.drop2_phase2;
        let ep_in_act = act_epoch_counter[act as usize];
        act_epoch_counter[act as usize] += 1;

        // Latch primary acoustic discovery upon entering Act III (strictly from Acts I-II audio!)
        if act == 3 && act3_primary_pc.is_none() && opts.listen_coupling > 0.0 {
            if let Some(primary) = discoveries.primary() {
                act3_primary_pc = Some(primary.adopted_midi % 12);
            }
        }

        // ---- 1. HARMONY & LOOM (with 3-tier weirdness, congestion relief & reharmonization) ----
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
            w,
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

        let voicing_opened = prev_congested && opts.listen_coupling > 0.0 && !is_coda;
        if voicing_opened || drop2_phase2 {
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

        // Loom Glass + Loom Pad lush sustained walls
        let glass_dur = ep_dur_ticks.saturating_sub(80).max(PPQ);
        let glass_vel = match act {
            1 => 84.0,
            2 => 88.0,
            3 => 78.0,
            _ if is_coda => 72.0,
            _ if drop2_phase2 => 98.0,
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
        for (pi, &midi) in [voicing[1], voicing[3]].iter().enumerate() {
            let lift = if act == 3 || act == 4 { 12 } else { 0 };
            let pad_midi = clamp_midi(i32::from(midi) + lift);
            push_note(
                &mut staged_notes,
                T_PAD,
                ep_tick_start + (pi as u32) * 48,
                ep_dur_ticks.saturating_sub(64).max(PPQ),
                pad_midi,
                0,
                if is_coda { 64.0 } else if drop2_phase2 { 84.0 } else { 76.0 - (pi as f32) * 4.0 },
                0,
                0,
                total_ticks,
            );
        }

        // Expressive epoch automation (warm ceiling for Prism, bold sweeps at high weirdness)
        let act_open: f32 = match act {
            1 => 0.42,
            2 => 0.58,
            3 => 0.48,
            _ if is_coda => 0.34,
            _ if drop2_phase2 => 0.80,
            _ => 0.68,
        };
        let prism_cap = if opts.style == AfterglowStyle::Prism { 0.64 } else { 0.90 };
        let glass_tone = (act_open + if voicing_opened { 0.12 } else { 0.0 } + (w - 0.4) * 0.18)
            .clamp(0.20, prism_cap);
        let glass_gain = if is_coda {
            0.52
        } else if voicing_opened {
            0.78
        } else if act == 3 {
            0.74
        } else if drop2_phase2 {
            0.94
        } else {
            0.88
        };
        push_auto(&mut staged_auto, T_GLASS, ep_tick_start, ControlTarget::Tone, glass_tone, total_ticks);
        push_auto(
            &mut staged_auto,
            T_GLASS,
            ep_tick_start,
            ControlTarget::Motion,
            (0.32 + 0.30 * act_open + 0.34 * w).clamp(0.22, 0.94),
            total_ticks,
        );
        push_auto(&mut staged_auto, T_GLASS, ep_tick_start, ControlTarget::Gain, glass_gain, total_ticks);
        push_auto(
            &mut staged_auto,
            T_PAD,
            ep_tick_start,
            ControlTarget::Tone,
            (act_open * 0.82 + (w - 0.3) * 0.14).clamp(0.20, prism_cap),
            total_ticks,
        );
        push_auto(
            &mut staged_auto,
            T_PAD,
            ep_tick_start,
            ControlTarget::Gain,
            if is_coda { 0.62 } else { 0.90 },
            total_ticks,
        );
        push_auto(
            &mut staged_auto,
            T_CANTOR,
            ep_tick_start,
            ControlTarget::Tone,
            (0.36 + 0.38 * act_open + (w - 0.4) * 0.16).clamp(0.22, prism_cap),
            total_ticks,
        );
        push_auto(
            &mut staged_auto,
            T_CANTOR,
            ep_tick_start,
            ControlTarget::Motion,
            (0.35 + 0.32 * opts.sustain + 0.24 * w).clamp(0.24, 0.94),
            total_ticks,
        );
        push_auto(&mut staged_auto, T_CANTOR, ep_tick_start, ControlTarget::Gain, 1.0, total_ticks);
        push_auto(&mut staged_auto, T_TOUCH, ep_tick_start, ControlTarget::Gain, 1.0, total_ticks);
        push_auto(&mut staged_auto, T_BASS, ep_tick_start, ControlTarget::Gain, 1.0, total_ticks);

        // ---- 2. CANTOR LEAD + TOUCH: True A - A' - B - C Evolving Phrasing ----
        let mut cantor_epoch_hz: Vec<f32> = Vec::new();
        let mut cantor_last_end = ep_tick_start;
        if !is_coda {
            // A (0): statement | A' (1): upward climb | B (2): syncopated contrasting answer | C (3): soaring cadence
            let phrase_form = ep_in_act % 4;
            let phrase_steps: Vec<(u32, usize, f32, i16, f32)> = match (act, phrase_form) {
                // (tick_offset, motif_idx, hold_beats, extra_semitones, vel_scale)
                (1, 0) => vec![
                    (0, 0, 1.45, 0, 0.88),
                    (PPQ + PPQ / 2, 1, 1.25, 0, 0.80),
                    (3 * PPQ, 2, 2.40, 0, 0.96),
                ],
                (1, 1) => vec![
                    (PPQ / 2, 1, 1.15, 0, 0.84),
                    (2 * PPQ, 2, 1.25, 2, 0.92),
                    (3 * PPQ + PPQ / 2, 3, 2.20, 5, 1.00),
                ],
                (1, _) => vec![
                    (PPQ, 4, 1.60, 0, 0.82),
                    (3 * PPQ, 0, 2.60, 12, 0.94),
                ],
                (2, 0) => vec![
                    // A: clear lyrical hook with breathing rest in bar 2
                    (0, 0, 0.95, 0, 0.94),
                    (PPQ + PPQ / 4, 2, 0.85, 0, 0.86),
                    (2 * PPQ + PPQ / 2, 1, 1.30, 0, 0.98),
                    (4 * PPQ, 3, 1.85, 0, 0.92),
                ],
                (2, 1) => vec![
                    // A': syncopated pickup climbing higher
                    (PPQ / 2, 0, 0.85, 0, 0.88),
                    (PPQ + PPQ / 2, 2, 0.90, 3, 0.96),
                    (2 * PPQ + 3 * PPQ / 4, 3, 1.15, 5, 1.04),
                    (4 * PPQ + PPQ / 2, 4, 1.70, 0, 0.90),
                ],
                (2, 2) => vec![
                    // B: spacious contrasting descending call leaving huge pocket for Scavenger!
                    (PPQ, 3, 1.35, 7, 0.95),
                    (2 * PPQ + PPQ / 2, 2, 1.10, 0, 0.84),
                    (4 * PPQ, 0, 1.65, 0, 0.90),
                ],
                (2, _) => vec![
                    // C: expressive tension resolution
                    (0, 1, 0.80, 0, 0.88),
                    (PPQ, 4, 0.85, 5, 0.94),
                    (2 * PPQ, 2, 1.20, 7, 1.04),
                    (3 * PPQ + PPQ / 2, 0, 2.10, 12, 0.98),
                ],
                (3, 0) => vec![
                    // Act III: sparse airy floating question leaving center wide open for clouds + Scavenger
                    (PPQ / 2, 2, 2.10, 12, 0.84),
                    (3 * PPQ + PPQ / 2, 4, 2.20, 0, 0.78),
                ],
                (3, _) => vec![
                    (PPQ, 3, 1.80, 12, 0.86),
                    (4 * PPQ, 1, 2.00, 7, 0.82),
                ],
                _ if drop2_phase2 => vec![
                    // Act IV Phase 2: soaring euphoric upper counterpoint weaving around Self-Sampled Hook!
                    (PPQ / 2, 2, 1.50, 12, 1.02),
                    (3 * PPQ + PPQ / 2, 3, 1.30, 12, 0.96),
                    (5 * PPQ + PPQ / 2, 0, 1.80, 12, 1.04),
                ],
                _ => vec![
                    // Act IV Phase 1: conversational counterpoint breathing around Self-Sampled Hook!
                    (PPQ / 2, 2, 1.40, 0, 0.90),
                    (4 * PPQ + PPQ / 2, 0, 1.85, 12, 0.94),
                ],
            };

            let allow_glide = spec.cantor_kind == Kind::AirChoir;
            let mut prev_midi: Option<i16> = None;
            for (ni, &(offset, m_idx, hold_beats, extra_st, vel_scale)) in
                phrase_steps.iter().enumerate()
            {
                // High weirdness adds subtle phrasing anticipation / inversion
                let weird_shift_ticks = if w >= 0.68 && ni % 2 == 1 {
                    PPQ / 4
                } else {
                    0
                };
                let tick = ep_tick_start + offset + weird_shift_ticks;
                if tick + PPQ / 2 >= ep_tick_end {
                    break;
                }
                let raw_step = motif[m_idx % motif.len()];
                let weird_leap: i16 = if w >= 0.70 && ni == phrase_steps.len() - 1 {
                    if ep_in_act % 2 == 0 { 6 } else { -5 }
                } else {
                    0
                };
                let midi = fold_midi_register(
                    i32::from(base) + 12 + i32::from(raw_step + extra_st + weird_leap),
                    i32::from(base) + 10,
                    i32::from(base) + 33,
                );
                let dur_beats = hold_beats * (0.64 + 0.62 * opts.sustain);
                let max_slot = if ni + 1 < phrase_steps.len() {
                    phrase_steps[ni + 1]
                        .0
                        .saturating_sub(offset)
                        .saturating_sub(96)
                } else {
                    ep_tick_end.saturating_sub(tick).saturating_sub(PPQ / 2)
                };
                let dur = ((dur_beats * PPQ as f32) as u32)
                    .min(max_slot.max(PPQ / 2))
                    .min(ep_tick_end.saturating_sub(tick));
                if dur < PPQ / 4 {
                    continue;
                }
                // Lyrical glides ONLY on AirChoir upward leaps — ZERO robotic/chirping glides on ConcertGrand!
                let (glide_cents, glide_ms) = if allow_glide {
                    match prev_midi {
                        Some(pm) if i16::from(midi) > pm && ni == phrase_steps.len() - 1 => {
                            (((pm - i16::from(midi)) * 35).clamp(-140, -35), 90)
                        }
                        None if act == 1 || act == 3 => (-30, 75),
                        _ => (0, 0),
                    }
                } else {
                    (0, 0)
                };
                let vel = (96.0 * vel_scale).clamp(62.0, 112.0);
                let note_cents = if w >= 0.72 && ni == phrase_steps.len() - 1 {
                    if ep_in_act % 2 == 0 { 16 } else { -18 }
                } else {
                    0
                };
                push_note(
                    &mut staged_notes,
                    T_CANTOR,
                    tick,
                    dur,
                    midi,
                    note_cents,
                    vel,
                    glide_cents,
                    glide_ms,
                    total_ticks,
                );
                cantor_epoch_hz.push(Pitch { midi, cents: note_cents }.hz());
                cantor_last_end = cantor_last_end.max(tick + dur);

                // Tactile touch accent on phrase climax landings (in Drift, only sustained cadence peak!)
                let do_touch = if opts.style == AfterglowStyle::Drift {
                    ni == phrase_steps.len() - 1 && dur >= PPQ
                } else {
                    ni == 0 || ni == phrase_steps.len() - 1
                };
                if do_touch {
                    let touch_midi = if opts.style == AfterglowStyle::Drift {
                        clamp_midi(i32::from(midi) + 12)
                    } else {
                        midi
                    };
                    push_note(
                        &mut staged_notes,
                        T_TOUCH,
                        tick,
                        if opts.style == AfterglowStyle::Drift {
                            dur
                        } else {
                            (dur / 2).clamp(PPQ / 3, PPQ + PPQ / 2)
                        },
                        touch_midi,
                        note_cents,
                        vel * 0.76,
                        0,
                        0,
                        total_ticks,
                    );
                }
                prev_midi = Some(i16::from(midi));
            }
        }

        // ---- 3. SCAVENGER REPLIES (Real Acoustic Discoveries + Weirdness Polyrhythms!) ----
        if epoch_idx >= 1 {
            let reply_start = (cantor_last_end + PPQ / 4)
                .max(ep_tick_start + ep_dur_ticks / 2)
                .min(ep_tick_end.saturating_sub(PPQ));
            if opts.listen_coupling > 0.0 {
                if let Some(disc) = discoveries.latest().cloned() {
                    let reply_notes: Vec<(u32, u32, u8, i16, f32)> = if is_coda {
                        let primary = discoveries.primary().cloned().unwrap_or(disc.clone());
                        vec![(
                            ep_tick_start + PPQ,
                            PPQ * 2,
                            primary.adopted_midi,
                            primary.adopted_cents,
                            70.0,
                        )]
                    } else if w >= 0.68 {
                        // High weirdness: polyrhythmic dotted-eighth (720t) / 5-against-4 (768t) accents + wide leaps!
                        let top = discoveries.top_distinct(3);
                        let d2 = top.get(1).unwrap_or(&disc);
                        let d3 = top.get(2).unwrap_or(&disc);
                        let poly_step = if ep_in_act % 2 == 0 { 720u32 } else { 768u32 };
                        let p0 = ep_tick_start + poly_step;
                        let p1 = p0 + poly_step;
                        let p2 = p1 + poly_step;
                        let p3 = (p2 + poly_step).min(ep_tick_end.saturating_sub(PPQ / 2));
                        vec![
                            (p0, 620, disc.adopted_midi, disc.adopted_cents, 92.0),
                            (p1, 560, clamp_midi(i32::from(d2.adopted_midi) + 7), d2.adopted_cents, 88.0),
                            (p2, 640, clamp_midi(i32::from(d3.adopted_midi) + 11), d3.adopted_cents, 96.0),
                            (p3, 720, disc.adopted_midi, disc.adopted_cents, 86.0),
                        ]
                    } else if act == 4 {
                        let top = discoveries.top_distinct(2);
                        let second = top.get(1).unwrap_or(&disc);
                        let lift = if drop2_phase2 { 12 } else { 0 };
                        vec![
                            (
                                ep_tick_start + PPQ + PPQ / 2,
                                PPQ,
                                clamp_midi(i32::from(disc.adopted_midi) + lift),
                                disc.adopted_cents,
                                88.0,
                            ),
                            (
                                ep_tick_start + 3 * PPQ + PPQ / 4,
                                PPQ + PPQ / 4,
                                second.adopted_midi,
                                second.adopted_cents,
                                94.0,
                            ),
                            (
                                reply_start,
                                PPQ + PPQ / 4,
                                clamp_midi(i32::from(disc.adopted_midi) + 12),
                                disc.adopted_cents,
                                84.0,
                            ),
                        ]
                    } else {
                        let alt_step = if scav_rng.unit() < 0.55 { 7 } else { 12 };
                        let second_midi = clamp_midi(i32::from(disc.adopted_midi) + alt_step);
                        vec![
                            (reply_start, PPQ, disc.adopted_midi, disc.adopted_cents, 90.0),
                            (
                                reply_start + PPQ / 2 + PPQ / 4,
                                PPQ + PPQ / 2,
                                second_midi,
                                disc.adopted_cents,
                                82.0,
                            ),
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
                            let echo_t = rt + if w >= 0.68 { 360 } else { PPQ / 2 };
                            if echo_t + PPQ / 3 < ep_tick_end {
                                let orbit_midi = clamp_midi(
                                    i32::from(rmidi)
                                        + if w >= 0.68 {
                                            7
                                        } else if rmidi < 78 {
                                            12
                                        } else {
                                            0
                                        },
                                );
                                push_note(
                                    &mut staged_notes,
                                    T_ORBIT,
                                    echo_t,
                                    (rdur + PPQ / 2).min(ep_tick_end - echo_t),
                                    orbit_midi,
                                    rc,
                                    rvel * (0.68 + 0.24 * w),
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

        // ---- 4. ANCHOR BASS, TURNAROUNDS, OBSIDIAN VACUUM & HUMANIZED GROOVE ----
        let bass_midi = clamp_midi(i32::from(chord_root) - 12);
        let obs_vac_drop1 = opts.style == AfterglowStyle::Obsidian && b_end == act1_end;
        let obs_vac_drop2 = opts.style == AfterglowStyle::Obsidian && b_end == act3_end;

        if is_coda {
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
                let bar_is_coda = b >= coda_start;
                let is_turnaround = !bar_is_coda
                    && (b + 1 == act1_end
                        || b + 1 == act3_end
                        || (act == 4 && b + 1 == arc.drop2_phase2)
                        || (act == 4 && bar_in_act > 0 && (bar_in_act + 1) % 4 == 0 && b + 1 < coda_start));
                let vac_beats = if b + 1 == act1_end && obs_vac_drop1 {
                    1
                } else if b + 1 == act3_end && obs_vac_drop2 {
                    2
                } else {
                    0
                };

                // Anchor bass escalation from Drop 1 -> Drop 2 Phase 1 -> Drop 2 Phase 2
                if !bar_is_coda {
                    match (act, opts.style) {
                        (1, _) => {
                            if b == b_start {
                                let d = ep_dur_ticks
                                    .saturating_sub(if obs_vac_drop1 { PPQ + 60 } else { 120 })
                                    .max(PPQ);
                                push_note(
                                    &mut staged_notes,
                                    T_BASS,
                                    bt,
                                    d,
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
                                let d = ep_dur_ticks
                                    .saturating_sub(if obs_vac_drop2 { 2 * PPQ + 60 } else { 140 })
                                    .max(PPQ);
                                push_note(
                                    &mut staged_notes,
                                    T_BASS,
                                    bt,
                                    d,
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
                            let pattern: &[(u32, i16, u32)] = if drop2_phase2 {
                                &[
                                    (0, 0, PPQ / 2 + PPQ / 4),
                                    (PPQ, 12, PPQ / 2),
                                    (PPQ + 3 * PPQ / 4, 7, PPQ / 2),
                                    (2 * PPQ + PPQ / 2, 0, PPQ / 2 + PPQ / 4),
                                    (3 * PPQ + PPQ / 4, 12, PPQ / 2 - 40),
                                ]
                            } else {
                                &[
                                    (0, 0, PPQ / 2 + PPQ / 4),
                                    (PPQ + PPQ / 2, 12, PPQ / 2),
                                    (2 * PPQ + PPQ / 2, 0, PPQ / 2 + PPQ / 4),
                                    (3 * PPQ + PPQ / 2, 7, PPQ / 2 - 40),
                                ]
                            };
                            for &(off, semi, d) in pattern {
                                if off < blen {
                                    push_note(
                                        &mut staged_notes,
                                        T_BASS,
                                        bt + off,
                                        d.min(blen - off),
                                        clamp_midi(i32::from(bass_midi) + i32::from(semi)),
                                        0,
                                        if drop2_phase2 { 108.0 } else if act == 4 { 104.0 } else { 96.0 },
                                        0,
                                        0,
                                        total_ticks,
                                    );
                                }
                            }
                        }
                        _ => {
                            let split = act == 4 || bass_rng.unit() < 0.52;
                            if split && blen >= 3 * PPQ {
                                let first_dur = 2 * PPQ + PPQ / 4;
                                push_note(
                                    &mut staged_notes,
                                    T_BASS,
                                    bt,
                                    first_dur,
                                    bass_midi,
                                    0,
                                    if drop2_phase2 { 110.0 } else if act == 4 { 105.0 } else { 98.0 },
                                    -140,
                                    130,
                                    total_ticks,
                                );
                                let second_off = 2 * PPQ + PPQ / 2;
                                let oct_jump = if drop2_phase2 || (act == 4 && bar_in_act % 2 == 1) {
                                    12
                                } else {
                                    0
                                };
                                push_note(
                                    &mut staged_notes,
                                    T_BASS,
                                    bt + second_off,
                                    blen.saturating_sub(second_off + 96).max(PPQ / 2),
                                    clamp_midi(i32::from(bass_midi) + oct_jump),
                                    0,
                                    if drop2_phase2 { 104.0 } else { 96.0 },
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
                }

                schedule_groove_bar(
                    &mut staged_notes,
                    bt,
                    blen,
                    act,
                    bar_in_act,
                    drop2_phase2,
                    is_turnaround,
                    vac_beats,
                    opts.style,
                    spec.swing_ticks,
                    w,
                    bar_is_coda,
                    total_ticks,
                    &mut groove_rng,
                );
            }
        }

        // Obsidian dead-silence impact vacuum before Drop 1 (1 beat) and Drop 2 (2 beats)!
        if obs_vac_drop1 || obs_vac_drop2 {
            let vac_ticks = if obs_vac_drop2 { 2 * PPQ } else { PPQ };
            if ep_dur_ticks > vac_ticks + 120 {
                let vac_start = ep_tick_end - vac_ticks;
                for tr in [T_GLASS, T_PAD, T_BASS, T_CANTOR, T_TOUCH] {
                    let hold_g = if tr == T_GLASS {
                        glass_gain
                    } else if tr == T_PAD {
                        0.90
                    } else {
                        1.0
                    };
                    push_auto(&mut staged_auto, tr, vac_start - 48, ControlTarget::Gain, hold_g, total_ticks);
                    push_auto(&mut staged_auto, tr, vac_start, ControlTarget::Gain, 0.0, total_ticks);
                    push_auto(&mut staged_auto, tr, ep_tick_end - 24, ControlTarget::Gain, 0.0, total_ticks);
                }
            }
        }

        // Transitions: SubBoom impacts, Riser swells, and natural Crash decay tails!
        if b_start == 0 {
            push_note(&mut staged_notes, T_SUB, ep_tick_start, PPQ * 2, bass_midi, 0, 82.0, 0, 0, total_ticks);
        }
        if b_end == act1_end || b_end == act3_end {
            let vac_trim = if obs_vac_drop2 {
                2 * PPQ + 40
            } else if obs_vac_drop1 {
                PPQ + 40
            } else {
                80
            };
            let riser_start = ep_tick_start + ep_dur_ticks / 4;
            let riser_dur = ep_tick_end.saturating_sub(riser_start + vac_trim);
            if riser_dur >= PPQ {
                push_note(
                    &mut staged_notes,
                    T_RISER,
                    riser_start,
                    riser_dur,
                    pitch_off(base, 12),
                    0,
                    if b_end == act3_end { 104.0 } else { 88.0 },
                    0,
                    0,
                    total_ticks,
                );
            }
        }
        if b_start == act1_end {
            push_note(&mut staged_notes, T_SUB, ep_tick_start, PPQ * 2, bass_midi, 0, 110.0, 0, 0, total_ticks);
            push_note(&mut staged_notes, T_CRASH, ep_tick_start, PPQ * 3, 49, 0, 90.0, 0, 0, total_ticks);
        }
        // Natural cymbal tail entering breakdown (eliminates cliff-edge drum cutoff!)
        if b_start == act2_end {
            push_note(&mut staged_notes, T_CRASH, ep_tick_start, PPQ * 4, 49, 0, 74.0, 0, 0, total_ticks);
        }
        // Big apotheosis drop impact & Phase 2 peak crash!
        if b_start == act3_end {
            push_note(&mut staged_notes, T_SUB, ep_tick_start, PPQ * 3, bass_midi, 0, 120.0, 0, 0, total_ticks);
            push_note(&mut staged_notes, T_CRASH, ep_tick_start, PPQ * 4, 49, 0, 108.0, 0, 0, total_ticks);
        } else if act == 4 && !is_coda && b_start == arc.drop2_phase2 {
            push_note(&mut staged_notes, T_SUB, ep_tick_start, PPQ * 3, bass_midi, 0, 112.0, 0, 0, total_ticks);
            push_note(&mut staged_notes, T_CRASH, ep_tick_start, PPQ * 4, 49, 0, 96.0, 0, 0, total_ticks);
        }
        // Natural cymbal bloom entering Coda (smooth drum release!)
        if b_start == coda_start {
            push_note(&mut staged_notes, T_CRASH, ep_tick_start, PPQ * 4, 49, 0, 70.0, 0, 0, total_ticks);
        }

        if coda_answer && is_coda && b_start > coda_start {
            // Let Cantor descend through the current voicing. Leave an
            // empty exchange before the last, softer sustained tonic.
            staged_notes[T_SCAV].clear();
            staged_notes[T_ORBIT].clear();
            if b_end == opts.bars {
                staged_notes[T_BASS].clear();
                staged_notes[T_GLASS].truncate(2);
                push_note(
                    &mut staged_notes, T_CANTOR, ep_tick_start + ep_dur_ticks / 8,
                    ep_dur_ticks * 5 / 8, pitch_off(chord_root, 12), 0, 66.0, -85, 130, ep_tick_end,
                );
            } else if (b_start - coda_start) % 4 == 2 {
                for (step, pitch, gate, velocity) in [
                    (2, voicing[3], 2, 78.0),
                    (5, voicing[2], 1, 69.0),
                    (7, voicing[1], 4, 75.0),
                ] {
                    push_note(
                        &mut staged_notes, T_CANTOR, ep_tick_start + ep_dur_ticks * step / 16,
                        ep_dur_ticks * gate / 16, pitch, 0, velocity, 0, 0, ep_tick_end,
                    );
                }
            } else {
                staged_notes[T_BASS].clear();
                staged_notes[T_GLASS].clear();
            }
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
            (T_CANTOR, 0.48),
            (T_TOUCH, 0.36),
            (T_SCAV, 0.46),
            (T_ORBIT, 0.42),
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
        for (dst, &[l, r]) in chamber_stem[ep_frame_start..ep_frame_end]
            .iter_mut()
            .zip(chamber_raw.iter())
        {
            dst[0] = l * chamber_gain;
            dst[1] = r * chamber_gain;
        }

        // ---- 6. STRICTLY CAUSAL SELF-SAMPLING: FOREGROUND CLOUDS + BRIDGE CHOPS + DROP 2 HOOK ----
        // Act III granular shimmer clouds + bridge call-and-response chops (strictly from Acts I-II!)
        if !clouds_rendered && b_start >= act2_end {
            clouds_rendered = true;
            let past_end = ep_frame_start;
            let act3_end_frame = score.frame(bar_ticks_bounds[act3_end as usize], rate);
            if past_end >= 2048 && act3_end_frame > ep_frame_start + 512 {
                let mut cloud_src = vec![[0.0_f32; 2]; past_end];
                for i in 0..past_end {
                    cloud_src[i][0] = 0.62 * track_stems[T_CANTOR][i][0]
                        + 0.28 * track_stems[T_TOUCH][i][0]
                        + 0.34 * track_stems[T_GLASS][i][0]
                        + 0.24 * chamber_stem[i][0];
                    cloud_src[i][1] = 0.62 * track_stems[T_CANTOR][i][1]
                        + 0.28 * track_stems[T_TOUCH][i][1]
                        + 0.34 * track_stems[T_GLASS][i][1]
                        + 0.24 * chamber_stem[i][1];
                }
                let src_win = ((1.50 * rate as f32) as usize)
                    .min(past_end / 2)
                    .max(1024)
                    .min(past_end);
                let (s0, s1) = sampler::find_richest_sustain(&cloud_src, 0, past_end, src_win)
                    .unwrap_or((past_end.saturating_sub(src_win), past_end));

                // Strictly causal normalization of the extracted sustain pool!
                normalize_causal_slice(&mut cloud_src, s0, s1, 0.20, 0.52);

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
                // Audible lush stereo shimmer clouds (~-22 to -18 dBFS)
                let intensity = 0.58 + 0.26 * opts.space;
                let mut regions = Vec::new();
                if mid_frame > ep_frame_start + 256 {
                    regions.push(CloudRegion {
                        source_start: s0,
                        source_end: s1,
                        dest_start: ep_frame_start,
                        dest_end: mid_frame,
                        shift_semitones: shift_st * 0.25,
                        weirdness: w,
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
                        shift_semitones: if w >= 0.68 { shift_st * 0.5 } else { 0.0 },
                        weirdness: w,
                        intensity: intensity * 1.15,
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

                // Act III Bridge Preview Chops: let the listener HEAR the discovered resonance
                // answer Scavenger as vocal chops right before Drop 2 erupts!
                let bridge_obs = desk::analyze_tail_spectrum(
                    &cloud_src[s0..s1],
                    rate,
                    &[],
                    120.0,
                    1200.0,
                );
                let ideal_src_hz = Pitch { midi: pitch_off(base, 12), cents: 0 }.hz();
                let mut bridge_src_hz = bridge_obs.peaks.first().map_or(ideal_src_hz, |p| p.hz);
                while bridge_src_hz > ideal_src_hz * 2.1 {
                    bridge_src_hz *= 0.5;
                }
                while bridge_src_hz < ideal_src_hz * 0.55 {
                    bridge_src_hz *= 2.0;
                }

                let preview_pitches: Vec<(u8, i16)> =
                    if opts.listen_coupling > 0.0 && !discoveries.items.is_empty() {
                        discoveries
                            .top_distinct(3)
                            .into_iter()
                            .map(|d| (d.adopted_midi, d.adopted_cents))
                            .collect()
                    } else {
                        vec![
                            (pitch_off(base, 12 + motif[0]), 0),
                            (pitch_off(base, 12 + motif[2 % motif.len()]), 0),
                        ]
                    };

                let act3_start_tick = bar_ticks_bounds[act2_end as usize];
                let act3_end_tick = bar_ticks_bounds[act3_end as usize];
                let bridge_mid_tick = act3_start_tick + (act3_end_tick - act3_start_tick) / 2;
                let mut bridge_buf = vec![[0.0_f32; 2]; total_frames];
                let mut bridge_count = 0usize;
                for k in 0..2u32 {
                    let t_at = bridge_mid_tick + k * (PPQ * 2);
                    if t_at + PPQ + PPQ / 2 >= act3_end_tick {
                        break;
                    }
                    let d0 = score.frame(t_at, rate);
                    let d1 = score.frame(t_at + PPQ + PPQ / 2, rate).min(act3_end_frame);
                    if d0 >= s1 && d1 > d0 + 64 {
                        let (pm, pc) = preview_pitches[(k as usize) % preview_pitches.len()];
                        let sl = HookSlice {
                            source_start: s0,
                            source_end: s1,
                            source_hz: bridge_src_hz,
                            dest_start: d0,
                            dest_frames: d1 - d0,
                            target_hz: Pitch { midi: pm, cents: pc }.hz(),
                            pan: if k % 2 == 0 { -0.40 } else { 0.40 },
                            level: 0.40,
                            scoop_semitones: if k % 2 == 0 { -0.8 } else { 0.4 },
                        };
                        bridge_count += render_silky_hook_slice(
                            &cloud_src,
                            &sl,
                            rate,
                            0.075,
                            0.200,
                            &mut bridge_buf,
                        )?;
                    }
                }
                if bridge_count > 0 {
                    let dot8 = score.frame(PPQ * 3 / 4, rate);
                    apply_vocal_ghost_fx(&mut bridge_buf, ep_frame_start, rate, opts.style, dot8);
                    for i in ep_frame_start..total_frames {
                        self_sample_stem[i][0] += bridge_buf[i][0];
                        self_sample_stem[i][1] += bridge_buf[i][1];
                    }
                    total_hook_slices += bridge_count;
                }
            }
        }

        // Act IV Silky, Sparse Vocal-Ghost Self-Sampled Central Hook (4-bar Call-and-Response!)
        if !hook_rendered && b_start >= act3_end && coda_start > act3_end {
            hook_rendered = true;
            let act2_end_frame = score.frame(bar_ticks_bounds[act2_end as usize], rate);
            let past_limit = act2_end_frame.min(ep_frame_start);
            if past_limit >= 2048 {
                // Pure breathy vocal/choir + silky pad + chamber sustain (zero harsh pluck or brass buzz!)
                let mut hook_src = vec![[0.0_f32; 2]; past_limit];
                for i in 0..past_limit {
                    hook_src[i][0] = 0.78 * track_stems[T_CANTOR][i][0]
                        + 0.28 * track_stems[T_PAD][i][0]
                        + 0.22 * chamber_stem[i][0];
                    hook_src[i][1] = 0.78 * track_stems[T_CANTOR][i][1]
                        + 0.28 * track_stems[T_PAD][i][1]
                        + 0.22 * chamber_stem[i][1];
                }
                let win_frames = ((1.50 * rate as f32) as usize)
                    .min(past_limit / 2)
                    .max(1024)
                    .min(past_limit);
                let (h_start, h_end) =
                    sampler::find_richest_sustain(&hook_src, 0, past_limit, win_frames)
                        .unwrap_or((past_limit.saturating_sub(win_frames), past_limit));

                // Gentle strictly-causal normalization -> silky warm dynamic vocal source (no brassy saturation!)
                normalize_causal_slice(&mut hook_src, h_start, h_end, 0.16, 0.42);

                let src_obs = desk::analyze_tail_spectrum(
                    &hook_src[h_start..h_end],
                    rate,
                    &[],
                    110.0,
                    1400.0,
                );
                let ideal_vocal_hz = Pitch { midi: pitch_off(base, 14), cents: 0 }.hz();
                let mut source_hz = src_obs
                    .peaks
                    .first()
                    .map_or(ideal_vocal_hz, |p| p.hz.clamp(110.0, 1400.0));
                while source_hz > ideal_vocal_hz * 2.0 {
                    source_hz *= 0.5;
                }
                while source_hz < ideal_vocal_hz * 0.52 {
                    source_hz *= 2.0;
                }

                // Lyrical 5-note discovered-pitch vocabulary vs matched seeded-motif control
                let (hook_mode, hook_pitches): (String, Vec<(u8, i16, Option<usize>)>) =
                    if opts.listen_coupling > 0.0 && !discoveries.items.is_empty() {
                        let top = discoveries.top_distinct(4);
                        let mut seq = Vec::with_capacity(5);
                        for k in 0..5 {
                            let d = &top[k % top.len()];
                            let lift = if k == 4 {
                                if w >= 0.68 { 7 } else { 12 }
                            } else {
                                0
                            };
                            let m = fold_midi_register(
                                i32::from(d.adopted_midi) + lift,
                                i32::from(base) + 12,
                                i32::from(base) + 30,
                            );
                            seq.push((m, d.adopted_cents, Some(d.epoch)));
                        }
                        ("discovered_acoustic".to_owned(), seq)
                    } else {
                        let mut seq = Vec::with_capacity(5);
                        for k in 0..5 {
                            let m = pitch_off(base, 12 + motif[k % motif.len()]);
                            seq.push((m, 0, None));
                        }
                        ("seeded_motif_control".to_owned(), seq)
                    };

                // Style-calibrated level targeting Act IV RMS ~0.038..0.050 (-26 to -28.5 dBFS)
                let style_level: f32 = match opts.style {
                    AfterglowStyle::Velvet => 0.66,
                    AfterglowStyle::Prism => 0.64,
                    AfterglowStyle::Obsidian => 0.72, // Compensates for darker 2.1 kHz warmth LPF
                    AfterglowStyle::Drift => 0.74,
                };

                // 4-bar call-and-response pattern (beats within 4-bar cycle):
                // - Bars 0-1 (beats 0..8): Cantor + HyperGlass soar cleanly; self-sample whispers 2 delicate sustained answers
                // - Bars 2-3 (beats 8..16): self-sample steps forward with a lush 3-note lyrical vocal-ghost phrase!
                // (beat_off, dur_beats, pan_pos, scoop_st, level_mult, pitch_idx)
                const CALL_RESPONSE_4BAR: [(f32, f32, f32, f32, f32, usize); 5] = [
                    (2.50, 1.85, -0.34, -0.6, 0.78, 0), // Bar 0 whisper answer
                    (6.00, 1.75, 0.36, 0.3, 0.74, 1),   // Bar 1 whisper echo
                    (8.00, 1.90, -0.18, -0.9, 1.00, 2), // Bar 2 lyrical phrase start
                    (10.50, 1.80, 0.22, 0.4, 0.96, 3),  // Bar 2.5 soaring turn
                    (12.75, 2.50, -0.08, -0.5, 1.04, 4), // Bar 3 sustained floating bloom!
                ];
                // Compact 2-bar lyrical phrase for short 8..14 bar renders
                const SHORT_2BAR: [(f32, f32, f32, f32, f32, usize); 3] = [
                    (0.50, 1.85, -0.22, -0.8, 0.96, 0),
                    (3.00, 1.75, 0.24, 0.4, 0.94, 2),
                    (5.25, 2.25, -0.10, -0.5, 1.02, 4),
                ];

                let act4_bars = coda_start - act3_end;
                let use_4bar = act4_bars >= 4;
                let step_bars = if use_4bar { 4u32 } else { 2u32 };

                let mut hook_buf = vec![[0.0_f32; 2]; total_frames];
                let mut promoted_notes = Vec::new();
                let mut first_dest_frame: Option<usize> = None;
                let mut rendered = 0usize;
                let mut cycle_bar = act3_end;
                let mut cycle_idx = 0usize;

                while cycle_bar < coda_start {
                    let cyc_tick = bar_ticks_bounds[cycle_bar as usize];
                    let cyc_end_bar = (cycle_bar + step_bars).min(coda_start);
                    let cyc_end_tick = bar_ticks_bounds[cyc_end_bar as usize];
                    let is_first_cycle = cycle_bar == act3_end;
                    let in_phase2 = cycle_bar >= arc.drop2_phase2;
                    let pattern: &[(f32, f32, f32, f32, f32, usize)] =
                        if use_4bar { &CALL_RESPONSE_4BAR } else { &SHORT_2BAR };

                    for (idx, &(beat_off, dur_beats, pan_pos, scoop, l_mult, p_idx)) in
                        pattern.iter().enumerate()
                    {
                        let n_tick = cyc_tick + (beat_off * PPQ as f32).round() as u32;
                        if n_tick + PPQ / 2 >= cyc_end_tick {
                            break;
                        }
                        // Ensure every sustained note is >= 480 ticks (never sharp staccato!)
                        let raw_dur = (dur_beats * PPQ as f32).round() as u32;
                        let n_end = (n_tick + raw_dur.max(PPQ / 2)).min(cyc_end_tick);
                        let d_start = score.frame(n_tick, rate);
                        let d_end = score.frame(n_end, rate).min(total_frames);
                        if d_start < h_end || d_end <= d_start + 64 {
                            continue;
                        }

                        // Subtle lyrical contour variation across 4-bar cycles & Phase 2 octave bloom
                        let varied_idx = (p_idx + if cycle_idx % 2 == 1 && idx == 1 { 1 } else { 0 })
                            % hook_pitches.len();
                        let (base_midi, cents, src_ep) = hook_pitches[varied_idx];
                        let midi = if in_phase2 && idx == pattern.len() - 1 {
                            fold_midi_register(
                                i32::from(base_midi) + 12,
                                i32::from(base) + 12,
                                i32::from(base) + 33,
                            )
                        } else {
                            base_midi
                        };
                        let target_hz = Pitch { midi, cents }.hz();
                        if first_dest_frame.is_none() {
                            first_dest_frame = Some(d_start);
                        }
                        if is_first_cycle {
                            promoted_notes.push(PromotedHookNote {
                                bar_offset_beats: beat_off,
                                midi,
                                cents,
                                target_hz,
                                from_discovery_epoch: src_ep,
                            });
                        }

                        // At weirdness >= 0.72: ONE tasteful soft pickup whisper before Bar-2 phrase entry
                        if w >= 0.72 && use_4bar && idx == 2 && n_tick >= cyc_tick + PPQ / 2 {
                            let pre_tick = n_tick - PPQ / 2;
                            let p0 = score.frame(pre_tick, rate);
                            let p1 = score.frame(n_tick + PPQ / 4, rate).min(total_frames);
                            if p0 >= h_end && p1 > p0 + 64 {
                                let pickup = HookSlice {
                                    source_start: h_start,
                                    source_end: h_end,
                                    source_hz,
                                    dest_start: p0,
                                    dest_frames: p1 - p0,
                                    target_hz,
                                    pan: (-pan_pos * 1.8).clamp(-0.62, 0.62),
                                    level: style_level * 0.45,
                                    scoop_semitones: 0.7,
                                };
                                rendered += render_silky_hook_slice(
                                    &hook_src,
                                    &pickup,
                                    rate,
                                    0.055,
                                    0.150,
                                    &mut hook_buf,
                                )?;
                            }
                        }

                        let phase_mult = if in_phase2 { 1.08 } else { 1.0 };
                        let sl = HookSlice {
                            source_start: h_start,
                            source_end: h_end,
                            source_hz,
                            dest_start: d_start,
                            dest_frames: d_end - d_start,
                            target_hz,
                            pan: pan_pos,
                            level: style_level * l_mult * phase_mult,
                            scoop_semitones: scoop,
                        };
                        rendered += render_silky_hook_slice(
                            &hook_src,
                            &sl,
                            rate,
                            0.072,
                            0.210,
                            &mut hook_buf,
                        )?;
                    }
                    cycle_bar += step_bars;
                    cycle_idx += 1;
                }

                if rendered > 0 {
                    // Style-matched warmth LPF + 180 Hz HPF + dreamy dotted-8th stereo whisper delay!
                    let dot8 = score.frame(PPQ * 3 / 4, rate);
                    apply_vocal_ghost_fx(&mut hook_buf, ep_frame_start, rate, opts.style, dot8);
                    for i in ep_frame_start..total_frames {
                        self_sample_stem[i][0] += hook_buf[i][0];
                        self_sample_stem[i][1] += hook_buf[i][1];
                    }
                }
                total_hook_slices += rendered;
                promoted_hook = Some(PromotedHook {
                    mode: hook_mode,
                    source_start: h_start,
                    source_end: h_end,
                    source_hz,
                    first_dest_frame: first_dest_frame.unwrap_or(ep_frame_start),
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

        let congestion_detected = opts.listen_coupling > 0.0
            && obs.rms > 0.003
            && obs.low_mid_rms > obs.mid_rms * (1.28 - 0.28 * opts.listen_coupling);
        if congestion_detected {
            congestion_events += 1;
        }
        prev_congested = congestion_detected;

        let mut epoch_discovery = None;
        if opts.listen_coupling > 0.0 {
            let last_pc = discoveries.latest().map(|d| d.adopted_midi % 12);
            if let Some(disc) = extract_discovery(
                &obs,
                epoch_idx,
                ep_frame_end,
                base,
                &voicing,
                w,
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
            let accent_hz = discoveries.latest().map(|d| {
                // High weirdness amplifies modal stretch accenting in the physical cavity!
                let base_hz = f64::from(d.detected_hz);
                if w >= 0.68 {
                    base_hz * 1.41421356 // tritone upper harmonic accent!
                } else {
                    base_hz
                }
            });
            chamber.retune_gently(next_root_hz, accent_hz, chamber_weirdness);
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
        (T_CANTOR, 0.48),
        (T_TOUCH, 0.36),
        (T_SCAV, 0.46),
        (T_ORBIT, 0.42),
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
    for (dst, &[l, r]) in chamber_stem[musical_frames..total_frames]
        .iter_mut()
        .zip(tail_chamber_raw.iter())
    {
        dst[0] = l * chamber_gain;
        dst[1] = r * chamber_gain;
    }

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
    let effective_scatter = (opts.scatter * (0.45 + 0.85 * w)).clamp(0.0, 1.0);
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
            scatter: effective_scatter,
            chamber: 0.0,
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
    if let Some(seed) = voice_seed {
        music::voices::save_selection(out, &score.tracks, seed)?;
    }
    let mut stem_paths = Vec::new();
    if opts.write_stems {
        fs::create_dir_all(out.join("stems"))?;
        for (i, (name, samples)) in all_names.iter().zip(all_stems.iter()).enumerate() {
            let rel = format!("stems/{:02}-{name}.wav", i + 1);
            let mut w_wav = export::float_wav(&out.join(&rel), rate)?;
            export::samples(&mut w_wav, samples)?;
            w_wav.finalize()?;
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
