//! BangerLab AFG-02 (Crosstalk): Live Beat-by-Beat Closed-Loop Audio-to-Score Band Engine.
//!
//! Couples a competing 5-musician band ecology (`BandEcology`) plus sparse vocal-ghost memory
//! (`Ghost`) directly to real rendered audio on EVERY beat:
//! 1. Continuous per-track `LiveTrackEngine` (14 ensemble tracks) + continuous 24-mode
//!    `ModalChamber` + streaming `BeatListener` advance sample-accurately beat by beat with
//!    zero boundary clicks.
//! 2. After synthesizing beat `b`, real per-musician stem RMS `[Vox, Glass, Spark, Floor, Pulse]`,
//!    Parseval-calibrated band energy, half-wave spectral flux, foreground midrange openness,
//!    and sympathetic `ModalChamber` overtone peaks (excluding active vocal fundamentals) feed
//!    strictly causally into `BandEcology::step_beat(b + 1, Some(&obs))`.
//! 3. Sparse `GhostTrigger` apparitions synthesize strictly causally (`source_end <= beat_start`)
//!    from past breathy `VoxLead + GlassPad + GlassWall + Chamber` audio using the AFG-01 Round 3
//!    silky vocal-ghost recipe (causal RMS normalization, ~65 ms / ~190 ms cosine bloom,
//!    180 Hz HPF, style-matched 2-pole Butterworth warmth LPF, and dotted-eighth stereo whisper
//!    delay).
//! 4. All 16 aligned stems (`14` tracks + `15-chamber.wav` + `16-ghost.wav`) sum canonically
//!    into `raw.wav`, mix through the 3D Acoustic World + Autonomous Spectral Mixing Desk into
//!    `master.wav`, and export a `scripts/verify-bundle.py`-compliant bundle.

mod live;
pub use live::BandFeatures;

