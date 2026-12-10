# GEN-16 — Concert Grand

## Research and implementation

A sampled grand captures separate notes at different strike velocities
and uses release samples and pedal behavior to reproduce the way a key
stops sounding. Physical models instead describe how the hammer, strings,
bridge, and soundboard interact. Reference recordings help tune the model
and expose what it still misses. [Vienna Synchron Yamaha CFX](https://www.vsl.co.at/instruments/synchron-pianos/yamaha-cfx) · [Chabassier, Chaigne and Joly](https://www.numdam.org/item/M2AN_2014__48_5_1241_0/) · [Pianoteq voicing and soundboard design](https://www.modartt.com/user_manual?lang=en&product=pianoteq)

`concert_grand` uses a reduced, sample-free model. The note velocity and
hammer hardness set the excitation bandwidth, with shorter contact in
the treble. The strike position weights the stretched string partials.
One to three strings are used depending on register. The model damps
common bridge motion faster than differential string motion. A track's
summed strings drive nine radiating soundboard modes, which continue to
ring as the note releases. The study uses approximate modal frequencies
and damping. It leaves pedal-dependent sympathetic strings and acoustic
calibration of a specific soundboard open.

The six normalized controls are `hammer_hardness`, `strike_position`,
`string_stiffness`, `unison_spread`, `bridge_coupling`, and `soundboard`.
They live in the instrument preset. The older string-and-mallet voice
remains available as `grand_piano`. Its dry C3 reference and the factory
pipe organ reference both matched the previous build byte for byte.

## Reference and search

The reference is **Salamander Grand Piano v3**, recorded by Alexander
Holm on a Yamaha C5 and licensed CC BY 3.0. The unaltered FLAC files used
by the search are `C3v4`, `C3v8`, `C3v13`, `A4v8`, `C5v8`, `C2v8`, and
`F#4v8`. The three C3 layers are compared to synthesized strikes at
velocities 32, 64, and 104. These are approximate dynamic anchors.
[Reference collection at the tested commit](https://github.com/sfzinstruments/SalamanderGrandPiano/tree/3382bf9496bba2486f5ab0de55a264d1dfc38404/Samples) · [License](https://creativecommons.org/licenses/by/3.0/)

The first scout overdamped C3 and removed too much of the upper-partial
energy at A4 and C5. The revised model scales hammer contact and bridge
decay by register. A4 and C5 joined the three C3 strikes as fitting
notes, and C2 and F♯4 were reserved for checking the revised model.
The search compares relative decay and upper-partial levels, plus the
soft-to-hard attack range for the C3 series.

The acoustic branch evaluated 15 mutations over three generations. Its
random control evaluated 15 independent presets from the same bounds.
A separate wide-bounds branch evolved 15 candidates for timbral
distance while retaining some of the recorded decay. The wide winner
has greater string stiffness and unison spread and minimizes the
modeled bridge coupling and soundboard contribution.

| Preset | Fit on five notes | Fit on two reserved notes |
|---|---:|---:|
| Original pluck | 8.162 | 4.626 |
| Concert Factory | 5.782 | 3.588 |
| Acoustic Evolved | 3.963 | 3.226 |
| Random Control | 4.099 | 2.966 |
| Wild Evolved | 14.304 | 11.377 |

Smaller numbers mean closer matches to the measured reference features.
The acoustic evolved preset led on the fitting notes, and the random
control led on the reserved pair. The wild branch favors difference.
These measurements do not establish a listening preference.
[Measurements](concert-grand-01.json)

## Listening and replay

Five versions of one Kite Circuit-derived solo keep the notes, rhythm,
and room fixed and are matched by overall RMS. The dry C3 pair compares
the recorded and acoustic-evolved soft, medium, and harder notes, using
one gain adjustment per series. The reference excerpts credit Holm and
identify the trim, fades, and level matching. All five solos passed
bundle and ORACLE checks. The factory solo's raw and master WAV and
MIDI matched when re-rendered at a 517-frame slab with one worker.

```sh
python scripts/evolve-concert-grand.py --refs runs/piano-references --out runs/concert-search
bangerlab synth --instrument runs/concert-search/acoustic.json \
  --note C3 --velocity 64 --duration 2.4 --out runs/concert-acoustic.wav
```

Put the seven named reference FLACs in the reference directory before
running the search. The exported preset JSON can be embedded directly
in a track. The listening set includes the exact scores and search ledger.
