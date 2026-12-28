# AFG-01 · Afterglow

## Musical and architectural question

Can an electronic piece compose by listening to its own synthesized resonant
tails—turning emergent room acoustics into later harmony, replies, and its
central Act IV hook—while an autonomous 3D spectral mixing desk keeps the
arrangement wide, clear, and warm without external samples, host plugins, or
trained models?

Earlier BangerLab arrangements such as [Undertow](undertow-01.md) closed a
symbolic loop over written pitches and rests, then added an offline Python
post-render return. Afterglow (`crates/bangerlab/src/afterglow.rs`) closes an
acoustic sound-to-score loop natively in Rust across strictly causal two-bar
epochs, paired with a native 3D acoustic world and autonomous STFT mixing desk
(`crates/bangerlab/src/desk.rs`), a causal self-sampling engine
(`crates/bangerlab/src/sampler.rs`), and two new modern electronic synthesis
voices (`Kind::HyperGlass` and `Kind::PrismPluck` in
`crates/bangerlab/src/dsp.rs`, expanding BangerLab to **33** built-in voices
and **71** self-describing modular catalog entries).

## How the closed-loop ecology works

1. **Continuous two-bar causal epochs**: Thirteen score tracks (`01-cantor-lead`
   through `13-fx-crash`) render through live persistent DSP voices, per-track
   effects, and a shared 24-mode `ModalChamber` (`14-chamber`) that carry state
   across epoch boundaries without clicks.
2. **Real-time FFT tail discovery**: At the end of epoch $e$,
   `desk::analyze_tail_spectrum` runs an 8,192-sample FFT on the synthesized
   resonant tail while excluding recently written Cantor lead fundamentals.
   Prominent emergent resonances feed back causally into epoch $e + 1$,
   steering Scavenger replies, Loom congestion voicing and reharmonization, and
   `ModalChamber` sympathetic memory.
3. **Strictly causal self-sampling (`15-self-sample`)**: Using only frames with
   `source_end <= dest_start` (`causal_verified = true`), `sampler.rs` renders
   Act III granular shimmer clouds, bridge preview chops, and an Act IV
   self-sampled vocal-ghost call-and-response hook pitched directly to the
   discovered acoustic modes (smooth breathy `cantor-lead + loom-pad + chamber`
   sustain pool, ~72 ms cosine attack / ~210 ms cosine release, 180 Hz HPF +
   style-matched 2-pole Butterworth LPF at `3.4 / 4.4 / 2.1 / 2.9 kHz`, and a
   dotted-eighth cross-fed whisper delay damped at `2.4 kHz`).
4. **Matched acoustic-listening control (`--listen-coupling 0`)**: Disabling
   listening feedback runs the exact same synthesis, causal sustain
   normalization, `ModalChamber`, self-sampling gain/envelope, and mixing desk
   pipeline while ignoring tail observations during composition and substituting
   a seeded motif for the Act IV hook (`seeded_motif_control`).
5. **3D acoustic world and autonomous mixing desk (`bangerlab desk`)**:
   Processes all stems listed in `manifest.json` (15/15 for Afterglow bundles)
   through a 2,048-sample / 512-hop STFT mixing desk:
   - Strictly **Mid-channel-only** dynamic unmasking (`side_carve = 0.0`,
     bounded `<= 5.51 dB` at `carve = 1.0`, smooth 25 ms attack / 110 ms
     release) driven by foreground roles (`Hook`, `Lead`, `Scavenger`, `Perc`),
     preserving stereo pad width and sustain.
   - Causal transient low-mid (`150–340 Hz`) unmasking (`<= 3.35 dB`, 65 ms
     release) on `Pad`/`Chamber`/`Bass` under strong `Perc` transients.
   - Direct stereo grounding for `Bass` and `Perc` (mono sub correlation
     `>= 0.999986`) and clean direct `Lead` clarity, with Woodworth binaural
     ITD/ILD, high-passed shoebox early reflections, and causal azimuth
     repulsion applied primarily to `Hook`, `Pad`, `Scavenger`, `Chamber`, and
     `Fx`.
