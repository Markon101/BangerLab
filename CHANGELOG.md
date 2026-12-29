# Changelog

## Unreleased

- Score schema 2 adds bar-aligned tempo and meter changes. Frames, MIDI tempo/time-signature events and the bundle verifier all follow the same conductor.
- Added independent gate policies (`--gate-quantum`, `--fixed-gate`) and expressive default gates. `--composer phrase-legacy` keeps Genesis output.
- Added the mixed-meter Atlas composers `slingshot` and `nocturne` with sustained common tones. Added the `formant` and `cross_pm` voices.
- Rendered Gravity Assist and The Long Parallax (GEN-05).
- Added shared 4-channel Hadamard FDN stereo `Reverb` bus with aligned `reverb` return stem, `crash` and `riser` voice kernels, per-note pitch glides (`glide_cents`, `glide_ms`), and per-track `tone`/`motion`/`gain` automation in schema 2.
- Added the `kinetic` Atlas composer with pre-drop risers, accelerating snare rolls, crash impacts, 4-bar fills, pitch glides, automation curves, and a +2 semitone key lift; rendered Chromashift (GEN-06) and ran blind machine listening (ML-02).
- Added Frontier v2 mathematical synthesis studies (`bangerlab math frontier2`, `FMS-02`): bounded 16-shell `SpectralCascade`, 24-packet binaural `WavePacketField`, and 20-mode `SpectralCurve` ($\Lambda \approx 9.1266$), plus the playable polyphonic `Kind::Cascade` voice.
- Added the `ORACLE` subsystem (`bangerlab oracle {evaluate, audit-equation, compare-conditioning, rate, curate}`): automated technical/spectral/symbolic scoring, held-out multi-register + $2\times$-oversampled alias audits, conditioning-survival comparison, atomic minimal-friction preference ledgers, and Bayesian Ridge active curation.
- Added the `FOUNDRY` subsystem (`bangerlab foundry {generate, replay}`): provenance-tracked `primitives`, `counterfactual` (`FDY-01`), `equations`, and `conditioning` (`FDY-02`) curricula with leakage-free family-grouped splits and bit-identical recipe replay.
- Added per-track asymmetric `drive` saturation in Schema 2, five modern/research voices (`reese`, `punch_kick`, `crisp_snare`, `spectral_pad`, `wave_packet`), and the anti-VGM `Atlas::Monolith` composer (`--composer monolith`, `GEN-07`).
- Added the `ATLAS` subsystem (`bangerlab atlas {invert-spectrum, topology}`): 4-parameter `SpectralCurve` inverse synthesis (`ATL-01`) and normalized pitch-class graph Laplacian topology (`ATL-02`).
- Added `USER_GUIDE.md`, the post-2025 Frontier Math transfer ledger (`docs/research/frontier_math/LEDGER.md`, `registry.json`, `BACKLOG.md`), and the hybrid conditioning research protocol (`docs/research/HYBRID_CONDITIONING.md`).
- Added studio/cinematic composers (`afterhours`, `afterhours-legacy`, `colossus`), per-track `chorus`/`delay`/`hpf_hz`/`air` FX, modulated 8-line FDN `HallReverb`, VCA-style `MasterGlue` (`master_glue`), schema 2 `room` configuration, and `bangerlab genome` (`ComposerGenotype` founders, structural mutation/crossover, and 4-archive evolutionary search; GEN-08 & EVO-01).
- Added opt-in composers `undertow` (sustained/silence-coupled arrangement) and `nca` (16-cell recurrent automaton lead with `nca-trace`), plus score-edit and harmonic-motion commands: `story`, `orchestrate`, `tension`, `reprise`, `dialogue`, `ensemble`, `vary`, and `scatter`.
- Added 13 voice kernels bringing the built-in catalog to 33: `analog_brass`, `pulse_bass`, `gated_snare`, `air_choir`, `sub_boom`, `tuned_drop`, `rumble`, `pipe_organ`, `flue_organ`, `grand_piano`, `concert_grand`, `hyper_glass`, and `prism_pluck`.
- Added causal closed-loop acoustic ecologies and 3D mixing: `afterglow` (two-bar sound-to-score feedback with 24-mode `ModalChamber` and self-sampling; AFG-01), `crosstalk` (beat-level competing five-musician band ecology; AFG-02), and `desk` (autonomous 3D STFT spectral mixing desk).
- Added `modular` (71-module self-describing patch bay, durable pause/resume `world` checkpoints), Project Ember (`ember.reservoir`, `ember.partial_network`, multi-horizon `K=8` JEPA, `PerceptualV2` rewards), and `EmberEcology` persistent musical ecologies (CORE-01/02, ADP-01..05, EMBER-01..07, ECO-01..03).
- Added the Living Mathematical Orchestra CLI and libraries (`#![forbid(unsafe_code)]`, zero new deps): `civilization` (CIV-01 persistent musical civilizations), `orchestra` (LM-01 living-math engines and 6-condition ablation suite), library-only Wave-2 math kernels (`frontier/extended_math.rs`), and `unified-graph` (UG-01 typed multirate event & signal graph IR with `CausalDelay` and bit-exact checkpoints).
- Fixed `WassersteinMorphVoice` to cache `last_mass_sum` in `rebuild_plan` and smoothly ramp retired partial slots to zero over the 32-sample control block on `active_count` reduction.
- Fixed `RateConvertRuntime::execute` to latch strictly on `time.beat` / `time.bar` transitions when downsampling to `Beat`/`Bar` and persist `last_latched_index` across checkpoints.

## Genesis 0.1.0

- Added deterministic symbolic composition, editable genre priors, nine voice kernels, bounded track workers, and float WAV, aligned stems, and MIDI exports.
- Added version 1 formats for scores, instrument presets, genre profiles, signal patches, exploratory equations, and research manifests.
- Added typed signal compilation with explicit sample-delay feedback, acoustic analysis, fitted and baked neural waveshapes, and harmonic quality-diversity search.
- Added the opt-in Frontier lab, two-pitch equation evaluation, equation mutation and archive replay, analytical controls, and a matched independent-mutation baseline.
