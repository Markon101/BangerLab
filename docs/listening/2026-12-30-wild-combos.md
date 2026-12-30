# Wild Musical Combos · Dual-Critic Listening Catalog (2026-12-30)

**30 December 2026 · 12 Cross-Engine Compositions · Dual Independent Ear-First Multimodal Grading.**
Twelve deliberately wide-ranging BangerLab combinations—spanning full-band
[Crosstalk](../experiments/crosstalk-01.md) & [FB-01](../experiments/full-band-01.md)
ensembles, [Civilization](../experiments/civilization-01.md) environmental
branching + motif recall, [Afterglow](../experiments/afterglow-01.md) chained
into [Scatter/Voltage](../experiments/parallax-03.md) and standalone 3D `desk`
remixing, multi-stage symbolic pipelines (`nca`, `undertow`, `kinetic`,
`colossus` + `dialogue`, `reprise`, `ensemble`, `vary`, `tension`,
`orchestrate`, seeded `--voice-seed` recasting), frontier structural genotype
evolution (`genome evolve`), and extreme cross-coupled
[Living Mathematics Orchestra](../experiments/living-math-01.md)—were rendered
at 48 kHz, verified technically, loudness-matched linearly to `-18.0 LUFS`, and
graded strictly by ear by two independent multimodal critics in counterbalanced
order.

> **Epistemic boundary:** All listening scores, grades, and musical descriptions
> below come solely from blind multimodal audio auditioning and are kept
> **strictly distinct** from objective signal metrics (`oracle evaluate`,
> `verify-bundle.py`, loudness/peak/centroid telemetry). **Independent human
> listening preference remains open.**

---

## Study Provenance & Protocol

| Field | Value |
|---|---|
| **Git commit** | `HEAD 83f205a` (`83f205aa9c1779f2b4fc464357c401d1d68afa2b`) |
| **Platform & toolchain** | `aarch64` Android (Termux, 8 CPUs) · `rustc 1.100.1 (20ddd0171 2026-11-25)` |
| **Release binary** | `./target/release/bangerlab` · SHA-256 `fceeb51d420a11e2c3f1eac89d21549226473dd92764fc32d694c0f3acd0e610` |
| **Study archive (outside Git)** | `/sdcard/Download/BangerLab/2026-12-30_wild-combos/` |
| **Technical gate** | `12/12` `oracle evaluate` PASS · `0` clip samples across all 12 masters · `11/11` applicable bundles passed `scripts/verify-bundle.py` (`12` is standalone `orchestra`) |
| **Loudness-matched exports** | `12/12` linear 2-pass `ffmpeg loudnorm` (`-18.0 LUFS` target, `<= -1.0 dBTP` cap; track `11` used `LRA=24` to preserve `19.44 dB` dynamic contrast linearly): 24-bit 48 kHz stereo `Listening/*.flac` + 160 kb/s 48 kHz stereo `Review_MP3/*.mp3` |
| **Archive integrity** | `checksums.sha256` verified `31/31` files OK via `sha256sum -c` (`12` FLAC + `12` MP3 + `7` `metadata/*.json`, incl. `consensus-scores.json`) |
| **Independent critic protocol** | **Critic 1 (`critic-1`)**: reversed batch order (`07..12 -> 01..06`), audited `12/12` MP3 + `9/12` lossless FLAC (`01..06`, `08..10`). **Critic 2 (`critic-2`)**: forward order (`01..06 -> 07..12`), audited `12/12` MP3 + `6/12` lossless FLAC (`02`, `04`, `05`, `07`, `09`, `12`). Both critics were 100% blind to batch metadata, `oracle` metrics, MIDI, voice casts, and each other's ratings. |
| **Post-render sanity audition** | Separate multimodal glitch/artifact screening of `Review_MP3/01..12` confirmed zero clicks, dropouts, or unwanted distortion across all 12 tracks (no re-renders needed; excluded from critic scores). |

See [README.md](README.md) for full rubric definitions and letter-grade bands.

---

## Ranked Multimodal Listening Leaderboard

Ranked `#1`–`#12` by exact dual-critic consensus composite (unweighted mean of
`critic-1` and `critic-2` across the 5 rubric dimensions). All values were
validated and compiled by `metadata/compile_scores.py` into
`metadata/consensus-scores.json` inside the study archive (`12/12` arithmetic
and grade-band checks passed with `0` discrepancies).

| Rank | Track | Grade | Cons. | C1 | C2 | `\|Δ\|` | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Consensus Vibe Tags |
|---:|---|:---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| **#1** | [`02_velvet-subzero-nocturne`](#1--02_velvet-subzero-nocturne--velvet-subzero-nocturne-a--885) | **A+** | **8.85** | 9.00 (`S`) | 8.70 (`A+`) | 0.30 | 9.10 | 8.95 | 8.70 | 9.20 | 8.30 | frostbitten chamber electronica, velvet sub-bass nocturne, weeping orchestral strings |
| **#2** | [`05_afterglow-prism-scatter`](#2--05_afterglow-prism-scatter--afterglow-prism--scatter-voltage-a--873) | **A+** | **8.73** | 8.96 (`A+`) | 8.50 (`A`) | 0.46 | 8.80 | 8.65 | 8.70 | 8.85 | 8.65 | golden-hour orchestral pop, iridescent prism arpeggios, euphoric stereo scatter |
| **#3** | [`09_kinetic-glides-scatter-voltage`](#3--09_kinetic-glides-scatter-voltage--kinetic-polymetric-glides--scatter-voltage-a--869) | **A+** | **8.69** | 8.38 (`A`) | 9.00 (`S`) | 0.62 | 8.70 | 8.30 | 8.95 | 8.80 | 8.70 | high-voltage electro-funk, elastic portamento glides, crystalline stereo scatter |
| **#4** | [`04_glass-vacuum-crystal`](#4--04_glass-vacuum-crystal--glass-vacuum-crystal-a--838) | **A** | **8.38** | 8.18 (`A-`) | 8.58 (`A`) | 0.40 | 8.65 | 7.95 | 8.30 | 8.00 | 9.00 | bowed-glass sci-fi thriller, vacuum-drop IDM, uncanny orbital dread |
| **#5** | [`01_neon-acid-fullband`](#5--01_neon-acid-fullband--neon-acid-full-band-a--830) | **A** | **8.30** | 8.68 (`A+`) | 7.92 (`A-`) | 0.76 | 8.35 | 8.25 | 8.45 | 7.70 | 8.75 | acid-303 symphonic funk, woodwind breakbeat hybrid, high-octane genre clash |
| **#6** | [`06_afterglow-drift-desk3d`](#6--06_afterglow-drift-desk3d--afterglow-drift-odd-meter--desk-3d-a--827) | **A** | **8.27** | 8.46 (`A`) | 8.08 (`A-`) | 0.38 | 8.55 | 8.25 | 8.05 | 8.65 | 7.85 | bittersweet golden-hour brass, enveloping 3D stereo drift, dreamy downtempo |
| **#7** | [`07_nca-dialogue-tension-orchestrate-recast`](#7--07_nca-dialogue-tension-orchestrate-recast--nca-cellular--dialogue--tension--orchestrate--recast-a--821) | **A** | **8.21** | 7.68 (`B+`) | 8.74 (`A+`) | 1.06 | 7.90 | 8.50 | 8.35 | 8.15 | 8.15 | theatrical synth-orchestra dialogue, propulsive chase cue, lyrical solo breakdown |
| **#8** | [`10_colossus-vary-tension-recast`](#8--10_colossus-vary-tension-recast--colossus--vary--tension--recast-a---793) | **A-** | **7.93** | 8.16 (`A-`) | 7.70 (`B+`) | 0.46 | 8.40 | 7.60 | 7.95 | 8.55 | 7.15 | monolithic dark brass, titanic stomping percussion, widescreen sci-fi epic |
| **#9** | [`03_iron-cathedral-wilderness-recall`](#9--03_iron-cathedral-wilderness-recall--iron-cathedral--wilderness-recall-a---791) | **A-** | **7.91** | 8.28 (`A`) | 7.54 (`B+`) | 0.74 | 7.85 | 7.90 | 7.75 | 7.70 | 8.35 | gothic industrial chamber, fragile solo piano ruins, dark cathedral organ |
| **#10** | [`08_undertow-reprise-ensemble-recast`](#10--08_undertow-reprise-ensemble-recast--undertow--reprise--ensemble--recast-b--747) | **B+** | **7.47** | 8.10 (`A-`) | 6.84 (`B-`) | 1.26 | 8.00 | 7.30 | 7.05 | 7.40 | 7.60 | subterranean nocturnal downtempo, velvety aquatic brass, rubbery slow-burn |
| **#11** | [`11_genome-frontier-evolved`](#11--11_genome-frontier-evolved--frontier-gen-3-evolved-microtonal-genotype-b--715) | **B** | **7.15** | 7.04 (`B`) | 7.26 (`B`) | 0.22 | 6.80 | 7.15 | 7.05 | 7.20 | 7.55 | austere biomechanical synth, uncanny micro-detuned organ, motorik sci-fi |
| **#12** | [`12_living-math-orchestra-wild`](#12--12_living-math-orchestra-wild--living-mathematics-orchestra-extreme-cross-coupling-c--583) | **C** | **5.83** | 6.44 (`C+`) | 5.22 (`D`) | 1.22 | 5.05 | 5.70 | 5.75 | 4.80 | 7.85 | raw algorithmic counterpoint, nasal pitch-glide ostinato, abrasive outsider etude |

### Inter-Rater Agreement & Disagreement Analysis

- **Overall composite agreement (`n = 12`)**:
  - **Pearson `r = 0.7328`** · **Spearman `rho = 0.5245`** · **Mean Absolute Difference (`MAD`) = `0.6567`** · **RMSD = `0.7402`**
  - **Consensus distribution**: mean `7.98`, population SD `0.81` (`5.83`–`8.85`).
  - **Calibration spread**: `critic-1` mean `8.11` (SD `0.72`, `6.44`–`9.00`); `critic-2` mean `7.84` (SD `1.01`, `5.22`–`9.00`); mean signed drift `C1 - C2 = +0.2733`.
  - **Counterbalanced batch check**: Batch A (`01..06`) `C1 - C2 = +0.3733` (`MAD = 0.5067`); Batch B (`07..12`) `C1 - C2 = +0.1733` (`MAD = 0.8067`). `critic-1` (who heard Batch B first, then Batch A) rated Batch A slightly warmer relative to `critic-2`, while Batch B triggered larger aesthetic splits despite smaller mean offset.
  - **Tightest agreements**: `#11` `11_genome-frontier-evolved` (`|Δ| = 0.22`, both `B`) and `#1` `02_velvet-subzero-nocturne` (`|Δ| = 0.30`, `S` vs. `A+`). Both critics independently placed `12_living-math-orchestra-wild` dead last (`#12/12`) and `11_genome-frontier-evolved` `#11/12`.

| Dimension | Pearson `r` | Spearman `rho` | MAD | Mean `C1 - C2` | Consensus Mean | Agreement takeaway |
|---|---:|---:|---:|---:|---:|---|
| `space_mix` | **0.8707** | **0.7215** | 0.60 | +0.05 | 7.92 | Strongest agreement: mix clarity, headroom, and congestion were heard almost identically |
| `timbre` | **0.8462** | 0.5509 | **0.59** | +0.21 | 8.01 | High consensus on lush hybrid warmth vs. brittle/nasal raw synthesis |
| `melody_harmony` | 0.7364 | 0.5315 | 0.70 | +0.43 | 7.88 | Moderate-strong correlation; `C2` demanded explicit foreground solo hooks |
| `groove_pacing` | 0.6241 | 0.5413 | 0.89 | +0.41 | 7.92 | Widest MAD: split on patient ambient intros (`08`) and beatless hocketing (`12`) |
| `originality` | 0.4909 | 0.5684 | 0.65 | +0.27 | **8.16** | Highest study mean, reflecting genuinely diverse wild-combo architectures |

