# STO-01 · Borrowed Light

A 128-bar development of the bundled Prism Relay. The story command
combines a hand-written form with seeded dialogue. Changes of seed vary
the exchanges and instrument excitation. The new waltz, thematic returns,
orchestration settings and arrangement order are fixed.

## Listening

Open `/sdcard/Download/BangerLab/Story-01/Listening/`. The first file
is the main piece (D). The second restores the first drop (C). The third
plays seconds 20–41 of D then C, with the cut at 21 seconds.

| Time | Bar from zero | What to listen for |
|---|---:|---|
| 0:00 | 0 | The octave leap and fall introduce the theme. |
| 0:25 | 16 | Mirage withholds the expected drums, bass and chord stabs. |
| 0:32 | 20 | The piano answers underneath the high line. |
| 0:52 | 32 | Night waltz restates the hook in 3/4 at 96 BPM. The choir enters four bars later. |
| 1:22 | 48 | The beat returns in 4/4 and accelerates. |
| 1:37 | 56 | The first full arrival leaves room for the lead. |
| 2:02 | 72 | The theme drops an octave and the pulse slows. |
| 2:46 | 96 | The band returns, then builds into the upper answer at 2:59. |
| 3:24 | 120 | The piano takes the hook back before the original lead closes in A. |

I listened to B and D in full, the first drop of A and C from 19–43 s,
and both halves of the comparison through stereo 112 kbps MP3 input.
I preferred delaying the full band. B left the high voice exposed for
too long. The quiet piano figure added to C and D makes the change
into triple time sound connected to what preceded it. The jump back
into 4/4 at 1:22 is still abrupt. The later return shares substantial
material with the first full arrival. I heard the higher answering voice
as the clearest difference. Human listening preference is open.

## Design and validation

The source sections use Prism Relay's original bar positions. The new
16-bar middle section uses its own chord timeline, concert grand and air
choir. The arrangement applies ensemble dynamics, dialogue, formant
reprise, organ tension and stereo bell orchestration in order. It saves
the bell runs for later arrivals. At seed 8173 the report records 24
exchanges, nine motif recalls, four tension arcs and three 21-hit runs.
The JSON report includes the full chapter clock at 48 kHz.

A and B were the first full and withheld versions. Deleting events changed
subsequent voice seeds. Their mastered audio differed in 120 one-second
blocks extending through second 203. Their raw peaks also reached 1.007
and 1.024. Both revised takes trim all track gains equally by 8 percent.
D fades out five tracks across the last sixteenth of a quarter before
Mirage and restores them over a sixteenth note after bar 24 begins.
This affects 280 onsets. All events and their seed indices survive.
C and D have identical MIDI because that export omits gain automation.
The masters differ in just 14 one-second blocks, seconds 25 through 38.
Use the WAV files for this comparison.

All four stereo exports passed independent bundle verification. C and D
each have 10,963,949 frames at 48 kHz including the tail (228.42 seconds).
Their raw and mastered peaks were 0.92618 and 0.87449. D replayed byte
for byte for score, JSON report, raw WAV, master and MIDI across two
workers with 8,192-frame slabs and one worker with 517-frame slabs.
The focused offline debug regression passed, as did all 46 release tests.

## Replay

Choose a fresh study directory. Run from the repository root.

```sh
set -e
d=/sdcard/Download/BangerLab/Story-Replay
mkdir "$d"
cargo build --release --locked --offline
b=target/release/bangerlab
for x in C D; do
  set --
  if [ "$x" = C ]; then set -- --full-first; fi
  $b story "$@" --seed 8173 --out "$d/$x.json" > "$d/$x-report.json"
  $b render "$d/$x.json" --no-stems --out "$d/$x" > "$d/$x.log"
  python scripts/verify-bundle.py "$d/$x" > "$d/$x-check.json"
done
ffmpeg -v error -n -ss 20 -t 21 -i "$d/D/master.wav" -ss 20 -t 21 -i "$d/C/master.wav" \
  -filter_complex '[0:a][1:a]concat=n=2:v=0:a=1' -c:a pcm_s24le "$d/comparison.wav"
```
