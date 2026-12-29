# CIV-01 · Persistent Musical Civilizations

## Musical and architectural question

Can [Crosstalk](crosstalk-01.md)'s five competing live musicians
(`crates/bangerlab/src/band.rs`, `crates/bangerlab/src/crosstalk.rs`) connect to
BangerLab's persistent `EmberEcology` acoustic resonance architecture
([EMBER-06..07 & ECO-01..03](ember-06-ecology.md),
`crates/bangerlab/src/modular/ember/ecology.rs`) so musical ensembles accumulate
**persistent, bounded, deterministic musical identities** across performances,
diverge cleanly when branched into contrasting acoustic environments, and
exchange salient motifs and relational norms with explicit provenance—without
unbounded memory growth, catastrophic forgetting, runaway parameter drift,
external dependencies, or `unsafe` code?

`CIV-01` (`crates/bangerlab/src/civilization.rs`,
`CIVILIZATION_SCHEMA_VERSION = 1`, `#![forbid(unsafe_code)]`, commit `e9e57b4`)
builds directly on top of the public APIs of `band.rs`, `crosstalk.rs`, and
`modular/ember/ecology.rs` without modifying any of their internal synthesis or
evaluation code, and is verified by five integration and invariant test suites
in `crates/bangerlab/tests/civilization.rs`.

## Three-timescale memory architecture

To avoid conflating short-lived acoustic reverberation with long-term musical
identity, `Civilization` explicitly separates state into three independently
inspectable, serializable, and checkpointable timescales:

```mermaid
flowchart LR
  subgraph T1["1. Fast Timescale (FastPerformanceState)"]
    FP["CarryPolicy: Reset / ReservoirOnly / Continuous\nresidual tension, fatigue, openness, flux,\ncarryover_reservoir_energy"]
  end
  subgraph T2["2. Meso Timescale (MesoMemoryState)"]
    MI["5 MusicianIdentity records\n(Vox, Glass, Spark, Floor, Pulse)\n6 bounded traits + MotifLexicon <= 16"]
    AM["5x5x3 Signed AffinityMatrix\nhandoff_fluency, theft_reciprocity,\nspotlight_deference"]
    TF["TraditionFingerprint\n6-regime & 6-transform simplices,\nsignature_motifs <= 8"]
  end
  subgraph T3["3. Long-Term Timescale (Lineage + EmberEcology)"]
    LI["LineageIdentity + EnvironmentProfile\n(Cathedral, NeonClub, GlassChamber, Wilderness)"]
    EE["Linked EmberEcology (64-partial Laplacian\n+ 16 energy reservoirs under ember/)"]
  end

  T1 -->|"steers CrosstalkOptions"| CT["crosstalk::generate_bundle\n(score.json, master.wav, CrosstalkTrace)"]
  T2 -->|"steers CrosstalkOptions"| CT
  T3 -->|"environment biases + root"| CT
  CT -->|"3.5 s active stereo ExcitationBus"| EE
  CT -->|"empirical motifs, traits, affinities"| T2
  EE -->|"thermal energy carryover"| T1
```

1. **Fast performance timescale (`FastPerformanceState`, governed by
   `CarryPolicy`)**:
   Captures ephemeral inter-performance residue (`residual_tension`,
   `residual_fatigue`, `residual_openness`, `residual_flux`,
   `carryover_reservoir_energy`, `last_lead_owner`, `last_regime`, and
   `has_prior_performance`). Under `CarryPolicy::Reset`, fast state is zeroed
   with no leakage into meso or long-term state; under
   `CarryPolicy::ReservoirOnly` or `CarryPolicy::Continuous`, fast state decays
   across `virtual_gap_seconds` and steers only after a genuine prior
   performance exists (`compose_crosstalk_options` runs before any post-render
   fast-state mutation so performance #1 on a fresh founder never injects
   phantom carryover).
