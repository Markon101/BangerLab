# AFG-02 · Crosstalk

## Musical and architectural question

Can closed-loop sound-to-score feedback shrink from two-bar epochs
([Afterglow](afterglow-01.md), `AFG-01`) down to **strictly causal beat-level
listening**—feeding real per-musician audio energy, spectral flux, midrange
openness, and sympathetic room resonances back into composition on every
beat—while five competing stateful musicians trade leads, steal and warp each
other's hooks in spotlighted stereo relief, pivot harmony off the barline, drop
into 2-beat silent vacuums, and generate **genuinely non-template emergent song
forms** without fixed bar-count act tables, external samples, host plugins, or
trained models?

Crosstalk (`crates/bangerlab/src/band.rs`, `crates/bangerlab/src/crosstalk.rs`,
and `BeatListener` in `crates/bangerlab/src/desk.rs`, invoked via
`bangerlab crosstalk`) builds directly on Afterglow's `ModalChamber`, causal
self-sampling engine (`sampler.rs`), and 3D autonomous spectral mixing desk
(`desk.rs`) while replacing macro-act templates with a continuous beat-by-beat
band ecology across four ensemble archetypes: `velvet-band`, `neon-bounce`,
`iron-choir`, and `glass-quartet`.

## How the beat-level band ecology works

1. **Causal beat-level streaming audio listener (`BeatListener` in `desk.rs`)**:
   At every beat boundary $b$, `BeatListener` maintains rolling 4,096-sample
   mix and chamber ring buffers with a pre-planned 4,096-point Hann-windowed
   forward FFT and adaptive midrange EMA floor. After rendering beat $b$
   through persistent sample-accurate `LiveTrackEngine` instances (14 ensemble
   score tracks) and the shared 24-mode `ModalChamber` (`15-chamber.wav`) with
   zero boundary clicks, `crosstalk.rs` extracts:
   - Parseval-calibrated band energies (`sub_rms`, `low_mid_rms`, `mid_rms`,
     `high_rms`, overall `rms`, `peak`, `stereo_width`),
   - Half-wave rectified `spectral_flux` against the previous beat spectrum,
   - Midrange `space_openness` ($0..1$, measuring foreground air vs. spectral
     congestion),
   - Real per-musician stem RMS `[Vox, Glass, Spark, Floor, Pulse]`, and
   - Prominent `ModalChamber` overtone peaks excluding recently active vocal
     fundamentals.
   These strictly causal measurements feed into
   `BandEcology::step_beat(b + 1, Some(&obs))`, scaled by `--listen-coupling`.
2. **Five competing stateful musicians + `Ghost` self-sampler (16 aligned
   stems)**:
   - `Vox` (`01-vox-lead`, `02-vox-touch`), `Glass` (`03-glass-pad`,
     `04-glass-wall`, `05-glass-thread`), `Spark` (`06-spark-pluck`,
     `07-spark-orbit`), `Floor` (`08-floor-bass`, `09-floor-sub`), `Pulse`
     (`10-pulse-kick`, `11-pulse-snare`, `12-pulse-hat`), plus transition stems
     (`13-fx-riser`, `14-fx-crash`), sympathetic chamber (`15-chamber.wav`),
     and causal self-sampler (`16-ghost.wav`) — **16 aligned stems** and **15
     MIDI tracks** (14 score tracks + 1 conductor track).
   - Shared coupled state (`tension`, `fatigue`, `novelty_debt`, per-musician
     `hunger` and `stamina`, and per-player motif memory rings) drives lead
     microphone competition, phrase-respecting lead handoffs, and
     cross-instrument **motif theft** across six transformations (`Echo`,
     `Invert`, `Diminish`, `Augment`, `OctaveLift`, and acoustic
     `ChamberBend`).
   - **Spotlighted motif theft (`TheftSpotlight`)**: When a rival steals a
     contour-driven 5–7 note hook (`build_singable_hook`), `band.rs` clears the
     victim's queued notes for 4 beats, ducks `GlassWall`/`GlassPad` (`0.58–0.63`
     gain, `-0.08..-0.10` tone) and the outgoing victim (`0.42–0.45` gain),
     lifts the thief (`1.0` gain, `+0.08` tone) across its 4–6 beat stolen
     phrase, and smoothly restores the stage afterward.
