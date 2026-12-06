//! Experimental mathematical kernels with bounded setup and caller-owned audio buffers.
use crate::{check_rate, dsp::Stereo, require, rng::Rng, Result};
use rustfft::{num_complex::Complex64, Fft, FftPlanner};
use std::{
    f64::consts::{FRAC_PI_2, TAU},
    sync::Arc,
};

pub struct Hopf {
    q: f64,
    phase: f64,
    growth: f64,
    increment: f64,
    shear: f64,
}

impl Hopf {
    pub fn new(rate: u32, hz: f64, growth_per_s: f64, shear_hz: f64, radius: f64) -> Result<Self> {
        check_rate(rate)?;
        require(
            (1.0..f64::from(rate) * 0.45).contains(&hz)
                && (0.01..=400.0).contains(&growth_per_s)
                && shear_hz.abs() <= hz * 0.5
                && hz + shear_hz.abs() < f64::from(rate) * 0.45
                && (0.001..=1.0).contains(&radius),
            "invalid Hopf parameters",
        )?;
        let dt = 1.0 / f64::from(rate);
        Ok(Self {
            q: radius * radius,
            phase: 0.0,
            growth: (2.0 * growth_per_s * dt).exp_m1(),
            increment: hz * dt,
            shear: shear_hz * dt,
        })
    }

    pub fn radius(&self) -> f64 {
        self.q.sqrt()
    }

    pub fn advance(&mut self) -> [f64; 2] {
        let log_input = self.q * self.growth;
        let phase = self.phase * TAU;
        let radius = self.radius();
        self.q = self.q * (1.0 + self.growth) / (1.0 + log_input);
        // Integral of 1-r² over one step, normalized by step duration.
        let shear_mean = if self.shear == 0.0 {
            0.0
        } else {
            1.0 - log_input.ln_1p() / self.growth.ln_1p()
        };
        self.phase = (self.phase + self.increment + self.shear * shear_mean).fract();
        let (sin, cos) = phase.sin_cos();
        [radius * cos, radius * sin]
    }
}

pub const POLYGON: [[f64; 3]; 5] = [
    [0.91, 0.12, -0.10],
    [0.17, 0.79, 0.42],
    [-0.41, 0.38, -0.28],
    [-0.82, -0.64, 0.24],
    [0.49, -0.58, -0.44],
];

pub struct Polygon {
    vertices: Vec<[f64; 3]>,
    phase: Vec<f64>,
}

impl Polygon {
    pub fn new(vertices: &[[f64; 3]]) -> Result<Self> {
        require(
            (3..=128).contains(&vertices.len())
                && vertices.iter().flatten().all(|x| x.abs() <= 4.0),
            "invalid polygon vertices",
        )?;
        let mut phase = vec![0.0];
        for (a, b) in vertices.iter().zip(vertices.iter().cycle().skip(1)) {
            let length = (0..3).map(|d| (a[d] - b[d]).powi(2)).sum::<f64>().sqrt();
            require(length > 1e-8, "polygon has a zero-length edge")?;
            phase.push(phase.last().copied().unwrap() + length);
        }
        let perimeter = phase[vertices.len()];
        phase.iter_mut().for_each(|p| *p /= perimeter);
        Ok(Self {
            vertices: vertices.to_vec(),
            phase,
        })
    }

    pub fn point(&self, turns: f64) -> [f64; 3] {
        let turns = turns.rem_euclid(1.0);
        let i = self.phase.partition_point(|&phase| phase <= turns) - 1;
        let t = (turns - self.phase[i]) / (self.phase[i + 1] - self.phase[i]);
        let next = (i + 1) % self.vertices.len();
        std::array::from_fn(|d| {
            self.vertices[i][d] + t * (self.vertices[next][d] - self.vertices[i][d])
        })
    }

    pub fn spectrum(&self, axis: usize, harmonics: usize) -> Result<Vec<Complex64>> {
        require(
            axis < 3 && (1..=1024).contains(&harmonics),
            "invalid polygon spectral request",
        )?;
        let n = self.vertices.len();
        let mut slopes = vec![0.0; n];
        let mut dc = 0.0;
        for (i, slope) in slopes.iter_mut().enumerate() {
            let a = self.vertices[i][axis];
            let b = self.vertices[(i + 1) % n][axis];
            let delta = self.phase[i + 1] - self.phase[i];
            *slope = (b - a) / delta;
            dc += 0.5 * (b + a) * delta;
        }
        let mut bins = vec![Complex64::new(dc, 0.0)];
        for k in 1..=harmonics {
            let omega = TAU * k as f64;
            let impulse: Complex64 = (0..n)
                .map(|i| {
                    Complex64::from_polar(1.0, -omega * self.phase[i])
                        * (slopes[i] - slopes[(i + n - 1) % n])
                })
                .sum();
            bins.push(impulse / -(omega * omega));
        }
        Ok(bins)
    }

