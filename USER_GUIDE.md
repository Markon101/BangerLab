# BangerLab User Guide

**Evolution has a sound.**

BangerLab is an offline-first, native-Rust computational music laboratory designed for Termux (`aarch64-linux-android`) and Linux. It integrates composition, closed-loop acoustic ecologies, modular synthesis, living mathematics, and automated evaluation in a single binary (`bangerlab`):

- **GENESIS**: Deterministic multi-track procedural composition (11 `--composer` modes), **33** built-in voice kernels (including `hyper_glass`, `prism_pluck`, `flue_organ`, `grand_piano`, and `concert_grand`), studio track FX (`drive`, `chorus`, `delay`, `hpf_hz`, `air`), modulated `HallReverb` & `MasterGlue`, float32 WAV/stems, and Type-1 MIDI export.
- **AFTERGLOW, CROSSTALK & DESK**: Strictly causal two-bar (`bangerlab afterglow`) and beat-level (`bangerlab crosstalk`) closed-loop sound-to-score ecologies, 24-mode `ModalChamber`, causal self-sampling (`sampler.rs`), score-guided harmonic motion (`bangerlab scatter`), and an autonomous 3D STFT spectral mixing desk (`bangerlab desk`).
- **MODULAR & PROJECT EMBER**: Extensible **71**-module self-describing patch bay (`bangerlab modular`), durable pause/resume controller worlds (`modular world`), coupled reservoirs & 64-partial Laplacian networks + multi-horizon `K=8` JEPA (`modular ember study`), and persistent musical ecologies (`modular ember ecology`).
- **LIVING MATHEMATICAL ORCHESTRA**: Persistent musical civilizations (`bangerlab civilization`, [CIV-01](docs/experiments/civilization-01.md)), cross-coupled living-math engines (`bangerlab orchestra`, [LM-01](docs/experiments/living-math-01.md)) + Wave-2 library kernels (`frontier/extended_math.rs`), and the typed multirate unified musical graph vertical slice (`bangerlab unified-graph`, [ADR 0003](docs/decisions/0003-unified-musical-graph.md), [UG-01](docs/experiments/unified-graph-01.md)).
- **GENOME**: Hierarchical `ComposerGenotype` representation (`bangerlab genome`) with configurable grounding (`grounded`, `adaptive`, `exploratory`, `frontier`), structural mutation, cross-lineage subsystem crossover, and 4-archive evolutionary search.
- **FRONTIER**: Mathematical sound synthesis primitives (`Hopf`, `Polygon`, `FractionalDft`, Fibonacci `Modes`, `RotatingNetwork`, `SpectralCascade`, `WavePacketField`, `SpectralCurve`), verified research kernels (`frontier/lab_math.rs`, `frontier/extended_math.rs`), and a typed register VM with MAP-Elites equation evolution.
- **FOUNDRY**: Provenance-tracked synthetic, counterfactual, equation, and hybrid-conditioning datasets with leakage-free family-grouped `train`/`val`/`test` splits and bit-identical recipe replay.
- **ORACLE**: Automated technical/spectral audio evaluation, symbolic anti-stagnation and coherence scoring, held-out multi-register + $2\times$-oversampled equation audits, conditioning-survival telemetry, minimal-friction human rating ledgers, and Bayesian active audition curation.
- **ATLAS**: Inverse `SpectralCurve` parameter recovery from audio spectra and normalized pitch-class graph-Laplacian topology on symbolic scores.

---

## Table of Contents