2. **Meso performance memory (`MesoMemoryState`)**:
   - **Five persistent `MusicianIdentity` records** (`Vox`, `Glass`, `Spark`,
     `Floor`, `Pulse`): each holds six normalized traits (`register_pref`,
     `density_pref`, `listening_pref`, `adventure_pref`,
     `specialization_score`, `novelty_setpoint`), a preferred `MotifTransform`
     plus a six-weight simplex over `[Echo, Invert, Diminish, Augment,
     OctaveLift, ChamberBend]`, and a strictly bounded personal
     **`MotifLexicon`** (`MAX_LEXICON_ENTRIES = 16`,
     `MAX_MOTIF_INTERVALS = 8`). Incoming motif interval signatures are
     canonicalized, consolidated when matching an existing entry (incrementing
     `reinforcements` and boosting `salience` instead of duplicating), aged and
     decayed each performance, and selectively evicted by lowest utility when
     full—always carrying `lineage_birth_id`, `origin_musician`, and optional
     `transmitted_from` provenance.
   - **Learned 5×5×3 signed `AffinityMatrix`**: tracks directed pair weights
     for `handoff_fluency`, `theft_reciprocity`, and `spotlight_deference`.
   - **`TraditionFingerprint`**: maintains normalized base-2 probability
     simplices over all 6 `GrooveRegime` states and 6 `MotifTransform`s,
     running spectral/acoustic/Ember averages, and `<= MAX_SIGNATURE_MOTIFS = 8`
     cross-ensemble signature motifs.
   - **Strict founder-anchored L2 bounds (`DEFAULT_MAX_FOUNDER_L2_REL = 0.25`)**:
     Every meso consolidation and cultural transmission calls
     `enforce_bounds()`, projecting both the 5×5×3 `AffinityMatrix` and the
     5×6 musician trait vector back into the closed `<= 0.25` relative L2 ball
     around immutable founder anchors (`founder_affinity`, `founder_musicians`).
     This prevents runaway drift and catastrophic forgetting while permitting
     genuine bounded adaptation.
3. **Long-term lineage, acoustic environment & linked `EmberEcology`**:
   - **Four `EnvironmentProfile` archetypes** shape both Crosstalk priors and
     `EmberGenome` founder physics:

| Environment | Space / Chamber | Comp / Density | Weird / Scatter | Root Shift | Ember Damping / Coupling / FB | Default Carry |
|---|---:|---:|---:|---:|---:|---|
| `Cathedral` | `0.92` / `0.84` | `0.42` / `0.42` | `0.34` / `0.56` | `-3 st` | `0.76×` / `1.18×` / `+0.10` | `ReservoirOnly` |
| `NeonClub` | `0.34` / `0.20` | `0.90` / `0.86` | `0.64` / `0.34` | `+3 st` | `1.34×` / `0.86×` / `-0.08` | `Reset` |
| `GlassChamber` | `0.68` / `0.78` | `0.64` / `0.54` | `0.68` / `0.66` | `+2 st` | `0.92×` / `1.12×` / `+0.06` | `ReservoirOnly` |
| `Wilderness` | `0.80` / `0.58` | `0.76` / `0.58` | `0.86` / `0.84` | `-2 st` | `0.88×` / `1.06×` / `+0.08` | `Continuous` |

   - **Linked persistent `EmberEcology` (`<dir>/ember/`)**: configured with
     `default_civilization_plasticity_config()` (`beta = 0.30`, `eta = 0.16`,
     `mu = 0.08`, `max_step_delta = 0.07`, `max_founder_l2_rel = 0.25`,
     adapting both reservoirs and 64-partial Laplacian couplings). After
     `crosstalk::generate_bundle` writes `master.wav`,
     `excitation_bus_from_wav` deterministically scans the active musical
     region (excluding the trailing 6-second release tail) for the highest-energy
     `3.5 s` stereo window (`DEFAULT_ECOLOGY_WINDOW_SECONDS`), normalizes it to
     target RMS `0.14`, and runs `self.ecology.perform_bus(...)`.
   - **Crash-safe atomic checkpoints & idempotent chronicle**:
     `Civilization::save_atomic` encodes every floating-point state scalar as
     exact IEEE-754 integer bits (`modular::contract::{f64_bits, ...}`), hashes
     the canonical snapshot with pure-Rust RFC 6234 `sha256_hex` (verified
     against NIST FIPS 180-4 vectors), and commits `civilization.json` via
     temp-file + `sync_all()` + atomic rename alongside a hash-chained
     `chronicle.jsonl` ledger. Duplicate `performance_id` calls are rejected by
     `perform` (zero side effects) and treated as exact no-ops by
     `perform_idempotent`; tampered checkpoints fail digest verification on
     `Civilization::open`.

