# GEN-09 — Room audition

The same 16-bar Afterhours arrangement was rendered with two room settings
and two mastering settings. Every pair uses the same notes, automation,
voice seeds, send levels, tempo, and dry stems.

| Room | Mode | Nominal decay | Damping | Low cut | Pre-delay |
|---|---|---:|---:|---:|---:|
| Near | Standard | 1.2 s | 6,500 Hz | 160 Hz | 15 ms |
| Wide | Hall | 4.2 s | 4,800 Hz | 180 Hz | 35 ms |

Compare **Near-Plain** with **Wide-Plain** to hear the room settings with
master glue off. Compare **Near-Glue** with **Wide-Glue** to hear the same
room comparison with master glue on. Compare **Plain** with **Glue** within
a room to hear the master processor with the same raw mix. Each room
preset changes several parameters together.

The listening FLACs are 39.29-second, 48 kHz stereo files at 24 bits. They
use gain-only matching to the quietest unattenuated master at −15.11 dBFS
RMS. All masters passed the technical checks. The source WAVs retain their
original gain. Human listening preferences are pending.
[Parameters and measured checks](room-01.json)

## Replay

Create the shared score with the same composition settings.

```sh
bangerlab compose --composer afterhours-legacy --bars 16 --root 'C#2' --seed 12101 \
  --genre cinematic:0.40,ambient:0.25,hyperpop:0.25,industrial:0.10 \
  --creativity 0.76 --out runs/room-score.json
```

Copy the score for each condition. Set its top-level `room` and
`master_glue` values to the corresponding entries in the evidence file,
then render and verify each copy. The sample commands use Near-Plain.

```sh
bangerlab render runs/near-plain.json --rate 48000 --threads 4 \
  --slab 8192 --out runs/near-plain
python scripts/verify-bundle.py runs/near-plain
bangerlab oracle evaluate runs/near-plain/master.wav
```

The dry stems and MIDI match across all four conditions. Switching master
glue within a room leaves `raw.wav` and the reverb stem byte-identical and
changes the master. The room presets produce distinct reverb returns.
The regression test checks the exact wet-only shift in the standard room
and stock-room equivalence across renderer slab sizes and worker counts.
Three scores without room settings also matched 49 export checksums from
the previous build, covering stock hall, stock standard reverb, and the
Phrase Legacy path. [Reference digests](../benchmarks/oryon-studio-dsp.json)