3. **Non-template emergent song form (`GrooveRegime`)**:
   No fixed bar table dictates verse/chorus lengths. Pressure from
   `novelty_debt`, `fatigue`, `tension`, and causal audio sensors transitions
   between six regimes (`stillness`, `micro_pulse`, `halftime_cavern`,
   `syncopated_bounce`, `polyrhythmic_drive`, and 2-beat silent `vacuum`
   drops). Spacious dwell bounds (`16–20` min / `26–32` max beats for full
   grooves; `12–16` / `20–26` beats for `stillness`/`micro_pulse`), a 16-beat
   pre-coda lock-in guard (`beat + 16 >= coda_start`), ensemble-specific
   4-beat turnarounds, a vacuum-drought boost after beat `48`, and late-act
   `climax_bloom` (ramping from 60% progress) produce distinct, coherent
   macro-arcs from different seeds without pre-coda sprints.
4. **Off-grid harmony and silky causal `Ghost` (`16-ghost.wav`)**:
   `Glass` pivots chords mid-bar when acoustic friction, handoffs, or
   high-prominence `ModalChamber` resonances trigger a change, opening pad
   voicings under midrange congestion. `Ghost` resynthesizes strictly causal
   (`source_end <= beat_start`, `causal_verified = true`) slices and granular
   clouds from past breathy `VoxLead + GlassPad + GlassWall + Chamber` audio
   using AFG-01 Round 3's smooth vocal-ghost calibration (causal RMS
   normalization, ~65 ms / ~190 ms cosine bloom, 180 Hz HPF, style-matched
   2-pole Butterworth warmth LPF at `3.4 / 4.4 / 2.1 / 2.9 kHz`, and
   dotted-eighth stereo whisper delay).
5. **Matched experimental controls**:
   - **Beat-listening control (`--listen-coupling 0.0`)**: Replaces causal
     audio observations with deterministic nominal priors inside `BandEcology`
     while keeping the exact same synthesis, `ModalChamber`, `Ghost`, and 3D
     autonomous spectral mixing desk (`bangerlab desk`) pipeline.
   - **Competition control (`--competition 0.05`)**: Suppresses competitive
     stealing pressure (`motif_thefts = 0`) while retaining beat-level causal
     listening (`--listen-coupling 0.92`).

## Exact replay commands

Run from the repository root using a fresh output directory. Commands below
reproduce Round 2 (`main` commit `91346b62f1dcfa5ea982cb225c61f31cd8474f21`)
verbatim at 48 kHz stereo float32:

```sh
cargo build --release --locked --offline
b=target/release/bangerlab
d=/sdcard/Download/BangerLab/Crosstalk-replay
mkdir -p "$d"

# 1. Four flagship ensembles (beat-level closed-loop band ecology + 3D desk)
"$b" crosstalk --ensemble velvet-band --seed 8147 --root F3 --bars 32 \
  --competition 0.80 --listen-coupling 0.92 --weirdness 0.50 --density 0.66 \
  --out "$d/01-velvet-band-live"

"$b" crosstalk --ensemble neon-bounce --seed 41203 --root Eb3 --bars 32 \
  --competition 0.84 --listen-coupling 0.92 --weirdness 0.54 --density 0.72 \
  --out "$d/03-neon-bounce"

"$b" crosstalk --ensemble iron-choir --seed 67391 --root C3 --bars 32 \
  --competition 0.78 --listen-coupling 0.92 --weirdness 0.56 --density 0.64 \
  --out "$d/04-iron-choir"

"$b" crosstalk --ensemble glass-quartet --seed 55819 --root A3 --bars 32 \
  --competition 0.82 --listen-coupling 0.92 --weirdness 0.58 --density 0.62 \
  --out "$d/05-glass-quartet"

# 2. Multi-seed non-template form check (seed 29531 vs 8147, identical settings)
"$b" crosstalk --ensemble velvet-band --seed 29531 --root F3 --bars 32 \
  --competition 0.80 --listen-coupling 0.92 --weirdness 0.50 --density 0.66 \
  --no-stems --out "$d/02-velvet-band-seedB"

# 3. Strict matched beat-listening control (--listen-coupling 0.0)
"$b" crosstalk --ensemble velvet-band --seed 8147 --root F3 --bars 32 \
  --competition 0.80 --listen-coupling 0.0 --weirdness 0.50 --density 0.66 \
  --out "$d/01-velvet-band-control"

# 4. Strict matched competition control (--competition 0.05)
"$b" crosstalk --ensemble velvet-band --seed 8147 --root F3 --bars 32 \
  --competition 0.05 --listen-coupling 0.92 --weirdness 0.50 --density 0.66 \
  --no-stems --out "$d/01-velvet-band-coop"

# 5. Independent export verification across all five full-stem bundles
for name in 01-velvet-band-live 01-velvet-band-control \
            03-neon-bounce 04-iron-choir 05-glass-quartet; do
  python3 -B scripts/verify-bundle.py "$d/$name"
done
```

