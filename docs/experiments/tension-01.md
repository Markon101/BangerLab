# TEN-01 · Can a delayed note change the return?

2026-12-14. [Research, derivation and sources](../research/HARMONIC_TENSION.md)
and [command guide](../../USER_GUIDE.md). The listener liked the preceding
direction and samples. No individual REP-01 winner was specified. I chose
[REP-01 C](reprise-01.md) because it states the motif at half speed in the
bridge before the full return. This is a single-score study. The effects
on other genres and listener preference remain open.

## Listening files

Android root `/sdcard/Download/BangerLab/Tension-01/`. All seven masters in
`Listening/` are full-length 48 kHz stereo float WAVs. The two passages
begin at 22.11 and 66.32 seconds. The peak and return land at 25.26 and
69.47 seconds. For a quick comparison, play `Comparisons/B-C-G.wav` for
pitch depth and `Comparisons/E-C-F.wav` for timing. Each plays the same
eight seconds starting at 64.8 s in filename order, with cuts at 8 and
16 s. The three difference files expose the new line by subtracting
the control raw mix, before mastering. They are listening aids, not
additional candidate compositions.

| Take | Amount | Delay ticks | Delay seconds | Raw peak | Master peak |
|---|---:|---:|---:|---:|---:|
| A original | — | — | — | 0.947 | 0.881 |
| B chord tones | 0 | 720 | 0.296 | 0.980 | 0.890 |
| C default | 0.75 | 720 | 0.296 | 0.993 | 0.894 |
| D strongest, long | 1 | 1440 | 0.592 | 1.074 | 0.909 |
| E early | 0.75 | 240 | 0.099 | 0.984 | 0.891 |
| F long | 0.75 | 1440 | 0.592 | 1.009 | 0.897 |
| G strongest | 1 | 720 | 0.296 | 0.961 | 0.885 |

Raw D and F exceed full scale in floating point. Use the masters for
playback. No perceptual loudness normalization was applied. Comparing A
against C confounds instrumentation and tension. B/C/G hold scheduling,
gain, velocity and instrument constant. E/C/F share the same pitches here,
with different timing and gate lengths. D changes two variables relative
to C. Compare it to F for pitch or G for delay.

## Machine listening and revision history

I reviewed both arrivals in every trial through unblinded 128 kbps stereo
MP3 excerpts, starting at 21 and 65 seconds. The first pass in `Study/`
used only the four upper chord notes. That mislabeled the returning A root
as a departure in C when the Amaj9 upper voicing omitted it. Listening
alone did not reveal the bug. Comparing the reported pitches to the chord
record did. The corrected version in `Final/` includes the root and counts
each class once. The earlier reports are historical and should not be
checked with the corrected distance rule.

I also heard both 24-second reels and the three isolated lines. In C I
hear a small downward release just as the familiar high figure returns.
B sounds steadier. G's chromatic climb into the first stop draws more
attention to the organ. I prefer C overall. I found E/C/F harder to tell
apart under the bass and lead than their nominal delay difference suggests.
The comparison cannot establish a reliable timing preference or an
emotional response. Listen separately for the lift into the pause, how
long the arrival hangs and whether the theme remains easy to follow.

An initial FFmpeg negative-weight mix left the backing audible. I retained
those rejected files in Study and made the final differences by explicitly
inverting the control with `volume=-1` before unnormalized addition. The
first build also caught a moved section value. The corrected loop borrows
the section. Build logs are retained.

## Exact checks

The input has 152 BPM nominal tempo and 394737 microseconds per quarter.
A new flue organ track at gain 0.48 plays four approaches at −8, −6, −4
and −3 quarters relative to each boundary. The final two quarters have
no new gates. A fifth note starts on the boundary and the sixth at the
configured delay. Durations are seven eighths of each available slot,
rounded down to whole ticks. Velocity is 61, 68, 78, 86, 89, 76.
Eligibility requires at least eight preceding and four following quarters
within adjacent sections, written harmony and a feasible nonoverlapping
path. Instrument release tails may persist beyond written gates.

At zero-based bars 16 and 44, the default MIDI sequences were
`68 68 69 69 70 69` and `74 73 71 72 74 73`. Their computed distances were
`0 0 .682 .682 .843 0` and `0 0 .363 .843 .775 0`.
The second trajectory peaks before arrival. The objective trades pitch
motion against distance error, so a rising target does not guarantee
a monotone realization. B scored zero throughout. D and G reached .893
and .887 at the two arrivals. These values describe the extra voice
relative to the score, never the listener's feelings.

The independent verifier enumerated 4,875 and 6,312 allowed sequences
for B and 86,393 and 89,381 per other take. Each selected path matched
the computed minimum within 1e-9. The distance check uses 1e-12 and the
reported cost check uses 1e-6. All six updated bundles passed the
independent export checker. Removing the appended track recovered the
input score, and the flattened reports exactly matched the added notes.
C's score, report, raw WAV, master WAV and MIDI were byte-identical on
replay with one worker and 517-frame slabs versus two and 8,192.

## Reproduction

Use the saved input below or the output of the REP-01 C recipe. Run from
the repository root with a fresh output directory. A is the REP-01 C
master. Use the same procedure on a different source to test generality.

```sh
set -e
cargo build --release --locked --offline
b=target/release/bangerlab
base=/sdcard/Download/BangerLab/Tension-01
s="$base/Replay"
mkdir "$s"
cp "$base/Final/input.json" "$s/input.json"
for take in 'B 0 720' 'C 0.75 720' 'D 1 1440' 'E 0.75 240' 'F 0.75 1440' 'G 1 720'; do
  set -- $take
  $b tension "$s/input.json" --amount "$2" --delay "$3" --out "$s/$1.json" > "$s/$1-report.json"
  $b render "$s/$1.json" --out "$s/$1" --no-stems > "$s/$1.log"
  python scripts/verify-bundle.py "$s/$1" > "$s/$1-check.json"
  python scripts/verify-tension.py "$s/input.json" "$s/$1-report.json" "$2" "$3" > "$s/$1-paths.json"
done
$b render "$s/C.json" --threads 1 --slab 517 --no-stems --out "$s/replay"
for f in master.wav raw.wav score.mid; do cmp "$s/C/$f" "$s/replay/$f"; done
```

### Verification record and listening aid recipe

The full offline suite passed 43 tests on the first implementation.
After adding the declared root, the release build and both tension tests
passed, including the new root, duplicate pitch class and transposition
regression. The full unrelated suite was not repeated after that change.
The final Python check reproduced all six enumeration reports. Replacing
the arrival pitch of C's first arc in memory with its resolution pitch
caused the independent check to reject the altered report.

For the comparison reels use the replay directory above. The extra
control raw file is available in Final alongside the six bundles.

```sh
for take in 'B C G' 'E C F'; do
  set -- $take
  ffmpeg -v error -n -ss 64.8 -t 8 -i "$s/$1/master.wav" \
    -ss 64.8 -t 8 -i "$s/$2/master.wav" -ss 64.8 -t 8 -i "$s/$3/master.wav" \
    -filter_complex '[0:a][1:a][2:a]concat=n=3:v=0:a=1' -c:a pcm_s24le "$s/$1-$2-$3.wav"
done
for x in B C G; do
  ffmpeg -v error -n -ss 64.8 -t 8 -i "$s/$x/raw.wav" \
    -ss 64.8 -t 8 -i "$base/Final/control-raw.wav" \
    -filter_complex '[1:a]volume=-1[inv];[0:a][inv]amix=inputs=2:normalize=0' \
    -c:a pcm_s24le "$s/$x-difference.wav"
done
```
