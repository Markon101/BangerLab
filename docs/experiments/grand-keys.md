# GEN-14 — Grand Keys

BangerLab gains two sample-free instruments.

- **`pipe_organ`** layers pedal and principal ranks. The 32′ and 16′
  components fade in as they reach the audible range, while the written
  pitch and upper ranks carry the chord. Tone brings in brighter ranks,
  and motion adds wind variation and upper-rank stereo spread. The room
  is provided by the score's shared hall. [American Guild of Organists guide](https://old.agohq.org/young-persons-guide/)
- **`grand_piano`** models a velocity-shaped hammer transient, stretched
  string partials, two slightly detuned string banks with different decay
  rates, and a colored body response. Tone shapes upper partials and
  motion sets the unison spread at note onset. [Piano partials and double decay](https://www.frontiersin.org/journals/signal-processing/articles/10.3389/frsip.2024.1494864/full)

## Search and listening

For each instrument, the factory preset was measured alongside 12 mutated
presets over three generations and 12 independent random presets from the
same bounds. The search used a dry C3 note at 16 kHz and adjusted attack,
release, tone, and motion. Organ loss measures sustain and the strength of
the lower and upper octaves. Piano loss measures decay and upper partial
balance. Lower is closer to these probe targets.

| Voice | Factory loss | Best random | Best evolved |
|---|---:|---:|---:|
| Pipe organ | 0.1220 | 0.0938 | 0.0751 |
| Grand piano | 0.1727 | 0.1086 | 0.1406 |

The organ's evolved preset and piano's random preset were closest to their
dry targets. These scores measure the probe. The three listening renders
use the same lead and pad notes from Kite Circuit as a two-keyboard duet.
They hold note timing, dynamics, and hall settings fixed and use gain-only
RMS matching. All three passed the independent bundle and ORACLE checks.
The evolved presets also passed technical checks at C2 for organ and A4
for piano at 48 kHz.

The listener liked the pipe organ and requested a separate, more physical
organ model. They described the modeled piano as a pleasant sharp pluck
with a string-and-mallet character. A fuller piano identity remains a
design target.
[Measurements](grand-keys.json)

The prior 8-bar Afterhours replay matched all 20 archived score, audio,
stem, and MIDI checksums. The keyboard voices replayed across different
voice block sizes in the laboratory suite.

## Replay

```sh
python scripts/evolve-keyboards.py --out runs/keyboard-search
bangerlab synth --instrument runs/keyboard-search/pipe_organ/evolved.json \
  --note C2 --rate 48000 --duration 2.4 --seed 4481 --out runs/evolved-organ.wav
bangerlab synth --instrument runs/keyboard-search/grand_piano/evolved.json \
  --note A4 --rate 48000 --duration 2.4 --seed 4481 --out runs/evolved-piano.wav
```

The listening folder includes the three arrangement scores, MIDI, the
selected presets and the search ledgers. Render an exported score with
`bangerlab render score.json --out runs/grand-keys-replay`.
