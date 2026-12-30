# FB-01 · Full-Band Controls, Seeded Casting, Contour Preservation & Long-Term Recall

**30 December 2026 · Android / Termux (`aarch64`).** Can one opt-in layer bring
seeded voice casting, contour-preserving motif transforms, all four
[LM-01](living-math-01.md) living-math engines, multi-timescale causal
regulation, and read-only pre-performance civilization motif recall directly
into [Crosstalk](crosstalk-01.md) without disturbing established replay paths?
And by ear: **(a) is the extra spectral reply line distinguishable?** and
**(b) do recalled motifs still sound related on later performances?**

All 15 arms of the fresh 48 kHz controlled study
(`/sdcard/Download/BangerLab/2026-12-30_full-band-study/`) passed technical
gates, deterministic replay, feedback-off and controller-off controls, and
read-only civilization immutability checks. Independent strictly blinded
multimodal listening (`Blind/01..05`) plus full-master review confirmed clear
musical wins for **contour restoration**, **multi-timescale controller
sculpting**, and **seeded voice recasting**, while honestly establishing two
open perceptual gaps: **(a)** the extra Wasserstein reply line and
`--partial-motion` stereo swirl are unmistakable on isolated stems (`Q1b`) but
buried below reliable detection in the dense full mix (`Blind/03`, `Q1a`), and
**(b)** long-term motif recalls transfer exact interval contours in the score
and alter lead phrasing on same-lineage takes (`B5` vs. `B6`), yet do not yet
surface as an unmistakable quoted hook over cavernous `iron-choir` cathedral
pads (`Blind/04`, `Blind/05`). **Human listening preference remains open.**

---

## Opt-in controls and signal path

All new behavior is strictly opt-in; omitting the new flags preserves existing
`crosstalk`, `civilization`, `afterglow`, `living_math`, `compose`, `render`,
and `synth` RNG streams, reduction order, and bit-exact outputs.

- **Seeded casting** (`crates/bangerlab/src/music/voices.rs`,
  `crates/bangerlab/src/main.rs`):
  - `--ensemble random` on `crosstalk` and `civilization create` resolves a
    deterministic ensemble (`velvet-band`, `neon-bounce`, `iron-choir`, or
    `glass-quartet`) from the seed before playback (`voices::ensemble(seed)`).
  - `--random-voices` (keyed by song seed) or `--voice-seed <SEED>` on
    `compose`, `generate`, `render`, `afterglow`, `crosstalk`, and
    `civilization perform` swaps eligible pitched instruments within compatible
    families (keeping percussion, sub impacts, FX, and written notes intact;
    `Kind::Neural` is input-only on streaming ensembles) and writes
    `voice-selection.json` on feedback renderers.
  - `synth --instrument random` draws from all 33 built-in voice presets
    (`voices::KINDS`) and prints JSON `{"seed", "instrument"}`.
