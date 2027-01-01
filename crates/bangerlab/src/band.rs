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

mod refrain;
use refrain::Refrain;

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum HarmonicFunc {
    Tonic,
    Predominant,
    Dominant,
}

#[derive(Clone, Copy)]
struct ChordColor {
    name: &'static str,
    root_off: i16,
    tones: [i16; 4],
    dark: bool,
    func: HarmonicFunc,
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
        func: HarmonicFunc::Tonic,
        tier: 0,
    },
    ChordColor {
        name: "VImaj9",
        root_off: -4,
        tones: [0, 3, 7, 10],
        dark: false,
        func: HarmonicFunc::Predominant,
        tier: 0,
    },
    ChordColor {
        name: "IIImaj9",
        root_off: 3,
        tones: [2, 7, 10, 14],
        dark: false,
        func: HarmonicFunc::Tonic,
        tier: 0,
    },
    ChordColor {
        name: "IVadd9",
        root_off: 5,
        tones: [0, 5, 9, 14],
        dark: false,
        func: HarmonicFunc::Predominant,
        tier: 0,
    },
    ChordColor {
        name: "VIIsus2",
        root_off: -2,
        tones: [0, 5, 10, 14],
        dark: false,
        func: HarmonicFunc::Dominant,
        tier: 0,
    },
    ChordColor {
        name: "iv9",
        root_off: 5,
        tones: [3, 7, 8, 12],
        dark: true,
        func: HarmonicFunc::Predominant,
        tier: 0,
    },
    // Tier 1: Chromatic & Lydian borrowing (6..11)
    ChordColor {
        name: "sIVm7b5",
        root_off: 6,
        tones: [0, 4, 6, 12],
        dark: true,
        func: HarmonicFunc::Predominant,
        tier: 1,
    },
    ChordColor {
        name: "bIIImaj9",
        root_off: 3,
        tones: [5, 7, 10, 14],
        dark: false,
        func: HarmonicFunc::Tonic,
        tier: 1,
    },
    ChordColor {
        name: "bVIadd#11",
        root_off: -4,
        tones: [2, 7, 8, 14],
        dark: true,
        func: HarmonicFunc::Predominant,
        tier: 1,
    },
    ChordColor {
        name: "v11",
        root_off: -5,
        tones: [2, 5, 10, 12],
        dark: true,
        func: HarmonicFunc::Dominant,
        tier: 1,
    },
    ChordColor {
        name: "II9#11",
        root_off: 2,
        tones: [4, 6, 8, 14],
        dark: false,
        func: HarmonicFunc::Dominant,
        tier: 1,
    },
    // Tier 2: Avant quartal / suspended / tritone-glass (11..16)
    ChordColor {
        name: "i-quartal",
        root_off: 0,
        tones: [5, 10, 15, 20],
        dark: false,
        func: HarmonicFunc::Tonic,
        tier: 2,
    },
    ChordColor {
        name: "sus4b9",
        root_off: 0,
        tones: [1, 5, 10, 15],
        dark: true,
        func: HarmonicFunc::Dominant,
        tier: 2,
    },
    ChordColor {
        name: "maj7#11",
        root_off: -4,
        tones: [2, 6, 11, 14],
        dark: false,
        func: HarmonicFunc::Predominant,
        tier: 2,
    },
    ChordColor {
        name: "tritone-glass",
        root_off: 6,
        tones: [0, 6, 11, 17],
        dark: true,
        func: HarmonicFunc::Dominant,
        tier: 2,
    },
    ChordColor {
        name: "bIImaj7#11",
        root_off: 1,
        tones: [0, 5, 7, 13],
        dark: true,
        func: HarmonicFunc::Dominant,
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

/// Builds a contour-driven, immediately singable 5–7 note hero hook (clear leap + stepwise answer +
/// memorable landing tone) tailored to the active scale and ensemble flavor.
fn build_singable_hook(scale: &[i16; 10], rng: &mut Rng, style: EnsembleStyle) -> Vec<i16> {
    let archetype = rng.index(4);
    let anchor = match style {
        EnsembleStyle::IronChoir => rng.index(2), // low brooding 0 or 1
        EnsembleStyle::NeonBounce => 1 + rng.index(2),
        _ => rng.index(2),
    };
    let deg = |i: usize| scale[i.min(scale.len() - 1)];

    match archetype {
        0 => {
            // 6-note Heroic Arch: anchor -> wide leap -> stepwise descent -> turn -> memorable landing
            let leap = 4 + rng.index(2); // 4 or 5 scale steps up
            let peak = (anchor + leap).min(9);
            let landing = if rng.unit() < 0.55 { anchor } else { 4 };
            vec![
                deg(anchor),
                deg(peak),
                deg(peak.saturating_sub(1)),
                deg(peak.saturating_sub(2)),
                deg((anchor + 2).min(9)),
                deg(landing),
            ]
        }
        1 => {
            // 5-note Spring Pickup & Cry: low -> step -> soaring peak -> sigh -> resonant mid landing
            let peak = (anchor + 5 + rng.index(2)).min(9);
            let landing = if rng.unit() < 0.50 { 4 } else { 3 };
            vec![
                deg(anchor),
                deg((anchor + 1).min(9)),
                deg(peak),
                deg(peak.saturating_sub(1)),
                deg(landing),
            ]
        }
        2 => {
            // 7-note Sweeping Call-Peak-Answer: rising arpeggio leap -> lyrical stepwise cascade home
            let base = rng.index(2);
            let top = (base + 6).min(9);
            vec![
                deg(base + 2),
                deg(base + 4),
                deg(top),
                deg(top.saturating_sub(1)),
                deg(base + 4),
                deg(base + 2),
                deg(base),
            ]
        }
        _ => {
            // 6-note High Cascade & Rising Resolve: high entry -> expressive drop -> lift -> anchor landing
            let top = 6 + rng.index(2);
            let landing = if rng.unit() < 0.55 { 4 } else { 2 };
            vec![
                deg(top),
                deg(top.saturating_sub(1)),
                deg(top.saturating_sub(3)),
                deg(top.saturating_sub(2)),
                deg(top.saturating_sub(4)),
                deg(landing),
            ]
        }
    }
}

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
struct TheftSpotlight {
    victim: MusicianId,
    thief: MusicianId,
    start_beat: u32,
    end_beat: u32,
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

/// One short, previously played line per melodic player. Ticks are absolute
/// pre-groove score positions, never a prediction from the phrase queue.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SignatureReturn {
    from: MusicianId,
    to: MusicianId,
    start_beat: u32,
    notes: Vec<(u32, BeatNoteEvent)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recalled_at: Option<u32>,
}

#[derive(Clone, Debug, Default)]
struct Signatures {
    refrain: Option<Refrain>,
    lines: [Vec<(u32, BeatNoteEvent)>; 3],
    returned: [bool; 3],
    event: Option<SignatureReturn>,
}

impl Signatures {
    fn observe(&mut self, beat: u32, notes: &[BeatNoteEvent]) {
        for n in notes {
            let i = match n.track {
                BandTrack::VoxLead => 0,
                BandTrack::GlassThread => 1,
                BandTrack::SparkPluck => 2,
                _ => continue,
            };
            let line = &mut self.lines[i];
            if line.len() == 4 {
                continue;
            }
            let tick = beat * PPQ + n.tick_offset;
            if line.last().is_some_and(|(t, _)| *t == tick) {
                continue;
            }
            line.push((tick, n.clone()));
            // Keep four distinct attacks spanning at most four beats, with
            // at least one audible pitch change and no overlong final gate.
            if line.len() == 4
                && (tick - line[0].0 > 4 * PPQ
                    || line.iter().all(|(_, x)| x.midi == n.midi)
                    || line
                        .iter()
                        .any(|(t, x)| t + x.duration > (line[0].0 / PPQ + 6) * PPQ))
            {
                line.remove(0);
            } else if let Some(refrain) = &mut self.refrain {
                if line.len() == 4 {
                    refrain.consider(line);
                    line.remove(0);
                }
            }
        }
    }

    fn quote(&mut self, beat: u32, from: MusicianId, to: MusicianId) -> Option<SignatureReturn> {
        if let Some(refrain) = &mut self.refrain {
            let event = refrain.quote(beat, to)?;
            self.event = Some(event.clone());
            return Some(event);
        }
        let i = from.index();
        let notes = self.lines.get(i)?;
        if self.returned[i] || notes.len() != 4 || beat < notes[3].0 / PPQ + 16 {
            return None;
        }
        self.returned[i] = true;
        let event = SignatureReturn {
            from,
            to,
            start_beat: beat,
            notes: notes.clone(),
            recalled_at: None,
        };
        self.event = Some(event.clone());
        Some(event)
    }
}

#[derive(Clone, Debug)]
pub struct BandEcology {
    signatures: Option<Signatures>,
    pub(crate) preserve_contour: bool,
    pub(crate) remembered: [Option<Vec<i16>>; 3],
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
    active_spotlight: Option<TheftSpotlight>,
    spotlight_just_ended: Option<TheftSpotlight>,

    // Harmony state (Glass)
    chord_idx: usize,
    chord_root_midi: u8,
    chord_voicing: [u8; 4],
    chord_age_beats: u32,
    chord_target_dwell: u32,
    chords_since_tonic: u32,
    last_off_grid_beat: Option<u32>,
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
    pub(crate) fn enable_signatures(&mut self, refrain: bool) {
        self.signatures = Some(Signatures {
            refrain: refrain.then(Refrain::default),
            ..Default::default()
        });
    }

    pub(crate) fn take_signature_return(&mut self) -> Option<SignatureReturn> {
        self.signatures.as_mut()?.event.take()
    }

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

        // Generate structured, contour-driven 5–7 note singable hero hook and seed motif rings
        let scale = if cfg.weirdness >= 0.68 {
            &AVANT_SCALE
        } else {
            &profile.scale
        };
        let core_motif = build_singable_hook(scale, &mut melody_rng, cfg.style);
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
            signatures: None,
            preserve_contour: false,
            remembered: Default::default(),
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
            active_spotlight: None,
            spotlight_just_ended: None,
            chord_idx: init_chord_idx,
            chord_root_midi: init_root,
            chord_voicing: init_voicing,
            chord_age_beats: 0,
            chord_target_dwell: 8,
            chords_since_tonic: 0,
            last_off_grid_beat: None,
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

    pub(crate) fn conduct(&mut self, density: f32, competition: f32) {
        self.cfg.density = density;
        self.cfg.competition = competition;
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

        // Expire any finished theft spotlight cleanly so its smooth restore automation emits on this beat
        self.spotlight_just_ended = None;
        if let Some(spot) = self.active_spotlight {
            if beat >= spot.end_beat || self.in_coda || self.regime == GrooveRegime::Vacuum {
                self.active_spotlight = None;
                if self.regime != GrooveRegime::Vacuum {
                    self.spotlight_just_ended = Some(spot);
                }
            }
        }

        // 4. Lead microphone competition & lyrical handoffs
        let (handoff, prev_lead) = self.step_lead_competition(beat, &sensors);

        // 5. Dynamic non-grid harmony (Glass)
        let chord_change = self.step_harmony(beat, &sensors, regime_changed, handoff);

        // 6. Cross-instrument motif theft & phrase-queue scheduling
        let theft = self.step_motif_theft(beat, &sensors, handoff, prev_lead);

        let turnaround_rem = if is_turnaround {
            self.pending_transition
                .map(|p| p.trigger_beat.saturating_sub(beat))
        } else {
            None
        };

        // 7. Realize musical events for this beat across all tracks
        let mut notes: Vec<BeatNoteEvent> = Vec::with_capacity(28);
        let mut automation: Vec<BeatAutoEvent> = Vec::with_capacity(28);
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

            // Expressive Vox & Spark automation + Theft spotlight dips/restores
            self.emit_melodic_automation(beat, &sensors, handoff, &mut automation);
            self.emit_spotlight_automation(beat, &sensors, &mut automation);

            // Floor bass & Sub impact (with ensemble-specific turnaround bass/sub phrasing)
            self.emit_floor(
                beat,
                beat_in_bar,
                &sensors,
                chord_change.is_some(),
                is_impact_arrival,
                turnaround_rem,
                &mut notes,
                &mut automation,
            );

            // Pulse groove + 4 ensemble-specific turnarounds + risers + crashes
            self.emit_pulse_and_fx(
                beat,
                beat_in_bar,
                &sensors,
                turnaround_rem,
                is_impact_arrival,
                is_step_down,
                launch_riser_beats,
                &mut notes,
            );

            // Sparse silky Ghost apparition triggers
            if let Some(gt) =
                self.maybe_emit_ghost(beat, &sensors, theft.as_ref(), handoff, is_step_down)
            {
                ghost_triggers.push(gt);
            }
        }

        // 8. Finalize beat plan: strict clamping, collision removal, monotonic sorting
        self.finalize_plan(beat_tick, &mut notes, &mut automation);
        if beat < self.total_beats / 2 {
            if let Some(signatures) = &mut self.signatures {
                signatures.observe(beat, &notes);
            }
        }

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

    /// Returns late-song macro-climax bloom in `0.0..=1.0` once progress reaches 60% of `total_beats`.
    fn climax_bloom(&self, beat: u32) -> f32 {
        if self.in_coda || self.regime == GrooveRegime::Vacuum || self.total_beats == 0 {
            return 0.0;
        }
        let prog = beat as f32 / self.total_beats as f32;
        if prog < 0.60 {
            return 0.0;
        }
        let ramp = ((prog - 0.60) / 0.18).clamp(0.0, 1.0);
        let regime_scale = if self.regime.is_full_groove() {
            1.0
        } else {
            0.55
        };
        (ramp * regime_scale).clamp(0.0, 1.0)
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
        let stagnation_push = if sensors.flux < 0.20 { 0.020 } else { 0.0 };
        self.novelty_debt = (self.novelty_debt + 0.036 + stagnation_push).clamp(0.0, 1.6);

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
        // Spacious pocket dwell bounds targeting ~5–8 deeply-pocketed emergent regimes per 32 bars
        let min_dwell: u32 = match self.regime {
            GrooveRegime::Stillness | GrooveRegime::MicroPulse => {
                (14 + self.dwell_offset.clamp(-2, 2)) as u32 // 12..=16 beats
            }
            GrooveRegime::HalftimeCavern
            | GrooveRegime::SyncopatedBounce
            | GrooveRegime::PolyrhythmicDrive => {
                (18 + self.dwell_offset.clamp(-2, 2)) as u32 // 16..=20 beats
            }
            GrooveRegime::Vacuum => 2,
        };
        let max_dwell: u32 = match self.regime {
            GrooveRegime::Stillness | GrooveRegime::MicroPulse => {
                (22 + self.dwell_offset.clamp(-2, 4)) as u32 // 20..=26 beats
            }
            GrooveRegime::HalftimeCavern
            | GrooveRegime::SyncopatedBounce
            | GrooveRegime::PolyrhythmicDrive => {
                (28 + self.dwell_offset.clamp(-2, 4)) as u32 // 26..=32 beats
            }
            GrooveRegime::Vacuum => 2,
        };

        // Pre-coda lock-in guard: leave >= 16 full beats before coda so late climax rides smoothly home!
        // Exception: when already in Stillness at moderate/high density, allow a crisp non-vacuum wake-up
        // down to 10 beats before coda so tracks never stall in a 30+ beat beatless tail!
        let min_guard: u32 = if self.regime == GrooveRegime::Stillness && self.cfg.density >= 0.45 {
            10
        } else {
            16
        };
        if beat + min_guard >= coda_start || self.regime_age_beats < min_dwell {
            return (false, false, false, false, None);
        }

        let audio_push = if self.regime.is_full_groove() {
            (sensors.low_mid_rms * 1.2 + sensors.mid_rms * 0.9).min(0.45)
        } else {
            (sensors.flux * 0.35 + (1.0 - sensors.openness) * 0.25).min(0.45)
        };
        let pressure = self.novelty_debt * 0.44
            + self.fatigue * if self.regime.is_full_groove() { 0.56 } else { 0.12 }
            + self.tension * if self.regime.is_full_groove() { 0.18 } else { 0.48 }
            + audio_push;
        let threshold = 0.88 + 0.18 * self.ecology_rng.unit();

        if pressure >= threshold || self.regime_age_beats >= max_dwell {
            let next_regime = self.choose_next_regime(beat, coda_start, sensors);
            let profile = style_profile(self.cfg.style);

            // Decide if a dramatic 2-beat Vacuum drop precedes this impact arrival, with vacuum-drought
            // boost after beat 48 when vacuum_drops == 0 so flagship takes earn a silence-drop climax!
            let vacuum_cooled = self
                .last_vacuum_beat
                .is_none_or(|lv| beat.saturating_sub(lv) >= 36);
            let drought_boost = if beat >= 48
                && self.vacuum_drops == 0
                && self.cfg.competition >= 0.35
                && self.tension >= 0.34
            {
                0.58
            } else {
                0.0
            };
            let allow_vacuum = next_regime.is_full_groove()
                && vacuum_cooled
                && beat + 22 <= coda_start
                && (self.tension >= 0.40 || self.fatigue >= 0.46 || drought_boost > 0.0);
            let vac_prob = (profile.vacuum_appetite
                * (0.44 + 0.48 * self.tension)
                * (0.65 + 0.35 * self.cfg.competition)
                + drought_boost)
                .clamp(0.0, 0.94);
            let via_vacuum = allow_vacuum && self.ecology_rng.unit() < vac_prob;

            // Align arrival cleanly on a bar boundary 4..=6 beats ahead so turnaround + vacuum land on beat 1!
            let min_room: u32 = if self.regime == GrooveRegime::Stillness && self.cfg.density >= 0.45 {
                10
            } else {
                16
            };
            let impact_beat = if next_regime.is_full_groove() {
                let earliest = beat + if via_vacuum { 6 } else { 4 };
                let rem_to_bar = (4 - (earliest % 4)) % 4;
                let aligned = earliest + rem_to_bar;
                if aligned + min_room <= coda_start {
                    aligned
                } else {
                    earliest
                }
            } else {
                let earliest = beat + 2;
                let rem_to_bar = (4 - (earliest % 4)) % 4;
                earliest + rem_to_bar
            };

            // Guarantee >= 16 beats of breathing room before coda wind-down (zero jarring beat-112 sprints!)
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

    fn choose_next_regime(
        &mut self,
        beat: u32,
        coda_start: u32,
        sensors: &EffectiveSensors,
    ) -> GrooveRegime {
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
                    // Avoid merging a late Stillness pocket into an overly long beatless pre-coda tail
                    let late_tail_pen = if beat + 36 >= coda_start && d >= 0.35 {
                        -0.82
                    } else {
                        0.0
                    };
                    self.fatigue * 0.92 + (1.0 - d) * 0.34 - self.tension * 0.22
                        + sensors.low_mid_rms * 0.85
                        + late_tail_pen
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

        // Check dramatic mid-bar off-grid chord shift (~5–10 purposeful chamber/handoff/friction pivots per 32 bars)
        let off_grid_cooled = self
            .last_off_grid_beat
            .is_none_or(|b| beat.saturating_sub(b) >= 10);
        if matches!(beat_in_bar, 1 | 2) && self.chord_age_beats >= 6 && off_grid_cooled {
            let comp = self.cfg.competition;
            let w = self.cfg.weirdness;
            let friction_thresh = 0.78 - 0.16 * comp - 0.10 * w;

            if sensors.chamber_peak_midi.is_some()
                && sensors.chamber_prominence_db >= 5.5
                && self.cfg.listen_coupling > 0.2
                && self.harmony_rng.unit() < 0.56
            {
                should_change = true;
                off_grid = true;
                reason = "chamber_resonance_pivot".to_string();
            } else if handoff && comp >= 0.35 && self.harmony_rng.unit() < 0.58 {
                should_change = true;
                off_grid = true;
                reason = "handoff_reharmonization".to_string();
            } else if friction >= friction_thresh
                && self.harmony_rng.unit() < (0.18 + 0.18 * comp + 0.14 * w)
            {
                should_change = true;
                off_grid = true;
                reason = "acoustic_friction_pivot".to_string();
            } else if self.chord_age_beats >= 8
                && (comp + w) * 0.5 >= 0.38
                && self.harmony_rng.unit() < 0.28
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

        let (next_idx, adopted_chamber) = self.choose_next_chord(beat, sensors);
        let chord = CHORDS[next_idx];
        self.chord_idx = next_idx;
        self.chord_root_midi = pitch_off(self.cfg.root_midi, chord.root_off);
        self.chords_since_tonic = if chord.func == HarmonicFunc::Tonic {
            0
        } else {
            self.chords_since_tonic.saturating_add(1)
        };

        // Acoustic congestion relief & late-act climax bloom: open upper voicing when dense or soaring
        let bloom = self.climax_bloom(beat);
        let open_voicing = (sensors.low_mid_rms > 0.16 && self.cfg.listen_coupling > 0.0)
            || self.regime == GrooveRegime::PolyrhythmicDrive
            || bloom >= 0.50;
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
            if self.harmony_rng.unit() < 0.25 {
                4
            } else {
                8
            }
        } else {
            8
        };

        if off_grid {
            self.off_grid_chord_changes += 1;
            self.last_off_grid_beat = Some(beat);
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

    fn choose_next_chord(&mut self, beat: u32, sensors: &EffectiveSensors) -> (usize, bool) {
        let w = self.cfg.weirdness;
        let profile = style_profile(self.cfg.style);
        let bloom = self.climax_bloom(beat);
        let max_tier: u8 = if w < 0.35 {
            0
        } else if w < 0.68 {
            1
        } else {
            2
        };

        let chamber_pc = sensors.chamber_peak_midi.map(|m| m % 12);
        let last_chord = CHORDS[self.chord_idx];
        // During late-act climax bloom, soften darkness so even IronChoir lifts into luminous colors!
        let eff_darkness = (profile.darkness * (1.0 - 0.58 * bloom)).clamp(0.10, 0.90);

        let mut best_score = f32::NEG_INFINITY;
        let mut best_idx = 0usize;
        let mut best_used_chamber = false;

        for (idx, chord) in CHORDS.iter().enumerate() {
            if idx == self.chord_idx || chord.tier > max_tier {
                continue;
            }
            let jitter = 0.54 * self.harmony_rng.unit();
            let style_bias = if chord.dark {
                eff_darkness * 0.68
            } else {
                (1.0 - eff_darkness) * (0.52 + 0.36 * bloom)
            };

            // Functional harmonic gravity: Tonic -> Predominant -> Dominant -> Tonic resolution
            let func_pull = match (last_chord.func, chord.func) {
                (HarmonicFunc::Tonic, HarmonicFunc::Predominant) => 0.88,
                (HarmonicFunc::Tonic, HarmonicFunc::Dominant) => 0.32,
                (HarmonicFunc::Tonic, HarmonicFunc::Tonic) => {
                    // Allow luminous relative-major lift (i9 -> IIImaj9/bIIImaj9) during climax bloom
                    if bloom >= 0.45 && !chord.dark && chord.root_off == 3 {
                        0.68
                    } else {
                        -0.28
                    }
                }
                (HarmonicFunc::Predominant, HarmonicFunc::Dominant) => 0.94,
                (HarmonicFunc::Predominant, HarmonicFunc::Tonic) => 0.38,
                (HarmonicFunc::Predominant, HarmonicFunc::Predominant) => -0.30,
                (HarmonicFunc::Dominant, HarmonicFunc::Tonic) => 1.16,
                (HarmonicFunc::Dominant, HarmonicFunc::Predominant) => {
                    // Expressive deceptive cadence to bVI / VImaj9 / maj7#11
                    if chord.root_off == -4 { 0.38 } else { -0.18 }
                }
                (HarmonicFunc::Dominant, HarmonicFunc::Dominant) => -0.58,
            };

            // Homecoming cadence gravity when away from Tonic for 3+ chords
            let homecoming = if self.chords_since_tonic >= 3 && chord.func == HarmonicFunc::Tonic {
                let extra = (self.chords_since_tonic - 2).min(3) as f32;
                0.42 * extra + if chord.root_off == 0 { 0.24 } else { 0.0 }
            } else {
                0.0
            };

            // Climax modal bloom lift: favor radiant major-9th / Lydian colors in the second half!
            let climax_color = if bloom >= 0.45 && !chord.dark && matches!(chord.root_off, 3 | 5 | -4 | 2) {
                0.42 * bloom
            } else {
                0.0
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

            let tension_fit = if self.tension > 0.62 && chord.dark && bloom < 0.50 {
                0.32
            } else if (self.tension < 0.40 || bloom >= 0.50) && !chord.dark {
                0.30
            } else {
                0.0
            };

            let mut chamber_bonus = 0.0f32;
            if let Some(target_pc) = chamber_pc {
                let c_root_pc =
                    (i32::from(self.cfg.root_midi) + i32::from(chord.root_off)).rem_euclid(12);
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
                + func_pull
                + homecoming
                + climax_color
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
            || self.active_spotlight.is_some()
            || beat < 4
            || beat + 6 >= self.total_beats
            || self.in_coda
        {
            return None;
        }

        // Bold, spotlighted heists: 10–14 beat cooldown (~6–10 unforgettable thefts per 32 bars)
        let min_cooldown: u32 = if comp >= 0.85 {
            10
        } else if comp >= 0.65 {
            12
        } else {
            13
        };
        let cooldown_ok = self
            .last_theft_beat
            .is_none_or(|lt| beat.saturating_sub(lt) >= min_cooldown);
        if !cooldown_ok {
            return None;
        }

        // Determine thief and source musician
        let rival_holding = self.holding_until_beat[self.lead_owner.index()] > beat;
        let chamber_ready =
            sensors.chamber_peak_hz.is_some() && sensors.chamber_prominence_db >= 3.5;

        let (triggered, from, to) = if handoff && self.theft_rng.unit() < (0.76 + 0.20 * comp) {
            // Baton-pass theft: new lead steals and transforms outgoing lead's phrase!
            (true, prev_lead, self.lead_owner)
        } else if chamber_ready && self.theft_rng.unit() < (0.58 + 0.30 * comp) {
            let thief = if self.lead_owner == MusicianId::Spark {
                MusicianId::Vox
            } else {
                MusicianId::Spark
            };
            (true, self.lead_owner, thief)
        } else if sensors.openness >= 0.36 || rival_holding {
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
            let prob = 0.24
                + 0.28 * comp
                + 0.20 * sensors.openness
                + if rival_holding { 0.16 } else { 0.0 };
            (self.theft_rng.unit() < prob, self.lead_owner, thief)
        } else {
            (false, self.lead_owner, MusicianId::Spark)
        };

        if !triggered || from == to {
            return None;
        }

        // A saved civilization motif has first refusal. Use only a real
        // handoff opportunity and leave pending silence and the coda alone.
        if beat >= self.total_beats / 2
            && beat + 14 <= self.total_beats
            && self
                .remembered
                .get(from.index())
                .is_some_and(Option::is_none)
            && self
                .pending_transition
                .is_none_or(|p| !p.via_vacuum || p.trigger_beat >= beat + 6)
        {
            if let Some(quote) = self
                .signatures
                .as_mut()
                .and_then(|s| s.quote(beat, from, to))
            {
                return Some(self.enqueue_signature(quote));
            }
        }

        // Extract 4..=6 contour-rich intervals from `from`'s motif memory ring (or hero hook when flat)
        let ring = &self.motif_rings[from.index().min(2)];
        let count = ring.len().clamp(4, 6);
        let mut raw_intervals: Vec<i16> = if ring.len() >= 4 {
            ring.iter().rev().take(count).copied().collect()
        } else {
            self.core_motif.iter().take(6).copied().collect()
        };
        raw_intervals.reverse();
        let min_iv = raw_intervals.iter().copied().min().unwrap_or(0);
        let max_iv = raw_intervals.iter().copied().max().unwrap_or(0);
        if max_iv - min_iv < 3 || self.theft_rng.unit() < 0.32 {
            // Anchor theft directly to the iconic singable hero hook so the ear instantly recognizes it!
            raw_intervals = self.core_motif.iter().take(6).copied().collect();
        }

        // A saved contour can be borrowed once per source when a motif theft triggers.
        let saved = self.remembered.get_mut(from.index()).and_then(Option::take);
        let recalled = saved.is_some();
        if let Some(saved) = saved {
            raw_intervals = saved;
        }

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
            MotifTransform::Invert => clamp_intervals(
                raw_intervals.iter().map(|&iv| 2 * anchor - iv).collect(),
                -7,
                22,
                self.preserve_contour,
            ),
            MotifTransform::Diminish => raw_intervals.clone(),
            MotifTransform::Augment => raw_intervals.clone(),
            MotifTransform::OctaveLift => clamp_intervals(
                raw_intervals.iter().map(|&iv| iv + 12).collect(),
                0,
                28,
                self.preserve_contour,
            ),
            MotifTransform::ChamberBend => {
                if let Some(cm) = sensors.chamber_peak_midi {
                    let target_iv = i16::from(cm) - (i16::from(self.cfg.root_midi) + 12);
                    let shift = target_iv - anchor;
                    // Shift the phrase as a unit whenever it fits. Register folding
                    // is still applied separately by enqueue_theft_phrase.
                    clamp_intervals(
                        raw_intervals.iter().map(|&iv| iv + shift).collect(),
                        -5,
                        24,
                        self.preserve_contour,
                    )
                } else {
                    raw_intervals.clone()
                }
            }
        };

        let bloom = self.climax_bloom(beat);
        let bloom_hi_lift: i32 = if bloom >= 0.45 { 12 } else { 0 };
        let iron_lo_lift: i32 = if self.cfg.style == EnsembleStyle::IronChoir && bloom >= 0.40 {
            if bloom >= 0.70 { 12 } else { 7 }
        } else {
            0
        };
        let (lo_reg, hi_reg) = match to {
            MusicianId::Vox => (
                i32::from(self.cfg.root_midi) + 10 + iron_lo_lift,
                (i32::from(self.cfg.root_midi) + 32 + bloom_hi_lift).min(96),
            ),
            MusicianId::Spark => (
                i32::from(self.cfg.root_midi) + 14,
                (i32::from(self.cfg.root_midi) + 36 + bloom_hi_lift).min(98),
            ),
            _ => (
                i32::from(self.cfg.root_midi) + 12 + iron_lo_lift,
                (i32::from(self.cfg.root_midi) + 34 + bloom_hi_lift).min(96),
            ),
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

        // Spotlight staging: immediately clear victim's queued notes for 4 beats so thief speaks into clean air!
        let clear_until = beat + 3;
        self.phrase_queue.retain(|q| {
            !(q.track.musician() == Some(from) && q.beat >= beat && q.beat <= clear_until)
        });
        let vic_idx = from.index().min(2);
        self.next_phrase_beat[vic_idx] = self.next_phrase_beat[vic_idx].max(beat + 4);

        // Queue spotlighted multi-beat transformed phrase and activate 4..=6 beat stereo ducking window
        let queue_start = self.phrase_queue.len();
        let spotlight_beats = self.enqueue_theft_phrase(
            beat,
            to,
            transform,
            &transformed,
            target_midi,
            target_cents,
            lo_reg,
            hi_reg,
        );
        if recalled {
            if let Some(refrain) = self.signatures.as_mut().and_then(|s| s.refrain.as_mut()) {
                refrain.mark_loan(beat, &self.phrase_queue[queue_start..]);
            }
        }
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
        Some(self.begin_spotlight(theft, spotlight_beats))
    }

    fn enqueue_signature(&mut self, quote: SignatureReturn) -> MotifTheft {
        let SignatureReturn {
            from,
            to,
            start_beat: beat,
            notes,
            ..
        } = quote;
        let track = match to {
            MusicianId::Vox => BandTrack::VoxLead,
            MusicianId::Glass => BandTrack::GlassThread,
            _ => BandTrack::SparkPluck,
        };
        let first = notes[0].0 / PPQ;
        let span = notes
            .iter()
            .map(|(tick, n)| (tick + n.duration).div_ceil(PPQ) - first)
            .max()
            .unwrap_or(4)
            .max(4);
        let end = beat + span;
        // In refrain mode the whole front line leaves space for the solo.
        let solo = self.signatures.as_ref().is_some_and(|s| s.refrain.is_some());
        self.phrase_queue.retain(|q| {
            q.beat >= end || !matches!(q.track.musician(), Some(m) if solo || m == from || m == to)
        });
        if solo {
            for next in &mut self.next_phrase_beat {
                *next = (*next).max(end);
            }
        }
        for (i, (tick, n)) in notes.iter().enumerate() {
            let offset = tick - first * PPQ;
            self.phrase_queue.push(QueuedPhraseNote {
                beat: beat + offset / PPQ,
                tick_offset: offset % PPQ,
                duration: n.duration,
                track,
                midi: n.midi,
                cents: n.cents,
                velocity: n.velocity.saturating_add(10).min(120),
                glide_cents: n.glide_cents,
                glide_ms: n.glide_ms,
                record_musician: Some(to),
                with_touch_or_orbit: i == 0 || i == 3,
            });
        }
        for m in [from, to] {
            self.next_phrase_beat[m.index()] = self.next_phrase_beat[m.index()].max(end);
        }
        self.holding_until_beat[to.index()] = self.holding_until_beat[to.index()].max(end);
        let theft = MotifTheft {
            beat,
            from,
            to,
            transform: MotifTransform::Echo,
            intervals: notes
                .iter()
                .map(|(_, n)| i16::from(n.midi) - i16::from(self.cfg.root_midi) - 12)
                .collect(),
            target_midi: notes[0].1.midi,
            target_cents: notes[0].1.cents,
            chamber_hz: None,
        };
        self.begin_spotlight(theft, span)
    }

    fn begin_spotlight(&mut self, theft: MotifTheft, spotlight_beats: u32) -> MotifTheft {
        let MotifTheft { from, to, beat, .. } = theft;
        self.active_spotlight = Some(TheftSpotlight {
            victim: from,
            thief: to,
            start_beat: beat,
            end_beat: (beat + spotlight_beats).min(self.total_beats.saturating_sub(2)),
        });

        self.last_theft_beat = Some(beat);
        self.motif_thefts += 1;
        self.thefts.push(theft.clone());
        theft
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
    ) -> u32 {
        let track = match to {
            MusicianId::Vox => BandTrack::VoxLead,
            MusicianId::Glass => BandTrack::GlassThread,
            _ => BandTrack::SparkPluck,
        };
        let profile = style_profile(self.cfg.style);
        let allow_glide = to == MusicianId::Vox
            && profile.vox_allows_glide
            && self.regime != GrooveRegime::Stillness
            && start_beat < self.total_beats.saturating_sub(10);

        // Rhythmic spacing in ticks per transform (crisp, memorable phrasing across 4..=6 beats)
        let step_ticks: u32 = match transform {
            MotifTransform::Diminish => PPQ / 2 + PPQ / 4, // brisk dotted-eighth sparkle (720t)
            MotifTransform::Augment => PPQ + PPQ / 4,      // lyrical stretched 1.25-beat contour
            MotifTransform::Echo => PPQ * 3 / 4,           // clear conversational echo
            MotifTransform::OctaveLift => PPQ * 3 / 4,     // bright cascading lift
            MotifTransform::Invert => PPQ * 3 / 4,
            MotifTransform::ChamberBend => PPQ,
        };
        let initial_offset: u32 = match transform {
            MotifTransform::Echo => PPQ / 4,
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
                fold_register(
                    i32::from(anchor_midi) + i32::from(iv - first_iv),
                    lo_reg,
                    hi_reg,
                )
            };

            let dur = match transform {
                MotifTransform::Augment => (step_ticks * 9 / 10).max(PPQ),
                MotifTransform::Diminish => (step_ticks * 7 / 10).max(PPQ / 3),
                _ => (step_ticks * 8 / 10).max(PPQ / 2),
            };
            // Boost thief foreground velocity (+10..+14 over normal accompaniment) for stereo relief!
            let vel_base: f32 = match to {
                MusicianId::Spark => 104.0,
                MusicianId::Vox => 106.0,
                _ => 98.0,
            };
            let vel = (vel_base - (idx as f32) * 2.5
                + if idx == 0 || idx + 1 == intervals.len() {
                    6.0
                } else {
                    0.0
                })
            .clamp(76.0, 118.0) as u8;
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

        let span_beats = cursor_ticks.div_ceil(PPQ).clamp(4, 6);
        let end_beat = start_beat + span_beats;
        let idx = to.index().min(2);
        self.holding_until_beat[idx] = self.holding_until_beat[idx].max(end_beat);
        self.next_phrase_beat[idx] = self.next_phrase_beat[idx].max(end_beat + 2);
        span_beats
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
        // Do not let a spotlight-ducked victim interrupt the thief's solo window
        if let Some(spot) = self.active_spotlight {
            if spot.victim == lead && beat < spot.end_beat {
                return;
            }
        }

        // Evolving A (hero hook statement) - A' - B (breathing space) - C (climax lift) contours!
        let form = self.phrase_counter % 4;
        self.phrase_counter = self.phrase_counter.wrapping_add(1);

        let track = match lead {
            MusicianId::Vox => BandTrack::VoxLead,
            MusicianId::Glass => BandTrack::GlassThread,
            _ => BandTrack::SparkPluck,
        };
        let profile = style_profile(self.cfg.style);
        let allow_glide = lead == MusicianId::Vox
            && profile.vox_allows_glide
            && self.regime != GrooveRegime::Stillness
            && beat < self.total_beats.saturating_sub(10);
        let w = self.cfg.weirdness;
        let bloom = self.climax_bloom(beat);

        // (offset_ticks, motif_idx, duration_beats, extra_semitones, vel_scale)
        let steps: &[(u32, usize, f32, i16, f32)] = match (self.regime.is_full_groove(), form) {
            (false, 0) => &[
                // A (spacious): unmistakable lyrical statement of the core singable hook
                (0, 0, 1.35, 0, 0.92),
                (PPQ + PPQ / 2, 1, 1.25, 0, 0.96),
                (3 * PPQ, 2, 1.30, 0, 0.88),
                (4 * PPQ + PPQ / 2, 3, 2.00, 0, 0.94),
            ],
            (false, 1) => &[
                // A' (spacious): answering tail of the hook with gentle lift
                (PPQ / 2, 1, 1.20, 0, 0.86),
                (2 * PPQ, 2, 1.25, 0, 0.92),
                (3 * PPQ + PPQ / 2, 4, 1.45, 0, 0.96),
                (5 * PPQ, 5, 2.00, 0, 0.90),
            ],
            (false, 2) => &[
                // B (spacious): open high call leaving room for a rival steal
                (PPQ, 1, 1.55, 0, 0.92),
                (3 * PPQ, 0, 2.10, 12, 0.94),
            ],
            (false, _) => &[
                // C (spacious): sweeping return to hook peak & landing
                (PPQ / 2, 0, 1.25, 0, 0.86),
                (2 * PPQ + PPQ / 2, 1, 1.45, 12, 0.96),
                (4 * PPQ + PPQ / 2, 5, 1.90, 0, 0.90),
            ],
            (true, 0) => &[
                // A (groove): complete iconic 5-note hero hook statement (immediately memorable!)
                (0, 0, 0.85, 0, 0.96),
                (PPQ * 3 / 4, 1, 1.05, 0, 1.04),
                (2 * PPQ, 2, 0.85, 0, 0.90),
                (3 * PPQ, 3, 0.95, 0, 0.94),
                (4 * PPQ + PPQ / 4, 4, 1.65, 0, 0.98),
            ],
            (true, 1) => &[
                // A' (groove): syncopated hook variation with climactic tail
                (PPQ / 2, 0, 0.85, 0, 0.92),
                (PPQ + PPQ / 2, 1, 0.95, 0, 1.00),
                (2 * PPQ + 3 * PPQ / 4, 2, 1.10, 0, 1.04),
                (4 * PPQ + PPQ / 4, 5, 1.65, 0, 0.94),
            ],
            (true, 2) => &[
                // B (groove): wide contrasting call leaving clean pocket for rival theft!
                (PPQ, 3, 1.25, 0, 0.96),
                (2 * PPQ + PPQ / 2, 2, 1.00, 0, 0.88),
                (4 * PPQ, 0, 1.55, 0, 0.94),
            ],
            (true, _) => &[
                // C (groove): expressive rising climax cadence
                (0, 0, 0.80, 0, 0.92),
                (PPQ, 1, 0.90, 0, 0.98),
                (2 * PPQ, 2, 1.10, 12, 1.06),
                (3 * PPQ + PPQ / 2, 5, 1.95, 12, 1.00),
            ],
        };

        // Late-act climax bloom: widen lead register (+12 st peak soar) & open IronChoir's dark register!
        let bloom_hi_lift: i32 = if bloom >= 0.45 { 12 } else { 0 };
        let iron_lo_lift: i32 = if self.cfg.style == EnsembleStyle::IronChoir && bloom >= 0.40 {
            if bloom >= 0.70 { 12 } else { 7 }
        } else {
            0
        };
        let (lo_reg, hi_reg) = match lead {
            MusicianId::Vox => (
                i32::from(self.cfg.root_midi) + 10 + iron_lo_lift,
                (i32::from(self.cfg.root_midi) + 33 + bloom_hi_lift).min(96),
            ),
            MusicianId::Spark => (
                i32::from(self.cfg.root_midi) + 14,
                (i32::from(self.cfg.root_midi) + 36 + bloom_hi_lift).min(98),
            ),
            _ => (
                i32::from(self.cfg.root_midi) + 12 + iron_lo_lift,
                (i32::from(self.cfg.root_midi) + 34 + bloom_hi_lift).min(96),
            ),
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
            // Keep form 0 (Statement A) faithful to the iconic hook; gently color B/C answers with chord tones
            let chord_color = if form >= 2 && ni == 0 && self.melody_rng.unit() < 0.40 {
                chord_tones[self.melody_rng.index(4)]
            } else {
                base_iv
            };
            let weird_leap: i16 = if w >= 0.70 && form != 0 && ni + 1 == steps.len() {
                if form % 2 == 0 { 6 } else { -5 }
            } else {
                0
            };
            // Luminous +12 st peak lift during late-song climax bloom on peak/answering notes
            let climax_lift: i16 = if bloom >= 0.50
                && self.regime.is_full_groove()
                && extra_st == 0
                && (ni == 1 || (form == 1 && ni + 1 == steps.len()))
            {
                12
            } else {
                0
            };

            let midi = if ni + 1 == steps.len()
                && form != 0
                && sensors.chamber_peak_midi.is_some()
                && self.cfg.listen_coupling > 0.35
                && self.melody_rng.unit() < 0.42
            {
                self.chamber_adoptions += 1;
                fold_register(i32::from(sensors.chamber_peak_midi.unwrap()), lo_reg, hi_reg)
            } else {
                fold_register(
                    i32::from(self.cfg.root_midi)
                        + 12
                        + i32::from(chord_color + extra_st + weird_leap + climax_lift),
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

            let vel = ((94.0 + 6.0 * bloom) * vel_scale * (0.88 + 0.16 * self.tension))
                .clamp(62.0, 114.0) as u8;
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
        let bloom = self.climax_bloom(beat);
        let spotlight_active = self.active_spotlight.is_some();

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
                92.0 + 4.0 * bloom
            } else if self.regime.is_full_groove() {
                86.0 + 5.0 * bloom
            } else {
                78.0 + 3.0 * bloom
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
                // Open IronChoir's upper chord voicing by +12 st during late-act climax bloom
                let wall_midi = if self.cfg.style == EnsembleStyle::IronChoir
                    && bloom >= 0.55
                    && vi == 3
                    && midi < 78
                {
                    clamp_midi(i32::from(midi) + 12)
                } else {
                    midi
                };
                notes.push(BeatNoteEvent {
                    track: BandTrack::GlassWall,
                    tick_offset: spread,
                    duration: wall_dur.saturating_sub(spread).max(PPQ),
                    midi: wall_midi,
                    cents: glass_cents,
                    velocity: (base_vel - (vi as f32) * 3.0).clamp(54.0, 100.0) as u8,
                    glide_cents: 0,
                    glide_ms: 0,
                });
            }

            for (pi, &midi) in [self.chord_voicing[1], self.chord_voicing[3]]
                .iter()
                .enumerate()
            {
                let mut lift = if self.regime.is_full_groove() || self.voicing_opened {
                    12
                } else {
                    0
                };
                // Late-act macro-climax bloom: luminous +12 st upper pad halo on peaks!
                if bloom >= 0.48 && pi == 1 && i32::from(midi) + lift <= 79 {
                    lift += 12;
                }
                let pad_midi = clamp_midi((i32::from(midi) + lift).min(91));
                notes.push(BeatNoteEvent {
                    track: BandTrack::GlassPad,
                    tick_offset: (pi as u32) * 44,
                    duration: wall_dur.saturating_sub((pi as u32) * 44).max(PPQ),
                    midi: pad_midi,
                    cents: 0,
                    velocity: if self.in_coda {
                        60
                    } else {
                        ((76.0 + 6.0 * bloom) - (pi as f32) * 4.0).clamp(52.0, 88.0) as u8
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
        // (muted when Glass is the ducked victim of a theft spotlight!)
        let glass_ducked = self
            .active_spotlight
            .is_some_and(|s| s.victim == MusicianId::Glass);
        if !self.in_coda
            && !glass_ducked
            && self.lead_owner != MusicianId::Glass
            && (sensors.openness > 0.50 || bloom >= 0.60)
            && beat % 2 == 1
            && self.melody_rng.unit() < (0.28 + 0.34 * self.cfg.density + 0.14 * bloom)
        {
            let tone = self.chord_voicing[1 + self.melody_rng.index(3)];
            let oct = if bloom >= 0.55 && tone < 76 { 24 } else { 12 };
            let thread_midi = clamp_midi((i32::from(tone) + oct).min(94));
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
                velocity: (58.0 + 16.0 * sensors.openness + 8.0 * bloom).clamp(48.0, 84.0) as u8,
                glide_cents: 0,
                glide_ms: 0,
            });
        }

        // Smooth Glass automation every 2 beats or on chord/handoff events
        // (Skipped while a theft spotlight holds GlassWall/GlassPad ducked so the thief pops cleanly!)
        if !spotlight_active && (beat % 2 == 0 || chord_change.is_some() || handoff) {
            let energy = self.regime.nominal_energy();
            let coda_fade = if self.in_coda {
                let rem = self.total_beats.saturating_sub(beat) as f32;
                (rem / 8.0).clamp(0.32, 1.0)
            } else {
                1.0
            };
            let ceil = (profile.tone_ceiling
                + if self.cfg.style == EnsembleStyle::IronChoir {
                    0.06 * bloom
                } else {
                    0.03 * bloom
                })
            .clamp(0.40, 0.86);
            let glass_tone = (0.34
                + 0.30 * energy
                + 0.14 * self.tension
                + 0.09 * bloom
                + if self.voicing_opened { 0.06 } else { 0.0 }
                + (w - 0.4) * 0.14)
                .clamp(0.22, ceil);
            let glass_motion = (0.30 + 0.26 * energy + 0.28 * w + 0.10 * bloom).clamp(0.22, 0.94);
            let glass_gain = (if self.lead_owner == MusicianId::Glass {
                0.94
            } else if self.voicing_opened {
                0.76 + 0.04 * bloom
            } else {
                0.84 + 0.04 * bloom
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
                value: (glass_tone * 0.86 + 0.05 * bloom).clamp(0.20, ceil),
            });
            automation.push(BeatAutoEvent {
                track: BandTrack::GlassPad,
                tick_offset: 0,
                target: ControlTarget::Gain,
                value: ((0.86 + 0.04 * bloom) * coda_fade).clamp(0.28, 0.96),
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
        if self.active_spotlight.is_some() || (beat % 2 != 0 && !handoff) {
            return;
        }
        let profile = style_profile(self.cfg.style);
        let bloom = self.climax_bloom(beat);
        let coda_fade = if self.in_coda {
            let rem = self.total_beats.saturating_sub(beat) as f32;
            (rem / 8.0).clamp(0.35, 1.0)
        } else {
            1.0
        };
        let ceil = (profile.tone_ceiling + 0.05 * bloom).clamp(0.40, 0.86);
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
        let tone = (0.38 + 0.28 * self.tension + 0.12 * sensors.openness + 0.09 * bloom)
            .clamp(0.24, ceil);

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
            value: (tone * 0.96).clamp(0.24, ceil),
        });
        automation.push(BeatAutoEvent {
            track: BandTrack::SparkPluck,
            tick_offset: 0,
            target: ControlTarget::Gain,
            value: spark_gain,
        });
    }

    /// Emits explicit stereo spotlight dips when a [`MotifTheft`] fires (`GlassWall`/`GlassPad`
    /// down to `0.58–0.62` and warmer, victim down to `0.42–0.46`, thief boosted to `1.0`) and
    /// smoothly restores all dipped tracks 4–6 beats later once the stolen phrase finishes.
    fn emit_spotlight_automation(
        &self,
        beat: u32,
        sensors: &EffectiveSensors,
        automation: &mut Vec<BeatAutoEvent>,
    ) {
        let profile = style_profile(self.cfg.style);
        let bloom = self.climax_bloom(beat);
        let energy = self.regime.nominal_energy();
        let ceil = (profile.tone_ceiling + 0.05 * bloom).clamp(0.40, 0.86);
        let normal_glass_tone = (0.34
            + 0.30 * energy
            + 0.14 * self.tension
            + 0.09 * bloom
            + (self.cfg.weirdness - 0.4) * 0.14)
            .clamp(0.22, ceil);
        let normal_lead_tone = (0.38 + 0.28 * self.tension + 0.12 * sensors.openness + 0.09 * bloom)
            .clamp(0.24, ceil);

        // 1. Active spotlight: emit dip on start_beat and flat hold anchor on end_beat - 1
        if let Some(spot) = self.active_spotlight {
            let is_start = beat == spot.start_beat;
            let is_hold_end = spot.end_beat > spot.start_beat + 1 && beat + 1 == spot.end_beat;
            if is_start || is_hold_end {
                let refrain = self.signatures.as_ref()
                    .and_then(|s| s.refrain.as_ref())
                    .is_some_and(|r| r.playing(spot.start_beat));
                let glass_gain = if refrain {
                    0.31
                } else if spot.victim == MusicianId::Glass {
                    0.58
                } else {
                    0.61
                };
                let pad_gain = if refrain {
                    0.25
                } else if spot.victim == MusicianId::Glass {
                    0.58
                } else {
                    0.63
                };
                let warm_wall_tone = (normal_glass_tone - 0.10).clamp(0.20, ceil);
                let warm_pad_tone = (normal_glass_tone * 0.86 - 0.08).clamp(0.18, ceil);

                automation.push(BeatAutoEvent {
                    track: BandTrack::GlassWall,
                    tick_offset: 0,
                    target: ControlTarget::Gain,
                    value: glass_gain,
                });
                automation.push(BeatAutoEvent {
                    track: BandTrack::GlassWall,
                    tick_offset: 0,
                    target: ControlTarget::Tone,
                    value: warm_wall_tone,
                });
                automation.push(BeatAutoEvent {
                    track: BandTrack::GlassPad,
                    tick_offset: 0,
                    target: ControlTarget::Gain,
                    value: pad_gain,
                });
                automation.push(BeatAutoEvent {
                    track: BandTrack::GlassPad,
                    tick_offset: 0,
                    target: ControlTarget::Tone,
                    value: warm_pad_tone,
                });

                // Victim spotlight dip (0.42..=0.46)
                match spot.victim {
                    MusicianId::Vox => {
                        automation.push(BeatAutoEvent {
                            track: BandTrack::VoxLead,
                            tick_offset: 0,
                            target: ControlTarget::Gain,
                            value: 0.45,
                        });
                        automation.push(BeatAutoEvent {
                            track: BandTrack::VoxTouch,
                            tick_offset: 0,
                            target: ControlTarget::Gain,
                            value: 0.42,
                        });
                    }
                    MusicianId::Spark => {
                        automation.push(BeatAutoEvent {
                            track: BandTrack::SparkPluck,
                            tick_offset: 0,
                            target: ControlTarget::Gain,
                            value: 0.45,
                        });
                        automation.push(BeatAutoEvent {
                            track: BandTrack::SparkOrbit,
                            tick_offset: 0,
                            target: ControlTarget::Gain,
                            value: 0.42,
                        });
                    }
                    MusicianId::Glass => {
                        automation.push(BeatAutoEvent {
                            track: BandTrack::GlassThread,
                            tick_offset: 0,
                            target: ControlTarget::Gain,
                            value: 0.44,
                        });
                    }
                    _ => {}
                }

                // Thief foreground lift (1.0 + bright presence)
                let thief_tone = (normal_lead_tone + 0.08).clamp(0.26, ceil);
                match spot.thief {
                    MusicianId::Vox => {
                        automation.push(BeatAutoEvent {
                            track: BandTrack::VoxLead,
                            tick_offset: 0,
                            target: ControlTarget::Gain,
                            value: 1.0,
                        });
                        automation.push(BeatAutoEvent {
                            track: BandTrack::VoxLead,
                            tick_offset: 0,
                            target: ControlTarget::Tone,
                            value: thief_tone,
                        });
                        automation.push(BeatAutoEvent {
                            track: BandTrack::VoxTouch,
                            tick_offset: 0,
                            target: ControlTarget::Gain,
                            value: 0.96,
                        });
                    }
                    MusicianId::Spark => {
                        automation.push(BeatAutoEvent {
                            track: BandTrack::SparkPluck,
                            tick_offset: 0,
                            target: ControlTarget::Gain,
                            value: 1.0,
                        });
                        automation.push(BeatAutoEvent {
                            track: BandTrack::SparkPluck,
                            tick_offset: 0,
                            target: ControlTarget::Tone,
                            value: thief_tone,
                        });
                        automation.push(BeatAutoEvent {
                            track: BandTrack::SparkOrbit,
                            tick_offset: 0,
                            target: ControlTarget::Gain,
                            value: 0.95,
                        });
                    }
                    MusicianId::Glass => {
                        automation.push(BeatAutoEvent {
                            track: BandTrack::GlassThread,
                            tick_offset: 0,
                            target: ControlTarget::Gain,
                            value: 1.0,
                        });
                        automation.push(BeatAutoEvent {
                            track: BandTrack::GlassThread,
                            tick_offset: 0,
                            target: ControlTarget::Tone,
                            value: thief_tone,
                        });
                    }
                    _ => {}
                }
            }
            return;
        }

        // 2. Smooth restore ramp after spotlight completes (4..=6 beats after theft)
        if self.spotlight_just_ended.is_some() {
            let coda_fade = if self.in_coda {
                let rem = self.total_beats.saturating_sub(beat) as f32;
                (rem / 8.0).clamp(0.32, 1.0)
            } else {
                1.0
            };
            let restore_tick = PPQ / 2;
            let wall_gain = (if self.lead_owner == MusicianId::Glass {
                0.94
            } else if self.voicing_opened {
                0.78
            } else {
                0.85
            } * coda_fade)
                .clamp(0.28, 0.98);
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

            for (track, target, value) in [
                (BandTrack::GlassWall, ControlTarget::Gain, wall_gain),
                (BandTrack::GlassWall, ControlTarget::Tone, normal_glass_tone),
                (BandTrack::GlassPad, ControlTarget::Gain, (0.86 * coda_fade).clamp(0.28, 0.96)),
                (BandTrack::GlassPad, ControlTarget::Tone, (normal_glass_tone * 0.86).clamp(0.20, ceil)),
                (BandTrack::GlassThread, ControlTarget::Gain, coda_fade.clamp(0.35, 1.0)),
                (BandTrack::GlassThread, ControlTarget::Tone, normal_lead_tone),
                (BandTrack::VoxLead, ControlTarget::Gain, vox_gain),
                (BandTrack::VoxLead, ControlTarget::Tone, normal_lead_tone),
                (BandTrack::VoxTouch, ControlTarget::Gain, coda_fade.clamp(0.35, 1.0)),
                (BandTrack::SparkPluck, ControlTarget::Gain, spark_gain),
                (BandTrack::SparkPluck, ControlTarget::Tone, (normal_lead_tone * 0.96).clamp(0.24, ceil)),
                (BandTrack::SparkOrbit, ControlTarget::Gain, coda_fade.clamp(0.35, 1.0)),
            ] {
                automation.push(BeatAutoEvent {
                    track,
                    tick_offset: restore_tick,
                    target,
                    value,
                });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_floor(
        &mut self,
        beat: u32,
        beat_in_bar: u8,
        sensors: &EffectiveSensors,
        chord_changed: bool,
        is_impact_arrival: bool,
        turnaround_rem: Option<u32>,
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

        // Ensemble-specific turnaround bass/sub phrasing (4 distinct musical languages!)
        if let Some(rem) = turnaround_rem {
            match self.cfg.style {
                EnsembleStyle::VelvetBand => {
                    // Soulful descending neo-soul bass/sub slide into a breathy pickup
                    match rem {
                        4 => {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::FloorBass,
                                tick_offset: 0,
                                duration: PPQ + PPQ / 2,
                                midi: clamp_midi(i32::from(bass_midi) + 7),
                                cents: 0,
                                velocity: (92.0 - sub_trim).clamp(66.0, 102.0) as u8,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        2 => {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::FloorBass,
                                tick_offset: 0,
                                duration: PPQ * 3 / 4,
                                midi: clamp_midi(i32::from(bass_midi) + 5),
                                cents: 0,
                                velocity: (96.0 - sub_trim).clamp(70.0, 106.0) as u8,
                                glide_cents: -200,
                                glide_ms: 150,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::FloorBass,
                                tick_offset: PPQ * 3 / 4,
                                duration: PPQ / 2,
                                midi: clamp_midi(i32::from(bass_midi) + 3),
                                cents: 0,
                                velocity: (90.0 - sub_trim).clamp(64.0, 100.0) as u8,
                                glide_cents: -300,
                                glide_ms: 165,
                            });
                        }
                        1 => {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::FloorBass,
                                tick_offset: PPQ / 2,
                                duration: PPQ / 2 - 24,
                                midi: bass_midi,
                                cents: 0,
                                velocity: (102.0 - sub_trim).clamp(74.0, 112.0) as u8,
                                glide_cents: -160,
                                glide_ms: 120,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::FloorSub,
                                tick_offset: PPQ / 2,
                                duration: PPQ / 2,
                                midi: bass_midi,
                                cents: 0,
                                velocity: 88,
                                glide_cents: -120,
                                glide_ms: 140,
                            });
                        }
                        _ => {}
                    }
                    return;
                }
                EnsembleStyle::IronChoir => {
                    // Cavernous massive SubBoom breath on rem==4 and rem==1; eerie silence on rem==3
                    if rem == 4 {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::FloorSub,
                            tick_offset: 0,
                            duration: PPQ * 2,
                            midi: bass_midi,
                            cents: 0,
                            velocity: 104,
                            glide_cents: -180,
                            glide_ms: 230,
                        });
                    } else if rem == 2 {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::FloorBass,
                            tick_offset: 0,
                            duration: PPQ * 3 / 4,
                            midi: bass_midi,
                            cents: 0,
                            velocity: (106.0 - sub_trim).clamp(80.0, 114.0) as u8,
                            glide_cents: -140,
                            glide_ms: 150,
                        });
                    } else if rem == 1 {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::FloorSub,
                            tick_offset: PPQ / 2,
                            duration: PPQ,
                            midi: bass_midi,
                            cents: 0,
                            velocity: 112,
                            glide_cents: -200,
                            glide_ms: 180,
                        });
                    }
                    return;
                }
                EnsembleStyle::NeonBounce => {
                    // Skippy UKG octave bass pickup
                    if rem == 2 {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::FloorBass,
                            tick_offset: 0,
                            duration: PPQ / 2,
                            midi: bass_midi,
                            cents: 0,
                            velocity: (100.0 - sub_trim).clamp(74.0, 108.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                        notes.push(BeatNoteEvent {
                            track: BandTrack::FloorBass,
                            tick_offset: PPQ * 3 / 4,
                            duration: PPQ / 4,
                            midi: clamp_midi(i32::from(bass_midi) + 12),
                            cents: 0,
                            velocity: (96.0 - sub_trim).clamp(70.0, 104.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    } else if rem == 1 {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::FloorBass,
                            tick_offset: PPQ / 4,
                            duration: PPQ / 2,
                            midi: clamp_midi(i32::from(bass_midi) + 7),
                            cents: 0,
                            velocity: (98.0 - sub_trim).clamp(72.0, 106.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    return;
                }
                EnsembleStyle::GlassQuartet => {
                    // Warm pedal anchor letting the upper shimmering rim/pluck arpeggio bloom cleanly
                    if rem == 4 {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::FloorBass,
                            tick_offset: 0,
                            duration: PPQ * 3,
                            midi: bass_midi,
                            cents: 0,
                            velocity: (78.0 - sub_trim).clamp(58.0, 88.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    return;
                }
            }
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
        sensors: &EffectiveSensors,
        turnaround_rem: Option<u32>,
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
        let bloom = self.climax_bloom(beat);
        let groove_heat = (0.55 * self.tension + 0.45 * (sensors.flux * 0.75).min(1.0)).clamp(0.0, 1.0);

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
                velocity: (96.0 + 12.0 * self.tension + 6.0 * bloom).clamp(90.0, 114.0) as u8,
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

        let jitter = |rng: &mut Rng, max: i32| -> i32 { (rng.signed() * max as f32).round() as i32 };
        let place = |base: u32, j: i32| -> u32 { (base as i32 + j).clamp(0, (PPQ - 20) as i32) as u32 };

        // 4 Distinct Ensemble-Specific Turnaround Languages (zero shared electronic snare-roll template!)
        if let Some(rem) = turnaround_rem {
            match self.cfg.style {
                EnsembleStyle::VelvetBand => {
                    // Dusty neo-soul syncopated ghost-snare + breathy 1-beat pocket pickup (paired with FloorBass slide)
                    match rem {
                        4 => {
                            if self.regime.is_full_groove() {
                                notes.push(BeatNoteEvent {
                                    track: BandTrack::PulseKick,
                                    tick_offset: 0,
                                    duration: 210,
                                    midi: 36,
                                    cents: 0,
                                    velocity: 106,
                                    glide_cents: 0,
                                    glide_ms: 0,
                                });
                            }
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(eighth + swing, 12),
                                duration: 96,
                                midi: 38,
                                cents: 0,
                                velocity: 46,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseHat,
                                tick_offset: place(3 * sixteenth + swing / 2, 6),
                                duration: 150,
                                midi: 42,
                                cents: 0,
                                velocity: 52,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        3 => {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseHat,
                                tick_offset: 0,
                                duration: 84,
                                midi: 42,
                                cents: 0,
                                velocity: 40,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(sixteenth, 18),
                                duration: 88,
                                midi: 38,
                                cents: 0,
                                velocity: 44,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(eighth + swing, 16),
                                duration: 110,
                                midi: 38,
                                cents: 0,
                                velocity: 64,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        2 => {
                            // Open breath while FloorBass slides down: just a soft hat sigh & dusty ghost tap
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseHat,
                                tick_offset: 0,
                                duration: 170,
                                midi: 42,
                                cents: 0,
                                velocity: 44,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(3 * sixteenth + swing, 14),
                                duration: 92,
                                midi: 38,
                                cents: 0,
                                velocity: 56,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        _ => {
                            // Breathy pickup: silence on first half-beat, then warm kick -> laid-back snare pick!
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: place(eighth, 16),
                                duration: 195,
                                midi: 36,
                                cents: 0,
                                velocity: 98,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(3 * sixteenth, 18),
                                duration: 135,
                                midi: 38,
                                cents: 0,
                                velocity: 88,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                }
                EnsembleStyle::NeonBounce => {
                    // Skippy UKG double-kick pickup + crisp choked 16th hat-chop lift!
                    match rem {
                        4 => {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: 0,
                                duration: 175,
                                midi: 36,
                                cents: 0,
                                velocity: 112,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: place(3 * sixteenth, -4),
                                duration: 155,
                                midi: 36,
                                cents: 0,
                                velocity: 90,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            for (off, vel) in [(0, 56u8), (eighth, 72), (3 * sixteenth, 62)] {
                                notes.push(BeatNoteEvent {
                                    track: BandTrack::PulseHat,
                                    tick_offset: off,
                                    duration: 58,
                                    midi: 42,
                                    cents: 0,
                                    velocity: vel,
                                    glide_cents: 0,
                                    glide_ms: 0,
                                });
                            }
                        }
                        3 => {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: 0,
                                duration: 130,
                                midi: 38,
                                cents: 0,
                                velocity: 86,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: place(eighth + swing / 2, -4),
                                duration: 160,
                                midi: 36,
                                cents: 0,
                                velocity: 96,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            for (off, vel) in [
                                (sixteenth + swing / 2, 58u8),
                                (eighth, 74),
                                (3 * sixteenth + swing / 2, 86),
                            ] {
                                notes.push(BeatNoteEvent {
                                    track: BandTrack::PulseHat,
                                    tick_offset: off.min(PPQ - 20),
                                    duration: 52,
                                    midi: 42,
                                    cents: 0,
                                    velocity: vel,
                                    glide_cents: 0,
                                    glide_ms: 0,
                                });
                            }
                        }
                        2 => {
                            // Crisp choked 16th hat-chop lift + syncopated UKG skip kicks
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: 0,
                                duration: 165,
                                midi: 36,
                                cents: 0,
                                velocity: 102,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: eighth,
                                duration: 115,
                                midi: 38,
                                cents: 0,
                                velocity: 82,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: place(3 * sixteenth, -4),
                                duration: 150,
                                midi: 36,
                                cents: 0,
                                velocity: 94,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            for (step, vel) in [(0u32, 64u8), (1, 54), (2, 84), (3, 96)] {
                                let sw = if step % 2 == 1 { swing / 2 } else { 0 };
                                notes.push(BeatNoteEvent {
                                    track: BandTrack::PulseHat,
                                    tick_offset: (step * sixteenth + sw).min(PPQ - 20),
                                    duration: 48,
                                    midi: 42,
                                    cents: 0,
                                    velocity: vel,
                                    glide_cents: 0,
                                    glide_ms: 0,
                                });
                            }
                        }
                        _ => {
                            // Signature UKG double-kick pickup + choked 16th hat-chop snap!
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: 0,
                                duration: 160,
                                midi: 36,
                                cents: 0,
                                velocity: 108,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: place(sixteenth, 10),
                                duration: 145,
                                midi: 36,
                                cents: 0,
                                velocity: 98,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseHat,
                                tick_offset: eighth,
                                duration: 46,
                                midi: 42,
                                cents: 0,
                                velocity: 90,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseHat,
                                tick_offset: 3 * sixteenth,
                                duration: 46,
                                midi: 42,
                                cents: 0,
                                velocity: 100,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: 3 * sixteenth,
                                duration: 110,
                                midi: 38,
                                cents: 0,
                                velocity: 104,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                }
                EnsembleStyle::IronChoir => {
                    // Sparse cavernous anvil/gated-snare double slam + massive SubBoom breath!
                    match rem {
                        4 => {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: 0,
                                duration: 250,
                                midi: 36,
                                cents: 0,
                                velocity: 122,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        3 => {
                            // Vast ominous ringing cavern while SubBoom breath swells
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseHat,
                                tick_offset: eighth,
                                duration: 220,
                                midi: 42,
                                cents: 0,
                                velocity: 54,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        2 => {
                            // First colossal anvil/gated-snare slam!
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: 0,
                                duration: 280,
                                midi: 38,
                                cents: 0,
                                velocity: 116,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: 0,
                                duration: 230,
                                midi: 36,
                                cents: 0,
                                velocity: 108,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        _ => {
                            // Second colossal double-slam pickup into the impact drop!
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: 0,
                                duration: 250,
                                midi: 38,
                                cents: 0,
                                velocity: 120,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: eighth,
                                duration: 260,
                                midi: 38,
                                cents: 0,
                                velocity: 124,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: eighth,
                                duration: 230,
                                midi: 36,
                                cents: 0,
                                velocity: 120,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                }
                EnsembleStyle::GlassQuartet => {
                    // Pitched shimmering rim/pluck arpeggio swell + airy cymbal rise (NO fast snare roll!)
                    let v = self.chord_voicing;
                    match rem {
                        4 => {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::FxCrash,
                                tick_offset: 0,
                                duration: PPQ * 2,
                                midi: 49,
                                cents: 0,
                                velocity: 52,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::GlassThread,
                                tick_offset: 0,
                                duration: PPQ,
                                midi: clamp_midi(i32::from(v[0]) + 12),
                                cents: 0,
                                velocity: 66,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::GlassThread,
                                tick_offset: eighth,
                                duration: PPQ,
                                midi: clamp_midi(i32::from(v[1]) + 12),
                                cents: 0,
                                velocity: 72,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseHat,
                                tick_offset: eighth,
                                duration: 140,
                                midi: 42,
                                cents: 0,
                                velocity: 40,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        3 => {
                            notes.push(BeatNoteEvent {
                                track: BandTrack::GlassThread,
                                tick_offset: 0,
                                duration: PPQ,
                                midi: clamp_midi(i32::from(v[2]) + 12),
                                cents: 0,
                                velocity: 74,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::GlassThread,
                                tick_offset: eighth,
                                duration: PPQ,
                                midi: clamp_midi(i32::from(v[3]) + 12),
                                cents: 0,
                                velocity: 80,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(eighth + swing, 8),
                                duration: 76,
                                midi: 38,
                                cents: 0,
                                velocity: 46,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::SparkPluck,
                                tick_offset: 3 * sixteenth,
                                duration: PPQ,
                                midi: clamp_midi((i32::from(v[2]) + 24).min(94)),
                                cents: 0,
                                velocity: 68,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        2 => {
                            for (si, &(off, tone, vel)) in [
                                (0u32, v[1], 76u8),
                                (PPQ / 3, v[2], 82),
                                (2 * PPQ / 3, v[3], 88),
                            ]
                            .iter()
                            .enumerate()
                            {
                                let tr = if si % 2 == 0 {
                                    BandTrack::SparkPluck
                                } else {
                                    BandTrack::GlassThread
                                };
                                notes.push(BeatNoteEvent {
                                    track: tr,
                                    tick_offset: off,
                                    duration: PPQ,
                                    midi: clamp_midi((i32::from(tone) + 24).min(95)),
                                    cents: 0,
                                    velocity: vel,
                                    glide_cents: 0,
                                    glide_ms: 0,
                                });
                            }
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseHat,
                                tick_offset: eighth,
                                duration: 195,
                                midi: 42,
                                cents: 0,
                                velocity: 62,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        _ => {
                            // Airy cymbal/hat swell + luminous upper chord bloom + single delicate rim breath
                            notes.push(BeatNoteEvent {
                                track: BandTrack::GlassThread,
                                tick_offset: 0,
                                duration: PPQ,
                                midi: clamp_midi((i32::from(v[3]) + 24).min(96)),
                                cents: 0,
                                velocity: 90,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            notes.push(BeatNoteEvent {
                                track: BandTrack::SparkPluck,
                                tick_offset: eighth,
                                duration: PPQ,
                                midi: clamp_midi((i32::from(v[0]) + 24).min(96)),
                                cents: 0,
                                velocity: 86,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                            for (off, vel) in [(0u32, 52u8), (eighth, 64), (3 * sixteenth, 76)] {
                                notes.push(BeatNoteEvent {
                                    track: BandTrack::PulseHat,
                                    tick_offset: off,
                                    duration: 165,
                                    midi: 42,
                                    cents: 0,
                                    velocity: vel,
                                    glide_cents: 0,
                                    glide_ms: 0,
                                });
                            }
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(3 * sixteenth, 8),
                                duration: 88,
                                midi: 38,
                                cents: 0,
                                velocity: 60,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                }
            }
            return;
        }

        // Style-appropriate humanized drummer micro-timing push/pull & tension/flux ghost contour
        let phrase_breath = ((beat as f32) * 0.45).sin();
        let snare_pocket: i32 = match self.cfg.style {
            EnsembleStyle::VelvetBand => 18, // laid-back neo-soul pocket drag
            EnsembleStyle::NeonBounce => 6,  // crisp forward UKG snap
            EnsembleStyle::IronChoir => 14,  // heavy cavernous slam lag
            EnsembleStyle::GlassQuartet => (phrase_breath * 8.0).round() as i32 + 6,
        };
        let kick_push: i32 = match self.cfg.style {
            EnsembleStyle::VelvetBand => 2,
            EnsembleStyle::NeonBounce => -4, // eager skip-kick push
            EnsembleStyle::IronChoir => 0,
            EnsembleStyle::GlassQuartet => (phrase_breath * 6.0).round() as i32,
        };
        let bar_contour: f32 = match beat_in_bar {
            0 => -3.0,
            1 => 2.0,
            2 => -1.5,
            _ => 6.0,
        };
        let ghost_vel_boost = (groove_heat * 18.0 + 4.0 * bloom).round();
        let ghost_prob_boost = groove_heat * 0.22;
        let hat_heat_boost = groove_heat * 10.0 + bar_contour + 4.0 * bloom;

        match self.regime {
            GrooveRegime::Stillness => {
                // Breathy sparse hat whisper at higher densities only
                if beat_in_bar == 2 && beat % 8 >= 4 && self.groove_rng.unit() < 0.35 * self.cfg.density {
                    let j = jitter(&mut self.groove_rng, 7);
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseHat,
                        tick_offset: place(eighth + swing / 2, j),
                        duration: 84,
                        midi: 42,
                        cents: 0,
                        velocity: (28.0 + 14.0 * self.groove_rng.unit() + groove_heat * 6.0)
                            .clamp(22.0, 56.0) as u8,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
            }
            GrooveRegime::MicroPulse => {
                if beat_in_bar == 0 && (beat / 4) % 2 == 0 {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseKick,
                        tick_offset: place(0, kick_push.max(0)),
                        duration: 170,
                        midi: 36,
                        cents: 0,
                        velocity: (72.0 + groove_heat * 10.0).clamp(64.0, 88.0) as u8,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                if beat_in_bar == 3 && self.groove_rng.unit() < (0.42 + ghost_prob_boost) {
                    let j = jitter(&mut self.groove_rng, 6);
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseSnare,
                        tick_offset: place(eighth + swing / 2, snare_pocket / 2 + j),
                        duration: 85,
                        midi: 38,
                        cents: 0,
                        velocity: (36.0 + ghost_vel_boost).clamp(30.0, 66.0) as u8,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                for step in [0u32, eighth] {
                    let sw = if step > 0 { swing / 2 } else { 0 };
                    if step > 0 || self.groove_rng.unit() < (0.45 + 0.30 * self.cfg.density) {
                        let j = jitter(&mut self.groove_rng, 7);
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseHat,
                            tick_offset: place(step + sw, j),
                            duration: 70,
                            midi: 42,
                            cents: 0,
                            velocity: (30.0
                                + 16.0 * self.groove_rng.unit()
                                + if step > 0 { 12.0 } else { 0.0 }
                                + hat_heat_boost * 0.6)
                                .clamp(24.0, 74.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                }
            }
            GrooveRegime::HalftimeCavern => {
                // Sculpted heavy halftime pocket with humanized backbeat drag & ghost-note breathing
                match beat_in_bar {
                    0 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseKick,
                            tick_offset: 0,
                            duration: 220,
                            midi: 36,
                            cents: 0,
                            velocity: (if self.cfg.style == EnsembleStyle::IronChoir {
                                120.0
                            } else {
                                114.0
                            } + 4.0 * bloom)
                                .clamp(98.0, 124.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    1 => {
                        if (beat / 4) % 2 == 1 {
                            let j = jitter(&mut self.groove_rng, 4);
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: place(eighth, kick_push + j),
                                duration: 195,
                                midi: 36,
                                cents: 0,
                                velocity: (92.0 + groove_heat * 8.0).clamp(80.0, 108.0) as u8,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        if self.groove_rng.unit() < (0.52 + ghost_prob_boost) {
                            let j = jitter(&mut self.groove_rng, 6);
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(3 * sixteenth + swing, snare_pocket / 2 + j),
                                duration: 90,
                                midi: 38,
                                cents: 0,
                                velocity: (38.0 + ghost_vel_boost).clamp(32.0, 68.0) as u8,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                    2 => {
                        let j = jitter(&mut self.groove_rng, 5);
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseSnare,
                            tick_offset: place(0, (snare_pocket + j).max(0)),
                            duration: 230,
                            midi: 38,
                            cents: 0,
                            velocity: (if self.cfg.style == EnsembleStyle::IronChoir {
                                114.0
                            } else {
                                106.0
                            } + groove_heat * 6.0
                                + 4.0 * bloom)
                                .clamp(94.0, 122.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                        if (beat / 4) % 2 == 0 {
                            let kj = jitter(&mut self.groove_rng, 4);
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: place(3 * sixteenth, kick_push + kj),
                                duration: 190,
                                midi: 36,
                                cents: 0,
                                velocity: (94.0 + groove_heat * 6.0).clamp(82.0, 108.0) as u8,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                    _ => {
                        if (beat / 4) % 2 == 1 {
                            let kj = jitter(&mut self.groove_rng, 5);
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: place(eighth, kick_push + kj),
                                duration: 190,
                                midi: 36,
                                cents: 0,
                                velocity: (90.0 + groove_heat * 8.0).clamp(80.0, 106.0) as u8,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                        if (self.cfg.style == EnsembleStyle::IronChoir || groove_heat > 0.55)
                            && self.groove_rng.unit() < (0.48 + ghost_prob_boost)
                        {
                            let sj = jitter(&mut self.groove_rng, 6);
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(eighth, snare_pocket / 2 + sj),
                                duration: 85,
                                midi: 38,
                                cents: 0,
                                velocity: (44.0 + ghost_vel_boost).clamp(36.0, 72.0) as u8,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                }
                // Swung 8th hats with tension/flux contour
                for (si, off) in [0u32, eighth].into_iter().enumerate() {
                    if si == 1 || self.groove_rng.unit() < 0.56 {
                        let sw = if si == 1 { swing } else { 0 };
                        let j = jitter(&mut self.groove_rng, 7);
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseHat,
                            tick_offset: place(off + sw, j),
                            duration: 74,
                            midi: 42,
                            cents: 0,
                            velocity: (if si == 1 {
                                60.0 + 16.0 * self.groove_rng.unit() + hat_heat_boost
                            } else {
                                34.0 + 14.0 * self.groove_rng.unit() + hat_heat_boost * 0.5
                            })
                            .clamp(28.0, 96.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                }
            }
            GrooveRegime::SyncopatedBounce => {
                // Energetic backbeat on beats 2 & 4 with style-pushed kicks, laid-back ghost snares & breathing hats
                match beat_in_bar {
                    0 => {
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseKick,
                            tick_offset: 0,
                            duration: 185,
                            midi: 36,
                            cents: 0,
                            velocity: (116.0 + 4.0 * bloom).clamp(100.0, 124.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                        if (beat / 4) % 2 == 1 {
                            let kj = jitter(&mut self.groove_rng, 4);
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: place(3 * sixteenth, kick_push + kj),
                                duration: 170,
                                midi: 36,
                                cents: 0,
                                velocity: (94.0 + groove_heat * 8.0).clamp(82.0, 110.0) as u8,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                    1 => {
                        let sj = jitter(&mut self.groove_rng, 5);
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseSnare,
                            tick_offset: place(0, (snare_pocket + sj).max(0)),
                            duration: 175,
                            midi: 38,
                            cents: 0,
                            velocity: (104.0 + groove_heat * 8.0 + 4.0 * bloom).clamp(92.0, 118.0)
                                as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                        if self.groove_rng.unit() < (0.58 + ghost_prob_boost) {
                            let j = jitter(&mut self.groove_rng, 6);
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseSnare,
                                tick_offset: place(3 * sixteenth + swing, snare_pocket / 2 + j),
                                duration: 92,
                                midi: 38,
                                cents: 0,
                                velocity: (40.0 + ghost_vel_boost).clamp(34.0, 70.0) as u8,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                    2 => {
                        let kj = jitter(&mut self.groove_rng, 4);
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseKick,
                            tick_offset: place(eighth, kick_push + kj),
                            duration: 180,
                            midi: 36,
                            cents: 0,
                            velocity: (100.0 + groove_heat * 6.0).clamp(88.0, 112.0) as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                    }
                    _ => {
                        let sj = jitter(&mut self.groove_rng, 5);
                        notes.push(BeatNoteEvent {
                            track: BandTrack::PulseSnare,
                            tick_offset: place(0, (snare_pocket + sj).max(0)),
                            duration: 175,
                            midi: 38,
                            cents: 0,
                            velocity: (108.0 + groove_heat * 8.0 + 4.0 * bloom).clamp(96.0, 122.0)
                                as u8,
                            glide_cents: 0,
                            glide_ms: 0,
                        });
                        if self.groove_rng.unit() < (0.58 + ghost_prob_boost * 0.5) {
                            let kj = jitter(&mut self.groove_rng, 4);
                            notes.push(BeatNoteEvent {
                                track: BandTrack::PulseKick,
                                tick_offset: place(3 * sixteenth, kick_push + kj),
                                duration: 170,
                                midi: 36,
                                cents: 0,
                                velocity: (90.0 + groove_heat * 8.0).clamp(78.0, 106.0) as u8,
                                glide_cents: 0,
                                glide_ms: 0,
                            });
                        }
                    }
                }
                // Velocity-tiered 16th/8th hats with open-hat shimmer & bar contour
                for step in 0..4u32 {
                    let is_open = step == 2;
                    let hit = step % 2 == 0
                        || (step == 3 && self.groove_rng.unit() < (0.58 + ghost_prob_boost))
                        || ((w >= 0.65 || groove_heat > 0.68)
                            && step == 1
                            && self.groove_rng.unit() < 0.48);
                    if hit {
                        let sw = if step % 2 == 1 { swing / 2 } else { 0 };
                        let (dur, vel) = if is_open {
                            (
                                185,
                                (78.0 + 14.0 * self.groove_rng.unit() + hat_heat_boost)
                                    .clamp(62.0, 108.0) as u8,
                            )
                        } else if step == 0 {
                            (
                                70,
                                (48.0 + 14.0 * self.groove_rng.unit() + hat_heat_boost * 0.6)
                                    .clamp(38.0, 80.0) as u8,
                            )
                        } else {
                            (
                                58,
                                (34.0 + 14.0 * self.groove_rng.unit() + hat_heat_boost * 0.7)
                                    .clamp(28.0, 70.0) as u8,
                            )
                        };
                        let j = jitter(&mut self.groove_rng, 7);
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
                // Driving 3-against-4 / 5-against-4 polyrhythmic energy with live-drummer ghost swells!
                if beat_in_bar == 0 || beat % 3 == 0 {
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseKick,
                        tick_offset: 0,
                        duration: 185,
                        midi: 36,
                        cents: 0,
                        velocity: (if beat_in_bar == 0 { 120.0 } else { 102.0 } + 4.0 * bloom)
                            .clamp(94.0, 125.0) as u8,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                if beat % 3 == 1 || beat_in_bar == 2 {
                    let kj = jitter(&mut self.groove_rng, 4);
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseKick,
                        tick_offset: place(eighth, kick_push + kj),
                        duration: 175,
                        midi: 36,
                        cents: 0,
                        velocity: (96.0 + groove_heat * 6.0).clamp(84.0, 110.0) as u8,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                if beat_in_bar == 1 || beat_in_bar == 3 {
                    let sj = jitter(&mut self.groove_rng, 5);
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseSnare,
                        tick_offset: place(0, (snare_pocket + sj).max(0)),
                        duration: 190,
                        midi: 38,
                        cents: 0,
                        velocity: (110.0 + groove_heat * 6.0 + 4.0 * bloom).clamp(98.0, 122.0)
                            as u8,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                if beat % 5 == 2 || beat % 5 == 4 || (groove_heat > 0.70 && beat_in_bar == 2) {
                    let j = jitter(&mut self.groove_rng, 5);
                    notes.push(BeatNoteEvent {
                        track: BandTrack::PulseSnare,
                        tick_offset: place(3 * sixteenth, snare_pocket / 2 + j),
                        duration: 86,
                        midi: 38,
                        cents: 0,
                        velocity: (46.0 + ghost_vel_boost).clamp(38.0, 76.0) as u8,
                        glide_cents: 0,
                        glide_ms: 0,
                    });
                }
                for step in 0..4u32 {
                    let sw = if step % 2 == 1 { swing / 2 } else { 0 };
                    let poly_accent = (beat * 4 + step) % 3 == 0;
                    let (dur, vel) = if step == 2 {
                        (
                            200,
                            (82.0 + 14.0 * self.groove_rng.unit() + hat_heat_boost)
                                .clamp(66.0, 110.0) as u8,
                        )
                    } else if poly_accent {
                        (
                            96,
                            (68.0 + 14.0 * self.groove_rng.unit() + hat_heat_boost * 0.8)
                                .clamp(54.0, 96.0) as u8,
                        )
                    } else {
                        (
                            58,
                            (38.0 + 14.0 * self.groove_rng.unit() + hat_heat_boost * 0.6)
                                .clamp(30.0, 72.0) as u8,
                        )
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
            GrooveRegime::Vacuum => {}
        }
    }

    fn maybe_emit_ghost(
        &mut self,
        beat: u32,
        sensors: &EffectiveSensors,
        theft: Option<&MotifTheft>,
        handoff: bool,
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
                0.92
            } else {
                0.82
            };
            if self.ghost_rng.unit() < prob {
                Some((
                    th.target_midi,
                    th.target_cents,
                    !self.regime.is_full_groove(),
                    0.58 + 0.22 * self.cfg.competition,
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
            Some((midi, cents, true, 0.56))
        } else if (handoff && self.ghost_rng.unit() < 0.55)
            || (!self.regime.is_full_groove()
                && sensors.openness > 0.56
                && self.ghost_rng.unit() < 0.22)
        {
            let midi = sensors
                .chamber_peak_midi
                .map(|m| fold_register(i32::from(m), 60, 84))
                .unwrap_or_else(|| fold_register(i32::from(self.chord_voicing[2]) + 12, 60, 84));
            let cents = if self.cfg.weirdness < 0.35 {
                0
            } else {
                sensors.chamber_peak_cents
            };
            Some((midi, cents, !self.regime.is_full_groove(), 0.54))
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

    #[test]
    fn signature_returns_quote_earlier_played_attacks_in_a_new_voice() {
        let mut count = 0;
        for seed in [2089, 5527, 7319] {
            let mut band = BandEcology::new(BandConfig {
                seed,
                bars: 48,
                ..Default::default()
            }).unwrap();
            let mut baseline = band.clone();
            band.enable_signatures(false);
            let mut history = Vec::new();
            let mut quotes = Vec::new();
            let mut seen = HashSet::new();
            for beat in 0..192 {
                let plan = band.step_beat(beat, None);
                if let Some(event) = band.take_signature_return() {
                    assert!(seen.insert(event.from));
                    assert_ne!(event.from, event.to);
                    assert!(beat >= 96 && beat + 14 <= 192);
                    assert_eq!(event.notes.len(), 4);
                    assert!(event.notes[3].0 / PPQ + 16 <= beat);
                    quotes.push(event);
                }
                if quotes.is_empty() {
                    assert_eq!(plan, baseline.step_beat(beat, None));
                }
                history.push(plan);
            }
            for q in quotes {
                count += 1;
                let first = q.notes[0].0 / PPQ;
                for (tick, n) in q.notes {
                    let src = tick / PPQ;
                    assert!(src < 96 && history[src as usize].notes.contains(&n));
                    let dest = &history[(q.start_beat + src - first) as usize];
                    assert!(dest.notes.iter().any(|m| {
                        m.track.musician() == Some(q.to) && m.midi == n.midi
                            && m.tick_offset == n.tick_offset && m.duration == n.duration
                    }));
                }
            }
        }
        assert!(count >= 3);
    }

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

    #[test]
    fn band_round2_spotlight_spacious_turnarounds_and_climax() {
        let styles = [
            (EnsembleStyle::VelvetBand, 8147u64),
            (EnsembleStyle::VelvetBand, 29531u64),
            (EnsembleStyle::NeonBounce, 5237u64),
            (EnsembleStyle::IronChoir, 5374u64),
            (EnsembleStyle::GlassQuartet, 5511u64),
        ];

        let mut style_turnaround_fingerprints: HashSet<(bool, bool, bool, bool)> = HashSet::new();

        for (style, seed) in styles {
            let cfg = BandConfig {
                seed,
                bars: 32,
                style,
                ..BandConfig::default()
            };
            let (plans, summary) = run_ecology(cfg, |b| Some(synthetic_live_observation(b)));

            // 1. Spotlighted motif theft cadence (3..=11 bold heists, >= 10-beat spacing) + explicit dips
            assert!(
                (3..=11).contains(&summary.motif_thefts),
                "{style:?} seed {seed}: expected 3..=11 bold motif thefts, got {}",
                summary.motif_thefts
            );
            for w in summary.thefts.windows(2) {
                assert!(
                    w[1].beat >= w[0].beat + 10,
                    "{style:?} seed {seed}: thefts too close ({} -> {})",
                    w[0].beat,
                    w[1].beat
                );
            }
            for th in &summary.thefts {
                let plan = &plans[th.beat as usize];
                let wall_dip = plan.automation.iter().find(|a| {
                    a.track == BandTrack::GlassWall && a.target == ControlTarget::Gain
                });
                let pad_dip = plan.automation.iter().find(|a| {
                    a.track == BandTrack::GlassPad && a.target == ControlTarget::Gain
                });
                assert!(
                    wall_dip.is_some_and(|a| (0.55..=0.66).contains(&a.value)),
                    "{style:?} beat {}: missing GlassWall spotlight dip ({wall_dip:?})",
                    th.beat
                );
                assert!(
                    pad_dip.is_some_and(|a| (0.55..=0.66).contains(&a.value)),
                    "{style:?} beat {}: missing GlassPad spotlight dip ({pad_dip:?})",
                    th.beat
                );
                let victim_track = match th.from {
                    MusicianId::Vox => BandTrack::VoxLead,
                    MusicianId::Spark => BandTrack::SparkPluck,
                    _ => BandTrack::GlassThread,
                };
                let vic_dip = plan
                    .automation
                    .iter()
                    .find(|a| a.track == victim_track && a.target == ControlTarget::Gain);
                assert!(
                    vic_dip.is_some_and(|a| (0.40..=0.52).contains(&a.value)),
                    "{style:?} beat {}: missing victim {victim_track:?} spotlight dip ({vic_dip:?})",
                    th.beat
                );
            }

            // 2. Spacious emergent pockets (<= 9 entries) & strict >= 16-beat pre-coda lock-in guard
            assert!(
                summary.regime_sequence.len() <= 9,
                "{style:?} seed {seed}: too many restless regime switches ({}): {:?}",
                summary.regime_sequence.len(),
                summary.regime_sequence
            );
            for &(start_b, reg) in &summary.regime_sequence {
                if start_b > 0 && start_b < 120 && reg != GrooveRegime::Vacuum {
                    assert!(
                        start_b <= 104,
                        "{style:?} seed {seed}: pre-coda sprint at beat {start_b} ({reg:?}) violated 16-beat guard"
                    );
                }
            }
            // Vacuum-drought boost ensures flagship live 32-bar runs earn >= 1 dramatic vacuum drop
            assert!(
                summary.vacuum_drops >= 1,
                "{style:?} seed {seed}: expected >= 1 vacuum drop with drought boost, got 0"
            );

            // 3. Tightened purposeful off-grid chord changes (1..=11)
            assert!(
                (1..=11).contains(&summary.off_grid_chord_changes),
                "{style:?} seed {seed}: expected 1..=11 off-grid chords, got {}",
                summary.off_grid_chord_changes
            );

            // 4. Ensemble turnaround fingerprint check
            let mut has_turn_sub = false;
            let mut has_turn_glass_arp = false;
            let mut has_turn_bass_glide = false;
            let mut has_turn_double_kick = false;
            for p in &plans {
                if p.trace.turnaround {
                    if p.notes.iter().any(|n| n.track == BandTrack::FloorSub) {
                        has_turn_sub = true;
                    }
                    if p.notes.iter().any(|n| n.track == BandTrack::GlassThread) {
                        has_turn_glass_arp = true;
                    }
                    if p.notes
                        .iter()
                        .any(|n| n.track == BandTrack::FloorBass && n.glide_cents <= -200)
                    {
                        has_turn_bass_glide = true;
                    }
                    let kicks_in_beat = p
                        .notes
                        .iter()
                        .filter(|n| n.track == BandTrack::PulseKick)
                        .count();
                    if kicks_in_beat >= 2 {
                        has_turn_double_kick = true;
                    }
                }
            }
            if style == EnsembleStyle::GlassQuartet {
                assert!(
                    has_turn_glass_arp,
                    "GlassQuartet turnaround must emit shimmering GlassThread arpeggio"
                );
            }
            if style == EnsembleStyle::IronChoir {
                assert!(
                    has_turn_sub,
                    "IronChoir turnaround must emit cavernous FloorSub breath"
                );
            }
            if style == EnsembleStyle::VelvetBand {
                assert!(
                    has_turn_bass_glide,
                    "VelvetBand turnaround must emit descending FloorBass slide"
                );
            }
            if style == EnsembleStyle::NeonBounce {
                assert!(
                    has_turn_double_kick,
                    "NeonBounce turnaround must emit skippy UKG double-kick pickup"
                );
            }
            style_turnaround_fingerprints.insert((
                has_turn_sub,
                has_turn_glass_arp,
                has_turn_bass_glide,
                has_turn_double_kick,
            ));

            // 5. Late-act climax bloom check (especially IronChoir upper register soar!)
            if style == EnsembleStyle::IronChoir {
                let early_max = plans[0..56]
                    .iter()
                    .flat_map(|p| p.notes.iter())
                    .filter(|n| {
                        matches!(
                            n.track,
                            BandTrack::VoxLead | BandTrack::GlassPad | BandTrack::GlassThread
                        )
                    })
                    .map(|n| n.midi)
                    .max()
                    .unwrap_or(0);
                let climax_max = plans[76..120]
                    .iter()
                    .flat_map(|p| p.notes.iter())
                    .filter(|n| {
                        matches!(
                            n.track,
                            BandTrack::VoxLead | BandTrack::GlassPad | BandTrack::GlassThread
                        )
                    })
                    .map(|n| n.midi)
                    .max()
                    .unwrap_or(0);
                assert!(
                    climax_max > early_max,
                    "IronChoir late-act climax ({climax_max}) must soar above opening register ({early_max})"
                );
            }
        }
        assert!(style_turnaround_fingerprints.len() >= 4);

        // 6. High-density 36-bar NeonBounce must never lock into a 30+ beat beatless tail
        let mut neon36 = BandEcology::new(BandConfig {
            seed: 77711,
            bars: 36,
            root_midi: 55,
            style: EnsembleStyle::NeonBounce,
            competition: 0.92,
            listen_coupling: 0.0,
            weirdness: 0.44,
            density: 0.84,
        })
        .unwrap();
        let mut neon_plans = Vec::with_capacity(144);
        for b in 0..144 {
            neon_plans.push(neon36.step_beat(b, None));
        }
        let trailing_stillness = neon_plans
            .iter()
            .rev()
            .take_while(|p| p.trace.regime == GrooveRegime::Stillness)
            .count();
        assert!(
            trailing_stillness <= 20,
            "High-density NeonBounce stalled in Stillness for {trailing_stillness} trailing beats"
        );
    }

    #[test]
    fn clamp_intervals_preserves_contours_across_transforms_and_leaves_in_range_untouched() {
        let in_range = vec![0, 3, 5, 10, 7, 2];
        assert_eq!(
            clamp_intervals(in_range.clone(), -5, 24, false),
            clamp_intervals(in_range.clone(), -5, 24, true)
        );
        assert_eq!(
            clamp_intervals(in_range.clone(), 0, 28, false),
            clamp_intervals(in_range.clone(), 0, 28, true)
        );
        assert_eq!(
            clamp_intervals(in_range.clone(), -7, 22, false),
            clamp_intervals(in_range.clone(), -7, 22, true)
        );

        // ChamberBend high shift collapses without preserve_contour and stays intact with it.
        let bend_raw: Vec<i16> = [13, 16, 18, 24, 23, 16].iter().map(|&v| v + 14).collect();
        let bend_legacy = clamp_intervals(bend_raw.clone(), -5, 24, false);
        let bend_kept = clamp_intervals(bend_raw, -5, 24, true);
        assert_eq!(bend_legacy, vec![24, 24, 24, 24, 24, 24]);
        assert_eq!(bend_kept, vec![13, 16, 18, 24, 23, 16]);

        // OctaveLift on a high phrase collapses to 28s without preserve_contour, preserves shape with it.
        let lift_src = [13, 16, 18, 24, 23, 16];
        let lift_raw: Vec<i16> = lift_src.iter().map(|&v| v + 12).collect();
        let lift_legacy = clamp_intervals(lift_raw.clone(), 0, 28, false);
        let lift_kept = clamp_intervals(lift_raw, 0, 28, true);
        assert_eq!(lift_legacy, vec![25, 28, 28, 28, 28, 28]);
        assert_eq!(lift_kept, vec![17, 20, 22, 28, 27, 20]);
        let rel = |xs: &[i16]| xs.iter().map(|&x| x - xs[0]).collect::<Vec<_>>();
        assert_eq!(rel(&lift_kept), rel(&lift_src));

        // Invert around a high anchor collapses to 22s without preserve_contour, preserves shape with it.
        let inv_src = [18, 12, 10, 8, 15];
        let inv_raw: Vec<i16> = inv_src.iter().map(|&v| 2 * inv_src[0] - v).collect();
        let inv_legacy = clamp_intervals(inv_raw.clone(), -7, 22, false);
        let inv_kept = clamp_intervals(inv_raw, -7, 22, true);
        assert_eq!(inv_legacy, vec![18, 22, 22, 22, 21]);
        assert_eq!(inv_kept, vec![12, 18, 20, 22, 15]);
        assert_eq!(
            rel(&inv_kept),
            inv_src.iter().map(|&x| inv_src[0] - x).collect::<Vec<_>>()
        );

        // Over-wide span (> hi - lo) gracefully falls back to per-note clamping.
        let wide = vec![-10, 0, 25];
        assert_eq!(clamp_intervals(wide.clone(), -5, 24, true), vec![-5, 0, 24]);

        // Drive BandEcology::step_beat directly to verify ChamberBend, OctaveLift, and Invert
        // all preserve multi-pitch contours when `preserve_contour = true`.
        let high_motif = vec![13, 16, 18, 24, 23, 16];
        let mut saw = [false; 3]; // ChamberBend, OctaveLift, Invert
        for seed in 1..80_u64 {
            for (couple, weird) in [(0.92_f32, 0.55_f32), (0.0, 0.72)] {
                let cfg = BandConfig {
                    seed,
                    bars: 16,
                    root_midi: 40,
                    style: EnsembleStyle::GlassQuartet,
                    competition: 0.95,
                    listen_coupling: couple,
                    weirdness: weird,
                    density: 0.65,
                };
                let mut eco = BandEcology::new(cfg).unwrap();
                eco.preserve_contour = true;
                eco.remembered = [
                    Some(high_motif.clone()),
                    Some(high_motif.clone()),
                    Some(high_motif.clone()),
                ];
                let obs = BeatObservation {
                    sub_rms: 0.1,
                    low_mid_rms: 0.1,
                    mid_rms: 0.15,
                    high_rms: 0.08,
                    spectral_flux: 0.3,
                    space_openness: 0.85,
                    musician_rms: [0.12; ACTIVE_MUSICIANS],
                    chamber_peak_hz: Some(1480.0),
                    chamber_peak_midi: Some(90),
                    chamber_peak_cents: 0,
                    chamber_prominence_db: 18.0,
                };
                for b in 0..64 {
                    let plan = eco.step_beat(b, (couple > 0.0).then_some(&obs));
                    if let Some(t) = plan.trace.theft {
                        let distinct: std::collections::HashSet<i16> =
                            t.intervals.iter().copied().collect();
                        assert!(
                            distinct.len() >= 3,
                            "collapsed theft contour under {:?}: {:?}",
                            t.transform,
                            t.intervals
                        );
                        match t.transform {
                            MotifTransform::ChamberBend => saw[0] = true,
                            MotifTransform::OctaveLift => saw[1] = true,
                            MotifTransform::Invert => saw[2] = true,
                            _ => {}
                        }
                    }
                }
            }
            if saw.iter().all(|&x| x) {
                break;
            }
        }
        assert!(
            saw.iter().all(|&x| x),
            "expected to exercise ChamberBend, OctaveLift, and Invert: {saw:?}"
        );
    }
}

fn clamp_intervals(vals: Vec<i16>, lo: i16, hi: i16, preserve_contour: bool) -> Vec<i16> {
    if preserve_contour {
        if let (Some(&min), Some(&max)) = (vals.iter().min(), vals.iter().max()) {
            let span = i32::from(max) - i32::from(min);
            if span <= i32::from(hi) - i32::from(lo) {
                let shift = if min < lo {
                    i32::from(lo) - i32::from(min)
                } else if max > hi {
                    i32::from(hi) - i32::from(max)
                } else {
                    0
                };
                return vals
                    .into_iter()
                    .map(|v| (i32::from(v) + shift) as i16)
                    .collect();
            }
        }
    }
    vals.into_iter().map(|v| v.clamp(lo, hi)).collect()
}
