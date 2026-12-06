# Changelog

## Unreleased

- Score schema 2 adds bar-aligned tempo and meter changes. Frames, MIDI tempo/time-signature events and the bundle verifier all follow the same conductor.
- Added independent gate policies (`--gate-quantum`, `--fixed-gate`) and expressive default gates. `--composer phrase-legacy` keeps Genesis output.
- Added the mixed-meter Atlas composers `slingshot` and `nocturne` with sustained common tones. Added the `formant` and `cross_pm` voices.
- Rendered Gravity Assist and The Long Parallax (GEN-05).
- Added shared 4-channel Hadamard FDN stereo `Reverb` bus with aligned `reverb` return stem, `crash` and `riser` voice kernels, per-note pitch glides (`glide_cents`, `glide_ms`), and per-track `tone`/`motion`/`gain` automation in schema 2.
- Added the `kinetic` Atlas composer with pre-drop risers, accelerating snare rolls, crash impacts, 4-bar fills, pitch glides, automation curves, and a +2 semitone key lift; rendered Chromashift (GEN-06) and ran blind machine listening (ML-02).

## Genesis 0.1.0

- Added deterministic symbolic composition, editable genre priors, nine voice kernels, bounded track workers, and float WAV, aligned stems, and MIDI exports.
- Added version 1 formats for scores, instrument presets, genre profiles, signal patches, exploratory equations, and research manifests.
- Added typed signal compilation with explicit sample-delay feedback, acoustic analysis, fitted and baked neural waveshapes, and harmonic quality-diversity search.
- Added the opt-in Frontier lab, two-pitch equation evaluation, equation mutation and archive replay, analytical controls, and a matched independent-mutation baseline.
