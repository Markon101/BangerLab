use bangerlab::frontier::{
    equation::{discover, Equation, Expression, Unit},
    primitives::{
        adaa_cubic, adaa_softsign, chain_modes, fibonacci_word, FractionalDft, Hopf, Polygon,
        RotatingNetwork, POLYGON,
    },
};
use rustfft::num_complex::Complex64;
use std::f64::consts::TAU;

#[test]
fn fractional_dft_matches_direct_dft_reversal_and_group_law() {
    let n = 16;
    let input: Vec<_> = (0..n)
        .map(|i| Complex64::new((i as f64 * 0.4).cos(), (i as f64 * 0.8).sin()))
        .collect();
    let mut transform = FractionalDft::new(n).unwrap();
    let mut output = vec![Complex64::default(); n];
    transform.apply(1.0, &input, &mut output).unwrap();
    for (k, got) in output.iter().enumerate() {
        let expected: Complex64 = input
            .iter()
            .enumerate()
            .map(|(j, x)| {
                *x * Complex64::from_polar(
                    1.0 / (n as f64).sqrt(),
                    -TAU * (j * k) as f64 / n as f64,
                )
            })
            .sum();
        assert!((expected - got).norm() < 1e-12);
    }
    transform.apply(2.0, &input, &mut output).unwrap();
    for i in 0..n {
        assert!((output[i] - input[(n - i) % n]).norm() < 1e-12);
    }
    transform.apply(-0.3, &input, &mut output).unwrap();
    let mut sum = vec![Complex64::default(); n];
    transform.apply(0.9, &output, &mut sum).unwrap();
    transform.apply(0.6, &input, &mut output).unwrap();
    for (a, b) in sum.iter().zip(output) {
        assert!((a - b).norm() < 1e-12);
    }
}

#[test]
fn geometric_fourier_coefficients_match_independent_quadrature() {
    let polygon = Polygon::new(&POLYGON).unwrap();
    let coeffs = polygon.spectrum(2, 8).unwrap();
    let samples = 131_072;
    for (harmonic, coefficient) in coeffs.into_iter().enumerate() {
        let mut expected = Complex64::default();
        for j in 0..samples {
            let phase = j as f64 / samples as f64;
            expected += Complex64::from_polar(1.0, -TAU * harmonic as f64 * phase)
                * polygon.point(phase)[2];
        }
        assert!((expected / samples as f64 - coefficient).norm() < 2e-9);
    }
    assert!(Polygon::new(&[[0.0; 3]; 3]).is_err());
}

#[test]
fn exact_radial_growth_and_network_decay_remain_bounded() {
    let mut hopf = Hopf::new(8000, 117.0, 6.0, 31.0, 0.023).unwrap();
    let mut net = RotatingNetwork::new(8000, 117.0, 1729, 0.6).unwrap();
    let e = net.energy();
    for _ in 0..4000 {
        hopf.advance();
        net.advance();
    }
    let initial = 0.023f64.powi(2);
    let target = initial / (initial + (1.0 - initial) * (-6.0f64).exp());
    assert!((hopf.radius().powi(2) - target).abs() < 1e-11);
    assert!((net.energy() - e * (-0.6f64).exp()).abs() < 1e-10);
    for _ in 0..40_000 {
        hopf.advance();
        net.advance();
    }
    assert!((hopf.radius() - 1.0).abs() < 1e-11);
    assert!(net.energy() < e * 0.002);
}

#[test]
fn finite_chain_matches_analytic_uniform_spectrum() {
    let n = 12;
    let uniform = chain_modes(&vec![0; n]).unwrap();
    assert!(uniform.residual < 1e-11);
    for (i, &e) in uniform.squared.iter().enumerate() {
        let angle = std::f64::consts::PI * (i + 1) as f64 / (n + 1) as f64;
        assert!((e - (1.45 - 0.62 * angle.cos())).abs() < 1e-11);
    }
    assert_eq!(fibonacci_word(8).unwrap(), [0, 1, 0, 0, 1, 0, 1, 0]);
    assert!(chain_modes(&fibonacci_word(48).unwrap()).unwrap().residual < 1e-10);
}

#[test]
fn equation_typechecking_causality_antialias_and_search() {
    use Expression::*;
    let mut eq = Equation {
        schema: 1,
        output: 4,
        expressions: vec![
            Lag { audio: 4 },
            Constant {
                unit: Unit::Ratio,
                value: 0.25,
            },
            Constant {
                unit: Unit::Audio,
                value: 0.5,
            },
            Gain { audio: 0, ratio: 1 },
            Sum { a: 2, b: 3 },
        ],
    };
    let mut compiled = eq.compile(8000, 110.0).unwrap();
    let mut split = eq.compile(8000, 110.0).unwrap();
    let mut out = [0.0; 19];
    let mut comparison = out;
    compiled.process(&mut out).unwrap();
    for segment in comparison.chunks_mut(6) {
        split.process(segment).unwrap();
    }
    assert_eq!(out, comparison);
    assert_eq!(out[..4], [0.5, 0.625, 0.65625, 0.6640625]);
    eq.expressions[3] = Gain { audio: 0, ratio: 2 };
    assert!(eq.compile(8000, 110.0).is_err());
    eq.expressions[3] = Sum { a: 3, b: 2 };
    assert!(eq.compile(8000, 110.0).is_err());
    eq.expressions[3] = Sum { a: 0, b: 0 };
    let mut unstable = eq.compile(8000, 110.0).unwrap();
    assert!(unstable.process(&mut [0.0; 256]).is_err());
    assert!((adaa_cubic(0.7, 0.7) - 0.343).abs() < 1e-12);
    assert!((adaa_softsign(-0.3, -0.3) - (-0.3 / 1.3)).abs() < 1e-12);
    let first = discover(1729, 64).unwrap();
    let second = discover(1729, 64).unwrap();
    assert!(first.elites.len() > 2);
    assert_eq!(
        serde_json::to_vec(&first).unwrap(),
        serde_json::to_vec(&second).unwrap()
    );
    for accepted in &first.lineage {
        if let Some(parent) = accepted.parent {
            assert!(first
                .lineage
                .iter()
                .any(|other| other.id == parent && other.id < accepted.id));
        }
    }
}