## Curated listening set

All study files reside under `/sdcard/Download/BangerLab/Crosstalk-01/`. The
curated 192 kbps 48 kHz stereo MP3 listening pack is in
`/sdcard/Download/BangerLab/Crosstalk-01/Listening/` (10/10 files verified with
`sha256sum -c listening.sha256`):

| File (`Listening/`) | Source (`r2/mp3/`) | Duration | Notes |
|---|---|---:|---|
| `00-Sampler-Four-Bands.mp3` | `sampler-4ensembles-r2.mp3` | 65.2 s | 16 s mid-peak highlights: VelvetBand (`44.51–60.51 s`), NeonBounce (`35.58–51.58 s`), IronChoir (`29.93–45.93 s`), GlassQuartet (`22.24–38.24 s`), RMS-matched `-15.38 dBFS` |
| `01-Velvet-Band.mp3` | `01-velvet-band-live.mp3` | 87.7 s | Flagship `velvet-band` (`94 BPM`, F3, seed `8147`, `competition 0.80`, `listen-coupling 0.92`) |
| `02-Iron-Choir.mp3` | `04-iron-choir.mp3` | 97.4 s | Flagship `iron-choir` (`84 BPM`, C3, seed `67391`, `competition 0.78`, `listen-coupling 0.92`) |
| `03-Neon-Bounce.mp3` | `03-neon-bounce.mp3` | 67.9 s | Flagship `neon-bounce` (`124 BPM`, Eb3, seed `41203`, `competition 0.84`, `listen-coupling 0.92`) |
| `04-Glass-Quartet.mp3` | `05-glass-quartet.mp3` | 78.5 s | Flagship `glass-quartet` (`106 BPM`, A3, seed `55819`, `competition 0.82`, `listen-coupling 0.92`) |
| `05-Velvet-Band-Alternate-Seed.mp3` | `02-velvet-band-seedB.mp3` | 87.7 s | Alternate emergent form of `velvet-band` (`94 BPM`, F3, seed `29531`) |
| `06-Compare-SeedA-vs-SeedB-Form.mp3` | `compare-seedA-vs-seedB-form.mp3` | 52.4 s | `0–26 s` seed `8147` (`[0..26 s]`) \| 0.4 s \| seed `29531` (`[26.4..52.4 s]`), RMS-matched `-15.77 dBFS` |
| `07-Compare-Beat-Listening-vs-Control.mp3` | `compare-live-vs-control.mp3` | 48.4 s | `25–49 s` live (`listen-coupling 0.92`, `[0..24 s]`) \| 0.4 s \| control (`0.0`, `[24.4..48.4 s]`), RMS-matched `-16.88 dBFS` |
| `08-Compare-Competition-vs-Coop.mp3` | `compare-comp-vs-coop.mp3` | 48.4 s | `25–49 s` competitive (`competition 0.80`, `[0..24 s]`) \| 0.4 s \| cooperative (`0.05`, `[24.4..48.4 s]`), RMS-matched `-16.86 dBFS` |
| `09-Compare-Round1-vs-Round2.mp3` | `compare-r1-vs-r2.mp3` | 40.4 s | `35–55 s` Round 1 (`[0..20 s]`) \| 0.4 s \| Round 2 (`[20.4..40.4 s]`) of `01-velvet-band-live`, RMS-matched `-16.14 dBFS` |

