//! A recurrent neural cellular automaton for melodic contour and accent.
use super::{atlas::Atlas, ComposeOptions, Composer, Harmony, Score, SectionKind};
use crate::{
    require,
    rng::{derive, Rng},
    Result,
};
use serde::Serialize;

const CELLS: usize = 16;
pub const DEFAULT_STEPS_PER_BAR: usize = 3;
pub const MAX_STEPS_PER_BAR: usize = 32;
pub const MAX_WARMUP_STEPS: usize = 4096;
pub const MAX_SONG_STEPS: usize = 256 * MAX_STEPS_PER_BAR;
const NCA_STATE_SEED: u64 = 0x4e43_412d_5354_4154;
const NCA_CUE_SEED: u64 = 0x4e43_412d_4355_4521;

type Cell = [f32; 4];
type Ring = [Cell; CELLS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nca {
    Carry,
    ResetSections,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Readout {
    #[default]
    Bar,
    Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Settings {
    pub steps_per_bar: usize,
    pub warmup_steps: usize,
    pub pregen_steps: usize,
    pub readout: Readout,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            steps_per_bar: DEFAULT_STEPS_PER_BAR,
            warmup_steps: 0,
            pregen_steps: 0,
            readout: Readout::Bar,
        }
    }
}

impl Settings {
    fn validate(self) -> Result<()> {
        require(
            (1..=MAX_STEPS_PER_BAR).contains(&self.steps_per_bar)
                && self.warmup_steps <= MAX_WARMUP_STEPS
                && self.pregen_steps <= MAX_SONG_STEPS,
            format!("NCA requires 1..={MAX_STEPS_PER_BAR} steps per bar, at most {MAX_WARMUP_STEPS} warmup steps, and at most {MAX_SONG_STEPS} pregenerated steps"),
        )
    }
}

pub struct ConfiguredNca {
    mode: Nca,
    settings: Settings,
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

#[derive(Clone, Copy)]
struct BarDrive {
    harmony: usize,
    motion: f32,
    energy: f32,
    reset: bool,
    last_in_section: bool,
}

fn plan(score: &Score, bounds: &[u32], mode: Nca) -> Vec<BarDrive> {
    let mut drives = Vec::with_capacity(score.bars as usize);
    let mut harmony = 0;
    let mut last_root = score.root_midi;
    for section in &score.sections {
        let first = section.start_bar as usize;
        let stop = first + section.bars as usize;
        for (bar, &start) in bounds.iter().enumerate().take(stop).skip(first) {
            while harmony + 1 < score.harmony.len() && score.harmony[harmony + 1].tick <= start {
                harmony += 1;
            }
            let root = score
                .harmony
                .get(harmony)
                .map_or(score.root_midi, |chord| chord.root);
            let motion = (i16::from(root) - i16::from(last_root) + 6).rem_euclid(12) - 6;
            last_root = root;
            drives.push(BarDrive {
                harmony,
                motion: f32::from(motion) / 6.0,
                energy: section_energy(section.kind),
                reset: mode == Nca::ResetSections && bar == first && bar > 0,
                last_in_section: bar + 1 == stop,
            });
        }
    }
    drives
}

struct Rollout<'a> {
    ring: Ring,
    opening: Ring,
    cue: [f32; CELLS],
    drives: &'a [BarDrive],
    steps_per_bar: usize,
    next_step: usize,
}

impl<'a> Rollout<'a> {
    fn new(seed: u64, drives: &'a [BarDrive], steps_per_bar: usize) -> Self {
        let initial = initial_ring(seed);
        let mut cue_rng = Rng::new(derive(seed, &[NCA_CUE_SEED]));
        Self {
            ring: initial,
            opening: initial,
            cue: std::array::from_fn(|_| cue_rng.signed()),
            drives,
            steps_per_bar,
            next_step: 0,
        }
    }

    fn warm_up(&mut self, steps: usize, mut observe: impl FnMut(Ring)) {
        for remaining in (1..=steps).rev() {
            let bars_before = remaining.div_ceil(self.steps_per_bar);
            let offset = (CELLS - (3 * bars_before) % CELLS) % CELLS;
            self.ring = step(&self.ring, &self.cue, offset, 0.0, self.drives[0].energy);
            observe(self.ring);
        }
        self.opening = self.ring;
    }

    fn prefetch(mut self, count: usize) -> (usize, impl Iterator<Item = Ring> + 'a) {
        let prefix: Vec<_> = self.by_ref().take(count).collect();
        (prefix.len(), prefix.into_iter().chain(self))
    }
}

impl Iterator for Rollout<'_> {
    type Item = Ring;

    fn next(&mut self) -> Option<Ring> {
        let bar = self.next_step / self.steps_per_bar;
        let drive = self.drives.get(bar)?;
        if drive.reset && self.next_step % self.steps_per_bar == 0 {
            self.ring = self.opening;
        }
        self.ring = step(
            &self.ring,
            &self.cue,
            (3 * bar) % CELLS,
            drive.motion,
            drive.energy,
        );
        self.next_step += 1;
        Some(self.ring)
    }
}