6. **Two modern voices**: `hyper_glass` (7 asymmetrically detuned stereo
   PolyBLEP supersaw voices with seeded initial phases, sub-octave sine anchor,
   upper shimmer partials, and dual stereo 2-pole SVF) and `prism_pluck` (stereo
   2-operator FM glass transient feeding a detuned stereo bell/pluck carrier
   with held-note shimmer bloom), both registered as `voice.hyper_glass` and
   `voice.prism_pluck` in the modular catalog (`71` total modules).

## Exact replay commands

Run from the repository root using a fresh output directory. Commands below
reproduce Round 3 (`main` commit `99295c1`) verbatim at 48 kHz stereo float32:

```sh
cargo build --release --locked --offline
b=target/release/bangerlab
d=/sdcard/Download/BangerLab/Afterglow-replay
mkdir -p "$d"

# 1. Four flagship styles (closed-loop sound-to-score + autonomous 3D desk)
"$b" afterglow --style velvet --seed 7411 --root F3 --bars 32 \
  --listen-coupling 0.92 --weirdness 0.48 --sustain 0.86 \
  --space 0.80 --desk 0.78 --scatter 0.50 --chamber 0.48 \
  --out "$d/01-velvet-live"

"$b" afterglow --style prism --seed 28403 --root Eb3 --bars 32 \
  --listen-coupling 0.90 --weirdness 0.52 --sustain 0.72 \
  --space 0.82 --desk 0.80 --scatter 0.52 --chamber 0.42 \
  --out "$d/02-prism-bounce"

"$b" afterglow --style obsidian --seed 51923 --root C3 --bars 32 \
  --listen-coupling 0.92 --weirdness 0.55 --sustain 0.88 \
  --space 0.84 --desk 0.76 --scatter 0.46 --chamber 0.52 \
  --out "$d/03-obsidian-monolith"

"$b" afterglow --style drift --seed 63017 --root A3 --bars 32 \
  --listen-coupling 0.90 --weirdness 0.62 --sustain 0.80 \
  --space 0.82 --desk 0.76 --scatter 0.50 --chamber 0.48 \
  --out "$d/04-drift-chamber"

# 2. Strict matched sound-to-score control (--listen-coupling 0.0)
"$b" afterglow --style velvet --seed 7411 --root F3 --bars 32 \
  --listen-coupling 0.0 --weirdness 0.48 --sustain 0.86 \
  --space 0.80 --desk 0.78 --scatter 0.50 --chamber 0.48 \
  --out "$d/01-velvet-control"

# 3. Standalone static-mix desk control (loads all 15/15 stems via manifest.json)
"$b" desk "$d/01-velvet-live" \
  --carve 0.0 --space 0.0 --scatter 0.0 --chamber 0.0 --no-binaural \
  --out "$d/01-velvet-static-desk"

# 4. Five-axis --weirdness sweep (compare against 01-velvet-live at 0.48)
"$b" afterglow --style velvet --seed 7411 --root F3 --bars 32 \
  --listen-coupling 0.92 --weirdness 0.20 --sustain 0.86 \
  --space 0.80 --desk 0.78 --scatter 0.50 --chamber 0.48 --no-stems \
  --out "$d/05-velvet-grounded"

"$b" afterglow --style velvet --seed 7411 --root F3 --bars 32 \
  --listen-coupling 0.92 --weirdness 0.85 --sustain 0.86 \
  --space 0.80 --desk 0.78 --scatter 0.50 --chamber 0.48 --no-stems \
  --out "$d/06-velvet-wild"

# 5. Independent export verification across all five full-stem bundles
for name in 01-velvet-live 01-velvet-control 02-prism-bounce \
            03-obsidian-monolith 04-drift-chamber; do
  python3 -B scripts/verify-bundle.py "$d/$name"
done
```

## Curated listening set

All study files reside under `/sdcard/Download/BangerLab/Afterglow-01/`. The
curated 192 kbps 48 kHz stereo MP3 listening pack is in
`/sdcard/Download/BangerLab/Afterglow-01/Listening/` (10/10 files verified with
`sha256sum -c listening.sha256`):