- **Top 3 composite disagreements (`|Δ| > 1.0`)**:
  1. **`08_undertow-reprise-ensemble-recast` (`|Δ| = 1.26`, `C1 8.10 A-` vs. `C2 6.84 B-`)**: Largest split in the study (`groove_pacing` `8.0` vs. `6.1`, `melody_harmony` `8.1` vs. `6.5`). `critic-1` prized the patient 24-second nocturnal slow-burn; `critic-2` penalized spending nearly half the runtime in a static intro without ever building to a climax.
  2. **`12_living-math-orchestra-wild` (`|Δ| = 1.22`, `C1 6.44 C+` vs. `C2 5.22 D`)**: Full agreement on rank (`#12/12` for both) and diagnosis (harsh nasal raw oscillators, bone-dry mix, abrupt `0:49` cutoff); split purely on floor severity (`groove_pacing` `6.7` vs. `4.8`: `C1` credited beatless contrapuntal drive while `C2` judged the rigid loops ungrooved).
  3. **`07_nca-dialogue-tension-orchestrate-recast` (`|Δ| = 1.06`, `C1 7.68 B+` vs. `C2 8.74 A+`)**: Inverted polarity (`groove_pacing` `7.7` vs. `9.0`, `originality` `7.5` vs. `8.8`, `melody_harmony` `8.0` vs. `9.0`). `critic-2` hailed the `0:23–0:31` solo breakdown as the study's most poignant melody; `critic-1` heard brittle upper-mid digital leads and a jarring `0:23` pitch-swoop transition.

---

## Objective Signal Telemetry (Strictly Separate from Listening Scores)

All numbers below are deterministic measurements on the rendered 48 kHz float
masters (`oracle evaluate`, `scripts/verify-bundle.py`) and 2-pass linear
`ffmpeg loudnorm` exports (`Listening/*.flac`). They played **zero** role in
either critic's listening score.

| Track (Rank) | Pipeline Family | Dur (s) | Wall (s) | Master Peak | Export LUFS / dBTP | Centroid (Hz) | Stereo Corr | Dyn Contrast (dB) | ORACLE | `verify-bundle` | Master SHA-256 (prefix) |
|---|---|---:|---:|---:|---:|---:|---:|---:|:---:|---|---|
| `01_neon-acid-fullband` (`#5`) | `crosstalk` (`neon-bounce`, `--full-band`) | 52.45 | 43.31 | 0.8572 | -18.0 / -5.0 | 546.8 | 0.8945 | 11.27 | PASS (`0` clips) | PASS (`16` stems, `15` MIDI) | `2bb8d4c81ac6` |
| `02_velvet-subzero-nocturne` (`#1`) | `crosstalk` (`velvet-band`, `--full-band`) | 57.06 | 56.05 | 0.8407 | -18.0 / -1.9 | 431.8 | 0.9054 | 10.90 | PASS (`0` clips) | PASS (`16` stems, `15` MIDI) | `d736319edebb` |
| `03_iron-cathedral-wilderness-recall` (`#9`) | `civilization` (`cathedral -> wilderness`, `--recall`) | 57.43 | 47.59 | 0.8824 | -18.0 / -4.6 | 547.5 | 0.9110 | 12.53 | PASS (`0` clips) | PASS (both origin & recall) | `2b0c719d7891` |
| `04_glass-vacuum-crystal` (`#4`) | `crosstalk` (`glass-quartet`, `--full-band`) | 55.81 | 22.91 | 0.7864 | -18.0 / -4.3 | 627.9 | 0.8438 | 8.62 | PASS (`0` clips) | PASS (`16` stems, `15` MIDI) | `8a8e94834b04` |
| `05_afterglow-prism-scatter` (`#2`) | `afterglow` (`prism`) `-> scatter` (`+voltage`) | 45.71 | 30.82 | 0.9937 | -17.9 / -4.9 | 559.1 | 0.8033 | 6.65 | PASS (`0` clips) | PASS on source bundle\* | `1d8808ea7bd6` |
| `06_afterglow-drift-desk3d` (`#6`) | `afterglow` (`drift`) `-> desk` (3D) | 52.11 | 41.18 | 0.8398 | -18.0 / -4.9 | 486.7 | 0.7859 | 7.14 | PASS (`0` clips) | PASS on source bundle\* | `c03e4620c1a3` |
| `07_nca-dialogue-tension-orchestrate-recast` (`#7`) | `compose:nca -> dialogue -> tension -> orchestrate -> render` | 50.61 | 18.12 | 0.9317 | -18.0 / -7.3 | 619.7 | 0.8789 | 12.54 | PASS (`0` clips) | PASS (`19` MIDI tracks) | `eaa2d4175f54` |
| `08_undertow-reprise-ensemble-recast` (`#10`) | `compose:undertow -> reprise -> ensemble -> render` | 54.79 | 6.52 | 0.8365 | -18.0 / -3.5 | 200.4 | 0.9336 | 14.07 | PASS (`0` clips) | PASS (`12` MIDI tracks) | `95e1eec35f59` |
| `09_kinetic-glides-scatter-voltage` (`#3`) | `generate:kinetic -> scatter` (`+voltage`) | 43.11 | 8.14 | 0.8634 | -17.9 / -5.6 | 433.5 | 0.8217 | 6.13 | PASS (`0` clips) | PASS on `base_bundle`\* | `acec0618a3b8` |
| `10_colossus-vary-tension-recast` (`#8`) | `compose:colossus -> vary -> tension -> render` | 48.45 | 5.01 | 0.9352 | -18.0 / -7.7 | 268.8 | 0.9490 | 7.42 | PASS (`0` clips) | PASS (`17` MIDI tracks) | `cec595c15e6e` |
| `11_genome-frontier-evolved` (`#11`) | `genome evolve` (`frontier`) `-> genome render` | 58.06 | 189.12 | 0.9231 | -18.0 / -6.8 | 608.9 | 0.9455 | 19.44 | PASS (`0` clips) | PASS (`13` MIDI tracks) | `db4ddfd134e4` |
| `12_living-math-orchestra-wild` (`#12`) | `orchestra render` (all 4 living-math engines) | 50.91 | 4.72 | 0.9410 | -17.9 / -8.9 | 483.0 | 0.9785 | 3.02 | PASS (`0` clips) | N/A (standalone)\* | `d9e4278733c3` |

\* **Edge-case & bundle notes from `batch-a.json` / `batch-b.json`**:
- **`03` (`civilization`)**: `civilization perform` has no direct `--weirdness` flag; branching `cathedral` (`weirdness_bias 0.34`) → `wilderness` (`0.86`) drove effective `weird=0.901` (`comp=0.745`, `dens=0.597`, `root=43`). Both `origin` and `wilderness-recall` passed `oracle` and `verify-bundle.py`.
- **`05` & `09` (`scatter`)**: `scatter` emits standalone post-process layouts (`mix.wav`, `scatter.wav`, `voltage.wav`, `options.json`, `report.json`) without `manifest.json`/MIDI; `verify-bundle.py` passed on both upstream source bundles. Because `scatter` operates directly on `raw.wav` without a post-limiter, track `05`'s bold `synth=0.60` / `width=0.96` pushed peak to `0.993711` (`0` clips, `mono_error_peak = 1.70e-7`; a conservative `width=0.92, synth=0.35` sibling was also verified clean at peak `0.981747` before keeping `synth=0.60`). `scatter` slices exact musical bar boundaries (omitting upstream reverb tails) and ended cleanly on sustained decay with zero click.
- **`06` (`desk`)**: standalone `desk` re-mixes all 15 aligned manifest stems into `master.wav`, `desk-report.json`, and `options.json`; `verify-bundle.py` passed on upstream `afterglow_bundle`. Stereo correlation opened from `0.8152` → `0.7859` while keeping `mono_sub_corr = 1.0`.
- **`10` (`colossus -> vary`)**: `vary --memory --reply-to choir-high --long-bass` added 3 Orbit replies and tuned 8 `sub-boom` drops, while honestly recording `recalls = []` and `rumble_bars = null` (the Colossus score had no free rumble window or recall motif triggers).
- **`11` (`genome`)**: `source_lra = 15.1` (`dynamic_contrast_db = 19.44 dB`) prompted re-export with `loudnorm LRA=24` so 2-pass normalization stayed strictly linear (`-18.0 LUFS`, `-6.8 dBTP`) without compressing dynamics.
- **`12` (`orchestra`)**: outputs `master.wav`, `living-math-trace.json`, and `manifest.json` (not a MIDI/score bundle, so `verify-bundle.py` is N/A). `SabraTurbulenceEngine` is a reduced-order 16-shell helical triad cascade proxy, not a 3D Navier–Stokes PDE.

---

## Detailed Per-Track Listening Profiles (Ordered by Rank `#1`–`#12`)

### #1 · `02_velvet-subzero-nocturne` — Velvet Subzero Nocturne (`A+` · `8.85`)

**Reproducible CLI command:**
```sh
./target/release/bangerlab crosstalk \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/02_velvet-subzero-nocturne \
  --ensemble velvet-band --full-band --seed 2089 --voice-seed 7741 --bars 20 \
  --root C2 --weirdness 0.28 --competition 0.58 --listen-coupling 0.95 \
  --density 0.36 --space 0.94 --desk 0.82 --scatter 0.42 --chamber 0.78 \
  --living-math 0.76 --partial-motion 0.85 --conductor 0.80 --rate 48000
```

**Audio files heard:**
- `critic-1`: `Review_MP3/02_velvet-subzero-nocturne.mp3`, `Listening/02_velvet-subzero-nocturne.flac`
- `critic-2`: `Review_MP3/02_velvet-subzero-nocturne.mp3`, `Listening/02_velvet-subzero-nocturne.flac`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 9.2 | 9.1 | 8.8 | 9.3 | 8.6 | **9.00** | `S` | `#1` |
| `critic-2` | 9.0 | 8.8 | 8.6 | 9.1 | 8.0 | **8.70** | `A+` | `#3` |
| **Consensus** (`Δ C1-C2`) | **9.10** (+0.2) | **8.95** (+0.3) | **8.70** (+0.2) | **9.20** (+0.2) | **8.30** (+0.6) | **8.85** (+0.30) | **A+** | **#1** |

**Vibe tags:** `frostbitten chamber electronica`, `velvet sub-bass nocturne`, `weeping orchestral strings`, `icy-nocturne`, `audiophile cinematic poise`

**Listening description (`0:00` → `0:57`):**
- **Intro (`0:00–0:14`)**: Emerges out of frozen mist on a deep, velvety subterranean bass-and-low-brass swell (`0:00–0:03`) beneath crystalline piano/celesta droplets (`0:02–0:05`), mournful bowed-string harmonics, and dark muted horns (`0:06–0:13`), tightening via whisper-crisp filtered percussion ticks and a delicate breathy riser into a poised silence at `0:14`.
- **Development (`0:15–0:29`)**: Drops into a hypnotic, weighty half-time nocturnal groove—immaculate deep sub-kick, dry-crisp snare, delicate hi-hat glints, luminous piano/chime touches, and weeping legato upper lines floating across vast negative space.
- **Climax (`0:29–0:49`)**: Percussion dissolves gracefully at `0:29` into cavernous low-brass and sub-bass sighs before sweeping warm horns and aching high strings bloom into a deeply poignant film-score summit (`0:33–0:48`) over steady sub pulse and frosty upper sparkles.
- **Outro (`0:49–0:57`)**: Settles unhurriedly onto a tender resolving orchestral chord that exhales naturally into silence.