## Controlled experiment design (`run_civilization_study`)

`civilization::run_civilization_study(out_dir, seed, rate)` runs an end-to-end,
matched-seed experimental suite (default `bars = 16` per performance) and writes
`<out_dir>/civilization-study.json`:

1. **Learned identity vs. matched `ZeroMemoryControl`**:
   - **Founder** (`VelvetBand` in `GlassChamber`) performs two consecutive
     pieces (`founder-p1`, `founder-p2`) with `CarryPolicy::Reset` (explicitly
     isolating persistent meso + `EmberEcology` memory without fast-state
     confounding).
   - **`ZeroMemoryControl`** runs the identical founder seed and identical
     performance seeds with `PerformanceRequest::zero_memory_control`
     (`PlasticityMode::Off`, `CarryPolicy::Reset`, `update_meso_memory = false`).
   - **Pass criteria**: Performance #1 steered options match bit-for-bit
     (`perf1_options_identical == true`); Performance #2 diverges measurably in
     steered options (`perf2_options_l2_delta > 0.01`), rendered `master.wav`
     (`perf2_master_rms_diff > 0.005`), `AffinityMatrix` Frobenius distance,
     `MotifLexicon` Jaccard distance, and `EmberEcology` stiffness operator
     distance (`PartialNetworkCore::stiffness_operator_distance`).
2. **Environmental lineage branching (`Cathedral` vs. `NeonClub`)**:
   - Clones the experienced Founder via `Civilization::branch` into two
     independent descendants—one placed in `Cathedral`, one in `NeonClub`—and
     runs two shared-seed performances in each.
   - `compare_lineages` computes symmetric divergence metrics verified to obey
     exact identity (`d(A, A) == 0`) and symmetry (`|d(A, B) - d(B, A)| < 1e-12`):
     motif repertoire Jaccard distance, 5×5×3 relational Frobenius delta,
     musician trait L2 delta, base-2 groove-regime and transform Jensen–Shannon
     divergences, spectral/acoustic divergence, and linked `EmberEcology`
     stiffness operator distance.
3. **Cultural transmission with explicit provenance (`transmit_culture`)**:
   - Transfers top-salience motifs (tagged `transmitted_from = Some(donor.lineage_id)`)
     and bounded relational norms from `NeonClub` into a cloned `Cathedral`
     receiver (`cathedral_infused`).
   - Verifies non-zero motif transfer with retained donor provenance tags after
     disk reload, strict reduction in both motif Jaccard distance and relational
     Frobenius delta toward the donor, exact no-op behavior at `rate = 0.0`, and
     unbroken `<= 16` lexicon and `<= 0.25` founder L2 ball bounds under repeated
     high-rate transmission.

## Verification and invariants

