//! Experimental mathematical kernels with bounded setup and caller-owned audio buffers.
use crate::{check_rate, dsp::Stereo, require, rng::Rng, Result};
use rustfft::{num_complex::Complex64, Fft, FftPlanner};
use std::{
    f64::consts::{FRAC_PI_2, PI, TAU},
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

    pub(crate) fn snapshot_json(&self) -> serde_json::Value {
        use crate::modular::contract::f64_bits;
        serde_json::json!({
            "q_bits": f64_bits(self.q),
            "phase_bits": f64_bits(self.phase),
            "growth_bits": f64_bits(self.growth),
            "increment_bits": f64_bits(self.increment),
            "shear_bits": f64_bits(self.shear),
        })
    }

    pub(crate) fn restore_json(&mut self, v: &serde_json::Value) -> Result<()> {
        use crate::modular::contract::f64_from_bits_field;
        self.q = f64_from_bits_field(v, "q_bits")?;
        self.phase = f64_from_bits_field(v, "phase_bits")?;
        self.growth = f64_from_bits_field(v, "growth_bits")?;
        self.increment = f64_from_bits_field(v, "increment_bits")?;
        self.shear = f64_from_bits_field(v, "shear_bits")?;
        Ok(())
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

/// Exact skew-symmetric triad derivative conserving total shell energy 0.5 * sum |u_n|^2.
pub fn triad_rhs(u: &[Complex64], coupling: f64, asymmetry: f64, out: &mut [Complex64]) {
    out.fill(Complex64::new(0.0, 0.0));
    for n in 0..u.len().saturating_sub(2) {
        let g = coupling * (1.0 + 0.15 * n as f64);
        out[n] += -g * u[n + 1].conj() * u[n + 2];
        out[n + 1] += g * asymmetry * u[n].conj() * u[n + 2];
        out[n + 2] += g * (1.0 - asymmetry) * u[n] * u[n + 1];
    }
}

/// Bounded nonlinear spectral energy cascade across coupled harmonic/stretched shells.
/// Inspired by shell-model Navier-Stokes cascades; uses an energy-conserving triad core
/// plus hyper-viscosity, smooth low-shell forcing, and a hard energy ceiling.
#[derive(Clone, Debug)]
pub struct SpectralCascade {
    pub shells: Vec<Complex64>,
    pub phases: Vec<f64>,
    pub freqs: Vec<f64>,
    pub viscosity: Vec<f64>,
    pub rate: f64,
    pub coupling: f64,
    pub asymmetry: f64,
    pub energy_cap: f64,
    scratch: [Vec<Complex64>; 5],
}

impl SpectralCascade {
    pub fn new(
        rate: u32,
        root_hz: f64,
        shells: usize,
        stretch: f64,
        coupling: f64,
        viscosity_base: f64,
        viscosity_high: f64,
    ) -> Result<Self> {
        check_rate(rate)?;
        let sr = f64::from(rate);
        require(
            (4..=32).contains(&shells)
                && (16.0..sr * 0.45).contains(&root_hz)
                && (0.85..=1.35).contains(&stretch)
                && (0.0..=80.0).contains(&coupling)
                && (0.0..=40.0).contains(&viscosity_base)
                && (0.0..=80.0).contains(&viscosity_high),
            "invalid SpectralCascade parameters",
        )?;
        let freqs: Vec<f64> = (0..shells)
            .map(|n| root_hz * ((n + 1) as f64).powf(stretch))
            .collect();
        let denom = (shells - 1).max(1) as f64;
        let viscosity: Vec<f64> = (0..shells)
            .map(|n| viscosity_base + viscosity_high * (n as f64 / denom).powi(2))
            .collect();
        let zero = vec![Complex64::new(0.0, 0.0); shells];
        Ok(Self {
            shells: zero.clone(),
            phases: vec![0.0; shells],
            freqs,
            viscosity,
            rate: sr,
            coupling,
            asymmetry: 0.35,
            energy_cap: 4.0,
            scratch: [zero.clone(), zero.clone(), zero.clone(), zero.clone(), zero],
        })
    }

    pub fn set_shells(&mut self, values: &[Complex64]) -> Result<()> {
        require(
            values.len() == self.shells.len()
                && values
                    .iter()
                    .all(|z| z.re.is_finite() && z.im.is_finite() && z.norm() <= 1e4),
            "invalid shell initialization",
        )?;
        self.shells.copy_from_slice(values);
        Ok(())
    }

    pub fn energy(&self) -> f64 {
        0.5 * self.shells.iter().map(Complex64::norm_sqr).sum::<f64>()
    }

    pub fn shell_energies(&self) -> Vec<f64> {
        self.shells.iter().map(|z| 0.5 * z.norm_sqr()).collect()
    }

    pub fn high_shell_share(&self) -> f64 {
        let total = self.energy();
        if total <= 1e-30 {
            return 0.0;
        }
        let high = 0.5
            * self.shells[2..]
                .iter()
                .map(Complex64::norm_sqr)
                .sum::<f64>();
        high / total
    }

    pub fn inviscid_rk4_step(&mut self, dt: f64) {
        if self.coupling == 0.0 {
            return;
        }
        let n = self.shells.len();
        let max_g = self.coupling * (1.0 + 0.15 * n as f64);
        let substeps = ((dt * max_g * 4.0).ceil() as usize).max(1);
        let h = dt / substeps as f64;
        let half = 0.5 * h;
        let sixth = h / 6.0;
        for _ in 0..substeps {
            let [k1, k2, k3, k4, tmp] = &mut self.scratch;
            triad_rhs(&self.shells, self.coupling, self.asymmetry, k1);
            for i in 0..n {
                tmp[i] = self.shells[i] + k1[i] * half;
            }
            triad_rhs(tmp, self.coupling, self.asymmetry, k2);
            for i in 0..n {
                tmp[i] = self.shells[i] + k2[i] * half;
            }
            triad_rhs(tmp, self.coupling, self.asymmetry, k3);
            for i in 0..n {
                tmp[i] = self.shells[i] + k3[i] * h;
            }
            triad_rhs(tmp, self.coupling, self.asymmetry, k4);
            for i in 0..n {
                self.shells[i] += (k1[i] + k2[i] * 2.0 + k3[i] * 2.0 + k4[i]) * sixth;
            }
        }
    }

    pub fn step_dynamics(&mut self, dt: f64, forcing: [Complex64; 2]) {
        for (u, &nu) in self.shells.iter_mut().zip(&self.viscosity) {
            *u *= (-nu * dt).exp();
        }
        self.shells[0] += forcing[0] * dt;
        self.shells[1] += forcing[1] * dt;
        self.inviscid_rk4_step(dt);
        let e = self.energy();
        if e > self.energy_cap {
            let scale = (self.energy_cap / e).sqrt();
            for u in &mut self.shells {
                *u *= scale;
            }
        }
    }

    pub fn advance(&mut self, forcing: [Complex64; 2]) -> Stereo {
        let inv_rate = 1.0 / self.rate;
        self.step_dynamics(inv_rate, forcing);
        let nyquist = self.rate * 0.45;
        let mut mix = [0.0f64; 2];
        let norm = 1.0 / (self.shells.len() as f64).sqrt();
        for (i, ((&u, phase), &hz)) in self
            .shells
            .iter()
            .zip(&mut self.phases)
            .zip(&self.freqs)
            .enumerate()
        {
            *phase = (*phase + hz * inv_rate).fract();
            if hz < nyquist {
                let s = (u * Complex64::from_polar(1.0, TAU * *phase)).re * norm;
                if i % 2 == 0 {
                    mix[0] += s;
                    mix[1] += 0.78 * s;
                } else {
                    mix[0] += 0.78 * s;
                    mix[1] += s;
                }
            }
        }
        [mix[0].tanh() as f32, mix[1].tanh() as f32]
    }

    pub(crate) fn set_coupling(&mut self, coupling: f64) {
        self.coupling = coupling.clamp(0.0, 80.0);
    }

    pub(crate) fn snapshot_json(&self) -> serde_json::Value {
        use crate::modular::contract::{f64_bits, f64_vec_bits};
        let re: Vec<f64> = self.shells.iter().map(|z| z.re).collect();
        let im: Vec<f64> = self.shells.iter().map(|z| z.im).collect();
        serde_json::json!({
            "re_bits": f64_vec_bits(&re),
            "im_bits": f64_vec_bits(&im),
            "phase_bits": f64_vec_bits(&self.phases),
            "coupling_bits": f64_bits(self.coupling),
        })
    }

    pub(crate) fn restore_json(&mut self, v: &serde_json::Value) -> Result<()> {
        use crate::modular::contract::{f64_from_bits_field, f64_vec_from_bits_field};
        let re = f64_vec_from_bits_field(v, "re_bits")?;
        let im = f64_vec_from_bits_field(v, "im_bits")?;
        let ph = f64_vec_from_bits_field(v, "phase_bits")?;
        require(
            re.len() == self.shells.len() && im.len() == self.shells.len() && ph.len() == self.phases.len(),
            "invalid SpectralCascade snapshot length",
        )?;
        for i in 0..self.shells.len() {
            self.shells[i] = Complex64::new(re[i], im[i]);
            self.phases[i] = ph[i];
        }
        self.coupling = f64_from_bits_field(v, "coupling_bits")?;
        Ok(())
    }
}

/// Directional wave packet in 2D Euclidean space-time.
#[derive(Clone, Copy, Debug)]
pub struct WavePacket {
    pub dir: [f64; 2],
    pub hz: f64,
    pub amp: f64,
    pub focus_t: f64,
    pub sigma_t: f64,
    pub phase: f64,
}

/// Finite 2D Euclidean wave-packet field evaluated at binaural receivers.
/// Inspired by harmonic-analysis local smoothing / Kakeya wave-packet geometry:
/// dispersion preserves per-packet L2 energy while reducing space-time concentration.
#[derive(Clone, Debug)]
pub struct WavePacketField {
    pub packets: Vec<WavePacket>,
    pub ear_sep: f64,
    pub speed: f64,
}

impl WavePacketField {
    pub fn focused(
        rate: u32,
        root_hz: f64,
        count: usize,
        focus_t: f64,
        sigma_t: f64,
    ) -> Result<Self> {
        check_rate(rate)?;
        let nyquist = f64::from(rate) * 0.45;
        require(
            (2..=64).contains(&count)
                && (20.0..nyquist).contains(&root_hz)
                && (0.002..=2.0).contains(&sigma_t)
                && focus_t.is_finite(),
            "invalid WavePacketField parameters",
        )?;
        let mut packets = Vec::with_capacity(count);
        for m in 0..count {
            let hz = root_hz * (1.0 + 0.5 * m as f64);
            if hz >= nyquist {
                break;
            }
            let theta = TAU * m as f64 / count as f64;
            let (s, c) = theta.sin_cos();
            packets.push(WavePacket {
                dir: [c, s],
                hz,
                amp: 1.0 / (1.0 + 0.35 * m as f64),
                focus_t,
                sigma_t,
                phase: 0.0,
            });
        }
        require(packets.len() >= 2, "too few sub-Nyquist wave packets")?;
        let norm = packets.iter().map(|p| p.amp * p.amp).sum::<f64>().sqrt();
        for p in &mut packets {
            p.amp /= norm;
        }
        Ok(Self {
            packets,
            ear_sep: 0.18,
            speed: 343.0,
        })
    }

    pub fn dispersed(&self, time_spread_s: f64, phase_chirp: f64) -> Result<Self> {
        require(
            time_spread_s.is_finite()
                && (0.0..=5.0).contains(&time_spread_s)
                && phase_chirp.is_finite(),
            "invalid wave-packet dispersion parameters",
        )?;
        let count = self.packets.len();
        let denom = count.saturating_sub(1).max(1) as f64;
        let packets = self
            .packets
            .iter()
            .enumerate()
            .map(|(m, &p)| {
                let offset = time_spread_s * ((m as f64 / denom) - 0.5) * 2.0;
                WavePacket {
                    focus_t: p.focus_t + offset,
                    phase: p.phase + phase_chirp * (m as f64).powi(2),
                    ..p
                }
            })
            .collect();
        Ok(Self {
            packets,
            ear_sep: self.ear_sep,
            speed: self.speed,
        })
    }

    pub fn sample(&self, t: f64) -> Stereo {
        let half_sep = 0.5 * self.ear_sep;
        let mut l = 0.0f64;
        let mut r = 0.0f64;
        for p in &self.packets {
            let tau_r = (p.dir[0] * half_sep) / self.speed;
            let tau_l = -tau_r;
            let dt_l = (t - p.focus_t) - tau_l;
            let dt_r = (t - p.focus_t) - tau_r;
            let env_l = (-0.5 * (dt_l / p.sigma_t).powi(2)).exp();
            let env_r = (-0.5 * (dt_r / p.sigma_t).powi(2)).exp();
            l += p.amp * env_l * (TAU * p.hz * dt_l + p.phase).cos();
            r += p.amp * env_r * (TAU * p.hz * dt_r + p.phase).cos();
        }
        [l as f32, r as f32]
    }
}

/// Optimal asymptotic modular-bootstrap spectral-gap slope constant:
/// Lambda = 12 * pi^2 / (pi^2 + 4 * arcsinh(1)^2) ≈ 9.126619.
pub fn modular_bootstrap_lambda() -> f64 {
    let a = 1.0_f64.asinh();
    12.0 * PI * PI / (PI * PI + 4.0 * a * a)
}

/// Compact 3-parameter algebraic spectral-curve resonator.
/// Quantiles of a smooth branch-cut spectral density rho(x) on [gap, cutoff]
/// determine modal spacing ratios without storing arbitrary tables.
#[derive(Clone, Debug)]
pub struct SpectralCurve {
    pub gap: f64,
    pub cutoff: f64,
    pub curvature: f64,
    pub ratios: Vec<f64>,
    pub weights: Vec<f64>,
}

impl SpectralCurve {
    pub fn new(gap: f64, cutoff: f64, curvature: f64, modes: usize) -> Result<Self> {
        require(
            (0.25..=16.0).contains(&gap)
                && cutoff > gap + 0.25
                && cutoff <= 32.0
                && (-1.5..=1.5).contains(&curvature)
                && (4..=48).contains(&modes),
            "invalid SpectralCurve parameters",
        )?;
        const STEPS: usize = 4096;
        let dx = (cutoff - gap) / STEPS as f64;
        let density = |x: f64| {
            let prod = ((x - gap) * (cutoff - x)).max(0.0);
            prod.sqrt() / x.powf(1.0 + curvature)
        };
        let mut cdf = Vec::with_capacity(STEPS + 1);
        cdf.push(0.0);
        let mut prev = density(gap);
        for i in 1..=STEPS {
            let x = gap + i as f64 * dx;
            let cur = density(x);
            let area = 0.5 * (prev + cur) * dx;
            cdf.push(cdf[i - 1] + area);
            prev = cur;
        }
        let total = *cdf.last().unwrap();
        require(total > 1e-12, "degenerate spectral curve density")?;
        for c in &mut cdf {
            *c /= total;
        }
        let mut ratios = Vec::with_capacity(modes);
        for m in 0..modes {
            let q = (m as f64 + 0.5) / modes as f64;
            let idx = cdf.partition_point(|&v| v < q).clamp(1, STEPS);
            let lo = cdf[idx - 1];
            let hi = cdf[idx];
            let frac = if hi > lo { (q - lo) / (hi - lo) } else { 0.0 };
            let x = gap + ((idx - 1) as f64 + frac) * dx;
            ratios.push(x);
        }
        let base = ratios[0];
        for r in &mut ratios {
            *r /= base;
        }
        let mut weights: Vec<f64> = ratios
            .iter()
            .map(|&r| 1.0 / (1.0 + 0.6 * (r - 1.0)))
            .collect();
        let w_sum: f64 = weights.iter().sum();
        for w in &mut weights {
            *w /= w_sum;
        }
        Ok(Self {
            gap,
            cutoff,
            curvature,
            ratios,
            weights,
        })
    }

    pub fn harmonic_control(&self) -> Self {
        let modes = self.ratios.len();
        let max_ratio = *self.ratios.last().unwrap_or(&1.0);
        let denom = modes.saturating_sub(1).max(1) as f64;
        let ratios: Vec<f64> = (0..modes)
            .map(|m| 1.0 + (max_ratio - 1.0) * (m as f64 / denom))
            .collect();
        Self {
            gap: self.gap,
            cutoff: self.cutoff,
            curvature: self.curvature,
            ratios,
            weights: self.weights.clone(),
        }
    }
}