Lossless 24-bit 48 kHz stereo PCM WAV copies (`pcm_s24le`) of the four flagship
masters live in `/sdcard/Download/BangerLab/Crosstalk-01/r2/wav24/`:
`01-Velvet-Band.wav`, `02-Iron-Choir.wav`, `03-Neon-Bounce.wav`, and
`04-Glass-Quartet.wav`. Round directories (`r1/`, `r2/`) retain scores,
`crosstalk-trace.json`, `desk-report.json`, `summary.json`,
`reels-manifest.json`, `replay-sha256.log`, `tests.log`, 24-bit comparison
reels, MP3s, and `critic-notes.md`; `/sdcard/Download/BangerLab/Crosstalk-01/Study.md`
is a byte-identical copy of this report.

## Signal metrics and controls

*Numerical measurements and determinism checks are reported strictly separately
from subjective listening judgments.*

### Round 2 render telemetry (`r2/summary.json`, `main` commit `91346b6`)

| Render | Dur (s) | Raw / Mstr Peak | Mstr RMS (dBFS) | Pockets | Hand | Theft | OffG | Vac | ChAd | `16-ghost` RMS (dBFS) | Desk Avg / Max Carve (dB) | Repul (°) | Mono Sub | Verify |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `01-velvet-band-live` | 87.70 | 0.911 / 0.867 | -16.64 | 6 | 15 | 10 | 7 | 1 | 30 | 0.0283 (-30.97) | 0.40 / 4.08 | 15.15 | 0.999996 | PASS (16) |
| `01-velvet-band-control` | 87.70 | 0.851 / 0.865 | -16.36 | 7 | 15 | 10 | 2 | 2 | 0 | 0.0275 (-31.22) | 0.43 / 4.09 | 16.01 | 0.999998 | PASS (16) |
| `01-velvet-band-coop` | 87.70 | 0.915 / 0.871 | -16.88 | 6 | 14 | 0 | 6 | 1 | 21 | 0.0240 (-32.41) | 0.33 / 4.08 | 14.94 | 0.999995 | N/A (`--no-stems`) |
| `02-velvet-band-seedB` | 87.70 | 1.074 / 0.882 | -16.51 | 8 | 15 | 10 | 6 | 1 | 33 | 0.0298 (-30.50) | 0.43 / 4.05 | 16.37 | 0.999998 | N/A (`--no-stems`) |
| `03-neon-bounce` | 67.94 | 0.818 / 0.858 | -16.21 | 7 | 15 | 10 | 5 | 1 | 31 | 0.0271 (-31.35) | 0.61 / 4.05 | 17.82 | 0.999999 | PASS (16) |
| `04-iron-choir` | 97.43 | 1.194 / 0.885 | -15.88 | 6 | 15 | 10 | 7 | 1 | 27 | 0.0339 (-29.41) | 0.50 / 4.10 | 15.04 | 0.999998 | PASS (16) |
| `05-glass-quartet` | 78.45 | 0.860 / 0.865 | -17.38 | 7 | 15 | 10 | 7 | 1 | 28 | 0.0334 (-29.52) | 0.43 / 4.09 | 16.29 | 0.999990 | PASS (16) |

### Round 2 emergent `regime_sequence` across all 7 takes

Every take produced 6–8 deeply pocketed regimes with zero beat-112 pre-coda
sprints, distinct multi-seed forms, and divergent live-vs-control trajectories:

- `01-velvet-band-live` (6): `0:halftime_cavern -> 26:vacuum -> 28:syncopated_bounce -> 52:micro_pulse -> 72:polyrhythmic_drive -> 96:stillness`
- `01-velvet-band-control` (7): `0:halftime_cavern -> 26:vacuum -> 28:syncopated_bounce -> 52:micro_pulse -> 82:vacuum -> 84:polyrhythmic_drive -> 120:stillness`
- `01-velvet-band-coop` (6): `0:halftime_cavern -> 26:vacuum -> 28:syncopated_bounce -> 52:micro_pulse -> 76:polyrhythmic_drive -> 100:stillness`
- `02-velvet-band-seedB` (8): `0:halftime_cavern -> 20:stillness -> 40:syncopated_bounce -> 60:micro_pulse -> 78:vacuum -> 80:polyrhythmic_drive -> 100:syncopated_bounce -> 120:stillness`
- `03-neon-bounce` (7): `0:syncopated_bounce -> 26:vacuum -> 28:polyrhythmic_drive -> 52:stillness -> 76:syncopated_bounce -> 100:micro_pulse -> 120:stillness`
- `04-iron-choir` (6): `0:halftime_cavern -> 24:micro_pulse -> 44:polyrhythmic_drive -> 70:vacuum -> 72:syncopated_bounce -> 96:stillness`
- `05-glass-quartet` (7): `0:micro_pulse -> 20:syncopated_bounce -> 42:vacuum -> 44:polyrhythmic_drive -> 64:stillness -> 88:syncopated_bounce -> 120:stillness`

