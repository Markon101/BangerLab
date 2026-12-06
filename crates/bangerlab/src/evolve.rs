//! Small quality-diversity search with analytic harmonic descriptors and replayable ancestry.
use crate::{
    graph::{Node, Op, Patch},
    require,
    rng::{derive, Rng},
    Result, SCHEMA,
};
use serde::{Deserialize, Serialize};

const PARTIALS: usize = 8;
const GRID: usize = 6;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Genome {
    pub schema: u32,
    pub id: u64,
    pub parent: Option<u64>,
    pub generation: usize,
    pub amplitude: [f32; PARTIALS],
    pub phase: [f32; PARTIALS],
}

#[derive(Clone, Debug, Serialize)]
pub struct Elite {
    pub bin: [usize; 2],
    pub centroid_harmonic: f32,
    pub odd_energy: f32,
    pub fundamental_energy: f32,
    pub quality: f32,
    pub genome: Genome,
}

#[derive(Serialize)]
pub struct Archive {
    pub schema: u32,
    pub algorithm: &'static str,
    pub seed: u64,
    pub population: usize,
    pub generations: usize,
    pub occupancy: Vec<usize>,
    pub lineage: Vec<Genome>,
    pub elites: Vec<Elite>,
}

impl Genome {
    fn evaluate(&self) -> Elite {
        let powers = self.amplitude.map(|x| x * x);
        let sum: f32 = powers.iter().sum();
        let centroid_harmonic = powers
            .iter()
            .enumerate()
            .map(|(i, x)| (i + 1) as f32 * x)
            .sum::<f32>()
            / sum;
        let odd_energy = powers.iter().step_by(2).sum::<f32>() / sum;
        let fundamental_energy = powers[0] / sum;
        let bin = [
            (((centroid_harmonic - 1.0) / 7.0 * GRID as f32) as usize).min(GRID - 1),
            ((odd_energy * GRID as f32) as usize).min(GRID - 1),
        ];
        // Within-bin preference for audibility at the fundamental and a moderate waveform crest.
        let quality = -((fundamental_energy - 0.27).abs()
            + self.amplitude.iter().sum::<f32>() / sum.sqrt() * 0.09);
        Elite {
            bin,
            centroid_harmonic,
            odd_energy,
            fundamental_energy,
            quality,
            genome: self.clone(),
        }
    }

    pub fn patch(&self, hz: f32) -> Result<Patch> {
        require(
            self.schema == SCHEMA
                && hz.is_finite()
                && hz > 0.0
                && self.amplitude.iter().all(|a| (0.0..=1.0).contains(a))
                && self.phase.iter().all(|p| (0.0..1.0).contains(p)),
            "invalid genome or root frequency",
        )?;
        let sum: f32 = self.amplitude.iter().sum();
        require(sum > 0.0, "genome is silent")?;
        let mut nodes = Vec::new();
        let mut output = String::new();
        for i in 0..PARTIALS {
            if self.amplitude[i] == 0.0 {
                continue;
            }
            let source = format!("partial-{i}");
            let gain = format!("gain-{i}");
            nodes.push(Node {
                id: source.clone(),
                inputs: vec![],
                op: Op::Sine {
                    hz: hz * (i + 1) as f32,
                    phase: self.phase[i],
                },
            });
            nodes.push(Node {
                id: gain.clone(),
                inputs: vec![source],
                op: Op::Gain {
                    gain: self.amplitude[i] * 0.9 / sum,
                },
            });
            if output.is_empty() {
                output = gain;
            } else {
                let next = format!("mix-{i}");
                nodes.push(Node {
                    id: next.clone(),
                    inputs: vec![output, gain],
                    op: Op::Sum,
                });
                output = next;
            }
        }
        Ok(Patch {
            schema: SCHEMA,
            nodes,
            output,
        })
    }
}

pub fn search(seed: u64, population: usize, generations: usize) -> Result<Archive> {
    require((4..=256).contains(&population) && (1..=256).contains(&generations)
        && population * generations <= 16_384, "evolution budget must fit 4..=256 candidates, 1..=256 generations and at most 16384 evaluations")?;
    let mut cells = vec![None::<Elite>; GRID * GRID];
    let mut occupancy = Vec::new();
    let mut lineage = Vec::new();
    for generation in 0..generations {
        let parents: Vec<_> = cells
            .iter()
            .filter_map(|cell| cell.as_ref().map(|elite| elite.genome.clone()))
            .collect();
        for candidate in 0..population {
            let id = (generation * population + candidate) as u64;
            let mut rng = Rng::new(derive(seed, &[0x45564f4c, id]));
            let mut genome = if parents.is_empty() || rng.unit() < 0.13 {
                Genome {
                    schema: SCHEMA,
                    id,
                    parent: None,
                    generation,
                    amplitude: std::array::from_fn(|_| rng.unit().powi(3)),
                    phase: std::array::from_fn(|_| rng.unit()),
                }
            } else {
                let parent = &parents[rng.index(parents.len())];
                let mut child = parent.clone();
                child.id = id;
                child.generation = generation;
                child.parent = Some(parent.id);
                for _ in 0..=rng.index(3) {
                    let k = rng.index(PARTIALS);
                    child.amplitude[k] = (child.amplitude[k] + rng.signed() * 0.46).clamp(0.0, 1.0);
                    child.phase[k] = (child.phase[k] + rng.signed() * 0.15)
                        .rem_euclid(1.0)
                        .min(0.999_999_94);
                }
                child
            };
            if genome.amplitude.iter().all(|&amp| amp < 1e-9) {
                genome.amplitude[0] = 0.1;
            }
            let elite = genome.evaluate();
            let idx = elite.bin[0] * GRID + elite.bin[1];
            if cells[idx]
                .as_ref()
                .is_none_or(|old| elite.quality > old.quality)
            {
                lineage.push(genome);
                cells[idx] = Some(elite);
            }
        }
        occupancy.push(cells.iter().flatten().count());
    }
    Ok(Archive {
        schema: SCHEMA,
        algorithm: "map_elites_harmonic_v1",
        seed,
        population,
        generations,
        occupancy,
        lineage,
        elites: cells.into_iter().flatten().collect(),
    })
}
