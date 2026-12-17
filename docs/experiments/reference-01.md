# REF-01 · Singularity Moment (Udio reference study)

Read-only listening and signal analysis of a locally stored Udio piece
(`/sdcard/Download/FLAC/Singularity Moment ext v1.1.2.1.1 remix v1 ext v1.1.1.2.flac`,
48 kHz, 16-bit stereo, 261.16 s / 12,535,808 frames, SHA256
`dbed2fce2934e6be14e2905f69533be99112487c2d79007f2681748114b42b8d`).
The filename records multi-pass extension and remix lineage
(`ext ... remix ... ext`). The goal is to separate concrete, auditable
acoustic and structural behaviors that give Udio tracks their emergent
character from vocal/diffusion artifacts, and map the transferable ones
to FERAL-free procedural mechanisms in BangerLab.

The source FLAC is never modified or copied into Git or the study folder.
Study measurements and the listening guide live in
`/sdcard/Download/BangerLab/Reference-01/`.

## Listening observations

I listened through the full 4:21 recording via six consecutive 44-second
stereo 128 kbps MP3 excerpts (`0–44`, `44–88`, `88–132`, `132–176`,
`176–220`, `220–261 s`) decoded directly from the untouched FLAC.
These observations are strictly separate from the measurements below.

| Time | Seconds | What I heard |
|---|---:|---|
| 0:00 | 0–19 | Wide harmonic pad/choir drone with no pulse; subtle upper shimmer rises around 0:16–0:18 as an anticipation cue. |
| 0:19 | 19–43 | Sharp spatial collapse into a dry, tight, centered eighth-note synth-pluck ostinato. Rather than looping identically, filter brightness, high sparkles and a faint breathy pad bloom gradually around the centered pulse. |
| 0:43 | 43–57 | Resonant filter/noise sweep bridges into wordless breathy vocal swells (`0:50–0:56`), blurring where the synthesizer stops and the voice starts. |
| 0:57 | 57–76 | Hook 1 ("When will, when will humans learn..."). The opening pluck drops into accompaniment. Each line-ending word blooms into a wide, pitch-shifted/harmonized reverberant tail that answers the lead like a second instrument. |
| 1:16 | 76–95 | Drums lock in ("Galaxy calls..."); the pluck becomes rhythmic glue while bright chord stabs and harmonies widen the sides. |
| 1:35 | 95–132 | Mode switch into a rhythmic spoken-sung verse ("When will minds catch the spark..."). Tightly gated, filtered stereo echoes of each line's final syllable lock onto the off-beat grid and function as pitched percussion/hi-hat accents. |
| 2:12 | 132–181 | Sustained driving verse ("Nebula mist we pass through..."). Backing arpeggios and filter resonance drift subtly every few bars, preventing mechanical loop fatigue while end-word echo chops continue acting as rhythmic punctuation. |
| 3:02 | 182–187 | Sudden floor-drop: drums and voice cut away, leaving the bare, narrow, centered `0:19` pluck solo for ~5 seconds as a structural anchor. |
| 3:07 | 187–209 | Hook 2 returns with the same contour and wide harmonized tails, but mutated lyrics ("align but they churn") and faster expansion into a fuller groove at `3:16`. |
| 3:29 | 209–225 | Suspended harmonic widening ("When star fields spread...") followed at `3:39–3:44` by a brief hook return that ends in a sharp vocal sibilant/breath transient ("shhh!" around `3:44–3:45`) acting like a reverse-cymbal/snare-hiss splice into the next section. |
| 3:50 | 230–249 | Final high-energy run ("Beyond the veil..."). |
| 4:09 | 249–253 | **Telescoped hook recall**: "When will, when will hu—" splices directly into "Hypergates align / but they churn" in roughly half the usual span before dropping out. |
| 4:13 | 253–261 | Exact structural bookend: the bare centered pluck returns solo and fades out cleanly. |