**Standout moments:**
- Highest consensus `space_mix` (`9.20`), `timbre` (`9.10`), and `melody_harmony` (`8.95`) in the entire study—both critics independently confirmed reference-grade lossless staging, subterranean low-end control, and zero mud or harshness.
- Seamless, completely organic fusion of icy minimalist electronica and emotionally weightful chamber orchestration with natural breathing cadences.

**Honest critiques & disagreements:**
- Tight agreement (`|Δ| = 0.30`); the only spread (`+0.6` on `originality`) reflects both critics noting it operates inside a refined neoclassical/cinematic-downtempo lineage rather than pursuing avant-garde shock.
- Both critics wanted the sublime `0:15–0:29` half-time pocket to stay longer and introduce one distinct foreground solo motif before lifting into the beatless orchestral sweep.

**Next creative direction:** Double the length of the `0:15–0:29` velvet downtempo pocket and weave an intimate solo cello or muted-horn countermelody through it to bridge the frosty intro directly into the sweeping orchestral elevation.

**Technical & generative notes (separated):**
- `crosstalk` `velvet-band`, `94 BPM`, deepest legal root `C2` (`MIDI 36`), `20` bars, `density=0.36`, `space=0.94`, `listen-coupling=0.95`.
- Voice cast (`--voice-seed 7741`): `vox-lead=pipe_organ`, `vox-touch=waveguide`, `glass-pad=analog_brass`, `glass-wall=spectral_pad`, `glass-thread=hyper_glass`, `spark-pluck=grand_piano`, `spark-orbit=wave_packet`, `floor-bass=bass`, `floor-sub=sub_boom`.
- Lowest Batch A centroid (`431.8 Hz`), high crest (`18.44 dB`), linear loudnorm `-18.0 LUFS / -1.9 dBTP`.
- Digests: master `d736319edebb9c34bcf16961125ac6ff5dcdc789583556efed2a62d7e050004e` · FLAC `9049912f6a882affdde2259381746ccc1ce69b5ad265fae1cd295948af66e05d` · MP3 `bafd875700d3718784e8600a61b000c55a4f3977b21344964e51cce768db59ca`.

---

### #2 · `05_afterglow-prism-scatter` — Afterglow Prism + Scatter Voltage (`A+` · `8.73`)

**Reproducible CLI commands:**
```sh
./target/release/bangerlab afterglow \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/05_afterglow-prism-scatter/afterglow_bundle \
  --style prism --seed 6203 --voice-seed 4219 --bars 24 --root G3 \
  --listen-coupling 0.94 --weirdness 0.78 --sustain 0.78 --space 0.72 \
  --desk 0.78 --scatter 0.42 --chamber 0.52 --rate 48000

./target/release/bangerlab scatter \
  --tracks cantor-lead,scavenger-reply,loom-glass --start-bar 0 --bars 24 \
  --width 0.96 --speed 2.6 --synth 0.60 --morph 0.82 --arc \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/05_afterglow-prism-scatter/scatter_out \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/05_afterglow-prism-scatter/afterglow_bundle
```

**Audio files heard:**
- `critic-1`: `Review_MP3/05_afterglow-prism-scatter.mp3`, `Listening/05_afterglow-prism-scatter.flac`
- `critic-2`: `Review_MP3/05_afterglow-prism-scatter.mp3`, `Listening/05_afterglow-prism-scatter.flac`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 9.0 | 9.0 | 8.9 | 9.0 | 8.9 | **8.96** | `A+` | `#2` |
| `critic-2` | 8.6 | 8.3 | 8.5 | 8.7 | 8.4 | **8.50** | `A` | `#5` |
| **Consensus** (`Δ C1-C2`) | **8.80** (+0.4) | **8.65** (+0.7) | **8.70** (+0.4) | **8.85** (+0.3) | **8.65** (+0.5) | **8.73** (+0.46) | **A+** | **#2** |

**Vibe tags:** `golden-hour orchestral pop`, `crystalline prism arpeggios`, `iridescent`, `stereo-scatter`, `effervescent future-beats`

**Listening description (`0:00` → `0:45.7`):**
- **Intro (`0:00–0:04`)**: Blooms immediately with a sunlit warm chord wash, sparkling upward harp/celesta shimmer, and bright horn-bell harmonic opening snapped into motion by a crisp snare pickup at `0:03–0:04`.
- **Development (`0:04–0:15`)**: Ignites pure golden-hour euphoria—bouncy syncopated percussion and warm melodic bass anchor a kaleidoscopic stereo scatter of shimmering bell/mallet prism arpeggios, joyful rapid woodwind-like flourishes, and glowing warm brass fanfare chords popping cleanly across left-center-right.
- **Breakdown (`0:15–0:22`)**: Drums pull back cleanly into a glowing, weightless harmonic suspension of lush warm chords, twinkling high crystal overtones, and a poignant rising horn swell (`0:18–0:21`) before a crisp rhythmic intake.
- **Climax & Outro (`0:22–0:45.7`)**: Erupts into an ecstatic, full-spectrum return layering radiant stereo cascades, celebratory brass chords, and agile darting runs (`0:22–0:38`), resolving smoothly at `0:38` onto a softly pulsing twilight afterglow chord that decays cleanly to silence.

**Standout moments:**
- Most balanced all-rounder in the top tier: every single dimension sits between `8.65` and `8.85` consensus (`#2` `timbre`, `#2` `melody_harmony`, `#2` `space_mix`).
- Iridescent, sunlit harmonic warmth paired with rock-solid low-end grounding and pristine lossless stereo scatter that never collapses into mud.
- The `0:15–0:22` weightless horn-and-string suspension elevates the `0:22–0:38` payoff dramatically inside a compact 45.7-second frame.

**Honest critiques & disagreements:**
- Moderate gap (`|Δ| = 0.46`, largest on `melody_harmony` `+0.7`): `critic-1` heard thrilling triumphant horn/woodwind counterlines, while `critic-2` felt harmonic color carried the piece without one sustained, singing top-line melody floating above the arpeggio scatter.
- Both noted that at `45.7 s` it fades just as the ecstatic climax hits full stride, and the densest bars (`0:24–0:36`) run slightly bright/tinkling with less negative space than `#1`.

**Next creative direction:** Extend the form with a contrasting tender second verse and float a warm legato flute or lyric brass lead over a double-length final refrain while softening a touch of upper chime density.

**Technical & generative notes (separated):**
- `afterglow` `prism`, `126 BPM`, root `G3`, `24` bars (`45.714 s` exact bar-aligned `scatter` slice), `wall_s = 30.82` (`27.98` afterglow + `2.85` scatter).
- Voice cast (`--voice-seed 4219`): `cantor-lead=flue_organ`, `cantor-pluck=modal`, `scavenger-reply=cascade`, `scavenger-orbit=wave_packet`, `loom-glass=additive`, `loom-pad=analog_brass`, `anchor-bass=reese`, `sub-boom=sub_boom`.
- `scatter` displaced 3 pitched stems (`width=0.96, speed=2.6, morph=0.82, --arc`) + octave-down Voltage synth (`synth=0.60`): `mono_error_peak = 1.70e-7`, `scatter_rms = 0.01811`, `raw_peak = 0.993711` (`0` clips), `stereo_correlation = 0.8033`.
- Digests: master `1d8808ea7bd62d5a1d9c58118b662556485cd46ecd4fcc610170c954a9cac269` · FLAC `a360288ee5334e067fd525a4840165f7bbf4fb355da6f11bbe35e9167578ca44` · MP3 `d5a9537eea2d8e86b75eb268b09ed6eec3e96c34aae046ca1826e9e54fc1dd8c`.

---

### #3 · `09_kinetic-glides-scatter-voltage` — Kinetic Polymetric Glides + Scatter Voltage (`A+` · `8.69`)

**Reproducible CLI commands:**
```sh
./target/release/bangerlab generate \
  --composer kinetic --genre "progressive:0.95,hyperpop:0.75" --seed 9137 \
  --bars 24 --root "C#3" --creativity 0.90 --voice-seed 9923 --rate 48000 \
  --threads 4 \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/09_kinetic-glides-scatter-voltage/base_bundle

./target/release/bangerlab scatter \
  --tracks "pilot,common-tones,chime,sparkle" --start-bar 0 --bars 24 \
  --width 1.0 --speed 2.6 --synth 0.68 --morph 0.78 --arc \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/09_kinetic-glides-scatter-voltage/scattered \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/09_kinetic-glides-scatter-voltage/base_bundle
```

**Audio files heard:**
- `critic-1`: `Review_MP3/09_kinetic-glides-scatter-voltage.mp3`, `Listening/09_kinetic-glides-scatter-voltage.flac`
- `critic-2`: `Review_MP3/09_kinetic-glides-scatter-voltage.mp3`, `Listening/09_kinetic-glides-scatter-voltage.flac`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 8.3 | 8.2 | 8.6 | 8.4 | 8.4 | **8.38** | `A` | `#5` |
| `critic-2` | 9.1 | 8.4 | 9.3 | 9.2 | 9.0 | **9.00** | `S` | `#1` |
| **Consensus** (`Δ C1-C2`) | **8.70** (-0.8) | **8.30** (-0.2) | **8.95** (-0.7) | **8.80** (-0.8) | **8.70** (-0.6) | **8.69** (-0.62) | **A+** | **#3** |

**Vibe tags:** `high-voltage-electro`, `elastic portamento glides`, `neon electro-funk`, `stereo-scatter`, `hyper-kinetic groove`

**Listening description (`0:00` → `0:43.1`):**
- **Intro (`0:00–0:05`)**: Opens immediately with gleaming futuristic synth pad chords and sparkling crystalline plucks snapping cleanly into gear at `0:04–0:05`.
- **Kinetic Sprint (`0:05–0:21`)**: Ignites an electrifying, rubbery electro-funk groove with punchy kick, crisp snapping snare, bouncy voltage/FM bass, stereo-scattered micro-percussion, and acrobatic portamento synth leads zipping playfully across the panorama—catapulting via a gleaming upward filter/glide sweep (`0:13–0:15`) into a razor-locked full-tilt sprint (`0:15–0:21`).
- **Ambient Suspension (`0:21–0:31`)**: Cuts cleanly into expansive, weightless sci-fi pads and glowing crystal bell chimes (`0:25–0:28`) before an electric upward riser and rapid fill snap back at `0:29–0:31`.
- **Climax & Outro (`0:31–0:43.1`)**: Returns at peak voltage with sparkling stereo scatter and elastic syncopated glides (`0:31–0:39`), landing cleanly at `0:39–0:40` on a shimmering resolved pad and bell tail.

**Standout moments:**
- Highest consensus `groove_pacing` (`8.95`) in the entire study—both critics praised the portamento glides and scattered syncopations as joyful, vocal, and exhilarating (`#1` overall for `critic-2` at `9.00 S`, `#1` in Batch B for `critic-1`).
- Pristine lossless mix clarity (`8.80` consensus) combining active 3D stereo scatter with tight centered drum and sub-octave bass weight—produced in just `8.14 s` total wall time.