| File (`Listening/`) | Source (`r3/mp3/`) | Duration | Notes |
|---|---|---:|---|
| `00-Sampler-Four-Worlds.mp3` | `sampler-4styles-r3.mp3` | 65.2 s | 16 s Act III→IV highlights of Velvet, Prism, Obsidian, Drift (RMS-matched `-14.56 dBFS`) |
| `01-Velvet-Glass.mp3` | `01-velvet-live.mp3` | 87.7 s | Flagship Velvet archetype (`94 BPM`, F3, `weirdness 0.48`) |
| `02-Obsidian-Monolith.mp3` | `03-obsidian-monolith.mp3` | 99.7 s | Flagship Obsidian archetype (`82 BPM`, C3, `weirdness 0.55`) |
| `03-Drift-Chamber.mp3` | `04-drift-chamber.mp3` | 79.3 s | Flagship Drift archetype (`108 BPM`, A3, `4/4→7/8→5/4→4/4`, `weirdness 0.62`) |
| `04-Prism-Bounce.mp3` | `02-prism-bounce.mp3` | 67.0 s | Flagship Prism archetype (`126 BPM`, Eb3, `weirdness 0.52`) |
| `05-Velvet-Weirdness-Sweep.mp3` | `compare-weirdness.mp3` | 48.8 s | 16 s Act III→IV slices (`45.06–61.06 s`) at `0.20 / 0.48 / 0.85` (`-15.38 dBFS`) |
| `06-Sound-Listening-vs-Control.mp3` | `compare-live-vs-control.mp3` | 48.4 s | 24 s Act III→IV (`41.06–65.06 s`), live then control (`-15.46 dBFS`) |
| `07-Round2-vs-Round3-ActIV.mp3` | `compare-r2-vs-r3.mp3` | 36.4 s | 18 s Velvet Act IV (`51.06–69.06 s`), Round 2 then Round 3 (`-13.59 dBFS`) |
| `08-Autonomous-Desk-vs-Static-Blind.mp3` | `blind-desk-r3-AB.mp3` | 36.4 s | 18 s Velvet Act IV (`51.06–69.06 s`), 15-vs-15 stems (`-14.07 dBFS`); unsealed key: A = `01-velvet-live`, B = `01-velvet-static-desk` |
| `09-Velvet-Wild-Full.mp3` | `06-velvet-wild.mp3` | 87.7 s | Full Velvet render at `weirdness 0.85` |

Lossless 24-bit 48 kHz stereo PCM WAV copies (`pcm_s24le`) of the four flagship
masters live in `/sdcard/Download/BangerLab/Afterglow-01/r3/wav24/`:
`01-Velvet-Glass.wav`, `02-Obsidian-Monolith.wav`, `03-Drift-Chamber.wav`, and
`04-Prism-Bounce.wav`. Historical round directories (`r1/`, `r2/`, `r3/`) retain
scores, `afterglow-trace.json`, `summary.json`, `reels-manifest.json`, sealed
`blind-manifest.json`, MP3s, 24-bit comparison reels, and listening logs.

## Signal metrics and controls

*Numerical measurements and determinism checks are reported strictly separately
from subjective listening judgments.*

### Round 3 render telemetry (`r3/summary.json`, `main` commit `99295c1`)

