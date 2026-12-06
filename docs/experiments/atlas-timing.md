# GEN-05 · Atlas conductor, sustained gates and two new voices

The listener called Prism Relay “excellent” and asked for more advanced
compositions and instruments with time variability. They also asked that
sustained parts not use completely fixed lengths: gates may be quantized, or
fixed only when explicitly requested. This study implements those requests and
renders two arrangements with them.

Listener feedback on both tracks: “both are amazing.” The overall compositions
are “still very coherent and quite good,” “the variation is nice,” and “the
sound's pretty full.” No preference between the two tracks was given.

## What changed

- **Score schema 2** adds a bar-aligned conductor (`timing`). Each point sets
  tempo and meter from its bar onward. Frames integrate the piecewise tempo
  exactly in integer arithmetic. MIDI writes every point as tempo and time
  signature meta events on the conductor track. Schema 1 scores are unchanged.
- **Gate policy.** Note-offs are independent of onsets. The default `phrase`
  composer now varies pitched gate lengths per note and ties repeated
  pad tones across short gaps. `--gate-quantum <ticks>` rounds every pitched gate to a
  grid. `--fixed-gate <ticks>` sets every pitched gate explicitly. The two
  flags are mutually exclusive. Both work on `compose`, `generate` and `render`.
  Onsets and percussion are never moved. `--composer phrase-legacy`
  reproduces Genesis-era scores byte for byte.
- **Atlas composers.** `slingshot` and `nocturne` produce mixed-meter
  theme-and-variation forms. Each section has its own meter and an
  in-section tempo curve. A common-tone pedal track holds pitches shared by
  consecutive chords across barlines and tempo changes.
- **Voices.** `formant` is a band-limited saw through four two-pole vowel
  bandpasses whose opening follows tone and motion. `cross_pm` is a feedback
  cross phase-modulation pair with a decaying index and a Nyquist-aware
  index ceiling. Both are block-invariant in tests.

## Arrangements

| Track | Command inputs | Form and clock | Length |
|---|---|---|---|
| **Gravity Assist** | `--composer slingshot --root D3 --bars 64 --seed 2699 --genre hyperpop:0.75,progressive:0.25 --creativity 0.83` | 7/8 intro, theme and accelerating build, 4/4 peak, slowing 5/4 break, 4/4 return, 3/4 ritardando coda. 42 conductor points, 104.7–163.7 BPM. | 113.26 s export, 107.9 s to silence |
| **The Long Parallax** | `--composer nocturne --root F3 --bars 36 --seed 6103 --genre ambient:0.78,cinematic:0.22 --creativity 0.7` | 6/8 → 5/4 → 4/4 → 5/4 → 4/4 → 6/8. 34 conductor points, 48.8–81.6 BPM. | 120.67 s export, 115.7 s to silence |

Gravity Assist puts the Orbit polygon on lead, formant on response and
cross-PM on struck metal. The Long Parallax uses formant lead and cross-PM response.
The common-tone track has 38 notes longer than two bars in
Gravity Assist and 18 in The Long Parallax. The longest note in Gravity Assist is
51,818 ticks (about 13.5 quarter-note bars).

| Measure | Gravity Assist | The Long Parallax |
|---|---|---|
| Integrated loudness (FFmpeg EBU R128) | −14.3 LUFS | −15.1 LUFS |
| Sample peak | −1.6 dBFS | −1.4 dBFS |
| Clipped samples | 0 | 0 |
| Spectral centroid | 330 Hz | 432 Hz |
| Stereo correlation | 0.757 | 0.722 |
| Stems / checked frames | 9 / 4,097 | 9 / 4,098 |

`scripts/verify-bundle.py` independently integrates the conductor. It checks
the total frame count, every MIDI tempo and meter event, and stem
reconstruction of the raw mix.

## Replay and regression checks

```sh
cargo build --release --locked
target/release/bangerlab generate --composer slingshot --root D3 --bars 64 --seed 2699 \
  --genre hyperpop:0.75,progressive:0.25 --creativity 0.83 --threads 4 --out runs/gravity-assist
target/release/bangerlab generate --composer nocturne --root F3 --bars 36 --seed 6103 \
  --genre ambient:0.78,cinematic:0.22 --creativity 0.7 --threads 4 --out runs/the-long-parallax
python scripts/verify-bundle.py runs/gravity-assist
python scripts/verify-bundle.py runs/the-long-parallax
ffmpeg -v error -n -i runs/gravity-assist/master.wav -t 108 -sample_fmt s32 -bits_per_raw_sample 24 \
  -metadata title="Gravity Assist" -metadata artist="BangerLab" runs/gravity-assist/Gravity-Assist.flac
ffmpeg -v error -n -i runs/the-long-parallax/master.wav -t 116 -sample_fmt s32 -bits_per_raw_sample 24 \
  -metadata title="The Long Parallax" -metadata artist="BangerLab" runs/the-long-parallax/The-Long-Parallax.flac
```

These checks were run on the same build:

- A fresh Gravity Assist render matched the original `master.wav` and `score.json` byte for byte.
- Prism Relay (schema 1) re-rendered to its recorded master SHA-256 `a175605b…3a82`.
- `--composer phrase-legacy` reproduced Glass Meridian's master and MIDI
  (`9c69eb41…467a`, `05af636d…d1f`) at 8 workers.
- `cargo test`, `cargo clippy --all-targets` and `cargo fmt --check` passed.

| File | SHA-256 |
|---|---|
| Gravity Assist master.wav | `94e893f3ccb39644b04ebd2d8d4387db51447b0d676c12daf747472b45da17ed` |
| Gravity-Assist.flac | `b56d2742f8b6d4754f20cc193a72b5c502fa6d4ef6020eade36d2f36cd85c779` |
| The Long Parallax master.wav | `066c294144d31aad6d98987cadd6bf154bf1b6dc737907b8999afb884c0909d5` |
| The-Long-Parallax.flac | `9a57125caa4c126aa3e118fe6efee7d7bca6c51c8b01068bfdf9cb893921e38a` |

Listening copies, MIDI and scores are in `<EXPORT_DIR>/Genesis/`.
