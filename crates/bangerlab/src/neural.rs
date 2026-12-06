//! Fixed random hidden layer and fitted ridge readout, with pitch-filtered baking.
use crate::rng::{derive, Rng};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::Serialize;
use std::f64::consts::TAU;

const HIDDEN: usize = 28;
const FEATURES: usize = HIDDEN + 1;
const TABLE: usize = 1024;
const CONTROLS: usize = 7;
const BANDS: usize = 18;

pub struct Model {
    hidden: [[f64; 6]; HIDDEN],
    readout: [f64; FEATURES],
}

#[derive(Debug, Serialize)]
pub struct FitReport {
    pub parameter_origin: &'static str,
    pub hidden_units: usize,
    pub fitted_parameters: usize,
    pub train_rows: usize,
    pub validation_rows: usize,
    pub train_mse: f64,
    pub validation_mse: f64,
    pub unfitted_validation_mse: f64,
    pub fundamental_validation_mse: f64,
}

fn target(phase: f64, control: f64) -> f64 {
    let p = phase * TAU;
    let c = (1.0 + control) * 0.5;
    (1.3 * (0.73 * p.sin()
        + (0.16 + 0.22 * c) * (2.0 * p + 0.6 * control).sin()
        + 0.21 * (3.0 * p - 0.3).sin()
        + (0.03 + 0.15 * c) * (5.0 * p + 1.1).sin()))
    .tanh()
}

impl Model {
    fn features(&self, phase: f64, control: f64) -> [f64; FEATURES] {
        let (sin, cos) = (TAU * phase).sin_cos();
        let x = [sin, cos, control, sin * control, cos * control, 1.0];
        let mut result = [1.0; FEATURES];
        for (value, row) in result[1..].iter_mut().zip(self.hidden.iter()) {
            *value = row.iter().zip(x).map(|(w, v)| w * v).sum::<f64>().tanh();
        }
        result
    }

    pub fn evaluate(&self, phase: f64, control: f64) -> f64 {
        self.features(phase, control)
            .iter()
            .zip(self.readout)
            .map(|(a, b)| a * b)
            .sum()
    }

    pub fn fit(seed: u64) -> (Self, FitReport) {
        let mut rng = Rng::new(derive(seed, &[0x4e455552]));
        let mut model = Self {
            hidden: std::array::from_fn(|_| std::array::from_fn(|_| f64::from(rng.signed()) * 2.3)),
            readout: [0.0; FEATURES],
        };
        let mut gram = [[0.0; FEATURES]; FEATURES];
        let mut rhs = [0.0; FEATURES];
        let mut train = Vec::with_capacity(640);
        for phase in 0..80 {
            for control in 0..8 {
                let x = phase as f64 / 80.0;
                let c = 2.0 * control as f64 / 7.0 - 1.0;
                let f = model.features(x, c);
                let y = target(x, c);
                for i in 0..FEATURES {
                    rhs[i] += f[i] * y;
                    for j in 0..=i {
                        gram[i][j] += f[i] * f[j];
                    }
                }
                train.push((x, c, y));
            }
        }
        // Ridge produces a positive definite normal matrix. Factor in the lower triangle.
        for i in 0..FEATURES {
            gram[i][i] += 0.025;
            for j in 0..=i {
                let sum: f64 = (0..j).map(|k| gram[i][k] * gram[j][k]).sum();
                let residual = gram[i][j] - sum;
                gram[i][j] = if i == j {
                    residual.sqrt()
                } else {
                    residual / gram[j][j]
                };
            }
        }
        for i in 0..FEATURES {
            rhs[i] = (rhs[i] - (0..i).map(|j| gram[i][j] * rhs[j]).sum::<f64>()) / gram[i][i];
        }
        for i in (0..FEATURES).rev() {
            model.readout[i] = (rhs[i]
                - (i + 1..FEATURES)
                    .map(|j| gram[j][i] * model.readout[j])
                    .sum::<f64>())
                / gram[i][i];
        }

        let train_mse = train
            .iter()
            .map(|&(x, c, y)| (model.evaluate(x, c) - y).powi(2))
            .sum::<f64>()
            / train.len() as f64;
        let mut error = [0.0; 3];
        for phase in 0..71 {
            for control in 0..7 {
                let x = (phase as f64 + 0.5) / 71.0;
                let c = 2.0 * (control as f64 + 0.5) / 7.0 - 1.0;
                let y = target(x, c);
                error[0] += (model.evaluate(x, c) - y).powi(2);
                error[1] += y * y;
                error[2] += (0.69 * (TAU * x).sin() - y).powi(2);
            }
        }
        let [validation_mse, unfitted_validation_mse, fundamental_validation_mse] =
            error.map(|v| v / 497.0);
        (
            model,
            FitReport {
                parameter_origin: "seeded_frozen_hidden_ridge_fitted_readout",
                hidden_units: HIDDEN,
                fitted_parameters: FEATURES,
                train_rows: train.len(),
                validation_rows: 497,
                train_mse,
                validation_mse,
                unfitted_validation_mse,
                fundamental_validation_mse,
            },
        )
    }
}

pub struct WaveBank {
    tables: Vec<Vec<Vec<f32>>>,
}

impl WaveBank {
    pub fn bake(model: &Model, rate: u32) -> Self {
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(TABLE);
        let inverse = planner.plan_fft_inverse(TABLE);
        let mut tables = (0..BANDS)
            .map(|_| Vec::with_capacity(CONTROLS))
            .collect::<Vec<_>>();
        for control in 0..CONTROLS {
            let c = 2.0 * control as f64 / (CONTROLS - 1) as f64 - 1.0;
            let mut bins = (0..TABLE)
                .map(|i| Complex::new(model.evaluate(i as f64 / TABLE as f64, c) as f32, 0.0))
                .collect::<Vec<_>>();
            fft.process(&mut bins);
            bins[0] = Complex::default();
            for (band, tables) in tables.iter_mut().enumerate() {
                let max_hz = 440.0 * 2.0f32.powf(((((band + 1) * 8) as f32) - 69.0) / 12.0);
                let keep = ((rate as f32 * 0.43 / max_hz) as usize).min(TABLE / 2 - 1);
                let mut filtered = bins.clone();
                filtered[keep + 1..TABLE - keep].fill(Complex::default());
                inverse.process(&mut filtered);
                tables.push(filtered.into_iter().map(|v| v.re / TABLE as f32).collect());
            }
        }
        Self { tables }
    }

    pub fn band(hz: f32) -> usize {
        let semitone = (69.0 + 12.0 * (hz / 440.0).log2()).max(0.0);
        (semitone as usize / 8).min(BANDS - 1)
    }

    #[inline]
    pub fn sample(&self, band: usize, phase: f32, control: f32) -> f32 {
        let pos = phase * TABLE as f32;
        let i = pos as usize & (TABLE - 1);
        let next = (i + 1) & (TABLE - 1);
        let f = pos - pos.floor();
        let morph = control.clamp(0.0, 1.0) * (CONTROLS - 1) as f32;
        let j = (morph as usize).min(CONTROLS - 2);
        let a = &self.tables[band][j];
        let b = &self.tables[band][j + 1];
        let lo = a[i] + f * (a[next] - a[i]);
        let hi = b[i] + f * (b[next] - b[i]);
        lo + (morph - j as f32) * (hi - lo)
    }
}
