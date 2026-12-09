# GEN-12 — NCA warmup and step controls

This comparison keeps the GEN-11 carried-state arrangement at 48 bars with
long bass. Each listening copy changes one NCA setting. All share the
backing, tempo, harmony, lead note onsets, gates, and glides.

| Listening copy | Warmup steps | Updates per bar | Readout | Changed lead pitches out of 83 |
|---|---:|---:|---|---:|
| Reference | 0 | 3 | Final state of the bar | 0 |
| Warmup 24 | 24 | 3 | Final state of the bar | 82 |
| Step Readout | 0 | 3 | State at the note's onset | 45 |
| Six Steps | 0 | 6 | Final state of the bar | 73 |

The original GEN-11 carry and section-reset scores replayed byte for byte.
The four 107.29-second listening copies use gain-only RMS matching and
48 kHz stereo 24-bit FLAC. Pitch differences describe the scores. There is
no listening preference recorded for these four versions.
[Trace checks, sweep results, and checksums](nca-steps-01.json)

## How the controls work

- **Warmup.** Each silent update uses the opening section's energy and
  stationary harmony. The cue rotates through the bars before the score.
  The last warmup state becomes the opening state and the target of any
  section resets. The score's first playable bar starts at its usual tick.
- **Pre-generation.** The composer can compute a prefix of the
  score-conditioned song trajectory before decoding notes. The prefix is
  consumed in order, and the same recurrence streams its continuation.
  A 73-update prefix stopped immediately after step 1 of bar 25. The first
  100 states matched streaming exactly, and seven pre-generation counts
  from 0 to 8,192 produced the same warmed score. The song had 144 updates.
  An additional 256-bar score at 32 updates per bar matched with its
  entire 8,192-step trajectory cached. Its 4,096 warmup states stayed
  finite and within the state bounds.
- **Readout.** Bar readout uses the last update of the bar. Step readout
  places updates evenly over the bar and reads the state reached at each
  onset. With one update per bar, the two readouts produced the same score.

A score-only warmup sweep at 0, 1, 3, 9, 24, 72, and 192 steps changed
0, 36, 56, 68, 82, 79, and 78 lead pitches relative to the reference.
This seed gives several distinct lead trajectories at short warmup
lengths. The sweep measures variation, and listening establishes which
version works musically.

## Replay

```sh
bangerlab compose --composer nca --bars 48 --seed 12101 --root 'C#2' \
  --genre cinematic:0.40,ambient:0.25,hyperpop:0.25,industrial:0.10 \
  --creativity 0.76 --long-bass --nca-warmup-steps 24 \
  --nca-pregen-steps 73 --out runs/nca-warmup-score.json
bangerlab nca-trace runs/nca-warmup-score.json --nca-warmup-steps 24 \
  --nca-pregen-steps 73 --steps 100 --out runs/nca-warmup-trace.json
bangerlab render runs/nca-warmup-score.json --rate 48000 --threads 4 \
  --slab 8192 --no-stems --out runs/nca-warmup-audio
python scripts/verify-bundle.py runs/nca-warmup-audio
```

The trace JSON reports the settings and seed, initial state, warmup
states, actual cached-prefix length, and the selected song updates. Each
song update has a one-based bar and step, a pre-generation marker, a
section-reset marker, and a 16-by-4 state matrix. Match the compose
settings when tracing a saved score. The trace uses the score's form and
harmony. The score itself continues to use the ordinary note format.