### Key numerical controls and verification

- **Causal `16-ghost.wav` calibration**: Across all five live takes (and the
  five full-stem renders), `16-ghost.wav` landed cleanly in `-29.41` to
  `-31.35 dBFS` (`0.0271–0.0339` RMS; cooperative control `-32.41 dBFS`), with
  `ghost_causal_verified = true` on all 7/7 renders.
- **Autonomous 3D desk bounds**: All 7 takes loaded `16/16` tracks through the
  STFT mixing desk, capping peak dynamic carve at `<= 4.10 dB` (`4.05–4.10 dB`,
  track-wide average `0.33–0.61 dB`), maintaining `14.94–17.82°` average 3D
  azimuth repulsion, and keeping low-end mono sub correlation `>= 0.999990`.
  Raw float sums on `02-velvet-band-seedB` (`1.074`) and `04-iron-choir`
  (`1.194`) exceeded unity prior to mastering while `master.wav` remained
  cleanly bounded at `0.858–0.885` across all 7 takes.
- **Pairwise causal and form divergence (`r2/summary.json`)**:
  - **Live vs. Beat-Listening Control** (`01-velvet-band-live` vs.
    `01-velvet-band-control`): `1,334` note-set symmetric diff (`743` vs. `877`
    notes), master waveform RMS diff `0.184715` (`1.255×` relative),
    `chamber_adoptions` `30` vs. `0`, `off_grid_chord_changes` `7` vs. `2`, and
    divergent `regime_sequence` (`72:polyrhythmic_drive -> 96:stillness` vs.
    `82:vacuum -> 84:polyrhythmic_drive -> 120:stillness`).
  - **Competitive vs. Cooperative Control** (`01-velvet-band-live` vs.
    `01-velvet-band-coop`): `931` note-set symmetric diff (`743` vs. `708`
    notes), master waveform RMS diff `0.177790` (`1.208×` relative),
    `motif_thefts` `10` vs. `0`, `chamber_adoptions` `30` vs. `21`, and
    divergent `regime_sequence`.
  - **Seed A vs. Seed B Emergent Form** (`01-velvet-band-live` vs.
    `02-velvet-band-seedB`): `1,312` note-set symmetric diff (`743` vs. `783`
    notes), master waveform RMS diff `0.198942` (`1.352×` relative), diverging
    into distinct macro-forms starting at beat `20`.
  - **Round 1 vs. Round 2 VelvetBand**: `1,438` note-set symmetric diff (`849`
    vs. `743` notes), master waveform RMS diff `0.209953` (`1.314×` relative).
- **Bundle validation (`scripts/verify-bundle.py`)**: **5/5 PASS** across all
  five full-stem bundles (`16` aligned stems and `15` MIDI tracks each).
- **Bit-exact full-stem replay** (`01-velvet-band-live`, `r2/replay-sha256.log`,
  `4/4 cmp IDENTICAL`):
  - `score.json`: `bacc923544b1bf0403ddf489c8c730fae9e0632ec5ababbc0eeb56c193cb0cc4`
  - `crosstalk-trace.json`: `e968b4a2ed29640a1d461b5f63c85f02424950263a31b8d5cf424a1bf32b00e8`
  - `raw.wav`: `0c03a999956df5f1619afaf3c72171eddd0eba689722b9576340db824fb6fc92`
  - `master.wav`: `aa6755a897f6da3625923422dd8fa799bda999159df613c2e891092dbbf8162c`
