# GEN-04 · Prism Relay

The listener described Impossible Orbit as “particularly cool” and all prior tracks as “listenable.” This motivated a playable adaptation of its polygon trajectory. The listener gave no component-specific preference. Choosing the geometry as the lead was an arrangement decision.

Prism Relay is a hand-authored original 64-bar score at 152 BPM in A major. The octave hook first appears over a spare pickup. Two stops lead into the main drops, with a stripped eight-bar bridge in between. The final return adds an upper-register answer and wider chord voicings. The same geometric instrument works as a sustained ribbon and as short, ducked chord stabs. The lead rotates the projection of a closed 3D path over each note. Tone selects its starting angle, and motion adds rotation and stereo width. Seven shared tables per axis give pitch-dependent harmonic ceilings.

## Replay

From the repository root, choose a fresh directory for the render.

```sh
cargo build --release --locked
mkdir -p runs
target/release/bangerlab render presets/composition/prism-relay.json --threads 4 --out runs/prism-relay
python scripts/verify-bundle.py runs/prism-relay
ffmpeg -v error -n -i runs/prism-relay/master.wav -t 102 -sample_fmt s32 -bits_per_raw_sample 24 -metadata title="Prism Relay" -metadata artist="BangerLab" runs/prism-relay/Prism-Relay.flac
```

The aligned 48 kHz float bundle contains 5,138,528 stereo frames per track and ten stems. Independent checks reconstructed the raw mix at 4,097 frame positions and parsed all eleven MIDI tracks including the conductor. FFmpeg measured −13.6 LUFS integrated and −1.0 dBTP on the full master. The 102-second 24-bit FLAC trims the export tail after the measured silence onset at 101.688 s. It shares its gain with the float master.

The Android listening copy is at `<EXPORT_DIR>/Genesis/Prism-Relay.flac`. FLAC SHA-256 is `e6c467b2b6c4a4319f8604df6a20aaaf72755aa42d1b54312e7b3fa522d3ad97`. Full master SHA-256 is `a175605b96485a331fd4e796595f5e3ffc9521ca62f3208c1d09e9796ec93a82`.
