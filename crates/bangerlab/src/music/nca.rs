//! A recurrent neural cellular automaton for melodic contour and accent.
use super::{atlas::Atlas, ComposeOptions, Composer, Harmony, Score, SectionKind};
use crate::{
    rng::{derive, Rng},
    Result,
};

const CELLS: usize = 16;
const UPDATES_PER_BAR: usize = 3;
const NCA_STATE_SEED: u64 = 0x4e43_412d_5354_4154;
const NCA_CUE_SEED: u64 = 0x4e43_412d_4355_4521;

type Cell = [f32; 4];
type Ring = [Cell; CELLS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nca {
    Carry,
    ResetSections,
}

fn initial_ring(seed: u64) -> Ring {
    let mut rng = Rng::new(derive(seed, &[NCA_STATE_SEED]));
    std::array::from_fn(|_| std::array::from_fn(|_| rng.signed() * 0.72))
}

/// Every cell executes the same neural rule against the previous ring.
/// Channels encode contour, accent, and two recurrent features.
fn step(previous: &Ring, cue: &[f32; CELLS], offset: usize, motion: f32, energy: f32) -> Ring {
    std::array::from_fn(|i| {
        let left = previous[(i + CELLS - 1) % CELLS];
        let right = previous[(i + 1) % CELLS];
        let x = previous[i];
        let mean: Cell = std::array::from_fn(|k| (left[k] + right[k]) * 0.5);
        let slope: Cell = std::array::from_fn(|k| (right[k] - left[k]) * 0.5);
        let impulse = cue[(i + offset) % CELLS];

        // Shared affine weights with a tanh activation and a residual update.
        let input = [
            0.58 * x[0]
                + 0.29 * mean[0]
                + 0.73 * x[3]
                + 0.33 * slope[1]
                + 0.32 * motion
                + 0.46 * impulse,
            0.60 * x[1] + 0.23 * mean[1] + 0.61 * x[0] + 0.28 * slope[2] + 0.16 * energy
                - 0.20 * impulse,
            0.57 * x[2] + 0.30 * mean[2] + 0.68 * x[1] - 0.22 * motion + 0.22 * impulse,
            0.57 * x[3] + 0.31 * mean[3] - 0.70 * x[2] + 0.30 * slope[0] + 0.31 * impulse,
        ];
        std::array::from_fn(|k| 0.73 * x[k] + 0.27 * input[k].tanh())
    })
}

fn section_energy(kind: SectionKind) -> f32 {
    match kind {
        SectionKind::Intro => -0.35,
        SectionKind::Theme => 0.05,
        SectionKind::Build => 0.35,
        SectionKind::Peak => 0.8,
        SectionKind::Break => -0.65,
        SectionKind::Return => 0.55,
        SectionKind::Coda => -0.4,
    }
}

fn at_phase(ring: &Ring, tick: u32, bar_ticks: u32) -> Cell {
    let position = tick as f32 * CELLS as f32 / bar_ticks as f32;
    let index = (position as usize).min(CELLS - 1);
    let u = (position - index as f32).min(1.0);
    let a = ring[index];
    let b = ring[(index + 1) % CELLS];
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u)
}

fn pick_pitch(
    target: f32,
    register: u8,
    tonic: u8,
    harmony: &Harmony,
    landing: bool,
    creativity: f32,
) -> u8 {
    let mut best = register;
    let mut best_cost = f32::INFINITY;
    let range = register.saturating_sub(12)..=register.saturating_add(12).min(127);
    for pitch in range {
        let chord_tone = pitch % 12 == harmony.root % 12
            || harmony.voicing.iter().any(|note| note % 12 == pitch % 12);
        let in_key = matches!((pitch + 12 - tonic % 12) % 12, 0 | 2 | 3 | 5 | 7 | 8 | 10);
        let cost = (f32::from(pitch) - target).abs()
            + if chord_tone {
                0.0
            } else if landing {
                2.6 + 1.0 * (1.0 - creativity)
            } else if in_key {
                0.16
            } else {
                0.34 + 0.76 * (1.0 - creativity)
            };
        if cost < best_cost {
            best = pitch;
            best_cost = cost;
        }
    }
    best
}

impl Composer for Nca {
    fn compose(&self, options: ComposeOptions) -> Result<Score> {
        let mut score = Atlas::AfterhoursLegacy.compose(options)?;
        let initial = initial_ring(score.seed);
        let mut ring = initial;
        let mut cue_rng = Rng::new(derive(score.seed, &[NCA_CUE_SEED]));
        let cue = std::array::from_fn(|_| cue_rng.signed());
        let bounds = score.bar_boundaries();
        let lead = score
            .tracks
            .iter_mut()
            .find(|track| track.name == "lead")
            .ok_or("NCA backing score needs a lead track")?;
        let mut pitches: Vec<_> = lead.notes.iter().map(|note| note.pitch.midi).collect();
        if pitches.is_empty() {
            return Ok(score);
        }
        pitches.sort_unstable();
        let register = pitches[pitches.len() / 2];
        let mut notes = lead.notes.iter_mut().peekable();
        let mut harmony = 0;
        let mut last_root = score.root_midi;

        for section in &score.sections {
            if *self == Self::ResetSections {
                ring = initial;
            }
            let stop = section.start_bar + section.bars;
            for bar in section.start_bar..stop {
                let start = bounds[bar as usize];
                let end = bounds[bar as usize + 1];
                while harmony + 1 < score.harmony.len() && score.harmony[harmony + 1].tick <= start
                {
                    harmony += 1;
                }
                let chord = &score.harmony[harmony];
                let motion = (i16::from(chord.root) - i16::from(last_root) + 6).rem_euclid(12) - 6;
                last_root = chord.root;
                let offset = (3 * bar as usize) % CELLS;
                for _ in 0..UPDATES_PER_BAR {
                    ring = step(
                        &ring,
                        &cue,
                        offset,
                        f32::from(motion) / 6.0,
                        section_energy(section.kind),
                    );
                }
                while notes.peek().is_some_and(|note| note.tick < end) {
                    let note = notes.next().expect("lead note just checked");
                    let local = note.tick - start;
                    let [contour, accent, _, latent] = at_phase(&ring, local, end - start);
                    let target = f32::from(register)
                        + (6.0 + 7.0 * score.creativity) * contour
                        + 3.2 * latent;
                    let landing = local * 4 < end - start
                        || (bar + 1 == stop && notes.peek().is_none_or(|n| n.tick >= end));
                    note.pitch.midi = pick_pitch(
                        target,
                        register,
                        score.root_midi,
                        chord,
                        landing,
                        score.creativity,
                    );
                    note.velocity = (f32::from(note.velocity) + 14.0 * accent)
                        .round()
                        .clamp(1.0, 127.0) as u8;
                }
            }
        }
        for phrase in &mut score.phrases {
            phrase.motif = "nca".to_owned();
            phrase.transform = match self {
                Self::Carry => "carry",
                Self::ResetSections => "section-reset",
            }
            .to_owned();
        }
        score.validate()?;
        Ok(score)
    }
}
