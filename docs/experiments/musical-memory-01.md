# GEN-10 — Musical memory and long bass

Four 107.29-second renders of one 48-bar Afterhours score isolate the
musical-memory and long-bass edits. A 101.91-second pair made with Nocturne
tests the memory edit on a sparse melody in mixed meter. The listening
copies are 48 kHz stereo 24-bit FLAC, gain-matched by RMS within each set.
All six masters passed the independent bundle verifier and ORACLE's
technical checks.
[Measurements and checksums](musical-memory-01.json)

## Listening feedback

The listener heard all four Afterhours versions. They liked the long bass,
found the memory edit promising, and tentatively preferred the combined
version. They also heard occasional off-key-sounding background notes and
wanted to keep the variety those departures can provide. Their comments
did not identify a specific track or timestamp. The Nocturne pair has no
recorded preference.

## What to listen for

| Arrangement | Source phrase starts | Recall starts | Change |
|---|---:|---:|---|
| Afterhours | 0:39.7 | 0:53.8 | Three notes of the earlier lead figure, moved to the current key area and softened through the break |
| Afterhours | 0:31.5 | 1:11.4 | A two-note figure from the build returns with the lead |
| Nocturne | 0:09.5 | 0:51.6 | A sparse two-note figure is recast into the break's meter |
| Nocturne | 0:34.5 | 1:07.0 | A three-note figure from the peak shapes the return |

Times indicate the start of each figure's search window. A note may enter
after that time. In the Afterhours long-bass renders the held rumble
enters at the break and is gated from 0:53.8 to 1:02.6. The four existing
SubBoom onsets also become tuned drops. Compare Control with
Memory first, then Long-Bass with Memory-and-Long-Bass to hear recall
against each low-end arrangement.

## Mechanisms and checks

Musical memory records actual phrases from the theme, build, and peak.
Each stored phrase uses the shortest eligible window of one through four
bars starting at its bar. The return considers only prior phrases with
enough elapsed bars, favors a final pitch in the destination window's
opening chord and theme material, and uses a named seed for ties.
It transposes the existing intervals into the
destination root and register and rescales durations and onsets to fit the
selected window. At most one recall is placed per break or return section.
A selected prefix can replace an equal number of notes while keeping the
remaining notes. The pass avoids cutting gates crossing the selected outer
boundaries. A one-bar-only scout found one recall in Afterhours and none
in Nocturne, so the final version allows multi-bar windows.

The long-bass edit keeps the source SubBoom onset positions and ducking
triggers, retunes the drops to local chord roots, and sets their lengths
using bar boundaries and the next impact. The rumble uses one held note
with a centered fundamental and a slowly moving emphasis over the upper
harmonics. The isolated C♯1 check measured a drop from approximately
56.54 Hz early to 34.65 Hz after the pitch settled. The held rumble stayed
at approximately 34.65 Hz while its projected upper-harmonic share
increased from 0.66% to 1.78% between the selected windows.

The memory report was identical with and without the long-bass edit.
Tests checked pitch intervals against earlier notes, repeatable score
output, and block invariance of both new voices. A separate 8-bar
Afterhours score rendered without either variation matched all 20
previously recorded export checksums. That check includes the raw mix,
master, score, MIDI and stems.
[Reference digests](../benchmarks/oryon-studio-dsp.json)

## Replay

```sh
bangerlab compose --composer afterhours-legacy --bars 48 --seed 12101 --root 'C#2' \
  --genre cinematic:0.40,ambient:0.25,hyperpop:0.25,industrial:0.10 \
  --creativity 0.76 --out runs/mem-control.json
bangerlab vary runs/mem-control.json --memory --out runs/mem-memory.json
bangerlab vary runs/mem-control.json --long-bass --out runs/mem-bass.json
bangerlab vary runs/mem-control.json --memory --long-bass --out runs/mem-both.json
for variant in control memory bass both; do
  bangerlab render "runs/mem-$variant.json" --threads 4 --rate 48000 --slab 8192 \
    --no-stems --out "runs/mem-$variant"
  python scripts/verify-bundle.py "runs/mem-$variant"
done
```

For the sparse transfer check, compose 32 bars with `--composer nocturne
--seed 26209 --root D3 --genre ambient:0.65,cinematic:0.35` and default
creativity. Use the original score and one derived with `vary --memory`.
The original Afterhours control used the frozen `5c27c7c` executable.
Current `--composer afterhours` applies both edits directly.