**Honest critiques & disagreements:**
- `critic-2` awarded `S` (`9.00`) while `critic-1` kept it at `A` (`8.38`, `Δ = -0.62`, noting slightly crowded upper-mid squelch in `0:15–0:20` and brevity).
- Both critics independently flagged the same structural limitation: the second drop (`0:31–0:39`) is brief (~7–8 s) and mirrors the first sprint's palette closely rather than mutating into a new melodic hook or harmonic key lift.

**Next creative direction:** Double the length of the `0:31–0:39` finale and add a soaring harmonized counter-glide or key-lift modulation so the second sprint escalates decisively beyond the first.

**Technical & generative notes (separated):**
- Schema-2 `kinetic` composer, root `C#3`, `24` bars, cycling polymeters `7/8 -> 4/4 -> 5/4 -> 4/4 -> 6/8` across `13` timing points with `75` per-note pitch glides (`pilot: 52/81`, `vocal: 9/17`, `sub: 14/46`).
- Voice cast (`--voice-seed 9923`): `pilot=cascade`, `vocal=pipe_organ`, `common-tones=analog_brass`, `chime=grand_piano`, `sub=reese`, `sparkle=prism_pluck`.
- 4-stem `scatter` (`width=1.0, speed=2.6, synth=0.68, morph=0.78, --arc`): `mono_error_peak = 1.66e-7`, `scatter_rms = 0.02095`, `raw_peak = 0.8634`, `stereo_correlation = 0.8217`, `wall_s = 8.14` (`3.04` generate + `5.10` scatter).
- Digests: master `acec0618a3b8f0aa333ba8c4989b1e60f79519184d290ee7d0102b9f246e4aa0` · FLAC `2ec8a216eac189660ee3d56ba38164096e0ea84707377b65bc64677c910ad147` · MP3 `263bda75d9c71d261ec92414bd5231ace4de97de2e196260ed983cdc9be725e5`.

---

### #4 · `04_glass-vacuum-crystal` — Glass Vacuum Crystal (`A` · `8.38`)

**Reproducible CLI command:**
```sh
./target/release/bangerlab crosstalk \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/04_glass-vacuum-crystal \
  --ensemble glass-quartet --full-band --seed 5527 --voice-seed 9913 --bars 22 \
  --root E3 --weirdness 0.72 --competition 0.96 --listen-coupling 0.94 \
  --density 0.30 --space 0.90 --desk 0.86 --scatter 0.68 --chamber 0.74 \
  --living-math 0.90 --partial-motion 1.0 --conductor 0.85 --rate 48000
```

**Audio files heard:**
- `critic-1`: `Review_MP3/04_glass-vacuum-crystal.mp3`, `Listening/04_glass-vacuum-crystal.flac`
- `critic-2`: `Review_MP3/04_glass-vacuum-crystal.mp3`, `Listening/04_glass-vacuum-crystal.flac`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 8.5 | 7.8 | 8.1 | 7.7 | 8.8 | **8.18** | `A-` | `#7` |
| `critic-2` | 8.8 | 8.1 | 8.5 | 8.3 | 9.2 | **8.58** | `A` | `#4` |
| **Consensus** (`Δ C1-C2`) | **8.65** (-0.3) | **7.95** (-0.3) | **8.30** (-0.4) | **8.00** (-0.6) | **9.00** (-0.4) | **8.38** (-0.40) | **A** | **#4** |

**Vibe tags:** `bowed-glass`, `uncanny sci-fi thriller`, `crystalline-idm`, `vacuum-drops`, `orbital dread cinema`

**Listening description (`0:00` → `0:55.8`):**
- **Intro (`0:00–0:13`)**: Builds an airless outer-space crystal cavern from ominous dark low-string/brass groans beneath eerie singing bowed-glass / whistling harmonic glissandos (`0:02–0:04`, `0:07–0:11`) and dissonant crystalline clusters, snapping shut into a tactile vacuum-suction drop at `0:12–0:13`.
- **Development (`0:14–0:26`)**: Launches a dry, razor-tight skittering IDM/glitch-breakbeat groove interlocking crisp rimshot/snare hits, taut staccato strings, dark pumping bass, sparkling crystal arpeggios, and overhead whistling glass glides before collapsing into a second vacuum-inhale drop at `0:25–0:26`.
- **Climax (`0:27–0:45`)**: Escalates into an urgent, claustrophobic symphonic-thriller crescendo colliding broken-beat percussion, bold brass cries (`0:31–0:36`), tritone-tinged orchestral swells, and piercing crystalline glissandos (`0:34–0:38`).
- **Outro (`0:45–0:55.8`)**: Pulls the floor out cleanly onto a vast, shivering icy string-and-glass sustain dissolving slowly into cold void silence.

**Standout moments:**
- **Highest consensus `originality` (`9.00`) in the entire 12-track catalog** (`8.8` / `9.2`)—both critics independently hailed it as an instantly recognizable, avant-garde sci-fi thriller world fused with razor-sharp IDM percussion.
- Tactile vacuum-drop silence pockets (`0:13`, `0:25–0:26`) and vivid timbral contrast between dry broken percussion, bowed-glass harmonics, and ominous low orchestral weight.

**Honest critiques & disagreements:**
- Strong consensus (`|Δ| = 0.40`); `critic-2` gave higher marks to lossless depth (`space_mix` `8.3` vs. `7.7`), while both critics pinpointed the exact same acoustic flaw: high-register whistling glass peaks around `0:02–0:05` and `0:34–0:38` edge toward piercing in the `2–5 kHz` band and crowd the upper mids at climax.
- Prioritizes atmospheric dread and gestural glides over a memorable lyrical theme (`melody_harmony = 7.95`).

**Next creative direction:** Apply gentle dynamic de-harshing around `3–5 kHz` on the highest bowed-glass resonances and open one brief stripped-down vacuum breath before the final surge so its uncanny dread stays silky at full volume.

**Technical & generative notes (separated):**
- `crosstalk` `glass-quartet`, `106 BPM`, root `E3` (`MIDI 52`), `22` bars, extreme minimalism (`competition=0.96`, `density=0.30`, `space=0.90`, `partial-motion=1.0`, `living-math=0.90`).
- Voice cast (`--voice-seed 9913`): `vox-lead=air_choir`, `vox-touch=grand_piano`, `glass-pad=hyper_glass`, `glass-wall=analog_brass`, `glass-thread=formant`, `spark-pluck=waveguide`, `spark-orbit=cascade`, `floor-bass=bass`, `floor-sub=tuned_drop`.
- Highest spectral centroid of Batch A (`627.9 Hz`), widest master headroom (`peak = 0.7864`, `0` clips), fast `22.91 s` wall time.
- Digests: master `8a8e94834b0414a5dd9e5915b39e3ace2d7b9c6ad3e61c8a09ec72c60f9cd748` · FLAC `f2231ad34d599be58484b87322192eebb3554eb5ccf029a7cdcc8f2e86f17f21` · MP3 `b40d8e9f6b82a54a993d34429b994d44d6567d15ef7e2e70d159e33c3c85026a`.

---

### #5 · `01_neon-acid-fullband` — Neon Acid Full-Band (`A` · `8.30`)

**Reproducible CLI command:**
```sh
./target/release/bangerlab crosstalk \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/01_neon-acid-fullband \
  --ensemble neon-bounce --full-band --seed 9041 --voice-seed 31337 --bars 24 \
  --root F#2 --weirdness 0.82 --competition 0.92 --listen-coupling 0.94 \
  --density 0.80 --space 0.58 --desk 0.84 --scatter 0.72 --chamber 0.62 \
  --living-math 1.0 --partial-motion 1.0 --conductor 0.90 --rate 48000
```

**Audio files heard:**
- `critic-1`: `Review_MP3/01_neon-acid-fullband.mp3`, `Listening/01_neon-acid-fullband.flac`
- `critic-2`: `Review_MP3/01_neon-acid-fullband.mp3`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 8.8 | 8.7 | 8.8 | 8.0 | 9.1 | **8.68** | `A+` | `#3` |
| `critic-2` | 7.9 | 7.8 | 8.1 | 7.4 | 8.4 | **7.92** | `A-` | `#7` |
| **Consensus** (`Δ C1-C2`) | **8.35** (+0.9) | **8.25** (+0.9) | **8.45** (+0.7) | **7.70** (+0.6) | **8.75** (+0.7) | **8.30** (+0.76) | **A** | **#5** |

**Vibe tags:** `acid-303 symphonic funk`, `woodwind breakbeat hybrid`, `cinematic-brass`, `high-octane genre clash`, `kinetic`

**Listening description (`0:00` → `0:52.5`):**
- **Intro (`0:00–0:13`)**: Launches straight into a snarling, rubbery squelchy acid bassline locked with crisp breakbeat drums, slashing staccato strings, bold brass blasts, and whirling woodwind/flute-like flourishes (`0:06–0:11`), snapping into a razor-sharp full-band stop and silence breath at `0:12–0:13`.
- **Development (`0:13–0:27`)**: Explodes back via a dazzling rapid upper-register cascade (`0:14–0:15`) into a swaggering electro-symphonic funk groove where bubbly acid bends trade counterpunches with agile drums, plucked arpeggios, and a nostalgic soaring brass/synth phrase (`0:19–0:25`).
- **Bridge & Climax (`0:27–0:46`)**: Pivots dramatically into a tense sub-bass and swelling orchestral string/brass build (`0:27–0:33`), detonating via rapid fills into a roaring full-throttle climax (`0:34–0:45`) colliding heavy distorted acid bends, pounding drums, and triumphant blazing brass and strings.
- **Outro (`0:46–0:52.5`)**: Cuts off sharply onto a huge brass-and-cymbal sting around `0:46–0:47` with clean tail decay through `0:52.5`.

**Standout moments:**
- `#2` highest consensus `originality` (`8.75`)—audacious, joyful collision between squelchy acid-funk swagger and heroic symphonic brass/woodwind energy.
- Razor-sharp phrase punctuation (`0:12–0:13` full-band stop, `0:14` rapid flourish, `0:27–0:33` orchestral suspense pivot) keeps adrenaline relentlessly high.

**Honest critiques & disagreements:**
- Moderate-large split (`|Δ| = 0.76`): `critic-1` (who also auditioned lossless FLAC) was swept away by the virtuosic genre clash (`8.68 A+`), while `critic-2` penalized stiff synthetic brass stabs (`0:14–0:21`), breathless transitions, and flatter perceived dynamics (`7.92 A-`).
- Both critics independently flagged the exact same mix bottleneck (`space_mix = 7.70`): during the `0:34–0:45` full-band climax, distorted acid bass, booming drums, and loud brass collide in the `1.5–3 kHz` midrange.

**Next creative direction:** Carve `1.5–3 kHz` separation between acid bass and climactic brass, double the runway of the `0:13–0:27` funk-woodwind pocket, and let the final brass chord ring two bars longer.

**Technical & generative notes (separated):**
- `crosstalk` `neon-bounce`, `124 BPM`, root `F#2`, `24` bars, maxed `--living-math 1.0`, `--partial-motion 1.0`, `--weirdness 0.82`, `--competition 0.92`, `--density 0.80`, `--conductor 0.90`.
- Voice cast (`--voice-seed 31337`): `vox-lead=formant`, `vox-touch=modal`, `glass-pad=spectral_pad`, `glass-wall=analog_brass`, `glass-thread=hyper_glass`, `spark-pluck=grand_piano`, `spark-orbit=wave_packet`, `floor-bass=bass`, `floor-sub=tuned_drop`.
- Remained cleanly finite and unclipped (`peak = 0.8572`, `0` clips) despite maxed living-math, partial-motion, and competition parameters.
- Digests: master `2bb8d4c81ac6311757db253bfb995f6fae6c14e73ecec0c9020193e5172381fa` · FLAC `1d241157af34b3672e1e022750795e00eaa596ad1d991fbfc60c70470dbdffb4` · MP3 `125904a7371aa485972a177599722547d57b17b77aba51a52f7acd3741ad1d14`.