1. [Build & Verification](#1-build--verification)
2. [Quick Reference: Top-Level Commands](#2-quick-reference-top-level-commands)
3. [GENESIS: Composing & Rendering Songs](#3-genesis-composing--rendering-songs)
4. [Voices, Patches & Sound Design](#4-voices-patches--sound-design)
5. [Closed-Loop Ecologies, 3D Desk & Scatter (`afterglow`, `crosstalk`, `desk`, `scatter`)](#5-closed-loop-ecologies-3d-desk--scatter-afterglow-crosstalk-desk-scatter)
6. [Modular Runtime, Project Ember & Persistent Ecology (`bangerlab modular`)](#6-modular-runtime-project-ember--persistent-ecology-bangerlab-modular)
7. [Living Mathematical Orchestra (`civilization`, `orchestra`, `unified-graph`)](#7-living-mathematical-orchestra-civilization-orchestra-unified-graph)
8. [FRONTIER: Mathematical Synthesis (`bangerlab math`)](#8-frontier-mathematical-synthesis-bangerlab-math)
9. [ORACLE: Evaluation, Audits & Active Curation (`bangerlab oracle`)](#9-oracle-evaluation-audits--active-curation-bangerlab-oracle)
10. [FOUNDRY: Synthetic & Counterfactual Datasets (`bangerlab foundry`)](#10-foundry-synthetic--counterfactual-datasets-bangerlab-foundry)
11. [ATLAS: Inverse Synthesis & Topology (`bangerlab atlas`)](#11-atlas-inverse-synthesis--topology-bangerlab-atlas)
12. [Analysis, Benchmarking & Search Utilities](#12-analysis-benchmarking--search-utilities)
13. [Practical Recipes](#13-practical-recipes)
14. [Guardrails, Formats & Troubleshooting](#14-guardrails-formats--troubleshooting)

---

## 1. Build & Verification

Run from the repository root:

```sh
cargo build --release --locked --offline
cargo test --release --locked --offline
rustfmt --edition 2021 --check <modified .rs files>
target/release/bangerlab --help
```

Omit `--offline` if the Cargo cache is not yet populated. Wave 1 & 2 modules and tests are `rustfmt --edition 2021 --check` clean; formatting on pre-existing untouched legacy `.rs` files remains deferred. See [docs/BUILD_TERMUX.md](docs/BUILD_TERMUX.md) for Oryon native-CPU benchmarking instructions.

Independent bundle verification (checks sample counts, stem-sum reconstruction of `raw.wav`, and MIDI tracks/conductor events):

```sh
python3 scripts/verify-bundle.py runs/<bundle-dir>
```

---

## 2. Quick Reference: Top-Level Commands

| Command | Purpose |
|---|---|
| `generate` | Compose a score and render WAV/stems/MIDI bundle in one step |
| `compose` | Write a versioned symbolic `score.json` without rendering audio |
| `render` | Render a saved (or edited) `score.json` into audio and MIDI |
| `synth` | Audition a single voice kernel or typed signal `Patch` to stereo float WAV |
| `patch` | `validate` or `inspect` a typed signal graph JSON |
| `evolve` | Evolve 16-partial additive signal patches via MAP-Elites |
| `analyze` | Summarize a `score.json` or compute acoustic statistics on a WAV |
| `bench` | Time in-memory multithreaded rendering across worker counts |
| `experiment` | Run bounded reproducible baseline experiments (`experiment neural`) |
| `math` | Frontier mathematical synthesis studies, equation VM, and evolution |
| `oracle` | Acoustic/score evaluation, equation audits, conditioning survival, rating & curation |
| `foundry` | Generate and replay provenance-tracked synthetic/counterfactual datasets |
| `atlas` | Inverse `SpectralCurve` fitting (`invert-spectrum`) and score Laplacian `topology` |
| `genres` | Print bundled genre IDs |
| `story` | Compose Borrowed Light, a 128-bar development of Prism Relay |
| `orchestrate` | Shape timbre, gates, stereo motion and rhythmic density around tension arcs |
| `tension` | Add a controlled approach and delayed resolution over the existing harmony |
| `reprise` | Bring an earlier motif back in another instrument at later peaks and returns |
| `dialogue` | Write three-note exchanges between two existing pitched parts |
| `ensemble` | Shape note velocities around two named players |
| `vary` | Write a variation of a saved score and print a recall report |
| `nca-trace` | Export the NCA's warmup and song states from a saved score |
| `instruments` | Print versioned factory presets for all 33 built-in voice kernels |
| `genome` | Export founding `ComposerGenotype`s (`founders`), execute (`compose`/`render`), or evolve (`evolve`) composers |
| `modular` | Inspect the 71-module catalog, validate/auto-wire JSON graphs, run persistent `world`s, and run Project Ember / `EmberEcology` studies |
| `desk` | Run the autonomous 3D acoustic world and STFT spectral mixing desk over an exported bundle |
| `afterglow` | Compose and render a causal two-bar sound-to-score ecology with self-sampling (`AFG-01`) |
| `crosstalk` | Compose and render a beat-level competing five-musician band ecology (`AFG-02`) |
| `civilization` | Create, perform, branch, transmit, compare, inspect, and run studies for persistent musical civilizations (`CIV-01`) |
| `orchestra` | Render or run matched-seed ablations for the cross-coupled Living Mathematics orchestra (`LM-01`) |
| `unified-graph` | Run the multirate demo, validate, or inspect typed unified musical event & signal graphs (`UG-01`) |
| `scatter` | Move overtones of pitched stems in an exported bundle and optionally layer additive Voltage (`PAR-03`) |

---

## 3. GENESIS: Composing & Rendering Songs

### Generate a batch with fresh seeds

```bash
COUNT=3 MIN_BARS=12 MAX_BARS=20 bash scripts/random-songs.sh
```

The script draws each seed from the operating system and varies the
composer, genre blend, creativity, and bar count. Set `COMPOSER`, `GENRE`,
`CREATIVITY`, or `ROOT` to fix those choices. Equal bar bounds give an exact
bar count. Set `KEY_STRENGTH` to tune the selected melody targets. Extra
arguments go to `bangerlab generate`.

```bash
COMPOSER=nca GENRE='hyperpop:0.7,progressive:0.3' MIN_BARS=16 MAX_BARS=16 \
  bash scripts/random-songs.sh --nca-steps-per-bar 4 --nca-readout step
```

Each run prints the paths to `bundle/master.wav` and `replay.sh`. Replay
with `bash path/to/replay.sh path/to/new-bundle`. See
`bash scripts/random-songs.sh --help` for output, binary, and render settings.

### `generate`

```sh
bangerlab generate [OPTIONS] --out <OUT>
```

| Option | Default | Description |
|---|---|---|
| `--composer <METHOD>` | `phrase` | `phrase`, `phrase-legacy`, `slingshot`, `nocturne`, `kinetic`, `monolith`, `afterhours`, `afterhours-legacy`, `colossus`, `nca`, `undertow` |
| `--memory` | Off except in Afterhours | Recall earlier lead figures |
| `--long-bass` | Off except in Afterhours | Tune existing sub impacts and add a held rumble in a suitable quiet passage |
| `--key-strength <0..1>` | 0 | Pull selected melody targets toward the tonic scale and the active chord |
| `--nca-reset-sections` | Off | Reset the automaton to its opening state after warmup at each section boundary |
| `--nca-warmup-steps <N>` | 0 | Run up to 4,096 silent updates before the song |
| `--nca-pregen-steps <N>` | 0 | Precompute up to 8,192 song updates. The score is identical to the streamed version |
| `--nca-steps-per-bar <N>` | 3 | Run 1–32 updates per bar |
| `--nca-readout <MODE>` | `bar` | `bar` uses the final state of each bar. `step` uses the state for each note's onset |
| `--seed <SEED>` | `1729` | Deterministic SplitMix64 master seed |
| `--bars <BARS>` | `16` | Score length (`1..=256` bars) |
| `--genre <BLEND>` | `cinematic:0.8,hyperpop:0.6` | Weighted genre blend (`id:weight,...`) |
| `--genre-dir <DIR>` | *(none)* | Directory of custom `<id>.json` genre profiles |
| `--creativity <0..1>` | `0.65` | Exploration / motif variation weight (`0.0..=1.0`) |
| `--root <NOTE>` | *(auto)* | Tonic as MIDI number (`36..=69` for Atlas/`undertow`/`nca`, `0..=127` for `phrase`/`phrase-legacy`) or pitch name (e.g., `D2`, `F#3`, `A3`, `Bb2`) |
| `--fixed-gate <TICKS>` | *(none)* | Force all pitched note durations to `N` ticks (`960` ticks = 1 quarter). Mutually exclusive with `--gate-quantum` |
| `--gate-quantum <TICKS>` | *(none)* | Round all pitched note durations to nearest multiple of `N` ticks (`240` = 16th note) |
| `--random-voices` | `false` | Draw compatible pitched presets once per track from the song seed (leaves percussion/sub/FX intact) |
| `--voice-seed <SEED>` | *(none)* | Choose a separate voice casting seed (implies `--random-voices`) |
| `--rate <HZ>` | `48000` | Sample rate (`8000..=192000`) |
| `--threads <N>` | `2` | Track render worker threads (`1..=64`) |
| `--memory-mib <MIB>` | `96` | Preflight engine RAM budget (`4..=1024`) |
| `--slab <FRAMES>` | `8192` | Processing block size (`128..=65536` frames) |
| `--no-stems` | `false` | Skip writing per-track `stems/*.wav` (still writes `raw.wav` and `master.wav`) |
| `--out <DIR>` | *(required)* | Fresh output directory (must not exist yet) |

### Composers (`--composer`)

| Value | Schema | Character & Structure |
|---|---|---|
| `phrase` | 1 | Default expressive beam-search composer in `4/4` with varied note gates and pad ties |
| `phrase-legacy` | 1 | Exact Genesis 0.1.0 replay (reproduces *Glass Meridian* and *Iron Aurora* byte-for-byte) |
| `slingshot` | 2 | Mixed-meter (`7/8`, `4/4`, `5/4`, `3/4`) accelerating build and peak energy |
| `nocturne` | 2 | Slower `6/8`, `5/4`, `4/4` harmonic drift with common tones sustained across barlines |
| `kinetic` | 2 | High-energy mixed-meter form (`7/8` intro, `4/4` drops, `5/4` break, `6/8` coda), risers, crashes, pitch glides, `tone`/`motion` automation, and `+2` semitone key lift |
| `monolith` | 2 | Lower-register (`D2..C3`) modern electronic arrangement: rest-driven `Cascade` hooks, sidechained 48-partial `SpectralPad`, `WavePacket` impacts, `Reese` sub/unison bass, `PunchKick`, `CrispSnare`, swung microtimed hats, track `drive`, 2-beat pre-drop silence breath, and a 1-bar false drop + key lift |
| `afterhours` | 2 | Dark electronic studio arrangement with musical memory, tuned drops, and held rumble where there is space |
| `afterhours-legacy` | 2 | Original Afterhours arrangement for replay and for applying one variation at a time |
| `undertow` | 2 | Sustained lead, changing harmony and a rhythm section that responds to suspension and silence |
| `nca` | 2 | A persistent neural cellular automaton sets lead pitches and accents over an Afterhours backing |
| `colossus` | 2 | 14-track widescreen orchestral/hybrid cinematic architecture (`master_glue: true`, `4/4->6/8->5/4->4/4` transitions, `AnalogBrass` braaams, `AirChoir`+`Formant`, `Cascade`, `Orbit`, `SubBoom`) |

### Undertow

Held notes and rests can change the next chord or the moment the drums
arrive. To replay the native arrangement of Slow Glass, choose unused
paths in your shared BangerLab directory.

```sh
d=/sdcard/Download/BangerLab
bangerlab generate --composer undertow --bars 28 --seed 7319 --root F3 \
  --genre ambient:0.73,cinematic:0.27 --creativity .67 \
  --coupling .85 --sustain .82 --undertow-trace "$d/slow-glass-trace.json" \
  --out "$d/slow-glass"
```

Adjust `--sustain` to change the length of held notes and harmony.
Adjust `--coupling` to change how strongly the arrangement responds to
the lead. Both accept 0–1. The trace records the decisions before optional
score edits. See [Undertow](docs/experiments/undertow-01.md) to add
the sampled stereo responses and cut-up hook from the study.

### `genome` (Emergent Evolutionary Composition)

```sh
bangerlab genome founders --out runs/founders
bangerlab genome evolve --mode adaptive --generations 4 --population 12 --seed 202612 --out runs/evo-adaptive
bangerlab genome render runs/evo-adaptive/genotypes/cinematic_scale-gen04-m09.genotype.json \
  --bars 128 --root E2 --seed 14101 --rate 48000 --threads 4 --no-stems --out runs/evolved-track
```

### `compose` & `render`

Separate symbolic generation from audio rendering to inspect or hand-edit `score.json`:

```sh
bangerlab compose --composer monolith --root D2 --bars 64 --seed 9001 \
  --genre industrial:0.45,cinematic:0.35,hyperpop:0.20 --out runs/my-score.json

bangerlab render runs/my-score.json --threads 4 --no-stems --out runs/my-render
```

`render` accepts `[--fixed-gate <N> | --gate-quantum <N>]`, `[--random-voices | --voice-seed <SEED>]`, `--rate`, `--threads`, `--memory-mib`, `--slab`, `--no-stems`, and `--out <DIR>`.

### Bundle Output Layout

Every `generate` or `render` directory contains:
- `master.wav`: Stereo 32-bit float audio after per-channel soft-knee headroom stage above `0.80` (with 6 s release tail).
- `raw.wav`: Exact canonical float32 sum of all tracks (plus `reverb` return when any track has `reverb > 0`).
- `stems/*.wav`: Sample-aligned float32 track stems + `stems/{N+1}-reverb.wav` (unless `--no-stems`).
- `score.json`: Full versioned score, embedded track instruments, automation, and mixer settings.
- `score.mid`: Type-1 Standard MIDI File following the conductor tempo/meter changes.
- `manifest.json`: Final completion marker with SHA/digest metadata, note rounding stats, and render telemetry.

---

## 4. Voices, Patches & Sound Design

### `genres` & `instruments`

```sh
bangerlab genres       # Lists: ambient, cinematic, hyperpop, industrial, progressive
bangerlab instruments  # Prints JSON presets for all 33 built-in voice kinds
```

### Built-In Voice Kernels (`Kind`)

| Category | `kind` | Attack / Release (s) | Default `tone` / `motion` | Synthesis Design |
|---|---|---|---|---|
| **Melodic / Pad** | `neural` | 0.018 / 0.39 | 0.57 / 0.60 | FFT-pruned baked tables from a fitted neural waveshape |
| | `additive` | 0.28 / 0.71 | 0.46 / 0.53 | 12 detuned stereo harmonic resonators |
| | `waveguide` | 0.003 / 0.58 | 0.50 / 0.27 | Plucked filtered delay-line waveguide with allpass fractional tuning |
| | `modal` | 0.004 / 0.93 | 0.55 / 0.35 | 6 inharmonic struck modal resonators |
| | `swell` | 0.18 / 0.34 | 0.60 / 0.67 | Dual-lowpass filtered noise + rising sine sweep + tremolo |
| | `orbit` | 0.009 / 0.13 | 0.61 / 0.68 | Bandlimited Fourier projection of a 3D closed polygon path |
| | `formant` | 0.056 / 0.27 | 0.52 / 0.75 | PolyBLEP saw + breath noise into 4 resonant vowel bandpass filters |
| | `cross_pm` | 0.007 / 0.38 | 0.48 / 0.65 | Feedback cross-phase-modulation FM operator pair |
| | `cascade` | 0.045 / 0.65 | 0.62 / 0.68 | 16-shell skew-symmetric nonlinear triad energy cascade |
| | `spectral_pad` | 0.32 / 1.10 | 0.50 / 0.66 | 48-partial additive bank with continuous stretch $\beta$ and 2 moving spectral formants |
| | `wave_packet` | 0.018 / 0.85 | 0.54 / 0.65 | 16-mode `SpectralCurve` binaural Gaussian wave-packet bursts |
| | `analog_brass` | 0.038 / 0.48 | 0.56 / 0.62 | Fat polyBLEP saw brass stack with filter contour |
| | `air_choir` | 0.11 / 0.72 | 0.54 / 0.68 | Stereo detuned saw + breath noise + vibrato formant air |
| | `hyper_glass` | 0.14 / 1.15 | 0.56 / 0.64 | 7 asymmetrically detuned stereo PolyBLEP supersaw voices + sub-octave sine anchor + upper shimmer partials + dual stereo SVF |
| | `prism_pluck` | 0.002 / 0.72 | 0.60 / 0.52 | Stereo 2-operator FM glass transient into detuned stereo bell/pluck carrier with held-note shimmer bloom |
| **Bass** | `bass` | 0.008 / 0.11 | 0.66 / 0.43 | PolyBLEP saw + resonant body lowpass + fundamental sine |
| | `reese` | 0.012 / 0.24 | 0.48 / 0.58 | 5-voice stereo detuned polyBLEP unison + mono sub-sine + stereo SVF envelope + saturation |
| | `pulse_bass` | 0.002 / 0.12 | 0.54 / 0.52 | Punchy analog pulse/sub bass with tight attack transient |
| | `tuned_drop` | 0.025 / 1.15 | 0.42 / 0.57 | Pitched descending mono sub impact that settles on the note pitch (triggers sidechain ducking like `sub_boom`) |
| | `rumble` | 0.52 / 1.20 | 0.53 / 0.53 | Pitched held center sub with slowly moving spectral emphasis in its harmonics |
| **Keyboard / Organ** | `pipe_organ` | 0.045 / 0.32 | 0.58 / 0.32 | Cathedral-style pedal and principal ranks with a wind swell |
| | `flue_organ` | 0.022 / 0.28 | 0.52 / 0.56 | Wind pressure, delayed jet flow, speaking chiff, and three resonant pipe ranks |
| | `concert_grand` | 0.008 / 0.44 | 0.50 / 0.44 | Velocity-sensitive hammer, coupled unison strings, and shared modal soundboard |
| | `grand_piano` | 0.003 / 0.31 | 0.57 / 0.41 | Velocity-shaped strike with stretched string partials and unison beating |
| **Percussion** | `kick` | 0.0015 / 0.28 | 0.52 / 0.50 | Clean exponential pitch-sweep sine + transient click |
| | `punch_kick` | 0.001 / 0.34 | 0.58 / 0.55 | Two-stage pitch-drop saturated sub body + highpassed beater transient |
| | `snare` | 0.001 / 0.22 | 0.55 / 0.55 | Dual-tone body + bandpassed noise |
| | `crisp_snare` | 0.001 / 0.28 | 0.60 / 0.55 | Pitch-dropped shell + 3 micro-flammed bursts + soft-clipped stereo wire tail |
| | `gated_snare` | 0.001 / 0.34 | 0.62 / 0.58 | Dual-shell slap + multi-clap stereo gated noise burst |
| | `hat` | 0.001 / 0.11 | 0.68 / 0.34 | Highpassed noise + metallic XOR pulse pair |
| | `crash` | 0.002 / 1.85 | 0.62 / 0.55 | Bandpassed noise + 6 stereo inharmonic partials + shimmer |
| | `sub_boom` | 0.002 / 1.85 | 0.46 / 0.58 | Deep 33 Hz+ cinematic sub-drop + resonant shell + low air boom |
| **Transition** | `riser` | 0.04 / 0.045 | 0.65 / 0.72 | Dual detuned sweeping polyBLEP saws + SVF bandpass whoosh + accelerating tremolo |

### Concert Grand voicing

Put the six normalized physical controls under `instrument.piano_model`.
The factory preset from `bangerlab instruments` supplies all six. Use
`synth --instrument concert_grand --note C3 --velocity 48` for a softer
strike and change the velocity to 104 for a harder one. An editable
preset can be supplied in place of the instrument name.

```sh
python3 scripts/evolve-concert-grand.py --refs runs/piano-references --out runs/concert-search
```

The search fits an acoustic branch to recorded-note features, compares
an equal-budget random sample, and searches a wider range for a novel
voicing. The exported presets work in `synth` and score tracks. See the
[recording names and comparison method](docs/experiments/concert-grand-01.md).

### Keyboard preset search

```sh
python3 scripts/evolve-keyboards.py --out runs/keyboard-search
```

The search writes playable factory, evolved, and random-control presets
and the full trial ledger. Use `--instrument pipe_organ` or
`--instrument grand_piano` for a single family. Audition a result with
`bangerlab synth --instrument runs/keyboard-search/pipe_organ/evolved.json`
and embed it as a track's `instrument` when it suits your score.

### `synth` (Isolated Voice or Patch Audition)

```sh
bangerlab synth --instrument cascade --note A2 --duration 6 --seed 1729 --out runs/cascade-A2.wav
bangerlab synth --instrument reese --note D2 --cents -15 --duration 4 --out runs/reese-D2.wav
bangerlab synth --patch presets/graphs/arc-echo.json --duration 6 --out runs/arc-echo.wav
```

Options: `--instrument <KIND_OR_JSON|random>` (conflicts with `--patch`; `"random"` draws a seeded voice from the 33-voice catalog and prints JSON `{"seed", "instrument"}`), `--patch <PATH>`, `--note <NOTE>` (default `A3`), `--velocity <1..127>` (default `111`), `--cents <-1200..=1200>` (default `0`), `--duration <0.02..=600>` (default `3`), `--rate` (default `48000`), `--seed` (default `1729`), `--out <WAV>`.

### `patch validate` & `patch inspect`

```sh
bangerlab patch validate presets/graphs/arc-echo.json --rate 48000
bangerlab patch inspect presets/graphs/arc-echo.json --rate 48000
```

See [docs/GRAPH_SPECIFICATION.md](docs/GRAPH_SPECIFICATION.md) for node domains (`Audio`, `Control`, `Gate`) and explicit causal feedback delay requirements.

---

## 5. Closed-Loop Ecologies, 3D Desk & Scatter (`afterglow`, `crosstalk`, `desk`, `scatter`)

### `crosstalk` — Beat-Level Competing Band Ecology (`AFG-02`)

Runs five competing stateful musicians (`Vox`, `Glass`, `Spark`, `Floor`, `Pulse`) plus a causal `Ghost` self-sampler and shared 24-mode `ModalChamber` (`16` aligned stems, `15` MIDI tracks), feeding real 4,096-sample FFT `BeatListener` measurements back into composition on every beat to produce spotlighted motif thefts, off-grid chord pivots, 2-beat silent vacuum drops, and non-template emergent song forms across four ensembles (`velvet-band`, `neon-bounce`, `iron-choir`, `glass-quartet`). See [AFG-02](docs/experiments/crosstalk-01.md).

```sh
# Flagship beat-level closed-loop band take
bangerlab crosstalk --ensemble velvet-band --seed 8147 --root F3 --bars 32 \
  --competition 0.80 --listen-coupling 0.92 --weirdness 0.50 --density 0.66 \
  --out runs/crosstalk-velvet

# Matched beat-listening control (--listen-coupling 0.0) or competition control (--competition 0.05)
bangerlab crosstalk --ensemble velvet-band --seed 8147 --root F3 --bars 32 \
  --competition 0.80 --listen-coupling 0.0 --no-stems --out runs/crosstalk-control
```

Key options: `--ensemble <velvet-band|neon-bounce|iron-choir|glass-quartet|random>`, `--seed`, `--bars`, `--root` (MIDI `36..=72` or pitch name such as `F3`/`A2`/`Eb3`), `--competition` (`0.78`), `--listen-coupling` (`0.92`), `--weirdness` (`0.50`), `--density` (`0.65`), `--space` (`0.78`), `--desk` (`0.76`), `--scatter` (`0.48`), `--chamber` (`0.45`), `--rate` (`48000`), `--no-binaural`, `--no-stems`.

Opt-in full-band controls ([FB-01](docs/experiments/full-band-01.md)): `--full-band` (preset enabling `--preserve-contour`, `--living-math 0.75`, `--partial-motion 0.8`, `--conductor 0.65`), `--preserve-contour [true|false]` (unit-shift contour preservation across `ChamberBend`/`OctaveLift`/`Invert`), `--living-math <0..1>` (Kuramoto micro-timing, Sethares tuning, Sabra turbulence, and Wasserstein accent replies), `--partial-motion <0..1>` (stereo rotation of upper reply partials; requires `--living-math > 0`), `--conductor <0..1>` (causal beat/bar/4-bar density, competition, and accent-gain regulation; emits `band-decisions.json`), `--random-voices` / `--voice-seed <SEED>` (compatible pitched-voice recasting; emits `voice-selection.json`), and `--recall-from <CIV_DIR>` (strictly read-only pre-performance motif recall from a saved civilization). Use `scripts/full-band-study.sh <NEW_DIR>` for the controlled ablation suite and `scripts/conductor_preferences.py <LEDGER_JSON>` for conservative preference aggregation from explicit matched votes.

[Second Wind](docs/experiments/second-wind-01.md) adds two independent options to
`crosstalk` and `civilization perform`. The full-band preset keeps its previous behavior.

- `--signature-return` remembers a four-note line per melodic player from the first
  half. A different player can quote it once during a later motif theft. This
  needs an opportunity to steal (`--competition` above 0.15). The trace records
  the source attacks in `band-decisions.json`. The groove and tuning engines can
  still vary the final score. This memory lasts one performance.
- `--reply-gain 0..6` multiplies the spectral reply amplitude. The default is 1.
  Use 0 to mute the extra voice while keeping the other living math engines active.
  Requires positive `--living-math`, available through `--full-band`. The listener
  hears these replies, so later decisions can change in closed loop.

[Second Wind II](docs/experiments/second-wind-02.md) adds two options
to both `crosstalk` and `civilization perform`.

- `--signature-refrain` selects one four-note phrase from the first half
  and lets the other two players take turns quoting it over quieter pads.
  It favors uneven rhythm and a distinct contour. A phrase played from
  civilization memory takes priority. Returns depend on available thefts,
  with a minimum of 16 beats between them. Choose either this option or
  the original `--signature-return`.
- `--adaptive-reply` scales spectral answers using space and time since
  the last accent. It needs positive living math. In this mode
  `--reply-gain` sets an upper bound (default 3). A ceiling of 2 was easier
  to hear alongside the piano in the fixed-score comparison. Zero mutes
  the voice. With `--listen-coupling 0`, space comes from the symbolic band
  state. With feedback active, the previous beat's audio influences it.

```sh
d=${BANGERLAB_STUDY_DIR:-/sdcard/Download/BangerLab}
bangerlab crosstalk --ensemble glass-quartet --seed 5527 --bars 48 \
  --full-band --signature-refrain --adaptive-reply --reply-gain 2 --out "$d/refrain-$(date +%Y%m%d-%H%M%S)"
```

### `afterglow` — Two-Bar Sound-to-Score Ecology (`AFG-01`)

With `--coda-answer`, the first two bars of the coda keep the original call.
In later epochs the lead answers over a thinner backing. Short codas with
only one epoch are unchanged. Try `--style prism --bars 56 --coda-answer`.

Composes and synthesizes in strictly causal two-bar epochs (`velvet`, `prism`, `obsidian`, `drift`), discovering resonant tails from a 24-mode `ModalChamber` via 8,192-sample FFT to steer later harmony, replies, and a causal Act IV self-sampled vocal-ghost hook (`15` aligned stems). See [AFG-01](docs/experiments/afterglow-01.md).

```sh
bangerlab afterglow --style velvet --seed 7411 --root F3 --bars 32 \
  --listen-coupling 0.92 --weirdness 0.48 --sustain 0.86 --out runs/afterglow-velvet
```

Key options: `--style <velvet|prism|obsidian|drift>`, `--seed`, `--bars`, `--root` (MIDI `36..=72` or pitch name such as `F3`/`G2`), `--listen-coupling` (`0.90`, `0.0` for matched control), `--weirdness` (`0.50`), `--sustain` (`0.82`), `--space` (`0.78`), `--desk` (`0.75`), `--scatter` (`0.48`), `--chamber` (`0.45`), `--random-voices`, `--voice-seed <SEED>`, `--rate`, `--no-binaural`, `--no-stems`.

### `desk` — Autonomous 3D Acoustic World & STFT Spectral Mixing Desk

Reads an exported bundle's `manifest.json` and all aligned stems, applying Mid-only dynamic spectral unmasking (`side_carve = 0.0`), transient low-mid ducking, Woodworth binaural ITD/ILD, early reflections, and causal azimuth repulsion while anchoring mono sub-bass:

```sh
bangerlab desk runs/crosstalk-velvet --carve 0.72 --space 0.75 \
  --scatter 0.45 --chamber 0.35 --target-peak 0.90 --out runs/desk-remixed
```

Pass `--carve 0.0 --space 0.0 --scatter 0.0 --chamber 0.0 --no-binaural` for a matched static-mix control.

### `scatter` — Score-Guided Harmonic Motion & Optional Voltage (`PAR-03`)

Operates on an exported bundle with aligned stems, moving harmonic overtones (`orders 2..24`) in stereo while preserving channel sums and optionally adding an octave-down Voltage layer driven by the first listed track. See [PAR-03](docs/experiments/parallax-03.md).

```sh
bangerlab scatter runs/my-bundle --tracks ribbon,answer,prism-stabs \
  --start-bar 0 --bars 8 --width 0.9 --speed 1.0 --synth 0.0 --morph 0.55 --arc \
  --out runs/my-scatter
```

For a complete mix, replace `--start-bar 0 --bars 8` with `--whole-song`.
This includes the release tail, up to 10 million stereo frames in total.
The default excerpt limit stays at 4 million frames. With `--arc`, motion
follows the musical bars and has faded out before the tail. The float mix
can exceed full scale. Apply gain before converting it to a listening format.

---

## 6. Modular Runtime, Project Ember & Persistent Ecology (`bangerlab modular`)

Exposes the 71-module self-describing catalog (`23` foundational + `33` polyphonic `voice.*` + `4` `frontier.*` + `9` `fx.*`/`stereo.*` + `ember.reservoir` & `ember.partial_network`), JSON graph compilation/auto-wiring, durable pause/resume controller worlds (`CORE-01`/`CORE-02`), Project Ember studies (`EMBER-01..07`), and persistent musical ecologies (`ECO-01..03`). See [CORE-01](docs/experiments/core-v1-modular.md), [ADP-01..05](docs/experiments/adp-01-patch-bay.md), and [EMBER-06..07 & ECO-01..03](docs/experiments/ember-06-ecology.md).

```sh
# Catalog, presets, and durable persistent world with bit-exact pause/resume
bangerlab modular catalog
bangerlab modular preset self-reg-synth --out runs/self-reg.json
bangerlab modular world create runs/world-live --graph runs/self-reg.json --seed 1729 --rate 48000
bangerlab modular world run runs/world-live --seconds 8 --out-wav runs/part1.wav
bangerlab modular world control runs/world-live --node controller --param target --value 0.38
bangerlab modular world run runs/world-live --seconds 8 --out-wav runs/part2.wav
bangerlab modular world status runs/world-live

# Project Ember 7-condition study (K=8 JEPA, perceptual-v2 rewards, budget=20)
bangerlab modular ember study --out runs/ember-study --rate 48000 --seconds 16 \
  --seed 1729 --predictor-horizon 8 --reward-profile perceptual-v2 --budget 20

# Persistent Musical Ecology workflow (create, perform Score JSON, branch, compare, 7-arm study)
bangerlab modular ember ecology create runs/my-eco --name "Nocturne-01" --seed 1729 --rate 48000
bangerlab modular ember ecology perform runs/my-eco --score runs/my-score.json --carry reset
bangerlab modular ember ecology branch runs/my-eco runs/my-eco-b --name "Branch-B"
bangerlab modular ember ecology status runs/my-eco
bangerlab modular ember ecology study --out runs/eco-study --rate 48000 \
  --conditioning-seconds 10 --probe-seconds 16 --seed 1729
```

---

## 7. Living Mathematical Orchestra (`civilization`, `orchestra`, `unified-graph`)

All three frontiers are wired into the release CLI (`#![forbid(unsafe_code)]`, zero new dependencies):

- **Persistent Musical Civilizations (`bangerlab civilization`, [CIV-01](docs/experiments/civilization-01.md), [FB-01](docs/experiments/full-band-01.md))**: `create` (supports `--ensemble random`), `perform` (supports `--full-band`, `--preserve-contour`, `--living-math`, `--partial-motion`, `--conductor`, `--random-voices`, `--voice-seed`, and `--recall [true|false]` defaulting on with `--full-band`), `branch`, `transmit`, `compare`, `status`, and `study` — connecting `Crosstalk` and `EmberEcology` across three timescales with bounded `MotifLexicon <= 16`, `<= 0.25` founder L2 projection, `Cathedral`/`NeonClub`/`GlassChamber`/`Wilderness` branching, provenance-tagged cultural transmission, and atomic SHA-256 checkpoints + `chronicle.jsonl`.
- **Living Mathematics & Cross-Coupling (`bangerlab orchestra`, [LM-01](docs/experiments/living-math-01.md))**: `render` and `ablation` — integrating Sethares + `ModalChamber` adaptive tuning, continuous-phase 1D Wasserstein spectral portamento (vs. `LinearCrossfadeControl`), reduced-order 16-shell Sabra turbulence (explicitly non-Navier–Stokes), and 5-musician Kuramoto groove/rubato/drop-reunification across 4 bounded cross-coupling channels. Wave-2 kernels in `frontier/extended_math.rs` ([LIVING_MATHEMATICS_EXTENDED.md](docs/research/LIVING_MATHEMATICS_EXTENDED.md)) remain library-only.
- **Unified Musical Event & Signal Graph (`bangerlab unified-graph`, [ADR 0003](docs/decisions/0003-unified-musical-graph.md), [UG-01](docs/experiments/unified-graph-01.md))**: `demo` (`--open-loop`), `validate`, and `inspect` (`--capability`, `--from`, `--to`) over the typed multirate graph IR (`CausalDelay`, structured diagnostics, real adapters, bit-exact checkpoints, atomic `hot_swap_node`).

```sh
bangerlab civilization study --out runs/civ-study --seed 1729 --rate 48000
bangerlab orchestra ablation --out runs/lm-ablation --seed 20261229 --bars 16 --rate 48000
bangerlab orchestra render --out runs/lm-cathedral --seed 4409 --bars 32 --root A2 --tempo 92 --rate 48000
bangerlab unified-graph demo --out runs/ug-closed --seed 1729 --rate 48000
bangerlab unified-graph validate runs/ug-closed/graph.json
bangerlab unified-graph inspect runs/ug-closed/graph.json --capability feedback_breaker --from score_source --to memory_slot
```

---

## 8. FRONTIER: Mathematical Synthesis (`bangerlab math`)

```sh
bangerlab math demo --seed 1729 --rate 48000 --out runs/frontier-01
bangerlab math frontier2 --seed 1729 --rate 48000 --out runs/frontier-02
```

- **`math demo` (`FMS-01`)**: Renders and checks the supercritical Hopf limit cycle, 3D polygon oscillator, unitary fractional DFT, Fibonacci vs. periodic finite chain, 4D contractive rotating network, quadratic difference product, and cubic ADAA control.
- **`math frontier2` (`FMS-02`)**: Renders and checks `SpectralCascade` (16-shell inviscid RK4 energy conservation + driven vs. `g=0` control), `WavePacketField` (focused vs. dispersed $L^2$ invariance and peak/$L^4$ concentration), and `SpectralCurve` (20-mode quantile spacing at $\Lambda = 12\pi^2 / (\pi^2 + 4\operatorname{arcsinh}^2 1) \approx 9.1266$ vs. linear spacing control).
- **Equation Register VM**:
  - `bangerlab math validate <EQ_JSON> [--hz 110] [--rate 48000]`
  - `bangerlab math evaluate <EQ_JSON>` — runs the fast 2-pitch search scorer.
  - `bangerlab math render <EQ_JSON> [--hz 110] [--rate 48000] [--duration 6] --out <WAV>`
  - `bangerlab math evolve [--seed 1729] [--budget 256] [--independent] --out <DIR>` — MAP-Elites equation archive (`--independent` runs the non-ancestry control).

---

## 9. ORACLE: Evaluation, Audits & Active Curation (`bangerlab oracle`)

### `oracle evaluate <PATH>`

Dispatches automatically by file extension:
- On `.wav`: reports `TechnicalCheck` (`finite`, `zero_clip`, `low_dc`, `non_silent`, `passed`), `AudioStats`, `loudness_proxy_dbfs`, 4-band shares (`sub_share` 20–80 Hz, `low_mid_share` 80–400 Hz, `mid_share` 400–2500 Hz, `high_share` 2500+ Hz), `spectral_flatness`, `spectral_flux_mean`/`std`, and `dynamic_contrast_db` (`p90 - p20` over 100 ms blocks).
- On `.json` (a `Score`): reports `melodic_stagnation_index`, `motif_recurrence`, `motif_development_score`, `harmonic_diversity_bits`, `pitch_class_entropy_bits`, `interval_entropy_bits`, `rhythmic_density_mean`/`cv`, `ioi_entropy_bits`, `long_range_coherence`, `section_contrast`, `voice_independence`, and `compression_ratio_proxy`.

### `oracle audit-equation <EQ_JSON>`

Evaluates a Frontier `Equation` across 4 held-out registers (`55`, `146.83`, `440`, `1318.5 Hz`) for `0.5 s` at both `48 kHz` and `96 kHz` ($2\times$ oversampled reference), measuring `late_to_early_rms_ratio`, `dc`, `inharmonic_share`, and `alias_excess_db` to catch register-dependent aliasing or DC drift missed by the 2-bin evolution probe.

### `oracle compare-conditioning <SOURCE_WAV> <DOWNSTREAM_WAV>`

Compares an input conditioning WAV against a downstream render (e.g., Treblo output or a counterfactual sibling) over aligned 100 ms frames, reporting:
- `macro_energy_correlation` (RMS envelope Pearson $r$)
- `rhythmic_activity_correlation` (spectral flux Pearson $r$)
- `spectral_arc_correlation` (centroid trajectory Pearson $r$)
- `band_balance_l1_shift`, `dynamic_contrast_delta_db`, `loudness_delta_db`, `flatness_delta`.

### `oracle rate` & `oracle curate`

Minimal-friction rating vocabulary: `this-rocks`, `ehhh`, `nahhh`, `weird-but-interesting`.

```sh
# 1. Pick a small diverse batch (works on a Foundry dataset.json or a folder of .wav files)
bangerlab oracle curate --pool runs/foundry-01/dataset.json --count 4 --out runs/audition.json

# 2. Record a listener rating (atomic update; creates ledger if missing)
bangerlab oracle rate --ledger runs/preferences.json \
  --artifact cf-kinetic-timbre-cascade --label this-rocks \
  --wav runs/foundry-01/audio/cf-kinetic-timbre-cascade.wav \
  --notes "Rich harmonic evolution on lead"

# 3. Curate next batch using Bayesian Ridge preference + uncertainty + novelty + weird-interest
bangerlab oracle curate --pool runs/foundry-01/dataset.json \
  --ledger runs/preferences.json --count 4 --out runs/audition-round2.json
```

Note that `weird-but-interesting` boosts exploration interest without penalizing aesthetic preference.

---

## 10. FOUNDRY: Synthetic & Counterfactual Datasets (`bangerlab foundry`)

### `foundry generate`

```sh
bangerlab foundry generate --stage <STAGE> --seed 1729 --rate 48000 --count 12 --render-audio --out runs/foundry-out
```

Stages (`--stage`):
- `primitives`: `--count` (`1..=256`) diverse solo instrument notes, `CascadeStudy`, and `WavePacketStudy` examples.
- `counterfactual`: 3 matched causal families (`cf-kinetic-arrangement` with 5 single-factor interventions `timbre-cascade`, `timbre-formant`, `gate-fixed-240`, `space-dry`, `motif-ablation`; `cf-cascade-physics` across coupling `0, 12, 24`; `cf-wavepacket-focus` focused vs. dispersed at matched $L^2$ energy).
- `conditioning`: 6 matched 16-bar procedural conditioning curricula (`cond-kinetic-evolving`, `cond-stagnant-loop-control`, `cond-kinetic-cascade-lead`, `cond-phrase-motif`, `cond-nocturne-harmonic`, `cond-slingshot-metric`) with full symbolic stagnation/coherence metrics.
- `equations`: Runs `frontier::equation::discover` (budget `count.clamp(16, 256)`), runs `oracle::audit_equation` on every elite, and groups splits by evolutionary root ancestor.

All splits (`train` 70%, `val` 15%, `test` 15%) are assigned deterministically by `family_id` so counterfactual siblings and evolutionary lineages never leak across splits.

### `foundry replay`

Recreate exact WAV audio on demand from any compact recipe JSON:

```sh
bangerlab foundry replay runs/foundry-01/recipes/cf-kinetic-timbre-cascade.json --out runs/replayed.wav
```

---

## 11. ATLAS: Inverse Synthesis & Topology (`bangerlab atlas`)

### `atlas invert-spectrum`

Recovers a compact 4-parameter `(root_hz, cutoff, curvature, tilt)` `SpectralCurve` model from any WAV spectrum by minimizing Log-Spectral Distance (LSD, dB) against a matched 20-mode harmonic-series control:

```sh
bangerlab atlas invert-spectrum runs/frontier-02/spectral-curve-resonator.wav \
  --out-wav runs/recon-spectral-curve.wav
```

### `atlas topology`

Builds the 12-node pitch-class transition graph across pitched tracks of a `score.json`, symmetrizes it into a normalized graph Laplacian $L_{\text{sym}} = I - D^{-1/2} S D^{-1/2}$, and reports sorted eigenvalues, `fiedler_connectivity` ($\lambda_2$), `spectral_gap`, `directed_asymmetry`, `transition_entropy_bits`, and `self_loop_ratio`:

```sh
bangerlab atlas topology runs/nocturnal-monolith/score.json
```

---

## 12. Analysis, Benchmarking & Search Utilities

- **`analyze <SOURCE>`**: On `.json` prints score summary (bars, seed, motif, phrases, sections, tracks, harmonic functions); on `.wav` prints peak, RMS, DC, stereo correlation, clip count, spectral centroid/bandwidth, strongest bin, and crest factor.
- **`bench`**: Times in-memory rendering across comma-separated worker counts (`--threads 1,2,4,6,8 --repeats 5`) into a null sink. Use `scripts/bench-device.sh` on Android/Termux to record CPU placement alongside timings.
- **`experiment neural`**: Compares the fitted neural waveshape (`Model::fit`) against unfitted/fundamental controls and baked `WaveBank` tables.
- **`evolve`**: Evolves 16-partial additive signal patches (`--population 32 --generations 24 --hz 110 --out <DIR>`) and exports `bin-a-b.json` + `archive.json`.

---

## 13. Practical Recipes

### Listen to a complete story

```sh
set -e
d=/sdcard/Download/BangerLab/My-Story
mkdir "$d"
bangerlab story --out "$d/score.json" > "$d/chapters.json"
bangerlab render "$d/score.json" --no-stems --out "$d/mix"
python3 scripts/verify-bundle.py "$d/mix"
```

*Borrowed Light* uses a fixed arrangement of the bundled Prism Relay
with a new piano and choir waltz. The default seed is 8173. Change
`--seed` to vary the dialogue and seeded sounds within that form. Use
`--full-first` on a second run with a fresh output path to hear the band
enter at the first apparent drop. Use the WAVs to compare the two
arrangements because the MIDI export omits track gain automation.
The JSON report includes a chapter index in seconds, exchanged motifs,
recalls and tension paths. See [STO-01](docs/experiments/story-01.md).

### Orchestrate the buildup

Use a fresh directory and a saved score with written harmony, a peak
or return and enough space for the tension pass.

```sh
set -e
d=/sdcard/Download/BangerLab/My-Orchestration
mkdir "$d"
bangerlab tension presets/composition/prism-relay.json --out "$d/input.json" > "$d/paths.json"
bangerlab orchestrate "$d/input.json" --bells --out "$d/score.json" > "$d/gestures.json"
bangerlab render "$d/score.json" --out "$d/mix" --no-stems
python3 scripts/verify-bundle.py "$d/mix"
```

Use the same tension input for each take. Both controls range from 0 to 1
and default to 0.75. Set both to zero for a direct control. The optional
`--bells` switch replaces alternating hats with pitched modal strikes.

- `--expression` shortens eligible gates of at most one quarter note and
  adjusts gain and tone. Orbit's motion control narrows its stereo component
  before the entrance and opens it at the arrival. Existing automation
  lanes take precedence. A score using schema 1 moves to schema 2 when
  this pass writes automation.
- `--rhythm` controls the velocity of accelerating left and right hits.
  Set it to zero to omit both added tracks. Leave two free track slots
  and the names `rush-left` and `rush-right` available when using percussion.

The JSON report uses ticks for arrival and resolution. The five pressure
values are harmonic distances for the four approach notes and the arrival.
The final note sets the reset time. See [ORC-01](docs/experiments/orchestration-01.md).

### Build tension before the theme returns

Use a fresh directory. This example works with the checked-in score.

```sh
d=/sdcard/Download/BangerLab/My-Tension
mkdir -p "$d"
bangerlab tension presets/composition/prism-relay.json --amount 0.75 --delay 720 --out "$d/score.json" > "$d/paths.json"
bangerlab render "$d/score.json" --no-stems --out "$d/mix"
python3 scripts/verify-tension.py presets/composition/prism-relay.json "$d/paths.json" 0.75 720
```

Compare `--amount 0` (chord tones only), 0.75 (default) and 1 (strongest
target). Keep the original score as the no-layer control. At 0.5 and
above a non-chord tone lands on the section boundary and resolves by one
or two semitones. Set `--delay` from 240 to 1440 ticks (960 per quarter).
The default is 720. The default `--voice flue_organ` and `--gain 0.48`
can be changed independently. A voice can also be a preset JSON path.
Use a fresh input for each pass. The printed report records each chosen
path with six notes, targets, distances and cost. See [TEN-01](docs/experiments/tension-01.md).

### Bring back a theme in another voice

```sh
mkdir -p runs
bangerlab reprise presets/composition/prism-relay.json --source ribbon --bridge --out runs/recall.json > runs/recall-report.json
bangerlab render runs/recall.json --out runs/recall
```

The default window starts at bar 0 and lasts two bars. Set `--start-bar`
and `--bars` to choose a different phrase. Pick 3–16 melodic notes with
distinct onsets and at least two pitches. Notes starting inside the window
keep their independent durations, even if they cross its end.

Choose a pitched instrument with `--voice` (a kind or instrument JSON path)
and a track gain from 0 to 1 with `--gain`. The defaults are `formant` and
0.68. An early peak hints at the theme at double speed. `--bridge` also
plays it at half speed during eligible breaks. A later return brings back
the original rhythm with a single transposition for the entire motif.
The JSON report records the source, section placements, pitch shifts and
actual notes. All bar numbers are zero-based. Keep the original for
comparison and run each variant from it.

### Trade melodic figures

```sh
mkdir -p runs
bangerlab dialogue presets/composition/prism-relay.json --lead ribbon --partner answer --density 0.4 --out runs/trading.json > runs/exchanges.json
bangerlab render runs/trading.json --out runs/trading
```

Each bar gets a seeded chance to try a response. Density 0 gives a control
and 1 tries every bar. Both players can initiate a figure. The lead gets
first choice. Use melodic lines with gaps and a score with written harmony.
The response fits between existing notes and may become material for the
next player. A pickup ends just before the receiving player's next written
entrance. The report lists source and response notes, the requested contour
inversion, compact rhythms, pickups and how many response notes overlap the
caller. An empty list means no exchange was written. Start each comparison
from the same input. Use `ensemble` separately for dynamics.

### Let two players trade attention

```sh
mkdir -p runs
bangerlab ensemble presets/composition/prism-relay.json --lead ribbon --partner prism-stabs --strength 0.75 --out runs/dialogue.json
bangerlab render runs/dialogue.json --out runs/dialogue
```

Pick two distinct pitched tracks with notes and positive gain. The lead keeps
its performance. The partner plays up to 42% stronger during rests after the
lead enters and up to 38% softer near held lead pitches. Other accompaniment
backs off by up to 36% near either player. Those limits apply at full strength.
Velocity rounds to a whole number from 1 to 127. Strength ranges from 0
(unchanged) to 1, with 0.75 as the default. Start each comparison from the
same source score because successive passes compound. The report counts
changed notes per track. See the [listening study](docs/experiments/ensemble-01.md).

### Varying an arrangement you like

Use `bangerlab vary score.json --key-strength 0.6 --out tuned.json` to
pull some lead notes toward the key. Repeat `--key-track TRACK` to select
named pitched tracks. The default selects the first available `pilot`,
`lead`, or `vocal` track. Strength 0 preserves the original targets and
strength 1 projects every selected target. Intermediate values select
notes deterministically from the score seed. The inferred tonic scale
and the active chord supply the allowed pitches. Onsets, gates and
glides retain their original values. The same options work in
`compose` and `generate`.

```sh
bangerlab vary runs/my-score.json --memory --out runs/my-recall.json
bangerlab render runs/my-recall.json --out runs/my-recall
```

`--memory` recalls figures from earlier sections on the first eligible
`pilot`, `lead`, or `vocal` track, in that order. The JSON report names the
source and destination bars. Use `--long-bass` to tune and lengthen existing
SubBoom impacts and add a held rumble where a suitable quiet break or coda
exists. Combine both flags to hear the edits together. Start each comparison
from the same score. The report gives an empty list or zero count when a
score has no suitable notes or sections.

Use `bangerlab generate --composer afterhours --out runs/studio-take` to
compose and render with memory and long bass in one step. Select
`afterhours-legacy` to recover an earlier seed or add just one edit.
The same flags work with `compose`. Use `--composer nca --long-bass` for
the recurrent melody and the new bass arrangement together.

### Inspecting NCA steps

```sh
bangerlab compose --composer nca --bars 16 --nca-warmup-steps 24 \
  --nca-pregen-steps 25 --nca-readout step --out runs/nca-lead.json
bangerlab nca-trace runs/nca-lead.json --nca-warmup-steps 24 \
  --nca-pregen-steps 25 --nca-readout step --steps 48 --out runs/nca-trace.json
```

Pass the same NCA settings to the trace command. The score supplies the
seed, timing, form, and harmony. The trace lists the initial ring, every
warmup update, and up to `--steps` song updates, with the bar and step
numbers for each. A requested pre-generation count is clipped at the end
of the song. [Step controls and experiments](docs/experiments/nca-steps-01.md)

### A. Modern Non-VGM Electronic Track + FLAC Listening Export

```sh
target/release/bangerlab generate --composer monolith --root D2 --bars 64 \
  --seed 9001 --genre industrial:0.45,cinematic:0.35,hyperpop:0.20 \
  --creativity 0.82 --threads 4 --no-stems --out runs/nocturnal-monolith

# Convert float32 WAV to 24-bit / 48 kHz FLAC on Android shared storage
ffmpeg -y -i runs/nocturnal-monolith/master.wav -c:a flac -sample_fmt s32 \
  -bits_per_raw_sample 24 <EXPORT_DIR>/Genesis/Nocturnal-Monolith.flac
```

### B. Customizing a Genre Profile (`--genre-dir`)

Copy `presets/genres` to a working folder (e.g. `runs/my-genres`), edit values (`bpm` in `40..=240`, scalar priors in `0.0..=1.0` for `darkness`, `density`, `swing`, `tension`, `drive`, `space`, `motif`), and pass `--genre-dir runs/my-genres`.

### C. Editing a `score.json`

Schema 2 scores support per-track `reverb`, `drive`, `chorus`, `delay`, `air`,
and `hpf_hz`, plus automation and per-note pitch glides. The
`master_glue` flag enables stereo-linked compression, low-end alignment,
and air shaping on the master. When `room` is omitted, this flag also
selects the stock hall in place of the stock standard reverb.

Choose a room independently by adding a top-level `room` object to a copy
of the score. This example keeps the hall return behind the dry transients.

```json
{
  "room": {
    "mode": "hall",
    "decay_s": 4.2,
    "damping_hz": 4800,
    "low_cut_hz": 180,
    "pre_delay_ms": 35
  }
}
```

Keep at least one positive track `reverb` send. Set `master_glue` to the
desired value and render the edited file with
`bangerlab render runs/my-score.json --out runs/my-room`.
[Score field ranges and defaults](docs/MUSIC_REPRESENTATION.md)

### D. Running a Hybrid Conditioning Comparison (e.g., for Treblo)

```sh
# 1. Generate matched evolving + stagnant-loop + Cascade-lead conditioning WAVs
bangerlab foundry generate --stage conditioning --seed 1729 --rate 48000 --render-audio --out runs/cond-batch

# 2. After generating downstream neural outputs conditioned on each WAV, measure survival:
bangerlab oracle compare-conditioning \
  runs/cond-batch/audio/cond-kinetic-evolving.wav \
  path/to/treblo_from_kinetic.wav
```

---

## 14. Guardrails, Formats & Troubleshooting

- **Target directory/file must not exist**: `generate`, `compose`, `render`, `synth`, `evolve`, `math demo/frontier2/render/evolve`, `foundry generate/replay`, and `oracle curate` intentionally refuse to overwrite existing outputs (`create_new`). Pick a fresh path for each run. (Only `oracle rate --ledger` updates an existing ledger atomically.)
- **Nyquist guard (`0.45 * rate`)**: Pitched fundamentals at or above `0.45 * sample_rate` are rejected in `synth` and silenced by the renderer; all additive/modal/cascade/spectral-pad/wave-packet partials above `0.45 * rate` are pruned automatically.
- **Schema 1 vs. Schema 2**: Schema 1 scores forbid non-empty `timing`, non-zero `reverb`/`drive`/`chorus`/`delay`/`hpf_hz`/`air`, `master_glue: true`, a `room` object, non-empty `automation`, and non-zero `glide_cents`/`glide_ms`.
- **Memory budget (`--memory-mib`)**: `render` preflights worst-case concurrent voice polyphony (max `128` voices/track including release tails) and delay/reverb buffers before spawning workers. Raise `--memory-mib` if rendering dense scores with many long-release `spectral_pad` or `waveguide` tracks.
- **Reproducibility**: Same binary, `score.json`, `seed`, and `rate` produce byte-identical `master.wav`, `raw.wav`, stems, and MIDI across `--threads` and `--slab` settings.