use crate::{
    band::{
        BandConfig, BandEcology, BandSummary, BandTrack, BeatAutoEvent, BeatNoteEvent,
        BeatObservation, BeatTrace, EnsembleStyle, GhostTrigger, GrooveRegime, MusicianId,
        ACTIVE_MUSICIANS, BAND_TRACK_COUNT,
    },
    check_rate,
    desk::{
        self, BeatListener, DeskOptions, DeskReport, DeskTrackInput, ModalChamber,
        TrackDeskTelemetry, TrackRole,
    },
    dsp::{
        pan, smooth, AirShelf, Chorus, Instrument, Kind, MasterGlue, PianoBoard, PingPongDelay,
        Stereo, TrackHpf, Voice,
    },
    export,
    music::{
        self, ControlPoint, ControlTarget, Genre, Harmony, Note, Pitch, Room, RoomMode, Score,
        Section, SectionKind, Track, BAR, PPQ,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrosstalkOptions {
    pub seed: u64,
    pub bars: u32,
    pub root: Option<u8>,
    pub ensemble: EnsembleStyle,
    pub competition: f32,
    pub listen_coupling: f32,
    pub weirdness: f32,
    pub density: f32,
    pub space: f32,
    pub desk: f32,
    pub scatter: f32,
    pub chamber: f32,
    pub binaural: bool,
    pub rate: u32,
    pub write_stems: bool,
}

impl Default for CrosstalkOptions {
    fn default() -> Self {
        Self {
            seed: 1729,
            bars: 32,
            root: None,
            ensemble: EnsembleStyle::VelvetBand,
            competition: 0.78,
            listen_coupling: 0.92,
            weirdness: 0.50,
            density: 0.65,
            space: 0.78,
            desk: 0.76,
            scatter: 0.48,
            chamber: 0.45,
            binaural: true,
            rate: 48_000,
            write_stems: true,
        }
    }
}

impl CrosstalkOptions {
    pub fn validate(&self) -> Result<()> {
        check_rate(self.rate)?;
        require(
            (16..=64).contains(&self.bars),
            "crosstalk bars must be 16..=64",
        )?;
        if let Some(root) = self.root {
            require(
                (36..=72).contains(&root),
                "crosstalk root must be MIDI 36..=72",
            )?;
        }
        for (name, val) in [
            ("competition", self.competition),
            ("listen_coupling", self.listen_coupling),
            ("weirdness", self.weirdness),
            ("density", self.density),
            ("space", self.space),
            ("desk", self.desk),
            ("scatter", self.scatter),
            ("chamber", self.chamber),
        ] {
            require(
                val.is_finite() && (0.0..=1.0).contains(&val),
                format!("crosstalk {name} must be finite in 0..=1"),
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CrosstalkTrace {
    pub options: CrosstalkOptions,
    pub tempo_bpm: f32,
    pub root_midi: u8,
    pub summary: BandSummary,
    pub beats: Vec<BeatTrace>,
    pub self_sample: SelfSampleReport,
    pub desk: DeskReport,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct CrosstalkRenderSummary {
    rate: u32,
    frames: usize,
    raw_peak: f32,
    master_peak: f32,
}

#[derive(Serialize)]
struct CrosstalkManifest<'a> {
    schema: u32,
    engine: &'a str,
    generator: &'a str,
    ensemble: EnsembleStyle,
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
    render: CrosstalkRenderSummary,
}

// ============================================================================
// Ensemble Instrument Palettes (14 BandTracks x 4 EnsembleStyles)
// ============================================================================

struct EnsembleSpec {
    genre_spec: &'static str,
    root_pool: [u8; 5],
    kinds: [Kind; BAND_TRACK_COUNT],
    ghost_lpf_hz: f64,
    ghost_gain: f32,
    bright_bias: f32,
    tone_cap: f32,
}

fn ensemble_spec(style: EnsembleStyle) -> EnsembleSpec {
    match style {
        EnsembleStyle::VelvetBand => EnsembleSpec {
            genre_spec: "ambient:0.45,hyperpop:0.35,cinematic:0.20",
            root_pool: [50, 48, 52, 53, 45], // D3, C3, E3, F3, A2
            kinds: [
                Kind::AirChoir,    // VoxLead
                Kind::GrandPiano,  // VoxTouch (intimate close felt-hammer accent, leaving PrismPluck to Spark!)
                Kind::SpectralPad, // GlassPad
                Kind::HyperGlass,  // GlassWall
                Kind::Additive,    // GlassThread
                Kind::PrismPluck,  // SparkPluck
                Kind::Orbit,       // SparkOrbit
                Kind::Reese,       // FloorBass
                Kind::SubBoom,     // FloorSub
                Kind::PunchKick,   // PulseKick
                Kind::CrispSnare,  // PulseSnare
                Kind::Hat,         // PulseHat
                Kind::Riser,       // FxRiser
                Kind::Crash,       // FxCrash
            ],
            ghost_lpf_hz: 3_400.0,
            ghost_gain: 1.48,
            bright_bias: 0.0,
            tone_cap: 0.76,
        },
        EnsembleStyle::NeonBounce => EnsembleSpec {
            genre_spec: "hyperpop:0.70,ambient:0.15,progressive:0.15",
            root_pool: [53, 55, 50, 52, 48], // F3, G3, D3, E3, C3
            kinds: [
                Kind::AirChoir,    // VoxLead (velvety airy vocal synth — zero talkbox nasality, distinct from Spark PrismPluck!)
                Kind::CrossPm,     // VoxTouch (soft glossy harmonic touch)
                Kind::HyperGlass,  // GlassPad
                Kind::SpectralPad, // GlassWall
                Kind::Additive,    // GlassThread (glassy harmonic shimmer, distinct from VoxLead AirChoir)
                Kind::PrismPluck,  // SparkPluck
                Kind::Cascade,     // SparkOrbit
                Kind::PulseBass,   // FloorBass
                Kind::TunedDrop,   // FloorSub
                Kind::PunchKick,   // PulseKick
                Kind::CrispSnare,  // PulseSnare
                Kind::Hat,         // PulseHat
                Kind::Riser,       // FxRiser
                Kind::Crash,       // FxCrash
            ],
            ghost_lpf_hz: 4_400.0,
            ghost_gain: 1.42,
            bright_bias: -0.04, // Warm analog-rounded hyperpop, avoiding 2-5 kHz harshness
            tone_cap: 0.68,
        },
        EnsembleStyle::IronChoir => EnsembleSpec {
            genre_spec: "industrial:0.50,cinematic:0.35,ambient:0.15",
            root_pool: [45, 43, 48, 41, 46], // A2, G2, C3, F2, Bb2
            kinds: [
                Kind::AirChoir,    // VoxLead
                Kind::GrandPiano,  // VoxTouch
                Kind::AnalogBrass, // GlassPad
                Kind::HyperGlass,  // GlassWall
                Kind::FlueOrgan,   // GlassThread
                Kind::Cascade,     // SparkPluck
                Kind::WavePacket,  // SparkOrbit
                Kind::Reese,       // FloorBass
                Kind::SubBoom,     // FloorSub
                Kind::PunchKick,   // PulseKick
                Kind::GatedSnare,  // PulseSnare
                Kind::Hat,         // PulseHat
                Kind::Riser,       // FxRiser
                Kind::Crash,       // FxCrash
            ],
            ghost_lpf_hz: 2_100.0,
            ghost_gain: 1.72, // Compensates for darker 2.1 kHz warmth LPF
            bright_bias: -0.08,
            tone_cap: 0.72,
        },
        EnsembleStyle::GlassQuartet => EnsembleSpec {
            genre_spec: "progressive:0.50,ambient:0.30,cinematic:0.20",
            root_pool: [52, 50, 47, 55, 48], // E3, D3, B2, G3, C3
            kinds: [
                Kind::ConcertGrand, // VoxLead
                Kind::PrismPluck,   // VoxTouch (softened chamber pluck halo)
                Kind::SpectralPad,  // GlassPad
                Kind::HyperGlass,   // GlassWall
                Kind::AirChoir,     // GlassThread
                Kind::PrismPluck,   // SparkPluck (warm 0.48 tone cap + gentle 8ms attack + chorus)
                Kind::Orbit,        // SparkOrbit
                Kind::Reese,        // FloorBass
                Kind::TunedDrop,    // FloorSub
                Kind::PunchKick,    // PulseKick
                Kind::CrispSnare,   // PulseSnare
                Kind::Hat,          // PulseHat
                Kind::Riser,        // FxRiser
                Kind::Crash,        // FxCrash
            ],
            ghost_lpf_hz: 2_900.0,
            ghost_gain: 1.56,
            bright_bias: -0.02,
            tone_cap: 0.72,
        },
    }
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

fn midi_program_for(kind: Kind) -> u8 {
    match kind {
        Kind::ConcertGrand | Kind::GrandPiano => 0,
        Kind::FlueOrgan | Kind::PipeOrgan => 19,
        Kind::Reese | Kind::PulseBass | Kind::Bass => 38,
        Kind::Formant => 53,
        Kind::AirChoir => 54,
        Kind::AnalogBrass => 62,
        Kind::CrossPm => 80,
        Kind::PrismPluck | Kind::Orbit => 81,
        Kind::Cascade | Kind::WavePacket => 88,
        Kind::HyperGlass => 89,
        Kind::SpectralPad => 91,
        Kind::Additive => 92,
        Kind::Riser => 96,
        Kind::Crash => 49,
        Kind::Hat => 42,
        Kind::CrispSnare | Kind::GatedSnare | Kind::Snare => 38,
        _ => 0,
    }
}

fn build_ensemble_tracks(opts: &CrosstalkOptions) -> Vec<Track> {
    let spec = ensemble_spec(opts.ensemble);
    let w = opts.weirdness;
    let w_bright = (w - 0.35) * 0.20;
    let bb = spec.bright_bias;
    let is_neon = opts.ensemble == EnsembleStyle::NeonBounce;
    let is_iron = opts.ensemble == EnsembleStyle::IronChoir;
    let is_quartet = opts.ensemble == EnsembleStyle::GlassQuartet;

    let mut tracks = Vec::with_capacity(BAND_TRACK_COUNT);

    for bt in BandTrack::ALL {
        let kind = spec.kinds[bt.index()];
        let prog = midi_program_for(kind);
        let mut tr = match bt {
            BandTrack::VoxLead => {
                let (gain, att, rel) = match (opts.ensemble, kind) {
                    (EnsembleStyle::GlassQuartet, Kind::ConcertGrand) => (0.58, 0.008, 0.80),
                    (EnsembleStyle::NeonBounce, Kind::AirChoir) => (0.56, 0.022, 0.56),
                    (EnsembleStyle::IronChoir, Kind::AirChoir) => (0.64, 0.052, 0.68),
                    _ => (0.60, 0.048, 0.68), // VelvetBand intimate AirChoir
                };
                let mut t = make_track(bt.name(), kind, prog, gain, 0.0, att, rel);
                let vox_base_tone = if is_iron {
                    0.58
                } else if is_neon {
                    0.60
                } else {
                    0.54
                };
                t.instrument.tone = (vox_base_tone + bb * 0.5 + w_bright * 0.55)
                    .clamp(0.26, spec.tone_cap);
                t.instrument.motion = (0.48 + 0.28 * w).clamp(0.32, 0.86);
                t.hpf_hz = if kind == Kind::ConcertGrand {
                    115.0
                } else if is_iron {
                    175.0
                } else {
                    155.0
                };
                t.delay = 0.16 + 0.08 * opts.space;
                t.air = if is_iron {
                    0.42
                } else if is_neon {
                    0.46
                } else if is_quartet {
                    0.34
                } else {
                    0.38
                };
                if is_neon {
                    t.drive = 0.10; // Glossy warm hyperpop airy vocal lead
                    t.chorus = 0.24;
                } else if is_iron {
                    t.drive = 0.08;
                }
                t
            }
            BandTrack::VoxTouch => {
                let (gain, att, rel) = match (opts.ensemble, kind) {
                    (EnsembleStyle::VelvetBand, Kind::GrandPiano) => (0.24, 0.004, 0.56),
                    (EnsembleStyle::IronChoir, Kind::GrandPiano) => (0.26, 0.004, 0.58),
                    (EnsembleStyle::NeonBounce, Kind::CrossPm) => (0.21, 0.012, 0.44),
                    (EnsembleStyle::GlassQuartet, Kind::PrismPluck) => (0.17, 0.012, 0.70),
                    _ => (0.22, 0.006, 0.68),
                };
                let mut t = make_track(bt.name(), kind, prog, gain, -0.14, att, rel);
                let touch_cap = if is_quartet {
                    0.46
                } else if is_neon {
                    0.52
                } else {
                    spec.tone_cap
                };
                t.instrument.tone = (0.46 + bb + w_bright * 0.45).clamp(0.24, touch_cap);
                t.instrument.motion = (0.42 + 0.28 * w).clamp(0.28, 0.82);
                t.hpf_hz = if kind == Kind::GrandPiano { 205.0 } else { 235.0 };
                t.delay = 0.15;
                if is_quartet {
                    t.chorus = 0.24;
                }
                t.air = if is_iron { 0.26 } else { 0.20 };
                t
            }
            BandTrack::GlassPad => {
                let (gain, att, rel) = match kind {
                    Kind::AnalogBrass => (0.26, 0.24, 1.25),
                    Kind::HyperGlass => (0.27, 0.24, 1.32),
                    _ => (0.26, 0.34, 1.40), // SpectralPad
                };
                let mut t = make_track(bt.name(), kind, prog, gain, 0.10, att, rel);
                let pad_cap = if kind == Kind::AnalogBrass {
                    0.54
                } else {
                    spec.tone_cap
                };
                t.instrument.tone = (0.44 + bb * 0.8 + w_bright * 0.65).clamp(0.22, pad_cap);
                t.instrument.motion = (0.42 + 0.38 * w).clamp(0.28, 0.88);
                t.chorus = 0.40;
                t.hpf_hz = if is_iron {
                    280.0
                } else if is_neon {
                    260.0
                } else {
                    250.0
                };
                t.duck = if is_iron {
                    0.72
                } else if is_neon {
                    0.70
                } else {
                    0.66
                };
                t.air = if is_iron { 0.16 } else { 0.22 };
                if kind == Kind::AnalogBrass {
                    t.drive = 0.12;
                }
                t
            }
            BandTrack::GlassWall => {
                let (gain, att, rel) = match kind {
                    Kind::SpectralPad => (0.30, 0.28, 1.38),
                    _ => (0.30, 0.20, 1.32), // HyperGlass
                };
                let mut t = make_track(bt.name(), kind, prog, gain, -0.08, att, rel);
                t.instrument.tone = (0.47 + bb + w_bright * 0.80).clamp(0.24, spec.tone_cap);
                t.instrument.motion = (0.38 + 0.42 * w).clamp(0.28, 0.88);
                t.chorus = 0.36;
                t.hpf_hz = if is_iron {
                    265.0
                } else if is_neon {
                    245.0
                } else {
                    240.0
                };
                t.duck = if is_iron {
                    0.74
                } else if is_quartet {
                    0.66
                } else {
                    0.68
                };
                t.air = if is_neon { 0.16 } else { 0.22 };
                if is_neon || is_iron {
                    t.drive = 0.08;
                }
                t
            }
            BandTrack::GlassThread => {
                let (gain, att, rel) = match kind {
                    Kind::FlueOrgan => (0.46, 0.022, 0.46),
                    Kind::AirChoir => (0.44, 0.064, 0.72),
                    _ => (0.43, 0.12, 0.78), // Additive
                };
                let mut t = make_track(bt.name(), kind, prog, gain, 0.22, att, rel);
                let thread_base_tone = if is_iron { 0.58 } else { 0.52 };
                t.instrument.tone = (thread_base_tone + bb * 0.5 + w_bright * 0.70)
                    .clamp(0.26, spec.tone_cap);
                t.instrument.motion = (0.44 + 0.34 * w).clamp(0.28, 0.86);
                t.hpf_hz = if is_iron { 235.0 } else { 215.0 };
                t.chorus = 0.26;
                t.delay = 0.20 + 0.06 * opts.space;
                t.air = if is_iron { 0.36 } else { 0.30 };
                t
            }
            BandTrack::SparkPluck => {
                let (gain, att, rel) = match (opts.ensemble, kind) {
                    (EnsembleStyle::GlassQuartet, Kind::PrismPluck) => (0.31, 0.008, 0.84),
                    (_, Kind::Cascade) => (0.36, 0.024, 0.82),
                    _ => (0.34, 0.004, 0.86), // PrismPluck
                };
                let mut t = make_track(bt.name(), kind, prog, gain, 0.28, att, rel);
                let spark_cap = if is_quartet { 0.48 } else { spec.tone_cap };
                t.instrument.tone = (0.48 + bb + w_bright * 0.80).clamp(0.26, spark_cap);
                t.instrument.motion = (0.46 + 0.38 * w).clamp(0.30, 0.88);
                t.hpf_hz = 225.0;
                t.delay = 0.22 + 0.08 * opts.space;
                if is_quartet {
                    t.chorus = 0.28; // Softens transient sheen into chamber elegance
                }
                t.air = if is_neon {
                    0.22
                } else if is_quartet {
                    0.18
                } else {
                    0.26
                };
                if is_neon {
                    t.drive = 0.06;
                }
                t
            }
            BandTrack::SparkOrbit => {
                let (gain, att, rel) = match kind {
                    Kind::WavePacket => (0.20 + 0.14 * w, 0.018, 0.86),
                    Kind::Cascade => (0.19 + 0.14 * w, 0.028, 0.78),
                    _ => (0.17 + 0.14 * w, 0.016, 0.76), // Orbit
                };
                let mut t = make_track(bt.name(), kind, prog, gain, -0.32, att, rel);
                let orbit_cap = if is_quartet { 0.56 } else { spec.tone_cap };
                t.instrument.tone = (0.46 + bb + w_bright * 0.90).clamp(0.26, orbit_cap);
                t.instrument.motion = (0.42 + 0.44 * w).clamp(0.30, 0.90);
                t.hpf_hz = 260.0;
                t.chorus = 0.32 + 0.14 * w;
                t.delay = 0.25;
                t.air = if is_neon { 0.18 } else { 0.24 };
                t
            }
            BandTrack::FloorBass => {
                let (gain, att, rel, tone) = match kind {
                    Kind::PulseBass => (0.46, 0.003, 0.16, 0.48),
                    _ => (0.48, 0.016, 0.32, if is_iron { 0.44 } else { 0.40 }), // Reese
                };
                let mut t = make_track(bt.name(), kind, prog, gain, 0.0, att, rel);
                t.instrument.tone = tone;
                t.instrument.motion = 0.32 + 0.18 * w;
                t.duck = if is_quartet { 0.44 } else { 0.58 };
                t.drive = if is_iron { 0.20 } else { 0.12 };
                t
            }
            BandTrack::FloorSub => {
                let (gain, att, rel, tone) = match kind {
                    Kind::TunedDrop => (0.50, 0.016, 1.35, 0.42),
                    _ => (0.56, 0.002, 1.85, 0.46), // SubBoom
                };
                let mut t = make_track(bt.name(), kind, prog, gain, 0.0, att, rel);
                t.instrument.tone = tone;
                t
            }
            BandTrack::PulseKick => {
                let (gain, att, rel, tone, motion, drive) = match opts.ensemble {
                    // Deep warm sub-rounded neo-soul kick
                    EnsembleStyle::VelvetBand => (0.72, 0.0015, 0.36, 0.44, 0.58, 0.06),
                    // Tight snappy UKG punch kick
                    EnsembleStyle::NeonBounce => (0.72, 0.001, 0.22, 0.66, 0.44, 0.10),
                    // Huge cavernous saturated industrial kick
                    EnsembleStyle::IronChoir => (0.76, 0.001, 0.40, 0.52, 0.64, 0.22),
                    // Soft organic chamber-electronic kick
                    EnsembleStyle::GlassQuartet => (0.58, 0.002, 0.30, 0.38, 0.48, 0.0),
                };
                let mut t = make_track(bt.name(), kind, 0, gain, 0.0, att, rel);
                t.instrument.tone = tone;
                t.instrument.motion = motion;
                t.drive = drive;
                t
            }
            BandTrack::PulseSnare => {
                let (gain, att, rel, tone, motion, drive, reverb, space, hpf) = match opts.ensemble
                {
                    // Dusty warm soft-reverb snare
                    EnsembleStyle::VelvetBand => {
                        (0.50, 0.0015, 0.30, 0.48, 0.50, 0.0, 0.38, 0.14, 135.0)
                    }
                    // Crisp dry-punchy UKG snare
                    EnsembleStyle::NeonBounce => {
                        (0.54, 0.001, 0.22, 0.64, 0.56, 0.14, 0.18, 0.10, 160.0)
                    }
                    // Cavernous industrial GatedSnare
                    EnsembleStyle::IronChoir => {
                        (0.58, 0.001, 0.44, 0.54, 0.62, 0.18, 0.48, 0.22, 120.0)
                    }
                    // Delicate organic rim-like chamber snare
                    EnsembleStyle::GlassQuartet => {
                        (0.44, 0.002, 0.26, 0.46, 0.42, 0.0, 0.42, 0.18, 180.0)
                    }
                };
                let mut t = make_track(bt.name(), kind, prog, gain, 0.02, att, rel);
                t.instrument.tone = tone;
                t.instrument.motion = motion;
                t.drive = drive;
                t.reverb = reverb;
                t.space = space;
                t.hpf_hz = hpf;
                t
            }
            BandTrack::PulseHat => {
                let (gain, att, rel, tone, motion, drive, reverb, space, hpf) = match opts.ensemble
                {
                    // Airy muted neo-soul hats
                    EnsembleStyle::VelvetBand => {
                        (0.18, 0.0015, 0.10, 0.48, 0.32, 0.0, 0.18, 0.14, 420.0)
                    }
                    // Bright skippy tight UKG hats
                    EnsembleStyle::NeonBounce => {
                        (0.20, 0.001, 0.085, 0.64, 0.38, 0.0, 0.08, 0.12, 520.0)
                    }
                    // Metallic dark industrial hats
                    EnsembleStyle::IronChoir => {
                        (0.19, 0.001, 0.13, 0.44, 0.46, 0.12, 0.26, 0.16, 380.0)
                    }
                    // Soft brushed chamber whisper hats
                    EnsembleStyle::GlassQuartet => {
                        (0.16, 0.002, 0.12, 0.48, 0.30, 0.0, 0.34, 0.16, 460.0)
                    }
                };
                let mut t = make_track(bt.name(), kind, prog, gain, -0.22, att, rel);
                t.instrument.tone = tone;
                t.instrument.motion = motion;
                t.drive = drive;
                t.reverb = reverb;
                t.space = space;
                t.hpf_hz = hpf;
                t
            }
            BandTrack::FxRiser => {
                let mut t = make_track(bt.name(), kind, prog, 0.24, 0.10, 0.05, 0.14);
                t.hpf_hz = 280.0;
                t.space = 0.26;
                t
            }
            BandTrack::FxCrash => {
                let mut t = make_track(bt.name(), kind, prog, 0.30, 0.14, 0.002, 1.95);
                t.hpf_hz = 340.0;
                t.space = 0.30;
                t
            }
        };
        tr.instrument.tone = tr.instrument.tone.clamp(0.0, 1.0);
        tr.instrument.motion = tr.instrument.motion.clamp(0.0, 1.0);
        tracks.push(tr);
    }

    tracks
}

fn track_roles(ensemble: EnsembleStyle) -> [TrackRole; BAND_TRACK_COUNT] {
    let sub_role = match ensemble {
        EnsembleStyle::NeonBounce | EnsembleStyle::GlassQuartet => TrackRole::Bass,
        EnsembleStyle::VelvetBand | EnsembleStyle::IronChoir => TrackRole::Perc,
    };
    [
        TrackRole::Lead,      // VoxLead
        TrackRole::Lead,      // VoxTouch
        TrackRole::Pad,       // GlassPad
        TrackRole::Pad,       // GlassWall
        TrackRole::Scavenger, // GlassThread
        TrackRole::Scavenger, // SparkPluck
        TrackRole::Scavenger, // SparkOrbit
        TrackRole::Bass,      // FloorBass
        sub_role,             // FloorSub
        TrackRole::Perc,      // PulseKick
        TrackRole::Perc,      // PulseSnare
        TrackRole::Perc,      // PulseHat
        TrackRole::Fx,        // FxRiser
        TrackRole::Fx,        // FxCrash
    ]
}

// ============================================================================
// Live Continuous Per-Track DSP Engine (Zero-Click Beat-by-Beat Streaming)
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

/// Lightweight strictly-causal 4-line orthogonal Walsh-Hadamard FDN room reverb for per-track
/// percussion character (dusty room, tight UKG punch, cavernous industrial hall, organic chamber).
struct TrackReverb {
    lines: [Vec<f64>; 4],
    cursor: [usize; 4],
    decay: [f64; 4],
    damp: [f64; 4],
    damp_c: f64,
    hpf: [f64; 4],
    hpf_c: f64,
    wet: f64,
}

impl TrackReverb {
    fn new(rate: u32, amount: f32, damp_hz: f64) -> Self {
        let sr = f64::from(rate.clamp(8_000, 192_000));
        let amt = f64::from(amount.clamp(0.0, 1.0));
        const DELAY_MS: [f64; 4] = [19.7, 27.1, 35.3, 44.9];
        let t60 = 0.55 + 1.55 * amt;
        const LN_1000: f64 = 6.907_755_278_982_137;
        let lens = DELAY_MS.map(|ms| ((ms * 0.001 * sr).round() as usize).max(16));
        let lines = lens.map(|n| vec![0.0_f64; n]);
        let decay = lens.map(|n| (-LN_1000 * n as f64 / (t60 * sr)).exp());
        let damp_c = 1.0 - (-std::f64::consts::TAU * damp_hz.min(0.42 * sr) / sr).exp();
        let hpf_c = 1.0 - (-std::f64::consts::TAU * 240.0_f64.min(0.35 * sr) / sr).exp();
        Self {
            lines,
            cursor: [0; 4],
            decay,
            damp: [0.0; 4],
            damp_c,
            hpf: [0.0; 4],
            hpf_c,
            wet: 0.60 * amt,
        }
    }

    #[inline]
    fn process(&mut self, sample: &mut Stereo) {
        let in_l = if sample[0].is_finite() {
            f64::from(sample[0])
        } else {
            0.0
        };
        let in_r = if sample[1].is_finite() {
            f64::from(sample[1])
        } else {
            0.0
        };

        let mut y = [0.0_f64; 4];
        for i in 0..4 {
            let tap = self.lines[i][self.cursor[i]];
            self.hpf[i] += self.hpf_c * (tap - self.hpf[i]);
            if self.hpf[i].abs() < 1e-24 {
                self.hpf[i] = 0.0;
            }
            let hp = tap - self.hpf[i];
            self.damp[i] += self.damp_c * (hp - self.damp[i]);
            if self.damp[i].abs() < 1e-24 {
                self.damp[i] = 0.0;
            }
            y[i] = self.damp[i] * self.decay[i];
        }

        // 4x4 orthogonal Walsh-Hadamard feedback matrix
        let m0 = 0.5 * (y[0] + y[1] + y[2] + y[3]);
        let m1 = 0.5 * (y[0] - y[1] + y[2] - y[3]);
        let m2 = 0.5 * (y[0] + y[1] - y[2] - y[3]);
        let m3 = 0.5 * (y[0] - y[1] - y[2] + y[3]);

        let next = [
            m0 + 0.55 * in_l,
            m1 + 0.55 * in_r,
            m2 - 0.55 * in_l,
            m3 - 0.55 * in_r,
        ];
        for i in 0..4 {
            let v = next[i].clamp(-8.0, 8.0);
            self.lines[i][self.cursor[i]] = if v.abs() < 1e-24 { 0.0 } else { v };
            self.cursor[i] += 1;
            if self.cursor[i] == self.lines[i].len() {
                self.cursor[i] = 0;
            }
        }

        let rev_l = 0.45 * (y[0] + y[2]) + 0.20 * (y[1] - y[3]);
        let rev_r = 0.45 * (y[1] + y[3]) + 0.20 * (y[2] - y[0]);
        sample[0] += (self.wet * rev_l) as f32;
        sample[1] += (self.wet * rev_r) as f32;
    }
}

struct LiveTrackEngine {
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
    reverb_fx: Option<TrackReverb>,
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

impl LiveTrackEngine {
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
            reverb_fx: (track.reverb > 0.0).then(|| {
                let damp_hz = 2_600.0 + 3_400.0 * f64::from(track.instrument.tone);
                TrackReverb::new(rate, track.reverb, damp_hz)
            }),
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

    fn gain_lane(&self) -> &[(usize, f32)] {
        &self.gain_lane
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
            if let Some(reverb_fx) = &mut self.reverb_fx {
                reverb_fx.process(sample);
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
// Score Event Commit (MIDI Non-Overlap Guarantee + Smooth Automation Ramps)
// ============================================================================

#[inline]
fn target_slot(target: ControlTarget) -> usize {
    match target {
        ControlTarget::Tone => 0,
        ControlTarget::Motion => 1,
        ControlTarget::Gain => 2,
    }
}

#[inline]
fn midi_rounded_key(pitch: Pitch) -> u8 {
    (f32::from(pitch.midi) + f32::from(pitch.cents) / 100.0)
        .round()
        .clamp(0.0, 127.0) as u8
}

/// Commits one beat's `BeatNoteEvent`s and `BeatAutoEvent`s into `score`, guaranteeing:
/// 1. Monotonic ticks and strict `tick + duration <= total_ticks`.
/// 2. Zero overlapping active MIDI notes on the same `(track, midi)` or rounded MIDI key
///    (earlier active note is shortened to end cleanly `>= 1` tick before the new onset).
/// 3. Smooth click-free ramps and strictly increasing per-target automation ticks.
fn commit_beat_events(
    score: &mut Score,
    beat_tick: u32,
    total_ticks: u32,
    tone_cap: f32,
    ensemble: EnsembleStyle,
    notes: &[BeatNoteEvent],
    automation: &[BeatAutoEvent],
    last_auto_val: &mut [[Option<f32>; 3]; BAND_TRACK_COUNT],
) {
    // 1. Group and sort beat notes by track
    let mut by_track: [Vec<Note>; BAND_TRACK_COUNT] = std::array::from_fn(|_| Vec::new());
    for ev in notes {
        let abs_tick = beat_tick.saturating_add(ev.tick_offset.min(PPQ - 1));
        if abs_tick >= total_ticks || ev.duration == 0 {
            continue;
        }
        let dur = ev.duration.min(total_ticks - abs_tick);
        if dur == 0 {
            continue;
        }
        by_track[ev.track.index()].push(Note {
            tick: abs_tick,
            duration: dur,
            pitch: Pitch {
                midi: ev.midi.min(127),
                cents: ev.cents.clamp(-1200, 1200),
            },
            velocity: ev.velocity.clamp(1, 127),
            glide_cents: ev.glide_cents.clamp(-2400, 2400),
            glide_ms: ev.glide_ms.min(5000),
        });
    }

    for (ti, incoming) in by_track.iter_mut().enumerate() {
        if incoming.is_empty() {
            continue;
        }
        incoming.sort_by_key(|n| (n.tick, n.pitch.midi, midi_rounded_key(n.pitch)));
        let track_notes = &mut score.tracks[ti].notes;

        for mut note in incoming.drain(..) {
            if let Some(last) = track_notes.last() {
                if note.tick < last.tick {
                    note.tick = last.tick;
                }
            }
            if note.tick >= total_ticks {
                continue;
            }
            note.duration = note.duration.min(total_ticks - note.tick);
            if note.duration == 0 {
                continue;
            }

            let new_midi = note.pitch.midi;
            let new_rounded = midi_rounded_key(note.pitch);

            // Check any earlier active notes on the same track + same pitch (raw OR MIDI-rounded)
            let mut merged_same_tick = false;
            for prev in track_notes.iter_mut().rev() {
                let prev_end = prev.tick + prev.duration;
                let same_key =
                    prev.pitch.midi == new_midi || midi_rounded_key(prev.pitch) == new_rounded;
                if same_key {
                    if prev.tick == note.tick {
                        // Coincident onset on same key: keep the stronger note
                        if note.velocity > prev.velocity {
                            *prev = note;
                        }
                        merged_same_tick = true;
                        break;
                    } else if prev_end >= note.tick {
                        // Trim earlier active note to end cleanly >= 1 tick before new onset
                        let gap = note.tick - prev.tick;
                        let target_dur = if gap >= 2 { gap - 1 } else { 1 };
                        prev.duration = target_dur.max(1);
                    }
                }
                // Earlier notes starting > 16 beats ago cannot still be active
                if note.tick.saturating_sub(prev.tick) > 16 * PPQ {
                    break;
                }
            }

            if !merged_same_tick {
                track_notes.push(note);
            }
        }
    }

    // 2. Group and commit smooth, strictly monotonic automation per track
    let mut auto_by_track: [Vec<ControlPoint>; BAND_TRACK_COUNT] =
        std::array::from_fn(|_| Vec::new());
    for ev in automation {
        let abs_tick = beat_tick.saturating_add(ev.tick_offset.min(PPQ - 1));
        if abs_tick > total_ticks {
            continue;
        }
        let mut val = if ev.value.is_finite() {
            ev.value.clamp(0.0, 1.0)
        } else {
            0.5
        };
        if ev.target == ControlTarget::Tone {
            let cap = match (ensemble, ev.track) {
                (EnsembleStyle::IronChoir, BandTrack::GlassPad) => tone_cap.min(0.54),
                (EnsembleStyle::NeonBounce, BandTrack::VoxLead) => tone_cap.min(0.68),
                (EnsembleStyle::GlassQuartet, BandTrack::SparkPluck) => tone_cap.min(0.48),
                _ => tone_cap,
            };
            val = val.min(cap);
        }
        auto_by_track[ev.track.index()].push(ControlPoint {
            tick: abs_tick,
            target: ev.target,
            value: val,
        });
    }

    for (ti, raw_pts) in auto_by_track.iter_mut().enumerate() {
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
            if beat_tick > 0 && !anchored[slot] {
                anchored[slot] = true;
                if let Some(prev_v) = last_auto_val[ti][slot] {
                    if pt.tick == beat_tick && (pt.value - prev_v).abs() > 1e-4 {
                        smoothed.push(ControlPoint {
                            tick: beat_tick,
                            target: pt.target,
                            value: prev_v,
                        });
                        // Crisp 36-tick snap on Vacuum mute/restore; smooth 160-tick glide otherwise
                        let ramp = if slot == 2 && (prev_v < 0.05 || pt.value < 0.05) {
                            36
                        } else {
                            160
                        };
                        let ramp_tick = (beat_tick + ramp).min(total_ticks);
                        if ramp_tick > beat_tick {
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

        let track_auto = &mut score.tracks[ti].automation;
        let mut last_global_tick = track_auto.last().map_or(0, |p| p.tick);
        let mut last_target_tick: [Option<u32>; 3] = [None; 3];
        for p in track_auto.iter() {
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
                last_auto_val[ti][slot] = Some(pt.value);
                track_auto.push(pt);
            }
        }
    }
}

// ============================================================================
// Strictly Causal AFG-01 Round 3 Silky Vocal-Ghost Synthesis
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

/// Renders a single strictly-causal silky vocal-ghost slice with smooth cosine bloom
/// attack (`~65 ms`) and release (`~190 ms`) into `out`.
#[allow(clippy::too_many_arguments)]
fn render_silky_hook_slice(
    src_sub: &[Stereo],
    source_hz: f32,
    target_hz: f32,
    dest_start: usize,
    dest_frames: usize,
    pan_pos: f32,
    level: f32,
    scoop_semitones: f32,
    rate: u32,
    attack_s: f32,
    release_s: f32,
    out: &mut [Stereo],
) -> Result<usize> {
    if src_sub.len() < 4 || dest_frames < 4 || dest_start + dest_frames > out.len() {
        return Ok(0);
    }
    let src_len = src_sub.len();
    let mut scratch = vec![[0.0_f32; 2]; src_len + dest_frames];
    let local = HookSlice {
        source_start: 0,
        source_end: src_len,
        source_hz,
        dest_start: src_len,
        dest_frames,
        target_hz,
        pan: pan_pos.clamp(-1.0, 1.0),
        level: level.max(0.0),
        scoop_semitones,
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
        let dst = &mut out[dest_start + k];
        dst[0] += s[0] * env;
        dst[1] += s[1] * env;
    }
    Ok(rendered)
}

/// Strictly causal streaming vocal-ghost processor:
/// 180 Hz 1-pole HPF + style-matched 2-pole Butterworth warmth LPF +
/// dotted-eighth stereo whisper delay (`wet=0.24, fb=0.28, damp=2.4 kHz`).
struct VocalGhostFx {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    hpf_c: f64,
    damp_c: f64,
    ring_l: Vec<f64>,
    ring_r: Vec<f64>,
    cur_l: usize,
    cur_r: usize,
    hp_lp: [f64; 2],
    x1: [f64; 2],
    x2: [f64; 2],
    y1: [f64; 2],
    y2: [f64; 2],
    fb_lp: [f64; 2],
}

impl VocalGhostFx {
    fn new(rate: u32, lpf_hz: f64, dotted_eighth_frames: usize) -> Self {
        let sr = f64::from(rate);
        let fc = lpf_hz.min(0.42 * sr);
        let w0 = std::f64::consts::TAU * fc / sr;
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

        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            hpf_c,
            damp_c,
            ring_l: vec![0.0_f64; d_l],
            ring_r: vec![0.0_f64; d_r],
            cur_l: 0,
            cur_r: 0,
            hp_lp: [0.0; 2],
            x1: [0.0; 2],
            x2: [0.0; 2],
            y1: [0.0; 2],
            y2: [0.0; 2],
            fb_lp: [0.0; 2],
        }
    }

    fn process_block(&mut self, input: &[Stereo], out: &mut [Stereo]) {
        const WET: f64 = 0.24;
        const FB: f64 = 0.28;
        let d_l = self.ring_l.len();
        let d_r = self.ring_r.len();

        for (inp, dst) in input.iter().zip(out.iter_mut()) {
            let mut filtered = [0.0_f64; 2];
            for ch in 0..2 {
                let x_raw = if inp[ch].is_finite() {
                    f64::from(inp[ch])
                } else {
                    0.0
                };
                self.hp_lp[ch] += self.hpf_c * (x_raw - self.hp_lp[ch]);
                let x = x_raw - self.hp_lp[ch];
                let y = self.b0 * x + self.b1 * self.x1[ch] + self.b2 * self.x2[ch]
                    - self.a1 * self.y1[ch]
                    - self.a2 * self.y2[ch];
                self.x2[ch] = self.x1[ch];
                self.x1[ch] = x;
                self.y2[ch] = self.y1[ch];
                self.y1[ch] = if y.abs() < 1e-24 { 0.0 } else { y };
                filtered[ch] = self.y1[ch];
            }

            let tap_l = self.ring_l[self.cur_l];
            let tap_r = self.ring_r[self.cur_r];
            self.fb_lp[0] += self.damp_c * (tap_l - self.fb_lp[0]);
            self.fb_lp[1] += self.damp_c * (tap_r - self.fb_lp[1]);
            let next_l = filtered[0] + FB * self.fb_lp[1];
            let next_r = filtered[1] + FB * self.fb_lp[0];
            self.ring_l[self.cur_l] = if next_l.abs() < 1e-24 { 0.0 } else { next_l };
            self.ring_r[self.cur_r] = if next_r.abs() < 1e-24 { 0.0 } else { next_r };
            self.cur_l += 1;
            if self.cur_l == d_l {
                self.cur_l = 0;
            }
            self.cur_r += 1;
            if self.cur_r == d_r {
                self.cur_r = 0;
            }

            let out_l = filtered[0] + WET * self.fb_lp[0];
            let out_r = filtered[1] + WET * self.fb_lp[1];
            const CEIL: f64 = 0.44;
            dst[0] = (CEIL * (out_l / CEIL).tanh()) as f32;
            dst[1] = (CEIL * (out_r / CEIL).tanh()) as f32;
        }
    }
}

/// Strictly causally synthesizes one `GhostTrigger` into `ghost_raw_buf` reading ONLY from
/// frames strictly `< beat_start`. Returns `(clouds_added, grains_added, slices_added)`.
#[allow(clippy::too_many_arguments)]
fn synthesize_ghost_trigger(
    trigger: &GhostTrigger,
    beat_start: usize,
    musical_frames: usize,
    root_midi: u8,
    score: &Score,
    opts: &CrosstalkOptions,
    spec: &EnsembleSpec,
    track_stems: &[Vec<Stereo>],
    chamber_stem: &[Stereo],
    ghost_raw_buf: &mut [Stereo],
    trigger_idx: usize,
) -> Result<(usize, usize, usize)> {
    if beat_start < 1024 || beat_start + 128 >= musical_frames {
        return Ok((0, 0, 0));
    }

    let rate = opts.rate;
    let lookback_frames = (rate as usize * 12).min(beat_start);
    let past_start = beat_start - lookback_frames;
    let past_len = lookback_frames;

    // Breathy vocal + silky glass pad + subtle wall + chamber past pool (strictly < beat_start)
    let vox_stem = &track_stems[BandTrack::VoxLead.index()];
    let pad_stem = &track_stems[BandTrack::GlassPad.index()];
    let wall_stem = &track_stems[BandTrack::GlassWall.index()];
    let mut ghost_src = vec![[0.0_f32; 2]; past_len];
    for i in 0..past_len {
        let idx = past_start + i;
        ghost_src[i][0] = 0.68 * vox_stem[idx][0]
            + 0.34 * pad_stem[idx][0]
            + 0.16 * wall_stem[idx][0]
            + 0.24 * chamber_stem[idx][0];
        ghost_src[i][1] = 0.68 * vox_stem[idx][1]
            + 0.34 * pad_stem[idx][1]
            + 0.16 * wall_stem[idx][1]
            + 0.24 * chamber_stem[idx][1];
    }

    let win_frames = ((1.35 * rate as f32) as usize)
        .min(past_len / 2)
        .max(512)
        .min(past_len);
    let (loc_s0, loc_s1) = sampler::find_richest_sustain(&ghost_src, 0, past_len, win_frames)
        .unwrap_or((past_len.saturating_sub(win_frames), past_len));

    let global_src_end = past_start + loc_s1;
    require(
        global_src_end <= beat_start,
        "causal violation: ghost source_end exceeded beat_start",
    )?;

    // Strictly causal normalization of the extracted past sustain pool (AFG-01 Round 3 recipe)
    normalize_causal_slice(&mut ghost_src, loc_s0, loc_s1, 0.16, 0.42);
    let src_sub = &ghost_src[loc_s0..loc_s1];

    // Measure source pitch cleanly and fold into natural vocal register
    let src_obs = desk::analyze_tail_spectrum(src_sub, rate, &[], 110.0, 1400.0);
    let ideal_hz = Pitch {
        midi: (root_midi.saturating_add(14)).min(96),
        cents: 0,
    }
    .hz();
    let mut source_hz = src_obs
        .peaks
        .first()
        .map_or(ideal_hz, |p| p.hz.clamp(110.0, 1400.0));
    while source_hz > ideal_hz * 2.0 {
        source_hz *= 0.5;
    }
    while source_hz < ideal_hz * 0.52 {
        source_hz *= 2.0;
    }

    let start_tick = trigger.beat * PPQ;
    let dur_ticks = (trigger.duration_beats * PPQ as f32)
        .round()
        .max((PPQ / 2) as f32) as u32;
    let end_tick = (start_tick + dur_ticks).min(score.total_ticks());
    let dest_end = score.frame(end_tick, rate).min(musical_frames);
    if dest_end <= beat_start + 64 {
        return Ok((0, 0, 0));
    }
    let dest_len = dest_end - beat_start;

    let target_hz = Pitch {
        midi: trigger.target_midi.clamp(36, 96),
        cents: trigger.target_cents.clamp(-50, 50),
    }
    .hz();
    let style_gain = spec.ghost_gain;

    let mut clouds_added = 0usize;
    let mut grains_added = 0usize;
    let mut slices_added = 0usize;

    if trigger.is_cloud {
        // Shimmering causal granular cloud + soft melodic vocal-ghost veil
        let src_len = src_sub.len();
        let mut cloud_scratch = vec![[0.0_f32; 2]; src_len + dest_len];
        let pc_diff = (i32::from(trigger.target_midi) - i32::from(root_midi)).rem_euclid(12);
        let shift_st = if pc_diff > 6 {
            (pc_diff - 12) as f32
        } else {
            pc_diff as f32
        } * 0.25;
        let region = CloudRegion {
            source_start: 0,
            source_end: src_len,
            dest_start: src_len,
            dest_end: src_len + dest_len,
            shift_semitones: shift_st.clamp(-3.0, 4.0),
            weirdness: opts.weirdness,
            intensity: (0.48 + 0.34 * trigger.intensity) * style_gain,
            before_drop: false,
        };
        let grains = sampler::render_causal_clouds(
            src_sub,
            &[region],
            rate,
            derive(opts.seed, &[0x4748_4f53_5443_4c44, trigger_idx as u64]),
            &mut cloud_scratch,
        )?;
        for (i, s) in cloud_scratch[src_len..].iter().enumerate() {
            ghost_raw_buf[beat_start + i][0] += s[0];
            ghost_raw_buf[beat_start + i][1] += s[1];
        }
        clouds_added += 1;
        grains_added += grains;

        // Soft sustained vocal-ghost bloom floating inside the cloud
        let veil_start = beat_start + (dest_len / 5);
        let veil_len = dest_len.saturating_sub(dest_len / 5);
        if veil_len >= 64 && veil_start + veil_len <= musical_frames {
            slices_added += render_silky_hook_slice(
                src_sub,
                source_hz,
                target_hz,
                veil_start,
                veil_len,
                trigger.pan,
                0.56 * trigger.intensity * style_gain,
                -0.55,
                rate,
                0.072,
                0.210,
                ghost_raw_buf,
            )?;
        }
    } else {
        // Primary silky vocal-ghost bloom (~65 ms attack, ~190 ms release)
        slices_added += render_silky_hook_slice(
            src_sub,
            source_hz,
            target_hz,
            beat_start,
            dest_len,
            trigger.pan,
            0.96 * trigger.intensity * style_gain,
            -0.65,
            rate,
            0.065,
            0.190,
            ghost_raw_buf,
        )?;

        // Subtle answering ghost echo 1.25 beats later on opposite side for lush stereo bloom
        let echo_tick = start_tick + PPQ + PPQ / 4;
        let echo_end_tick = (echo_tick + PPQ + PPQ / 2).min(score.total_ticks());
        let echo_start = score.frame(echo_tick, rate);
        let echo_end = score.frame(echo_end_tick, rate).min(musical_frames);
        if echo_start >= beat_start && echo_end > echo_start + 128 {
            let lift = if trigger.target_midi < 76 { 7 } else { 0 };
            let echo_hz = Pitch {
                midi: (trigger.target_midi.saturating_add(lift)).min(96),
                cents: trigger.target_cents.clamp(-50, 50),
            }
            .hz();
            slices_added += render_silky_hook_slice(
                src_sub,
                source_hz,
                echo_hz,
                echo_start,
                echo_end - echo_start,
                (-trigger.pan * 0.85).clamp(-0.62, 0.62),
                0.62 * trigger.intensity * style_gain,
                0.35,
                rate,
                0.068,
                0.200,
                ghost_raw_buf,
            )?;
        }
    }

    Ok((clouds_added, grains_added, slices_added))
}

// ============================================================================
// Emergent Sections Builder & Static Mix Bypass
// ============================================================================

fn build_sections_from_regimes(bars: u32, regime_sequence: &[(u32, GrooveRegime)]) -> Vec<Section> {
    let coda_bar = bars.saturating_sub(2);
    let regime_at = |beat: u32| -> GrooveRegime {
        let mut cur = GrooveRegime::Stillness;
        for &(b, reg) in regime_sequence {
            if b <= beat {
                cur = reg;
            } else {
                break;
            }
        }
        cur
    };

    let mut seen_full_groove = false;
    let mut seen_peak = false;
    let mut bar_kinds: Vec<SectionKind> = Vec::with_capacity(bars as usize);

    for bar in 0..bars {
        if bar >= coda_bar {
            bar_kinds.push(SectionKind::Coda);
            continue;
        }
        let b0 = bar * 4;
        let mut reg = regime_at(b0);
        if reg == GrooveRegime::Vacuum {
            let b2 = b0 + 2;
            let later = regime_at(b2);
            if later != GrooveRegime::Vacuum {
                reg = later;
            }
        }
        let kind = match reg {
            GrooveRegime::Stillness => {
                if !seen_full_groove {
                    SectionKind::Intro
                } else {
                    SectionKind::Break
                }
            }
            GrooveRegime::MicroPulse => {
                if !seen_full_groove && bar == 0 {
                    SectionKind::Intro
                } else {
                    SectionKind::Build
                }
            }
            GrooveRegime::HalftimeCavern => {
                seen_full_groove = true;
                if seen_peak {
                    SectionKind::Return
                } else {
                    SectionKind::Theme
                }
            }
            GrooveRegime::SyncopatedBounce | GrooveRegime::PolyrhythmicDrive => {
                seen_full_groove = true;
                seen_peak = true;
                SectionKind::Peak
            }
            GrooveRegime::Vacuum => SectionKind::Break,
        };
        bar_kinds.push(kind);
    }

    let mut sections: Vec<Section> = Vec::new();
    for (bar, kind) in bar_kinds.into_iter().enumerate() {
        let bar_u32 = bar as u32;
        if let Some(last) = sections.last_mut() {
            if last.kind == kind {
                last.bars += 1;
                continue;
            }
        }
        sections.push(Section {
            start_bar: bar_u32,
            bars: 1,
            kind,
        });
    }
    sections
}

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
        master_sq +=
            0.5 * (f64::from(s[0]) * f64::from(s[0]) + f64::from(s[1]) * f64::from(s[1]));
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
// Main Beat-by-Beat Causal Closed-Loop Generator
// ============================================================================

/// Composes and renders a full BangerLab AFG-02 (Crosstalk) bundle beat-by-beat with true
/// causal audio-to-score feedback, silky vocal-ghost self-sampling, 3D Acoustic World +
/// Autonomous Spectral Mixing Desk mastering, and verified WAV/MIDI/JSON export.
pub fn generate_bundle(opts: &CrosstalkOptions, out: &Path) -> Result<CrosstalkTrace> {
    generate_with_band(opts, out, &BandFeatures::default(), None)
}

/// Optionally read prior motifs and adapt the band inside the causal beat loop.
pub fn generate_with_band(
    opts: &CrosstalkOptions,
    out: &Path,
    features: &BandFeatures,
    memory: Option<&crate::civilization::Civilization>,
) -> Result<CrosstalkTrace> {
    opts.validate()?;
    features.validate()?;
    let voice_seed = features.voice_seed;
    let rate = opts.rate;
    let spec = ensemble_spec(opts.ensemble);

    let mut root_rng = Rng::new(derive(opts.seed, &[0x4352_4f53_5354_524f]));
    let root_midi = opts
        .root
        .unwrap_or(spec.root_pool[root_rng.index(spec.root_pool.len())]);

    let band_cfg = BandConfig {
        seed: opts.seed,
        bars: opts.bars,
        root_midi,
        style: opts.ensemble,
        competition: opts.competition,
        listen_coupling: opts.listen_coupling,
        weirdness: opts.weirdness,
        density: opts.density,
    };
    let mut ecology = BandEcology::new(band_cfg)?;
    let mut performance = live::Performance::new(opts, features, memory, &mut ecology, root_midi)?;
    let tempo_bpm = ecology.tempo_bpm();
    let tempo_us = (60_000_000.0 / tempo_bpm).round() as u32;

    let mut genre: Genre = music::blend(spec.genre_spec, None)?;
    genre.bpm = tempo_bpm;
    genre.space = opts.space;

    let mut tracks = build_ensemble_tracks(opts);
    if let Some(seed) = voice_seed {
        music::voices::randomize(&mut tracks, seed);
    }

    let mut score = Score {
        schema: 2,
        seed: opts.seed,
        bars: opts.bars,
        tempo_us,
        meter: [4, 4],
        timing: Vec::new(),
        genre,
        creativity: opts.weirdness,
        root_midi,
        motif: vec![0, 3, 7, 10, 14],
        phrases: Vec::new(),
        sections: vec![Section {
            start_bar: 0,
            bars: opts.bars,
            kind: SectionKind::Theme,
        }],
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

    let total_beats = opts.bars * 4;
    let total_ticks = opts.bars * BAR;
    let musical_frames = score.frame(total_ticks, rate);
    let total_frames = musical_frames + rate as usize * TAIL_SECONDS;

    // Continuous DSP engines spanning all beats + 6-second release tail
    let mut live_tracks: Vec<LiveTrackEngine> = score
        .tracks
        .iter()
        .map(|tr| LiveTrackEngine::new(tr, &score, rate))
        .collect();

    let chamber_weirdness =
        (0.06 + 0.94 * opts.weirdness * opts.weirdness.sqrt()).clamp(0.06, 0.99);
    let init_chamber_root_hz = f64::from(
        Pitch {
            midi: root_midi.saturating_sub(12).max(24),
            cents: 0,
        }
        .hz(),
    )
    .clamp(45.0, 165.0);
    let mut chamber = ModalChamber::new(
        rate,
        init_chamber_root_hz,
        chamber_weirdness,
        derive(opts.seed, &[0x4352_5443_4841_4d42]),
    );
    let chamber_gain = (2.8 + 1.8 * opts.weirdness) * opts.chamber;

    let mut beat_listener = BeatListener::new(rate);
    let dot8_frames = score.frame(PPQ * 3 / 4, rate);
    let mut ghost_fx = VocalGhostFx::new(rate, spec.ghost_lpf_hz, dot8_frames);

    // Aligned full-length stem buffers (14 tracks + chamber + ghost)
    let mut track_stems: Vec<Vec<Stereo>> = (0..BAND_TRACK_COUNT)
        .map(|_| vec![[0.0_f32; 2]; total_frames])
        .collect();
    let mut chamber_stem = vec![[0.0_f32; 2]; total_frames];
    let mut ghost_raw_buf = vec![[0.0_f32; 2]; total_frames];
    let mut ghost_stem = vec![[0.0_f32; 2]; total_frames];

    // Causal state carried beat-to-beat
    let mut kicks: Vec<usize> = Vec::new();
    let mut last_auto_val: [[Option<f32>; 3]; BAND_TRACK_COUNT] = [[None; 3]; BAND_TRACK_COUNT];
    let mut last_obs = BeatObservation {
        sub_rms: 0.0,
        low_mid_rms: 0.0,
        mid_rms: 0.0,
        high_rms: 0.0,
        spectral_flux: 0.0,
        space_openness: 1.0,
        musician_rms: [0.0; ACTIVE_MUSICIANS],
        chamber_peak_hz: None,
        chamber_peak_midi: None,
        chamber_peak_cents: 0,
        chamber_prominence_db: 0.0,
    };

    let mut beat_traces: Vec<BeatTrace> = Vec::with_capacity(total_beats as usize);
    let mut total_ghost_clouds = 0usize;
    let mut total_ghost_grains = 0usize;
    let mut total_ghost_slices = 0usize;
    let mut ghost_trigger_counter = 0usize;

    const CHAMBER_SENDS: [(BandTrack, f32); 7] = [
        (BandTrack::VoxLead, 1.45),
        (BandTrack::VoxTouch, 0.95),
        (BandTrack::GlassPad, 0.90),
        (BandTrack::GlassWall, 1.15),
        (BandTrack::GlassThread, 1.25),
        (BandTrack::SparkPluck, 1.35),
        (BandTrack::SparkOrbit, 1.15),
    ];

    // Reusable per-beat scratch buffers
    let max_beat_frames = score.frame(PPQ, rate) + 4;
    let mut chamber_in = Vec::with_capacity(max_beat_frames);
    let mut chamber_raw = Vec::with_capacity(max_beat_frames);
    let mut beat_mix = Vec::with_capacity(max_beat_frames);
    let mut musician_mix = Vec::with_capacity(max_beat_frames);
    let mut excluded_vox_hz: Vec<f32> = Vec::with_capacity(16);

    for beat in 0..total_beats {
        let beat_tick_start = beat * PPQ;
        let beat_tick_end = (beat + 1) * PPQ;
        let beat_start = score.frame(beat_tick_start, rate);
        let beat_end = score.frame(beat_tick_end, rate);
        let beat_len = beat_end - beat_start;

        // a) Strictly causal observation from previous beat's real rendered audio
        let obs_ref = (beat > 0 && opts.listen_coupling > 0.0).then_some(&last_obs);

        // b) Step competing band ecology
        let plan = if performance.enabled() {
            performance.plan(&mut ecology, opts, beat, obs_ref, &chamber)?
        } else {
            ecology.step_beat(beat, obs_ref)
        };

        // c) Commit beat notes (clamped + zero MIDI overlap) & smooth automation into score
        let prev_note_lens: [usize; BAND_TRACK_COUNT] =
            std::array::from_fn(|t| score.tracks[t].notes.len());
        let prev_auto_lens: [usize; BAND_TRACK_COUNT] =
            std::array::from_fn(|t| score.tracks[t].automation.len());

        commit_beat_events(
            &mut score,
            beat_tick_start,
            total_ticks,
            spec.tone_cap,
            opts.ensemble,
            &plan.notes,
            &plan.automation,
            &mut last_auto_val,
        );

        // d) Update score.harmony contiguously & retune ModalChamber gently on chord change
        if let Some(cs) = &plan.chord_change {
            if let Some(last) = score.harmony.last_mut() {
                if last.tick < beat_tick_start {
                    last.duration = beat_tick_start - last.tick;
                    score.harmony.push(Harmony {
                        tick: beat_tick_start,
                        duration: total_ticks - beat_tick_start,
                        root: cs.root_midi.min(127),
                        function: cs.label.clone(),
                        voicing: cs.voicing.map(|m| m.min(127)),
                    });
                } else {
                    last.root = cs.root_midi.min(127);
                    last.function = cs.label.clone();
                    last.voicing = cs.voicing.map(|m| m.min(127));
                }
            } else {
                score.harmony.push(Harmony {
                    tick: 0,
                    duration: total_ticks,
                    root: cs.root_midi.min(127),
                    function: cs.label.clone(),
                    voicing: cs.voicing.map(|m| m.min(127)),
                });
            }

            let next_root_hz = f64::from(
                Pitch {
                    midi: cs.root_midi.saturating_sub(12).max(24),
                    cents: 0,
                }
                .hz(),
            )
            .clamp(45.0, 165.0);
            let accent_hz = if opts.listen_coupling > 0.0 {
                last_obs.chamber_peak_hz.map(|hz| {
                    let base_hz = f64::from(hz);
                    if opts.weirdness >= 0.68 {
                        base_hz * std::f64::consts::SQRT_2
                    } else {
                        base_hz
                    }
                })
            } else {
                None
            };
            chamber.retune_gently(next_root_hz, accent_hz, chamber_weirdness);
        }

        // Update kick onset list for sidechain ducking
        let mut new_kicks = false;
        for ti in [BandTrack::PulseKick.index(), BandTrack::FloorSub.index()] {
            for note in &score.tracks[ti].notes[prev_note_lens[ti]..] {
                kicks.push(score.frame(note.tick, rate));
                new_kicks = true;
            }
        }
        if new_kicks {
            kicks.sort_unstable();
            kicks.dedup();
        }

        // e) Synthesize exact frame span [beat_start, beat_end) continuously across all 14 tracks
        for t in 0..BAND_TRACK_COUNT {
            live_tracks[t].ingest_events(&score, t, prev_note_lens[t], prev_auto_lens[t]);
            live_tracks[t].process_span(
                beat_start,
                &mut track_stems[t][beat_start..beat_end],
                &kicks,
            );
        }

        let gain_lanes: [&[(usize, f32)]; BAND_TRACK_COUNT] =
            std::array::from_fn(|t| live_tracks[t].gain_lane());
        performance.replies(
            &score,
            &prev_note_lens,
            &gain_lanes,
            &mut track_stems,
            beat_start,
            beat_end,
        )?;

        // Feed melodic/harmonic tracks into continuous ModalChamber
        chamber_in.clear();
        chamber_in.resize(beat_len, [0.0_f32; 2]);
        for (bt, send) in CHAMBER_SENDS {
            let src = &track_stems[bt.index()][beat_start..beat_end];
            for (dst, &[l, r]) in chamber_in.iter_mut().zip(src.iter()) {
                dst[0] += l * send;
                dst[1] += r * send;
            }
        }
        chamber_raw.clear();
        chamber_raw.resize(beat_len, [0.0_f32; 2]);
        chamber.process_block(&chamber_in, &mut chamber_raw);
        for (dst, &[l, r]) in chamber_stem[beat_start..beat_end]
            .iter_mut()
            .zip(chamber_raw.iter())
        {
            dst[0] = l * chamber_gain;
            dst[1] = r * chamber_gain;
        }

        // f) Measure real per-musician stem RMS, sum dry mix, and observe via BeatListener!
        let mut musician_rms = [0.0_f32; ACTIVE_MUSICIANS];
        let musician_groups: [(MusicianId, &[BandTrack]); ACTIVE_MUSICIANS] = [
            (MusicianId::Vox, &[BandTrack::VoxLead, BandTrack::VoxTouch]),
            (
                MusicianId::Glass,
                &[
                    BandTrack::GlassPad,
                    BandTrack::GlassWall,
                    BandTrack::GlassThread,
                ],
            ),
            (
                MusicianId::Spark,
                &[BandTrack::SparkPluck, BandTrack::SparkOrbit],
            ),
            (
                MusicianId::Floor,
                &[BandTrack::FloorBass, BandTrack::FloorSub],
            ),
            (
                MusicianId::Pulse,
                &[
                    BandTrack::PulseKick,
                    BandTrack::PulseSnare,
                    BandTrack::PulseHat,
                ],
            ),
        ];
        for (mid, group) in musician_groups {
            musician_mix.clear();
            musician_mix.resize(beat_len, [0.0_f32; 2]);
            for &bt in group {
                let src = &track_stems[bt.index()][beat_start..beat_end];
                for (dst, &[l, r]) in musician_mix.iter_mut().zip(src.iter()) {
                    dst[0] += l;
                    dst[1] += r;
                }
            }
            musician_rms[mid.index()] = BeatListener::measure_rms(&musician_mix);
        }

        beat_mix.clear();
        beat_mix.resize(beat_len, [0.0_f32; 2]);
        for stem in &track_stems {
            for (dst, &[l, r]) in beat_mix.iter_mut().zip(stem[beat_start..beat_end].iter()) {
                dst[0] += l;
                dst[1] += r;
            }
        }
        beat_listener.push_mix(&beat_mix);
        beat_listener.push_chamber(&chamber_stem[beat_start..beat_end]);

        // Exclude active VoxLead fundamentals so chamber discovery finds true emergent overtones
        excluded_vox_hz.clear();
        for note in score.tracks[BandTrack::VoxLead.index()].notes.iter().rev() {
            let n_end = note.tick + note.duration;
            if n_end > beat_tick_start && note.tick < beat_tick_end {
                excluded_vox_hz.push(note.pitch.hz());
            }
            if beat_tick_start.saturating_sub(note.tick) > 8 * PPQ {
                break;
            }
        }

        let metrics = beat_listener.observe(&excluded_vox_hz);
        let (chamber_peak_hz, chamber_peak_midi, chamber_peak_cents, chamber_prominence_db) =
            match metrics.top_chamber_peak {
                Some(p) => (Some(p.hz), Some(p.midi), p.cents, p.prominence_db),
                None => (None, None, 0, 0.0),
            };
        last_obs = BeatObservation {
            sub_rms: metrics.sub_rms,
            low_mid_rms: metrics.low_mid_rms,
            mid_rms: metrics.mid_rms,
            high_rms: metrics.high_rms,
            spectral_flux: metrics.spectral_flux,
            space_openness: metrics.space_openness,
            musician_rms,
            chamber_peak_hz,
            chamber_peak_midi,
            chamber_peak_cents,
            chamber_prominence_db,
        };

        // g) Strictly causal silky vocal-ghost synthesis for every GhostTrigger
        for gt in &plan.ghost_triggers {
            let (c, g, s) = synthesize_ghost_trigger(
                gt,
                beat_start,
                musical_frames,
                root_midi,
                &score,
                opts,
                &spec,
                &track_stems,
                &chamber_stem,
                &mut ghost_raw_buf,
                ghost_trigger_counter,
            )?;
            total_ghost_clouds += c;
            total_ghost_grains += g;
            total_ghost_slices += s;
            ghost_trigger_counter += 1;
        }
        ghost_fx.process_block(
            &ghost_raw_buf[beat_start..beat_end],
            &mut ghost_stem[beat_start..beat_end],
        );

        beat_traces.push(plan.trace);
    }

    // ---- Render 6-second continuous release tail ([musical_frames, total_frames)) ----
    let tail_len = total_frames - musical_frames;
    for t in 0..BAND_TRACK_COUNT {
        live_tracks[t].process_span(
            musical_frames,
            &mut track_stems[t][musical_frames..total_frames],
            &kicks,
        );
    }
    let gain_lanes: [&[(usize, f32)]; BAND_TRACK_COUNT] =
        std::array::from_fn(|t| live_tracks[t].gain_lane());
    performance.tail(&gain_lanes, &mut track_stems, musical_frames, total_frames)?;
    let mut tail_chamber_in = vec![[0.0_f32; 2]; tail_len];
    for (bt, send) in CHAMBER_SENDS {
        let src = &track_stems[bt.index()][musical_frames..total_frames];
        for (dst, &[l, r]) in tail_chamber_in.iter_mut().zip(src.iter()) {
            dst[0] += l * send;
            dst[1] += r * send;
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
    ghost_fx.process_block(
        &ghost_raw_buf[musical_frames..total_frames],
        &mut ghost_stem[musical_frames..total_frames],
    );

    // Populate emergent bar-aligned sections from BandSummary::regime_sequence and validate score
    let summary = ecology.summary();
    score.sections = build_sections_from_regimes(opts.bars, &summary.regime_sequence);
    score.validate()?;

    // ---- Assemble all 16 stems, apply 0.1s linear fade to [0.0, 0.0], compute canonical raw.wav ----
    let mut all_stems: Vec<Vec<Stereo>> = track_stems;
    all_stems.push(chamber_stem);
    all_stems.push(ghost_stem);

    let mut all_names: Vec<String> = score.tracks.iter().map(|t| t.name.clone()).collect();
    all_names.push("chamber".into());
    all_names.push("ghost".into());

    let mut all_roles: Vec<TrackRole> = track_roles(opts.ensemble).to_vec();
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

    let self_sample = sampler::summarize_buffer(
        all_stems.last().expect("ghost stem"),
        total_ghost_clouds,
        total_ghost_grains,
        total_ghost_slices,
    )?;

    // ---- Mix master.wav via 3D Acoustic World + Autonomous Spectral Mixing Desk ----
    let effective_scatter = (opts.scatter * (0.45 + 0.85 * opts.weirdness)).clamp(0.0, 1.0);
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
            derive(opts.seed, &[0x4352_5444_4553_4b01]),
            &desk_opts,
        )?
    };

    // ---- Export verify-bundle.py-compliant bundle ----
    fs::create_dir_all(out)?;
    if performance.enabled() {
        save_json(&out.join("band-decisions.json"), &performance)?;
    }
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

    let trace = CrosstalkTrace {
        options: opts.clone(),
        tempo_bpm,
        root_midi,
        summary,
        beats: beat_traces,
        self_sample,
        desk: desk_report.clone(),
    };
    save_json(&out.join("crosstalk-trace.json"), &trace)?;
    save_json(&out.join("desk-report.json"), &desk_report)?;

    save_json(
        &out.join("manifest.json"),
        &CrosstalkManifest {
            schema: SCHEMA,
            engine: env!("CARGO_PKG_VERSION"),
            generator: "crosstalk",
            ensemble: opts.ensemble,
            seed: opts.seed,
            score: "score.json",
            midi: "score.mid",
            raw: "raw.wav",
            master: "master.wav",
            trace: "crosstalk-trace.json",
            desk_report: "desk-report.json",
            stems: stem_paths,
            midi_notes_rounded: midi_stats.rounded,
            midi_same_pitch_gates_trimmed: midi_stats.trimmed,
            render: CrosstalkRenderSummary {
                rate,
                frames: total_frames,
                raw_peak,
                master_peak: desk_report.master_peak,
            },
        },
    )?;

    Ok(trace)
}
