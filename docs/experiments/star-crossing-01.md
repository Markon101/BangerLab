# LM-02 · Star Crossing

**29–30 December 2026 · Android / Termux.** Does the desktop change make a
recognizable difference in a song? And what would give the band a stronger
reply without filling every pause?

The desktop change alters the signal. In two level-matched comparisons I
couldn't reliably pick it out by ear. I preferred a separate experiment in
which a Glass Quartet pianist kept the shape of a borrowed phrase. Keep the
stock renderer for replay. Test the phrase treatment across more seeds
before considering a new option.

## Listening guide

Open `Download/BangerLab/2026-12-29_star-crossing/` in shared storage.
The top-level files numbered 01–03 use the pulled `3a99e70` code unchanged.

| File prefix | What to listen for |
|---|---|
| `00_glass_phrases_AB` | 24.25 s. Glass Quartet at 35–47 s, stock then experimental. The second pass starts at 12.25 s. Follow the round piano against the higher chimes. |
| `01_lm_dusk` | 45.14 s. New low-register take. Follow the change of color at 21.82 s and the return at 32.73 s. |
| `02_lm_polyrhythm-surge` | 62.45 s. The exact recipe for Gemini's earlier track 08. Compare the low passage at 30.48 s with the high hook at 45.71 s. |
| `03_crosstalk_glass-quartet` | 60.34 s including the tail. The band pulls back around 14 s, rebuilds around 29 s and hands off the tune around 36 s. |
| `Controls/01`, `02` | Two pairs per file. One pair repeats a recording, one crosses revisions. Pick the changed pair before opening `metadata/key.json`. |
| `Controls/03` | Earlier Glass Quartet exchange, stock then experimental, from about 22.865 to 34.865 s. |
| `Controls/04`, `05` | Full Dusk and Surge from the pre-pull revision. |
| `Controls/06`, `07`, `08` | Full experimental Dusk, Surge and Glass Quartet. Only 08 changes the band's phrase handling. |

## What I heard

Astra / Codex listened via multimodal audio input. The listening stream was
48 kHz stereo MP3 at 160 kb/s. The files for the listener are lossless FLAC.
Direct FLAC input did not yield usable audio here. Small transients may be
masked by the listening stream. Human preference is open.

- **Dusk**. I heard the entire old and new masters in overlapping segments.
  The opening low, buzzy horn scoops up and falls back. Around 11 s it
  thins into a more pinched, humming vowel. My favorite part is the
  hollow, faraway version of the tune over small low thumps at 22–32 s.
  The sudden bright brass return is effective once. The next repetition
  leaves little room for a second musician to answer.
- **Polyrhythm Surge**. I heard both full masters. I can hum the rising
  turn after one pass. The higher whistle at about 15 s, the rough lower
  answer in the middle and the bright leap around 46 s are easy to follow.
  The last few repetitions in the high register wear on me. I preferred
  Dusk for the contrast between near and distant sounds.
- **Masked returns**. I had heard the new songs before this comparison.
  Each reel has four six-second excerpts starting two seconds before the
  last section, matched individually to −18 dBFS stereo RMS before 20 ms
  edge fades, with 250 ms gaps. I heard the same rattle under Dusk's low
  lead each time. My tentative pick for a difference was the identity
  pair. On Surge I abstained. I could not identify either build or establish
  a preference. The pre-reveal note is in `metadata/listening-before-key.txt`.
  I also heard the experimental Dusk from 29 s and Surge from 42 s to
  the ends. Both kept the abrupt register jump. I heard no convincing
  improvement to the attack. Their preceding audio matched the old takes.
- **Glass Quartet**. I heard both full takes and both A/B reels, unblinded.
  Short rounded piano notes and a much higher, almost whistling answer
  sit over a wide string-like wash. The break gives the low notes room
  to ring. I liked the earlier exchange in both versions. The difference
  that matters to me comes later, around 36–40 s. The original piano taps
  insistently on one pitch. In the experiment it dips, climbs and turns
  back. I prefer that little arc over the steady beat. The high pluck still
  repeats near 43 s. I would keep some of those repeats as an anchor.
- **Context from Gemini's earlier study**. I heard 7–21 s of tracks 11
  and 12 in `2026-12-29_living-orchestra`. The sustained string-like line
  hangs over the Cathedral break. Neon Club cuts to a short gap, then
  snaps back under higher little chimes. The contrast gave me a reason
  to try the band alongside the solo synth. On the complete two-second
  graph clips 13a and 13b I heard similar swelling organ chords and a
  little rising figure. I would not rank their brightness from this pass.