| Render | Dur (s) | Master Peak | Master RMS (dBFS) | Act Bars (coda) | Disc / Reharm | Hook Mode / Src Hz / Lead | `15-self-sample` RMS whole / Act IV (dBFS) | Carve avg / max-trk / peak (dB) | Repul (°) | Mono Sub |
|---|---:|---:|---:|---|---:|---|---|---:|---:|---:|
| `01-velvet-live` | 87.70 | 0.871 | 0.156 (-16.14) | 0/6/14/20 (30) | 16 / 8 | `discovered` / 525.1 / 626.9 Hz (M75 +13c) | 0.0323 (-29.83) / 0.0431 (-27.32) | 0.46 / 1.65 / 4.16 | 22.65 | 0.999996 |
| `01-velvet-control` | 87.70 | 0.865 | 0.155 (-16.18) | 0/6/14/20 (30) | 0 / 0 | `seeded_ctrl` / 523.8 / 523.3 Hz (M72 0c) | 0.0322 (-29.84) / 0.0428 (-27.38) | 0.50 / 1.89 / 4.15 | 21.57 | 0.999996 |
| `01-velvet-static-desk` | 87.70 | 0.869 | 0.163 (-15.75) | — | — | 15/15 stems static sum | — | 0.00 / 0.00 / 0.00 | 0.00 | 0.999996 |
| `02-prism-bounce` | 66.95 | 0.865 | 0.160 (-15.94) | 0/4/12/16 (28) | 16 / 8 | `discovered` / 623.2 / 365.7 Hz (M66 -20c) | 0.0320 (-29.91) / 0.0436 (-27.22) | 0.57 / 2.13 / 4.27 | 22.91 | 1.000000 |
| `03-obsidian-monolith` | 99.66 | 0.871 | 0.167 (-15.57) | 0/8/16/22 (30) | 14 / 7 | `discovered` / 391.7 / 388.8 Hz (M67 -14c) | 0.0303 (-30.36) / 0.0401 (-27.93) | 0.49 / 1.58 / 4.04 | 20.33 | 0.999998 |
| `04-drift-chamber` | 79.33 | 0.870 | 0.161 (-15.84) | 0/6/14/20 (30) | 16 / 8 | `discovered` / 659.2 / 653.2 Hz (M76 -16c) | 0.0338 (-29.42) / 0.0421 (-27.51) | 0.43 / 1.37 / 4.04 | 18.98 | 0.999986 |
| `05-velvet-grounded` (`w=0.20`) | 87.70 | 0.864 | 0.153 (-16.30) | 0/6/14/20 (30) | 16 / 8 | `discovered` / 521.7 / 622.3 Hz (M75 0c) | 0.0331 (-29.62) / n/a (`--no-stems`) | 0.45 / 1.45 / 4.17 | 22.90 | 0.999996 |
| `06-velvet-wild` (`w=0.85`) | 87.70 | 0.865 | 0.158 (-16.02) | 0/6/14/20 (30) | 16 / 8 | `discovered` / 517.0 / 383.5 Hz (M67 -38c) | 0.0321 (-29.87) / n/a (`--no-stems`) | 0.44 / 1.52 / 4.16 | 21.04 | 0.999997 |

### Key numerical controls and verification