    pub fn table(&self, axis: usize, harmonics: usize) -> Result<PolygonTable> {
        const N: usize = 4096;
        let mut bins = vec![Complex64::default(); N];
        for (k, v) in self
            .spectrum(axis, harmonics)?
            .into_iter()
            .enumerate()
            .skip(1)
        {
            bins[k] = v;
            bins[N - k] = v.conj();
        }
        FftPlanner::new().plan_fft_inverse(N).process(&mut bins);
        Ok(PolygonTable(bins.into_iter().map(|x| x.re).collect()))
    }
}

pub struct PolygonTable(Vec<f64>);
impl PolygonTable {
    pub fn point(&self, turns: f64) -> f64 {
        let x = turns.rem_euclid(1.0) * self.0.len() as f64;
        let i = x as usize & (self.0.len() - 1);
        let next = (i + 1) & (self.0.len() - 1);
        self.0[i] + (self.0[next] - self.0[i]) * x.fract()
    }
}

/// Principal-branch spectral power of the finite unitary DFT.
pub struct FractionalDft {
    forward: Arc<dyn Fft<f64>>,
    spectrum: Vec<Complex64>,
    scratch: Vec<Complex64>,
    scale: f64,
}

impl FractionalDft {
    pub fn new(n: usize) -> Result<Self> {
        require(
            (4..=16_384).contains(&n) && n.is_power_of_two(),
            "fractional DFT requires power-of-two length 4..=16384",
        )?;
        let mut planner = FftPlanner::new();
        let forward = planner.plan_fft_forward(n);
        let scratch = vec![Complex64::default(); forward.get_inplace_scratch_len()];
        Ok(Self {
            forward,
            spectrum: vec![Complex64::default(); n],
            scratch,
            scale: 1.0 / (n as f64).sqrt(),
        })
    }

    pub fn apply(
        &mut self,
        order: f64,
        input: &[Complex64],
        output: &mut [Complex64],
    ) -> Result<()> {
        let n = self.spectrum.len();
        require(
            order.abs() <= 64.0
                && input.len() == n
                && output.len() == n
                && input
                    .iter()
                    .all(|x| x.re.abs() <= 1e12 && x.im.abs() <= 1e12),
            "invalid fractional DFT input",
        )?;
        // Integer powers use the same expression. Principal arguments of the four FFT eigenvalues.
        let exponents = [0.0, -FRAC_PI_2, std::f64::consts::PI, FRAC_PI_2];
        let weight: [Complex64; 4] = std::array::from_fn(|j| {
            exponents
                .iter()
                .map(|&phase| Complex64::from_polar(0.25, (order - j as f64) * phase))
                .sum()
        });
        self.spectrum.copy_from_slice(input);
        self.forward
            .process_with_scratch(&mut self.spectrum, &mut self.scratch);
        for i in 0..n {
            // F² reverses cyclic indices; F³ is the forward spectrum reversed.
            let reverse = n.wrapping_sub(i) & (n - 1);
            output[i] = weight[0] * input[i]
                + weight[1] * self.spectrum[i] * self.scale
                + weight[2] * input[reverse]
                + weight[3] * self.spectrum[reverse] * self.scale;
        }
        Ok(())
    }
}

pub fn fibonacci_word(length: usize) -> Result<Vec<u8>> {
    require(
        (1..=4096).contains(&length),
        "Fibonacci word length must be 1..=4096",
    )?;
    let mut word = vec![0];
    while word.len() < length {
        let mut next = Vec::with_capacity(word.len() * 2);
        for symbol in word {
            next.push(0);
            if symbol == 0 {
                next.push(1);
            }
        }
        word = next;
    }
    word.truncate(length);
    Ok(word)
}

/// Finite open-boundary substitution chain. Eigenvalues describe this matrix.
pub struct Modes {
    pub squared: Vec<f64>,
    pub left: Vec<f64>,
    pub right: Vec<f64>,
    pub residual: f64,
}

