# REP-01 · Remembering an opening across instruments

The listener described the [DIA-01](dialogue-01.md) sample references as a
very nice improvement without naming a preferred take. I chose D as the
control for this study because its sparser exchanges leave space around
the opening. All new notes go on a separate track named `reprise`.

## Listening guide

The opening ribbon plays A4, A5, E4. Listen for the octave leap and the
drop of 17 semitones. Those two intervals survive every transposition.

| First onset | Section | Speed relative to the opening | Notes |
|---|---|---|---|
| 0.10 s | Intro | Original | A4, A5, E4 |
| 25.31 s | Peak | Double | A4, A5, E4 |
| 44.41 s | Break with `--bridge` | Half | B4, B5, F♯4 |
| 69.57 s | Return | Original | C♯5, C♯6, G♯4 |
| 82.20 s | Return midpoint | Original | C♯5, C♯6, G♯4 |

A is the unchanged DIA-01 D. B adds the formant voice at the peak and
return. C adds the bridge to B. D and E use the same bridge arrangement
with flue organ and concert grand respectively. B and C share a gain of
0.68. D uses 0.68 and E uses 0.90. These are arrangement comparisons at
the indicated settings, without perceptual loudness matching.

## Machine listening

I compared unblinded 128 kbps stereo MP3 excerpts of the opening and
the affected passages around 24, 43, 69 and 81 seconds. At gain 0.45,
I found the modal and concert grand attacks hard to distinguish under
the bass. The flue organ was clearer. At 0.90 the organ dominated the
high figure, and its raw float mix peaked at 1.0616 before mastering.
I kept that trial local. The 0.90 formant trial made the descending
note particularly clear but competed with the ribbon.

I prefer C. In the bridge its long final note sustains under the quick
responses, making it easier to connect the opening to the return. D has
a softer, rounder sound there. E has a distinct piano attack but the
shorter decay makes the phrase less obvious when the drums return.
The first peak remains subtle. Human preference on these mixes is open.

## Placement rules

Select notes by onset within the source bars. Before another peak or
return, a peak previews up to three notes. A break before the last peak
or return can play a stretched version. Both use three quarters of
the source velocities. Other eligible peaks and returns use the full
motif, with an additional attempt halfway through sections of at least
eight bars. The last two quarter notes stay clear of added gates.
Timing scales in ticks. Glides retain their original milliseconds.

Each placement searches integer shifts from −24 to +24 semitones keeping
all MIDI targets within 40–96. It minimizes off-chord onsets, then distance
from the nearest root displacement, then absolute shift. This keeps the
contour exact even when no shift fits every chord. There are no random draws.

## Replay

Run the [DIA-01 recipe](dialogue-01.md) first. Use a fresh directory.

```sh
set -e
cargo build --release --locked --offline
b=target/release/bangerlab
d=runs/reprise-reproduction
mkdir -p "$d"
source_score=runs/dialogue-reproduction/D.json
for take in 'B formant 0.68' 'C formant 0.68 --bridge' 'D flue_organ 0.68 --bridge' 'E concert_grand 0.90 --bridge'; do
  set -- $take
  name=$1
  voice=$2
  gain=$3
  shift 3
  $b reprise "$source_score" --source ribbon --voice "$voice" --gain "$gain" "$@" \
    --out "$d/$name.json" > "$d/$name-report.json"
  $b render "$d/$name.json" --no-stems --out "$d/$name"
  python scripts/verify-bundle.py "$d/$name"
done
```

All four new listening bundles passed independent verification at 48 kHz
stereo, 5,138,528 frames each. Removing the new track recovered the input
score for each variant. The opening 25 seconds matched the control in raw
and mastered WAVs. C reproduced its score, report, raw WAV, master WAV and
MIDI byte for byte across two workers with 8,192-frame slabs and one worker
with 517-frame slabs.
