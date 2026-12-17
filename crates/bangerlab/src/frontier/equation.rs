//! Versioned bounded scalar equation programs. Ordinary edges point backward.
//! Lag reads are available at frame start and writes commit after the full frame.
use super::primitives::{adaa_cubic, adaa_softsign};
use crate::{
    check_rate, require,
    rng::{derive, Rng},
    Result, SCHEMA,
};
use rustfft::{num_complex::Complex64, Fft, FftPlanner};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Ratio,
    Hertz,
    Turns,
    Audio,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Expression {
    Constant { unit: Unit, value: f64 },
    Root,
    ScaleHz { hz: usize, ratio: usize },
    Phase { hz: usize },
    Sine { phase: usize },
    Gain { audio: usize, ratio: usize },
    Sum { a: usize, b: usize },
    Ring { a: usize, b: usize },
    Softsign { audio: usize },
    AntialiasedSoftsign { audio: usize },
    AntialiasedCubic { audio: usize },
    Hold { audio: usize, frames: u32 },
    Lag { audio: usize },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Equation {
    pub schema: u32,
    pub expressions: Vec<Expression>,
    pub output: usize,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Cost {
    pub registers: usize,
    pub weighted_ops_per_frame: usize,
    pub lag_registers: usize,
}

pub struct Program {
    equation: Equation,
    root: f64,
    rate: f64,
    values: Vec<f64>,
    state: Vec<f64>,
    lag: Vec<(usize, usize)>,
    frame: u64,
    cost: Cost,
}

impl Equation {
    pub fn compile(&self, rate: u32, root: f64) -> Result<Program> {
        check_rate(rate)?;
        require(
            self.schema == SCHEMA
                && (1..=96).contains(&self.expressions.len())
                && (8.0..f64::from(rate) * 0.44).contains(&root),
            "invalid equation schema, size or root",
        )?;
        let mut units = Vec::with_capacity(self.expressions.len());
        let mut lag = Vec::new();
        let mut weight = 0;
        for (i, &expression) in self.expressions.iter().enumerate() {
            let check = |r: usize, unit: Unit| {
                require(
                    units.get(r) == Some(&unit),
                    format!("register {i} expects prior {unit:?} at {r}"),
                )
            };
            use Expression::*;
            let (unit, energy) = match expression {
                Constant { unit, value } => {
                    let bound = match unit {
                        Unit::Hertz => f64::from(rate) * 0.44,
                        _ => 8.0,
                    };
                    require(
                        value.abs() <= bound && (unit != Unit::Hertz || value >= 0.0),
                        "constant out of bounds",
                    )?;
                    (unit, 1)
                }
                Root => (Unit::Hertz, 1),
                ScaleHz { hz, ratio } => {
                    check(hz, Unit::Hertz)?;
                    check(ratio, Unit::Ratio)?;
                    (Unit::Hertz, 1)
                }
                Phase { hz } => {
                    check(hz, Unit::Hertz)?;
                    (Unit::Turns, 3)
                }
                Sine { phase } => {
                    check(phase, Unit::Turns)?;
                    (Unit::Audio, 4)
                }
                Gain { audio, ratio } => {
                    check(audio, Unit::Audio)?;
                    check(ratio, Unit::Ratio)?;
                    (Unit::Audio, 1)
                }
                Sum { a, b } | Ring { a, b } => {
                    check(a, Unit::Audio)?;
                    check(b, Unit::Audio)?;
                    (Unit::Audio, 1)
                }
                Softsign { audio } | AntialiasedCubic { audio } | AntialiasedSoftsign { audio } => {
                    check(audio, Unit::Audio)?;
                    (
                        Unit::Audio,
                        if matches!(expression, AntialiasedSoftsign { .. }) {
                            12
                        } else {
                            3
                        },
                    )
                }
                Hold { audio, frames } => {
                    check(audio, Unit::Audio)?;
                    require(
                        (2..=4096).contains(&frames),
                        "hold interval must be 2..=4096 frames",
                    )?;
                    (Unit::Audio, 3)
                }
                Lag { audio } => {
                    lag.push((i, audio));
                    (Unit::Audio, 2)
                }
            };
            units.push(unit);
            weight += energy;
        }
        require(
            units.get(self.output) == Some(&Unit::Audio)
                && weight <= 192
                && lag
                    .iter()
                    .all(|&(_, src)| units.get(src) == Some(&Unit::Audio)),
            "invalid equation output, lag type or cost",
        )?;
        let n = units.len();
        let cost = Cost {
            registers: n,
            weighted_ops_per_frame: weight,
            lag_registers: lag.len(),
        };
        Ok(Program {
            equation: self.clone(),
            root,
            rate: f64::from(rate),
            values: vec![0.0; n],
            state: vec![0.0; n],
            lag,
            frame: 0,
            cost,
        })
    }

    pub fn difference_product() -> Self {
        use Expression::*;
        Self {
            schema: SCHEMA,
            expressions: vec![
                Root,
                Constant {
                    unit: Unit::Ratio,
                    value: 3.0,
                },
                Constant {
                    unit: Unit::Ratio,
                    value: 4.0,
                },
                ScaleHz { hz: 0, ratio: 1 },
                ScaleHz { hz: 0, ratio: 2 },
                Phase { hz: 3 },
                Phase { hz: 4 },
                Sine { phase: 5 },
                Sine { phase: 6 },
                Ring { a: 7, b: 8 },
            ],
            output: 9,
        }
    }
}

impl Program {
    pub fn cost(&self) -> Cost {
        self.cost
    }

    pub fn process(&mut self, output: &mut [f32]) -> Result<()> {
        use Expression::*;
        for sample in output {
            for (i, &expression) in self.equation.expressions.iter().enumerate() {
                let v = &self.values;
                let previous = self.state[i];
                let value = match expression {
                    Constant { value, .. } => value,
                    Root => self.root,
                    ScaleHz { hz, ratio } => v[hz] * v[ratio],
                    Phase { hz } => {
                        require(
                            (0.0..self.rate * 0.45).contains(&v[hz]),
                            "equation phase frequency is outside guard band",
                        )?;
                        self.state[i] = (previous + v[hz] / self.rate).fract();
                        previous
                    }
                    Sine { phase } => (TAU * v[phase]).sin(),
                    Gain { audio, ratio } => v[audio] * v[ratio],
                    Sum { a, b } => v[a] + v[b],
                    Ring { a, b } => v[a] * v[b],
                    Softsign { audio } => v[audio] / (1.0 + v[audio].abs()),
                    AntialiasedSoftsign { audio } => {
                        self.state[i] = v[audio];
                        adaa_softsign(v[audio], previous)
                    }
                    AntialiasedCubic { audio } => {
                        self.state[i] = v[audio];
                        adaa_cubic(v[audio], previous)
                    }
                    Hold { audio, frames } => {
                        if self.frame.is_multiple_of(u64::from(frames)) {
                            self.state[i] = v[audio];
                        }
                        self.state[i]
                    }
                    Lag { .. } => previous,
                };
                require(
                    value.abs() <= 1e6,
                    "equation produced nonfinite or excessive intermediate",
                )?;
                self.values[i] = value;
            }
            for &(dst, src) in &self.lag {
                self.state[dst] = self.values[src];
            }
            self.frame += 1;
            *sample = self.values[self.equation.output] as f32;
        }
        Ok(())
    }

    pub(crate) fn set_root(&mut self, root_hz: f64) -> Result<()> {
        require(
            (8.0..self.rate * 0.44).contains(&root_hz),
            "equation root out of guard band",
        )?;
        self.root = root_hz;
        Ok(())
    }

    pub(crate) fn snapshot_json(&self) -> serde_json::Value {
        use crate::modular::contract::{f64_bits, f64_vec_bits};
        serde_json::json!({
            "root_bits": f64_bits(self.root),
            "frame": self.frame,
            "values_bits": f64_vec_bits(&self.values),
            "state_bits": f64_vec_bits(&self.state),
        })
    }

    pub(crate) fn restore_json(&mut self, v: &serde_json::Value) -> Result<()> {
        use crate::modular::contract::{f64_from_bits_field, f64_vec_from_bits_field, u64_field};
        self.root = f64_from_bits_field(v, "root_bits")?;
        self.frame = u64_field(v, "frame")?;
        let vals = f64_vec_from_bits_field(v, "values_bits")?;
        let st = f64_vec_from_bits_field(v, "state_bits")?;
        require(
            vals.len() == self.values.len() && st.len() == self.state.len(),
            "invalid Frontier equation Program snapshot length",
        )?;
        self.values = vals;
        self.state = st;
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Discovery {
    pub id: usize,
    pub parent: Option<usize>,
    pub niche: [usize; 2],
    pub centroid_harmonic: f64,
    pub rms: f64,
    pub fundamental_share: f64,
    pub out_of_harmonic_share: f64,
    pub second_pitch_fundamental_share: f64,
    pub peak: f32,
    pub cost: Cost,
    pub score: f64,
    pub equation: Equation,
}

#[derive(Serialize)]
pub struct EquationArchive {
    pub schema: u32,
    pub algorithm: &'static str,
    pub seed: u64,
    pub budget: usize,
    pub rejected: usize,
    pub occupancy_trace: Vec<usize>,
    pub lineage: Vec<Discovery>,
    pub elites: Vec<Discovery>,
}

const SEARCH_N: usize = 1024;
const SEARCH_RATE: u32 = 48_000;
const CELLS: usize = 5;

fn mutate(id: usize, parent: Option<&Discovery>, rng: &mut Rng) -> Equation {
    use Expression::*;
    let mut equation = parent.map_or_else(Equation::difference_product, |old| old.equation.clone());
    equation.expressions.truncate(18);
    if equation.expressions.len() == 10 {
        // The lag can reference the final audio register.
        equation.expressions.extend([
            Lag { audio: 17 },
            Constant {
                unit: Unit::Ratio,
                value: 0.17,
            },
            Gain {
                audio: 10,
                ratio: 11,
            },
            Sum { a: 7, b: 9 },
            Sum { a: 12, b: 13 },
            Softsign { audio: 14 },
            Sum { a: 8, b: 15 },
            AntialiasedSoftsign { audio: 16 },
        ]);
        equation.output = 17;
    }
    if id == 0 {
        return equation;
    }
    for _ in 0..=rng.index(4) {
        let dst = [9, 13, 14, 15, 16, 17][rng.index(6)];
        let sources = [7, 8, 9, 10, 12, 13, 14, 15, 16];
        let prior = sources.partition_point(|&r| r < dst);
        let a = sources[rng.index(prior)];
        let b = sources[rng.index(prior)];
        equation.expressions[dst] = match rng.index(7) {
            0 => Sum { a, b },
            1 => Ring { a, b },
            2 => Softsign { audio: a },
            3 => AntialiasedCubic { audio: a },
            4 => AntialiasedSoftsign { audio: a },
            5 => Gain {
                audio: a,
                ratio: 11,
            },
            _ => Hold {
                audio: a,
                frames: (2 + rng.index(4)) as u32,
            },
        };
        if rng.unit() < 0.30 {
            equation.expressions[1 + rng.index(2)] = Constant {
                unit: Unit::Ratio,
                value: (1 + rng.index(6)) as f64,
            };
        }
        if rng.unit() < 0.25 {
            equation.expressions[11] = Constant {
                unit: Unit::Ratio,
                value: f64::from(rng.unit()) * 0.56,
            };
        }
    }
    equation
}

struct Evaluator {
    fft: Arc<dyn Fft<f64>>,
    scratch: Vec<Complex64>,
    window: [f64; SEARCH_N],
    signal: [f32; SEARCH_N],
    frequency: [Complex64; SEARCH_N],
}

impl Evaluator {
    fn new() -> Self {
        let fft = FftPlanner::new().plan_fft_forward(SEARCH_N);
        let scratch = vec![Complex64::default(); fft.get_inplace_scratch_len()];
        Self {
            fft,
            scratch,
            window: std::array::from_fn(|i| 0.5 - 0.5 * (TAU * i as f64 / SEARCH_N as f64).cos()),
            signal: [0.0; SEARCH_N],
            frequency: [Complex64::default(); SEARCH_N],
        }
    }

    fn evaluate(
        &mut self,
        equation: Equation,
        id: usize,
        parent: Option<usize>,
    ) -> Result<Discovery> {
        let mut measures = [[0.0f64; 4]; 2];
        let mut peak = 0.0f32;
        let mut cost = None;
        for (point, bin) in [11, 17].into_iter().enumerate() {
            let mut run = equation.compile(
                SEARCH_RATE,
                f64::from(SEARCH_RATE) * bin as f64 / SEARCH_N as f64,
            )?;
            cost = Some(run.cost());
            for _ in 0..2 {
                run.process(&mut self.signal)?;
                for &x in &self.signal {
                    peak = peak.max(x.abs());
                }
            }
            for (i, &sample) in self.signal.iter().enumerate() {
                measures[point][0] += f64::from(sample).powi(2) / SEARCH_N as f64;
                self.frequency[i] = Complex64::new(self.window[i] * f64::from(sample), 0.0);
            }
            self.fft
                .process_with_scratch(&mut self.frequency, &mut self.scratch);
            let (mut total, mut centroid, mut harmonic, mut fundamental) = (0.0, 0.0, 0.0, 0.0);
            for (k, x) in self.frequency.iter().enumerate().take(SEARCH_N / 2).skip(2) {
                let p = x.norm_sqr();
                total += p;
                centroid += p * k as f64 / bin as f64;
                let nearest = (k + bin / 2) / bin;
                if nearest > 0 && k.abs_diff(nearest * bin) <= 1 {
                    harmonic += p;
                    if nearest == 1 {
                        fundamental += p;
                    }
                }
            }
            require(
                total > 1e-8 && peak <= 2.0,
                "equation candidate is silent or over peak budget",
            )?;
            measures[point][1] = centroid / total;
            measures[point][2] = fundamental / total;
            measures[point][3] = (1.0 - harmonic / total).max(0.0);
        }
        let cost = cost.expect("two probe pitches");
        let [mean_square, centroid_harmonic, fundamental_share, out_of_harmonic_share] =
            measures[0];
        let rms = mean_square.sqrt();
        let niche = [
            ((centroid_harmonic - 1.0).max(0.0) as usize / 2).min(CELLS - 1),
            (out_of_harmonic_share * CELLS as f64).min((CELLS - 1) as f64) as usize,
        ];
        let second_pitch_fundamental_share = measures[1][2];
        let score = -(rms - 0.33).abs()
            - (fundamental_share - second_pitch_fundamental_share).abs() * 0.5
            - f64::from(peak) * 0.025
            - cost.weighted_ops_per_frame as f64 * 0.001;
        Ok(Discovery {
            id,
            parent,
            niche,
            centroid_harmonic,
            rms,
            fundamental_share,
            out_of_harmonic_share,
            second_pitch_fundamental_share,
            peak,
            cost,
            score,
            equation,
        })
    }
}

pub fn evaluate(equation: Equation) -> Result<Discovery> {
    Evaluator::new().evaluate(equation, 0, None)
}

pub fn discover(seed: u64, budget: usize) -> Result<EquationArchive> {
    search(seed, budget, true)
}

pub fn search(seed: u64, budget: usize, use_parents: bool) -> Result<EquationArchive> {
    require(
        (8..=1024).contains(&budget),
        "equation search budget must be 8..=1024",
    )?;
    let mut archive = EquationArchive {
        schema: SCHEMA,
        algorithm: if use_parents {
            "equation_map_elites_v2"
        } else {
            "equation_independent_mutations_v2"
        },
        seed,
        budget,
        rejected: 0,
        occupancy_trace: Vec::new(),
        lineage: Vec::new(),
        elites: Vec::new(),
    };
    let mut cells = vec![None::<Discovery>; CELLS * CELLS];
    let mut evaluator = Evaluator::new();
    for id in 0..budget {
        let mut rng = Rng::new(derive(seed, &[0x4551, id as u64]));
        let filled: Vec<_> = cells.iter().flatten().collect();
        let explore = rng.unit() < 0.16;
        let parent = if use_parents && !filled.is_empty() && !explore {
            Some(filled[rng.index(filled.len())])
        } else {
            None
        };
        let equation = mutate(id, parent, &mut rng);
        if let Ok(discovery) = evaluator.evaluate(equation, id, parent.map(|p| p.id)) {
            let [row, column] = discovery.niche;
            let idx = row * CELLS + column;
            if cells[idx]
                .as_ref()
                .is_none_or(|old| old.score < discovery.score)
            {
                archive.lineage.push(discovery.clone());
                cells[idx] = Some(discovery);
            }
        } else {
            archive.rejected += 1;
        }
        archive.occupancy_trace.push(cells.iter().flatten().count());
    }
    archive.elites = cells.into_iter().flatten().collect();
    Ok(archive)
}
