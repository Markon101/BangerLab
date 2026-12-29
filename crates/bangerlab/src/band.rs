//! Beat-level Competing Band Ecology & Emergent Non-Template Form Engine for BangerLab AFG-02 (Crosstalk).
//!
//! Replaces fixed multi-act bar tables with a coupled dynamical ensemble of five live musicians
//! (`Vox`, `Glass`, `Spark`, `Floor`, `Pulse`) plus a sparse reverberant memory apparition (`Ghost`).
//! Every beat, the ecology ingests an optional strictly causal [`BeatObservation`] from the real
//! rendered audio stream (scaled by `listen_coupling`) and updates coupled state variables
//! (`tension`, `fatigue`, `novelty_debt`, per-musician `hunger` / `stamina`, and motif memory rings)
//! to emerge:
//! - Non-template macro-form transitions across six [`GrooveRegime`]s (including dramatic 2-beat
//!   `Vacuum` silence drops, automatic 4-beat turnarounds + risers, and graceful 8-beat codas).
//! - Lead microphone competition and lyrical phrase-respecting handoffs (`Vox`, `Glass`, `Spark`).
//! - Cross-instrument motif theft with musical transformations (`Echo`, `Invert`, `Diminish`,
//!   `Augment`, `OctaveLift`, and acoustic `ChamberBend`).
//! - Dynamic non-grid harmony (`Glass`) with acoustic friction pivots, mid-bar off-grid chord
//!   changes, atmospheric pedal holds, congestion-aware open voicings, and a 3-tier `weirdness`
//!   harmonic vocabulary.
//! - Strict control isolation when `obs == None` or `listen_coupling == 0.0`.