The most musically interesting moments are not vocal realism itself, but
**sounds changing job mid-piece**: the opening pluck shifts from solo
spotlight (`0:19`) to background accompaniment (`0:57`), to groove glue
(`1:16`), to solo bridge floor-drop (`3:02`), and to coda bookend
(`4:13`); vocal reverb/delay tails act as harmonic counterpoint in the
hooks (`0:57`, `3:07`), as grid-locked percussion during the verses
(`1:35–3:01`), and as a noise-sweep transition at `3:44`.

## Measurements and STO-01 control

`scripts/reference-recurrence.py` decodes audio read-only at 12 kHz
stereo, computes 50 Hz log-spectrum features (40–3000 Hz, mean-centered
per bin inside each window with a low-variance guard), 10 ms spectral-flux
autocorrelation, 5 ms parabolic beat-lag estimates, 1-second M/S stereo
width (`side_minus_mid_db`), spectral flatness, and 4-second checkerboard
novelty peaks.

As an independent in-house control, the same script ran in
`--mode sto01-control` on BangerLab's latest 128-bar composition,
[STO-01 Borrowed Light D](story-01.md) (`master.wav`, SHA256
`d8cb620d7e78dc06095c656a2788447bbf2d85e286f84ddacbeba3bdccdcc09f`).

### 1. Distant anchors vs. local loop drift (key gap vs. STO-01)

| Recording | Probe / cycle | Measured Pearson `r` |
|---|---|---|
| REF-01 | `183 s` (3 s) solo bridge pluck → `254.98 s` coda | `0.7040` (median `-0.0114`) |
| REF-01 | `19.5 s` (4 s) intro pluck → `29.1 s` / `38.7 s` | `0.6181` / `0.4535` |
| REF-01 | `57.5 s` (4 s) Hook 1 → `187.06 s` Hook 2 / `249.46 s` telescoped hook | `0.6141` / `0.3857` |
| REF-01 | `57.5 s` (8 s) Hook 1 → `187.06 s` Hook 2 (`249.46 s` absent from top 5) | `0.5091` |
| REF-01 | Consecutive 2-bar intro pluck cycles (`4.8 s` from `19.5 s`) | `0.4568, 0.4462, 0.4178, 0.3638` |
| REF-01 | Consecutive 4-bar verse cycles (`9.6 s`: V1 `96 s`, V2 `134.4 s`, Outro `228 s`) | `0.248–0.311`, `0.201–0.258`, `0.175–0.190` |
| **STO-01 D** | Drop 1 (`97 s`, 8 s) → Return (`178.98 s`) / internal repeat (`109.64 s`) | **`0.8680`** / **`0.8559`** |
| **STO-01 D** | Consecutive 4-bar cycles (`6.316 s`) in Drop 1 / Return | `0.379, 0.373, 0.173, -0.056` / `0.420,` **`0.8093`**, `0.361, 0.388` |

Two objective findings stand out:
- **Inverted local-vs-global similarity**: In REF-01, consecutive 4-bar
  verse cycles stay at `r = 0.17–0.31` (and even the bare intro pluck
  drifts monotonically from `0.457` down to `0.364`), yet distant recalls
  two to three minutes apart jump back to `r = 0.61–0.70`. In STO-01 D,
  by contrast, symbolic note replay with deterministic voices causes the
  Drop and Return to match at `r = 0.868` over 8 seconds and adjacent
  4-bar return cycles to hit `r = 0.809`.
- **Quantified phrase telescoping**: The `57.5 s` Hook 1 query finds the
  closing hook at `249.46 s` as its #2 match (`r = 0.3857`) over a 4 s
  window, but `249.46 s` drops completely out of the top 5 over an 8 s
  window — consistent with the heard ~3.5 s compressed splice right
  before the `253 s` coda.

### 2. Stereo width contrast (control falsifies a naive gap)

| Metric (`rms > -40 dBFS`, 1 s blocks) | REF-01 | STO-01 D control |
|---|---:|---:|
| Active duration | 260 s | 225 s |
| RMS `p10` / `p90` (dBFS) | `-20.10` / `-12.11` | `-22.75` / `-14.86` |
| `side_minus_mid_db` min / median / max | `-14.33` / `-9.25` / `-2.06` | `-18.18` / `-13.76` / `-3.04` |
| `side_minus_mid_db` `p90 − p10` | `5.77 dB` | `10.68 dB` |

