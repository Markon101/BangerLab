# GEN-11 — Recurrent NCA melody

The composer applies a small neural cellular automaton to the Afterhours
lead. Each of the 16 cells represents a position in the bar and carries
four state values. The cells take three synchronous steps per bar. Every
cell applies the same fixed affine weights, tanh activation, and residual
update to its own state and neighboring states. The score supplies chord
movement, section energy, and a rotating seeded cue. Separate seed streams
initialize the state and cue. [Neural cellular automata](https://distill.pub/2020/growing-ca/)

The readout sets pitches and accents. It retains the backing, note onsets,
durations, and glides of the Afterhours source arrangement. Strong
landings favor the active chord. Between them, pitch selection allows
notes outside the chord and the tonic's natural minor scale. The weights
are hand-set, and the experiment makes no learned-composition claim.

## Listening comparison

- **01 Afterhours** is the listener's tentatively preferred GEN-10 version
  with both phrase recall and long bass.
- **02 NCA Carry** generates a different lead, with automaton state carried
  between sections. The audition uses the same long-bass arrangement.
- **03 NCA Reset** uses the same rule, initialization, bar inputs, and
  articulation as NCA Carry. It resets the cell state to the common seed
  at each section boundary.

The three 107.29-second masters passed ORACLE and the independent bundle
checks. The listening copies are 48 kHz stereo 24-bit FLAC, matched by RMS.
Compare the NCA versions around 0:54 for the break and 1:11 for the return.
The listener favored keeping the NCA composer. They did not report a
preference between the carried and reset versions.

The two NCA scores preserve the backing and differ on 77 of 83 lead
pitches. Their original masters match for the first 644,476 frames, through
the start of the first changed lead event at 0:13.4. Carry uses 23 distinct
lead pitches and Reset uses 22. They include 15 and 12 notes, respectively,
outside both the active chord and the tonic's natural minor scale.

The first scout used stronger positive recurrence. One pitch made up
48 of its 83 lead notes with state carried. The final rule uses weaker
same-channel feedback, changes the sign of the loop between channels, and
adds the rotating cue. The scout scores are retained locally.
The final carried-state rule also produced valid scores in an eight-case
sweep spanning 1 to 256 bars and several genre presets.
[Measurements and audio checksums](nca-01.json)

## Replay

```sh
bangerlab generate --composer nca --bars 48 --seed 12101 --root 'C#2' \
  --genre cinematic:0.40,ambient:0.25,hyperpop:0.25,industrial:0.10 \
  --creativity 0.76 --long-bass --rate 48000 --threads 4 --slab 8192 \
  --no-stems --out runs/nca-carry-replay
bangerlab generate --composer nca --nca-reset-sections --bars 48 --seed 12101 \
  --root 'C#2' --genre cinematic:0.40,ambient:0.25,hyperpop:0.25,industrial:0.10 \
  --creativity 0.76 --long-bass --rate 48000 --threads 4 --slab 8192 \
  --no-stems --out runs/nca-reset-replay
python scripts/verify-bundle.py runs/nca-carry-replay
python scripts/verify-bundle.py runs/nca-reset-replay
```

For the studio reference, compose the same arguments with
`--composer afterhours`. It selects the combined GEN-10 arrangement.
`--composer afterhours-legacy` selects the corresponding GEN-10 original
control. Both matches were checked byte for byte at the score level.
An eight-bar `afterhours-legacy` render also matched the 20 previously
recorded export checksums, including the raw mix, master, MIDI, and stems.
[Historical digests](../benchmarks/oryon-studio-dsp.json)