- **Automated test suite and repo audit** (`r2/tests.log`, `main`
  `91346b62f1dcfa5ea982cb225c61f31cd8474f21`):
  - `RUSTFLAGS="-D warnings" cargo test --release --locked --offline`:
    **124/124 PASS**, 0 failed, 0 ignored, 0 warnings across all 13 targets
    (`lib` 37, `main` 0, `afterglow` 8, `core_v1_modular` 6, `crosstalk` 9,
    `frontier` 8, `genesis` 13, `laboratory` 22, `phase1_adapters` 9,
    `phase2_ember` 6, `phase3_ecology` 3, `undertow` 3, doctests 0).
  - `python3 -B -m unittest discover -s scripts -p 'test_*.py'`: **7/7 PASS**
    (`test_homecoming` 3, `test_parallax` 2, `test_undertow` 2).
  - Combined total: **131/131 PASS**, `0` `unsafe`, `0` compiler warnings, `0`
    `Cargo.toml` / `Cargo.lock` changes across the AFG-02 implementation diff
    (`789f453..91346b6`: 6 Rust files, `+9,520 / -1` lines).

No subjective musical preference follows from these numerical checks.

## Multimodal listening and two-round revision history

*All judgments below come strictly from direct multimodal stereo MP3 audio
listening and are kept strictly separate from the signal metrics above.*

### Exact stereo MP3 files heard directly

- **Primary reviewer (`critic-2`)**:
  - **Round 1** (`r1/mp3/`, `r1/critic-notes.md`): full start-to-end listens of
    all 9 MP3s: `01-velvet-band-live.mp3`, `02-velvet-band-seedB.mp3`,
    `03-neon-bounce.mp3`, `04-iron-choir.mp3`, `05-glass-quartet.mp3`,
    `compare-live-vs-control.mp3`, `compare-comp-vs-coop.mp3`,
    `compare-seedA-vs-seedB-form.mp3`, and `sampler-4ensembles-r1.mp3`.
  - **Round 2** (`r2/mp3/`, `r2/critic-notes.md`): full start-to-end listens of
    all 10 MP3s: `01-velvet-band-live.mp3`, `02-velvet-band-seedB.mp3`,
    `03-neon-bounce.mp3`, `04-iron-choir.mp3`, `05-glass-quartet.mp3`,
    `compare-r1-vs-r2.mp3`, `compare-live-vs-control.mp3`,
    `compare-comp-vs-coop.mp3`, `compare-seedA-vs-seedB-form.mp3`, and
    `sampler-4ensembles-r2.mp3`.
- **Coordinator direct multimodal listens**:
  - **Round 1**: `r1/mp3/01-velvet-band-live.mp3`,
    `r1/mp3/compare-seedA-vs-seedB-form.mp3`, and
    `r1/mp3/sampler-4ensembles-r1.mp3`.
  - **Round 2**: `r2/mp3/01-velvet-band-live.mp3`,
    `r2/mp3/compare-r1-vs-r2.mp3`, and `r2/mp3/sampler-4ensembles-r2.mp3`.
- **Review basis & human preference**: Quantitative scores below come from
  `critic-2` (corroborated qualitatively by the coordinator's direct multimodal
  listens). Models can miss or disagree about musical nuances, and **human
  listening preference remains open**.

### Subjective 6-axis scores across Rounds 1 and 2 (`critic-2`, out of 10)

*Calibration held constant across both rounds: 6.0 = solid with clear musical
ceilings; 7.0 = strong with distinct flaws; 8.0 = genuinely modern and
record-worthy; 9.0+ = reference standard.*

