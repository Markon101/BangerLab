# GEN-15 — Wind-driven flue organ

The listener liked the additive pipe organ in Grand Keys and asked for a
separate model with more physical behavior. The new `flue_organ` voice
models a wind-chest rise and fall, transport delay from the flue to the
pipe edge, a saturating jet, and the response of resonant air-column
modes. The differentiated jet flow feeds energy back into the bore.
Broadband chiff is strongest while pressure rises. The 16′ stopped rank
uses odd modes. Open 8′ and 4′ ranks supply the written pitch and octave.
Tone controls edge color, and motion changes wind drive and stereo
spread in the upper rank. [Air-jet instrument models](https://euphonics.org/11-8-air-jet-instruments/)

Each note carries its own reduced modal model and finite jet buffers.
The evolving pressure and delayed flow are a model of pipe speech.
Measurements from a specific set of pipes, full airflow simulation and
a wind chest shared across held notes remain open.

## Checks and listening

The sustained C2, C3, and A4 probes at 48 kHz and A4 at 8 kHz passed
technical checks. The peak within a local one-cent grid scan landed at
the expected pitch in these four probes. A valve test checked that the
pipe sustains with wind and decays after the valve closes. The initial
scout gave a very quiet opening. The final voice adds a chiff
source during the pressure rise.

The two C3 listening clips are matched on the held portion
(0.75–1.75 s) so the attack can be compared. The three Grand Keys duet
versions hold the notes, piano and hall fixed. They compare the original
pipe organ, the flue factory preset, and a brighter, stronger-wind
flue preset. All three passed the independent bundle and ORACLE checks
and were RMS-matched for listening. Listening judgments are pending.
[Measurements](flue-organ-01.json)

The previous factory pipe organ and piano probes, as well as the original
factory duet score, MIDI, raw mix and master, matched byte for byte.

## Replay

```sh
bangerlab synth --instrument flue_organ --note C3 --seed 2093 \
  --duration 2.4 --rate 48000 --out runs/flue-organ-C3.wav
bangerlab render 02-Flue-Organ.score.json --out runs/flue-organ-replay
```

The listening set includes the duet scores. The original additive voice
is still selectable with `--instrument pipe_organ`.
