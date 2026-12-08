# BangerLab

**Evolution has a sound.**

BangerLab is an offline-first computational music laboratory in native Rust, with
Termux and Qualcomm Oryon as the first performance target. It connects five
environments:

- **GENESIS**: Deterministic procedural composition (`phrase`, `phrase-legacy`, `slingshot`, `nocturne`, `kinetic`, `monolith`), 20 voice kernels, FDN reverb, per-track `drive`, float32 WAV/stems, and Type-1 MIDI export.
- **FRONTIER**: Mathematical synthesis studies (`math demo`, `math frontier2`) and a typed register VM with MAP-Elites equation evolution.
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

- [User guide](USER_GUIDE.md) and [Current state](docs/CURRENT_STATE.md)
- [Architecture](docs/ARCHITECTURE.md) and [Termux build](docs/BUILD_TERMUX.md)
- [Experiment index](docs/experiments/README.md) and [Frontier Mathematical Synthesis](docs/research/mathematical_synthesis/README.md)
- [Frontier math ledger](docs/research/frontier_math/LEDGER.md), [research backlog](docs/research/frontier_math/BACKLOG.md), and [hybrid conditioning](docs/research/HYBRID_CONDITIONING.md)
- [Prior art](docs/research/PRIOR_ART.md) and [roadmap](docs/ROADMAP.md)