- **Full-band preset & individual controls** (`crates/bangerlab/src/crosstalk/live.rs`,
  `crates/bangerlab/src/crosstalk.rs`, `crates/bangerlab/src/band.rs`):
  - `--full-band` enables `--preserve-contour` (`true`),
    `--living-math 0.75`, `--partial-motion 0.8`, and `--conductor 0.65`.
    Individual flags override preset defaults cleanly (e.g.
    `--full-band --conductor 0` for the controller-off control).
  - **Contour preservation (`--preserve-contour`)**: generalizes the
    [Star Crossing](star-crossing-01.md) unit-shift clamp (`clamp_intervals` in
    `band.rs`) across `ChamberBend` (`[-5, 24]`), `OctaveLift` (`[0, 28]`), and
    `Invert` (`[-7, 22]`), shifting phrases as a unit whenever span fits and
    preserving in-range phrases verbatim.
  - **Living math inside the band (`--living-math <0..1>`,
    `--partial-motion <0..1>`)**: wires `SabraTurbulenceEngine` (`"band.sab"`),
    `KuramotoGrooveEngine` (`"band.kur"`), `AdaptiveTuningEngine`
    (Sethares + `ModalChamber` on bar/chord boundaries, active when
    `weirdness >= 0.35`), and `WassersteinMorphVoice` (`"reply.ot"`) into the
    beat loop. Score micro-timing (`[-18, 18] ms * depth`) and microtonal
    `cents` shape real events before commit. Spectral replies double accented
    `VoxTouch` and `SparkOrbit` notes (`gain = 0.085 * living_math * vel/127`,
    with optional upper-partial stereo rotation `--partial-motion` in
    `living_math.rs`) and are mixed into `02-vox-touch` and `07-spark-orbit`
    **before** `ModalChamber`, `BeatListener`, `raw.wav`, and the 3D mixing desk.
  - **Multi-timescale causal controller (`--conductor <0..1>`)**: reads
    strictly previous-beat `BeatObservation::space_openness` (`beat > 0 &&
    listen_coupling > 0.0`) with negative feedback around user options —
    per-beat accent gain (`VoxTouch`, `GlassThread`, `SparkOrbit`), per-bar
    (`beat % 4 == 0`) `density`, and four-bar (`beat % 16 == 0`) `competition`
    — emitting `band-decisions.json`.
  - **Long-term recall (`--recall-from <CIV_DIR>` on `crosstalk`,
    `--recall [true|false]` on `civilization perform`)**: reads a saved
    civilization's pre-performance `MotifLexicon` strictly read-only (`Vox`,
    `Glass`, `Spark` slots), filters to span `1..=28`, rebases intervals by
    whole octaves (`12 * k`) into `BandEcology`'s `root + 12` window
    (`[-5, 16]`) while preserving exact pitch classes and relative contours,
    and borrows each remembered motif at most once per source musician during
    an actual theft while logging provenance (`memory_checkpoint`, `motifs`,
    `recalled_from`) in `band-decisions.json`.
  - **Conservative preference ledger (`scripts/conductor_preferences.py`)**:
    strictly separates advisory depth learning from human taste — requires
    `oracle.json` `technical.passed is True`, complete beat/decision traces,
    explicit matched human votes (`rater`, `goal`, `a`/`b`/`tie`), handles
    standalone `--conductor 0` controls without `band-decisions.json`, and
    supports both fixed `--voice-seed` and multi-seed `--random-voices` ledgers
    while rejecting mixed conditions.

### Signal-path audit fixes verified before rendering

Code audit of the initial implementation identified and resolved three medium
issues plus low-level hardening prior to the study render:
1. **Track gain & `Vacuum` silencing on replies**: `MathBand::mix` now
   evaluates each track's `ControlTarget::Gain` lane per sample (including
   `performance.tail`), honoring `GrooveRegime::Vacuum` dead-silence mutes,
   spotlight victim ducking, and coda fades.
2. **Contour preservation on `OctaveLift` and `Invert`**: extended
   `clamp_intervals` from `ChamberBend` alone to all three bounded transforms
   under `--preserve-contour`.
3. **Recalled motif coordinate frame**: added whole-octave `rebase_recalled_motif`
   and tightened recall span filtering (`1..=28`) so score-extracted lexicon
   entries fit `BandEcology`'s `root + 12` frame without collapsing.
4. **Hardening**: `.is_finite()` guards on `BeatObservation` inputs,
   `#![forbid(unsafe_code)]` on `crosstalk/live.rs` and `music/voices.rs`,
   `WassersteinMorphVoice::refresh_partial_pans()` in `set_partial_motion` to
   eliminate sample-32 pan steps, and `features.validate()?` before the
   idempotent replay fast-path in `civilization.rs`.

---

## Build, device and automated test telemetry

- **Device & OS**: `aarch64` Android (`Linux 6.6.127-android15-...-4k`, `8` CPUs).
- **Toolchain**: `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1`,
  `rustfmt 1.11.0`, `Python 3.14.11`, portable build (`main` @ `fdf131b`).
