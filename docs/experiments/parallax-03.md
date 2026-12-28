# PAR-03 · Sugar Circuit

## Listen

In shared storage open Download/BangerLab/parallax-03-sugar-circuit.

- **listen/Sugar-Circuit.mp3** is the complete 16-bar Homecoming variation.
  In **listen/Compare-ABC.mp3** the same four bars repeat every 6.32 seconds.
  A is Homecoming E, B adds harmonic motion to ribbon, answer and prism-stabs,
  C adds Voltage. The matching 24-bit WAVs use a common gain.
- **collection/00-Sampler.mp3** plays eight seconds per piece, in the order
  below. Full stereo MP3s sit beside it. Each session has original.wav and
  processed.wav at the same gain, a rendering bundle with MIDI, score and
  stems, isolated processing outputs, recipe.json and replay.sh. The last
  six seconds of each full file allow existing effects to ring out.
- Use the listening copies for playback. Internal float mixes can exceed
  full scale. Levels across different pieces vary.

| Sampler | Track | Seed | Composer | Direction |
|---|---|---:|---|---|
| 0s | 01 Candy Rush | 27481 | Kinetic | Hyperpop, bright saw |
| 8s | 02 Static Kiss | 90517 | Kinetic | Same settings, second seed |
| 16s | 03 Vinyl Teeth | 39107 | Monolith | Industrial, narrow pulse |
| 24s | 04 Sideways | 61243 | Slingshot | Progressive, shifting meter |
| 32s | 05 Glass Garden | 83059 | NCA | Slow stereo motion, step readout |
| 40s | 06 Blue Hour | 14633 | Nocturne | Cinematic, no Voltage |
| 48s | 07 Ice Orchard | 42871 | NCA | Same settings as 05, second seed |

## Replay

Run from the repository root with Python 3.11+, NumPy and FFmpeg. Use fresh
destinations. The scripts create the output directories. For one track,
replace the seed to keep the recipe and explore another generation.

```sh
cargo build --release --locked --offline
d=/sdcard/Download/BangerLab
python -B scripts/scatter_sessions.py --only 04 --seed 61243 "$d/sideways-replay"
python -B scripts/scatter_sessions.py "$d/scatter-collection-replay"
python -B scripts/sugar_circuit.py "$d/parallax-02-homecoming/final" "$d/sugar-replay"
```

If PAR-02 is unavailable, run `python -B scripts/homecoming.py "$d/new-homecoming"`
and supply that folder as the first argument to sugar_circuit.py. The collection
is independent of PAR-02. In collection/seeds.json each entry has the original
commands, a replay command taking a fresh destination, settings, hashes and
the sampler offset in frames. From the repository root one can also run
`sh "$d/parallax-03-sugar-circuit/collection/sessions/04-Sideways-61243/replay.sh" "$d/sideways-again"`.

## Native processing

```sh
target/release/bangerlab scatter "$d/parallax-02-homecoming/final/arc" \
  --tracks ribbon,answer,prism-stabs --start-bar 44 --bars 16 \
  --width 1 --speed 1.2 --synth .83 --morph .68 --arc --out "$d/scatter-only"
```

This command works on a BangerLab render bundle with stems. It emits an
unmastered mix, the stereo difference added to the source (scatter.wav),
the additive layer (voltage.wav), options and measurements. Sugar Circuit
takes these two additions and applies them at the PAR-02 gain to the saved
E-follow.wav so the earlier speaker array survives. The stand-alone Rust
mix starts from raw.wav. The seven fresh arrangements use that path.

A score-guided short-time Fourier transform uses 2,048 samples at 48 kHz,
Hann windows, 75% overlap and squared-window normalization. Each pitched
note supplies a moving harmonic grid through the gate and a 100 ms fade.
For orders 2 through 24 the strongest mask at each bin selects one path.
A fundamental mask claims its bins at zero displacement. Unclaimed bins
stay dry. Each instrument and harmonic order has a separate seeded rate
and phase. Opposite contributions to left and right preserve the channel
sum. Shared frequencies in chords, inharmonic attacks, sustain and wet
effects limit isolation. This is approximate spectral separation in stereo.
It cannot locate individual sources in a 3D room.

Voltage builds its partials directly on the first selected track's note
events, an octave below, with pulse-width modulation, a sliding resonance
and a detuned saw blend. Its independent gain follows written velocity
and static track gain. It does not inherit the original voice's FX or
automation. Width governs both stages. Speed zero freezes the trajectories.
With --arc the additions rise over the first quarter, fade from 75% to
87.5% and leave the ending alone. Up to four million frames are processed
per call. The selected excerpt sets the motion clock and analysis edges.

## Listening notes

I heard the full C via a stereo MP3 audition, Compare-ABC, and Voltage
alone from 7–19 s. A to B was subtle against the moving Homecoming backing.
C added a much clearer rubbery lower line beneath the high double jump,
almost like a plucked electric string. The original whistle comes back
into focus at the end. Voltage alone had a nasal bite on the short notes.
I kept B separate because the new timbre dominates that comparison.

I also heard stereo MP3 excerpts from 01/02 at 6–19 s, 03/04 at 7–20 s,
05/06 at 9–22 s and 05/07 at 14–27 s. 01 and 02 had a very similar bounce
and upper leap. That prompted the second NCA seed. 03's pause and low
impact were especially distinct. 04's clipped bouncing line had more
space between the calls. 06 had a soft, sustained, almost reed-like top.
05 and 07 shared the same drum entrance but 07's high reply curved down
differently into the sustained section. These are machine listening notes.
Human preference for the new pieces is open.

## Checks and limits

- At matching note indices 59/69 successive MIDI intervals agreed for 01/02
  and 0/27 for 05/07. These counts ignore timing and apply to these two pairs.
  Seed changes also affect the rest of the arrangement and the stereo paths.
- A/B channel sums differed by at most two 24-bit counts. Side RMS was
  .03821, .04265 and .04938 for A, B and C. C also had higher total RMS
  (.172 vs .156 for A). This is a common-gain comparison.
- All seven processed WAVs and controls had matching lengths and format.
  A fresh replay of 04 produced byte-identical score JSON and processed WAV.
  Internal raw peaks reached 1.213 in the collection, so each pair shares
  a gain chosen for .86 peak before PCM conversion.
- Rust tests use independent bin-centered sines, including an unrelated
  residual, with 1e-5 sample tolerance. The synth channel sum is checked
  within 3e-7 under width changes. A score-derived mask can still pick up
  other material close to a target frequency.