Independently verified on `main` (`ea5d15a`) via `RUSTFLAGS="-D warnings" cargo test --release --locked --offline --test civilization` (**5/5 passed, 0 warnings, 0 `unsafe`, 0 new Cargo dependencies**; part of the verified **162/162** workspace suite = 155 Rust release + 7 Python tests). Observed release test timing on `aarch64-linux-android` (8-core Qualcomm `Oryon`, `384.0–4473.6 MHz`, `rustc 1.100.1`, default 8 libtest threads, unpinned, 2 repeats): `28.18 s` (Run 1 inside full workspace suite) and `67.04 s` harness / `67.15 s` wall (Run 2 standalone under concurrent mobile DVFS load):

| Test Suite (`tests/civilization.rs`) | Verified Invariants |
|---|---|
| `sha256_vectors_and_validation_guards` | Exact NIST FIPS 180-4 SHA-256 vectors (`""`, `"abc"`); lexicon capacity guards (`1..=16`); founder name/rate and `PerformanceRequest` validation (`bars`, finite `virtual_gap_seconds`, non-empty `performance_id`). |
| `atomic_checkpoint_bit_exact_and_idempotent_chronicle_replay` | Real `Crosstalk` + `EmberEcology` performance (`64` beats, nonzero `Delta K`); IEEE-754 bit-exact reload across all musician traits, lexicon saliences, 5×5×3 affinities, fast state, and `EmberEcology` digest; duplicate `performance_id` rejected with zero file/state mutation; `perform_idempotent` exact no-op; `verify_chronicle` chain & checkpoint match; tampered `civilization.json` rejected. |
| `bounded_memory_and_strict_founder_l2_invariant_over_25_updates` | Identical interval signatures consolidate instead of duplicating; across 28 consecutive extreme updates (far exceeding 16 unique motifs per player), every musician lexicon saturates cleanly at `<= 16` (`MAX_LEXICON_ENTRIES`), signature motifs stay `<= 8`, probability simplices sum to `1.0 ± 1e-12`, and both affinity and trait founder L2 relative distances move actively (`> 0.05` / `> 0.02`) while remaining strictly `<= 0.25 + 1e-12`; 6 rounds of `rate = 1.0` cultural transmission preserve all bounds; `rate = 0.0` is a bit-exact no-op. |
| `timescale_separation_fast_carry_vs_meso_and_long_term` | Fresh founder performance #1 matches `compose_crosstalk_options` bit-for-bit (zero phantom carryover); subsequent `CarryPolicy::Continuous` vs `CarryPolicy::Reset` steers differently purely via `FastPerformanceState`; `reset_fast_state()` zeroes fast carryover while leaving `MesoMemoryState` and `EmberEcology` digest bit-identical. |
| `full_civilization_study_proves_control_divergence_branching_and_cultural_transmission` | End-to-end `run_civilization_study` at `seed = 1729`, `rate = 12_000`: confirms `ZeroMemoryControl` parity on perf #1 and systematic divergence on perf #2 (`options_l2 > 0.01`, `master_rms > 0.005`, relational/motif/Ember > 0); confirms multi-metric `Cathedral` vs `NeonClub` divergence with exact `d(A, A) == 0` and `< 1e-12` symmetry; confirms provenance-tagged cultural transmission reduces Jaccard and relational distance; confirms `all_reloads_bit_exact` and `all_chronicles_verified`. |

## Replay commands & 48 kHz listening study

CLI commands (landed on `main` commit `c171133`):

```sh
./target/release/bangerlab civilization create --dir runs/civ-founder --name founder --ensemble velvet-band --env glass-chamber --seed 1729 --rate 48000
./target/release/bangerlab civilization perform --dir runs/civ-founder --id p1 --seed 1001 --bars 32 --no-stems
./target/release/bangerlab civilization branch --from runs/civ-founder --to runs/civ-cathedral --name cathedral --env cathedral
./target/release/bangerlab civilization transmit --donor runs/civ-neon --receiver runs/civ-cathedral --rate 0.65 --seed 42
./target/release/bangerlab civilization compare --a runs/civ-cathedral --b runs/civ-neon
./target/release/bangerlab civilization status --dir runs/civ-founder
./target/release/bangerlab civilization study --out runs/civ-study --seed 1729 --rate 48000
```