- **Act IV `15-self-sample` calibration and fairness**: All four flagship styles
  and `01-velvet-control` landed in `0.0401–0.0436` (`-27.22` to `-27.93 dBFS`)
  at Act IV climax (down ~8–9 dB from Round 2's `-18.3` to `-19.3 dBFS`, and up
  ~20 dB from Round 1's `-45` to `-50 dBFS`). Live and control matched within
  `0.06 dB` (`-27.32` vs `-27.38 dBFS`), and every render recorded
  `causal_verified = true`.
- **Desk bounds and 3D separation**: Peak dynamic carve stayed `<= 4.27 dB`
  across all renders (down from `12.32–13.87 dB` in Round 1), average carve was
  `0.43–0.57 dB`, 3D azimuth repulsion averaged `18.98–22.91°`, and low-end mono
  sub correlation stayed `>= 0.999986`. `01-velvet-static-desk` loaded all
  `15/15` stems via `manifest.json`.
- **Five-axis `--weirdness` signal sweep (`0.20` / `0.48` / `0.85`)**:
  - Mean `|cents|`: `0.00 / 0.98 / 6.96` (`0.0 / 0.982 / 6.964`); max `|cents|`:
    `0 / 13 / 40`.
  - Written note counts: `608 / 608 / 670`; note-set symmetric difference:
    `288` (`0.20` vs `0.48`), `820` (`0.48` vs `0.85`), and **`846`** (`0.20` vs
    `0.85`).
  - Master waveform RMS difference (`0.20` vs `0.85`): `0.1773` (`1.158×`
    relative to `0.20` RMS), while 16 s Act III→IV window RMS stayed level
    (`0.1690 / 0.1699 / 0.1721`).
  - Harmonic vocabulary shifted from pure diatonic (`i9`, `iv9`, `IIImaj9`,
    `IVadd9`, `VImaj9`, `VIIsus2`) at `0.20` to chromatic/Lydian (`II9#11`,
    `sIVm7b5`, `bVIadd#11`) at `0.48` to quartal/tritone-glass (`i-quartal`,
    `bIImaj7#11`, `sus4b9`, `tritone-glass`) at `0.85`.
- **Bundle validation (`scripts/verify-bundle.py`)**: **5/5 PASS** across all
  five full-stem bundles (`15` stems each; `04-drift-chamber` verified with `4`
  conductor timing points across `4/4→7/8→5/4→4/4`).
- **Bit-exact full-stem replay** (`01-velvet-live`, `r3/replay-sha256.log`,
  `4/4 cmp IDENTICAL`):
  - `score.json`: `c8b74000790878c0a91f2bb4c492a662bfacba710d9e81f62ffa761a4946b67e`
  - `afterglow-trace.json`: `faeb1eb6348c498ebeb12eb20c9e471541c52c2d3cf67298def839c8d9f7224e`
  - `raw.wav`: `d76eacbc078caa6b535d0ad10a89649b8e7003194b2cfd08f3272dbeddb988b1`
  - `master.wav`: `544722f06159314c1a579726bee5e9af148884bdeb0ca40de24cbd3f328dfebb`
- **Automated test suite and repo hygiene** (`r3/tests.log`, `main` `99295c1`):
  - `cargo test --release --locked --offline`: **104/104 PASS**, 0 failed, 0
    warnings (`lib` 26, `afterglow` 8, `core_v1_modular` 6 [71 modules],
    `frontier` 8, `genesis` 13, `laboratory` 22, `phase1_adapters` 9 [33
    voices], `phase2_ember` 6, `phase3_ecology` 3, `undertow` 3).
  - `python3 -m unittest discover -s scripts -p 'test_*.py'`: **7/7 PASS**
    (`test_homecoming` 3, `test_parallax` 2, `test_undertow` 2) — **111/111
    total PASS**, `0` `unsafe`, `0` compiler warnings, `0` `Cargo.toml` /
    `Cargo.lock` edits.

No subjective musical preference follows from these numerical checks.

## Multimodal listening and three-round revision history

*All judgments below come strictly from direct multimodal stereo MP3 audio
listening. In every round, the order-masked blind desk A/B reel was heard first
and its preference locked before unsealing `blind-manifest.json`.*

### Exact stereo MP3 files heard directly

- **Primary reviewer (`critic`)**:
  - **Round 1** (`r1/mp3/`, `r1/critic-notes.md`): full listens of
    `blind-desk-AB.mp3` (first, blind), `01-velvet-live.mp3` (`0–87.7 s`),
    `02-prism-bounce.mp3` (`0–67.0 s`), `03-obsidian-monolith.mp3` (`0–99.7 s`),
    `04-drift-chamber.mp3` (`0–81.6 s`), `compare-live-vs-control.mp3`
    (`0–48.4 s`), `compare-weirdness.mp3` (`0–42.8 s`),
    `compare-desk-vs-static.mp3` (`0–36.4 s`); focused listens of
    `01-velvet-control.mp3` (`18–82 s`), `05-velvet-grounded.mp3` (`15–82 s`),
    and `06-velvet-wild.mp3` (`15–82 s`).
  - **Round 2** (`r2/mp3/`, `r2/critic-notes.md`): full listens of
    `blind-desk-r2-AB.mp3` (first, blind), `01-velvet-live.mp3`,
    `02-prism-bounce.mp3`, `03-obsidian-monolith.mp3`, `04-drift-chamber.mp3`,
    `compare-r1-vs-r2.mp3`, `compare-live-vs-control.mp3`, and
    `compare-weirdness.mp3`.
  - **Round 3** (`r3/mp3/`, `r3/critic-notes.md`): full listens of
    `blind-desk-r3-AB.mp3` (first, blind), `01-velvet-live.mp3`,
    `02-prism-bounce.mp3`, `03-obsidian-monolith.mp3`, `04-drift-chamber.mp3`,
    `compare-r2-vs-r3.mp3`, `compare-live-vs-control.mp3`, and
    `compare-weirdness.mp3`.
- **Coordinator direct multimodal listens**: `r1/mp3/01-velvet-live.mp3`,
  `r1/mp3/sampler-4styles.mp3`, `r2/mp3/01-velvet-live.mp3`,
  `r2/mp3/compare-weirdness.mp3`, `r2/mp3/sampler-4styles-r2.mp3`,
  `r3/mp3/01-velvet-live.mp3`, `r3/mp3/compare-r2-vs-r3.mp3`, and
  `r3/mp3/sampler-4styles-r3.mp3`.
- **Studio audio-QA spot-checks** (encoding/boundary/level integrity only, not
  formal scoring): `r1/mp3/sampler-4styles.mp3`,
  `r1/mp3/compare-live-vs-control.mp3`, `r3/mp3/compare-r2-vs-r3.mp3`, and
  `r3/mp3/sampler-4styles-r3.mp3`.
- **Independent second-ear gap (Astra / Codex via Orchestra) and human
  listening**: An independent Codex review was attempted in Round 1
  (`r1/astra-notes.md`, task `568d9999bf544929af0102532a153d47`), which failed
  after ~9 s due to external ChatGPT/Codex account usage quota exhaustion; it
  was skipped in Round 2 and retried once in Round 3 (`r3/astra-notes.md`, task
  `a93bf8cf37b045ef9e3d530b2e15cff6`), which started cleanly and failed after
  ~15 s with `"Task output limit exceeded"` before producing review text. All
  model scores below therefore rest on `critic` (corroborated qualitatively by
  the coordinator's direct listens). Models can miss or disagree about musical
  details, and **human listening preference remains open**.

### Subjective scores across all three rounds (`critic`, out of 10)

*Calibration held constant across Rounds 1–3: 10 = commercial masterwork; 8 =
release-ready modern indie electronic track; 7 = strong demo with clear
identity; 6 = competent/pleasant with noticeable flaws.*

| Track | Fullness & Sustain (R3) | Modern Sound Design (R3) | Melodic Identity & Hook (R3) | Tension, Release & Form (R3) | 3D Depth & Clarity (R3) | R1 Avg | R2 Avg | R3 Avg | R1→R3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `03-obsidian-monolith` | 8.6 | 8.6 | 7.9 | 8.7 | 8.5 | 7.02 | 7.74 | **8.46** | +1.44 |
| `01-velvet-live` | 8.4 | 8.3 | 8.0 | 8.4 | 8.4 | 6.46 | 7.48 | **8.30** | +1.84 |
| `04-drift-chamber` | 8.2 | 8.3 | 7.8 | 8.4 | 8.6 | 6.68 | 7.36 | **8.26** | +1.58 |
| `02-prism-bounce` | 8.0 | 8.0 | 8.0 | 8.1 | 8.1 | 6.02 | 6.90 | **8.04** | +2.02 |
| `05-velvet-grounded` (`w=0.20`) | 8.4 | 8.3 | 7.9 | 7.9 | 8.3 | 6.46 | 7.32 | **8.16** | +1.70 |
| `06-velvet-wild` (`w=0.85`) | 8.2 | 8.2 | 7.7 | 8.5 | 8.0 | 6.46 | 7.14 | **8.12** | +1.66 |
| `01-velvet-control` (`control`) | 8.3 | 8.0 | 6.7 | 7.3 | 8.1 | 6.20 | 6.72 | **7.68** | +1.48 |
| **4-Style Flagship Mean** | **8.30** | **8.30** | **7.93** | **8.40** | **8.40** | **6.55** | **7.37** | **8.27** | **+1.72** |

### Empirical diagnosis and surgical fixes (R1 → R2 → R3)

1. **Round 1 (`6.55` flagship mean) — four clear empirical failures exposed by
   listening**:
   - **Autonomous desk lost the blind A/B (`blind-desk-AB.mp3`)**: Before
     unsealing, `critic` preferred Segment A (`01-velvet-static-desk`) over
     Segment B (`01-velvet-live`) because `11.4–13.1 dB` spectral carving and
     heavy binaural filtering on dry foreground layers hollowed out pad sustain
     and made transients feel hard and boxy once RMS-matched. In addition,
     `desk::process_bundle` had loaded only 13 score stems and skipped
     `14-chamber.wav` and `15-self-sample.wav`, confounding the first blind
     comparison.
   - **Inaudible self-sampling**: `15-self-sample.wav` sat at `-45` to
     `-50 dBFS` (`0.003–0.005` RMS), so the sound-to-score Act IV hook was
     perceptually buried (`live` beat `control` by only `+0.26`).
   - **Non-functional `--weirdness` control**: `0.20`, `0.48`, and `0.85`
     sounded nearly indistinguishable (`6.46 / 6.46 / 6.46`), with identical
     discovery/reharmonization counts and near-identical pitches.
   - **Cookie-cutter form and rough timbral edges**: All four archetypes shared
     an identical 5-part proportion template with 12–14 s Drop 2 cutoffs in
     `Prism` and `Drift`, `2–5 kHz` brittleness in `Prism`, low-mid mud in
     `Obsidian`, a repetitive nasal formant chirp in `Drift`, and quantized
     drums without fills.

2. **Round 2 (`7.37` flagship mean, `+0.82`) — desk redemption and arrangement
   leap, but Act IV self-sample overshot**:
   - **Desk fix (`d2ed17e`) won the unconfounded 15-vs-15 blind A/B
     decisively**: Switching to Mid-only carving capped `<= 4.34 dB`, transient
     low-mid unmasking, grounded direct `Bass`/`Perc`/`Lead`, and full
     `manifest.json` 15-stem loading completely restored pad warmth and cured
     `Obsidian`'s low-mid mud. In `blind-desk-r2-AB.mp3` (`-12.081 dBFS`),
     `critic` decisively chose Segment A (`01-velvet-live`) over Segment B
     (`01-velvet-static-desk`) for cleaner separation and 3D depth with zero
     hollowing. `desk.rs` was locked unchanged after Round 2.
   - **Arrangement and control fixes (`28437b7`)**: Five-axis `--weirdness`
     became recognizable within one second (`0.20` warm diatonic → `0.48`
     cinematic shimmer → `0.85` microtonal quartal/tritone-glass); `live` vs
     `control` widened to `+0.76` (`7.48` vs `6.72`); distinct style macro-arcs
     (`Obsidian` dead-silence drop vacuums, `Drift` `4/4→7/8→5/4→4/4` weave with
     the chirp removed, `Prism` punchy 7 s intro and warmer tone, humanized
     drums and 1-bar turnaround fills) lifted Acts I–III into the `8.0–8.5`
     range.
   - **Single remaining flaw (pendulum overshoot)**: Lifting `15-self-sample`
     from `-48 dBFS` all the way to `-18.3` to `-19.3 dBFS` (`0.109–0.122` RMS)
     with dense every-bar chops produced loud, bright, brassy stabs across Act
     IV that clashed with `Obsidian`'s dark atmosphere, made `Prism` feel
     frantic, disrupted `Drift`'s meditative spell, and partially buried the
     Cantor lead.

3. **Round 3 (`8.27` flagship mean, `+0.90` over R2 / `+1.72` over R1) —
   surgical Act IV vocal-ghost polish (`99295c1`)**:
   - Touching **only** `crates/bangerlab/src/afterglow.rs` (leaving `desk.rs`,
     `dsp.rs`, `sampler.rs`, and Acts I–III untouched), the Act IV self-sampled
     hook was rebuilt from a smooth breathy `cantor-lead + loom-pad + chamber`
     pool, calibrated down ~8–9 dB into `-27.2` to `-27.9 dBFS`, reshaped into
     sparse 4-bar call-and-response with ~72 ms attack / ~210 ms release,
     style-matched warmth LPF (`3.4 / 4.4 / 2.1 / 2.9 kHz`), and dotted-eighth
     whisper delay.
   - **All four flagship tracks crossed `8.0/10`**: `Obsidian` reached `8.46`
     (dark `2.1 kHz` haunted cavern whispers after the dead-silence drop),
     `Velvet` `8.30` (dreamy vocal halo weaving around Cantor and HyperGlass),
     `Drift` `8.26` (`8.6` 3D clarity with floating `5/4` mist echoes), and
     `Prism` `8.04` (`+2.02` total comeback from R1). `06-velvet-wild` (`0.85`)
     jumped `+0.98` to `8.12`, reading as controlled microtonal avant-garde
     rather than harsh detuned stabs, and `compare-live-vs-control.mp3` kept a
     clear `+0.62` advantage for live acoustic listening (`8.30` vs `7.68`, `+1.3`
     Melodic Identity, `+1.1` Tension/Release).
   - **Honest blind desk A/B outcome in Round 3 (`blind-desk-r3-AB.mp3`)**:
     Pre-unseal notes judged both 15-stem halves lush, warm, and free of
     hollowing, with a razor-thin preference for Segment B
     (`01-velvet-static-desk`) over Segment A (`01-velvet-live`). Seen across
     all three rounds, the result is coherent: Round 1's `11–13 dB` over-carving
     lost hard; Round 2's retuned desk decisively won blind A/B when unmasking a
     dense Act IV mix; and in Round 3, once Act IV itself was cleanly unmasked,
     autonomous carving settled to a transparent `0.46 dB` average—producing a
     near-tie that acts as a protective net under density without degrading an
     already balanced arrangement.