---

### #6 · `06_afterglow-drift-desk3d` — Afterglow Drift Odd-Meter + Desk 3D (`A` · `8.27`)

**Reproducible CLI commands:**
```sh
./target/release/bangerlab afterglow \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/06_afterglow-drift-desk3d/afterglow_bundle \
  --style drift --seed 7129 --voice-seed 8837 --bars 20 --root D3 \
  --listen-coupling 0.95 --weirdness 0.74 --sustain 0.90 --space 0.68 \
  --desk 0.40 --scatter 0.30 --chamber 0.38 --rate 48000

./target/release/bangerlab desk \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/06_afterglow-drift-desk3d/desk_out \
  --carve 0.94 --space 0.96 --scatter 0.90 --chamber 0.82 --target-peak 0.88 \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/06_afterglow-drift-desk3d/afterglow_bundle
```

**Audio files heard:**
- `critic-1`: `Review_MP3/06_afterglow-drift-desk3d.mp3`, `Listening/06_afterglow-drift-desk3d.flac`
- `critic-2`: `Review_MP3/06_afterglow-drift-desk3d.mp3`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 8.7 | 8.5 | 8.5 | 8.4 | 8.2 | **8.46** | `A` | `#4` |
| `critic-2` | 8.4 | 8.0 | 7.6 | 8.9 | 7.5 | **8.08** | `A-` | `#6` |
| **Consensus** (`Δ C1-C2`) | **8.55** (+0.3) | **8.25** (+0.5) | **8.05** (+0.9) | **8.65** (-0.5) | **7.85** (+0.7) | **8.27** (+0.38) | **A** | **#6** |

**Vibe tags:** `bittersweet sunset brass`, `immersive 3D stereo drift`, `golden-hour`, `velvet-pads`, `dreamy-downtempo`

**Listening description (`0:00` → `0:52.1`):**
- **Intro (`0:00–0:08`)**: Unfolds slowly with creamy, bittersweet golden-sunset low brass, cello-like chords, and distant high chimes hovering across an enveloping 3D near-field stereo panorama as soft percussive brushes ease in.
- **Development (`0:08–0:18`)**: Settles into a relaxed, swaying mid-tempo electro-orchestral drift with deep round kick, laid-back snare, glowing horn stabs, lush strings, and gliding motifs panning smoothly across the 3D stage.
- **Breakdown (`0:18–0:27`)**: Percussion recedes into a weightless, deeply nostalgic orchestral drift of tender French horns, sustained warm strings, and hovering high chimes before a smooth cohesive build at `0:25–0:27`.
- **Climax & Outro (`0:27–0:52.1`)**: Surges into a heartfelt sunset peak pairing heavy warm bass, full layered brass/string swells, and shimmering high melodic filaments (`0:27–0:41`), then dissolves into a long, glowing bittersweet afterglow tail fading smoothly to silence.

**Standout moments:**
- `#4` highest consensus `space_mix` (`8.65`; `8.9` from `critic-2`)—both critics independently felt the standalone 3D `desk` remix as silky front-to-back near-field immersion with zero ear fatigue.
- Warm, sincere twilight counterpart to `#2` (`05_afterglow-prism-scatter`), with seamless phrasing across the `0:18–0:27` weightless drift.

**Honest critiques & disagreements:**
- Close overall agreement (`|Δ| = 0.38`), with an interesting internal trade-off: `critic-2` praised its 3D spatialization higher (`8.9` vs. `8.4`) but scored `groove_pacing` lower (`7.6` vs. `8.5`), noting soft drum transients tucked behind the lush pads at `0:30–0:40`.
- Both felt foreground melodic hooks were more diffuse and familiar-cinematic (`originality = 7.85`) than `05`'s sparkling interplay, with slightly thick low-mid brass/bass stacking at peak.

**Next creative direction:** Thin low-mid brass/bass overlap slightly during the `0:27–0:41` climax, give kick/snare a touch more dry transient bite, and spotlight one stereo-panned solo woodwind or cello countermelody across the 3D panorama.

**Technical & generative notes (separated):**
- `afterglow` `drift`, `108 BPM`, root `D3`, `20` bars, bar-aligned odd-meter shifts triggered by `weirdness=0.74`: `4/4 -> 7/8 (bar 6) -> 5/4 (bar 8) -> 4/4 (bar 12)`.
- Voice cast (`--voice-seed 8837`): `cantor-lead=pipe_organ`, `cantor-pluck=analog_brass`, `scavenger-reply=orbit`, `scavenger-orbit=wave_packet`, `loom-glass=additive`, `loom-pad=hyper_glass`, `anchor-bass=bass`, `sub-boom=sub_boom`.
- Standalone 3D `desk` remix (`carve=0.94, space=0.96, scatter=0.90, chamber=0.82`) across `15` aligned stems: `avg_repulsion_deg = 20.99`, `max_azimuth_travel_deg = 1019.78`, `max_carve_db = 4.968`, `mono_sub_corr = 1.0`, opening stereo correlation `0.8152 -> 0.7859` (widest stereo decorrelation in the 12-track study).
- Digests: master `c03e4620c1a304cec587e16ac73797b1c821227cdc5afce009623736fec77313` · FLAC `c8b0b795b9f50b25dc85ce283a8be712d8cb1857a7c420933e28609ea31d02d2` · MP3 `14333534265db9674916670fd3aa4893123b06d9dd5e5b3b760460108ae825a2`.

---

### #7 · `07_nca-dialogue-tension-orchestrate-recast` — NCA Cellular → Dialogue → Tension → Orchestrate → Recast (`A` · `8.21`)

**Reproducible CLI commands:**
```sh
./target/release/bangerlab compose --composer nca --genre "industrial:0.85,hyperpop:0.75" \
  --seed 7071 --bars 24 --root "F#3" --creativity 0.88 --nca-warmup-steps 18 \
  --nca-pregen-steps 12 --nca-steps-per-bar 5 --nca-readout step --nca-reset-sections \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/07_nca-dialogue-tension-orchestrate-recast/01_nca.score.json

./target/release/bangerlab dialogue --lead lead --partner pluck --density 0.72 \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/07_nca-dialogue-tension-orchestrate-recast/02_dialogue.score.json \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/07_nca-dialogue-tension-orchestrate-recast/01_nca.score.json

./target/release/bangerlab tension --amount 0.90 --delay 960 --voice hyper_glass --gain 0.56 \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/07_nca-dialogue-tension-orchestrate-recast/03_tension.score.json \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/07_nca-dialogue-tension-orchestrate-recast/02_dialogue.score.json

./target/release/bangerlab orchestrate --expression 0.92 --rhythm 0.90 --bells \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/07_nca-dialogue-tension-orchestrate-recast/04_orchestrate.score.json \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/07_nca-dialogue-tension-orchestrate-recast/03_tension.score.json

./target/release/bangerlab render --voice-seed 7717 --rate 48000 --threads 4 --no-stems \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/07_nca-dialogue-tension-orchestrate-recast/bundle \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/07_nca-dialogue-tension-orchestrate-recast/04_orchestrate.score.json
```

**Audio files heard:**
- `critic-1`: `Review_MP3/07_nca-dialogue-tension-orchestrate-recast.mp3`
- `critic-2`: `Review_MP3/07_nca-dialogue-tension-orchestrate-recast.mp3`, `Listening/07_nca-dialogue-tension-orchestrate-recast.flac`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 7.4 | 8.0 | 7.7 | 7.8 | 7.5 | **7.68** | `B+` | `#10` |
| `critic-2` | 8.4 | 9.0 | 9.0 | 8.5 | 8.8 | **8.74** | `A+` | `#2` |
| **Consensus** (`Δ C1-C2`) | **7.90** (-1.0) | **8.50** (-1.0) | **8.35** (-1.3) | **8.15** (-0.7) | **8.15** (-1.3) | **8.21** (-1.06) | **A** | **#7** |

**Vibe tags:** `theatrical-hybrid`, `synth-orchestra-dialogue`, `urgent call-and-response`, `celestial breakdown`, `propulsive chase cue`

**Listening description (`0:00` → `0:50.6`):**
- **Intro (`0:00–0:05`)**: Opens with hushed, solemn dark brass/string swells establishing immediate sci-fi gravity.
- **Escalation & Main Theme (`0:05–0:23`)**: Drops into a crisp, insistent four-on-the-floor electronic pulse driving tense staccato call-and-response arpeggios against dramatic orchestral stabs (`0:05–0:15`), building via a sweeping riser into full heroic synth-orchestral chords and agile bass drive (`0:16–0:23`).
- **Lyrical Breakdown (`0:23–0:32`)**: Clears drums via a downward gliding transition (`0:23`) into an ethereal interlude of shimmering pads, a poignant high singing solo phrase, and sparkling rapid harp/celesta-like cascading arpeggios (`0:27–0:30`).
- **Climax & Outro (`0:32–0:50.6`)**: Launches back via a deep impact boom for a bold, soaring theatrical brass-and-bell climax (`0:32–0:41`), clearing cleanly at `0:41` into a lingering warm harmonic pad tail.

**Standout moments:**
- `#3` highest consensus `melody_harmony` (`8.50`)—both critics praised the complete narrative arc and the sparkling `0:24–0:32` celestial breakdown (which `critic-2` named the most emotionally expressive foreground solo melody in the entire 12-track study).
- Clear stereo separation between central driving percussion/bass, crisp algorithmic dialogue, and wide orchestral harmonies.

**Honest critiques & disagreements:**
- **#3 largest split in the catalog (`|Δ| = 1.06`)**: `critic-2` (who also checked lossless FLAC) ranked it `#2` overall (`8.74 A+`), whereas `critic-1` ranked it `#10` (`7.68 B+`).
- The exact fault line was timbral/transition taste: `critic-1` heard the `0:06–0:15` and `0:33–0:40` sequenced leads as brittle/stock-digital, the drum grid as rigid, and the `0:23` downward pitch-swoop as slightly cartoonish; `critic-2` also noted the dry synthetic-vs-orchestral seam in `0:06–0:14` yet found the theatrical dialogue and solo breakdown thrilling.

**Next creative direction:** Glue the dry sequenced arpeggios into the orchestral hall with shared early-reflection space and warm up the upper-mid digital lead while preserving the luminous `0:23–0:31` solo breakdown and expanding it into a harmonic key shift before the finale.