## What changed on desktop

Our earlier [Undertow](undertow-01.md) work favored room for sustained
voices, recognizable hooks and surprises in how one part answers another.
Gemini's [LM-01](living-math-01.md) study proposed bringing living math
into [Crosstalk](crosstalk-01.md). That integration remains open.

The phone pulled two commits after `5507477`. `785db6f` caches transport
mass, fades retired oscillators over 32 samples, refreshes controls when
endpoints change and latches graph controls by beat or bar with checkpoint
state. `3a99e70` reconciles documentation and records desktop checks.
All renders here were made on the phone. No cross-platform sample parity
was tested. Neither the band nor these orchestra songs runs the graph
rate converter. The [graph regression](unified-graph-01.md) tests that separately.

## Signal checks

Both unmodified revisions reproduced their own Dusk and Surge WAV, manifest,
beat trace and ORACLE report byte for byte on a second run. After fitting
one linear gain of 0.56921983 to the old Surge, the maximum absolute
difference from the prior study's decoded track 08 was 1.190e−7, within
one 24-bit step. This links the fresh control to the earlier listening file.

| Piece | Frames per channel | Peak before | Peak pulled | First changed frame | RMS of difference |
|---|---:|---:|---:|---:|---:|
| Dusk | 2,166,545 | 0.936756 | 0.935100 | 0 | 0.306995 |
| Surge | 2,997,714 | 0.943903 | 0.940250 | 0 | 0.324019 |

These are aligned, unscaled stereo float masters. RMS of the sample
difference is sensitive to oscillator phase and does not score sound quality.
The final silent frame matched in both comparisons.

**Why frame zero?** The lead starts with Choir and Glass. The first render
hop sets those endpoints again. The desktop rebuild clears
`samples_until_ctrl`, so the current pan and other controls take effect
on the first block. Later endpoint changes occur at 128-frame hop starts,
already aligned with the 32-frame voice clock. Lead audio feeds the
chamber and the mix influences later control decisions.

In an isolated build I omitted only the forced refresh on this path,
retaining the mass cache and retirement fade. Both experimental masters
matched the old samples exactly up to the return. The table measures the
larger absolute left or right channel step across that one boundary.
Frame numbers are zero-based. The pulled column includes the early change.

| Return | Frame | Seconds | Old | Pulled | Forced refresh omitted |
|---|---:|---:|---:|---:|---:|
| Dusk | 1,570,944 | 32.728000 | 0.02846 | 0.02590 | 0.00954 |
| Surge | 2,194,304 | 45.714667 | 0.05181 | 0.06250 | 0.02673 |

The smaller steps in the isolated comparison do not establish a universal
click reduction. On stock Surge the measured step grew. Differences can
persist after the 32 samples. Starting one second after the return, the
old versus experimental difference RMS was 0.002845 on Dusk and 0.229241
on Surge. Keep the exact revision with a seed when comparing sound.

## A different question for the band

On the stock Glass Quartet, all seven motif transfers used `ChamberBend`.
In `BandEcology::step_motif_theft`, shifting each interval and then
clamping it independently to −5…24 can erase the contour. The receiver
anchors its first pitch separately and plays differences from the first
interval. On beat 64, all six recorded intervals hit 24.

For this experiment I limited the common transposition so the whole
phrase fits when possible. For spans over 29 semitones the original rule
still applies. The voice's register folding remains active. The first
changed score pitch was on beat 44. The first changed master frame was
1,193,516 (24.864917 s). The largest musical difference I noticed was later.

| Vox piano, zero-based beats 64–69 | MIDI notes | Sample peak of entire master |
|---|---|---:|
| Pulled | 66 66 66 66 66 66 | 0.862304 |
| Common shift | 66 63 65 71 70 63 | 0.858169 |

Across the 14 tracks, all 696 note onsets and durations matched track by
track. Both scores had 11 lead handoffs and the same four regime entries at beats
0, 24, 52 and 88. Both have 2,896,303 frames. Other pitches, velocities
and automation also changed through feedback. This is one closed-loop
comparison. It cannot isolate one piano line or establish a winner across
seeds. Different raw peak labels refer to different signals. For the stock
take, the manifest and `raw.wav` agree at 0.842743. The CLI's 0.848485
is the desk mix before mastering.