- **Release build**: `RUSTFLAGS="-D warnings" cargo build --release --locked --offline`
  — **PASS** (`0` warnings, `0` `unsafe`, `0` new Cargo dependencies, compile
  `2m 14s`, wall `134.31 s`).
  - `./target/release/bangerlab`: `11,472,160 B`, SHA-256
    `fceeb51d420a11e2c3f1eac89d21549226473dd92764fc32d694c0f3acd0e610`.
- **Rust release test suite**:
  `RUSTFLAGS="-D warnings" cargo test --release --locked --offline` —
  **176/176 passed, 0 failed, 0 ignored** (`0` warnings, wall `531.20 s`),
  including `src/lib.rs` `48/48` (`2.78 s`, +4 new unit tests) and
  `tests/full_band.rs` `11/11` (`69.06 s`).
- **Python unit tests**:
  `python3 -B -m unittest discover -s scripts -p "test_*.py" -v` —
  **13/13 OK (`1.008 s`)**, including `6/6` in `scripts/test_conductor_preferences.py`.
- **Formatting**: `rustfmt --edition 2021 --check` reports `0` diffs on all new
  and strictly formatted files (`crosstalk/live.rs`, `music/voices.rs`,
  `tests/full_band.rs`, `main.rs`, `music.rs`, `civilization.rs`,
  `living_math.rs`) and `0` overlapping git-diff hunks on `afterglow.rs`,
  `band.rs`, and `crosstalk.rs`.

---

## Objective signal measurements

> All values in this section are deterministic machine measurements recorded in
> `/sdcard/Download/BangerLab/2026-12-30_full-band-study/metadata/objective-analysis.json`
> and `metadata/telemetry.json`. Perceptual listening judgments are reported
> separately below. The prior `/sdcard/Download/BangerLab/2026-12-30_casting/`
> reference directory was left untouched.

### Study design and hard gates

`scripts/full-band-study.sh` rendered **15 arms** at 48 kHz stereo float32 in
**`12m 06s`** wall time across two distinct ensembles:
- **Suite A (`glass-quartet`, seed `7319`, 24 bars, `60.34 s`, `2,896,303` frames, root `E2`/MIDI `40`)**:
  core ablation isolating contour preservation (`A2`), living math with static
  replies (`A3`), `--partial-motion 0.8` with controller off (`A4`), full preset
  (`A5`), feedback off `--listen-coupling 0.0` (`A6`), seeded voice casting
  `--voice-seed 41` (`A7`), and 48 kHz replay (`A5_replay`). Stems (`16` WAVs)
  were retained on `A2..A5` for direct extra-line stem measurements.
- **Suite B (`iron-choir`, resolved from `--ensemble random --seed 3141`, 16 bars, `51.71 s`, `2,482,287` frames)**:
  multi-ensemble baseline (`B1`), contour (`B2`), full-band no-recall (`B3`),
  fresh civilization `civ_source` (`perigee-iron`, `cathedral`, founder seed
  `3141`) -> `B0_origin` (seed `4409`), cross-piece read-only transfer
  `B4_recall_standalone` (`--recall-from civ_source`), and matched same-lineage
  second performances `B5_civ_perf2_recall` (`--recall true`, seed `6053`) vs.
  `B6_civ_perf2_norecall` (`--recall false`, seed `6053`, run on an identical
  post-`origin` clone `civ_source_norecall/`).

**Hard-gate results (all PASS)**:
- **15/15** arms passed `oracle evaluate` (`technical.passed = true`,
  `finite = true`, `zero_clip = true`, `clip_samples = 0`, `48000 Hz`,
  `0 < peak < 1`), `scripts/verify-bundle.py`, and `logs/masters.sha256`.
- **Baseline parity**: `A1_baseline/score.json` and `A1_baseline/master.wav`
  SHA-256 (`a964aeb2...fc85`) match `2026-12-30_casting/takes/baseline`
  byte-for-byte; `A2_contour/score.json` matches `casting/contour` (and
  [LM-02](star-crossing-01.md) `glass-probe`) byte-for-byte.