**Technical & generative notes (separated):**
- `nca` step-level readout (`18` warmup, `12` pregen, `5` steps/bar, `--nca-reset-sections`), `129.4 BPM`, `7` timing changes, root `F#3`, `24` bars.
- `dialogue` exchanged 3-note gliding motifs between `lead` and `pluck`; `tension` added 2 peak approaches; `orchestrate --bells` added `2x21` rising chord-tone bell pulses (`rush-left`/`rush-right`).
- Voice cast (`--voice-seed 7717`): `lead: air_choir -> concert_grand`, `harmony -> air_choir`, `brass -> spectral_pad`, `atmosphere -> analog_brass`, `arp -> cascade`, `pluck -> modal`, `focus -> orbit`, `pulse-bass -> reese`, `sub -> bass`, `tension: hyper_glass -> additive`, `rush-left -> prism_pluck`, `rush-right -> waveguide`. Raw peak `1.126` mastered cleanly to `0.9317` (`0` clips) in `18.12 s`.
- Digests: master `eaa2d4175f546ca6de249b92599339271af9efa9c9ab62e157b178d236ea6524` · FLAC `4f3398fcf29ecc6e17faa97ee6955698dcdfb09bcb535a1395a23b20a2aca276` · MP3 `1e2502113186bbcbd84f47b188afc93d2dd619d37713417a3f3508a71d481a40`.

---

### #8 · `10_colossus-vary-tension-recast` — Colossus → Vary → Tension → Recast (`A-` · `7.93`)

**Reproducible CLI commands:**
```sh
./target/release/bangerlab compose --composer colossus --genre "cinematic:1.0,industrial:0.55" \
  --seed 10472 --bars 20 --root "C2" --creativity 0.78 \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/10_colossus-vary-tension-recast/01_colossus.score.json

./target/release/bangerlab vary --memory --reply-to choir-high --reply-reserve 1440 --long-bass \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/10_colossus-vary-tension-recast/02_vary.score.json \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/10_colossus-vary-tension-recast/01_colossus.score.json

./target/release/bangerlab tension --amount 0.88 --delay 1200 --voice pipe_organ --gain 0.60 \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/10_colossus-vary-tension-recast/03_tension.score.json \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/10_colossus-vary-tension-recast/02_vary.score.json

./target/release/bangerlab render --voice-seed 10937 --rate 48000 --threads 4 --no-stems \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/10_colossus-vary-tension-recast/bundle \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/10_colossus-vary-tension-recast/03_tension.score.json
```

**Audio files heard:**
- `critic-1`: `Review_MP3/10_colossus-vary-tension-recast.mp3`, `Listening/10_colossus-vary-tension-recast.flac`
- `critic-2`: `Review_MP3/10_colossus-vary-tension-recast.mp3`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 8.6 | 7.9 | 8.4 | 8.5 | 7.4 | **8.16** | `A-` | `#8` |
| `critic-2` | 8.2 | 7.3 | 7.5 | 8.6 | 6.9 | **7.70** | `B+` | `#8` |
| **Consensus** (`Δ C1-C2`) | **8.40** (+0.4) | **7.60** (+0.6) | **7.95** (+0.9) | **8.55** (-0.1) | **7.15** (+0.5) | **7.93** (+0.46) | **A-** | **#8** |

**Vibe tags:** `monolithic dark brass`, `titanic cinematic percussion`, `widescreen sci-fi epic`, `heavy-stomp`, `wide-cavern`

**Listening description (`0:00` → `0:48.5`):**
- **Intro & Build (`0:00–0:15`)**: Monumental tectonic low-brass and contrabass monolith chords land slowly across a vast hall (`0:00–0:09`), followed by accelerating war-drum/tom subdivisions, insistent brass pulses, and a steep riser peaking at `0:14–0:15`.
- **First Drop (`0:15–0:21`)**: Unleashes a thunderous mid-tempo stomp pairing booming sub-kick, explosive cavernous snare, and roaring stacked brass-synth slabs.
- **Cavernous Trough (`0:21–0:30`)**: Pulls percussion away into solemn dark strings, ominous low-brass pedal tones, and sparse atmospheric keyboard tension accents suspended in mid-air.
- **Climax & Outro (`0:30–0:48.5`)**: Roars back into the titanic stomping groove with darker stacked brass hits (`0:30–0:39`), releasing cleanly onto a massive resonant final chord ringing out through deep cavernous decay (`0:39–0:48.5`).

**Standout moments:**
- Exact rank match (`#8` for both critics, `|Δ| = 0.46`) with near-identical mix ratings (`space_mix` `8.5` / `8.6`, consensus `8.55`): blockbuster-grade sub-bass authority, explosive cavernous snare punch, and stacked brass walls that never bury the drums—rendered in just `5.01 s`.
- Thrilling accelerating war-drum buildup (`0:09–0:14`) and commanding physical scale.

**Honest critiques & disagreements:**
- Lowest consensus `originality` (`7.15`) in the study: both critics agreed the dark-epic trailer/boss-battle palette is the most conceptually familiar of the 12 combos.
- Built on massive harmonic slabs with little foreground melodic evolution (`melody_harmony = 7.60`), and `critic-2` felt the two 6–8 second heavy drops were truncated relative to the long intro and mid-trough (`groove_pacing` `7.5` vs. `8.4`).

**Next creative direction:** Double the length of the `0:30–0:39` final stomp and cut an unexpected angular solo motif across both the `0:21–0:30` cavernous trough and the final climax.

**Technical & generative notes (separated):**
- `colossus` dark cinematic/industrial, `103.8 BPM`, `12` timing changes, root `C2`, `20` bars, `HallReverb` + `MasterGlue`, highest sub energy share in Batch B (`sub_share = 0.4895`, `centroid = 268.8 Hz`, `strongest_bin = 46.88 Hz`).
- `vary` inserted 3 Orbit replies into `choir-high` rests (recast to `cascade`) and tuned 8 `sub-boom` drops (`tuned_drop`), while `--memory` recorded `recalls = []` and `rumble_bars = null` (no eligible free window/triggers).
- Voice cast (`--voice-seed 10937`): `braaam -> additive`, `choir-high -> formant`, `choir-low -> flue_organ`, `cosmos -> analog_brass`, `cascade-storm -> wave_packet`, `ostinato -> cascade`, `packets -> orbit`, `tectonic -> pulse_bass`, `pulse -> bass`, `orbit-reply -> cascade`, `tension: pipe_organ -> concert_grand`. Raw peak `1.318` mastered to `0.9352` (`0` clips).
- Digests: master `cec595c15e6ec19b094af107be0049f4c8079d401619bed6300ee9f36392aca4` · FLAC `792b11279e7d593348913784f48792f4c528f7d63ca74078b936d7d7714bca16` · MP3 `593ed04f0328b8eba17e1889bd3bd413a815b69f026fa20b37f0e07a2f66c04f`.

---

### #9 · `03_iron-cathedral-wilderness-recall` — Iron Cathedral → Wilderness Recall (`A-` · `7.91`)

**Reproducible CLI commands:**
```sh
./target/release/bangerlab civilization create \
  --dir /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/03_iron-cathedral-wilderness-recall/civ_cathedral \
  --name iron-cathedral-founder --ensemble iron-choir --env cathedral --seed 4409 --rate 48000

./target/release/bangerlab civilization perform \
  --dir /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/03_iron-cathedral-wilderness-recall/civ_cathedral \
  --id origin --seed 4411 --bars 16 --full-band --living-math 0.75 --partial-motion 0.70 \
  --conductor 0.75 --carry continuous --plasticity weights-and-learner

./target/release/bangerlab civilization branch \
  --from /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/03_iron-cathedral-wilderness-recall/civ_cathedral \
  --to /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/03_iron-cathedral-wilderness-recall/civ_wilderness \
  --name iron-wilderness-descendant --env wilderness --seed 8819

./target/release/bangerlab civilization perform \
  --dir /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/03_iron-cathedral-wilderness-recall/civ_wilderness \
  --id wilderness-recall --seed 8821 --bars 18 --full-band --recall true --living-math 0.95 \
  --partial-motion 0.95 --conductor 0.90 --carry continuous --plasticity weights-and-learner --voice-seed 6151

./target/release/bangerlab civilization compare \
  --a /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/03_iron-cathedral-wilderness-recall/civ_cathedral \
  --b /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/03_iron-cathedral-wilderness-recall/civ_wilderness
```

**Audio files heard:**
- `critic-1`: `Review_MP3/03_iron-cathedral-wilderness-recall.mp3`, `Listening/03_iron-cathedral-wilderness-recall.flac`
- `critic-2`: `Review_MP3/03_iron-cathedral-wilderness-recall.mp3`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 8.3 | 8.3 | 8.2 | 8.1 | 8.5 | **8.28** | `A` | `#6` |
| `critic-2` | 7.4 | 7.5 | 7.3 | 7.3 | 8.2 | **7.54** | `B+` | `#9` |
| **Consensus** (`Δ C1-C2`) | **7.85** (+0.9) | **7.90** (+0.8) | **7.75** (+0.9) | **7.70** (+0.8) | **8.35** (+0.3) | **7.91** (+0.74) | **A-** | **#9** |

**Vibe tags:** `gothic industrial chamber`, `lonely piano ruins`, `cathedral-organ`, `pastoral-contrast`, `heavy trip-hop march`

**Listening description (`0:00` → `0:57.4`):**
- **Intro (`0:00–0:11`)**: Opens inside cavernous cathedral resonance with heavy, gritty iron-toned bass thuds, brittle metallic percussion ticks, and eerie wind-like dark shadows.
- **Fragile Interlude (`0:11–0:19`)**: Clears the industrial machinery suddenly for a haunting, wistful solo piano/keyboard modal melody ringing delicately over pulsing sub-iron throbs until a crisp snare fill and stutter launch the groove at `0:19`.
- **Main March & Surge (`0:20–0:46`)**: Locks into a heavy, lumbering dark trip-hop / industrial-chamber march—crunchy snare, busy metallic bass pulses, dark cathedral brass, piano arpeggios, and soaring dissonant high strings climbing into a towering gothic surge (`0:35–0:45`) that hits an abrupt chaotic glitch burst at `0:45–0:46`.
- **Coda (`0:46–0:57.4`)**: Drops all machinery instantaneously into a vast, haunting metallic cathedral chord decaying slowly into silence.

**Standout moments:**
- Evocative gothic-industrial storytelling (`originality = 8.35`): both critics singled out the stark emotional contrast of the fragile `0:11–0:19` solo piano interlude and the haunting cavernous reverb coda (`0:46–0:57`).
- Crisp industrial drum weight and unmistakable thematic identity bridging cathedral grandeur with rough wilderness grit.

**Honest critiques & disagreements:**
- Moderate-large spread (`|Δ| = 0.74`, `C1 8.28 A` vs. `C2 7.54 B+`) driven by how forgivingly each critic received the raw industrial textures: `critic-1` (on FLAC) heard gripping gothic drama despite slight low-mid boxiness, while `critic-2` found the `0:20–0:44` digital stabs raw/brittle, the midrange slightly hollow, and the `0:20–0:35` groove mechanically static.
- Both critics independently noted episodic/fragmented melodic continuity between the poignant `0:11` solo piano motif and the main industrial section, plus the abrupt `0:45–0:46` burst before the serene coda.

**Next creative direction:** Weave a darkened, re-voiced echo of the `0:11` solo piano motif directly into the `0:28–0:44` industrial climax while softening the brittle upper-mid digital stabs and smoothing the `0:45` transition into the cathedral coda.