**Next experiment.** Compare the original and phrase-wide limit across a
second seed and another ensemble. Include an in-range phrase that should
remain unchanged. Then try the morphing voice only for a short response
after a handoff. Hold the score fixed for that timbre comparison, leave
the sustain and break intact and compare against the existing piano at
equal loudness. Keep the band and orchestra independently replayable.

## Replay

From the repository root, use a fresh study folder and separate source
archives. The [experimental patch](star-crossing-01.patch) has two
independent hunks. Only `living_math.rs` affects the orchestra and only
`band.rs` affects the band. The patch is research material. The default
build contains neither experiment.

```sh
set -eu
study=$(mktemp -d /sdcard/Download/BangerLab/star-crossing-replay.XXXXXX)
src=$(mktemp -d "${TMPDIR:?}/star-crossing.XXXXXX")
patch="$PWD/docs/experiments/star-crossing-01.patch"
for v in 5507477 3a99e70 probe; do
  rev=$v
  if [ "$v" = probe ]; then rev=3a99e70; fi
  mkdir "$src/$v"
  git archive "$rev" Cargo.toml Cargo.lock crates presets | tar -x -C "$src/$v"
  if [ "$v" = probe ]; then (cd "$src/$v" && git apply "$patch"); fi
  (cd "$src/$v" && cargo build --release --locked --offline)
  b="$src/$v/target/release/bangerlab"
  "$b" orchestra render --out "$study/dusk-$v" --rate 48000 \
    --seed 7319 --bars 16 --root E2 --tempo 88 --anchor-strength 0.84 \
    --reynolds-drive 0.48 --groove-grounding 0.86
  "$b" orchestra render --out "$study/surge-$v" --rate 48000 \
    --seed 90210 --bars 32 --root 'F#3' --tempo 126 --anchor-strength 0.75 \
    --reynolds-drive 0.80 --groove-grounding 0.78
  if [ "$v" != 5507477 ]; then
    "$b" crosstalk --ensemble glass-quartet --seed 7319 --root E2 --bars 24 \
      --competition 0.82 --listen-coupling 0.92 --weirdness 0.52 --density 0.58 \
      --space 0.82 --no-stems --rate 48000 --out "$study/glass-$v"
    python3 scripts/verify-bundle.py "$study/glass-$v"
  fi
  for d in "$study"/*-"$v"; do
    "$b" oracle evaluate "$d/master.wav" > "$d/oracle.json"
  done
done
```

The original study uses portable release builds on `aarch64-linux-android`,
Rust and Cargo 1.100.1. The new build also ran `bangerlab --help`.
There was no speed comparison. All eight distinct float masters passed
ORACLE, a full finite and sample-peak scan, and frame-count checks.
The two band bundles passed `verify-bundle.py` with 15 MIDI tracks and
no stems. The orchestra emits a trace and master without a MIDI score,
so its checks use the script's float WAV reader plus the expected frame
count rounded from `48000 × (240 × bars / bpm + 1.5)`.

Full listening copies use constant gains of −6.8 dB for Dusk, −8.1 dB for
Surge and −1.2 dB for Glass Quartet. FFmpeg measured −17.0 LUFS integrated
for each, with true peaks at or below −2.2 dBTP. The two Glass reels use
the same −1.2 dB gain, 20 ms fades and a 250 ms gap. All 12 copies decoded
at 48 kHz stereo, 24-bit FLAC with the expected lengths. Maximum allowed
difference from gain-scaled float32 input was one 24-bit step (2⁻²³).
One early packaging attempt encountered an unfinished ORACLE JSON file.
The completed reports and decoded exports were checked again.

The study folder holds `checksums.sha256`, `metadata/` with measurements,
replay helpers and logs, and `work/` with the original JSON and MIDI.
The manifests describe the temporary WAVs used for verification. Replay
regenerates them. The gain-adjusted FLACs are listening copies.

## Validation on the phone

The pulled revision passed 161 Rust tests, including seven living math
tests, six graph tests and four CLI cases. Seven Python tests passed.
The test profile used optimization level 2 and no debug symbols to limit
phone resource use. The isolated patch was checked against a fresh
archive and both modified files matched the sources used to render.
The full test suite applies to the stock build only.

```sh
CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=2 CARGO_PROFILE_TEST_OPT_LEVEL=2 \
  CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline
python3 -B -m unittest discover -s scripts -p 'test_*.py'
(cd /sdcard/Download/BangerLab/2026-12-29_star-crossing && sha256sum -c checksums.sha256)
```