pub fn chain_modes(symbols: &[u8]) -> Result<Modes> {
    let n = symbols.len();
    require(
        (4..=64).contains(&n) && symbols.iter().all(|&x| x <= 1),
        "chain requires 4..=64 binary sites",
    )?;
    let mut matrix = vec![vec![0.0; n]; n];
    let mut basis = matrix.clone();
    let coupling = 0.31f64;
    let diag: Vec<_> = symbols
        .iter()
        .map(|&s| if s == 1 { 2.75 } else { 1.45 })
        .collect();
    for i in 0..n {
        matrix[i][i] = diag[i];
        basis[i][i] = 1.0;
        if i + 1 < n {
            matrix[i][i + 1] = -coupling;
            matrix[i + 1][i] = -coupling;
        }
    }
    for _ in 0..32 {
        let mut peak = 0.0f64;
        for p in 0..n {
            for q in p + 1..n {
                let z = matrix[p][q];
                peak = peak.max(z.abs());
                if z.abs() < 1e-13 {
                    continue;
                }
                let theta = 0.5 * (2.0 * z).atan2(matrix[q][q] - matrix[p][p]);
                let (s, c) = theta.sin_cos();
                let a = matrix[p][p];
                let b = matrix[q][q];
                matrix[p][p] = c * c * a - 2.0 * s * c * z + s * s * b;
                matrix[q][q] = s * s * a + 2.0 * s * c * z + c * c * b;
                matrix[p][q] = 0.0;
                matrix[q][p] = 0.0;
                for k in 0..n {
                    if k != p && k != q {
                        let x = matrix[k][p];
                        let y = matrix[k][q];
                        matrix[k][p] = c * x - s * y;
                        matrix[k][q] = s * x + c * y;
                        matrix[p][k] = matrix[k][p];
                        matrix[q][k] = matrix[k][q];
                    }
                    let x = basis[k][p];
                    let y = basis[k][q];
                    basis[k][p] = c * x - s * y;
                    basis[k][q] = s * x + c * y;
                }
            }
        }
        if peak < 1e-12 {
            break;
        }
    }
    let mut order: Vec<_> = (0..n).collect();
    order.sort_by(|&a, &b| matrix[a][a].total_cmp(&matrix[b][b]));
    let mut residual = 0.0f64;
    for &j in &order {
        for i in 0..n {
            let left = if i > 0 { basis[i - 1][j] } else { 0.0 };
            let right = if i + 1 < n { basis[i + 1][j] } else { 0.0 };
            let error = ((diag[i] - matrix[j][j]) * basis[i][j] - coupling * (left + right)).abs();
            residual = residual.max(error);
        }
    }
    require(residual < 1e-9, "finite chain eigensolver did not converge")?;
    let source = n / 3;
    Ok(Modes {
        squared: order.iter().map(|&j| matrix[j][j]).collect(),
        left: order
            .iter()
            .map(|&j| basis[source][j] * basis[source][j])
            .collect(),
        right: order
            .iter()
            .map(|&j| basis[source][j] * basis[source + 1][j])
            .collect(),
        residual,
    })
}

pub struct RotatingNetwork {
    pub state: [f64; 4],
    weights: [[f64; 4]; 2],
    damping: f64,
    rotation: [(f64, f64); 2],
}

fn rotate(a: f64, b: f64, s: f64, c: f64) -> (f64, f64) {
    (c * a - s * b, s * a + c * b)
}

impl RotatingNetwork {
    pub fn new(rate: u32, hz: f64, seed: u64, damping: f64) -> Result<Self> {
        check_rate(rate)?;
        require(
            (1.0..f64::from(rate) * 0.25).contains(&hz) && (0.0..=60.0).contains(&damping),
            "invalid network parameters",
        )?;
        let mut rng = Rng::new(seed);
        let dt = 1.0 / f64::from(rate);
        Ok(Self {
            state: [0.8, 0.0, 0.35, 0.0],
            weights: std::array::from_fn(|_| {
                std::array::from_fn(|_| f64::from(rng.signed()) * 1.8)
            }),
            damping: (-damping * dt).exp(),
            rotation: [
                (TAU * hz * dt).sin_cos(),
                (TAU * hz * std::f64::consts::SQRT_2 * dt).sin_cos(),
            ],
        })
    }

    pub fn energy(&self) -> f64 {
        self.state.iter().map(|x| x * x).sum()
    }

    pub fn advance(&mut self) -> Stereo {
        let input = self.state;
        let angle = |i: usize| {
            self.weights[i]
                .iter()
                .zip(input)
                .map(|(w, x)| w * x)
                .sum::<f64>()
                .tanh()
                * 0.012
        };
        let (s, c) = angle(0).sin_cos();
        let (p, q) = angle(1).sin_cos();
        let (a, d) = rotate(input[0], input[3], s, c);
        let (b, e) = rotate(input[1], input[2], p, q);
        let (x, y) = rotate(a, b, self.rotation[0].0, self.rotation[0].1);
        let (z, w) = rotate(e, d, self.rotation[1].0, self.rotation[1].1);
        self.state = [x, y, z, w].map(|v| v * self.damping);
        [
            (x + z * 0.41) as f32,
            (y * 0.19 + z * 0.67 + w * 0.29 + x * 0.56) as f32,
        ]
    }
}

/// Exact divided difference of the cubic's antiderivative, including at x == previous.
pub fn adaa_cubic(x: f64, previous: f64) -> f64 {
    (x + previous) * (x * x + previous * previous) * 0.25
}

/// Stable stateless softsign, with the midpoint limit for near-equal arguments.
pub fn adaa_softsign(x: f64, previous: f64) -> f64 {
    let gap = x - previous;
    if gap.abs() <= 1e-5 * (1.0 + x.abs().max(previous.abs())) {
        let middle = (x + previous) * 0.5;
        middle / (1.0 + middle.abs())
    } else {
        let integral = |v: f64| v.abs() - v.abs().ln_1p();
        (integral(x) - integral(previous)) / gap
    }
}
