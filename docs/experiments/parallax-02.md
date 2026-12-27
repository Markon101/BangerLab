# PAR-02 · Homecoming

Listen in Download/BangerLab/parallax-02-homecoming. Start with E-follow.mp3
or D-homecoming.mp3. In space-BDE.mp3 the same four bars play dry, with
the array, then with additional panning. Compare-ABCD (lowercase filename)
plays original, melody alone, array alone and both. The complete five
24-bit WAVs, scores, stems and report.json are under final/. The earlier
takes/ run preserved A–D, byte-identical to the final A–D.

## Replay

Run from the repository root with NumPy and FFmpeg, using a fresh output path.

```sh
cargo build --release --locked --offline
python -B -m unittest discover -s scripts -p 'test_*.py'
python -B scripts/homecoming.py /sdcard/Download/BangerLab/homecoming-replay \
  --seed 8173 --variation .92 --freedom .45 --motion .85
```

The bundled Prism Relay return repeats a four-bar phrase four times.
Statements one and four retain all pitches. Two and three draw from
the previous statement's intervals in reverse order, invert them and
add a three-semitone lift to the target in statement three. Bar endpoints
and the first three notes of each call are protected. Variation scales
the middle edit probabilities (.65, 1). Freedom times edit probability
controls whether an edit can leave the chord. Two named streams separate
those draws. No gates or timing change. The default edits ten pitches.

Nine ideal monopoles span 72 cm along a rail 45 cm in front of two
receivers 18 cm apart. The focus crosses between receivers once per bar.
Each emitter delays by (0.70 m minus distance to focus) / 343 m/s.
The simulation interpolates the resulting paths to each receiver and
attenuates by distance. C and D mix the receiver difference into stereo
side only. E also pans the direct lead according to the last 50 ms of
receiver energy imbalance. Motion scales the combined send, which rises
in statement two and fades to zero before statement four. The simulation
uses instantaneous geometry, no head or room model. High frequencies
can produce multiple lobes. This is a stereo effect, with no claim of
physical room localization.

## Listening and revision

I reviewed the stereo MP3 four-bar A–D sequence, then D in full.
The high paired notes around 15 seconds stood out clearly above the
pulsing low part. At 19 seconds the familiar opening shape returned.
The difference between B and D was much harder to hear than the pitch
changes. I added E, reviewed it in full and heard the B–D–E excerpt.
E gave the high line more lateral movement while the bass stayed steady.
I could not identify individual emitters. Human preference is open.

## Independent checks

Each common-gain raw excerpt has 1,212,632 frames at 48 kHz. Side RMS
was .03464 (B), .03652 (D), .04338 (E). Equal emitter delays produced
a null side signal within 4.7e-17 peak. Tests check constant path length
at the focus, mirror symmetry, zero send and chord restrictions.
Independent 24-bit WAV decoding found at most two counts of channel-sum
difference across A/C, B/D and B/E. The last 303,157 stereo frames
matched exactly within each pair. The score restores the original notes,
but preceding synthesis tails may carry through the return.