- **Deterministic replay & `--ensemble random` parity**: `A5_full_band`
  (`--ensemble random`, 16 stems) and `A5_replay` (`--ensemble glass-quartet`,
  `--no-stems`) produced byte-identical `master.wav`, `score.json`, `score.mid`,
  and `band-decisions.json` (`audio_rms_diff = 0.000000`).
- **Feedback-off control (`A6_open_loop`)**: `96/96` beats recorded
  `previous_openness = null` and `gain = 1.0`, confirming the conductor stays
  strictly dormant while `16` open-loop Wasserstein replies remain active.
- **Read-only `--recall-from` immutability**: `civ_before.json == civ_after.json`
  and all four `civ_source` state files (`civilization.json`, `chronicle.jsonl`,
  `ember/ecology.json`, `ember/history.jsonl`) passed `sha256sum -c` after `B4`.
- **Preference script contract**: `conductor_preferences.arm()` loaded
  `A4_fixed` (`0.0`) vs. `A5_full_band` (`0.65`) with identical matched
  metadata, and loaded standalone `A1_baseline` (`0.0`) without
  `band-decisions.json` (zero fabricated votes).
- **Study archive integrity**: top-level `checksums.sha256` verified **91/91**
  packaged files (`Listening/`, `Review_MP3/`, `Blind/`, `metadata/`, `logs/`)
  with `sha256sum -c`.

### Per-arm objective table

| Arm | Ensemble | Seed | Root | Wall (s) | Notes | Thefts (Flat/Near) | Replies | Shifted / Tuned | Recalls | Peak | LUFS / dBTP | Centroid (Hz) |
|---|---|---:|---:|---:|---:|---|---:|---|---:|---:|---|---:|
| `A1_baseline` | `glass-quartet` | 7319 | 40 | 58.1 | 696 | 7 (**1/2**) | 0 | 0 / 0 | 0 | 0.8623 | -15.8 / -1.0 | 446.8 |
| `A2_contour` | `glass-quartet` | 7319 | 40 | 61.3 | 696 | 7 (**0/0**) | 0 | 0 / 0 | 0 | 0.8582 | -15.8 / -1.1 | 445.8 |
| `A3_math_static` | `glass-quartet` | 7319 | 40 | 68.3 | 684 | 7 (0/0) | 18 | 435 / 194 | 0 | 0.8620 | -15.6 / -1.1 | 432.4 |
| `A4_fixed` | `glass-quartet` | 7319 | 40 | 66.9 | 682 | 7 (0/0) | 18 | 445 / 180 | 0 | 0.8190 | -15.8 / -1.6 | 407.8 |
| `A5_full_band` | `glass-quartet` | 7319 | 40 | 51.1 | 687 | 7 (0/0) | 18 | 449 / 191 | 0 | 0.8483 | -15.7 / -1.1 | 409.5 |
| `A6_open_loop` | `glass-quartet` | 7319 | 40 | 57.1 | 663 | 7 (0/0) | 16 | 463 / 208 | 0 | 0.7468 | -16.0 / -2.5 | 440.9 |
| `A7_recast` | `glass-quartet` | 7319 | 40 | 83.8 | 643 | 7 (0/0) | 13 | 431 / 186 | 0 | 0.7788 | -15.7 / -2.1 | 559.8 |
| `A5_replay` | `glass-quartet` | 7319 | 40 | 59.1 | 687 | 7 (0/0) | 18 | 449 / 191 | 0 | 0.8483 | -15.7 / -1.1 | 409.5 |
| `B1_iron_base` | `iron-choir` | 3141 | 41 | 29.5 | 378 | 5 (**1/1**) | 0 | 0 / 0 | 0 | 0.8792 | -13.5 / -0.5 | 433.6 |
| `B2_iron_contour` | `iron-choir` | 3141 | 41 | 27.8 | 378 | 5 (**0/0**) | 0 | 0 / 0 | 0 | 0.8792 | -13.5 / -0.5 | 434.4 |
| `B3_iron_full` | `iron-choir` | 3141 | 41 | 28.4 | 378 | 5 (0/0) | 15 | 241 / 123 | 0 | 0.8797 | -13.5 / -0.6 | 437.6 |
| `B0_origin` | `iron-choir` | 4409 | 42 | 36.6 | 322 | 4 (0/0) | 16 | 224 / 0 | 0 | 0.8789 | -14.4 / -0.8 | 435.9 |
| `B4_recall_standalone` | `iron-choir` | 3141 | 41 | 24.1 | 378 | 5 (0/0) | 15 | 251 / 124 | **2** | 0.8807 | -13.5 / -0.9 | 437.4 |
| `B5_civ_perf2_recall` | `iron-choir` | 6053 | 42 | 34.2 | 303 | 4 (0/0) | 18 | 210 / 0 | **2** | 0.8339 | -15.1 / -1.2 | 354.3 |
| `B6_civ_perf2_norecall` | `iron-choir` | 6053 | 42 | 34.8 | 303 | 4 (0/0) | 18 | 213 / 0 | 0 | 0.8341 | -15.1 / -1.2 | 354.2 |