Library + CLI verification:

```sh
RUSTFLAGS="-D warnings" cargo test --release --locked --offline --test civilization --test cli_living_orchestra
```

### 48 kHz Controlled Listening Study (`2026-12-29_living-orchestra`)

Rendered via `bangerlab civilization study --seed 1729 --rate 48000` (`118 s` wall clock on 8-core Qualcomm Oryon, `rustc 1.100.1`, portable `--release`), linearly RMS-matched (`-16.0 dBFS` target, `-1.0 dBFS` ceiling), and exported as decode-verified 24-bit FLACs under `/sdcard/Download/BangerLab/2026-12-29_living-orchestra/` (`Study.md`, `checksums.sha256`, `metadata/civilization-study.json`).

- **Quantitative metrics (48 kHz)**:
  - Learned founder perf 2 vs. matched `ZeroMemoryControl` perf 2: `perf1_options_identical = true`, `perf2_master_rms_diff = 0.130`, `spectral_centroid_diff = 19.5 Hz`, `relational_frobenius_delta = 0.312`, `ember_operator_distance_frob = 2325.3`.
  - `Cathedral` vs. `NeonClub` branches: `motif_jaccard_distance = 0.717`, `relational_frobenius_delta = 0.394`, `spectral_centroid_diff = 69.9 Hz`, `composite_divergence = 0.273`.
  - Cultural transmission (`rate = 0.65`): transferred `30` motifs (`6` per musician) with retained donor provenance tags, reducing both motif Jaccard and relational Frobenius distance while preserving all bounds (`max_observed_lexicon_len = 16/16`, `max_observed_affinity_founder_l2_rel = 0.2500/0.25`, `all_reloads_bit_exact = true`, `all_chronicles_verified = true`).
- **Multimodal listening observations (separate from metrics; directly heard full 46.85 s 24-bit FLACs `09`–`12` via native FLAC audio input)**:
  - `09_civ_founder-learned-p2_s1729.flac` vs. `10_civ_zero-memory-ctrl-p2_s1729.flac`: both preserve studio-grade `Crosstalk` production; on identical seed and environment, the learned founder (`09`) blooms with a fuller mid-act harmonic/melodic swell and slightly shifted vocal/chime voicing compared to the reset control (`10`).
  - `11_civ_branch-cathedral-p2_s1729.flac` vs. `12_civ_branch-neon-club-p2_s1729.flac`: clear, unmistakable lineage divergence from the same founder — `11` (`Cathedral`) opens into sweeping, cavernous choir/glass chords and stately phrasing, while `12` (`NeonClub`) locks into a tighter, drier, brighter syncopated club groove with sharper percussive snap and denser call-and-response.
  - External Astra/Codex review (`orchestra_agents` shows local `codex` binary present, auth unverified) and human listening preference remain open.

## Known limitations and open questions

- **Post-performance acoustic coupling window**: `Civilization::perform` feeds
  `EmberEcology` a deterministic `3.5 s` active stereo window extracted from
  Crosstalk's rendered `master.wav` (`excitation_bus_from_wav`), rather than
  running live per-beat physical resonator feedback inside `crosstalk.rs`'s
  real-time beat loop.
- **Macro steering vs. direct phrase injection**: Learned civilization state
  currently steers `CrosstalkOptions` macro parameters (`competition`,
  `listen_coupling`, `weirdness`, `density`, `space`, `desk`, `scatter`,
  `chamber`, root) and consolidates personal `MotifLexicon`s and `AffinityMatrix`
  norms across performances, rather than injecting remembered lexicon motifs
  directly into `BandEcology`'s per-beat note generator.
- **Human & external-critic evaluation**: Direct multimodal FLAC audition is
  recorded above; human listening preference and independent Codex/Astra
  critique remain open.
