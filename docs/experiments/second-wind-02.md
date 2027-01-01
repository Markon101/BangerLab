# SW-02 · Second Wind II

**Play** `Download/BangerLab/2026-12-31_second-wind-02/Second Wind II.m3u8`
on Android. The six FLACs in `Listening/` run 11:00 together. I would start
with Prism's last 22 seconds, then compare Glass at 0:50 with
`Controls/Glass-gentle.flac`. The latter was my preferred Glass excerpt.

This study follows the [part two plan](second-wind-01.md#part-two-plan)
from commit `6eab063`. It asks whether a small arrangement edit can
improve momentum, whether listeners recognize a repeated phrase after an
instrument change and when a spectral reply earns space in a full mix.

## Musical observations

One machine listener heard the six complete songs as contiguous stereo
128 kbps MP3 excerpts through multimodal audio input. The arrangement
comparisons were sighted. For the shuffled excerpts below, the windows
and conditions were known and the playback order was hidden until I had
made a judgment. I had inspected score and trace data and heard earlier
versions. These are exploratory judgments. Human preference is open.

| Song | What I heard |
|---|---|
| 01 Kinetic | The eight pickups in the 5/4 break enter a little earlier each time. In the 1:09–1:27 comparison the new sliding notes carry the pulse into the return without cutting off the sustained lead. I prefer the edit. |
| 02 Prism | The old ending repeated the same metallic flourish four times. From 1:27 onward the first flourish now gets a soft descending answer, a gap and one long organ-like note. This was the clearest improvement for me. |
| 03 Relay | The two stops and the bright Orbit melody still cut through. In the 1:20–1:36 comparison the lower, syncopated answer leaves the upper line clearer but loses a little of the high sparkle. |
| 04 Velvet | A much more immediate beat on this new seed, then a long suspended string passage. The pause before the kick returns around 1:09 is clearer to me than the recalled line itself. |
| 05 Glass | A climbing figure after the break at 0:53, with quite sharp high cries over the bass. A softer version of the spectral reply made the two climbing phrases easier for me to follow. |
| 06 Iron | The horns emerge from the string wash as the percussion disappears around 0:46. I heard a more exposed entrance than in Iron-recall at 0:44–1:09. I could not reliably connect it to the early phrase. |

### Shuffled comparisons

The order columns give the revealed key. Each row was one trial. The
identity controls repeat the same file. The fixed-score baseline, Glass
controls and old arrangements come from [SW-01](second-wind-01.md).
A5 is the [FB-01](full-band-01.md) Glass Quartet master.

| Window | Order | Judgment before reveal |
|---|---|---|
| Glass, reference 9–15 s, comparison 53–70 s | No return, no return, refrain, original return | Identified 1/2 as identical and 3 as the rising refrain. Preferred 4 for its smoothness. |
| Velvet, reference 19–25 s, comparison 51–74 s | Refrain, no return, original return, original return | Identified 3/4 as identical. Guessed 1 was the refrain with low confidence. Preferred the fuller keys on 2. |
| Iron, reference 45–51 s, candidate source windows of 6 s | Starts at 28, 10, 28 and 1.5 s | Identified 1/3 as identical. Chose 2 tentatively. **Miss**. Only 4 contains the source of the quoted figure. This tests recognition within the later performance, not recognition of the ancestral track. |
| Reply, 14.5–27.5 s | Unity, unity, muted, fixed 4×, adaptive ceiling 4× | Identified all five. The horn on 5 leaves more piano at the start than on 4 but still dominates at the end. Preferred 1/2. |
| FB, 15.5–26.5 s | Adaptive 4×, A5, A5 | Identified 2/3 and the much brassier 1. Preferred A5. |
| Reply follow-up, same window | Adaptive 2×, unity, adaptive 4×, unity | Identified 2/4, the stronger 3 and gentler 1. Preferred 1 for a clearer answer alongside the piano. |
| FB follow-up, same window | A5, A5, adaptive 4×, adaptive 2× | Identified 1/2, 3 and 4. Slight preference for A5 over 4. |
| Glass with both controls, 50–73 s | Fixed 3×, fixed 3×, adaptive 2× | Identified 1/2. Preferred 3 for its less pinched brass and clearer climbing answer after the break. |

The first two reply trials prompted the 2× follow-up and then the combined
Glass take. Keep the existing defaults. A useful next test would hold the
backing and reply fixed and vary just the rhythm of the returning phrase.
The current refrain comparison changes selection, repetition and backing
together. Correctly identifying a changed clip does not establish that the
listener recognized its source.

## Design

- The [score edits](../../scripts/second_wind_edits.py) add eight notes to
  Kinetic's pilot in bars 40, 42 and 44 and replace 16 notes with 15 on
  Relay's answer in bars 52–59. Bar numbers are zero-based. The existing
  instruments, automation, voice seeds, conductor and Scatter settings stay
  fixed. Afterglow's new `--coda-answer` operates inside each later coda
  epoch, before synthesis. On Prism, the first changed note is at tick
  192960. Only the cantor, scavenger pair, glass and bass note lists change.
- `--signature-refrain` ranks four-attack windows already emitted by the
  band. Priority goes to a verified opening from civilization recall, then
  unequal spacing, distinct pitches, a compact register and pitch span
  rewarded up to an octave. Equal ranks keep the earlier winner. Two later
  theft opportunities pass the line to different players, at least 16 beats
  apart. The pad and wall gain targets fall to 0.25 and 0.31. This option
  and SW-01's `--signature-return` are mutually exclusive.
- `--adaptive-reply` uses the band's existing estimate of open space
  and the gap since the last reply. Space comes from the symbolic prior
  at zero coupling and includes the previous beat's measured space when
  listening is enabled. Smoothstep weights span 0.25–0.80 openness and
  zero to four beats. The gain interpolates from min(0.72, ceiling) to the
  requested ceiling, default 3. Each new answer keeps its scale through
  its normal attack and release. Vacuum clears active replies and resets
  spacing. Fixed gain and all previous presets remain available.
- The two main band options also work in `civilization perform`. No score
  schema or checkpoint layout changed. External Rust callers using exhaustive
  `BandFeatures` literals need the two new boolean fields set to false
  for prior behavior, or can use a struct update with `Default::default()`.

## Verification

All 14 stereo FLACs passed independent frame, rate, bit-depth and checksum
checks. ORACLE passed on the source masters and decoded copies. Playback
is 48 kHz, 24-bit, −18.0 LUFS by constant gain at FFmpeg display precision.
Use the FLACs for playback. Unscaled float processing outputs may exceed
full scale. `metadata/summary.json` records gains and exact frame counts.

| Song | Bars | Frames | Gain dB | Peak dBTP |
|---|---:|---:|---:|---:|
| Kinetic | 64 | 5,778,966 | −4.3 | −5.3 |
| Prism | 56 | 5,407,995 | −4.9 | −4.4 |
| Relay | 64 | 5,138,528 | −4.7 | −4.2 |
| Velvet | 40 | 5,190,129 | −1.8 | −2.9 |
| Glass | 48 | 5,504,606 | −2.7 | −4.4 |
| Iron | 32 | 4,676,573 | −4.1 | −4.5 |

All 24 returning notes matched their source MIDI pitches and gates. The
audit allows 18 ms of microtiming rounded up to a tick. The largest observed
absolute displacement from the planned onset was 27 ticks. Prefix counts
are score notes before the first return that matched the respective controls.

| Song | Source beat | Pitches | Gaps in ticks | Returns | Prefix notes |
|---|---:|---|---|---|---:|
| Velvet | 33 | 67 55 63 60 | 480 240 1200 | 83, 109 | 437 |
| Glass | 20 | 74 76 81 88 | 480 480 800 | 96, 116 | 636 |
| Iron | 4 | 56 59 63 61 | 960 960 960 | 65, 89 | 484 |

Iron's source is the performed transformation of the saved motif at beat
4. All four source checkpoint and history files retained their SHA-256
digests. The Glass replay matched score, MIDI, raw and master WAVs and
band decisions byte for byte. In Glass-gentle, both Vacuum beats (94, 95)
had zero reply scale and zero new replies. Other returns and reverb may
remain audible.

On the fixed score, both adaptive versions matched the muted, unity and
fixed-boost scores and MIDI byte for byte. The 14 adaptive replies used
0.77–1.71× at ceiling 2 and 0.85–3.25× at ceiling 4. Both closed-loop
scores diverged from A5. Those trials compare the overall result.

## Reproduction and limits

Use a fresh destination and keep both inputs. The study took about 3.2 GiB
plus temporary decoding and build space. Bash, Python 3.10+, FFmpeg and
FFprobe are needed. Run from the checkout.

```sh
cargo build --release --locked --offline
target/release/bangerlab --help
base=${BANGERLAB_STUDY_DIR:-/sdcard/Download/BangerLab}
export SW01_DIR="$base/2026-12-31_second-wind"
export FB01_DIR="$base/2026-12-30_full-band-study"
d="$base/$(date +%Y%m%d-%H%M%S)-sw02"
bash scripts/second-wind-02.sh "$d"
bash scripts/second-wind-02.sh "$d" audit
```

The Dec 31–Jan 1 study ran in stages on Termux aarch64 Android with Rust
1.100.1. The two saved-score edits used the part-one renderer. The new
Afterglow and band cases used the part-two build. Session interruptions
ended an initial compilation and a later test run. The memory runner also
reported an unbound shell variable after saving its last control while the
script was being edited. The subsequent stages ran separately. The final
audit checked the saved outputs. The combined single-command sequence
has not been rerun from scratch.

The optimized test profile used `CARGO_PROFILE_TEST_OPT_LEVEL=2`,
`CARGO_PROFILE_TEST_DEBUG=0` and `CARGO_BUILD_JOBS=2`. The locked offline
Rust suite passed 184 tests across the completed groups in
`metadata/cargo-test-resumed.log` and `metadata/cargo-test-remaining.log`.
The latter resumed at `full_band`. The separate doc test run found zero
examples. Python discovery passed 13 tests. Interrupted and failed logs
remain in the study.

```sh
CARGO_PROFILE_TEST_OPT_LEVEL=2 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=2 \
  RUST_TEST_THREADS=2 cargo test --locked --offline
python3 -B -m unittest discover -s scripts -p 'test_*.py'
```