- **Repeated-pitch collapse eliminated across both ensembles**: `A1_baseline`
  collapsed beat 64–69 `vox-lead` to `[66×6]` (`flat=1, near=2`) and
  `B1_iron_base` collapsed `spark-pluck` beats 54–58 to `[79×4]` (`flat=1,
  near=1`). Under `--preserve-contour`, every arm (`A2..A7`, `B2..B6`, `B0`)
  achieved **`0/0` collapses** (`B2_iron_contour` restored `spark-pluck` beats
  54–58 to `[83, 82, 84, ..., 83]`, and `B0_origin`'s `OctaveLift` theft at beat
  43 remained uncollapsed).
- **Conductor modulation ranges (`A5_full_band`)**: `density` `[0.5493, 0.6188]`
  (base `0.58`), `competition` `[0.7562, 0.8426]` (base `0.82`), `gain`
  `[0.9551, 1.0682]` (base `1.0`). In `A4_fixed` (`--conductor 0`) and
  `A6_open_loop` (`--listen-coupling 0.0`), all three stayed strictly constant
  at base values.

### Pairwise master divergence

| Pair | First difference (s) | Master RMS diff | Peak diff | Mechanism isolated |
|---|---:|---:|---:|---|
| `A1_baseline` vs. `A2_contour` | 24.8649 | 0.037208 | 0.630019 | Contour preservation alone |
| `A2_contour` vs. `A3_math_static` | 0.0000 | 0.143219 | 1.048355 | Living math + static Wasserstein replies |
| `A3_math_static` vs. `A4_fixed` | 2.2300 | 0.116673 | 0.987866 | `--partial-motion 0.8` (diverges at beat 4, first reply) |
| `A4_fixed` vs. `A5_full_band` | 0.8114 | 0.124875 | 1.153320 | Multi-timescale `--conductor 0.65` (diverges at beat 1) |
| `A5_full_band` vs. `A6_open_loop` | 0.5350 | 0.154566 | 0.995603 | Causal audio feedback (`0.92` vs. `0.0`) |
| `A5_full_band` vs. `A7_recast` | 0.0000 | 0.160177 | 1.140752 | Seeded voice casting (`--voice-seed 41`) |
| `A5_full_band` vs. `A5_replay` | *(none)* | **0.000000** | **0.000000** | Deterministic replay & `--ensemble random` parity |
| `B1_iron_base` vs. `B2_iron_contour` | 38.5395 | 0.008486 | 0.242838 | Contour preservation on `iron-choir` (5 notes) |
| `B3_iron_full` vs. `B4_recall_standalone` | 3.5416 | 0.160946 | 1.045252 | Cross-piece `--recall-from` transfer |
| `B5_civ_perf2_recall` vs. `B6_civ_perf2_norecall` | 2.8171 | 0.111028 | 0.799568 | Same-lineage `--recall true` vs. `false` |