The STO-01 control **falsifies** the naive claim that BangerLab lacks raw
stereo-width dynamic range: Borrowed Light already spans a larger
`p90 − p10` width swing (`10.68 dB` vs. `5.77 dB`). What is distinctive
in REF-01 is *how width is locked to structural role*: the three
narrowest seconds in the entire recording are `185 s` (`-14.33 dB`),
`28 s` (`-14.26 dB`), and `254 s` (`-14.24 dB`) — the exact three solo
appearances of the pluck anchor — while the widest seconds are `194 s`
(`-2.06 dB`, Hook 2 vocal tail), `0–15 s` (`-4.17` to `-4.96 dB`,
opening drone), and `70–71 s` (`-5.20 dB`, Hook 1 tail).

### 3. Pulse lock, micro-tempo drift, and noise/flatness transitions

- **Grid & micro-drift**: Every rhythmic section locks cleanly to 100 BPM
  (`300 ms` eighth, `600 ms` quarter, `900 ms` dotted quarter, `150 ms`
  sixteenth; peak autocorrelation `0.720` at `20–29 s`, `0.848` at
  `182–186 s`, `0.746` at `253–260 s`). Across sections, the 5 ms
  parabolic quarter-note lag drifts by `~0.9%`: from `596.40 ms`
  (`100.603 BPM`) in Hook 1 (`58–74 s`) to `600.48 ms` (`99.920 BPM`) in
  Verse 1 (`96–130 s`) and `601.90 ms` (`99.685 BPM`) in the coda
  (`253–260 s`).
- **Noise/sibilant/sweep bursts**: Peak 1-second spectral flatness occurs
  at `47 s` (`0.0376`, the intro filter-to-formant bridge), `225 s`
  (`0.0379`, the `3:44–3:45` vocal-sibilant percussion splice), and
  `104–147 s` (`0.0435–0.0519`, the gated echo-chopped verses).
- **Checkerboard novelty seams**: Strongest 4-second novelty peaks land
  at `18.8 s` (`68.72`, drone→pluck collapse), `43.4 s` (`41.65`, filter
  sweep), `107.0 s` (`35.20`), `214.0 s` (`34.87`, breakdown shift),
  `134.4 s` (`24.75`, Verse 2 seam), and `208.4 s` (`25.05`).

## Transferable quirks and FERAL-free paths in BangerLab

Each mechanism below stays within BangerLab's portable Rust, deterministic
seeded replay, distinct audio/control port, and explicit causal-delay
rules — with no external model server or FERAL dependency.

1. **Tail-to-instrument & tail-to-percussion metamorphosis** (highest
   leverage):
   - *Quirk*: Reverberant phrase endings become wide harmonic counterpoint
     in the hooks, while tight gated echoes lock to the 150/300 ms grid as
     pitched percussion in the verses.
   - *Current BangerLab limit*: `PingPongDelay` in `crates/bangerlab/src/dsp.rs`
     uses fixed `0.75 * beat_s` / `1.00 * beat_s` taps with static 1-pole
     HPF/LPF feedback; tracks only couple via kick ducking and the shared
     reverb bus (`render.rs`).
   - *Procedural path*: Prototype first in `graph.rs` using explicit
     causal `Delay` + control-rate rhythmic `Lfo`/`Hold` gate + `Multiply`
     + `SoftClip` to verify bounded energy and zero feedback runaway.
     Then add an opt-in tempo-synced **gated/chopped delay tap** (or
     auxiliary tail-chopping bus) and an optional **harmonized echo-reply
     pass** that writes quiet, wide, delayed chord-tone answer notes
     aligned to phrase ends.