#[derive(Serialize)]
struct TraceStep {
    bar: usize,
    step_in_bar: usize,
    pregenerated: bool,
    section_reset: bool,
    state: Ring,
}

#[derive(Serialize)]
pub struct Trace {
    schema: u32,
    seed: u64,
    settings: Settings,
    reset_sections: bool,
    initial_state: Ring,
    warmup: Vec<Ring>,
    pregenerated_steps: usize,
    song: Vec<TraceStep>,
}

impl Nca {
    pub fn with_settings(self, settings: Settings) -> ConfiguredNca {
        ConfiguredNca {
            mode: self,
            settings,
        }
    }
}

impl Composer for Nca {
    fn compose(&self, options: ComposeOptions) -> Result<Score> {
        self.with_settings(Settings::default()).compose(options)
    }
}

impl ConfiguredNca {
    pub fn trace(&self, score: &Score, limit: usize) -> Result<Trace> {
        self.settings.validate()?;
        score.validate()?;
        require(
            limit <= MAX_SONG_STEPS,
            format!("NCA trace supports up to {MAX_SONG_STEPS} song steps"),
        )?;
        let drives = plan(score, &score.bar_boundaries(), self.mode);
        let per_bar = self.settings.steps_per_bar;
        let mut rollout = Rollout::new(score.seed, &drives, per_bar);
        let initial_state = rollout.ring;
        let mut warmup = Vec::with_capacity(self.settings.warmup_steps);
        rollout.warm_up(self.settings.warmup_steps, |ring| warmup.push(ring));
        let (pregenerated_steps, updates) = rollout.prefetch(self.settings.pregen_steps);
        let song = updates
            .take(limit)
            .enumerate()
            .map(|(i, state)| {
                let bar = i / per_bar;
                let step_in_bar = i % per_bar;
                TraceStep {
                    bar: bar + 1,
                    step_in_bar: step_in_bar + 1,
                    pregenerated: i < pregenerated_steps,
                    section_reset: step_in_bar == 0 && drives[bar].reset,
                    state,
                }
            })
            .collect();
        Ok(Trace {
            schema: 1,
            seed: score.seed,
            settings: self.settings,
            reset_sections: self.mode == Nca::ResetSections,
            initial_state,
            warmup,
            pregenerated_steps,
            song,
        })
    }
}

impl Composer for ConfiguredNca {
    fn compose(&self, options: ComposeOptions) -> Result<Score> {
        self.settings.validate()?;
        let mut score = Atlas::AfterhoursLegacy.compose(options)?;
        let bounds = score.bar_boundaries();
        let drives = plan(&score, &bounds, self.mode);
        let per_bar = self.settings.steps_per_bar;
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
        let mut rollout = Rollout::new(score.seed, &drives, per_bar);
        rollout.warm_up(self.settings.warmup_steps, |_| {});
        let (_, mut updates) = rollout.prefetch(self.settings.pregen_steps);
        let mut states = Vec::with_capacity(per_bar);

        for (drive, edges) in drives.iter().zip(bounds.windows(2)) {
            let start = edges[0];
            let end = edges[1];
            let chord = &score.harmony[drive.harmony];
            states.clear();
            states.extend(updates.by_ref().take(per_bar));
            while notes.peek().is_some_and(|note| note.tick < end) {
                let note = notes.next().expect("lead note just checked");
                let local = note.tick - start;
                let index = match self.settings.readout {
                    Readout::Bar => per_bar - 1,
                    Readout::Step => local as usize * per_bar / (end - start) as usize,
                };
                let [contour, accent, _, latent] = at_phase(&states[index], local, end - start);
                let target =
                    f32::from(register) + (6.0 + 7.0 * score.creativity) * contour + 3.2 * latent;
                let landing = local * 4 < end - start
                    || (drive.last_in_section && notes.peek().is_none_or(|n| n.tick >= end));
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
        for phrase in &mut score.phrases {
            phrase.motif = "nca".to_owned();
            phrase.transform = match self.mode {
                Nca::Carry => "carry",
                Nca::ResetSections => "section-reset",
            }
            .to_owned();
        }
        score.validate()?;
        Ok(score)
    }
}
