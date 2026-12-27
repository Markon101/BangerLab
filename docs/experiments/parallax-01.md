# PAR-01 · Parallax on Prism Relay

Listen in Download/BangerLab/parallax-01-1227. The compare-ABCDE MP3 plays
four bars per take starting two bars into the peak. Full WAVs are in takes/.
These are common-gain raw mixes. A is the original music, B changes melody,
C moves the original lead, D combines B and C, E maximizes both controls.

## Replay

From the repository root with NumPy and FFmpeg on PATH, choose an unused destination.

```sh
cargo build --release --locked --offline
python -B scripts/test_parallax.py
python scripts/parallax.py /sdcard/Download/BangerLab/parallax-replay --variation .6 --motion .65 --seed 8173
```

This offline study assumes the bundled 4/4 score and track order. The Rust
renderer produces three independent bundles. Only ribbon pitches change.
Each bar retains its endpoints, each four-bar call keeps its first three
notes, and the final bar stays intact. Interior notes reverse intervals
read backwards from the previous transformed bar. Variation controls edit
probability, pull toward the original pitch and the probability of allowing
non-chord tones (amount cubed). At 1 every eligible edit escapes the chord
constraint and seed ceases to matter. Gates, silence and other voices remain
fixed. The two moving emitters trade emphasis across two bars. Their
distance to two points 18 cm apart controls attenuation and fractional delay.
Only their stereo difference is added. This horizontal model has no pinna,
elevation, room or loudspeaker crosstalk model and performs no beamforming.

## Listening

I heard stereo MP3 excerpts of the first two bars of A through E, then
the following four bars in compare-ABCDE. The opening A and B were hard
to separate, so I moved the comparison forward. There B gives the high
whistle a distinct upward flick while the low bouncing figure holds steady.
C and D have a more diffuse, slightly doubled edge on sustained notes.
I couldn't track two distinct speaker positions. D keeps the whistle
singable to my ear. E's cluster of high short notes sounds more insistent
and makes a useful interruption. Human preference is open.

## Checks

B/D changed 11 pitches and E changed 20. Each excerpt contains 909474
stereo frames at 48 kHz. Side RMS for A through E was .0285, .0285, .0467,
.0483 and .0683. A/C and B/D channel sums agreed to 1e-7 before export
and within two integer counts after 24-bit encoding. E has higher total
RMS (.173 vs A .162). Compare loudness-matched copies before ranking.