2. **Controlled loop drift under crisp distant anchors**:
   - *Quirk*: Local 4-bar cycles stay fresh (`r = 0.17–0.31`) while
     long-range callbacks remain unmistakable (`r = 0.61–0.70`), avoiding
     STO-01's `0.81–0.87` deterministic-replay ceiling.
   - *Procedural path*: Add an independent score pass (like `vary` /
     `ensemble`) that applies slow seeded macro-trajectories across
     repeating backing sections (`Tone`, `Motion`, subtle velocity/gate
     breathing) or drives backing `Tone`/`Motion` from the existing
     16-cell `NCA` rollout (`music/nca.rs`) while pinning anchor recalls
     back to the original reference timbre.
3. **Role reassignment of one motif across width and density**:
   - *Quirk*: One 2-bar pluck cycles through solo narrow intro (`-14.3 dB`
     M/S), subordinate hook accompaniment, groove glue, solo bridge
     floor-drop, and solo coda bookend.
   - *Procedural path*: Extend `music/reprise.rs` / `music/story.rs` with
     explicit **role frames** (solo-center cutout, recessed bed under a
     foreground voice, full-band glue). Adding optional automated width or
     pan lanes (`ControlTarget`) in a future schema step would let one
     track collapse cleanly to center on solo cutouts without duplicating
     tracks.
4. **Telescoped / elided recalls before structural drops**:
   - *Quirk*: The final hook (`4:09`) compresses its phrase into ~3.5 s
     by jumping straight from its opening head into its cadential tail
     right before the `4:13` coda.
   - *Procedural path*: Add a bounded `--elide` / telescoped recall mode
     in `music/reprise.rs` (head fragment + direct splice to the closing
     cadence notes, verified against a full-length control just like
     STO-01 C vs. D).
5. **Timbral boundary morphing (synth sweep ↔ formant ↔ noise transient)**:
   - *Quirk*: Filter sweeps dissolve into breathy vocal formants (`0:43–0:56`)
     and a vocal sibilant doubles as a cymbal/hiss transition (`3:44`).
   - *Procedural path*: Pair BangerLab's existing `Kind::Formant`,
     `Kind::AirChoir`, `Kind::Riser`, and `Kind::Crash` across bar
     boundaries with overlapping `Tone`/`Motion`/`Gain` ramps and
     band-matched noise excitation so section seams emerge from timbre
     transformation rather than hard cuts.
6. **Section-scale micro-tempo breathing (`±0.5%`) & shared latent state**:
   - *Quirk*: Subtle `~0.9%` tempo elasticity across sections keeps long
     grooves organic without feeling out of time.
   - *Procedural path*: Test tiny bar-aligned conductor nudges (`±0.5 BPM`
     at section boundaries using existing `Score::conductor` before
     changing the bar-aligned conductor format) in a matched A/B study.
     Longer term, these behaviors point toward a compact deterministic
     shared-state controller (or tiny predictive world model operating on
     internal BangerLab state) where tracks adaptively trade width,
     density, and tail-percussion roles rather than following hand-written
     scripts.

## Limits and what not to copy

- **Single-track sample (`N = 1`)**: This study documents one Udio piece
  and one BangerLab control (`STO-01 D`). No general claim about Udio
  model internals or human listening preference follows from these
  measurements alone.
- **Avoid accidental seam artifacts**: Multi-pass extension seams can
  introduce abrupt groove resets, lyric drift, and compressed `-12 dBFS`
  dense sections with little headroom. BangerLab implementations should
  make elision, drift, and tail-chopping explicit, bounded, and
  independently reversible against matched controls.

## Replay

Run read-only from the repository root. Leave the original FLAC untouched.

```sh
set -e
d=/sdcard/Download/BangerLab/Reference-01
f="/sdcard/Download/FLAC/Singularity Moment ext v1.1.2.1.1 remix v1 ext v1.1.1.2.flac"
sto="/sdcard/Download/BangerLab/Story-01/D/master.wav"
mkdir -p "$d"
python3 scripts/reference-recurrence.py "$f" > "$d/measurements.json"
python3 scripts/reference-recurrence.py --mode sto01-control "$sto" > "$d/control-sto01.json"
```
