# DIA-01 · What happens when the lead answers back?

Use the B score from [ENS-01](ensemble-01.md) as the fixed input.
It already has the Orbit replies and ensemble dynamics. The new exchange
is between the original ribbon and answer tracks. Their existing notes
stay in place. This study does not apply another dynamics pass.

## Replay

Run the ENS-01 recipe first. Use fresh output paths.

```sh
set -e
cargo build --release --locked --offline
b=target/release/bangerlab
d=runs/dialogue-reproduction
mkdir -p "$d"
for take in 'A 0' 'D 0.4' 'E 1'; do
  set -- $take
  $b dialogue runs/ensemble-reproduction/B.json --lead ribbon --partner answer \
    --density "$2" --out "$d/$1.json" > "$d/$1-report.json"
  $b render "$d/$1.json" --no-stems --out "$d/$1"
  python scripts/verify-bundle.py "$d/$1"
done
```

## How the conversation works

A named seed stream makes a separate density and inversion choice for
each bar. An exchange borrows the last three onsets within eight quarter
notes, including earlier responses. A repeated single pitch or simultaneous
onsets cannot start one. The receiving player follows or mirrors the contour
in its own register. The middle onset retains the call's relative spacing,
rounded to one of three positions. The new pitches use the chord voicing
at each onset. Harmony, leap limits and the next entrance can override
the requested direction. Against held caller notes the search permits
thirds, fourths, fifths and sixths, including their compound equivalents.

The player first tries a five-sixteenth window, then half that length.
Within each length it prefers pickups into written entrances, fewer notes
overlapping the caller and earlier starts. Each response fits within a bar.
The last two quarter notes of each section stay free of added gates.
The responder has first choice to initiate the next exchange. For the
next two bars, only that player can initiate. A skipped bar still counts.
Density controls attempts, so changing it can change later source material.

## Evidence

| Take | Density | Ribbon to answer | Answer to ribbon | Pickups | Exchanges overlapping caller |
|---|---:|---:|---:|---:|---:|
| A control | 0 | 0 | 0 | 0 | 0 |
| B early version | 0.4 | 26 | 1 | 4 | 24 |
| C early version | 1 | 58 | 3 | 15 | 53 |
| D revised | 0.4 | 13 | 5 | 5 | 13 |
| E revised | 1 | 24 | 14 | 15 | 22 |

B and C used only the longer window and allowed immediate fallback to
the original caller. They are retained locally as failed turn-taking
experiments. In D, five exchanges used material from an earlier response.
In E, sixteen did. These counts use exact note records in the source and
response arrays. The report counts requested inversions independently
of how closely the realized contour follows the request.

All five stereo exports passed independent bundle checks without stems.
Each has 5,138,528 frames at 48 kHz. A matched the ENS-01 B master byte for
byte. D reproduced the score and report exactly. Its raw WAV, master and
MIDI matched between two workers with 8,192-frame slabs and one with
517-frame slabs.

## Machine listening

I reviewed unblinded 96 kbps stereo MP3 excerpts. At 0–10, 24–34 and
56–66 seconds, the high figures in B and C repeatedly drew attention
away from the opening tune. After revision I compared D and E at 0–12,
24–36, 56–68 and 88–100 seconds, then A, D and E at 43–57 seconds.
I prefer D overall. The little upward run near four seconds sounds like
a return to the lead and the pause before the drop remains clear. E is
busier, but the alternating runs over the long bridge chords are the
clearest demonstration of the exchange. Human preference is open.