**Technical & generative notes (separated):**
- `civilization` lineage (`iron-choir`, `cathedral -> wilderness`, `47.59 s` total wall across create/origin/branch/wilderness-recall): effective wilderness chronicle note `weird=0.901 comp=0.745 dens=0.597 root=43`, `15` chamber adoptions, `8` lead handoffs, `5` motif thefts, `motif_jaccard_distance = 0.5263`, `composite_divergence = 0.1973`, `spectral_centroid_diff = 72.64 Hz` vs. Cathedral origin.
- Wilderness voice cast (`--voice-seed 6151`): `vox-lead=concert_grand`, `vox-touch=cross_pm`, `glass-pad=hyper_glass`, `glass-wall=additive`, `glass-thread=pipe_organ`, `spark-pluck=orbit`, `spark-orbit=cascade`, `floor-bass=bass`, `floor-sub=sub_boom` (contrasting Cathedral origin's `air_choir`, `analog_brass`, `flue_organ`, `reese`).
- Digests: master `2b0c719d7891b1129d18663785678a58d370a7466632fc4677746b5c0cc50a4f` · FLAC `637df6611cb072e3e186388ee929aa0f84ab041b911194063ec4bf87fda4e582` · MP3 `36401669d74b0530aeb3f5df73ce23b92dab6b7741d6cafff9ca6dcc9cd0c799`.

---

### #10 · `08_undertow-reprise-ensemble-recast` — Undertow → Reprise → Ensemble → Recast (`B+` · `7.47`)

**Reproducible CLI commands:**
```sh
./target/release/bangerlab compose --composer undertow --genre "ambient:0.9,progressive:0.65" \
  --seed 8089 --bars 20 --root "A2" --creativity 0.80 --coupling 0.92 --sustain 0.88 \
  --undertow-trace /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/08_undertow-reprise-ensemble-recast/undertow-trace.json \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/08_undertow-reprise-ensemble-recast/01_undertow.score.json

./target/release/bangerlab reprise --source lead --start-bar 0 --bars 4 --voice pipe_organ \
  --bridge --gain 0.78 \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/08_undertow-reprise-ensemble-recast/02_reprise.score.json \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/08_undertow-reprise-ensemble-recast/01_undertow.score.json

./target/release/bangerlab ensemble --lead lead --partner reprise --strength 0.90 \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/08_undertow-reprise-ensemble-recast/03_ensemble.score.json \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/08_undertow-reprise-ensemble-recast/02_reprise.score.json

./target/release/bangerlab render --voice-seed 8821 --rate 48000 --threads 4 --no-stems \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/08_undertow-reprise-ensemble-recast/bundle \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/08_undertow-reprise-ensemble-recast/03_ensemble.score.json
```

**Audio files heard:**
- `critic-1`: `Review_MP3/08_undertow-reprise-ensemble-recast.mp3`, `Listening/08_undertow-reprise-ensemble-recast.flac`
- `critic-2`: `Review_MP3/08_undertow-reprise-ensemble-recast.mp3`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 8.4 | 8.1 | 8.0 | 7.9 | 8.1 | **8.10** | `A-` | `#9` |
| `critic-2` | 7.6 | 6.5 | 6.1 | 6.9 | 7.1 | **6.84** | `B-` | `#11` |
| **Consensus** (`Δ C1-C2`) | **8.00** (+0.8) | **7.30** (+1.6) | **7.05** (+1.9) | **7.40** (+1.0) | **7.60** (+1.0) | **7.47** (+1.26) | **B+** | **#10** |

**Vibe tags:** `nocturnal downtempo`, `aquatic brass-chamber`, `subterranean`, `rubbery-bass`, `brooding slow-burn`

**Listening description (`0:00` → `0:54.8`):**
- **Extended Beatless Intro (`0:00–0:23`)**: Unfolds slowly through deep, velvety dark pads, warm wobbling sub-bass plucks, and mournful sighing low-brass swells (`0:03–0:06`, `0:08–0:13`, `0:15–0:21`), pausing in a hushed breath around `0:22–0:24`.
- **Submerged Downtempo Pocket (`0:24–0:41`)**: Enters a sluggish, heavy trip-hop beat (subby kick, muted crisp rim/snare) while quirky, liquid pitch-gliding synth phrases weave lazily across the dark chord bed without surging into a bright climax.
- **Ensemble Coda (`0:41–0:54.8`)**: Drops the drums away cleanly into a mournful dark brass-and-organ ensemble swell dissolving gradually into reverb tail silence (`~0:49–0:54.8`).

**Standout moments:**
- Cohesive, velvety-dark nocturnal warmth (`timbre = 8.00`) with zero digital glare or harshness.
- Expressive liquid pitch-gliding lead gestures during `0:24–0:40` and a grave, unhurried final ensemble dissolve.

**Honest critiques & disagreements:**
- **Largest composite disagreement in the entire study (`|Δ| = 1.26`)**, centered on pacing (`groove_pacing` `8.0` vs. `6.1`) and melodic development (`melody_harmony` `8.1` vs. `6.5`): `critic-1` admired the patience of earning a beat after 24 seconds as a welcome break from rushed drops, whereas `critic-2` felt spending ~23 s of active runtime in a repeating intro left a static, climactically unfinished interlude.
- Both critics independently flagged the exact same spectral weakness: heavy dark low-mid density veils the mix and dulls snare crispness and upper-register air (matching its ultra-dark `200.4 Hz` centroid in objective telemetry).

**Next creative direction:** Trim the slow intro roughly in half (`~10–12 s`), carve low-mid space so crisp upper-register textures and percussion transients breathe, and develop the `0:24` gliding lead into a real second-phrase climax before receding.

**Technical & generative notes (separated):**
- `undertow` held-note composer (`coupling=0.92, sustain=0.88`), `98.4 BPM`, root `A2`, `20` bars (`6.52 s` wall time).
- `reprise --bridge` recalled bars `0..4` of `lead` at peaks and half-speed during breaks; `ensemble --strength 0.90` ducked `52` notes across `body`/`thread`/`felt`/`touch`/`reprise`.
- Voice cast (`--voice-seed 8821`): `lead: air_choir -> flue_organ`, `reprise: pipe_organ -> concert_grand`, `veil -> spectral_pad`, `body -> additive`, `thread -> analog_brass`, `floor -> pulse_bass`, `felt -> prism_pluck`, `touch -> cross_pm`. Lowest spectral centroid in the entire 12-track catalog (`200.4 Hz`, `high_share = 0.0037`).
- Digests: master `95e1eec35f59b8d6d17f98d0dd9d82601e816736bd2403362ff0377a7ae06bf9` · FLAC `e0359696dbd7d1d1752d0a886fff42fd03ac6226496d9f4b00185bcb37038d46` · MP3 `b91fa45706d1debb7f07796062527936e5db37151e2f68b1afe4b5099f8eb27c`.

---

### #11 · `11_genome-frontier-evolved` — Frontier Gen-3 Evolved Microtonal Genotype (`B` · `7.15`)

**Reproducible CLI commands:**
```sh
./target/release/bangerlab genome evolve --mode frontier --generations 3 --population 10 \
  --seed 11903 \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/11_genome-frontier-evolved/evolution

./target/release/bangerlab genome render --seed 11903 --bars 24 \
  --genre "progressive:0.75,ambient:0.65,industrial:0.45" --root "D#3" --creativity 0.88 \
  --rate 48000 --threads 4 --no-stems \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/11_genome-frontier-evolved/bundle \
  /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/11_genome-frontier-evolved/evolution/genotypes/unusual_math-gen03-m04.genotype.json
```

**Audio files heard:**
- `critic-1`: `Review_MP3/11_genome-frontier-evolved.mp3`
- `critic-2`: `Review_MP3/11_genome-frontier-evolved.mp3`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 6.7 | 7.1 | 6.8 | 6.9 | 7.7 | **7.04** | `B` | `#11` |
| `critic-2` | 6.9 | 7.2 | 7.3 | 7.5 | 7.4 | **7.26** | `B` | `#10` |
| **Consensus** (`Δ C1-C2`) | **6.80** (-0.2) | **7.15** (-0.1) | **7.05** (-0.5) | **7.20** (-0.6) | **7.55** (+0.3) | **7.15** (-0.22) | **B** | **#11** |

**Vibe tags:** `icy biomechanical synth`, `austere-scifi`, `uncanny detuned ambient`, `motorik-synth`, `clinical sci-fi tension`

**Listening description (`0:00` → `0:58.1`):**
- **Intro (`0:00–0:06`)**: Opens starkly with austere icy pulsing bass and hollow resonant FM/organ intervals evoking cold sci-fi laboratory unease.
- **Development (`0:06–0:29`)**: Enters a dry, tightly quantized mechanical drum beat driving a buzzing, angular stepped-arpeggio lead through anxious ascending cycles, broken by an abrupt ~1-second dead stop at `0:19–0:20` before slamming back slightly denser with dark synth pads (`0:21–0:29`).
- **Micro-Detuned Breakdown (`0:29–0:36`)**: Strips away drums cleanly for the track's undisputed highlight—an eerie, floating harmonic suspension of shimmering micro-detuned glass-organ / alien choir tones.
- **Climax & Outro (`0:36–0:58.1`)**: Resumes the motorik pulse brighter and heavier (`0:36–0:47`), then clears drums at `0:46–0:47` into a ghostly hollow metallic drone echoing the breakdown as it fades gently to silence.

**Standout moments:**
- **Tightest inter-rater agreement in the entire study (`|Δ| = 0.22`, both `B`)**: both critics independently identified the exact same strength—the haunting micro-detuned icy choir/organ breakdown (`0:29–0:36`) and austere sci-fi mood.
- Clean, legible structural brightness arc and genuinely alien harmonic atmosphere from an autonomously evolved genotype.

**Honest critiques & disagreements:**
- Complete diagnostic consensus across both critics:
  - Core nasal/buzzy synth oscillators and dry drums sound noticeably thinner and more programmed (`timbre = 6.80`) than the hybrid acoustic-electronic top tier.
  - Quantized motorik groove and cycling stepped arpeggio cells feel rigid and circular without an expressive foreground melody (`groove_pacing = 7.05`), and the `0:19–0:20` dead stop feels like an abrupt splice rather than a musical breath.
  - Noticeably drier, narrower stereo staging (`space_mix = 7.20`, matching its high `0.9455` stereo correlation).

**Next creative direction:** Tame the harsh nasal upper-mids on the primary synth lead with warm filter/saturation shaping, widen the stereo room, smooth the `0:20` pause, and center the track's identity around the uncanny micro-detuned harmonic world of the `0:29–0:36` breakdown.

**Technical & generative notes (separated):**
- 3-generation frontier evolution (`30` evaluations, `0` failures, `159.85 s` evolve + `29.26 s` render = `189.12 s` total) produced `unusual_math-gen03-m04` (`unusual_math = 4.057`, `section_contrast = 1.242`, `fiedler_connectivity = 0.477`).
- Evolved mutations: non-uniform 12-PC microtonal tuning `[0, 42, -32, 33, 8, -42, 27, 18, 43, 38, -21, -23]` cents across all pitched tracks + two newly evolved Euclidean 5/8 roles (`evo-2-10: orbit`, `evo-3-11: cascade`).
- `110 BPM`, `15` timing changes, root `D#3`, `24` bars; highest dynamic contrast in the catalog (`19.44 dB`, exported linearly with `loudnorm LRA=24` -> `-18.0 LUFS / -6.8 dBTP`).
- Digests: master `db4ddfd134e4583fb864c020a62296b718a2b6e53ae413030d0e964940a9a881` · FLAC `8c7cd525d9603bee5d6070b82b3d64f6a5637b3ccce57e318d2e0525521215fa` · MP3 `d614937f01fa2da08efc5b6ff95510e9de2c50960fdd195b4e1b7c2571ae0d5f`.

---

### #12 · `12_living-math-orchestra-wild` — Living Mathematics Orchestra Extreme Cross-Coupling (`C` · `5.83`)

**Reproducible CLI command:**
```sh
./target/release/bangerlab orchestra render \
  --out /sdcard/Download/BangerLab/2026-12-30_wild-combos/tracks/12_living-math-orchestra-wild/orchestra \
  --seed 12889 --bars 28 --root "B2" --tempo 136 --rate 48000 \
  --sethares true --wasserstein true --sabra true --kuramoto true \
  --sabra-to-kuramoto 0.96 --kuramoto-to-sethares 0.95 \
  --chamber-to-sethares 0.88 --tension-to-wasserstein 0.96 \
  --anchor-strength 0.38 --reynolds-drive 0.92 --groove-grounding 0.58
```

**Audio files heard:**
- `critic-1`: `Review_MP3/12_living-math-orchestra-wild.mp3`
- `critic-2`: `Review_MP3/12_living-math-orchestra-wild.mp3`, `Listening/12_living-math-orchestra-wild.flac`

| Rater | Timbre | Mel/Har | Grv/Pac | Spc/Mix | Orig | Composite | Grade | Critic Rank |
|---|---:|---:|---:|---:|---:|---:|:---:|---:|
| `critic-1` | 5.5 | 6.4 | 6.7 | 5.3 | 8.3 | **6.44** | `C+` | `#12` |
| `critic-2` | 4.6 | 5.0 | 4.8 | 4.3 | 7.4 | **5.22** | `D` | `#12` |
| **Consensus** (`Δ C1-C2`) | **5.05** (+0.9) | **5.70** (+1.4) | **5.75** (+1.9) | **4.80** (+1.0) | **7.85** (+0.9) | **5.83** (+1.22) | **C** | **#12** |

**Vibe tags:** `outsider mathematical counterpoint`, `raw-algorithmic`, `mutant kazoo-organ hocketing`, `buzzy-oscillators`, `abrasive experimental etude`

**Listening description (`0:00` → `0:50.9`):**
- **Block 1 (`0:00–0:12`)**: Launches abruptly and bone-dry with raw, aggressively nasal reed/kazoo-like synth oscillators cycling a delirious ~3–4 second pitch-gliding microtonal ostinato with continuous buzz and no percussion.
- **Block 2 (`0:12–0:24`)**: Snaps instantaneously upward into a shriller, chirpy chip-organ/square register where interlocking contrapuntal voices bounce through frantic elastic pitch swoops.
- **Block 3 (`0:24–0:37`)**: Drops abruptly into a darker, low-pass-filtered muffled electric-organ/muted-brass buzzing chord loop chugging like a warped baroque merry-go-round—providing welcome upper-mid relief yet remaining rigid and dry.
- **Block 4 & Abrupt Cutoff (`0:37–0:49` / `0:50.9`)**: Explodes back into the highest, most piercing nasal brass/siren-like pitch-gliding swarm at maximum glare before stopping dead on a sudden mechanical blip right at `0:49`.

**Standout moments:**
- Unmistakable, fearlessly raw outsider mathematical voice (`originality = 7.85`—still outscoring `#8` Colossus and `#11` Genome on originality despite finishing `#12` overall).
- Clear four-block registral contrast (especially the darker filtered third plateau at `0:24–0:37`) and audible pitch-morphing contrapuntal energy.

**Honest critiques & disagreements:**
- Unanimous `#12/12` placement despite a `1.22`-point floor gap (`C1 6.44 C+` vs. `C2 5.22 D` on lossless FLAC): `critic-1` gave partial credit for beatless contrapuntal hocketing drive (`groove_pacing` `6.7` vs. `4.8`), while `critic-2` found the continuous buzzing oscillators and rigid 12-second loop switches severely fatiguing.
- Complete agreement on all three core defects:
  1. Harsh, plasticky nasal buzzsaw timbre (`timbre = 5.05`), especially strident in `0:12–0:24` and `0:37–0:49`.
  2. Flat, bone-dry, claustrophobic mix with minimal stereo depth or low-end foundation (`space_mix = 4.80`, matching its near-mono `0.9785` stereo correlation and flat `3.02 dB` dynamic contrast).
  3. Rigid four-block switches terminating on an abrupt, unfinished cutoff blip at `0:49`.

**Next creative direction:** Route these exact Sabra/Kuramoto/Sethares/Wasserstein pitch and timing trajectories through expressive acoustic-hybrid physical-modeling voices, real amplitude envelopes, stereo 3D room space, and cross-faded transitions instead of standalone raw oscillators.

**Technical & generative notes (separated):**
- Standalone `CrossCoupledOrchestra` (`living_math.rs`), `136 BPM`, root `B2`, `28` bars, `4.72 s` wall time, extreme coupling (`sabra->kuramoto=0.96, kuramoto->sethares=0.95, chamber->sethares=0.88, tension->wasserstein=0.96, anchor=0.38, reynolds=0.92, grounding=0.58`).
- Living-math telemetry: `33` Sabra turbulence bursts (peak energy `2.046`; inviscid energy rel err `2.67e-15`, helicity rel err `1.47e-14`; reduced-order 16-shell triad cascade proxy, not 3D Navier–Stokes), Kuramoto order `R` plunged to `0.0589` pre-drop then locked to `0.9997` post-drop (`ΔR = +0.9407`), Sethares tuning shifted up to `57.75 cents` (mean `36.26 c`), Wasserstein `W1` portamento averaged `125.93 Hz`.
- Digests: master `d9e4278733c34aaab2aba8ed3221723b56e61bf1a071909c0f21f2ecca6908d7` · FLAC `0f66ee5861fb2b8f61936516efd7dff9875c54f6f99025c66f47edee4716ca3f` · MP3 `836514204656cac3f05992632bae3e67d36fc01df03ccf39028fb6440aa18cbb`.

---

## Cross-Combo Insights

### What Produced the Strongest Musical Payoffs

1. **Restraint, negative space, and deep roots inside full-band `Crosstalk`**: `#1` `02_velvet-subzero-nocturne` (`8.85 A+`, `density=0.36`, `space=0.94`, `root=C2`, `weirdness=0.28`, `listen-coupling=0.95`) proved that giving BangerLab's multi-voice synthesis huge breathing room yields reference-grade lossless staging (`space_mix = 9.20`, `timbre = 9.10`). Pushing the same band to `competition=0.96` + `density=0.30` (`#4` `04_glass-vacuum-crystal`, `8.38 A`) achieved the catalog's top `originality` (`9.00`) through tactile vacuum-drop silence pockets.
2. **Chaining `scatter --arc` + octave-down Voltage synth onto rhythmically vivid sources**: **Both** `#2` (`05_afterglow-prism-scatter`, `8.73 A+`) and `#3` (`09_kinetic-glides-scatter-voltage`, `8.69 A+`) shared one downstream stage—`bangerlab scatter --speed 2.6 --synth 0.60..0.68 --morph 0.78..0.82 --arc`—applied to completely different upstream generators (`afterglow` prism vs. `generate --composer kinetic` polymetric glides). In both cases, stereo harmonic displacement + sub-octave Voltage body unlocked top-3 mix clarity (`8.85` / `8.80`), infectious groove (`8.70` / `8.95`), and fast turnaround (`8–31 s`).
3. **Seeded acoustic-hybrid `--voice-seed` recasting**: Blind critics consistently heard mixes pairing physical keyboard/organ voices (`pipe_organ`, `flue_organ`, `concert_grand`, `grand_piano`) with modern electronic voices (`spectral_pad`, `analog_brass`, `hyper_glass`, `cascade`, `reese`) as lush symphonic, chamber, or woodwind ensembles rather than stock synths—especially on `#1`, `#2`, `#3`, `#5`, and `#6`.
4. **Standalone 3D `desk` remixing for wide-screen immersion**: Routing `#6` (`06_afterglow-drift-desk3d`, `8.27 A`) through standalone `bangerlab desk` produced the study's widest stereo decorrelation (`0.7859`) with `mono_sub_corr = 1.0` and zero ear fatigue (`space_mix = 8.65`).
5. **Fast multi-stage symbolic chains (`5–18 s`) remain highly competitive**: `#7` (`07_nca -> dialogue -> tension -> orchestrate --bells -> render`, `8.21 A`, `8.50` melody/harmony) and `#8` (`10_colossus -> vary -> tension -> render`, `7.93 A-`, `8.55` space/mix) delivered complete cinematic arcs in a fraction of full-band `Crosstalk` or evolutionary compute budgets.

### Which Extremes Caused Fatigue, Clashes, or Structural Weaknesses

1. **Standalone `orchestra render` raw oscillators under extreme coupling (`#12`, `5.83 C`)**: Confirms and sharpens [LM-01](../experiments/living-math-01.md)'s earlier finding. Mechanistically, the cross-coupling math behaved impeccably (`33` Sabra bursts, `ΔR = +0.9407` Kuramoto reunification, `57.75 c` Sethares shift), yet bone-dry nasal oscillators, `3.02 dB` dynamic contrast, near-mono `0.9785` correlation, and abrupt 12-second block switches caused genuine ear fatigue (`timbre = 5.05`, `space_mix = 4.80`). Meanwhile, running those same living-math engines *inside* full-band `Crosstalk` (`#1`, `#4`, `#5`) scored `8.30–8.85`.
2. **Evolved microtonality without timbral polish or phrasing breath (`#11`, `7.15 B`)**: Autonomous frontier evolution discovered an arresting micro-detuned harmonic texture (`0:29–0:36`), yet raw upper-mid saw/FM leads, rigid motorik grids, and an abrupt `0:20` dead stop capped both critics squarely at `B` (`|Δ| = 0.22`).
3. **Maxed vertical occupancy and `2–5 kHz` resonance peaks (`#4`, `#5`, `#9`)**: Stacking maxed `--living-math 1.0`, `--partial-motion 1.0`, `--density 0.80`, and `--competition 0.92` (`#5` `01_neon-acid-fullband`) crowded the `1.5–3 kHz` climax (`space_mix = 7.70`), while extreme high-register glass glissandos (`#4` `04_glass-vacuum-crystal`) bordered on piercing at `3–5 kHz`.
4. **Compact `43–58 s` runtimes compressing structural payoffs**: Across `#1`, `#2`, `#3`, `#5`, `#8`, and `#10`, critics repeatedly flagged either truncated 7–8 second final drops or overly long intros (`#10` `08_undertow`'s 23-second beatless opening drove the catalog's largest split, `|Δ| = 1.26`).

### Open Human-Listening Follow-Ups

- **Independent human preference remains open** across all 12 tracks (available lossless in `/sdcard/Download/BangerLab/2026-12-30_wild-combos/Listening/`).
- **Highest-value human audition tests**:
  1. **Top-tier taste check**: Compare `#1` (`02_velvet-subzero-nocturne`), `#2` (`05_afterglow-prism-scatter`), and `#3` (`09_kinetic-glides-scatter-voltage`) against the wilder `#4` (`04_glass-vacuum-crystal`) and `#5` (`01_neon-acid-fullband`) to test whether human listeners mirror the critics' balance between polish and audacity.
  2. **Disagreement resolution**: Audition the three `|Δ| > 1.0` tracks (`08_undertow`, `07_nca`, `12_living-math-orchestra-wild`) to see how human ears weigh patient slow-burns, dramatic solo breakdowns over dry sequenced arps, and raw algorithmic counterpoint.
  3. **Next synthesis follow-up**: Extend the top-3 recipes (`02`, `05`, `09`) to `40–48` bars for fuller second-act development, and route `12`'s extreme Sabra/Kuramoto/Sethares trajectories through `Crosstalk`/`Afterglow` acoustic-hybrid voices + `desk` 3D spatialization.