### Extra-line stem metrics (`02-vox-touch` & `07-spark-orbit`)

| Arm | `02-vox-touch` RMS / Active / Peak (dBFS) | `02-vox-touch` Side/Mid | `07-spark-orbit` RMS / Active / Peak (dBFS) | `07-spark-orbit` Side/Mid |
|---|---|---:|---|---:|
| `A2_contour` (dry) | -43.53 / -34.01 / -22.02 | 1.0201 | -40.02 / -32.22 / -22.91 | 0.3997 |
| `A3_math_static` | -42.19 / -32.63 / -20.12 | 0.7698 | -39.05 / -31.13 / -19.42 | 0.3505 |
| `A4_fixed` (`--partial-motion 0.8`) | -42.28 / -32.71 / -20.01 | 0.7861 | -38.69 / -30.84 / -18.66 | 0.3577 |
| `A5_full_band` | -42.17 / -32.58 / -19.82 | 0.7861 | -38.90 / -31.04 / -19.14 | 0.3584 |

- Adding static Wasserstein replies (`A2 -> A3`) raises stem RMS by **`+1.34 dB`**
  on `02-vox-touch` (`+1.90 dB` peak) and **`+0.97 dB`** on `07-spark-orbit`
  (`+3.49 dB` peak); however, both accent stems remain `17–20 dB` below the
  dominant rhythm/pad stems in the full mix.
- Enabling `--partial-motion 0.8` (`A3 -> A4`) keeps audio identical until the
  first reply at `2.230 s` (beat 4) and increases stereo `side/mid` on both
  stems (`+0.0163` / `+0.0072`).
- `A5_full_band` did not enter `GrooveRegime::Vacuum` (`vacuum_beats = []`,
  final 1 s tail RMS = `0.0` on both accent stems). Arms that entered `Vacuum`
  dropped cleanly (`A6_open_loop` beats 54–55 `-20.0 dB`; `B3_iron_full` beats
  22–23 `-7.9 dB`; `B0_origin` beats 38–39 `-6.9 dB`; per-sample `Gain=0.0`
  reply muting is directly asserted in `tests/full_band.rs`).

### Recall contour alignment (`B0_origin` -> `B5`/`B4`)

`B0_origin` (beat 4, `2.857 s`, `spark-pluck`) played MIDI
`[73, 71, 68, 70, 66, 70]`, relative contour **`[0, -2, -5, -3, -7, -3]`**, and
committed that motif (plus `glass` motif `[0, 0, -4, -2, -4, -7]`) to
`civ_source` checkpoint `da5bcaf9...c6ce9`:
- **Same-lineage (`B5_civ_perf2_recall` vs. `B6_civ_perf2_norecall`, seed `6053`)**:
  - Beat 4 (`2.857 s`, `spark -> vox`, `augment`): `B5` played relative contour
    **`[0, -2, -5, -3, -7, -7, -4, -3, 0]`** (exact 5-note opening contour match
    to `B0_origin`) vs. `B6` `[0, -4, 0, 3, 0, 7, 3, 5, 7]`.
  - Beat 18 (`12.857 s`, `glass -> spark`, `chamber_bend`): `B5` recalled
    `[0, 0, -4, -2, -4, -7]` (played `[0, 0, 8, -2, 8, 5, 2]` with register
    folding) vs. `B6` `[0, 1, 1, 2, -8, -3, -17]`.
- **Cross-piece (`B4_recall_standalone` vs. `B3_iron_full`, seed `3141`)**:
  - Beat 4 (`2.857 s`, `vox -> spark`, `chamber_bend`): `B4` recalled
    `[0, -2, -5, -3, -7, -3]` (played `[0, 10, 7, 9, 5, 9]`, pitch-class match
    folded +12 after note 1) vs. `B3` `[0, -1, 5, 7, 2, 0]`.
  - Beat 16 (`11.429 s`, `glass -> vox`, `chamber_bend`): `B4` recalled
    `[0, 0, -4, -2, -4, -7]` (played **`[0, 0, -4, -2, -4, 5]`**, 5 of 6 notes
    exact contour) vs. `B3` `[0, 2, 9, 7, 6]`.