| Track | Fullness & Sustain | Modern Sound Design | Motif Theft & Dialogue | Non-Template Form & Surprise | Groove & Pacing Flow | 3D Depth & Mix Clarity | **R1 → R2 Mean (Delta)** |
|---|---:|---:|---:|---:|---:|---:|---:|
| `04-iron-choir.mp3` | 8.5 → **8.9** | 8.1 → **8.8** | 5.4 → **7.9** | 7.7 → **8.6** | 7.5 → **8.6** | 6.7 → **8.5** | 7.32 → **8.55 (+1.23)** |
| `05-glass-quartet.mp3` | 7.4 → **8.3** | 6.9 → **8.5** | 6.6 → **8.5** | 6.5 → **8.4** | 5.8 → **8.3** | 8.1 → **8.9** | 6.88 → **8.48 (+1.60)** |
| `02-velvet-band-seedB.mp3` | 7.9 → **8.5** | 7.5 → **8.3** | 6.0 → **8.1** | 8.0 → **8.6** | 6.4 → **8.5** | 7.4 → **8.5** | 7.20 → **8.42 (+1.22)** |
| `01-velvet-band-live.mp3` | 8.0 → **8.5** | 7.5 → **8.2** | 6.0 → **8.1** | 7.2 → **8.0** | 6.8 → **8.2** | 7.4 → **8.5** | 7.15 → **8.25 (+1.10)** |
| `03-neon-bounce.mp3` | 7.6 → **8.1** | 6.5 → **7.7** | 6.3 → **8.3** | 7.8 → **8.1** | 7.6 → **8.3** | 7.6 → **8.4** | 7.23 → **8.15 (+0.92)** |
| **Axis Mean (R1 → R2)** | 7.88 → **8.46 (+0.58)** | 7.30 → **8.30 (+1.00)** | 6.06 → **8.18 (+2.12)** | 7.44 → **8.34 (+0.90)** | 6.82 → **8.38 (+1.56)** | 7.44 → **8.56 (+1.12)** | 7.16 → **8.37 (+1.21)** |

### Empirical diagnosis and Round 1 → Round 2 revisions

1. **Round 1 (`7.16 / 10` grand mean) — genuine non-template breakthrough with
   five clear ear-level ceilings**:
   - Round 1 already delivered silky, non-intrusive `Ghost` atmospheres, four
     distinct ensemble universes, and undeniable multi-seed and live-vs-control
     form divergence (`02-velvet-band-seedB` dropped an early shock vacuum at
     `0:09` and an early stillness breakdown at `0:18`, while
     `01-velvet-band-live` rode a slow halftime opening).
   - Listening exposed five ceilings keeping scores in the low 7s:
     (1) **under-spotlighted motif theft (`6.06 / 10`)**, where frequent
     3–5 note scale cells and duplicate `Kind::PrismPluck` voices blurred
     thefts into background stereo chatter;
     (2) **regime whiplash vs. vacuum drought (`6.82 / 10` Groove/Pacing)**,
     with `05-glass-quartet` and `02-velvet-band-seedB` churning through 11
     short pockets (including an aborted ~6 s stillness and awkward ~6 s
     beat-112 sprints right before the beat-120 coda) while
     `01-velvet-band-live` missed a vacuum drop entirely;
     (3) **shared turnaround DNA**, with all four ensembles playing the same
     4-beat accelerating snare-roll fill and quantized drum pocket;
     (4) **sideways harmonic drift and flat late peaks**, with 12–17 off-grid
     chord flips and limited late-act lift; and
     (5) **opposite timbral ceilings**, where `NeonBounce`/`GlassQuartet`
     skewed slightly bright "indie-game OST" pluck-arp while `VelvetBand` and
     `IronChoir` veiled foreground leads behind dense low-mid pads.

