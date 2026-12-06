# GEN-06 & ML-02 · Chromashift, reverb bus, transitions, pitch glides and automation

Following the [ML-01](machine-listening-01.md) audit and listener approval, this study adds a shared stereo FDN reverb bus, two transition voice kernels (`crash` and `riser`), per-note pitch glides, and track-level `tone`/`motion`/`gain` automation, showcased in a new `Atlas::Kinetic` composer (`--composer kinetic`) and rendered as **Chromashift** plus four varied follow-up auditions.

Listener feedback on Chromashift: “an absolutely beautiful improvement.” No human listening judgment has been recorded for the four follow-up tracks yet.

## Engine additions

- **Score Schema 2 extensions (`music.rs`):**
  - `Note` adds `glide_cents` (`-2400..=2400`) and `glide_ms` (`0..=5000`, `0` = full gate). Pitch starts at `pitch + glide_cents` and glides smoothly to `pitch`. MIDI continues using `pitch` as the target note.
  - `Track` adds `reverb` (`0.0..=1.0`) and `automation: Vec<ControlPoint>` (`tick`, `target`: `tone | motion | gain`, `value` in `[0, 1]`, strictly increasing ticks per target, max 4,096 points per track).
  - Schema 1 scores reject non-zero `reverb`, `glide_cents`/`glide_ms`, and `automation`.
- **Voices (`dsp.rs`):**
  - `crash`: percussion (`Kind::Crash`, MIDI channel 9), combining bandpassed noise with six stereo inharmonic partials and gentle shimmer modulation.
  - `riser`: pitched (`Kind::Riser`), sweeping dual detuned polyBLEP saws up by `1 + tone` octaves alongside a Chamberlin SVF bandpass noise whoosh and accelerating tremolo.
- **Shared reverb bus (`dsp.rs`, `render.rs`, `export.rs`):**
  - A 4-channel Hadamard FDN stereo plate/hall reverb (`Reverb`) with a 160 Hz input highpass, two Schroeder allpass diffusers per channel, 2.1 s RT60, and 4,200 Hz per-line lowpass damping.
  - Instantiated only when at least one track has `reverb > 0.0`. Writes an aligned return stem (`stems/{N+1}-reverb.wav`) summed in canonical order after track stems so `sum(stems) == raw.wav` bit-for-bit.
- **`Atlas::Kinetic` (`music/atlas.rs`):**
  - Mixed-meter form (`7/8` intro, `4/4` verse/build/drops, `5/4` modal break, `6/8` ritardando coda), sustained common tones, pitch scoops on Orbit lead and 808 bass, legato glides on the Formant vocal line, `tone`/`motion` automation curves, multi-bar risers, accelerating snare rolls with a pre-drop breath, crash impacts, 4-bar turnaround fills, and a +2 semitone key lift mid-Drop-2.

## Chromashift (GEN-06)

- **Command:**
  ```sh
  target/release/bangerlab generate --composer kinetic --root A3 --bars 64 \
    --seed 4099 --genre hyperpop:0.85,progressive:0.15 --creativity 0.80 \
    --threads 4 --out runs/chromashift
  ```
- **Score structure:** 64 bars in A (lifting to B at bar 53 / `1:30.1`), 35 conductor points, 11 tracks + 12th `reverb` return stem, 246,720 musical ticks.
  - Timeline: Intro `0:00.0` (7/8), Theme `0:12.0` (4/4), Build `0:26.4` (riser `0:35.8–0:38.8`), Peak/Drop 1 `0:38.8` (crash), Break `0:53.6` (5/4 modal detour), Return re-build `1:18.3` (riser `1:18.3–1:21.4`), Drop 2 `1:21.4` (crash), +2 semitone key lift `1:30.1` (riser `1:29.3–1:30.1`, crash `1:30.1`), Coda `1:38.8–1:46.3` (6/8 ritardando).
  - Expression counts: 135 `pilot` glides, 34 `vocal` glides, 39 `sub` glides; 448 automation points across 5 tracks; 9 tracks sending to reverb (`0.14..0.48`).
- **Audio measurements:** 5,390,122 stereo frames at 48 kHz (112.29 s export, silence onset 107.58 s, trimmed to 108 s 24-bit FLAC). Integrated loudness **−14.3 LUFS**, sample peak **−1.4 dBFS** (`0.8433`), **0** clipped samples, spectral centroid **610.6 Hz**, strongest bin **70.3125 Hz**, stereo correlation **0.840**, crest factor **15.33 dB**.

## Verification and digests