---

## Multimodal audio listening review

> All observations in this section are strictly **perceptual listening
> judgments** recorded by an independent multimodal listener worker from direct
> audio input, without consulting `objective-analysis.json` (`metadata/listening-review.md`).
> Full masters were loudness-matched to `-18.0 LUFS` (`-3.2` to `-5.4 dBTP`,
> 24-bit 48 kHz FLAC max quantization error `1.19e-7 <= 2^-23`); excerpts inside
> every comparison reel were matched to `-18.0 dBFS` equal stereo RMS with
> 20 ms raised-cosine fades. **Independent human listening remains open.**

### Files heard

- **Stage 1 strictly blinded** (`Blind/01..05.mp3`, plus lossless verification
  on `Blind/03.flac`, `Blind/04.flac`, `Blind/05.flac`, reading only neutral
  timestamps in `metadata/blind-prompt.json`): 8 files.
- **Stage 2 unblinded** (after sealing Stage 1 log and opening
  `metadata/blind-key.json`): 4 focused reels (`Review_MP3/Q1a_mix_replies_AB.mp3`,
  `Review_MP3/Q1b_stem_replies_AB.mp3`, lossless `Listening/Q1b_stem_replies_AB.flac`,
  `Review_MP3/Q2a_civ_lineage.mp3`, `Review_MP3/Q2b_cross_piece.mp3`) plus 12
  full masters in `Review_MP3/` (`A1_baseline`, `A2_contour`, `A4_fixed`,
  `A5_full_band`, `A6_open_loop`, `A7_recast`, `B0_origin`, `B1_iron_base`,
  `B3_iron_full`, `B4_recall_standalone`, `B5_civ_perf2_recall`,
  `B6_civ_perf2_norecall`): 17 files (**25 files heard total**).

### Stage 1 blind scorecard

Pre-reveal commitment log: `metadata/listening-before-key.txt` (verified
untouched, SHA-256 `0bd36608cd5c03dcf1e53e68cd693af0d7efcc8623cd1a49f62fd4657e8c43c3`).