2. **Round 2 (`8.37 / 10` grand mean, `+1.21` over R1; `374f714` in `band.rs`
   and `91346b6` in `crosstalk.rs`)**:
   - **Singable hooks & `TheftSpotlight` (`+2.12` on Motif Theft & Dialogue)**:
     Added `build_singable_hook` (four contour-driven 5–7 note hook
     archetypes), sparser theft cooldowns (`10` staged thefts instead of
     `18–19` overlapping bursts), and `TheftSpotlight` staging (muting the
     victim's queued notes for 4 beats, ducking `GlassWall`/`GlassPad` to
     `0.58–0.63` gain / `-0.08..-0.10` tone and the victim to `0.42–0.45`,
     lifting the thief to `1.0` gain / `+0.08` tone, then smoothly restoring).
     Across all 5 takes—and starkly in `compare-comp-vs-coop.mp3`—listeners
     clearly hear a foreground phrase stated, pads part, and a contrasting
     voice steal and transform it across the stereo field.
   - **Spacious emergent pockets, pre-coda guard & vacuum-drought boost
     (`+1.56` on Groove & Pacing Flow)**: Raised full-groove dwell bounds to
     `16–20` min / `26–32` max beats (`12–16` / `20–26` beats for
     `stillness`/`micro_pulse`), added the 16-beat pre-coda lock-in guard
     (eliminating all beat-112 sprints), and added a `+0.58` vacuum-drought
     boost after beat `48`. Every groove now breathes 11–20 s,
     `05-glass-quartet`'s stillness sanctuary expanded from ~6 s to 13 s, and
     all 5 live takes earned a clean 2-beat vacuum drop.
   - **Four ensemble turnarounds & differentiated drum kits**: Replaced the
     shared snare roll with four ensemble-specific turnarounds and humanized
     kits (dusty syncopated neo-soul `VelvetBand`, skip-kick/choked-hat UKG
     `NeonBounce`, colossal industrial anvil double-slam + sub-boom
     `IronChoir`, and delicate pitched shimmer + brushed rim kit
     `GlassQuartet`).
   - **Functional harmonic gravity & `climax_bloom`**: Tightened off-grid
     pivots to `5–7` earned dramatic moments and added late-act `climax_bloom`
     (ramping from 60% progress) to open upper-register voicings and modal
     lift—giving `IronChoir` a soaring dark choral/organ final peak.
   - **Distinct `Vox`/`Spark` voices & `240–280 Hz` pad HPF**: Eliminated
     duplicate `PrismPluck` collisions (`NeonBounce` `VoxLead` on saturated
     `Kind::Formant` + `VoxTouch` on `Kind::CrossPm` vs. `SparkPluck` on
     `Kind::PrismPluck`; `VelvetBand` `VoxTouch` on `Kind::GrandPiano`; warmed
     chorused `GlassQuartet` `SparkPluck`) and high-passed
     `GlassPad`/`GlassWall` at `240–280 Hz` (`IronChoir` `280/265 Hz`,
     `NeonBounce` `260/245 Hz`, `VelvetBand`/`GlassQuartet` `250/240 Hz`) with
     deeper ducking (`0.66–0.74`). `04-iron-choir` cleared its low-mid haze to
     become the #1 flagship (`8.55 / 10`), and `05-glass-quartet` jumped
     `+1.60` to `8.48 / 10` (`8.9` 3D clarity).
   - **Round 2 comparison reel verdicts**: `compare-r1-vs-r2.mp3` delivered a
     clear generational leap in stereo openness, foreground focus, turnaround
     character, and climax punch; `compare-live-vs-control.mp3` widened Live's
     harmonic richness and room-glue edge over a shared opening pocket;
     `compare-comp-vs-coop.mp3` turned R1's subtle sparring gap into overt
     theatrical spotlight contrast; `compare-seedA-vs-seedB-form.mp3`
     preserved divergent multi-seed song forms with zero restlessness; and
     `sampler-4ensembles-r2.mp3` presented four distinct artistic worlds with
     zero shared drum-fill sameness.

### Honest non-blocking caveats

All five Round 2 takes cleared `8.15 / 10` (`8.37` grand mean), leaving three
minor musical caveats for future work plus open human listening evaluation:

1. **`NeonBounce` `Kind::Formant` mid-register color**: Swapping `VoxLead` off
   `PrismPluck` cured R1's bright game-OST double-pluck sheen and gave vivid
   vocal-vs-crystal handoffs, yet sustained mid-register notes still carry a
   slight nasal/talkbox character (`0:08–0:11`, `0:14–0:21`).
2. **Long beat-96 stillness tails on two takes**: Entering a non-coda
   `stillness` regime at beat `96` on `01-velvet-band-live` and `04-iron-choir`
   merges into the beat-120 coda for a 25–28 s beatless outro (atmospheric on
   `IronChoir`, slightly long on `VelvetBand` relative to
   `02-velvet-band-seedB`'s tighter 9 s coda).
3. **Quiet-tail pitch-bend quirks**: Minor high-register pitch-bend flutters
   appear briefly in quiet stillness endings (`01-velvet-band-live` `1:04`,
   `03-neon-bounce` `0:59`).
4. **Human listening preference remains open**: All ratings come from
   multimodal AI listening (`critic-2` plus coordinator spot-listens).