use crate::{
    music::{ControlTarget, PPQ},
    require,
    rng::{derive, Rng},
    Result,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Number of active live musicians tracked in `BeatObservation::musician_rms`.
pub const ACTIVE_MUSICIANS: usize = 5;

/// Number of strongly typed score tracks emitted by [`BandEcology`].
pub const BAND_TRACK_COUNT: usize = 14;

// ============================================================================
// Core Public Types
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum EnsembleStyle {
    VelvetBand,
    NeonBounce,
    IronChoir,
    GlassQuartet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicianId {
    Vox,
    Glass,
    Spark,
    Floor,
    Pulse,
    Ghost,
}

impl MusicianId {
    /// Zero-based index (`Vox=0, Glass=1, Spark=2, Floor=3, Pulse=4, Ghost=5`).
    pub const fn index(self) -> usize {
        match self {
            Self::Vox => 0,
            Self::Glass => 1,
            Self::Spark => 2,
            Self::Floor => 3,
            Self::Pulse => 4,
            Self::Ghost => 5,
        }
    }

    /// Converts an active musician index (`0..5`) into a [`MusicianId`].
    pub const fn from_active_index(index: usize) -> Self {
        match index {
            0 => Self::Vox,
            1 => Self::Glass,
            2 => Self::Spark,
            3 => Self::Floor,
            _ => Self::Pulse,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrooveRegime {
    Stillness,
    MicroPulse,
    HalftimeCavern,
    SyncopatedBounce,
    PolyrhythmicDrive,
    Vacuum,
}

impl GrooveRegime {
    const NON_VACUUM: [Self; 5] = [
        Self::Stillness,
        Self::MicroPulse,
        Self::HalftimeCavern,
        Self::SyncopatedBounce,
        Self::PolyrhythmicDrive,
    ];

    const fn index(self) -> usize {
        match self {
            Self::Stillness => 0,
            Self::MicroPulse => 1,
            Self::HalftimeCavern => 2,
            Self::SyncopatedBounce => 3,
            Self::PolyrhythmicDrive => 4,
            Self::Vacuum => 5,
        }
    }

    /// Returns true for full drum-and-bass groove regimes.
    pub const fn is_full_groove(self) -> bool {
        matches!(
            self,
            Self::HalftimeCavern | Self::SyncopatedBounce | Self::PolyrhythmicDrive
        )
    }

    const fn nominal_energy(self) -> f32 {
        match self {
            Self::Stillness => 0.18,
            Self::MicroPulse => 0.38,
            Self::HalftimeCavern => 0.68,
            Self::SyncopatedBounce => 0.78,
            Self::PolyrhythmicDrive => 0.90,
            Self::Vacuum => 0.02,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotifTransform {
    Echo,
    Invert,
    Diminish,
    Augment,
    OctaveLift,
    ChamberBend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BandTrack {
    VoxLead,
    VoxTouch,
    GlassPad,
    GlassWall,
    GlassThread,
    SparkPluck,
    SparkOrbit,
    FloorBass,
    FloorSub,
    PulseKick,
    PulseSnare,
    PulseHat,
    FxRiser,
    FxCrash,
}

impl BandTrack {
    /// All 14 tracks in canonical index order.
    pub const ALL: [Self; BAND_TRACK_COUNT] = [
        Self::VoxLead,
        Self::VoxTouch,
        Self::GlassPad,
        Self::GlassWall,
        Self::GlassThread,
        Self::SparkPluck,
        Self::SparkOrbit,
        Self::FloorBass,
        Self::FloorSub,
        Self::PulseKick,
        Self::PulseSnare,
        Self::PulseHat,
        Self::FxRiser,
        Self::FxCrash,
    ];

    /// Zero-based canonical track index (`0..14`).
    pub const fn index(self) -> usize {
        match self {
            Self::VoxLead => 0,
            Self::VoxTouch => 1,
            Self::GlassPad => 2,
            Self::GlassWall => 3,
            Self::GlassThread => 4,
            Self::SparkPluck => 5,
            Self::SparkOrbit => 6,
            Self::FloorBass => 7,
            Self::FloorSub => 8,
            Self::PulseKick => 9,
            Self::PulseSnare => 10,
            Self::PulseHat => 11,
            Self::FxRiser => 12,
            Self::FxCrash => 13,
        }
    }

    /// Kebab-case score-valid track name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::VoxLead => "vox-lead",
            Self::VoxTouch => "vox-touch",
            Self::GlassPad => "glass-pad",
            Self::GlassWall => "glass-wall",
            Self::GlassThread => "glass-thread",
            Self::SparkPluck => "spark-pluck",
            Self::SparkOrbit => "spark-orbit",
            Self::FloorBass => "floor-bass",
            Self::FloorSub => "floor-sub",
            Self::PulseKick => "pulse-kick",
            Self::PulseSnare => "pulse-snare",
            Self::PulseHat => "pulse-hat",
            Self::FxRiser => "fx-riser",
            Self::FxCrash => "fx-crash",
        }
    }

    /// Owning live musician, if this track is not an auxiliary FX stem.
    pub const fn musician(self) -> Option<MusicianId> {
        match self {
            Self::VoxLead | Self::VoxTouch => Some(MusicianId::Vox),
            Self::GlassPad | Self::GlassWall | Self::GlassThread => Some(MusicianId::Glass),
            Self::SparkPluck | Self::SparkOrbit => Some(MusicianId::Spark),
            Self::FloorBass | Self::FloorSub => Some(MusicianId::Floor),
            Self::PulseKick | Self::PulseSnare | Self::PulseHat => Some(MusicianId::Pulse),
            Self::FxRiser | Self::FxCrash => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BandConfig {
    pub seed: u64,
    pub bars: u32,
    pub root_midi: u8,
    pub style: EnsembleStyle,
    pub competition: f32,
    pub listen_coupling: f32,
    pub weirdness: f32,
    pub density: f32,
}

impl Default for BandConfig {
    fn default() -> Self {
        Self {
            seed: 1729,
            bars: 32,
            root_midi: 50,
            style: EnsembleStyle::VelvetBand,
            competition: 0.78,
            listen_coupling: 0.92,
            weirdness: 0.50,
            density: 0.65,
        }
    }
}

impl BandConfig {
    pub fn validate(&self) -> Result<()> {
        require(
            (16..=64).contains(&self.bars),
            "band bars must be 16..=64",
        )?;
        require(
            (36..=72).contains(&self.root_midi),
            "band root_midi must be MIDI 36..=72",
        )?;
        for (name, val) in [
            ("competition", self.competition),
            ("listen_coupling", self.listen_coupling),
            ("weirdness", self.weirdness),
            ("density", self.density),
        ] {
            require(
                val.is_finite() && (0.0..=1.0).contains(&val),
                format!("band {name} must be finite in 0..=1"),
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BeatObservation {
    pub sub_rms: f32,
    pub low_mid_rms: f32,
    pub mid_rms: f32,
    pub high_rms: f32,
    pub spectral_flux: f32,
    pub space_openness: f32,
    /// Per-musician RMS indexed `Vox=0, Glass=1, Spark=2, Floor=3, Pulse=4`.
    pub musician_rms: [f32; 5],
    pub chamber_peak_hz: Option<f32>,
    pub chamber_peak_midi: Option<u8>,
    pub chamber_peak_cents: i16,
    pub chamber_prominence_db: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeatNoteEvent {
    pub track: BandTrack,
    pub tick_offset: u32,
    pub duration: u32,
    pub midi: u8,
    pub cents: i16,
    pub velocity: u8,
    pub glide_cents: i16,
    pub glide_ms: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeatAutoEvent {
    pub track: BandTrack,
    pub tick_offset: u32,
    pub target: ControlTarget,
    pub value: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordSpec {
    pub label: String,
    pub root_midi: u8,
    pub voicing: [u8; 4],
    pub off_grid: bool,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotifTheft {
    pub beat: u32,
    pub from: MusicianId,
    pub to: MusicianId,
    pub transform: MotifTransform,
    pub intervals: Vec<i16>,
    pub target_midi: u8,
    pub target_cents: i16,
    pub chamber_hz: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GhostTrigger {
    pub beat: u32,
    pub target_midi: u8,
    pub target_cents: i16,
    pub duration_beats: f32,
    pub pan: f32,
    pub is_cloud: bool,
    pub intensity: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BeatTrace {
    pub beat: u32,
    pub bar: u32,
    pub beat_in_bar: u8,
    pub lead_owner: MusicianId,
    pub regime: GrooveRegime,
    pub chord_label: String,
    pub chord_changed: bool,
    pub off_grid_chord: bool,
    pub tension: f32,
    pub fatigue: f32,
    pub openness: f32,
    pub flux: f32,
    pub dominant_audio_musician: MusicianId,
    pub handoff: bool,
    pub turnaround: bool,
    pub theft: Option<MotifTheft>,
    pub chamber_hz: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeatPlan {
    pub notes: Vec<BeatNoteEvent>,
    pub automation: Vec<BeatAutoEvent>,
    pub chord_change: Option<ChordSpec>,
    pub ghost_triggers: Vec<GhostTrigger>,
    pub trace: BeatTrace,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BandSummary {
    pub regime_sequence: Vec<(u32, GrooveRegime)>,
    pub lead_handoffs: usize,
    pub motif_thefts: usize,
    pub off_grid_chord_changes: usize,
    pub vacuum_drops: usize,
    pub chamber_adoptions: usize,
    pub thefts: Vec<MotifTheft>,
}

// ============================================================================
// 3-Tier Chord Palette & Style Profiles
// ============================================================================

#[derive(Clone, Copy)]
struct ChordColor {
    name: &'static str,
    root_off: i16,
    tones: [i16; 4],
    dark: bool,
    /// 0 = grounded diatonic 9ths (w < 0.35)
    /// 1 = chromatic / Lydian borrowing (0.35 <= w < 0.68)
    /// 2 = avant quartal / tritone-glass / suspended stacks (w >= 0.68)
    tier: u8,
}

const CHORDS: [ChordColor; 16] = [
    // Tier 0: Lush diatonic 9ths & modern pop-ambient (0..6)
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
    // Tier 2: Avant quartal / suspended / tritone-glass (11..16)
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

struct StyleProfile {
    bpm: f32,
    darkness: f32,
    swing_ticks: u32,
    vox_allows_glide: bool,
    vacuum_appetite: f32,
    tone_ceiling: f32,
    scale: [i16; 10],
    lead_bias: [f32; 3],         // Vox, Glass, Spark
    regime_base_bias: [f32; 5],  // Stillness, MicroPulse, HalftimeCavern, SyncopatedBounce, PolyrhythmicDrive
}

fn style_profile(style: EnsembleStyle) -> StyleProfile {
    match style {
        EnsembleStyle::VelvetBand => StyleProfile {
            bpm: 94.0,
            darkness: 0.42,
            swing_ticks: 22,
            vox_allows_glide: true,
            vacuum_appetite: 0.64,
            tone_ceiling: 0.78,
            scale: [0, 2, 3, 5, 7, 10, 12, 14, 15, 17],
            lead_bias: [0.14, 0.06, 0.09],
            regime_base_bias: [0.22, 0.24, 0.34, 0.28, 0.20],
        },
        EnsembleStyle::NeonBounce => StyleProfile {
            bpm: 124.0,
            darkness: 0.24,
            swing_ticks: 28,
            vox_allows_glide: true,
            vacuum_appetite: 0.56,
            tone_ceiling: 0.68,
            scale: [0, 2, 3, 5, 7, 10, 12, 14, 15, 19],
            lead_bias: [0.10, 0.04, 0.16],
            regime_base_bias: [0.12, 0.24, 0.20, 0.38, 0.32],
        },
        EnsembleStyle::IronChoir => StyleProfile {
            bpm: 84.0,
            darkness: 0.78,
            swing_ticks: 14,
            vox_allows_glide: true,
            vacuum_appetite: 0.84,
            tone_ceiling: 0.76,
            scale: [0, 1, 3, 5, 7, 8, 10, 12, 13, 15],
            lead_bias: [0.16, 0.12, 0.05],
            regime_base_bias: [0.26, 0.16, 0.38, 0.18, 0.28],
        },
        EnsembleStyle::GlassQuartet => StyleProfile {
            bpm: 106.0,
            darkness: 0.36,
            swing_ticks: 18,
            vox_allows_glide: false,
            vacuum_appetite: 0.50,
            tone_ceiling: 0.74,
            scale: [0, 2, 3, 5, 7, 9, 10, 12, 14, 17],
            lead_bias: [0.08, 0.16, 0.11],
            regime_base_bias: [0.22, 0.32, 0.20, 0.24, 0.30],
        },
    }
}

const AVANT_SCALE: [i16; 10] = [0, 1, 5, 6, 7, 10, 11, 14, 17, 18];

// ============================================================================
// Helpers: Pitch, Voice Leading, and Sanitization
// ============================================================================

fn clamp_midi(m: i32) -> u8 {
    m.clamp(24, 108) as u8
}

fn fold_register(midi: i32, lo: i32, hi: i32) -> u8 {
    let mut m = midi;
    while m < lo {
        m += 12;
    }
    while m > hi {
        m -= 12;
    }
    clamp_midi(m)
}

fn pitch_off(base: u8, off: i16) -> u8 {
    clamp_midi(i32::from(base) + i32::from(off))
}

fn hz_to_midi_cents(hz: f32) -> (u8, i16) {
    let midi_f = 69.0 + 12.0 * (hz / 440.0).log2();
    let midi_round = midi_f.round() as i32;
    let cents = ((midi_f - midi_round as f32) * 100.0).round() as i16;
    (clamp_midi(midi_round), cents.clamp(-50, 50))
}

fn smooth_voicing(base: u8, chord: ChordColor, previous: [u8; 4], open_voicing: bool) -> [u8; 4] {
    let raw = chord.tones.map(|t| pitch_off(base, t));
    let mut best_cost = i32::MAX;
    let mut best = raw;

    // Evaluate closed and gently inverted/shifted octave voicings near the previous chord
    for shift in [-12i32, 0, 12] {
        let mut cand = raw.map(|m| fold_register(i32::from(m) + shift, 48, 76));
        cand.sort_unstable();
        // Ensure strictly distinct tones when possible
        for i in 1..4 {
            if cand[i] <= cand[i - 1] {
                cand[i] = clamp_midi(i32::from(cand[i]) + 12);
            }
        }
        cand.sort_unstable();

        let variants = [
            cand,
            [
                cand[0],
                cand[2],
                cand[3],
                clamp_midi(i32::from(cand[1]) + 12),
            ],
        ];
        for mut v in variants {
            v.sort_unstable();
            if open_voicing {
                v[2] = clamp_midi(i32::from(v[2]) + 12);
                v[3] = clamp_midi(i32::from(v[3]) + 12);
            }
            let movement: i32 = v
                .iter()
                .zip(previous)
                .map(|(&a, b)| i32::from(a.abs_diff(b)))
                .sum();
            let center_pen = (i32::from(v[0]) - 54).abs() + (i32::from(v[3]) - 74).abs();
            let cost = movement * 3 + center_pen;
            if cost < best_cost {
                best_cost = cost;
                best = v;
            }
        }
    }
    best
}

fn sanitize_unit(x: f32, fallback: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        fallback
    }
}

fn sanitize_nonneg(x: f32, max: f32, fallback: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0.0, max)
    } else {
        fallback
    }
}

fn target_slot(target: ControlTarget) -> usize {
    match target {
        ControlTarget::Tone => 0,
        ControlTarget::Motion => 1,
        ControlTarget::Gain => 2,
    }
}

// ============================================================================
// Internal Dynamical Ecology Types
// ============================================================================

#[derive(Clone, Debug)]
struct QueuedPhraseNote {
    beat: u32,
    tick_offset: u32,
    duration: u32,
    track: BandTrack,
    midi: u8,
    cents: i16,
    velocity: u8,
    glide_cents: i16,
    glide_ms: u16,
    record_musician: Option<MusicianId>,
    with_touch_or_orbit: bool,
}

#[derive(Clone, Copy, Debug)]
struct PendingTransition {
    target: GrooveRegime,
    via_vacuum: bool,
    trigger_beat: u32,
    riser_launched: bool,
}

#[derive(Clone, Copy, Debug)]
struct EffectiveSensors {
    sub_rms: f32,
    low_mid_rms: f32,
    mid_rms: f32,
    high_rms: f32,
    flux: f32,
    openness: f32,
    musician_rms: [f32; ACTIVE_MUSICIANS],
    dominant_audio_musician: MusicianId,
    chamber_peak_hz: Option<f32>,
    chamber_peak_midi: Option<u8>,
    chamber_peak_cents: i16,
    chamber_prominence_db: f32,
}

// ============================================================================
// Competing Band Ecology & Emergent Non-Template Form Engine
// ============================================================================

#[derive(Clone, Debug)]
pub struct BandEcology {
    cfg: BandConfig,
    total_beats: u32,
    total_ticks: u32,

    // Named deterministic RNG streams
    ecology_rng: Rng,
    harmony_rng: Rng,
    melody_rng: Rng,
    theft_rng: Rng,
    groove_rng: Rng,
    ghost_rng: Rng,

    // Seed-emergent dynamical personality (no fixed bar templates!)
    tension_gain: f32,
    fatigue_sensitivity: f32,
    regime_affinity: [f32; 5],
    dwell_offset: i32,

    // Coupled macro-form state
    regime: GrooveRegime,
    prev_non_vacuum_regime: GrooveRegime,
    regime_age_beats: u32,
    regime_visits: [u32; 6],
    tension: f32,
    fatigue: f32,
    novelty_debt: f32,
    pending_transition: Option<PendingTransition>,
    last_vacuum_beat: Option<u32>,
    in_coda: bool,
    vacuum_restoring: bool,

    // Competing musicians state (Vox=0, Glass=1, Spark=2, Floor=3, Pulse=4)
    lead_owner: MusicianId,
    lead_dwell_beats: u32,
    hunger: [f32; ACTIVE_MUSICIANS],
    stamina: [f32; ACTIVE_MUSICIANS],
    last_emitted_activity: [f32; ACTIVE_MUSICIANS],
    motif_rings: [VecDeque<i16>; 3], // Vox=0, Glass=1, Spark=2
    core_motif: Vec<i16>,
    phrase_counter: u32,
    next_phrase_beat: [u32; 3], // per-melodic musician phrasing breath gate
    holding_until_beat: [u32; 3],
    phrase_queue: Vec<QueuedPhraseNote>,

    // Harmony state (Glass)
    chord_idx: usize,
    chord_root_midi: u8,
    chord_voicing: [u8; 4],
    chord_age_beats: u32,
    chord_target_dwell: u32,
    voicing_opened: bool,
    last_glass_pad_beat: Option<u32>,

    // Telemetry & Summary accumulators
    regime_sequence: Vec<(u32, GrooveRegime)>,
    lead_handoffs: usize,
    motif_thefts: usize,
    off_grid_chord_changes: usize,
    vacuum_drops: usize,
    chamber_adoptions: usize,
    thefts: Vec<MotifTheft>,
    last_theft_beat: Option<u32>,
    last_ghost_beat: Option<u32>,
    last_note_end_tick: [[u32; 128]; BAND_TRACK_COUNT],
}

impl BandEcology {
    /// Creates a new beat-level competing band ecology with validated configuration and
    /// seed-emergent initial dynamical conditions.
    pub fn new(cfg: BandConfig) -> Result<Self> {
        cfg.validate()?;

        let mut ecology_rng = Rng::new(derive(cfg.seed, &[0x4241_4e44_4543_4f4c]));
        let mut harmony_rng = Rng::new(derive(cfg.seed, &[0x4241_4e44_4841_524d]));
        let mut melody_rng = Rng::new(derive(cfg.seed, &[0x4241_4e44_4d45_4c4f]));
        let theft_rng = Rng::new(derive(cfg.seed, &[0x4241_4e44_5448_4546]));
        let groove_rng = Rng::new(derive(cfg.seed, &[0x4241_4e44_4752_4f4f]));
        let ghost_rng = Rng::new(derive(cfg.seed, &[0x4241_4e44_4748_4f53]));

        let profile = style_profile(cfg.style);
        let total_beats = cfg.bars * 4;
        let total_ticks = total_beats * PPQ;

        // Seed-emergent dynamical personality (varies organically across seeds!)
        let tension_gain = 0.78 + 0.56 * ecology_rng.unit();
        let fatigue_sensitivity = 0.80 + 0.52 * ecology_rng.unit();
        let dwell_offset = (ecology_rng.index(7) as i32) - 3; // -3..=+3 beats feel

        let mut regime_affinity = [0.0f32; 5];
        for i in 0..5 {
            regime_affinity[i] = profile.regime_base_bias[i] + 0.34 * ecology_rng.unit();
        }

        // Emergent opening regime: never locked to one fixed intro template!
        let opening_candidates = [
            (
                GrooveRegime::Stillness,
                regime_affinity[0] + (1.0 - cfg.density) * 0.25,
            ),
            (
                GrooveRegime::MicroPulse,
                regime_affinity[1] + 0.12,
            ),
            (
                GrooveRegime::HalftimeCavern,
                regime_affinity[2] + cfg.density * 0.16,
            ),
            (
                GrooveRegime::SyncopatedBounce,
                regime_affinity[3] + cfg.density * 0.20,
            ),
        ];
        let opening_regime = {
            let mut best = GrooveRegime::Stillness;
            let mut best_score = f32::NEG_INFINITY;
            for (reg, base_w) in opening_candidates {
                let s = base_w + 0.52 * ecology_rng.unit();
                if s > best_score {
                    best_score = s;
                    best = reg;
                }
            }
            best
        };

        // Emergent opening lead microphone owner among Vox, Glass, Spark
        let opening_lead = {
            let contenders = [MusicianId::Vox, MusicianId::Glass, MusicianId::Spark];
            let mut best = MusicianId::Vox;
            let mut best_score = f32::NEG_INFINITY;
            for (idx, m) in contenders.into_iter().enumerate() {
                let s = profile.lead_bias[idx] + 0.45 * ecology_rng.unit();
                if s > best_score {
                    best_score = s;
                    best = m;
                }
            }
            best
        };

        // Generate core 5-note ensemble motif and seed melodic memory rings
        let scale = if cfg.weirdness >= 0.68 {
            &AVANT_SCALE
        } else {
            &profile.scale
        };
        let core_motif = vec![
            scale[2 + melody_rng.index(3)],
            scale[4 + melody_rng.index(3)],
            scale[6 + melody_rng.index(3)],
            scale[3 + melody_rng.index(3)],
            scale[1 + melody_rng.index(3)],
        ];
        let mut motif_rings: [VecDeque<i16>; 3] = std::array::from_fn(|_| VecDeque::with_capacity(8));
        for &iv in &core_motif {
            motif_rings[0].push_back(iv);
            motif_rings[1].push_back(iv);
            motif_rings[2].push_back(iv);
        }

        // Initial chord (respects 3-tier weirdness strictly)
        let init_chord_idx = if cfg.weirdness >= 0.72 && harmony_rng.unit() < 0.70 {
            11 // i-quartal
        } else {
            0 // i9
        };
        let init_chord = CHORDS[init_chord_idx];
        let init_root = pitch_off(cfg.root_midi, init_chord.root_off);
        let init_voicing = init_chord.tones.map(|t| pitch_off(cfg.root_midi, t));

        let mut hunger = [0.22f32; ACTIVE_MUSICIANS];
        let mut stamina = [0.84f32; ACTIVE_MUSICIANS];
        hunger[opening_lead.index()] = 0.0;
        stamina[opening_lead.index()] = 0.92;
        for i in 0..3 {
            if i != opening_lead.index() {
                hunger[i] = 0.25 + 0.25 * ecology_rng.unit();
            }
        }

        let mut regime_visits = [0u32; 6];
        regime_visits[opening_regime.index()] = 1;

        Ok(Self {
            cfg,
            total_beats,
            total_ticks,
            ecology_rng,
            harmony_rng,
            melody_rng,
            theft_rng,
            groove_rng,
            ghost_rng,
            tension_gain,
            fatigue_sensitivity,
            regime_affinity,
            dwell_offset,
            regime: opening_regime,
            prev_non_vacuum_regime: opening_regime,
            regime_age_beats: 0,
            regime_visits,
            tension: 0.24 + 0.14 * opening_regime.nominal_energy(),
            fatigue: 0.06,
            novelty_debt: 0.0,
            pending_transition: None,
            last_vacuum_beat: None,
            in_coda: false,
            vacuum_restoring: false,
            lead_owner: opening_lead,
            lead_dwell_beats: 0,
            hunger,
            stamina,
            last_emitted_activity: [0.15; ACTIVE_MUSICIANS],
            motif_rings,
            core_motif,
            phrase_counter: 0,
            next_phrase_beat: [0, 0, 0],
            holding_until_beat: [0, 0, 0],
            phrase_queue: Vec::with_capacity(32),
            chord_idx: init_chord_idx,
            chord_root_midi: init_root,
            chord_voicing: init_voicing,
            chord_age_beats: 0,
            chord_target_dwell: 8,
            voicing_opened: false,
            last_glass_pad_beat: None,
            regime_sequence: Vec::with_capacity(16),
            lead_handoffs: 0,
            motif_thefts: 0,
            off_grid_chord_changes: 0,
            vacuum_drops: 0,
            chamber_adoptions: 0,
            thefts: Vec::with_capacity(16),
            last_theft_beat: None,
            last_ghost_beat: None,
            last_note_end_tick: [[0; 128]; BAND_TRACK_COUNT],
        })
    }

    /// Style-specific modern tempo in BPM.
    pub fn tempo_bpm(&self) -> f32 {
        style_profile(self.cfg.style).bpm
    }

    /// Advances the competing band ecology by one beat, consuming an optional strictly causal
    /// acoustic observation from the previous beat's rendered audio.
    pub fn step_beat(&mut self, beat: u32, obs: Option<&BeatObservation>) -> BeatPlan {
        let bar = beat / 4;
        let beat_in_bar = (beat % 4) as u8;
        let beat_tick = beat.saturating_mul(PPQ);

        if beat == 0 && self.regime_sequence.is_empty() {
            self.regime_sequence.push((0, self.regime));
        }

        // Graceful guard if caller steps beyond configured total_beats
        if beat >= self.total_beats {
            return BeatPlan {
                notes: Vec::new(),
                automation: Vec::new(),
                chord_change: None,
                ghost_triggers: Vec::new(),
                trace: BeatTrace {
                    beat,
                    bar,
                    beat_in_bar,
                    lead_owner: self.lead_owner,
                    regime: GrooveRegime::Stillness,
                    chord_label: CHORDS[self.chord_idx].name.to_string(),
                    chord_changed: false,
                    off_grid_chord: false,
                    tension: self.tension,
                    fatigue: self.fatigue,
                    openness: 1.0,
                    flux: 0.0,
                    dominant_audio_musician: self.lead_owner,
                    handoff: false,
                    turnaround: false,
                    theft: None,
                    chamber_hz: None,
                },
            };
        }

        // 1. Fuse causal acoustic sensors with strict control nominal priors
        let sensors = self.compute_sensors(obs);

        // 2. Update coupled ecological state variables (tension, fatigue, novelty, hunger, stamina)
        self.update_dynamics(beat, &sensors);

        // 3. Step emergent non-template groove regime & turnaround/vacuum/coda scheduling
        let (regime_changed, is_turnaround, is_impact_arrival, is_step_down, launch_riser_beats) =
            self.step_regime(beat, &sensors);

        // 4. Lead microphone competition & lyrical handoffs
        let (handoff, prev_lead) = self.step_lead_competition(beat, &sensors);

        // 5. Dynamic non-grid harmony (Glass)
        let chord_change = self.step_harmony(beat, &sensors, regime_changed, handoff);

        // 6. Cross-instrument motif theft & phrase-queue scheduling
        let theft = self.step_motif_theft(beat, &sensors, handoff, prev_lead);

        // 7. Realize musical events for this beat across all tracks
        let mut notes: Vec<BeatNoteEvent> = Vec::with_capacity(28);
        let mut automation: Vec<BeatAutoEvent> = Vec::with_capacity(24);
        let mut ghost_triggers: Vec<GhostTrigger> = Vec::with_capacity(2);

        if self.regime == GrooveRegime::Vacuum {
            // Dramatic 2-beat dead-silence Vacuum drop!
            self.emit_vacuum_drop(&mut automation);
            // Clear any queued notes colliding inside Vacuum beats so silence is absolute
            self.phrase_queue.retain(|q| q.beat > beat);
        } else {
            if self.vacuum_restoring {
                self.emit_vacuum_restore(&mut automation);
                self.vacuum_restoring = false;
            }

            // Emit Glass harmonic wall, halo pad, and GlassThread melody
            self.emit_glass(
                beat,
                &sensors,
                chord_change.as_ref(),
                handoff,
                &mut notes,
                &mut automation,
            );

            // Schedule fresh phrases for active lead / counter-voices & drain phrase queue
            self.maybe_enqueue_lead_phrase(beat, &sensors);
            self.drain_phrase_queue(beat, &mut notes);

            // Expressive Vox & Spark automation
            self.emit_melodic_automation(beat, &sensors, handoff, &mut automation);

            // Floor bass & Sub impact
            self.emit_floor(
                beat,
                beat_in_bar,
                &sensors,
                chord_change.is_some(),
                is_impact_arrival,
                &mut notes,
                &mut automation,
            );

            // Pulse groove + turnaround fills + risers + crashes
            self.emit_pulse_and_fx(
                beat,
                beat_in_bar,
                &sensors,
                is_turnaround,
                is_impact_arrival,
                is_step_down,
                launch_riser_beats,
                &mut notes,
            );

            // Sparse silky Ghost apparition triggers
            if let Some(gt) = self.maybe_emit_ghost(beat, &sensors, theft.as_ref(), is_step_down) {
                ghost_triggers.push(gt);
            }
        }

        // 8. Finalize beat plan: strict clamping, collision removal, monotonic sorting
        self.finalize_plan(beat_tick, &mut notes, &mut automation);

        // Update symbolic activity estimates for strict control continuity
        self.update_symbolic_activity(&notes);

        let chord_changed = chord_change.is_some();
        let off_grid_chord = chord_change.as_ref().is_some_and(|c| c.off_grid);

        let trace = BeatTrace {
            beat,
            bar,
            beat_in_bar,
            lead_owner: self.lead_owner,
            regime: self.regime,
            chord_label: CHORDS[self.chord_idx].name.to_string(),
            chord_changed,
            off_grid_chord,
            tension: self.tension,
            fatigue: self.fatigue,
            openness: sensors.openness,
            flux: sensors.flux,
            dominant_audio_musician: sensors.dominant_audio_musician,
            handoff,
            turnaround: is_turnaround,
            theft,
            chamber_hz: sensors.chamber_peak_hz,
        };

        // Advance per-beat dwell counters
        self.regime_age_beats = self.regime_age_beats.saturating_add(1);
        self.lead_dwell_beats = self.lead_dwell_beats.saturating_add(1);
        self.chord_age_beats = self.chord_age_beats.saturating_add(1);

        BeatPlan {
            notes,
            automation,
            chord_change,
            ghost_triggers,
            trace,
        }
    }

    /// Returns a concise structural and ecological summary of the performance so far.
    pub fn summary(&self) -> BandSummary {
        BandSummary {
            regime_sequence: self.regime_sequence.clone(),
            lead_handoffs: self.lead_handoffs,
            motif_thefts: self.motif_thefts,
            off_grid_chord_changes: self.off_grid_chord_changes,
            vacuum_drops: self.vacuum_drops,
            chamber_adoptions: self.chamber_adoptions,
            thefts: self.thefts.clone(),
        }
    }

    // ------------------------------------------------------------------------
    // 1. Sensor Fusion (Live Acoustic vs Strict Control Priors)
    // ------------------------------------------------------------------------

    fn compute_sensors(&self, obs: Option<&BeatObservation>) -> EffectiveSensors {
        let energy = self.regime.nominal_energy();
        let d = self.cfg.density;

        // Deterministic nominal priors (zero audio feedback, fixed symbolic dominance)
        let mut nom_rms = [0.0f32; ACTIVE_MUSICIANS];
        for i in 0..ACTIVE_MUSICIANS {
            nom_rms[i] = (0.04 + 0.16 * self.last_emitted_activity[i] + 0.05 * energy * d)
                .clamp(0.0, 0.40);
        }
        nom_rms[self.lead_owner.index()] =
            (nom_rms[self.lead_owner.index()] + 0.11).clamp(0.0, 0.45);

        let nom_sub = if self.regime.is_full_groove() {
            0.14 + 0.10 * energy
        } else if self.regime == GrooveRegime::Vacuum {
            0.01
        } else {
            0.06
        };
        let nom_low_mid = (0.07 + 0.09 * energy * (0.6 + 0.4 * d)).clamp(0.01, 0.30);
        let nom_mid = (0.08 + 0.14 * energy * (0.5 + 0.5 * d)).clamp(0.01, 0.36);
        let nom_high = (0.04 + 0.10 * energy * d).clamp(0.01, 0.28);
        let nom_flux = (0.14 + 0.34 * energy + 0.16 * self.tension).clamp(0.02, 1.2);
        let nom_openness = (0.78 - 0.52 * energy * (0.65 + 0.35 * d)).clamp(0.18, 0.96);

        let mut eff = EffectiveSensors {
            sub_rms: nom_sub,
            low_mid_rms: nom_low_mid,
            mid_rms: nom_mid,
            high_rms: nom_high,
            flux: nom_flux,
            openness: nom_openness,
            musician_rms: nom_rms,
            dominant_audio_musician: self.lead_owner,
            chamber_peak_hz: None,
            chamber_peak_midi: None,
            chamber_peak_cents: 0,
            chamber_prominence_db: 0.0,
        };

        let k = self.cfg.listen_coupling;
        if k <= 0.0 {
            return eff;
        }
        let Some(raw) = obs else {
            return eff;
        };

        let lerp = |a: f32, b: f32| a * (1.0 - k) + b * k;
        eff.sub_rms = lerp(nom_sub, sanitize_nonneg(raw.sub_rms, 2.0, nom_sub));
        eff.low_mid_rms = lerp(
            nom_low_mid,
            sanitize_nonneg(raw.low_mid_rms, 2.0, nom_low_mid),
        );
        eff.mid_rms = lerp(nom_mid, sanitize_nonneg(raw.mid_rms, 2.0, nom_mid));
        eff.high_rms = lerp(nom_high, sanitize_nonneg(raw.high_rms, 2.0, nom_high));
        eff.flux = lerp(nom_flux, sanitize_nonneg(raw.spectral_flux, 4.0, nom_flux));
        eff.openness = lerp(
            nom_openness,
            sanitize_unit(raw.space_openness, nom_openness),
        );

        for i in 0..ACTIVE_MUSICIANS {
            let meas = sanitize_nonneg(raw.musician_rms[i], 2.0, nom_rms[i]);
            eff.musician_rms[i] = lerp(nom_rms[i], meas);
        }

        // Real dominant audio musician from measured stem RMS
        let mut dom_idx = self.lead_owner.index();
        let mut dom_val = eff.musician_rms[dom_idx];
        for (i, &val) in eff.musician_rms.iter().enumerate() {
            if val > dom_val + 1e-4 {
                dom_val = val;
                dom_idx = i;
            }
        }
        if dom_val > 1e-4 {
            eff.dominant_audio_musician = MusicianId::from_active_index(dom_idx);
        }

        // Prominent chamber resonant peak adoption
        let prom = sanitize_nonneg(raw.chamber_prominence_db, 48.0, 0.0);
        if let Some(hz) = raw.chamber_peak_hz {
            if hz.is_finite() && (80.0..=4800.0).contains(&hz) && prom >= 2.5 {
                let (calc_midi, calc_cents) = hz_to_midi_cents(hz);
                let midi = raw
                    .chamber_peak_midi
                    .map(|m| m.clamp(36, 96))
                    .unwrap_or(calc_midi);
                let raw_cents = if raw.chamber_peak_midi.is_some() {
                    raw.chamber_peak_cents.clamp(-50, 50)
                } else {
                    calc_cents
                };
                // Respect strict zero-cents policy when weirdness < 0.35
                let adopted_cents = if self.cfg.weirdness < 0.35 {
                    0
                } else {
                    let scale = ((self.cfg.weirdness - 0.30) / 0.55).clamp(0.35, 1.0);
                    ((f32::from(raw_cents) * scale).round() as i16).clamp(-50, 50)
                };
                eff.chamber_peak_hz = Some(hz);
                eff.chamber_peak_midi = Some(midi);
                eff.chamber_peak_cents = adopted_cents;
                eff.chamber_prominence_db = prom;
            }
        }

        eff
    }

    // ------------------------------------------------------------------------
    // 2. Coupled Dynamical State Update
    // ------------------------------------------------------------------------

    fn update_dynamics(&mut self, beat: u32, sensors: &EffectiveSensors) {
        let comp = self.cfg.competition;
        let energy = self.regime.nominal_energy();
        let loudness = (sensors.sub_rms + sensors.mid_rms + sensors.high_rms).clamp(0.0, 1.5);

        // Novelty debt accumulates steadily while staying in one regime, faster if audio is stagnant
        let stagnation_push = if sensors.flux < 0.20 { 0.025 } else { 0.0 };
        self.novelty_debt = (self.novelty_debt + 0.048 + stagnation_push).clamp(0.0, 1.6);

        // Fatigue builds in dense/high-energy regimes and recovers during spacious regimes
        if self.regime.is_full_groove() {
            let gain = (0.026 + 0.032 * energy + 0.040 * loudness) * self.fatigue_sensitivity;
            self.fatigue = (self.fatigue + gain).clamp(0.0, 1.0);
        } else if self.regime == GrooveRegime::Vacuum {
            self.fatigue = (self.fatigue - 0.14).clamp(0.0, 1.0);
        } else {
            let recovery = 0.052 + 0.040 * sensors.openness;
            self.fatigue = (self.fatigue - recovery).clamp(0.0, 1.0);
        }

        // Tension responds to spectral flux, novelty debt, acoustic fullness, and pending transitions
        let pending_boost = if self.pending_transition.is_some() {
            0.055
        } else {
            0.0
        };
        let target_tension = if self.in_coda {
            0.14
        } else if self.regime == GrooveRegime::Vacuum {
            0.94
        } else {
            let base = 0.22
                + 0.28 * self.novelty_debt.min(1.0)
                + 0.24 * (sensors.flux * 0.65).min(1.0)
                + 0.16 * energy
                + 0.14 * comp * (1.0 - sensors.openness)
                + pending_boost;
            (base * self.tension_gain).clamp(0.08, 0.98)
        };
        let tension_rate = if self.in_coda { 0.24 } else { 0.18 };
        self.tension = (self.tension + (target_tension - self.tension) * tension_rate).clamp(0.05, 0.99);

        // Per-musician hunger & stamina driven by live audio RMS
        let lead_idx = self.lead_owner.index();
        let profile = style_profile(self.cfg.style);
        for i in 0..ACTIVE_MUSICIANS {
            let loud_i = (sensors.musician_rms[i] * 4.2).clamp(0.0, 1.4);
            if i == lead_idx {
                let drain = 0.036 + 0.058 * loud_i + 0.022 * self.fatigue;
                self.stamina[i] = (self.stamina[i] - drain).clamp(0.04, 1.0);
                self.hunger[i] = (self.hunger[i] * 0.80).clamp(0.0, 1.0);
            } else {
                self.stamina[i] = (self.stamina[i] + 0.055).clamp(0.0, 1.0);
                let silence_appetite = (1.0 - loud_i.min(1.0)) * (0.048 + 0.052 * comp);
                let open_pull = if i < 3 && sensors.openness > 0.42 {
                    0.026 * sensors.openness
                } else {
                    0.0
                };
                let style_pull = if i < 3 { profile.lead_bias[i] * 0.16 } else { 0.0 };
                self.hunger[i] =
                    (self.hunger[i] + silence_appetite + open_pull + style_pull).clamp(0.0, 1.0);
            }
        }

        // Slight acoustic jitter on beat boundaries when live flux spikes
        if beat > 0 && sensors.flux > 0.75 {
            self.tension = (self.tension + 0.04 * sensors.flux.min(1.5)).clamp(0.05, 0.99);
        }
    }

    // ------------------------------------------------------------------------
    // 3. Emergent Non-Template Regime Machine
    // ------------------------------------------------------------------------

    fn step_regime(
        &mut self,
        beat: u32,
        sensors: &EffectiveSensors,
    ) -> (bool, bool, bool, bool, Option<u32>) {
        let coda_start = self.total_beats.saturating_sub(8);
        let mut regime_changed = false;
        let mut is_turnaround = false;
        let mut is_impact_arrival = false;
        let mut is_step_down = false;
        let mut launch_riser_beats: Option<u32> = None;

        // Graceful final 8-beat acoustic coda wind-down
        if beat >= coda_start {
            self.pending_transition = None;
            if !self.in_coda {
                self.in_coda = true;
                if self.regime == GrooveRegime::Vacuum {
                    self.vacuum_restoring = true;
                }
                if self.regime != GrooveRegime::Stillness {
                    if self.regime.is_full_groove() {
                        is_step_down = true;
                    }
                    self.enter_regime(beat, GrooveRegime::Stillness);
                    regime_changed = true;
                }
            }
            return (regime_changed, false, false, is_step_down, None);
        }

        // Inside a 2-beat Vacuum: exit cleanly on exact age == 2 into the target impact groove!
        if self.regime == GrooveRegime::Vacuum {
            if self.regime_age_beats >= 2 {
                let target = self
                    .pending_transition
                    .take()
                    .map(|p| p.target)
                    .unwrap_or(GrooveRegime::SyncopatedBounce);
                self.vacuum_restoring = true;
                self.enter_regime(beat, target);
                self.tension = (self.tension * 0.62).max(0.32);
                self.fatigue = (self.fatigue * 0.55).max(0.10);
                regime_changed = true;
                is_impact_arrival = target.is_full_groove();
            }
            return (regime_changed, false, is_impact_arrival, false, None);
        }

        // Handle an active pending transition
        if let Some(mut pending) = self.pending_transition {
            if beat >= pending.trigger_beat {
                if pending.via_vacuum {
                    // Enter exact 2-beat Vacuum drop, keeping pending.target for exit!
                    self.prev_non_vacuum_regime = self.regime;
                    self.enter_regime(beat, GrooveRegime::Vacuum);
                    self.vacuum_drops += 1;
                    self.last_vacuum_beat = Some(beat);
                    pending.via_vacuum = false;
                    pending.trigger_beat = beat + 2;
                    self.pending_transition = Some(pending);
                    return (true, false, false, false, None);
                } else {
                    let target = pending.target;
                    self.pending_transition = None;
                    let was_groove = self.regime.is_full_groove();
                    self.enter_regime(beat, target);
                    self.tension = (self.tension * 0.68).max(0.24);
                    regime_changed = true;
                    is_impact_arrival = target.is_full_groove();
                    is_step_down = was_groove && !target.is_full_groove();
                    return (regime_changed, false, is_impact_arrival, is_step_down, None);
                }
            } else {
                // Lead-in turnaround window (4 beats before trigger_beat when entering a full groove)
                let rem = pending.trigger_beat - beat;
                if pending.target.is_full_groove() && rem <= 4 {
                    is_turnaround = true;
                    if !pending.riser_launched {
                        pending.riser_launched = true;
                        self.pending_transition = Some(pending);
                        launch_riser_beats = Some(rem);
                    }
                }
                return (false, is_turnaround, false, false, launch_riser_beats);
            }
        }

        // Evaluate emergent transition trigger (NO fixed bar table!)
        let min_dwell: u32 = match self.regime {
            GrooveRegime::Stillness | GrooveRegime::MicroPulse => {
                (8 + self.dwell_offset.clamp(-2, 4)) as u32
            }
            GrooveRegime::HalftimeCavern
            | GrooveRegime::SyncopatedBounce
            | GrooveRegime::PolyrhythmicDrive => (12 + self.dwell_offset.clamp(-3, 4)) as u32,
            GrooveRegime::Vacuum => 2,
        };
        let max_dwell: u32 = match self.regime {
            GrooveRegime::Stillness | GrooveRegime::MicroPulse => {
                (16 + self.dwell_offset.clamp(-2, 4)) as u32
            }
            GrooveRegime::HalftimeCavern
            | GrooveRegime::SyncopatedBounce
            | GrooveRegime::PolyrhythmicDrive => (20 + self.dwell_offset.clamp(-2, 4)) as u32,
            GrooveRegime::Vacuum => 2,
        };

        // Leave enough room before coda to avoid truncated transitions
        if beat + 12 >= coda_start || self.regime_age_beats < min_dwell {
            return (false, false, false, false, None);
        }

        let audio_push = if self.regime.is_full_groove() {
            (sensors.low_mid_rms * 1.2 + sensors.mid_rms * 0.9).min(0.45)
        } else {
            (sensors.flux * 0.35 + (1.0 - sensors.openness) * 0.25).min(0.45)
        };
        let pressure = self.novelty_debt * 0.46
            + self.fatigue * if self.regime.is_full_groove() { 0.56 } else { 0.12 }
            + self.tension * if self.regime.is_full_groove() { 0.18 } else { 0.46 }
            + audio_push;
        let threshold = 0.84 + 0.18 * self.ecology_rng.unit();

        if pressure >= threshold || self.regime_age_beats >= max_dwell {
            let next_regime = self.choose_next_regime(sensors);
            let profile = style_profile(self.cfg.style);

            // Decide if a dramatic 2-beat Vacuum drop precedes this impact arrival
            let vacuum_cooled = self
                .last_vacuum_beat
                .is_none_or(|lv| beat.saturating_sub(lv) >= 24);
            let allow_vacuum = next_regime.is_full_groove()
                && vacuum_cooled
                && beat + 18 <= coda_start
                && (self.tension >= 0.42 || self.fatigue >= 0.48);
            let vac_prob = profile.vacuum_appetite
                * (0.42 + 0.48 * self.tension)
                * (0.65 + 0.35 * self.cfg.competition);
            let via_vacuum = allow_vacuum && self.ecology_rng.unit() < vac_prob;

            // Align arrival cleanly on a bar boundary 4..=6 beats ahead so turnaround + vacuum land on beat 1!
            let impact_beat = if next_regime.is_full_groove() {
                let earliest = beat + if via_vacuum { 6 } else { 4 };
                let rem_to_bar = (4 - (earliest % 4)) % 4;
                let aligned = earliest + rem_to_bar;
                if aligned + 8 <= coda_start {
                    aligned
                } else {
                    earliest
                }
            } else {
                let earliest = beat + 2;
                let rem_to_bar = (4 - (earliest % 4)) % 4;
                earliest + rem_to_bar
            };

            // Guarantee every full groove (and any step-down) has clean room before coda wind-down
            let min_room = if next_regime.is_full_groove() { 8 } else { 4 };
            if impact_beat + min_room > coda_start {
                return (false, false, false, false, None);
            }

            let trigger_beat = if via_vacuum {
                impact_beat.saturating_sub(2).max(beat + 2)
            } else {
                impact_beat
            };

            let mut pending = PendingTransition {
                target: next_regime,
                via_vacuum,
                trigger_beat,
                riser_launched: false,
            };

            // If we are already within the 4-beat turnaround window right now, start riser immediately!
            let rem = pending.trigger_beat.saturating_sub(beat);
            if pending.target.is_full_groove() && rem > 0 && rem <= 4 {
                is_turnaround = true;
                pending.riser_launched = true;
                launch_riser_beats = Some(rem);
            }
            self.pending_transition = Some(pending);
        }

        (
            regime_changed,
            is_turnaround,
            is_impact_arrival,
            is_step_down,
            launch_riser_beats,
        )
    }

    fn choose_next_regime(&mut self, sensors: &EffectiveSensors) -> GrooveRegime {
        let cur = self.regime;
        let d = self.cfg.density;
        let w = self.cfg.weirdness;

        let mut best = GrooveRegime::MicroPulse;
        let mut best_score = f32::NEG_INFINITY;

        for cand in GrooveRegime::NON_VACUUM {
            if cand == cur {
                continue;
            }
            let visits = self.regime_visits[cand.index()] as f32;
            let novelty_bonus = if visits == 0.0 { 0.44 } else { -0.18 * visits };
            let prev_pen = if cand == self.prev_non_vacuum_regime {
                -0.28
            } else {
                0.0
            };

            // Dynamical fit from coupled fatigue, tension, and real audio sensors
            let dynamic_fit = match cand {
                GrooveRegime::Stillness => {
                    self.fatigue * 0.92 + (1.0 - d) * 0.34 - self.tension * 0.22
                        + sensors.low_mid_rms * 0.85
                }
                GrooveRegime::MicroPulse => {
                    self.fatigue * 0.62 + sensors.openness * 0.34 + 0.18
                        + if cur == GrooveRegime::Stillness { 0.25 } else { 0.0 }
                }
                GrooveRegime::HalftimeCavern => {
                    (1.0 - self.fatigue) * 0.54 + self.tension * 0.56 + sensors.sub_rms * 0.85
                }
                GrooveRegime::SyncopatedBounce => {
                    (1.0 - self.fatigue) * 0.60 + self.tension * 0.48 + d * 0.34
                        + sensors.flux * 0.38
                }
                GrooveRegime::PolyrhythmicDrive => {
                    (1.0 - self.fatigue) * 0.56 + self.tension * 0.64 + w * 0.42 + d * 0.24
                        + sensors.high_rms * 1.15
                }
                GrooveRegime::Vacuum => -10.0,
            };

            // Avoid back-to-back quiet regimes unless density is very low
            let quiet_chain_pen = if !cur.is_full_groove() && !cand.is_full_groove() && d > 0.30 {
                -0.38
            } else {
                0.0
            };

            let jitter = 0.42 * self.ecology_rng.unit();
            let score = self.regime_affinity[cand.index()]
                + novelty_bonus
                + prev_pen
                + dynamic_fit
                + quiet_chain_pen
                + jitter;

            if score > best_score {
                best_score = score;
                best = cand;
            }
        }
        best
    }

    fn enter_regime(&mut self, beat: u32, next: GrooveRegime) {
        if self.regime != GrooveRegime::Vacuum {
            self.prev_non_vacuum_regime = self.regime;
        }
        self.regime = next;
        self.regime_age_beats = 0;
        self.novelty_debt = 0.0;
        self.regime_visits[next.index()] = self.regime_visits[next.index()].saturating_add(1);
        if self
            .regime_sequence
            .last()
            .is_none_or(|&(_, r)| r != next)
        {
            self.regime_sequence.push((beat, next));
        }
    }

    // ------------------------------------------------------------------------
    // 4. Lead Microphone Competition & Handoffs
    // ------------------------------------------------------------------------

    fn step_lead_competition(
        &mut self,
        beat: u32,
        sensors: &EffectiveSensors,
    ) -> (bool, MusicianId) {
        let prev_lead = self.lead_owner;
        let comp = self.cfg.competition;

        // Minimum 8-beat phrase dwell; no handoffs during Vacuum, late coda, or zero competition
        if comp <= 0.02
            || self.regime == GrooveRegime::Vacuum
            || beat + 4 >= self.total_beats
            || self.lead_dwell_beats < 8
        {
            return (false, prev_lead);
        }

        let cur_idx = self.lead_owner.index();
        let cur_stamina = self.stamina[cur_idx];
        let profile = style_profile(self.cfg.style);

        let contenders = [MusicianId::Vox, MusicianId::Glass, MusicianId::Spark];
        let mut best_challenger: Option<MusicianId> = None;
        let mut best_drive = 0.0f32;

        for (i, m) in contenders.into_iter().enumerate() {
            if m == self.lead_owner {
                continue;
            }
            // Real audio dominance: if another musician is actually emerging loudly in the mix, boost their claim
            let audio_momentum = if sensors.dominant_audio_musician == m {
                0.14 * self.cfg.listen_coupling
            } else {
                0.0
            };
            let open_bonus = if sensors.openness > 0.45 {
                0.16 * sensors.openness
            } else {
                0.0
            };
            let drive = self.hunger[i] * (0.28 + 0.92 * comp)
                + profile.lead_bias[i]
                + audio_momentum
                + open_bonus
                + 0.14 * self.ecology_rng.unit();
            if drive > best_drive {
                best_drive = drive;
                best_challenger = Some(m);
            }
        }

        let defense = cur_stamina * (1.16 - 0.56 * comp);
        if let Some(challenger) = best_challenger {
            if best_drive > defense {
                self.lead_owner = challenger;
                self.lead_dwell_beats = 0;
                self.lead_handoffs += 1;
                self.stamina[challenger.index()] =
                    (self.stamina[challenger.index()] + 0.35).clamp(0.72, 1.0);
                self.hunger[challenger.index()] = 0.0;
                self.stamina[cur_idx] = (self.stamina[cur_idx] * 0.58).max(0.18);
                // Let the new lead speak promptly
                self.next_phrase_beat[challenger.index()] =
                    self.next_phrase_beat[challenger.index()].min(beat);
                return (true, prev_lead);
            }
        }

        (false, prev_lead)
    }

    // ------------------------------------------------------------------------
    // 5. Dynamic Non-Grid Harmony (Glass)
    // ------------------------------------------------------------------------

    fn step_harmony(
        &mut self,
        beat: u32,
        sensors: &EffectiveSensors,
        regime_changed: bool,
        handoff: bool,
    ) -> Option<ChordSpec> {
        let beat_in_bar = (beat % 4) as u8;
        let coda_start = self.total_beats.saturating_sub(8);

        // Beat 0: opening harmonic anchor
        if beat == 0 {
            self.chord_age_beats = 0;
            self.chord_target_dwell = if self.regime.is_full_groove() { 8 } else { 10 };
            return Some(ChordSpec {
                label: CHORDS[self.chord_idx].name.to_string(),
                root_midi: self.chord_root_midi,
                voicing: self.chord_voicing,
                off_grid: false,
                reason: "opening_anchor".to_string(),
            });
        }

        if self.regime == GrooveRegime::Vacuum {
            return None;
        }

        // Entering final 8-beat coda: resolve smoothly to tonic
        if beat == coda_start {
            let tonic_idx = if self.cfg.weirdness >= 0.72 { 11 } else { 0 };
            let chord = CHORDS[tonic_idx];
            self.chord_idx = tonic_idx;
            self.chord_root_midi = pitch_off(self.cfg.root_midi, chord.root_off);
            self.voicing_opened = false;
            self.chord_voicing =
                smooth_voicing(self.cfg.root_midi, chord, self.chord_voicing, false);
            self.chord_age_beats = 0;
            self.chord_target_dwell = 8;
            return Some(ChordSpec {
                label: chord.name.to_string(),
                root_midi: self.chord_root_midi,
                voicing: self.chord_voicing,
                off_grid: false,
                reason: "coda_resolution".to_string(),
            });
        }

        if self.in_coda {
            return None;
        }

        // Compute live acoustic friction against current held harmony
        let chamber_friction = if let Some(cm) = sensors.chamber_peak_midi {
            let iv = (i32::from(cm) - i32::from(self.chord_root_midi)).rem_euclid(12);
            if matches!(iv, 1 | 6 | 11) {
                0.28 * self.cfg.listen_coupling
            } else {
                0.08 * self.cfg.listen_coupling
            }
        } else {
            0.0
        };
        let friction = (sensors.flux * 0.40
            + sensors.low_mid_rms * 1.15
            + self.tension * 0.30
            + chamber_friction)
            .clamp(0.0, 1.8);

        let mut should_change = false;
        let mut off_grid = false;
        let mut reason = String::new();

        // Check dramatic mid-bar off-grid chord shift (beats 2 or 3: beat_in_bar == 1 || 2)
        if matches!(beat_in_bar, 1 | 2) && self.chord_age_beats >= 5 {
            let comp = self.cfg.competition;
            let w = self.cfg.weirdness;
            let friction_thresh = 0.64 - 0.20 * comp - 0.14 * w;

            if sensors.chamber_peak_midi.is_some()
                && sensors.chamber_prominence_db >= 4.5
                && self.cfg.listen_coupling > 0.2
                && self.harmony_rng.unit() < 0.68
            {
                should_change = true;
                off_grid = true;
                reason = "chamber_resonance_pivot".to_string();
            } else if handoff && comp >= 0.35 && self.harmony_rng.unit() < 0.65 {
                should_change = true;
                off_grid = true;
                reason = "handoff_reharmonization".to_string();
            } else if friction >= friction_thresh
                && self.harmony_rng.unit() < (0.22 + 0.30 * comp + 0.24 * w)
            {
                should_change = true;
                off_grid = true;
                reason = "acoustic_friction_pivot".to_string();
            } else if self.chord_age_beats >= 7
                && (comp + w) * 0.5 >= 0.42
                && self.harmony_rng.unit() < 0.26
            {
                should_change = true;
                off_grid = true;
                reason = "mid_bar_harmonic_surge".to_string();
            }
        } else if beat_in_bar == 0 {
            // On-grid harmonic change driven by regime arrival or dynamic chord dwell (including 10-14 beat pedals!)
            if regime_changed && self.chord_age_beats >= 4 {
                should_change = true;
                reason = "regime_arrival_harmony".to_string();
            } else if self.chord_age_beats >= self.chord_target_dwell {
                should_change = true;
                reason = if self.chord_target_dwell >= 10 {
                    "pedal_release".to_string()
                } else {
                    "harmonic_cadence".to_string()
                };
            }
        }

        if !should_change {
            return None;
        }

        let (next_idx, adopted_chamber) = self.choose_next_chord(sensors);
        let chord = CHORDS[next_idx];
        self.chord_idx = next_idx;
        self.chord_root_midi = pitch_off(self.cfg.root_midi, chord.root_off);

        // Acoustic congestion relief: open upper voicing when low-mid energy is dense
        let open_voicing =
            (sensors.low_mid_rms > 0.16 && self.cfg.listen_coupling > 0.0)
                || self.regime == GrooveRegime::PolyrhythmicDrive;
        self.voicing_opened = open_voicing;
        self.chord_voicing =
            smooth_voicing(self.cfg.root_midi, chord, self.chord_voicing, open_voicing);
        self.chord_age_beats = 0;

        // Next target dwell: atmospheric pedal (10..=14 beats) in spacious low-friction passages, 6..=8 in grooves
        self.chord_target_dwell = if !self.regime.is_full_groove()
            && friction < 0.55
            && sensors.openness > 0.42
            && self.harmony_rng.unit() < 0.58
        {
            10 + (self.harmony_rng.index(3) as u32) * 2 // 10, 12, or 14 beats
        } else if self.regime.is_full_groove() {
            if self.harmony_rng.unit() < 0.30 {
                4
            } else {
                8
            }
        } else {
            8
        };

        if off_grid {
            self.off_grid_chord_changes += 1;
        }
        if adopted_chamber {
            self.chamber_adoptions += 1;
        }

        Some(ChordSpec {
            label: chord.name.to_string(),
            root_midi: self.chord_root_midi,
            voicing: self.chord_voicing,
            off_grid,
            reason,
        })
    }

    fn choose_next_chord(&mut self, sensors: &EffectiveSensors) -> (usize, bool) {
        let w = self.cfg.weirdness;
        let profile = style_profile(self.cfg.style);
        let max_tier: u8 = if w < 0.35 {
            0
        } else if w < 0.68 {
            1
        } else {
            2
        };

        let chamber_pc = sensors.chamber_peak_midi.map(|m| m % 12);
        let last_chord = CHORDS[self.chord_idx];

        let mut best_score = f32::NEG_INFINITY;
        let mut best_idx = 0usize;
        let mut best_used_chamber = false;

        for (idx, chord) in CHORDS.iter().enumerate() {
            if idx == self.chord_idx || chord.tier > max_tier {
                continue;
            }
            let jitter = 0.62 * self.harmony_rng.unit();
            let style_bias = if chord.dark {
                profile.darkness * 0.70
            } else {
                (1.0 - profile.darkness) * 0.52
            };

            let tier_bias = match (max_tier, chord.tier) {
                (0, 0) => 0.40,
                (1, 1) => 0.90 * ((w - 0.30) / 0.38).clamp(0.0, 1.0),
                (2, 2) => 2.25 * ((w - 0.60) / 0.40).clamp(0.30, 1.0),
                (2, 1) => 0.85,
                _ => 0.0,
            };

            let vl_dist = chord
                .tones
                .iter()
                .zip(last_chord.tones)
                .map(|(a, b)| (a - b).abs())
                .sum::<i16>() as f32;
            let vl_weight = if w >= 0.68 { 0.012 } else { 0.036 };

            let root_step = (chord.root_off - last_chord.root_off).rem_euclid(12);
            let surprise = if w >= 0.68 && matches!(root_step, 1 | 4 | 6 | 8 | 11) {
                0.78
            } else {
                0.0
            };

            let tension_fit = if self.tension > 0.62 && chord.dark {
                0.35
            } else if self.tension < 0.40 && !chord.dark {
                0.30
            } else {
                0.0
            };

            let mut chamber_bonus = 0.0f32;
            if let Some(target_pc) = chamber_pc {
                let c_root_pc = (i32::from(self.cfg.root_midi) + i32::from(chord.root_off)).rem_euclid(12);
                let iv = (i32::from(target_pc) - c_root_pc).rem_euclid(12);
                let color_fit = if w >= 0.68 {
                    match iv {
                        6 | 11 | 1 => 2.30,
                        2 | 5 | 10 => 1.55,
                        _ => -0.25,
                    }
                } else {
                    match iv {
                        2 | 11 => 2.15,
                        10 | 3 | 4 => 1.70,
                        5 | 7 => 1.05,
                        _ => -0.30,
                    }
                };
                chamber_bonus = self.cfg.listen_coupling * color_fit;
            }

            let score = jitter
                + style_bias
                + tier_bias
                + surprise
                + tension_fit
                + chamber_bonus
                - vl_weight * vl_dist;
            if score > best_score {
                best_score = score;
                best_idx = idx;
                best_used_chamber = chamber_bonus > 0.60;
            }
        }

        (best_idx, best_used_chamber)
    }

    // ------------------------------------------------------------------------
    // 6. Cross-Instrument Motif Theft & Phrase Queuing
    // ------------------------------------------------------------------------

    fn step_motif_theft(
        &mut self,
        beat: u32,
        sensors: &EffectiveSensors,
        handoff: bool,
        prev_lead: MusicianId,
    ) -> Option<MotifTheft> {
        let comp = self.cfg.competition;
        if comp <= 0.15
            || self.regime == GrooveRegime::Vacuum
            || beat < 4
            || beat + 4 >= self.total_beats
            || self.in_coda
        {
            return None;
        }

        let cooldown_ok = self
            .last_theft_beat
            .is_none_or(|lt| beat.saturating_sub(lt) >= 6);
        if !cooldown_ok {
            return None;
        }

        // Determine thief and source musician
        let rival_holding = self.holding_until_beat[self.lead_owner.index()] > beat;
        let chamber_ready =
            sensors.chamber_peak_hz.is_some() && sensors.chamber_prominence_db >= 3.5;

        let (triggered, from, to) = if handoff && self.theft_rng.unit() < (0.55 + 0.35 * comp) {
            // Baton-pass theft: new lead steals and transforms outgoing lead's phrase!
            (true, prev_lead, self.lead_owner)
        } else if chamber_ready && self.theft_rng.unit() < (0.45 + 0.35 * comp) {
            let thief = if self.lead_owner == MusicianId::Spark {
                MusicianId::Vox
            } else {
                MusicianId::Spark
            };
            (true, self.lead_owner, thief)
        } else if sensors.openness >= 0.40 || rival_holding {
            let thief = match self.lead_owner {
                MusicianId::Vox => {
                    if self.hunger[MusicianId::Spark.index()]
                        >= self.hunger[MusicianId::Glass.index()]
                    {
                        MusicianId::Spark
                    } else {
                        MusicianId::Glass
                    }
                }
                MusicianId::Spark => MusicianId::Vox,
                MusicianId::Glass => {
                    if self.hunger[MusicianId::Spark.index()]
                        >= self.hunger[MusicianId::Vox.index()]
                    {
                        MusicianId::Spark
                    } else {
                        MusicianId::Vox
                    }
                }
                _ => MusicianId::Spark,
            };
            let prob = 0.14
                + 0.24 * comp
                + 0.20 * sensors.openness
                + if rival_holding { 0.14 } else { 0.0 };
            (self.theft_rng.unit() < prob, self.lead_owner, thief)
        } else {
            (false, self.lead_owner, MusicianId::Spark)
        };

        if !triggered || from == to {
            return None;
        }

        // Extract 3..=5 recent intervals from `from`'s motif memory ring
        let ring = &self.motif_rings[from.index().min(2)];
        let count = ring.len().clamp(3, 5);
        let mut raw_intervals: Vec<i16> = if ring.len() >= 3 {
            ring.iter().rev().take(count).copied().collect()
        } else {
            self.core_motif.iter().take(4).copied().collect()
        };
        raw_intervals.reverse();

        // Choose musical MotifTransform
        let transform = if chamber_ready
            && self.cfg.listen_coupling > 0.15
            && (self.cfg.weirdness >= 0.35 || self.theft_rng.unit() < 0.65)
        {
            MotifTransform::ChamberBend
        } else {
            let pool: &[MotifTransform] = if self.cfg.weirdness >= 0.68 {
                &[
                    MotifTransform::Invert,
                    MotifTransform::Diminish,
                    MotifTransform::OctaveLift,
                    MotifTransform::Echo,
                    MotifTransform::Augment,
                ]
            } else {
                &[
                    MotifTransform::Echo,
                    MotifTransform::Diminish,
                    MotifTransform::Augment,
                    MotifTransform::OctaveLift,
                    MotifTransform::Invert,
                ]
            };
            pool[self.theft_rng.index(pool.len())]
        };

        let anchor = raw_intervals[0];
        let transformed: Vec<i16> = match transform {
            MotifTransform::Echo => raw_intervals.clone(),
            MotifTransform::Invert => raw_intervals
                .iter()
                .map(|&iv| (2 * anchor - iv).clamp(-7, 22))
                .collect(),
            MotifTransform::Diminish => raw_intervals.clone(),
            MotifTransform::Augment => raw_intervals.clone(),
            MotifTransform::OctaveLift => raw_intervals
                .iter()
                .map(|&iv| (iv + 12).clamp(0, 28))
                .collect(),
            MotifTransform::ChamberBend => {
                if let Some(cm) = sensors.chamber_peak_midi {
                    let target_iv = i16::from(cm) - (i16::from(self.cfg.root_midi) + 12);
                    let shift = target_iv - anchor;
                    raw_intervals
                        .iter()
                        .map(|&iv| (iv + shift).clamp(-5, 24))
                        .collect()
                } else {
                    raw_intervals.clone()
                }
            }
        };

        let (lo_reg, hi_reg) = match to {
            MusicianId::Vox => (i32::from(self.cfg.root_midi) + 10, i32::from(self.cfg.root_midi) + 31),
            MusicianId::Spark => (i32::from(self.cfg.root_midi) + 14, i32::from(self.cfg.root_midi) + 36),
            _ => (i32::from(self.cfg.root_midi) + 12, i32::from(self.cfg.root_midi) + 34),
        };

        let target_midi = if transform == MotifTransform::ChamberBend {
            if let Some(cm) = sensors.chamber_peak_midi {
                fold_register(i32::from(cm), lo_reg, hi_reg)
            } else {
                fold_register(
                    i32::from(self.cfg.root_midi) + 12 + i32::from(transformed[0]),
                    lo_reg,
                    hi_reg,
                )
            }
        } else {
            fold_register(
                i32::from(self.cfg.root_midi) + 12 + i32::from(transformed[0]),
                lo_reg,
                hi_reg,
            )
        };

        let target_cents = if self.cfg.weirdness < 0.35 {
            0
        } else if transform == MotifTransform::ChamberBend {
            let mut c = sensors.chamber_peak_cents;
            if self.cfg.weirdness >= 0.72 && c.abs() < 24 {
                c = if beat % 2 == 0 { 28 } else { -26 };
            }
            c
        } else if self.cfg.weirdness >= 0.72 {
            let mag = (24.0 + 18.0 * ((self.cfg.weirdness - 0.68) / 0.32).clamp(0.0, 1.0)).round()
                as i16;
            if beat % 2 == 0 { mag } else { -mag }
        } else {
            0
        };

        let chamber_hz = if transform == MotifTransform::ChamberBend {
            if sensors.chamber_peak_hz.is_some() {
                self.chamber_adoptions += 1;
            }
            sensors.chamber_peak_hz
        } else {
            None
        };

        // Queue multi-beat transformed phrase so the theft plays smoothly over the next 2..=6 beats!
        self.enqueue_theft_phrase(
            beat,
            to,
            transform,
            &transformed,
            target_midi,
            target_cents,
            lo_reg,
            hi_reg,
        );

        let theft = MotifTheft {
            beat,
            from,
            to,
            transform,
            intervals: transformed,
            target_midi,
            target_cents,
            chamber_hz,
        };
        self.last_theft_beat = Some(beat);
        self.motif_thefts += 1;
        self.thefts.push(theft.clone());
        Some(theft)
    }

    #[allow(clippy::too_many_arguments)]
    fn enqueue_theft_phrase(
        &mut self,
        start_beat: u32,
        to: MusicianId,
        transform: MotifTransform,
        intervals: &[i16],
        anchor_midi: u8,
        target_cents: i16,
        lo_reg: i32,
        hi_reg: i32,
    ) {
        let track = match to {
            MusicianId::Vox => BandTrack::VoxLead,
            MusicianId::Glass => BandTrack::GlassThread,
            _ => BandTrack::SparkPluck,
        };
        let profile = style_profile(self.cfg.style);
        let allow_glide = to == MusicianId::Vox && profile.vox_allows_glide;

        // Rhythmic spacing in ticks per transform
        let step_ticks: u32 = match transform {
            MotifTransform::Diminish => PPQ / 2 + PPQ / 4, // brisk dotted-eighth sparkle (720t)
            MotifTransform::Augment => PPQ + PPQ / 2,      // lyrical stretched 1.5-beat contour
            MotifTransform::Echo => PPQ,                   // steady conversational quarter echo
            MotifTransform::OctaveLift => PPQ * 3 / 4,     // bright cascading lift
            MotifTransform::Invert => PPQ,
            MotifTransform::ChamberBend => PPQ + PPQ / 4,
        };
        let initial_offset: u32 = match transform {
            MotifTransform::Echo => PPQ / 2,
            MotifTransform::Diminish => PPQ / 4,
            _ => 0,
        };

        let mut cursor_ticks = initial_offset;
        let first_iv = intervals[0];
        let mut prev_midi: Option<i16> = None;

        for (idx, &iv) in intervals.iter().enumerate() {
            let rel_beat = cursor_ticks / PPQ;
            let tick_off = cursor_ticks % PPQ;
            let note_beat = start_beat + rel_beat;
            if note_beat >= self.total_beats.saturating_sub(2) {
                break;
            }
            let midi = if idx == 0 {
                anchor_midi
            } else {
                fold_register(i32::from(anchor_midi) + i32::from(iv - first_iv), lo_reg, hi_reg)
            };

            let dur = match transform {
                MotifTransform::Augment => (step_ticks * 9 / 10).max(PPQ),
                MotifTransform::Diminish => (step_ticks * 7 / 10).max(PPQ / 3),
                _ => (step_ticks * 8 / 10).max(PPQ / 2),
            };
            let vel_base: f32 = match to {
                MusicianId::Spark => 92.0,
                MusicianId::Vox => 94.0,
                _ => 84.0,
            };
            let vel = (vel_base - (idx as f32) * 3.0 + if idx + 1 == intervals.len() { 6.0 } else { 0.0 })
                .clamp(64.0, 108.0) as u8;
            let (glide_cents, glide_ms) = if allow_glide {
                if let Some(pm) = prev_midi {
                    if i16::from(midi) > pm && idx + 1 == intervals.len() {
                        (((pm - i16::from(midi)) * 32).clamp(-130, -35), 85)
                    } else {
                        (0, 0)
                    }
                } else {
                    (0, 0)
                }
            } else {
                (0, 0)
            };

            let note_cents = if idx == 0 || idx + 1 == intervals.len() {
                target_cents
            } else {
                0
            };

            self.phrase_queue.push(QueuedPhraseNote {
                beat: note_beat,
                tick_offset: tick_off,
                duration: dur,
                track,
                midi,
                cents: note_cents,
                velocity: vel,
                glide_cents,
                glide_ms,
                record_musician: Some(to),
                with_touch_or_orbit: idx == 0 || idx + 1 == intervals.len(),
            });

            prev_midi = Some(i16::from(midi));
            cursor_ticks += step_ticks;
        }

        let end_beat = start_beat + (cursor_ticks / PPQ).max(2);
        let idx = to.index().min(2);
        self.holding_until_beat[idx] = self.holding_until_beat[idx].max(end_beat);
        self.next_phrase_beat[idx] = self.next_phrase_beat[idx].max(end_beat + 2);
    }

    // ------------------------------------------------------------------------
    // 7. Beat-Level Musical Realization (Glass, Vox, Spark, Floor, Pulse, FX, Ghost)
    // ------------------------------------------------------------------------

    fn maybe_enqueue_lead_phrase(&mut self, beat: u32, sensors: &EffectiveSensors) {
        let lead = self.lead_owner;
        let idx = lead.index().min(2);

        // Final coda: at most one gentle farewell phrase on beat `total_beats - 6`
        if self.in_coda {
            if beat == self.total_beats.saturating_sub(6) {
                let farewell_midi = fold_register(
                    i32::from(self.cfg.root_midi) + 12 + i32::from(self.core_motif[0]),
                    i32::from(self.cfg.root_midi) + 12,
                    i32::from(self.cfg.root_midi) + 28,
                );
                let track = match lead {
                    MusicianId::Vox => BandTrack::VoxLead,
                    MusicianId::Glass => BandTrack::GlassThread,
                    _ => BandTrack::SparkPluck,
                };
                self.phrase_queue.push(QueuedPhraseNote {
                    beat,
                    tick_offset: PPQ / 4,
                    duration: PPQ * 3,
                    track,
                    midi: farewell_midi,
                    cents: 0,
                    velocity: 74,
                    glide_cents: 0,
                    glide_ms: 0,
                    record_musician: Some(lead),
                    with_touch_or_orbit: true,
                });
            }
            return;
        }

        if beat < self.next_phrase_beat[idx] {
            return;
        }

        // Evolving A - A' - B - C phrasing contours with breathing rests!
        let form = self.phrase_counter % 4;
        self.phrase_counter = self.phrase_counter.wrapping_add(1);

        let track = match lead {
            MusicianId::Vox => BandTrack::VoxLead,
            MusicianId::Glass => BandTrack::GlassThread,
            _ => BandTrack::SparkPluck,
        };
        let profile = style_profile(self.cfg.style);
        let allow_glide = lead == MusicianId::Vox && profile.vox_allows_glide;
        let w = self.cfg.weirdness;

        // (offset_ticks, motif_idx, duration_beats, extra_semitones, vel_scale)
        let steps: &[(u32, usize, f32, i16, f32)] = match (self.regime.is_full_groove(), form) {
            (false, 0) => &[
                (0, 0, 1.45, 0, 0.88),
                (PPQ + PPQ / 2, 1, 1.35, 0, 0.82),
                (3 * PPQ, 2, 2.10, 0, 0.94),
            ],
            (false, 1) => &[
                (PPQ / 2, 1, 1.25, 0, 0.84),
                (2 * PPQ, 2, 1.35, 2, 0.92),
                (3 * PPQ + PPQ / 2, 3, 2.00, 5, 0.98),
            ],
            (false, 2) => &[
                (PPQ, 3, 1.60, 7, 0.90),
                (3 * PPQ, 0, 2.20, 12, 0.92),
            ],
            (false, _) => &[
                (PPQ / 2, 4, 1.35, 0, 0.82),
                (2 * PPQ + PPQ / 2, 2, 1.50, 5, 0.94),
                (4 * PPQ + PPQ / 2, 0, 1.85, 0, 0.88),
            ],
            (true, 0) => &[
                // A: lyrical statement with breathing pocket
                (0, 0, 0.95, 0, 0.95),
                (PPQ + PPQ / 4, 2, 0.85, 0, 0.88),
                (2 * PPQ + PPQ / 2, 1, 1.25, 0, 0.98),
                (4 * PPQ, 3, 1.75, 0, 0.92),
            ],
            (true, 1) => &[
                // A': syncopated climb
                (PPQ / 2, 0, 0.85, 0, 0.90),
                (PPQ + PPQ / 2, 2, 0.90, 3, 0.96),
                (2 * PPQ + 3 * PPQ / 4, 3, 1.15, 5, 1.04),
                (4 * PPQ + PPQ / 2, 4, 1.60, 0, 0.90),
            ],
            (true, 2) => &[
                // B: wide contrasting call leaving space for rival theft!
                (PPQ, 3, 1.30, 7, 0.96),
                (2 * PPQ + PPQ / 2, 2, 1.05, 0, 0.86),
                (4 * PPQ, 0, 1.55, 0, 0.92),
            ],
            (true, _) => &[
                // C: expressive rising cadence
                (0, 1, 0.80, 0, 0.90),
                (PPQ, 4, 0.85, 5, 0.95),
                (2 * PPQ, 2, 1.15, 7, 1.04),
                (3 * PPQ + PPQ / 2, 0, 1.95, 12, 0.98),
            ],
        };

        let (lo_reg, hi_reg) = match lead {
            MusicianId::Vox => (i32::from(self.cfg.root_midi) + 10, i32::from(self.cfg.root_midi) + 33),
            MusicianId::Spark => (i32::from(self.cfg.root_midi) + 14, i32::from(self.cfg.root_midi) + 36),
            _ => (i32::from(self.cfg.root_midi) + 12, i32::from(self.cfg.root_midi) + 34),
        };

        let chord_tones = CHORDS[self.chord_idx].tones;
        let mut prev_midi: Option<i16> = None;
        let mut max_end_beat = beat + 2;

        for (ni, &(offset_t, m_idx, hold_beats, extra_st, vel_scale)) in steps.iter().enumerate() {
            let weird_shift = if w >= 0.68 && ni % 2 == 1 {
                PPQ / 4
            } else {
                0
            };
            let total_off = offset_t + weird_shift;
            let note_beat = beat + total_off / PPQ;
            let tick_offset = total_off % PPQ;
            if note_beat >= self.total_beats.saturating_sub(2) {
                break;
            }

            let base_iv = self.core_motif[m_idx % self.core_motif.len()];
            // Gently pull 1st or last tone toward chord color or chamber peak when coupled
            let chord_color = if ni == 0 && self.melody_rng.unit() < 0.45 {
                chord_tones[self.melody_rng.index(4)]
            } else {
                base_iv
            };
            let weird_leap: i16 = if w >= 0.70 && ni + 1 == steps.len() {
                if form % 2 == 0 { 6 } else { -5 }
            } else {
                0
            };

            let midi = if ni + 1 == steps.len()
                && sensors.chamber_peak_midi.is_some()
                && self.cfg.listen_coupling > 0.35
                && self.melody_rng.unit() < 0.40
            {
                self.chamber_adoptions += 1;
                fold_register(i32::from(sensors.chamber_peak_midi.unwrap()), lo_reg, hi_reg)
            } else {
                fold_register(
                    i32::from(self.cfg.root_midi) + 12 + i32::from(chord_color + extra_st + weird_leap),
                    lo_reg,
                    hi_reg,
                )
            };

            let dur_ticks = ((hold_beats * (0.78 + 0.30 * self.cfg.density) * PPQ as f32) as u32)
                .clamp(PPQ / 3, PPQ * 3);

            let (glide_cents, glide_ms) = if allow_glide {
                match prev_midi {
                    Some(pm) if i16::from(midi) > pm && ni + 1 == steps.len() => {
                        (((pm - i16::from(midi)) * 34).clamp(-140, -35), 90)
                    }
                    None if !self.regime.is_full_groove() => (-30, 75),
                    _ => (0, 0),
                }
            } else {
                (0, 0)
            };

            // Strict microtonal weirdness gradient: 0 cents for w < 0.35, >20 cents for w >= 0.72!
            let note_cents: i16 = if w < 0.35 {
                0
            } else if w >= 0.70 && ni + 1 == steps.len() {
                let mag = (24.0 + 18.0 * ((w - 0.70) / 0.30).clamp(0.0, 1.0)).round() as i16;
                if form % 2 == 0 { mag } else { -mag }
            } else if w >= 0.50 && ni + 1 == steps.len() && sensors.chamber_peak_cents != 0 {
                sensors.chamber_peak_cents
            } else {
                0
            };

            let vel = (94.0 * vel_scale * (0.88 + 0.16 * self.tension)).clamp(62.0, 112.0) as u8;
            let accent = if self.cfg.style == EnsembleStyle::GlassQuartet {
                ni + 1 == steps.len() && dur_ticks >= PPQ
            } else {
                ni == 0 || ni + 1 == steps.len()
            };

            self.phrase_queue.push(QueuedPhraseNote {
                beat: note_beat,
                tick_offset,
                duration: dur_ticks,
                track,
                midi,
                cents: note_cents,
                velocity: vel,
                glide_cents,
                glide_ms,
                record_musician: Some(lead),
                with_touch_or_orbit: accent,
            });

            prev_midi = Some(i16::from(midi));
            let end_b = note_beat + (tick_offset + dur_ticks).div_ceil(PPQ);
            max_end_beat = max_end_beat.max(end_b);
        }

        // Insert a lyrical breathing rest (2..=4 beats) before this lead starts another phrase
        let rest_beats = if self.regime.is_full_groove() {
            2 + (self.melody_rng.index(2) as u32)
        } else {
            3 + (self.melody_rng.index(2) as u32)
        };
        self.holding_until_beat[idx] = max_end_beat;
        self.next_phrase_beat[idx] = max_end_beat + rest_beats;
    }

    fn drain_phrase_queue(&mut self, beat: u32, notes: &mut Vec<BeatNoteEvent>) {
        let mut due = Vec::new();
        let mut keep = Vec::with_capacity(self.phrase_queue.len());
        for item in self.phrase_queue.drain(..) {
            if item.beat <= beat {
                due.push(item);
            } else {
                keep.push(item);
            }
        }
        self.phrase_queue = keep;

        let w = self.cfg.weirdness;
        for q in due {
            if q.beat < beat {
                continue;
            }
            notes.push(BeatNoteEvent {
                track: q.track,
                tick_offset: q.tick_offset,
                duration: q.duration,
                midi: q.midi,
                cents: q.cents,
                velocity: q.velocity,
                glide_cents: q.glide_cents,
                glide_ms: q.glide_ms,
            });

            // Record emitted pitch into owning musician's motif memory ring
            if let Some(m) = q.record_musician {
                let iv = i16::from(q.midi) - (i16::from(self.cfg.root_midi) + 12);
                let ring = &mut self.motif_rings[m.index().min(2)];
                if ring.len() >= 8 {
                    ring.pop_front();
                }
                ring.push_back(iv);
            }

            // Companion tactile touch / orbit shimmer accent
            if q.with_touch_or_orbit {
                match q.track {
                    BandTrack::VoxLead => {
                        let touch_midi = if self.cfg.style == EnsembleStyle::GlassQuartet {
                            clamp_midi(i32::from(q.midi) + 12)
                        } else {
                            q.midi
                        };
                        let touch_dur = if self.cfg.style == EnsembleStyle::GlassQuartet {
                            q.duration
                        } else {
                            (q.duration / 2).clamp(PPQ / 3, PPQ + PPQ / 2)
                        };
                        notes.push(BeatNoteEvent {
                            track: BandTrack::VoxTouch,
                            tick_offset: q.tick_offset,
                            duration: touch_dur,
                            midi: touch_midi,
                            cents: q.cents,
                            velocity: ((f32::from(q.velocity) * 0.74).round() as u8).max(40),
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    BandTrack::SparkPluck => {
                        let echo_off = (q.tick_offset + if w >= 0.68 { 320 } else { PPQ / 3 })
                            .min(PPQ - 40);
                        let orbit_midi = clamp_midi(
                            i32::from(q.midi)
                                + if w >= 0.68 {
                                    7
                                } else if q.midi < 78 {
                                    12
                                } else {
                                    0
                                },
                        );
                        notes.push(BeatNoteEvent {
                            track: BandTrack::SparkOrbit,
                            tick_offset: echo_off,
                            duration: q.duration + PPQ / 2,
                            midi: orbit_midi,
                            cents: q.cents,
                            velocity: ((f32::from(q.velocity) * (0.64 + 0.22 * w)).round() as u8)
                                .max(36),
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    _ => {}
                }
            }
        }
    }

    fn emit_glass(
        &mut self,
        beat: u32,
        sensors: &EffectiveSensors,
        chord_change: Option<&ChordSpec>,
        handoff: bool,
        notes: &mut Vec<BeatNoteEvent>,
        automation: &mut Vec<BeatAutoEvent>,
    ) {
        let profile = style_profile(self.cfg.style);
        let w = self.cfg.weirdness;

        // Re-voice lush GlassWall + GlassPad on every chord change, or softly refresh every 6 beats of a long pedal
        let pedal_refresh = self
            .last_glass_pad_beat
            .is_none_or(|b| beat.saturating_sub(b) >= 6);
        if chord_change.is_some() || pedal_refresh {
            self.last_glass_pad_beat = Some(beat);
            let hold_beats = if self.in_coda {
                self.total_beats.saturating_sub(beat).clamp(2, 8)
            } else {
                self.chord_target_dwell.clamp(4, 6)
            };
            let wall_dur = hold_beats * PPQ - 80;
            let base_vel = if self.in_coda {
                68.0
            } else if self.regime == GrooveRegime::PolyrhythmicDrive {
                92.0
            } else if self.regime.is_full_groove() {
                86.0
            } else {
                78.0
            };

            for (vi, &midi) in self.chord_voicing.iter().enumerate() {
                let spread = (vi as u32) * 28;
                // At high weirdness (>= 0.72), top overtone glass voice shimmers microtonally
                let glass_cents: i16 = if w >= 0.72 && vi == 3 {
                    let mag = (22.0 + 14.0 * ((w - 0.72) / 0.28).clamp(0.0, 1.0)).round() as i16;
                    if beat % 2 == 0 { mag } else { -mag }
                } else {
                    0
                };
                notes.push(BeatNoteEvent {
                    track: BandTrack::GlassWall,
                    tick_offset: spread,
                    duration: wall_dur.saturating_sub(spread).max(PPQ),
                    midi,
                    cents: glass_cents,
                    velocity: (base_vel - (vi as f32) * 3.0).clamp(54.0, 98.0) as u8,
                    glide_cents: 0,
                    glide_ms: 0,
                });
            }

            for (pi, &midi) in [self.chord_voicing[1], self.chord_voicing[3]]
                .iter()
                .enumerate()
            {
                let lift = if self.regime.is_full_groove() || self.voicing_opened {
                    12
                } else {
                    0
                };
                let pad_midi = clamp_midi(i32::from(midi) + lift);
                notes.push(BeatNoteEvent {
                    track: BandTrack::GlassPad,
                    tick_offset: (pi as u32) * 44,
                    duration: wall_dur.saturating_sub((pi as u32) * 44).max(PPQ),
                    midi: pad_midi,
                    cents: 0,
                    velocity: if self.in_coda {
                        60
                    } else {
                        (76.0 - (pi as f32) * 4.0) as u8
                    },
                    glide_cents: 0,
                    glide_ms: 0,
                });
            }

            // Record top chord color into Glass motif ring so rivals can steal Glass's harmonic voice-leading!
            let top_iv = i16::from(self.chord_voicing[3]) - (i16::from(self.cfg.root_midi) + 12);
            if self.motif_rings[MusicianId::Glass.index()].len() >= 8 {
                self.motif_rings[MusicianId::Glass.index()].pop_front();
            }
            self.motif_rings[MusicianId::Glass.index()].push_back(top_iv);
        }

        // Sparse crystalline GlassThread arpeggio shimmer in open pockets when Glass is supporting
        if !self.in_coda
            && self.lead_owner != MusicianId::Glass
            && sensors.openness > 0.50
            && beat % 2 == 1
            && self.melody_rng.unit() < (0.28 + 0.34 * self.cfg.density)
        {
            let tone = self.chord_voicing[1 + self.melody_rng.index(3)];
            let thread_midi = clamp_midi(i32::from(tone) + 12);
            let cents = if w >= 0.72 {
                if beat % 4 == 1 { 24 } else { -24 }
            } else {
                0
            };
            notes.push(BeatNoteEvent {
                track: BandTrack::GlassThread,
                tick_offset: PPQ / 2,
                duration: PPQ + PPQ / 4,
                midi: thread_midi,
                cents,
                velocity: (58.0 + 16.0 * sensors.openness).clamp(48.0, 78.0) as u8,
                glide_cents: 0,
                glide_ms: 0,
            });
        }

        // Smooth Glass automation every 2 beats or on chord/handoff events
        if beat % 2 == 0 || chord_change.is_some() || handoff {
            let energy = self.regime.nominal_energy();
            let coda_fade = if self.in_coda {
                let rem = self.total_beats.saturating_sub(beat) as f32;
                (rem / 8.0).clamp(0.32, 1.0)
            } else {
                1.0
            };
            let glass_tone = (0.34
                + 0.32 * energy
                + 0.14 * self.tension
                + if self.voicing_opened { 0.08 } else { 0.0 }
                + (w - 0.4) * 0.14)
                .clamp(0.22, profile.tone_ceiling);
            let glass_motion = (0.30 + 0.28 * energy + 0.30 * w).clamp(0.22, 0.92);
            let glass_gain = (if self.lead_owner == MusicianId::Glass {
                0.94
            } else if self.voicing_opened {
                0.76
            } else {
                0.84
            } * coda_fade)
                .clamp(0.25, 0.98);

            automation.push(BeatAutoEvent {
                track: BandTrack::GlassWall,
                tick_offset: 0,
                target: ControlTarget::Tone,
                value: glass_tone,
            });
            automation.push(BeatAutoEvent {
                track: BandTrack::GlassWall,
                tick_offset: 0,
                target: ControlTarget::Motion,
                value: glass_motion,
            });
            automation.push(BeatAutoEvent {
                track: BandTrack::GlassWall,
                tick_offset: 0,
                target: ControlTarget::Gain,
                value: glass_gain,
            });
            automation.push(BeatAutoEvent {
                track: BandTrack::GlassPad,
                tick_offset: 0,
                target: ControlTarget::Tone,
                value: (glass_tone * 0.86).clamp(0.20, profile.tone_ceiling),
            });
            automation.push(BeatAutoEvent {
                track: BandTrack::GlassPad,
                tick_offset: 0,
                target: ControlTarget::Gain,
                value: (0.86 * coda_fade).clamp(0.28, 0.94),
            });
        }
    }

    fn emit_melodic_automation(
        &self,
        beat: u32,
        sensors: &EffectiveSensors,
        handoff: bool,
        automation: &mut Vec<BeatAutoEvent>,
    ) {
        if beat % 2 != 0 && !handoff {
            return;
        }
        let profile = style_profile(self.cfg.style);
        let coda_fade = if self.in_coda {
            let rem = self.total_beats.saturating_sub(beat) as f32;
            (rem / 8.0).clamp(0.35, 1.0)
        } else {
            1.0
        };
        let vox_gain = (if self.lead_owner == MusicianId::Vox {
            1.0
        } else {
            0.78
        } * coda_fade)
            .clamp(0.30, 1.0);
        let spark_gain = (if self.lead_owner == MusicianId::Spark {
            1.0
        } else {
            0.84
        } * coda_fade)
            .clamp(0.30, 1.0);
        let tone = (0.38 + 0.30 * self.tension + 0.12 * sensors.openness)
            .clamp(0.24, profile.tone_ceiling);

        automation.push(BeatAutoEvent {
            track: BandTrack::VoxLead,
            tick_offset: 0,
            target: ControlTarget::Tone,
            value: tone,
        });
        automation.push(BeatAutoEvent {
            track: BandTrack::VoxLead,
            tick_offset: 0,
            target: ControlTarget::Gain,
            value: vox_gain,
        });
        automation.push(BeatAutoEvent {
            track: BandTrack::SparkPluck,
            tick_offset: 0,
            target: ControlTarget::Tone,
            value: (tone * 0.96).clamp(0.24, profile.tone_ceiling),
        });
        automation.push(BeatAutoEvent {
            track: BandTrack::SparkPluck,
            tick_offset: 0,
            target: ControlTarget::Gain,
            value: spark_gain,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_floor(
        &mut self,
        beat: u32,
        beat_in_bar: u8,
        sensors: &EffectiveSensors,
        chord_changed: bool,
        is_impact_arrival: bool,
        notes: &mut Vec<BeatNoteEvent>,
        automation: &mut Vec<BeatAutoEvent>,
    ) {
        let bass_midi = fold_register(i32::from(self.chord_root_midi) - 12, 30, 48);
        // Trim bass velocity slightly if live sub energy is already thick
        let sub_trim: f32 = if sensors.sub_rms > 0.26 && self.cfg.listen_coupling > 0.0 {
            10.0
        } else {
            0.0
        };

        // Impact SubBoom on beat 0 or major groove arrival
        if beat == 0 || is_impact_arrival {
            notes.push(BeatNoteEvent {
                track: BandTrack::FloorSub,
                tick_offset: 0,
                duration: PPQ * 2,
                midi: bass_midi,
                cents: 0,
                velocity: if beat == 0 { 84 } else { 116 },
                glide_cents: 0,
                glide_ms: 0,
            });
        }

        if self.in_coda {
            if beat == self.total_beats.saturating_sub(8) {
                notes.push(BeatNoteEvent {
                    track: BandTrack::FloorBass,
                    tick_offset: 0,
                    duration: PPQ * 4,
                    midi: bass_midi,
                    cents: 0,
                    velocity: 70,
                    glide_cents: 0,
                    glide_ms: 0,
                });
            }
            return;
        }

        match self.regime {
            GrooveRegime::Stillness => {
                if chord_changed || beat_in_bar == 0 && beat % 8 == 0 {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::FloorBass,
                        tick_offset: 0,
                        duration: PPQ * 4 - 96,
                        midi: bass_midi,
                        cents: 0,
                        velocity: (80.0 - sub_trim).clamp(58.0, 92.0) as u8,
                        glide_cents: -90,
                        glide_ms: 140,
                    });
                }
            }
            GrooveRegime::MicroPulse => {
                if beat_in_bar == 0 || chord_changed {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::FloorBass,
                        tick_offset: 0,
                        duration: PPQ * 2 - 80,
                        midi: bass_midi,
                        cents: 0,
                        velocity: (86.0 - sub_trim).clamp(62.0, 98.0) as u8,
                        glide_cents: -80,
                        glide_ms: 110,
                    });
                } else if beat_in_bar == 2 && self.groove_rng.unit() < 0.55 {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::FloorBass,
                        tick_offset: PPQ / 2,
                        duration: PPQ,
                        midi: clamp_midi(i32::from(bass_midi) + 7),
                        cents: 0,
                        velocity: (74.0 - sub_trim).clamp(54.0, 88.0) as u8,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
            }
            GrooveRegime::HalftimeCavern => {
                if beat_in_bar == 0 || chord_changed {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::FloorBass,
                        tick_offset: 0,
                        duration: PPQ * 2 + PPQ / 4,
                        midi: bass_midi,
                        cents: 0,
                        velocity: (106.0 - sub_trim).clamp(78.0, 114.0) as u8,
                        glide_cents: -140,
                        glide_ms: 130,
                    });
                } else if beat_in_bar == 2 {
                    let oct = if (beat / 4) % 2 == 1 { 12 } else { 0 };
                    notes.push(BeatNoteEvent {
                        track: BandTrack::FloorBass,
                        tick_offset: PPQ / 2,
                        duration: PPQ + PPQ / 4,
                        midi: clamp_midi(i32::from(bass_midi) + oct),
                        cents: 0,
                        velocity: (98.0 - sub_trim).clamp(72.0, 108.0) as u8,
                        glide_cents: if oct > 0 { -1200 } else { -80 },
                        glide_ms: 110,
                    });
                }
            }
            GrooveRegime::SyncopatedBounce => {
                // Modern octave-jumping syncopated bounce bassline
                match beat_in_bar {
                    0 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::FloorBass,
                            tick_offset: 0,
                            duration: PPQ * 3 / 4,
                            midi: bass_midi,
                            cents: 0,
                            velocity: (106.0 - sub_trim).clamp(80.0, 114.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    1 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::FloorBass,
                            tick_offset: PPQ / 2,
                            duration: PPQ / 2,
                            midi: clamp_midi(i32::from(bass_midi) + 12),
                            cents: 0,
                            velocity: (98.0 - sub_trim).clamp(74.0, 106.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    2 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::FloorBass,
                            tick_offset: PPQ / 2,
                            duration: PPQ * 3 / 4,
                            midi: bass_midi,
                            cents: 0,
                            velocity: (102.0 - sub_trim).clamp(76.0, 110.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    _ => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::FloorBass,
                            tick_offset: PPQ / 2,
                            duration: PPQ / 2 - 40,
                            midi: clamp_midi(i32::from(bass_midi) + 7),
                            cents: 0,
                            velocity: (94.0 - sub_trim).clamp(70.0, 104.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                }
            }
            GrooveRegime::PolyrhythmicDrive => {
                // Kinetic 3-against-4 / accented bass propulsion
                if beat_in_bar == 0 || beat % 3 == 0 || chord_changed {
                    let lift = if beat % 3 == 0 && beat_in_bar != 0 {
                        12
                    } else {
                        0
                    };
                    notes.push(BeatNoteEvent {
                        track: BandTrack::FloorBass,
                        tick_offset: 0,
                        duration: PPQ * 3 / 4,
                        midi: clamp_midi(i32::from(bass_midi) + lift),
                        cents: 0,
                        velocity: (108.0 - sub_trim).clamp(80.0, 116.0) as u8,
                        glide_cents: if lift > 0 { -240 } else { -90 },
                        glide_ms: 95,
                    });
                }
                if beat_in_bar == 2 || beat_in_bar == 3 {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::FloorBass,
                        tick_offset: PPQ / 2,
                        duration: PPQ / 2 - 32,
                        midi: clamp_midi(i32::from(bass_midi) + if beat_in_bar == 3 { 7 } else { 0 }),
                        cents: 0,
                        velocity: (96.0 - sub_trim).clamp(72.0, 106.0) as u8,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
            }
            GrooveRegime::Vacuum => {}
        }

        if beat % 4 == 0 {
            automation.push(BeatAutoEvent {
                track: BandTrack::FloorBass,
                tick_offset: 0,
                target: ControlTarget::Gain,
                value: 1.0,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_pulse_and_fx(
        &mut self,
        beat: u32,
        beat_in_bar: u8,
        _sensors: &EffectiveSensors,
        is_turnaround: bool,
        is_impact_arrival: bool,
        is_step_down: bool,
        launch_riser_beats: Option<u32>,
        notes: &mut Vec<BeatNoteEvent>,
    ) {
        let profile = style_profile(self.cfg.style);
        let swing = profile.swing_ticks;
        let eighth = PPQ / 2;
        let sixteenth = PPQ / 4;
        let w = self.cfg.weirdness;

        // Riser swell launched automatically on turnaround entry
        if let Some(rem_beats) = launch_riser_beats {
            let dur = (rem_beats * PPQ).saturating_sub(48).max(PPQ);
            notes.push(BeatNoteEvent {
                track: BandTrack::FxRiser,
                tick_offset: 0,
                duration: dur,
                midi: pitch_off(self.cfg.root_midi, 12),
                cents: 0,
                velocity: (88.0 + 18.0 * self.tension).clamp(84.0, 108.0) as u8,
                glide_cents: 0,
                glide_ms: 0,
            });
        }

        // Crash shimmer on impact arrivals AND gentle release crash on step-downs / coda
        if is_impact_arrival {
            notes.push(BeatNoteEvent {
                track: BandTrack::FxCrash,
                tick_offset: 0,
                duration: PPQ * 4,
                midi: 49,
                cents: 0,
                velocity: (96.0 + 12.0 * self.tension).clamp(90.0, 110.0) as u8,
                glide_cents: 0,
                glide_ms: 0,
            });
        } else if is_step_down {
            notes.push(BeatNoteEvent {
                track: BandTrack::FxCrash,
                tick_offset: 0,
                duration: PPQ * 4,
                midi: 49,
                cents: 0,
                velocity: 72,
                glide_cents: 0,
                glide_ms: 0,
            });
        }

        if self.in_coda {
            if beat == self.total_beats.saturating_sub(7) {
                notes.push(BeatNoteEvent {
                    track: BandTrack::PulseHat,
                    tick_offset: 0,
                    duration: 160,
                    midi: 42,
                    cents: 0,
                    velocity: 32,
                    glide_cents: 0,
                    glide_ms: 0,
                });
            }
            return;
        }

        // Automatic accelerating turnaround fill during the 4-beat groove lead-in
        if is_turnaround {
            if let Some(pending) = self.pending_transition {
                let rem = pending.trigger_beat.saturating_sub(beat);
                if rem == 4 && self.regime.is_full_groove() {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseKick,
                        tick_offset: 0,
                        duration: 200,
                        midi: 36,
                        cents: 0,
                        velocity: 110,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                match rem {
                    4 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseSnare,
                            tick_offset: eighth,
                            duration: 120,
                            midi: 38,
                            cents: 0,
                            velocity: 54,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    3 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseSnare,
                            tick_offset: 0,
                            duration: 120,
                            midi: 38,
                            cents: 0,
                            velocity: 66,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseHat,
                            tick_offset: eighth,
                            duration: 130,
                            midi: 42,
                            cents: 0,
                            velocity: 58,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    2 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseSnare,
                            tick_offset: 0,
                            duration: 115,
                            midi: 38,
                            cents: 0,
                            velocity: 78,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseSnare,
                            tick_offset: eighth,
                            duration: 115,
                            midi: 38,
                            cents: 0,
                            velocity: 88,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    _ => {
                        for (off, vel, hat) in [
                            (0, 94u8, false),
                            (sixteenth, 84, true),
                            (eighth, 102, false),
                            (3 * sixteenth, 112, true),
                        ] {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: off,
                                duration: 105,
                                midi: 38,
                                cents: 0,
                                velocity: vel,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            if hat {
                                notes.push(BeatNoteEvent {
                                    track: BandTrack::PulseHat,
                                    tick_offset: off,
                                    duration: 135,
                                    midi: 42,
                                    cents: 0,
                                    velocity: ((f32::from(vel) * 0.72) as u8).max(40),
                                    glide_cents: 0,
                                    glide_ms: 0,
                                });
                            }
                        }
                    }
                }
                return;
            }
        }

        let jitter = |rng: &mut Rng, max: i32| -> i32 { (rng.signed() * max as f32).round() as i32 };
        let place = |base: u32, j: i32| -> u32 { (base as i32 + j).clamp(0, (PPQ - 20) as i32) as u32 };

        match self.regime {
            GrooveRegime::Stillness => {
                // Breathy sparse hat whisper at higher densities only
                if beat_in_bar == 2 && beat % 8 >= 4 && self.groove_rng.unit() < 0.35 * self.cfg.density {
                    let j = jitter(&mut self.groove_rng, 6);
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseHat,
                        tick_offset: place(eighth + swing / 2, j),
                        duration: 84,
                        midi: 42,
                        cents: 0,
                        velocity: (28.0 + 14.0 * self.groove_rng.unit()) as u8,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
            }
            GrooveRegime::MicroPulse => {
                if beat_in_bar == 0 && (beat / 4) % 2 == 0 {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseKick,
                        tick_offset: 0,
                        duration: 170,
                        midi: 36,
                        cents: 0,
                        velocity: 74,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                if beat_in_bar == 3 && self.groove_rng.unit() < 0.45 {
                    let j = jitter(&mut self.groove_rng, 5);
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseSnare,
                        tick_offset: place(eighth + swing / 2, j),
                        duration: 85,
                        midi: 38,
                        cents: 0,
                        velocity: 40,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                for step in [0u32, eighth] {
                    let sw = if step > 0 { swing / 2 } else { 0 };
                    if step > 0 || self.groove_rng.unit() < (0.45 + 0.30 * self.cfg.density) {
                        let j = jitter(&mut self.groove_rng, 6);
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseHat,
                            tick_offset: place(step + sw, j),
                            duration: 70,
                            midi: 42,
                            cents: 0,
                            velocity: (32.0 + 18.0 * self.groove_rng.unit() + if step > 0 { 12.0 } else { 0.0 }) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                }
            }
            GrooveRegime::HalftimeCavern => {
                // Sculpted heavy halftime pocket
                match beat_in_bar {
                    0 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseKick,
                            tick_offset: 0,
                            duration: 220,
                            midi: 36,
                            cents: 0,
                            velocity: if self.cfg.style == EnsembleStyle::IronChoir { 120 } else { 116 },
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    1 => {
                        if (beat / 4) % 2 == 1 {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: eighth,
                                duration: 195,
                                midi: 36,
                                cents: 0,
                                velocity: 94,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        if self.groove_rng.unit() < 0.60 {
                            let j = jitter(&mut self.groove_rng, 5);
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(3 * sixteenth + swing, j),
                                duration: 90,
                                midi: 38,
                                cents: 0,
                                velocity: 44,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                    2 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseSnare,
                            tick_offset: 0,
                            duration: 230,
                            midi: 38,
                            cents: 0,
                            velocity: if self.cfg.style == EnsembleStyle::IronChoir { 114 } else { 108 },
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                        if (beat / 4) % 2 == 0 {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: 3 * sixteenth,
                                duration: 190,
                                midi: 36,
                                cents: 0,
                                velocity: 96,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                    _ => {
                        if (beat / 4) % 2 == 1 {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: eighth,
                                duration: 190,
                                midi: 36,
                                cents: 0,
                                velocity: 92,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        if self.cfg.style == EnsembleStyle::IronChoir && self.groove_rng.unit() < 0.65 {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: eighth,
                                duration: 85,
                                midi: 38,
                                cents: 0,
                                velocity: 52,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                }
                // Swung 8th hats
                for (si, off) in [0u32, eighth].into_iter().enumerate() {
                    if si == 1 || self.groove_rng.unit() < 0.56 {
                        let sw = if si == 1 { swing } else { 0 };
                        let j = jitter(&mut self.groove_rng, 6);
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseHat,
                            tick_offset: place(off + sw, j),
                            duration: 74,
                            midi: 42,
                            cents: 0,
                            velocity: if si == 1 {
                                (64.0 + 18.0 * self.groove_rng.unit()) as u8
                            } else {
                                (36.0 + 16.0 * self.groove_rng.unit()) as u8
                            },
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                }
            }
            GrooveRegime::SyncopatedBounce => {
                // Energetic backbeat on beats 2 & 4 with syncopated kicks and off-beat open hats
                match beat_in_bar {
                    0 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseKick,
                            tick_offset: 0,
                            duration: 185,
                            midi: 36,
                            cents: 0,
                            velocity: 118,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                        if (beat / 4) % 2 == 1 {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: 3 * sixteenth,
                                duration: 170,
                                midi: 36,
                                cents: 0,
                                velocity: 96,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                    1 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseSnare,
                            tick_offset: 0,
                            duration: 175,
                            midi: 38,
                            cents: 0,
                            velocity: 108,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                        if self.groove_rng.unit() < 0.68 {
                            let j = jitter(&mut self.groove_rng, 5);
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(3 * sixteenth + swing, j),
                                duration: 92,
                                midi: 38,
                                cents: 0,
                                velocity: 48,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                    2 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseKick,
                            tick_offset: eighth,
                            duration: 180,
                            midi: 36,
                            cents: 0,
                            velocity: 102,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    _ => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseSnare,
                            tick_offset: 0,
                            duration: 175,
                            midi: 38,
                            cents: 0,
                            velocity: 110,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                        if self.groove_rng.unit() < 0.62 {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: 3 * sixteenth,
                                duration: 170,
                                midi: 36,
                                cents: 0,
                                velocity: 92,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                }
                // Velocity-tiered 16th/8th hats with open-hat shimmer on the "and"
                for step in 0..4u32 {
                    let is_open = step == 2;
                    let hit = step % 2 == 0
                        || (step == 3 && self.groove_rng.unit() < 0.65)
                        || (w >= 0.65 && step == 1 && self.groove_rng.unit() < 0.50);
                    if hit {
                        let sw = if step % 2 == 1 { swing / 2 } else { 0 };
                        let (dur, vel) = if is_open {
                            (185, (82.0 + 14.0 * self.groove_rng.unit()) as u8)
                        } else if step == 0 {
                            (70, (52.0 + 16.0 * self.groove_rng.unit()) as u8)
                        } else {
                            (58, (36.0 + 16.0 * self.groove_rng.unit()) as u8)
                        };
                        let j = jitter(&mut self.groove_rng, 6);
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseHat,
                            tick_offset: place(step * sixteenth + sw, j),
                            duration: dur,
                            midi: 42,
                            cents: 0,
                            velocity: vel,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                }
            }
            GrooveRegime::PolyrhythmicDrive => {
                // Driving 3-against-4 / 5-against-4 polyrhythmic energy!
                if beat_in_bar == 0 || beat % 3 == 0 {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseKick,
                        tick_offset: 0,
                        duration: 185,
                        midi: 36,
                        cents: 0,
                        velocity: if beat_in_bar == 0 { 122 } else { 104 },
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                if beat % 3 == 1 || beat_in_bar == 2 {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseKick,
                        tick_offset: eighth,
                        duration: 175,
                        midi: 36,
                        cents: 0,
                        velocity: 98,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                if beat_in_bar == 1 || beat_in_bar == 3 {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseSnare,
                        tick_offset: 0,
                        duration: 190,
                        midi: 38,
                        cents: 0,
                        velocity: 114,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                if beat % 5 == 2 || beat % 5 == 4 {
                    let j = jitter(&mut self.groove_rng, 4);
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseSnare,
                        tick_offset: place(3 * sixteenth, j),
                        duration: 86,
                        midi: 38,
                        cents: 0,
                        velocity: 56,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                for step in 0..4u32 {
                    let sw = if step % 2 == 1 { swing / 2 } else { 0 };
                    let poly_accent = (beat * 4 + step) % 3 == 0;
                    let (dur, vel) = if step == 2 {
                        (200, (86.0 + 14.0 * self.groove_rng.unit()) as u8)
                    } else if poly_accent {
                        (96, (72.0 + 14.0 * self.groove_rng.unit()) as u8)
                    } else {
                        (58, (42.0 + 16.0 * self.groove_rng.unit()) as u8)
                    };
                    let j = jitter(&mut self.groove_rng, 5);
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseHat,
                        tick_offset: place(step * sixteenth + sw, j),
                        duration: dur,
                        midi: 42,
                        cents: 0,
                        velocity: vel,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
            }
            GrooveRegime::Vacuum => {}
        }
    }

    fn maybe_emit_ghost(
        &mut self,
        beat: u32,
        sensors: &EffectiveSensors,
        theft: Option<&MotifTheft>,
        is_step_down: bool,
    ) -> Option<GhostTrigger> {
        // Keep Ghost strictly sparse & silky: minimum 10-beat cooldown, never in first 8 beats
        if beat < 8 || self.regime == GrooveRegime::Vacuum {
            return None;
        }
        let cooled = self
            .last_ghost_beat
            .is_none_or(|lg| beat.saturating_sub(lg) >= 10);
        if !cooled {
            return None;
        }

        let trigger = if let Some(th) = theft {
            let prob = if th.transform == MotifTransform::ChamberBend {
                0.85
            } else {
                0.55
            };
            if self.ghost_rng.unit() < prob {
                Some((
                    th.target_midi,
                    th.target_cents,
                    !self.regime.is_full_groove(),
                    0.56 + 0.22 * self.cfg.competition,
                ))
            } else {
                None
            }
        } else if is_step_down || beat == self.total_beats.saturating_sub(6) {
            let midi = sensors
                .chamber_peak_midi
                .map(|m| fold_register(i32::from(m), 60, 84))
                .unwrap_or_else(|| fold_register(i32::from(self.chord_voicing[3]), 60, 84));
            let cents = if self.cfg.weirdness < 0.35 {
                0
            } else {
                sensors.chamber_peak_cents
            };
            Some((midi, cents, true, 0.52))
        } else {
            None
        };

        let (target_midi, target_cents, is_cloud, intensity) = trigger?;
        self.last_ghost_beat = Some(beat);
        let pan = (self.ghost_rng.signed() * 0.56).clamp(-0.60, 0.60);
        let duration_beats = if is_cloud {
            2.4 + 1.4 * self.ghost_rng.unit()
        } else {
            1.4 + 1.0 * self.ghost_rng.unit()
        };

        Some(GhostTrigger {
            beat,
            target_midi,
            target_cents,
            duration_beats,
            pan,
            is_cloud,
            intensity: intensity.clamp(0.35, 0.85),
        })
    }

    fn emit_vacuum_drop(&self, automation: &mut Vec<BeatAutoEvent>) {
        for track in [
            BandTrack::VoxLead,
            BandTrack::VoxTouch,
            BandTrack::GlassPad,
            BandTrack::GlassWall,
            BandTrack::GlassThread,
            BandTrack::SparkPluck,
            BandTrack::SparkOrbit,
            BandTrack::FloorBass,
        ] {
            automation.push(BeatAutoEvent {
                track,
                tick_offset: 0,
                target: ControlTarget::Gain,
                value: 0.0,
            });
        }
    }

    fn emit_vacuum_restore(&self, automation: &mut Vec<BeatAutoEvent>) {
        for track in [
            BandTrack::VoxLead,
            BandTrack::VoxTouch,
            BandTrack::GlassPad,
            BandTrack::GlassWall,
            BandTrack::GlassThread,
            BandTrack::SparkPluck,
            BandTrack::SparkOrbit,
            BandTrack::FloorBass,
        ] {
            automation.push(BeatAutoEvent {
                track,
                tick_offset: 0,
                target: ControlTarget::Gain,
                value: 1.0,
            });
        }
    }

    // ------------------------------------------------------------------------
    // 8. Finalize Plan: Collision Prevention, Bounds Clamping & Monotonicity
    // ------------------------------------------------------------------------

    fn finalize_plan(
        &mut self,
        beat_tick: u32,
        notes: &mut Vec<BeatNoteEvent>,
        automation: &mut Vec<BeatAutoEvent>,
    ) {
        let remaining_ticks = self.total_ticks.saturating_sub(beat_tick);
        if remaining_ticks == 0 {
            notes.clear();
            automation.clear();
            return;
        }

        // Clamp every note to valid Score invariants
        let enforce_zero_cents = self.cfg.weirdness < 0.35;
        notes.retain_mut(|n| {
            n.tick_offset = n.tick_offset.min(PPQ - 1);
            let abs_tick = beat_tick + n.tick_offset;
            if abs_tick >= self.total_ticks {
                return false;
            }
            let max_dur = self.total_ticks - abs_tick;
            n.duration = n.duration.clamp(1, max_dur);
            n.midi = n.midi.clamp(24, 108);
            n.cents = if enforce_zero_cents {
                0
            } else {
                n.cents.clamp(-1200, 1200)
            };
            n.velocity = n.velocity.clamp(1, 127);
            n.glide_cents = n.glide_cents.clamp(-2400, 2400);
            n.glide_ms = n.glide_ms.min(5000);
            true
        });

        // Sort deterministically and eliminate same-track/same-tick/same-pitch collisions
        notes.sort_by_key(|n| (n.track.index(), n.tick_offset, n.midi));
        let mut clean_notes: Vec<BeatNoteEvent> = Vec::with_capacity(notes.len());
        for note in notes.drain(..) {
            if let Some(last) = clean_notes.last_mut() {
                if last.track == note.track
                    && last.tick_offset == note.tick_offset
                    && last.midi == note.midi
                {
                    if note.velocity > last.velocity {
                        *last = note;
                    }
                    continue;
                }
            }
            // Prevent same-pitch retrigger flange within 96 ticks on pitched tracks
            let abs_start = beat_tick + note.tick_offset;
            let is_perc = matches!(
                note.track,
                BandTrack::PulseKick
                    | BandTrack::PulseSnare
                    | BandTrack::PulseHat
                    | BandTrack::FxCrash
                    | BandTrack::FxRiser
            );
            if !is_perc {
                let prev_end = self.last_note_end_tick[note.track.index()][note.midi as usize];
                if prev_end > abs_start && abs_start + 96 >= prev_end {
                    // Skip tiny micro-overlap duplicate trigger
                    continue;
                }
            }
            self.last_note_end_tick[note.track.index()][note.midi as usize] =
                abs_start + note.duration;
            clean_notes.push(note);
        }

        // Trim any intra-beat same-track/same-pitch overlaps cleanly
        for i in 0..clean_notes.len() {
            for j in (i + 1)..clean_notes.len() {
                if clean_notes[j].track != clean_notes[i].track {
                    break;
                }
                if clean_notes[j].midi == clean_notes[i].midi
                    && clean_notes[j].tick_offset > clean_notes[i].tick_offset
                {
                    let gap = clean_notes[j].tick_offset - clean_notes[i].tick_offset;
                    if clean_notes[i].duration > gap {
                        clean_notes[i].duration = gap.max(1);
                    }
                    break;
                }
            }
        }
        *notes = clean_notes;

        // Sanitize, sort, and deduplicate automation events (strictly in 0..PPQ)
        for pt in automation.iter_mut() {
            pt.tick_offset = pt.tick_offset.min(PPQ - 1);
            pt.value = sanitize_unit(pt.value, 0.5);
        }
        automation.sort_by_key(|p| (p.track.index(), p.tick_offset, target_slot(p.target)));
        let mut clean_auto: Vec<BeatAutoEvent> = Vec::with_capacity(automation.len());
        for pt in automation.drain(..) {
            if let Some(last) = clean_auto.last_mut() {
                if last.track == pt.track
                    && last.tick_offset == pt.tick_offset
                    && last.target == pt.target
                {
                    last.value = pt.value;
                    continue;
                }
            }
            clean_auto.push(pt);
        }
        *automation = clean_auto;
    }

    fn update_symbolic_activity(&mut self, notes: &[BeatNoteEvent]) {
        for v in &mut self.last_emitted_activity {
            *v *= 0.55;
        }
        for n in notes {
            if let Some(m) = n.track.musician() {
                let idx = m.index();
                if idx < ACTIVE_MUSICIANS {
                    let add = (f32::from(n.velocity) / 127.0) * 0.42;
                    self.last_emitted_activity[idx] =
                        (self.last_emitted_activity[idx] + add).clamp(0.0, 1.0);
                }
            }
        }
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn run_ecology(cfg: BandConfig, obs_fn: impl Fn(u32) -> Option<BeatObservation>) -> (Vec<BeatPlan>, BandSummary) {
        let total_beats = cfg.bars * 4;
        let mut band = BandEcology::new(cfg).expect("valid config");
        let mut plans = Vec::with_capacity(total_beats as usize);
        for beat in 0..total_beats {
            let obs = obs_fn(beat);
            plans.push(band.step_beat(beat, obs.as_ref()));
        }
        let summary = band.summary();
        (plans, summary)
    }

    fn synthetic_live_observation(beat: u32) -> BeatObservation {
        let phase = (beat as f32) * 0.37;
        let burst = if beat % 11 == 3 || beat % 13 == 7 { 1.0 } else { 0.0 };
        let open_window = if beat % 9 == 4 || beat % 9 == 5 { 0.86 } else { 0.28 + 0.35 * (phase.sin() * 0.5 + 0.5) };
        let dom = (beat / 7) as usize % 5;
        let mut musician_rms = [0.05f32; 5];
        musician_rms[dom] = 0.32;
        musician_rms[(dom + 2) % 5] = 0.14;
        let has_chamber = beat >= 6 && (beat % 7 == 2 || beat % 11 == 5);
        let (chamber_peak_hz, chamber_peak_midi, chamber_peak_cents, chamber_prominence_db) =
            if has_chamber {
                let freqs = [(659.25f32, 76u8, 18i16), (587.33, 74, -22), (739.99, 78, 29)];
                let (hz, midi, cents) = freqs[(beat as usize / 7) % freqs.len()];
                (Some(hz), Some(midi), cents, 7.2)
            } else {
                (None, None, 0, 0.0)
            };

        BeatObservation {
            sub_rms: 0.10 + 0.18 * (phase * 0.7).cos().abs() + 0.08 * burst,
            low_mid_rms: 0.09 + 0.14 * (phase * 1.1).sin().abs() + 0.10 * burst,
            mid_rms: 0.11 + 0.15 * (phase * 0.9).cos().abs(),
            high_rms: 0.06 + 0.12 * (phase * 1.3).sin().abs() + 0.12 * burst,
            spectral_flux: 0.25 + 0.65 * burst + 0.30 * (phase * 0.8).sin().abs(),
            space_openness: open_window.clamp(0.05, 0.98),
            musician_rms,
            chamber_peak_hz,
            chamber_peak_midi,
            chamber_peak_cents,
            chamber_prominence_db,
        }
    }

    #[test]
    fn band_config_validation_and_tempos() {
        let def = BandConfig::default();
        assert!(def.validate().is_ok());

        let mut bad = def.clone();
        bad.bars = 12;
        assert!(bad.validate().is_err());
        bad.bars = 65;
        assert!(bad.validate().is_err());

        let mut bad_root = def.clone();
        bad_root.root_midi = 20;
        assert!(bad_root.validate().is_err());

        let mut bad_comp = def.clone();
        bad_comp.competition = f32::NAN;
        assert!(bad_comp.validate().is_err());

        for (style, expected) in [
            (EnsembleStyle::VelvetBand, 94.0),
            (EnsembleStyle::NeonBounce, 124.0),
            (EnsembleStyle::IronChoir, 84.0),
            (EnsembleStyle::GlassQuartet, 106.0),
        ] {
            let mut cfg = def.clone();
            cfg.style = style;
            let band = BandEcology::new(cfg).unwrap();
            assert!((band.tempo_bpm() - expected).abs() < 1e-3);
        }
    }

    #[test]
    fn band_multi_seed_emergent_form_diversity() {
        let seeds = [1001u64, 2002, 3003, 4004];
        let mut exact_shapes: HashSet<Vec<(u32, GrooveRegime)>> = HashSet::new();
        let mut regime_only_shapes: HashSet<Vec<GrooveRegime>> = HashSet::new();

        for seed in seeds {
            let cfg = BandConfig {
                seed,
                bars: 32,
                ..BandConfig::default()
            };
            let (plans, summary) = run_ecology(cfg, |_| None);

            assert_eq!(plans.len(), 128);
            assert!(
                summary.lead_handoffs >= 2,
                "seed {seed} had only {} lead_handoffs",
                summary.lead_handoffs
            );
            assert!(
                summary.motif_thefts >= 3,
                "seed {seed} had only {} motif_thefts",
                summary.motif_thefts
            );
            assert!(
                summary.off_grid_chord_changes >= 1,
                "seed {seed} had only {} off_grid_chord_changes",
                summary.off_grid_chord_changes
            );

            // Verify final 8 beats wind down cleanly in Stillness
            for plan in &plans[120..128] {
                assert_eq!(plan.trace.regime, GrooveRegime::Stillness);
            }

            // Verify every Vacuum lasts exact 2 beats and emits zero notes
            for win_idx in 0..summary.regime_sequence.len() {
                let (start_b, reg) = summary.regime_sequence[win_idx];
                let end_b = summary
                    .regime_sequence
                    .get(win_idx + 1)
                    .map(|&(b, _)| b)
                    .unwrap_or(128);
                if reg == GrooveRegime::Vacuum {
                    assert_eq!(
                        end_b - start_b,
                        2,
                        "seed {seed} Vacuum at beat {start_b} lasted {} beats",
                        end_b - start_b
                    );
                    for b in start_b..end_b {
                        assert!(
                            plans[b as usize].notes.is_empty(),
                            "seed {seed} Vacuum beat {b} emitted notes"
                        );
                    }
                }
            }

            // Check strict numerical finiteness and valid note bounds on every beat
            for plan in &plans {
                assert!(plan.trace.tension.is_finite());
                assert!(plan.trace.fatigue.is_finite());
                assert!(plan.trace.openness.is_finite());
                assert!(plan.trace.flux.is_finite());
                for n in &plan.notes {
                    assert!(n.tick_offset < PPQ);
                    assert!(n.duration >= 1);
                    assert!(n.midi < 128);
                    assert!((1..=127).contains(&n.velocity));
                }
                for a in &plan.automation {
                    assert!(a.tick_offset < PPQ);
                    assert!(a.value.is_finite() && (0.0..=1.0).contains(&a.value));
                }
            }

            let regime_only: Vec<GrooveRegime> =
                summary.regime_sequence.iter().map(|&(_, r)| r).collect();
            exact_shapes.insert(summary.regime_sequence);
            regime_only_shapes.insert(regime_only);
        }

        assert!(
            exact_shapes.len() >= 3,
            "expected >= 3 distinct regime_sequence shapes across 4 seeds, got {}",
            exact_shapes.len()
        );
        assert!(
            regime_only_shapes.len() >= 3,
            "expected >= 3 distinct non-template regime journeys across 4 seeds, got {}",
            regime_only_shapes.len()
        );
    }

    #[test]
    fn band_causal_audio_feedback_diverges_from_control() {
        let cfg_live = BandConfig {
            seed: 2002,
            bars: 32,
            listen_coupling: 0.92,
            ..BandConfig::default()
        };
        let cfg_ctrl_none = cfg_live.clone();
        let cfg_ctrl_zero = BandConfig {
            listen_coupling: 0.0,
            ..cfg_live.clone()
        };

        let (live_plans, live_sum) = run_ecology(cfg_live, |b| Some(synthetic_live_observation(b)));
        let (none_plans, none_sum) = run_ecology(cfg_ctrl_none, |_| None);
        let (zero_plans, zero_sum) =
            run_ecology(cfg_ctrl_zero, |b| Some(synthetic_live_observation(b)));

        // Strict control proof: listen_coupling == 0.0 ignores observations completely!
        assert_eq!(none_plans, zero_plans);
        assert_eq!(none_sum, zero_sum);
        assert_eq!(none_sum.chamber_adoptions, 0);

        // Live audio feedback causes measurable divergence across all major dimensions
        assert_ne!(
            live_sum.regime_sequence, none_sum.regime_sequence,
            "live audio observations must steer emergent regime timeline"
        );
        assert_ne!(
            live_sum.thefts, none_sum.thefts,
            "live audio observations must alter motif theft decisions"
        );
        assert!(
            live_sum.chamber_adoptions >= 1,
            "live audio with prominent chamber peaks must adopt chamber resonances"
        );

        let live_chords: Vec<(u32, String)> = live_plans
            .iter()
            .filter_map(|p| p.chord_change.as_ref().map(|c| (p.trace.beat, c.label.clone())))
            .collect();
        let ctrl_chords: Vec<(u32, String)> = none_plans
            .iter()
            .filter_map(|p| p.chord_change.as_ref().map(|c| (p.trace.beat, c.label.clone())))
            .collect();
        assert_ne!(
            live_chords, ctrl_chords,
            "live acoustic friction & chamber peaks must change chord timings/choices"
        );

        let live_notes: Vec<&BeatNoteEvent> =
            live_plans.iter().flat_map(|p| p.notes.iter()).collect();
        let ctrl_notes: Vec<&BeatNoteEvent> =
            none_plans.iter().flat_map(|p| p.notes.iter()).collect();
        assert_ne!(
            live_notes, ctrl_notes,
            "live audio observations must change emitted note sequences"
        );
    }

    #[test]
    fn band_competition_and_weirdness_dials() {
        // 1. Competition dial: 0.0 vs 0.90 strictly increases lead_handoffs + motif_thefts
        let (_, sum_coop) = run_ecology(
            BandConfig {
                seed: 3003,
                bars: 32,
                competition: 0.0,
                ..BandConfig::default()
            },
            |_| None,
        );
        let (_, sum_comp) = run_ecology(
            BandConfig {
                seed: 3003,
                bars: 32,
                competition: 0.90,
                ..BandConfig::default()
            },
            |_| None,
        );
        let coop_total = sum_coop.lead_handoffs + sum_coop.motif_thefts;
        let comp_total = sum_comp.lead_handoffs + sum_comp.motif_thefts;
        assert_eq!(coop_total, 0);
        assert!(
            comp_total > coop_total && sum_comp.lead_handoffs >= 2 && sum_comp.motif_thefts >= 3,
            "competition=0.90 ({comp_total}) must strictly exceed competition=0.0 ({coop_total})"
        );

        // 2. Weirdness dial: 0.20 (0 cents, tier-0 only) vs 0.85 (>20 cents, tier-2 chords)
        let (low_plans, _) = run_ecology(
            BandConfig {
                seed: 1001,
                bars: 32,
                weirdness: 0.20,
                ..BandConfig::default()
            },
            |b| Some(synthetic_live_observation(b)),
        );
        let (high_plans, _) = run_ecology(
            BandConfig {
                seed: 1001,
                bars: 32,
                weirdness: 0.85,
                ..BandConfig::default()
            },
            |b| Some(synthetic_live_observation(b)),
        );

        let tier0_names: HashSet<&str> = CHORDS
            .iter()
            .filter(|c| c.tier == 0)
            .map(|c| c.name)
            .collect();
        let tier2_names: HashSet<&str> = CHORDS
            .iter()
            .filter(|c| c.tier == 2)
            .map(|c| c.name)
            .collect();

        let low_max_cents = low_plans
            .iter()
            .flat_map(|p| p.notes.iter())
            .map(|n| n.cents.abs())
            .max()
            .unwrap_or(0);
        assert_eq!(
            low_max_cents, 0,
            "weirdness=0.20 must emit strictly 0 cents across all notes"
        );
        for p in &low_plans {
            if let Some(c) = &p.chord_change {
                assert!(
                    tier0_names.contains(c.label.as_str()),
                    "weirdness=0.20 emitted non-tier-0 chord {}",
                    c.label
                );
            }
        }

        let high_max_cents = high_plans
            .iter()
            .flat_map(|p| p.notes.iter())
            .map(|n| n.cents.abs())
            .max()
            .unwrap_or(0);
        assert!(
            high_max_cents > 20,
            "weirdness=0.85 must emit microtonal >20 cents, got max {high_max_cents}"
        );
        let high_tier2_count = high_plans
            .iter()
            .filter_map(|p| p.chord_change.as_ref())
            .filter(|c| tier2_names.contains(c.label.as_str()))
            .count();
        assert!(
            high_tier2_count >= 2,
            "weirdness=0.85 must adopt tier-2 avant chords, got {high_tier2_count}"
        );
    }

    #[test]
    fn band_determinism_bit_identical() {
        let cfg = BandConfig {
            seed: 4004,
            bars: 32,
            style: EnsembleStyle::GlassQuartet,
            weirdness: 0.62,
            competition: 0.84,
            ..BandConfig::default()
        };

        let (plans_a, sum_a) = run_ecology(cfg.clone(), |b| Some(synthetic_live_observation(b)));
        let (plans_b, sum_b) = run_ecology(cfg, |b| Some(synthetic_live_observation(b)));

        assert_eq!(plans_a.len(), plans_b.len());
        assert_eq!(sum_a, sum_b);
        for (a, b) in plans_a.iter().zip(plans_b.iter()) {
            assert_eq!(a, b);
            assert_eq!(a.trace.tension.to_bits(), b.trace.tension.to_bits());
            assert_eq!(a.trace.fatigue.to_bits(), b.trace.fatigue.to_bits());
            assert_eq!(a.trace.openness.to_bits(), b.trace.openness.to_bits());
            assert_eq!(a.trace.flux.to_bits(), b.trace.flux.to_bits());
            for (aa, ab) in a.automation.iter().zip(b.automation.iter()) {
                assert_eq!(aa.value.to_bits(), ab.value.to_bits());
            }
        }
    }

    #[test]
    fn band_all_styles_dwell_ghost_sparsity_and_track_invariants() {
        // Verify BandTrack index/name invariants for Score::validate() compatibility
        let mut names = HashSet::new();
        for (expected_idx, track) in BandTrack::ALL.into_iter().enumerate() {
            assert_eq!(track.index(), expected_idx);
            let name = track.name();
            assert!(!name.is_empty() && name.len() <= 40);
            assert!(name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
            assert!(names.insert(name));
        }

        for (si, style) in [
            EnsembleStyle::VelvetBand,
            EnsembleStyle::NeonBounce,
            EnsembleStyle::IronChoir,
            EnsembleStyle::GlassQuartet,
        ]
        .into_iter()
        .enumerate()
        {
            let cfg = BandConfig {
                seed: 5100 + si as u64 * 137,
                bars: 32,
                style,
                ..BandConfig::default()
            };
            let (plans, summary) = run_ecology(cfg, |b| Some(synthetic_live_observation(b)));
            assert_eq!(plans.len(), 128);
            assert!(summary.lead_handoffs >= 2);
            assert!(summary.motif_thefts >= 3);
            assert!(summary.off_grid_chord_changes >= 1);

            // Check regime dwell guarantees: full grooves >= 8 beats, Vacuum == 2 beats
            for win_idx in 0..summary.regime_sequence.len() {
                let (start_b, reg) = summary.regime_sequence[win_idx];
                let end_b = summary
                    .regime_sequence
                    .get(win_idx + 1)
                    .map(|&(b, _)| b)
                    .unwrap_or(128);
                let dur = end_b - start_b;
                if reg == GrooveRegime::Vacuum {
                    assert_eq!(dur, 2, "{style:?} Vacuum at {start_b} lasted {dur}");
                } else if reg.is_full_groove() {
                    assert!(
                        dur >= 8,
                        "{style:?} full groove {reg:?} at {start_b} lasted only {dur} beats"
                    );
                }
            }

            // Check Ghost sparsity (>= 10 beats between triggers) and finite bounds
            let mut last_ghost: Option<u32> = None;
            for plan in &plans {
                for g in &plan.ghost_triggers {
                    assert!(g.duration_beats.is_finite() && g.duration_beats > 0.0);
                    assert!(g.pan.is_finite() && (-1.0..=1.0).contains(&g.pan));
                    assert!(g.intensity.is_finite() && (0.0..=1.0).contains(&g.intensity));
                    if let Some(prev) = last_ghost {
                        assert!(
                            g.beat >= prev + 10,
                            "{style:?} Ghost triggers too dense: {prev} -> {}",
                            g.beat
                        );
                    }
                    last_ghost = Some(g.beat);
                }

                // Check zero same-track/same-tick/same-pitch collisions
                let mut seen_keys = HashSet::new();
                for n in &plan.notes {
                    assert!(
                        seen_keys.insert((n.track, n.tick_offset, n.midi)),
                        "{style:?} duplicate note collision on beat {}",
                        plan.trace.beat
                    );
                }
            }
        }
    }
}
