# BangerLab

**Evolution has a sound.**

BangerLab is an offline-first computational music laboratory in native Rust, with
Termux and Qualcomm Oryon as the first performance target. It integrates
composition, closed-loop acoustic ecologies, modular synthesis, living
mathematics, and automated evaluation in one portable zero-`unsafe` workspace:

- **GENESIS & GENOME**: Deterministic procedural composition (`phrase`, `phrase-legacy`, `slingshot`, `nocturne`, `kinetic`, `monolith`, `afterhours`, `afterhours-legacy`, `colossus`, `nca`, `undertow`), **33** built-in voice kernels (including `hyper_glass`, `prism_pluck`, `flue_organ`, `grand_piano`, and `concert_grand`), per-track studio FX (`drive`, `chorus`, `delay`, `hpf_hz`, `air`), modulated `HallReverb` & `MasterGlue`, hierarchical `ComposerGenotype` evolution (`bangerlab genome`), float32 WAV/stems, and Type-1 MIDI export.
- **AFTERGLOW, CROSSTALK & DESK**: Causal two-bar (`bangerlab afterglow`, [AFG-01](docs/experiments/afterglow-01.md)) and beat-level (`bangerlab crosstalk`, [AFG-02](docs/experiments/crosstalk-01.md)) closed-loop sound-to-score ecologies, 24-mode sympathetic `ModalChamber`, strictly causal self-sampling (`sampler.rs`), score-guided harmonic motion (`bangerlab scatter`), and an autonomous 3D STFT spectral mixing desk (`bangerlab desk`).
- **MODULAR & PROJECT EMBER**: Extensible **71**-module self-describing patch bay (`bangerlab modular`), durable pause/resume controller worlds, coupled thermodynamic reservoirs & 64-partial graph-Laplacian networks, multi-horizon `K=8` VICReg JEPA prediction, and persistent `EmberEcology` (`bangerlab modular ember ecology`, [EMBER-06..07 & ECO-01..03](docs/experiments/ember-06-ecology.md)).
- **LIVING MATHEMATICAL ORCHESTRA (Wave 1 Landed)**: Persistent three-timescale musical civilizations (`civilization.rs`, [CIV-01](docs/experiments/civilization-01.md)), integrated cross-coupled living-math engines (`living_math.rs`, [LM-01](docs/experiments/living-math-01.md)) + Wave-2 library kernels (`frontier/extended_math.rs`, [Living Mathematics Extended](docs/research/LIVING_MATHEMATICS_EXTENDED.md)), and the strongly typed multirate unified musical event & signal graph vertical slice (`unified_graph.rs`, [ADR 0003](docs/decisions/0003-unified-musical-graph.md), [UG-01](docs/experiments/unified-graph-01.md)).
- **FRONTIER**: Mathematical synthesis studies (`math demo`, `math frontier2`), verified research kernels (`frontier/lab_math.rs`, `frontier/extended_math.rs`), and a typed register VM with MAP-Elites equation evolution.
- **FOUNDRY**: Provenance-tracked synthetic, counterfactual, equation, and conditioning datasets with leakage-free family splits and exact recipe replay.
- **ORACLE**: Automated technical/spectral/structural evaluation, held-out multi-register + $2\times$-oversampled equation audits, conditioning-survival comparison, preference ledgers, and Bayesian active audition curation.
- **ATLAS**: Inverse `SpectralCurve` parameter recovery from audio and normalized pitch-class graph-Laplacian topology on scores.

Start with the [User Guide](USER_GUIDE.md) for full CLI flags, voice tables, and recipes.

## Quick start

Install Rust in Termux or on Linux. Run these commands from the repository root.

```sh
cargo build --release --locked --offline
mkdir -p runs
target/release/bangerlab generate --seed 1729 --bars 24 --composer phrase-legacy \
  --genre cinematic:0.8,hyperpop:0.6,progressive:0.25 --threads 4 \
  --out runs/glass-meridian
target/release/bangerlab generate --composer monolith --root D2 --bars 64 \
  --seed 9001 --genre industrial:0.45,cinematic:0.35,hyperpop:0.20 \
  --creativity 0.82 --threads 4 --out runs/nocturnal-monolith
target/release/bangerlab oracle evaluate runs/nocturnal-monolith/master.wav
target/release/bangerlab atlas topology runs/nocturnal-monolith/score.json
target/release/bangerlab math frontier2 --seed 1729 --out runs/frontier-02
target/release/bangerlab foundry generate --stage counterfactual --seed 1729 --render-audio --out runs/foundry-01
target/release/bangerlab oracle curate --pool runs/foundry-01/dataset.json --count 4 --out runs/audition.json
```

Choose a new output path for each run. The last file in an arrangement bundle
is `manifest.json`. It identifies the raw sum, mastered audio, MIDI, score,
and stems. `--no-stems` keeps raw and mastered WAV while omitting stem files.
The CLI accepts both bundled and editable profile files. For editable files,
copy `presets/genres` and pass its path as `--genre-dir`.

- [User guide](USER_GUIDE.md), [Current state](docs/CURRENT_STATE.md), and [Known issues](docs/KNOWN_ISSUES.md)
- [Architecture](docs/ARCHITECTURE.md), [Unified musical graph ADR](docs/decisions/0003-unified-musical-graph.md), and [Termux build](docs/BUILD_TERMUX.md)
- [Experiment index](docs/experiments/README.md) ([CIV-01](docs/experiments/civilization-01.md), [LM-01](docs/experiments/living-math-01.md), [UG-01](docs/experiments/unified-graph-01.md), [AFG-02](docs/experiments/crosstalk-01.md)) and [Frontier Mathematical Synthesis](docs/research/mathematical_synthesis/README.md)
- [Living mathematics extended](docs/research/LIVING_MATHEMATICS_EXTENDED.md), [Frontier math ledger](docs/research/frontier_math/LEDGER.md), [research backlog](docs/research/frontier_math/BACKLOG.md), and [hybrid conditioning](docs/research/HYBRID_CONDITIONING.md)
- [Prior art](docs/research/PRIOR_ART.md) and [roadmap](docs/ROADMAP.md)

## License

Licensed under the [MIT License](LICENSE).
