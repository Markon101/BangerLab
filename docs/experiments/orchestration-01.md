# ORC-01 · Orchestrating a delayed resolution

Input is [TEN-01 C](tension-01.md), the default delayed resolution over
Prism Relay with the formant reprise. I chose this arrangement because
the two entrances have different harmonic paths and the existing snare
roll makes a demanding percussion control. I kept the timing, pitches and
velocities of every existing event. No new synthesis kernel or score
format was needed.

## Listening guide

Open `/sdcard/Download/BangerLab/Orchestration-01/Listening/`.
Start with A-G-H.wav. The same passage plays three times with cuts at
8 and 16 seconds. I-J-G.wav holds expression fixed and switches the
percussion. Both use seconds 65–73 of the stereo masters with no extra
normalization. The complete WAVs cover both arrivals around 25 and 69 s.

| Take | Expression | Rhythm | Added part |
|---|---:|---:|---|
| A | 0 | 0 | Original |
| F | 0 | 0.75 | Bells alone with the original backing |
| G | 0.75 | 0.75 | Bells with ensemble shaping |
| H | 1 | 1 | Full-strength bells with ensemble shaping |
| I | 0.75 | 0 | Ensemble shaping alone |
| J | 0.75 | 0.75 | Hats with ensemble shaping, CLI default |

### Machine listening

I compared unblinded 128 kbps stereo MP3 excerpts at 20–29 and 64–73
seconds for all ten renders and heard both comparison reels in full.
The first pass used A, expression alone B, hats alone C, both D and both
at full strength E. I had difficulty distinguishing the accelerating hats
from the existing snare wash. I retained them as a subtle option and added
a pitched alternative. I also changed the automation reset from a one-tick
transition to an eighth of a quarter note leading into the entrance.
B–E remain in the study root as first-pass renders.

In G I can follow the bright run climbing above the snare and then cutting
away before the bass returns. In H the last few notes draw my attention
away from the ribbon. I prefer G. The difference between F and G is subtler
than the change from J to G. The bell and hat parts use different gains
and releases, so this is a comparison of arrangements. It cannot isolate
the effect of pitch alone. Human preference remains open.

## Mechanism

Read each six-note tension arc and recalculate [harmonic distance](../research/HARMONIC_TENSION.md)
at the first five onsets. Let P be their maximum. The last onset supplies
the release time. Zero P skips the gesture. Zero expression and rhythm
together return the input unchanged. The pass is deterministic.

The expression envelope starts at zero, rises through 0.25 P, then the
third and fourth distances floored at 0.4 P and 0.65 P. It reaches P two
quarters before arrival. It holds until 120 ticks before arrival, moves
to the arrival distance, then returns to zero at resolution. The envelope
times expression drives each available control. Tone moves toward one.
Orbit motion contracts then expands at the entrance. Gain eases back up
to 40% before arrival. The sonic meaning of tone depends on the kernel.
Existing automation lanes are left alone. A separate linear ramp shortens
eligible notes by up to 58% times expression times P. Notes longer than
one quarter or extending into the protected stop keep their gates.

Percussion alternates at pans −0.65 and +0.65, starting a sixteenth after
the approach begins. Spacing changes from 480 to 240 to 120 ticks. New
gates end before the protected two-quarter pause. The written velocity
scales with P, rhythm and position in the approach. Bells choose the
nearest upper-voicing chord pitch to an ascending target with an alternating
five-semitone offset. Their 140 ms release leaves some tail. The original
rhythm section and the tension line stay untouched.

## Verification and limits

The 48 kHz stereo renders have 5,138,528 frames each. All ten passed
independent bundle verification without stems. A's master matched TEN-01 C
byte for byte. TEN-01 B, the chord-tone control, produced an identical
score with both controls enabled and bells selected. G's two gestures
each added 21 strikes and shortened 20 gates. Across both gestures these
were 12 ribbon, 24 prism-stabs and four orbit-reply notes. Existing control
points survived. G's raw peak was 0.99326324 and master peak 0.8936831.
No inference about emotional effect follows from those measurements.

G repeated byte for byte for score, report, raw WAV, master WAV and MIDI
when replayed with one worker and 517-frame slabs instead of two workers
and 8,192-frame slabs. This study covers one arrangement. Scores with
occupied control lanes can respond differently. The current command
requires isolated arcs and uses the reserved names in the user guide.

## Replay

Run from the repository root using the archived study input or the
TEN-01 C score. Choose a fresh replay directory.

```sh
set -e
cargo build --release --locked --offline
b=target/release/bangerlab
d=/sdcard/Download/BangerLab/Orchestration-01
mkdir "$d/reproduction"
for take in 'A 0 0' 'F 0 0.75 --bells' 'G 0.75 0.75 --bells' 'H 1 1 --bells' 'I 0.75 0' 'J 0.75 0.75'; do
  set -- $take
  p="$d/reproduction/$1"
  expression=$2
  rhythm=$3
  shift 3
  $b orchestrate "$d/input.json" --expression "$expression" --rhythm "$rhythm" "$@" \
    --out "$p.json" > "$p-report.json"
  $b render "$p.json" --no-stems --out "$p" > "$p.log"
  python scripts/verify-bundle.py "$p" > "$p-check.json"
done
```

The initial offline debug suite and final offline release suite each
passed 45 tests. The final focused debug regression also passed. Logs
are in the study root. To recreate the short listening comparisons after
the commands above, run the following.

```sh
for take in 'A G H' 'I J G'; do
  set -- $take
  r="$d/reproduction"
  ffmpeg -v error -n -ss 65 -t 8 -i "$r/$1/master.wav" \
    -ss 65 -t 8 -i "$r/$2/master.wav" -ss 65 -t 8 -i "$r/$3/master.wav" \
    -filter_complex '[0:a][1:a][2:a]concat=n=3:v=0:a=1' -c:a pcm_s24le "$r/$1-$2-$3.wav"
done
```
