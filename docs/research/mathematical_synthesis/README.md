# Frontier Mathematical Synthesis

Research index for BangerLab's opt-in native mathematical synthesis program.
Start with the [source audit](SOURCES.md), [prior art](../PRIOR_ART.md), and
[FMS-01 measurements](../../experiments/frontier-01.json).

## Replay

```sh
bangerlab math demo --seed 1729 --rate 48000 --out runs/frontier-genesis
bangerlab math evolve --seed 1729 --budget 512 --out runs/equation-genesis
bangerlab math evaluate runs/equation-genesis/equation-2-0.json
bangerlab math render runs/equation-genesis/equation-2-0.json \
  --hz 110 --duration 8 --out runs/evolved-2-0.wav
scripts/compare-equations.sh target/release/bangerlab runs/frontier-controls
```

## Implemented studies

| Primitive | Mathematical and numerical result |
|---|---|
| Supercritical Hopf | `q = r²` follows the exact logistic step. Phase shear integrates `1-q` over that step. The one-second 110 Hz test produced 110 positive crossings and radius approached one. Independent tests check intermediate radius. |
| Geometric oscillator | Closed 3D path with constant arc-length velocity. The Fourier coefficients are the DFT-like sum of continuous slope jumps divided by `-(2πk)²`, evaluated at their exact phases. On a bin-centered high-note probe with an off-table phase offset, residual outside retained harmonics moved from −28.09 to −145.48 dBc. It retains four partials. This controlled stationary result cannot predict an alias floor for moving edges. |
| Fractional DFT | Unit-normalized finite DFT spectral power on the principal branch. Powers 0–3 are combined using four eigenvalue projectors. From `F²x[n] = x[-n mod N]`, `F³` reuses the single forward transform in reverse index order. For the length-128 chirp at order ±0.63, max roundtrip error was `7.85e-16`. A separate direct DFT test checks the order-one endpoint and group law. FFT count fell from two to one. Wall-clock improvement remains unmeasured. |
| Aperiodic finite resonator | A Fibonacci substitution word supplies 48 onsite stiffnesses in a finite open tridiagonal chain. A periodic prefix uses the same number of each symbol and identical coupling. Eigenpair max absolute residual was `9.66e-14` in the aperiodic case. The mean difference between sorted squared modal frequencies was 0.01574 in model units. |
| Energy-aware neural dynamics | Frozen seeded tanh angle laws select orthogonal rotations in 4D. With damping, squared norm matched analytic decay to roughly `2.7e-13` over a one-second probe with zero detected energy increases. This is a native architectural stability baseline with randomized weights. |
| Quadratic difference product | Digital multiplication of 3× and 4× the root yielded half the probe energy at the 1× difference and half at the 7× sum, to within `9e-10` absolute share. |
| Generalized antialiasing | For a cubic, the first ADAA divided difference simplifies to `(x+y)(x²+y²)/4`. The folded third improved from −9.54 to −15.91 dBc while the wanted fundamental decreased 3.61 dB. A softsign operator has a near-equality midpoint limit. These are stateless waveshapers, with tonal and half-sample effects to account for before using them in feedback. |

`impossible-orbit.wav` layers a 3D polygon projection with a sheared radial
limit cycle and a rotating network. A Fibonacci word shapes the rhythm.
The finite-chain pair, digital product and chirp study are separate auditory
controls. The chirp demo reads finite transformed tiles with envelopes.
24-bit FLAC listening copies are in `<EXPORT_DIR>/Frontier`.
Listening remains pending.

## Equation discovery and agent proposals

An equation is JSON with `schema: 1`, `expressions` and `output`.
Use the [digital product](../../../presets/experiments/difference-product.json)
as a compact example. Values are tagged Audio, Hertz, Turns, or Ratio.
An operation validates both units and dependency direction. `lag` reads a
zero-initialized previous sample and may reference a later audio register.
All lag writes commit after the current sample. A hold updates on an explicit
sample clock. Bounds are 96 registers, 192 weighted operations per frame,
validated phase frequencies, and a runtime finite/magnitude guard.

The evaluator measures RMS, peak, harmonic centroid, out-of-harmonic
energy and retention of fundamental energy across two pitch probes.
The out-of-harmonic measure includes inharmonicity and potential folded
energy. Distinguishing those mechanisms needs a higher-rate reference.
The within-cell score considers level, pitch consistency, peak and a
weighted operation-cost proxy. Cost is not scheduler timing. The archive
records seed, ancestry, equations, descriptor bins and rejected count.

With 256 draws per strategy and eight matched seeds, elite ancestry filled
7.75 of 25 bins on average, versus 5.125 for independent mutation from the
common starting equation. Ancestry filled more bins on all eight tested
seeds. The result applies to this grammar and descriptor grid. At seed 1729
and budget 512, ancestry filled nine bins and rejected 154 candidates.
The short rejection criterion catches silence, excess peak and early
nonfinite/runaway state. High inharmonicity can game occupancy, and
applying selected equations at different roots can change their characters.
Audio audition and extended held-out checks precede promotion.

An agent can submit typed equation JSON to `math evaluate`, see the same
evaluator results, iterate, and export a candidate to WAV without running
arbitrary source code. Future agent comparisons should preserve each proposal,
budget, and scoring output. The first experiments compare local mutation
strategies. No external model or autonomous proposer was run.

## Next experiments

- Match the Fibonacci and periodic audio pair in level and randomize labels.
  Compare pulse sustain, modal spacing, perceived pitch and stereo depth.
- Use 2×/4× calibrated references for alias checks on detuned and swept notes.
  Compare the cubic result with tone compensation and latency-matched controls.
- Test selected candidate equations at held-out bass, lead and upper registers,
  with durations long enough to reveal state growth. Add per-candidate
  benchmark timing and human usefulness tags before widening niches.
- Compare the 4D contractive network with fitted couplings and with an
  uncoupled modal baseline on the same nonlinear physical target. Compare
  direct analytic normal-form steps with measured numerical integrators.
- Explore polyhedral sections and higher-dimensional closed paths, along with
  finite 2D/3D substitution networks. Use the source-specific controls before
  attempting infinite spectral certification or claiming paper replication.

## Preserved discoveries

Two equation descendants are versioned alongside a harmonic graph from the
separate additive search. Both equation auditions use 146.83 Hz to expose how
the cells differ away from the search frequencies. Cell 0/0 is four ancestry
steps from its initial variant and places 97% of probe energy at the
fundamental. Cell 4/3 has eight ancestry steps and places roughly 62% of
probe energy outside the counted harmonics. Their digests, lineage and
listening paths are in the [discovery manifest](../../experiments/discoveries.json).
