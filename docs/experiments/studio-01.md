# GEN-08 and EVO-01

The studio listening suite contains eight arrangements of 112–128 bars.
It includes Monolith, Afterhours, Colossus, and two evolved genotypes. The
arrangements vary in composer, seed, genre, root, and creativity, so this
batch cannot isolate the effect of any single production choice.

The masters passed ORACLE's finite, clipping, DC and non-silence checks.
The local bundles contain float stereo WAVs, score JSON, and MIDI. The
listening copies are stereo 24-bit FLAC at 48 kHz, with accompanying scores
and MIDI under `<EXPORT_DIR>/Genesis/`. The two evolved entries also have
genotype JSON. No human preference has been recorded for this suite.
[Audition parameters, score digests and metrics](studio-01.json)

## Replay

Use each entry's `source`, `seed`, `bars`, `root`, `genre` and `creativity`
from the evidence file. This command replays Afterhours Neon Confession.

```sh
bangerlab generate --composer afterhours-legacy --bars 128 --root 'C#2' --seed 12101 \
  --genre cinematic:0.40,ambient:0.25,hyperpop:0.25,industrial:0.10 \
  --creativity 0.76 --rate 48000 --threads 4 --memory-mib 256 \
  --no-stems --out runs/studio-replay
python scripts/verify-bundle.py runs/studio-replay
bangerlab oracle evaluate runs/studio-replay/master.wav
```

For the historic `afterhours` entries in the evidence file, select
`afterhours-legacy` with a current build. Run the corresponding evolution
search to reproduce the two audition
genotypes. Use `genome render <genotype-path>` in place of
`generate` with that audition's arguments.

```sh
bangerlab genome evolve --mode adaptive --seed 202612 --generations 4 \
  --population 12 --out runs/studio-adaptive-replay
bangerlab genome evolve --mode exploratory --seed 202699 --generations 3 \
  --population 10 --out runs/studio-exploratory-replay
```

EVO-01 evaluated each genotype using a 16-bar, 16 kHz proxy. The objective
archives measure different properties and should be read independently.
[Objective definitions and archive winners](../research/EMERGENT_COMPOSITION.md)
