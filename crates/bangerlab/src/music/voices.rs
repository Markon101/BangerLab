//! Seeded preset choices. Randomness is resolved before playback and never
//! becomes a new instrument kind or a serialized ensemble style.
#![forbid(unsafe_code)]
use super::Track;
use crate::{
    dsp::{Instrument, Kind},
    rng::{derive, Rng},
    save_json, Result,
};
use std::path::Path;

const TRACK: u64 = u64::from_be_bytes(*b"voice.tr");
const SOLO: u64 = u64::from_be_bytes(*b"voice.so");
const BAND: u64 = u64::from_be_bytes(*b"ensemble");

pub const KINDS: [Kind; 33] = [
    Kind::Neural,
    Kind::Additive,
    Kind::Bass,
    Kind::Waveguide,
    Kind::Modal,
    Kind::Kick,
    Kind::Snare,
    Kind::Hat,
    Kind::Swell,
    Kind::Orbit,
    Kind::Formant,
    Kind::CrossPm,
    Kind::Crash,
    Kind::Riser,
    Kind::Cascade,
    Kind::Reese,
    Kind::PunchKick,
    Kind::CrispSnare,
    Kind::SpectralPad,
    Kind::WavePacket,
    Kind::AnalogBrass,
    Kind::PulseBass,
    Kind::GatedSnare,
    Kind::AirChoir,
    Kind::SubBoom,
    Kind::TunedDrop,
    Kind::Rumble,
    Kind::PipeOrgan,
    Kind::GrandPiano,
    Kind::FlueOrgan,
    Kind::ConcertGrand,
    Kind::HyperGlass,
    Kind::PrismPluck,
];

pub fn solo(seed: u64) -> Kind {
    KINDS[Rng::new(derive(seed, &[SOLO])).index(KINDS.len())]
}

pub fn ensemble(seed: u64) -> crate::band::EnsembleStyle {
    use crate::band::EnsembleStyle::*;
    let styles = [VelvetBand, NeonBounce, IronChoir, GlassQuartet];
    styles[Rng::new(derive(seed, &[BAND])).index(styles.len())]
}

// Each family supplies (native voice, approximate zero-based GM program).
// The streaming ensembles have no neural wavetable, so Neural is input-only.
fn family(kind: Kind) -> &'static [(Kind, u8)] {
    use Kind::*;
    match kind {
        Neural | AirChoir | Formant | ConcertGrand | FlueOrgan | PipeOrgan => &[
            (AirChoir, 54),
            (Formant, 53),
            (ConcertGrand, 0),
            (FlueOrgan, 19),
            (PipeOrgan, 19),
        ],
        SpectralPad | HyperGlass | AnalogBrass | Additive => &[
            (SpectralPad, 91),
            (HyperGlass, 89),
            (AnalogBrass, 62),
            (Additive, 92),
        ],
        PrismPluck | GrandPiano | Waveguide | Modal | CrossPm => &[
            (PrismPluck, 81),
            (GrandPiano, 0),
            (Waveguide, 12),
            (Modal, 9),
            (CrossPm, 80),
        ],
        Orbit | Cascade | WavePacket => &[(Orbit, 81), (Cascade, 88), (WavePacket, 99)],
        Bass | Reese | PulseBass => &[(Bass, 38), (Reese, 38), (PulseBass, 38)],
        Kick | PunchKick | Snare | CrispSnare | GatedSnare | Hat | Crash | Riser | Swell
        | SubBoom | TunedDrop | Rumble => &[],
    }
}

/// Replace eligible instruments once, in score order, preferring unused voices.
/// The track's own name keys its draw, independently of note generation.
pub fn randomize(tracks: &mut [Track], seed: u64) {
    let mut used = Vec::new();
    for track in tracks {
        let original = track.instrument.kind;
        let mut choices: Vec<_> = family(original)
            .iter()
            .copied()
            .filter(|&(kind, _)| kind != original)
            .collect();
        if choices.is_empty() {
            continue;
        }
        let count = |k: Kind| used.iter().filter(|&&v| v == k).count();
        let least = choices.iter().map(|&(kind, _)| count(kind)).min().unwrap();
        choices.retain(|&(kind, _)| count(kind) == least);
        let key = track
            .name
            .bytes()
            .fold(derive(seed, &[TRACK]), |key, byte| {
                derive(key, &[u64::from(byte)])
            });
        let (kind, program) = choices[Rng::new(key).index(choices.len())];
        track.instrument = Instrument::preset(kind);
        track.program = program;
        used.push(kind);
    }
}

/// Feedback renderers need the choice seed to regenerate decisions from audio.
pub(crate) fn save_selection(out: &Path, tracks: &[Track], seed: u64) -> Result<()> {
    let voices: Vec<_> = tracks
        .iter()
        .map(|t| (&t.name, t.instrument.kind))
        .collect();
    save_json(
        &out.join("voice-selection.json"),
        &serde_json::json!({
            "voice_seed": seed, "voices": voices,
        }),
    )
}
