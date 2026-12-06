# BangerLab Genesis

**Evolution has a sound.**

BangerLab is an offline computational music laboratory for native Rust, with
Termux and Qualcomm Oryon as the first performance target. Genesis turns an
editable genre blend into a seeded score, a stereo float master, MIDI, and
sample-aligned stems. The Frontier lab runs mathematical synthesis studies
and evolves typed equations with reproducible controls.

## Quick start

Install Rust in Termux or on Linux. Run these commands from the repository root.

```sh
cargo build --release --locked
mkdir -p runs
target/release/bangerlab generate --seed 1729 --bars 24 \
  --genre cinematic:0.8,hyperpop:0.6,progressive:0.25 --threads 4 \
  --out runs/glass-meridian
target/release/bangerlab analyze runs/glass-meridian/master.wav
target/release/bangerlab generate --composer slingshot --root D3 --bars 64 \
  --seed 2699 --genre hyperpop:0.75,progressive:0.25 --creativity 0.83 \
  --threads 4 --out runs/gravity-assist
target/release/bangerlab generate --composer kinetic --root A3 --bars 64 \
  --seed 4099 --genre hyperpop:0.85,progressive:0.15 --creativity 0.80 \
  --threads 4 --out runs/chromashift
target/release/bangerlab patch inspect presets/graphs/arc-echo.json
target/release/bangerlab synth --patch presets/graphs/arc-echo.json \
  --duration 6 --out runs/arc-echo.wav
target/release/bangerlab math demo --out runs/frontier
target/release/bangerlab math evolve --budget 256 --out runs/equations
target/release/bangerlab math evaluate presets/experiments/difference-product.json
```

Choose a new output path for each run. The last file in an arrangement bundle
is `manifest.json`. It identifies the raw sum, mastered audio, MIDI, score,
and stems. `--no-stems` keeps raw and mastered WAV while omitting stem files.
The CLI accepts both bundled and editable profile files. For editable files,
copy `presets/genres` and pass its path as `--genre-dir`.

- [Current state](docs/CURRENT_STATE.md) and [architecture](docs/ARCHITECTURE.md)
- [Termux build](docs/BUILD_TERMUX.md) and [performance](docs/PERFORMANCE.md)
- [Experiment index](docs/experiments/README.md) and [Frontier Mathematical Synthesis](docs/research/mathematical_synthesis/README.md)
- [Prior art](docs/research/PRIOR_ART.md) and [roadmap](docs/ROADMAP.md)
