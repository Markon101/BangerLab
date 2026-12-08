# Autonomous Research Backlog

Machine- and agent-consumable research queue organized across BangerLab's five interconnected environments. Each item specifies bounded inputs, controls, and acceptance criteria.

## GENESIS (Procedural Composition, Form & Memory)
- **GENESIS-MOTIF-01**: Explicit motif genealogy tree in `Score` Schema 3 (tracking parent motif ID, transformation operator `{inversion, augmentation, diminution, phase_shift, spectral_remap}`, and bar span) so `ORACLE` can evaluate exact vs perceived transformation fidelity.
- **GENESIS-AGENTS-01**: Coupled compositional agents (lead, bass, harmony, percussion) sharing live harmonic tension and energy trajectories across bar boundaries, compared against independent per-track generation controls.
- **GENESIS-THETA-01**: Finite theta-lift / lattice-sum rhythmic and microtonal pitch-set generator (`FM-2026-05`), evaluated against equal-temperament harmonic and Fibonacci controls on `ORACLE` melodic stagnation and interval entropy.

## FRONTIER (Mathematical Synthesis & Discovery)
- **FRONTIER-CASCADE-02**: Integrate `SpectralCurve` into a playable `Kind::SpectralCurve` voice or polyphonic modal bank with continuous `curvature` automation, benchmarked against `Kind::Modal`.
- **FRONTIER-VM-01**: Extend `frontier::equation::Equation` with a safe `CascadeStep` or `AdsrEnvelope` operator and use `oracle::audit_equation` inside MAP-Elites search to reject brittle 2-bin-overfitted or aliasing candidates during evolution.
- **FRONTIER-BENCH-01**: Benchmark small fixed-$N$ DFT/tensor kernels (`N = 8, 12, 16, 24, 32`) on `aarch64` Oryon against `rustfft` (`FM-2026-02`), measuring floating-point error and wall-clock ns/call.

## FOUNDRY (Synthetic Datasets, Counterfactuals & Curricula)
- **FOUNDRY-TREBLO-01**: Run controlled downstream conditioning evaluations on `runs/foundry-conditioning-01` (comparing unconditioned neural generation vs `cond-kinetic-evolving`, `cond-stagnant-loop-control`, `cond-phrase-motif`, `cond-nocturne-harmonic`, `cond-slingshot-metric`, and `cond-kinetic-cascade-lead`) and log survival via `bangerlab oracle compare-conditioning`.
- **FOUNDRY-INVERSE-01**: Generate paired `(SpectralCurve, params)` and `(Equation, audio)` training/test shards with held-out equation families (`CurriculumStage::Equations`) for symbolic parameter and inverse-synthesis recovery benchmarks.

## ORACLE (Automated Evaluation, Preference & Active Learning)
- **ORACLE-HUMAN-01**: Collect 15–25 minimal-friction ratings (`this-rocks`, `ehhh`, `nahhh`, `weird-but-interesting`) on curated batches from `oracle curate` and test leave-one-out ranking correlation of the Bayesian Ridge posterior against held-out ratings.
- **ORACLE-GAMING-01**: Construct adversarial metric-gaming tests (e.g., high-flatness noise, DC-shifted waveforms, trivial micro-transposed loops) to audit `ScoreEvaluation` and `AudioEvaluation` blind spots.

## ATLAS (Comparative Computational Musicology & Topology)
- **ATLAS-TOPO-01**: Implement discrete persistent-homology / graph-Laplacian invariants on score pitch-interval graphs (`FM-2026-06`) and compare synthetic `Atlas::Kinetic` vs `ExpressivePhrase` vs `cond-stagnant-loop-control`.
- **ATLAS-INV-01**: Baseline evolutionary/coordinate-descent inverse synthesis recovering `(gap, cutoff, curvature)` of `SpectralCurve` or `(tone, motion)` of `Voice` from target magnitude spectra.
