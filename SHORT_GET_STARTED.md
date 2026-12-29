# BangerLab — Short Get Started

A compact quickstart for the current release binary (`33` built-in voices, `71` modular entries, plus the Living Mathematical Orchestra CLI: `civilization`, `orchestra`, `unified-graph`).
For exhaustive flags, voice tables, and recipes, see [USER_GUIDE.md](USER_GUIDE.md).

## 1. Build & Verify

Run from the repository root (on Termux, commonly `~/projects/BangerLab`):

```sh
cargo build --release --locked --offline
cargo test --release --locked --offline
./target/release/bangerlab --help
```

Omit `--offline` if dependencies are not cached yet.

## 2. Generate Music (Most Useful Commands)

Every command requires a **fresh** `--out` path (it refuses to overwrite existing files). Pass `--no-stems` when you only want the mix and metadata.

**Crosstalk (competing band with beat-level causal audio feedback)**
Ensembles: `velvet-band`, `neon-bounce`, `iron-choir`, `glass-quartet`.
`--root` accepts a MIDI integer (`36..=72`, e.g., `45`=A2, `48`=C3, `51`=Eb3, `54`=F#3) or a pitch name (e.g., `A2`, `C3`, `Eb3`, `F3`, `F#3`).

```sh
./target/release/bangerlab crosstalk \
  --ensemble iron-choir --seed 4409 --bars 32 --root 45 \
  --competition 0.85 --listen-coupling 0.96 --weirdness 0.58 \
  --space 0.90 --desk 0.82 --chamber 0.68 --scatter 0.52 \
  --no-stems --out runs/iron-choir
```

**Persistent Musical Civilizations (`civilization`)**
Environments: `cathedral`, `neon-club`, `glass-chamber`, `wilderness`.

```sh
./target/release/bangerlab civilization create --dir runs/civ-founder --name founder --ensemble velvet-band --env glass-chamber --seed 1729 --rate 48000
./target/release/bangerlab civilization perform --dir runs/civ-founder --id p1 --seed 1001 --bars 32 --no-stems
./target/release/bangerlab civilization branch --from runs/civ-founder --to runs/civ-cathedral --name cathedral --env cathedral
./target/release/bangerlab civilization study --out runs/civ-study --seed 1729 --rate 48000
```

**Living Mathematics Orchestra (`orchestra`) & Unified Graph (`unified-graph`)**

```sh
./target/release/bangerlab orchestra render --out runs/lm-cathedral --seed 4409 --bars 32 --root A2 --tempo 92 --rate 48000
./target/release/bangerlab orchestra ablation --out runs/lm-ablation --seed 20261229 --bars 16 --rate 48000
./target/release/bangerlab unified-graph demo --out runs/ug-closed --seed 1729 --rate 48000
./target/release/bangerlab unified-graph inspect runs/ug-closed/graph.json --capability feedback_breaker --from score_source --to memory_slot
```

**Afterglow (closed-loop 2-bar ecology) & Classic GENESIS (`generate`)**

```sh
./target/release/bangerlab afterglow \
  --style obsidian --seed 73317 --bars 32 --root 43 \
  --listen-coupling 0.94 --weirdness 0.62 --sustain 0.88 \
  --no-stems --out runs/obsidian

./target/release/bangerlab generate \
  --composer monolith --root D2 --bars 64 --seed 9001 \
  --genre industrial:0.45,cinematic:0.35,hyperpop:0.20 \
  --threads 4 --no-stems --out runs/monolith
```

## 3. Mix, Audition, Analyze & Research

```sh
./target/release/bangerlab desk runs/monolith --out runs/monolith-3d
./target/release/bangerlab synth --instrument cascade --note A2 --duration 6 --out runs/cascade.wav
./target/release/bangerlab math frontier2 --seed 202612 --rate 48000 --out runs/frontier2
./target/release/bangerlab modular catalog
./target/release/bangerlab oracle evaluate runs/iron-choir/master.wav
./target/release/bangerlab atlas topology runs/iron-choir/score.json
python3 scripts/verify-bundle.py runs/monolith
```

## 4. Save Only Lossless FLACs (Low Storage)

Set `STUDY_DIR="${BANGERLAB_STUDY_DIR:-/sdcard/Download/BangerLab}"` (use an OS-appropriate directory outside Git on desktop; `/sdcard/Download/BangerLab` is the Termux default).

```sh
STUDY_DIR="${BANGERLAB_STUDY_DIR:-/sdcard/Download/BangerLab}"
ffmpeg -v error -i runs/iron-choir/master.wav \
  -c:a flac -sample_fmt s32 -bits_per_raw_sample 24 -compression_level 8 \
  -metadata title="Iron Choir" -metadata artist="BangerLab" \
  "$STUDY_DIR/crosstalk_iron-choir_A2_84bpm_32b_s4409.flac"
ffmpeg -v error -i "$STUDY_DIR/crosstalk_iron-choir_A2_84bpm_32b_s4409.flac" -f null -
```

Naming scheme: `<engine>_<variant>_<root>_<bpm>bpm_<bars>b_s<seed>.flac` (ASCII, no spaces, `#`→`s`, `b` for flats).
Keep exported audio outside Git (for example, under `$BANGERLAB_STUDY_DIR`, or Termux example folders such as `/sdcard/Download/BangerLab/All-Songs-FLAC/` and `/sdcard/Download/BangerLab/2026-12-29_living-orchestra/`).

## 5. Where to Read More

- [USER_GUIDE.md](USER_GUIDE.md) · [docs/CURRENT_STATE.md](docs/CURRENT_STATE.md) · [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) · [docs/ROADMAP.md](docs/ROADMAP.md) · [docs/KNOWN_ISSUES.md](docs/KNOWN_ISSUES.md)
- Campaign reports & ADR: [CIV-01](docs/experiments/civilization-01.md) · [LM-01](docs/experiments/living-math-01.md) · [UG-01](docs/experiments/unified-graph-01.md) · [ADR 0003](docs/decisions/0003-unified-musical-graph.md)
- Research surveys: [WAVE_FIELD_AND_SPATIAL.md](docs/research/WAVE_FIELD_AND_SPATIAL.md) · [EXPERIMENTAL_THEORY_AND_SYNTH.md](docs/research/EXPERIMENTAL_THEORY_AND_SYNTH.md) · [FRONTIER_MATH_SYNTHESIS_SURVEY.md](docs/research/FRONTIER_MATH_SYNTHESIS_SURVEY.md) · [LIVING_MATHEMATICS_EXTENDED.md](docs/research/LIVING_MATHEMATICS_EXTENDED.md)