- `cargo test --release --locked --offline`: all 18 tests pass (`5` frontier + `13` genesis including `reverb_glides_automation_and_kinetic_replay`). `cargo clippy --release --locked --offline --all-targets` and `cargo fmt --check` clean.
- `scripts/verify-bundle.py runs/chromashift`: passed across 4,097 sampled frames, 12 stems reconstructing `raw.wav` bit-for-bit, 12 MIDI tracks and 35 conductor points verified.
- Replay reproducibility: fresh `Chromashift` render matched `master.wav` and `score.json` byte-for-byte.
- Backward-compatibility regression checks (all byte-identical to recorded `master.wav` digests):
  - Prism Relay (`a175605b96485a331fd4e796595f5e3ffc9521ca62f3208c1d09e9796ec93a82`)
  - Glass Meridian via `--composer phrase-legacy` (`9c69eb41280f3370bf4f8ab23d501ceed3fdcea013a41d894a47f6573cd8467a`)
  - Gravity Assist via `--composer slingshot` (`94e893f3ccb39644b04ebd2d8d4387db51447b0d676c12daf747472b45da17ed`)
  - The Long Parallax via `--composer nocturne` (`066c294144d31aad6d98987cadd6bf154bf1b6dc737907b8999afb884c0909d5`)

| File | SHA-256 |
|---|---|
| `runs/chromashift/master.wav` | `e336a383193202901989cde997a4710a86d7d47e914c7b3da236c4ceebd1ba85` |
| `Chromashift.flac` (`<EXPORT_DIR>/Genesis/`) | `c9d176cbaa262c7e6710f15ecaf9f6e490ecaf8edb5225e7504150cd7a56bc82` |
| `runs/chromashift/score.json` | `e8a108146840a20a5617cd73160141ecf7b7c38850ca6ddc7e124b26ca6a3774` |

## Follow-up Kinetic auditions (human listening pending)

Four additional genre, bar-count, tonic, and gate variations were rendered and verified with `scripts/verify-bundle.py` (12 stems each, 0 clipped samples). No machine listening was run on this batch.

| Track | Command | Duration / FLAC | Loudness / Peak | `master.wav` / FLAC SHA-256 |
|---|---|---|---|---|
| **Crystal Strobe** | `bangerlab generate --composer kinetic --root E3 --bars 64 --seed 9511 --genre hyperpop:1.0 --creativity 0.85 --gate-quantum 240 --threads 4 --out runs/crystal-strobe` | 109.60 s export, 105 s FLAC | −14.3 LUFS / −1.1 dBFS | `4429187d…c57e` / `dabeae1d…c4e3` |
| **Neon Fracture** | `bangerlab generate --composer kinetic --root C3 --bars 72 --seed 7129 --genre hyperpop:0.65,industrial:0.35 --creativity 0.88 --threads 4 --out runs/neon-fracture` | 125.94 s export, 122 s FLAC | −14.5 LUFS / −1.4 dBFS | `47828f99…dcf4` / `6336ad5d…20fd` |
| **Velvet Horizon** | `bangerlab generate --composer kinetic --root F3 --bars 56 --seed 8831 --genre cinematic:0.60,progressive:0.40 --creativity 0.72 --threads 4 --out runs/velvet-horizon` | 122.99 s export, 118 s FLAC | −14.4 LUFS / −1.3 dBFS | `4b3042df…8226` / `d0d99112…c94e` |
| **Shatterglass Drift** | `bangerlab generate --composer kinetic --root D3 --bars 52 --seed 3187 --genre ambient:0.55,cinematic:0.25,hyperpop:0.20 --creativity 0.74 --threads 4 --out runs/shatterglass-drift` | 132.59 s export, 128 s FLAC | −14.5 LUFS / −0.9 dBFS | `16da3943…87cd` / `0fc1b004…0966` |

## Blind multimodal machine listening (ML-02)

A `research` subagent (`pro` model tier) listened blind to 96 kbps stereo MP3 copies (`chromashift.mp3`, 30 s excerpt from `0:32`, and prior `prism-relay.mp3` and `gravity-assist.mp3`) with no access to scores or docs. Machine critique is kept separate from human listener judgment.

- **Ranking:** Ranked **Chromashift #1** over Prism Relay (#2) and Gravity Assist (#3).
- **Timestamp cross-check against score:**
  - Intro `0:00–~0:11` vs score `0:00.0–0:12.0` (accurate).
  - Breakdown harmonic detour `~0:52–~1:22` vs score `0:53.6–1:18.3` (accurate).
  - Re-build riser/fill/crash `~1:18–1:22` vs score `1:18.3–1:21.4` (accurate).
  - Mid-Drop-2 riser/fill/crash `~1:30–1:32` vs score `1:29.3–1:30.1` (accurate).
  - Outro `~1:41–1:48` vs score `1:38.8–1:46.3` (accurate within ~2 s).
  - Drop 1 crash reported at `~0:41.5` vs score `0:38.8` (~2.7 s late).
- **Critique summary:** Praised the new risers, snare fills and crashes, the harmonic contrast of the breakdown, much cleaner low-mids than Gravity Assist, and non-fatiguing highs compared to Prism Relay. Noted two engine gaps consistent with the code and two misses: it did not register the +2 semitone lift at `1:30.1` (feeling Drop 2 mirrored Drop 1), still did not hear `Formant` as distinctly vocal inside the full mix, and judged the drums slightly dry/polite and the track ~40–50% of the way toward raw A. G. Cook hyperpop (lacking drum/master saturation grit, vocal chops, and micro-glitch edits).