| Reel | Test & window | Blind call (confidence) | Unsealed key | Verdict |
|---|---|---|---|---|
| **01** | Identity vs. controller (`36–44 s`) | Changed = **Pair 2** (`high`); Pair 1 identical & equal to Pair 2 X; Prefer **Pair 2 Y** (`medium`); lean Y = controller-on (`low`) | Pair 1 = `A4_fixed` / `A4_fixed`; Pair 2 = `A4_fixed` (X) vs. `A5_full_band` (Y) | **EXACT HIT** on identity control (`high`), preferred `A5_full_band`, hit direction lean |
| **02** | Feedback on vs. off (`26–36 s`) | Clearly different (`high`); Prefer **Clip X** (`high`); guessed X = closed-loop (`medium`) | X = `A6_open_loop`; Y = `A5_full_band` | **AUDIBILITY HIT** (`high`), **PREFERENCE & DIRECTION REVERSAL** (`A6` had a clean ~1 s silent break before the drop vs. `A5`'s continuous entry) |
| **03** | Extra Wasserstein line in full mix (`15.5–24.5 s`) | **Abstain** (`guess`; weak forced lean X missed) | X = `A2_contour`; Y = `A3_math_static` | **CALIBRATED ABSTENTION** — extra layer heavily masked in full mix |
| **04** | Same-lineage recall (`2–10 s`) | X vs. Y audibly differ (`medium`); closer to Origin = **Clip Y** (`low`) | Origin = `B0_origin`; X = `B5_civ_perf2_recall`; Y = `B6_civ_perf2_norecall` | **AUDIBILITY HIT** (X vs. Y differ), **RECALL ATTRIBUTION MISS** (matched `B6`'s dark restrained opening to `B0` instead of recognizing `B5`'s brighter recalled line) |
| **05** | Cross-piece recall (`2–10 s`) | **Abstain** (`guess`) — X and Y virtually indistinguishable | Origin = `B0_origin`; X = `B4_recall_standalone`; Y = `B3_iron_full` | **CALIBRATED ABSTENTION** — virtually indistinguishable even on full 51.7 s masters |

### Direct listening answers to the two handoff questions

- **(a) Is the extra line distinguishable?**
  - **YES on the isolated accent stems (`Q1b` MP3 + FLAC)**: `A2_contour` is a
    pure single crystalline bell line; `A3_math_static` unmistakably adds a
    buzzing, reedy, harmonically rich Wasserstein spectral reply layer
    (centered/static); `A4_fixed` clearly animates `--partial-motion` with wide
    stereo shimmer/drift across the 3rd–4th hits; `A5_full_band` retains that
    stereo motion while warming and taming the sharpest upper peak.
  - **NO in the full mix (`Blind/03`, `Q1a`)**: thick synth pads, driving bass,
    and reverb bury the extra voice below reliable blind detection (even
    unblinded after `Q1b`, only a faint upper-mid sheen appears on hits 3–4).
- **(b) Do recalls still sound related on later performances?**
  - **Not yet recognizably by ear.** On same-lineage `B0 -> B5 vs. B6` (`Q2a`,
    `Blind/04`, full masters), `B5` audibly changes lead phrasing in `0:02–0:22`,
    but shared Iron Choir cathedral timbre/reverb, pad masking, and drift into a
    long ambient expanse (`0:17–0:44`) prevent an unmistakable melodic hook
    quote from reading clearly over `B6`. Cross-piece `B0 -> B4 vs. B3` (`Q2b`,
    `Blind/05`, full masters) remained virtually indistinguishable across the
    full `51.7 s` track.

### Full-master musical notes

- **Contour restoration (`A1 -> A2`, `B1 -> B3`)**: Strong, reliable musical
  upgrade on both ensembles — turns compressed/flat phrases into expressive
  climax melodies (`A2` `0:35–0:52`; `B3` `0:20–0:40`).
- **Multi-timescale controller (`A4 -> A5`)**: Clear win across `0:30–0:52` and
  validated blindly on `Blind/01` — relieves low-mid congestion, widens stereo
  headroom, and lets the glassy lead breathe.
- **Feedback (`A5` vs. `A6`)**: Genuine trade-off — across the full 60 s,
  `A5_full_band` wins overall poise, calmer intro/breakdown, smoother climax,
  and cleaner outro (avoiding `A6`'s hyperactive intro chatter and harsh ~0:51
  sweep), whereas `A6_open_loop` wins the single dramatic ~1 s silent break
  before the drop at `0:30.5–0:31.5`.
- **Seeded voice casting (`A5` vs. `A7`)**: Unmistakable, cohesive ensemble
  transformation — recasts cool glass into bold reedy-brass/woodwind lead and
  dramatic string/horn swells (`0:15–0:27`) while preserving compositional
  architecture, with slightly grittier upper-mid bite at peak climax.
- **Ensembles (`glass-quartet` vs. `iron-choir`)**: Distinct convincing worlds;
  `glass-quartet`'s transparency exposes DSP features clearly, while
  `iron-choir`'s cavernous cathedral pads/reverb heavily mask subtle spectral
  and motivic layers.

---

## Replay

Run from the repository root using a fresh output directory outside Git:

```sh
RUSTFLAGS="-D warnings" cargo build --release --locked --offline
RUSTFLAGS="-D warnings" cargo test --release --locked --offline
python3 -B -m unittest discover -s scripts -p "test_*.py" -v

study=/sdcard/Download/BangerLab/full-band-replay
bash scripts/full-band-study.sh "$study"
(cd "$study" && sha256sum -c logs/masters.sha256)
```

For the completed reference study and listening copies:
```sh
(cd /sdcard/Download/BangerLab/2026-12-30_full-band-study && sha256sum -c checksums.sha256)
```
