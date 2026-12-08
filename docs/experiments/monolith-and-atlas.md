# GEN-07 & ATL-01 · Monolith Modern Production, Research Voices & ATLAS Analysis

Machine-readable measurements: [atlas-01.json](atlas-01.json).

## Engine Additions

- **Per-track saturation (`Track.drive`, Schema 2):** Asymmetric warm soft-clipping (`render.rs`) engaged strictly when `drive > 0.0`, preserving byte-identical replay for all existing Schema 1 and Schema 2 scores (`drive == 0.0`).
- **Five new voice kernels (`dsp.rs`):**
  - `Reese`: 5-oscillator stereo detuned polyBLEP unison saw + mono sub-sine + stereo Chamberlin SVF lowpass with exponential cutoff envelope and internal saturation.
  - `PunchKick`: two-stage pitch-drop saturated sub kick with band-shaped transient click (`Kind::PunchKick`, integrated into sidechain ducking triggers).
  - `CrispSnare`: pitch-dropped shell + 3 micro-flammed wire noise bursts + soft-clipped stereo tail (`Kind::CrispSnare`).
  - `SpectralPad`: 48-partial anti-aliased additive bank with continuous spectral stretching ($\beta$) and dual moving Gaussian log-frequency formant peaks.
  - `WavePacket`: 16-mode `SpectralCurve` directional binaural Gaussian wave-packet bursts (`focus` onset followed by spatially dispersed echoes).
- **`Atlas::Monolith` composer (`--composer monolith`):** Lower register (`D2..C3` defaults), 85–145 BPM groove, rest-driven `Cascade` hooks, sidechained `SpectralPad`, `WavePacket` section impacts, `Reese` bassline, swung microtimed hats, 2-beat pre-drop silence breath, and a 1-bar false drop + `+2` semitone lift.
- **`ATLAS` subsystem (`atlas.rs`, CLI: `bangerlab atlas`):**
  - `invert-spectrum`: recovers 4-parameter `(root_hz, cutoff, curvature, tilt)` `SpectralCurve` models from WAV spectra via Log-Spectral Distance (LSD) minimization against a matched 20-mode harmonic-series control.
  - `topology`: computes normalized graph Laplacian eigenvalues (`fiedler_connectivity`, `spectral_gap`), `directed_asymmetry`, `transition_entropy_bits`, and `self_loop_ratio` on symbolic score pitch-class transition graphs.

## Listening Batch Comparison (`48 kHz` Stereo Float32)

| Track | Composer / Setup | Duration | Loudness Proxy | Centroid | Sub Share | Low-Mid Share | Dynamic Contrast | Stagnation |
|---|---|---|---|---|---|---|---|---|
| **Obsidian-Drift** | Darker tuned `Kinetic` (`Cascade` + `drive`, muted bells) | 124.98 s | -16.62 dBFS | 382.90 Hz | 0.1960 | 0.6057 | 8.08 dB | 0.0089 |
| **Nocturnal-Monolith** | `Monolith` (`D2`, 64 bars, industrial/cinematic/hyperpop) | 129.48 s | -13.95 dBFS | 297.33 Hz | 0.3578 | 0.5437 | 17.24 dB | 0.0699 |
| **Velvet-Subsurface** | `Monolith` (`F2`, 56 bars, ambient/cinematic/progressive) | 148.24 s | -14.11 dBFS | 310.75 Hz | 0.3030 | 0.5669 | 16.32 dB | 0.0375 |
| **Hyperglass-Afterhours** | `Monolith` (`G#2`, 64 bars, hyperpop/industrial/progressive) | 118.11 s | -13.85 dBFS | 346.86 Hz | 0.2724 | 0.6090 | 17.28 dB | 0.1183 |

Relative to earlier `Phase-Meridian` (`Kinetic`, centroid `588.08 Hz`, contrast `5.94 dB`, loudness `-17.03 dBFS`), the `Monolith` tracks shift centroid down to `297–347 Hz`, concentrate `87–90%` of energy in sub + low-mid warmth, raise loudness proxy by ~3 dB without clipping (`0` clips), and increase macro dynamic contrast (`16.3–17.3 dB`).

## ATLAS Inverse Synthesis (`ATL-01`) & Graph Topology (`ATL-02`)

- **Inverse spectrum (`ATL-01`):**
  - `spectral-curve-resonator.wav`: `SpectralCurve` LSD = `3.3152 dB` vs. harmonic control `8.1964 dB` (**`+4.8812 dB`** improvement).
  - `fibonacci-chain.wav` (aperiodic chain): `SpectralCurve` LSD = `1.4765 dB` vs. harmonic control `4.5752 dB` (**`+3.0987 dB`** improvement; recovered `root = 110.67 Hz`, `cutoff = 3.20`, `curvature = 1.075`).
  - **Negative control (`cascade-turbulent.wav`):** `SpectralCurve` LSD = `7.6690 dB` vs. harmonic control `6.8816 dB` (`-0.7874 dB`), because `SpectralCascade` uses `stretch = 1.04` (nearly harmonic integer multiples) rather than a bounded branch-cut continuum.
- **Score topology (`ATL-02`):**
  - `cond-stagnant-loop-control`: `6` active pitch classes, `fiedler_connectivity = 0.3015`, `spectral_gap = 0.1797`, `transition_entropy_bits = 3.5749`.
  - `cond-phrase-motif`: `8` active pitch classes, `fiedler_connectivity = 0.6500`, `spectral_gap = 0.5394`, `transition_entropy_bits = 5.2350`.
  - `Nocturnal-Monolith`: `fiedler_connectivity = 0.5067`, `transition_entropy_bits = 5.0265`.
  - `Phase-Meridian`: `10` active pitch classes, `fiedler_connectivity = 0.5984`, `transition_entropy_bits = 5.5303`.
