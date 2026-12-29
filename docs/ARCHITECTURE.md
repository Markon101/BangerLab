# Architecture

```mermaid
flowchart LR
  G[Genre profiles] --> C[Composer trait]
  C --> S[Score and embedded instruments]
  S --> R[Track workers, drive and ordered mixer]
  R --> O[Float WAV and aligned stems]
  S --> M[MIDI]
  P[Typed patch] --> X[Compiled block runner] --> W[Audition WAV]
  Q[Typed equation] --> F[Frontier VM and evaluator]
  F --> A[Lineage and niche archive]
  F --> W
  O --> OR[ORACLE eval, audit and curation]
  S --> OR
  S --> AT[ATLAS topology]
  O --> AT
  C --> FD[FOUNDRY recipes and counterfactuals]
  F --> FD
  FD --> OR
```

- `band.rs` implements the beat-level competing `BandEcology` and non-template emergent form engine for [Crosstalk](experiments/crosstalk-01.md) (`AFG-02`): five stateful live musicians (`Vox`, `Glass`, `Spark`, `Floor`, `Pulse` across 14 typed score tracks) plus sparse `Ghost` triggers, ingesting causal `BeatObservation` readouts on every beat to evolve `tension`, `fatigue`, `novelty_debt`, per-musician `hunger`/`stamina`, six emergent `GrooveRegime` states (with 2-beat silent `Vacuum` drops, ensemble-specific turnarounds, 16-beat pre-coda guard, and late-act `climax_bloom`), contour-driven hooks (`build_singable_hook`) with `TheftSpotlight` cross-instrument motif theft, off-grid harmonic pivots, and strict deterministic prior isolation when `--listen-coupling 0`.
- `crosstalk.rs` implements the live beat-by-beat audio-to-score runner (`bangerlab crosstalk`) across four ensemble worlds (`velvet-band`, `neon-bounce`, `iron-choir`, `glass-quartet`), advancing persistent sample-accurate `LiveTrackEngine` voices, the shared 24-mode `ModalChamber` (`15-chamber.wav`), streaming `BeatListener`, and silky causal `Ghost` resynthesis (`16-ghost.wav`, `source_end <= beat_start`) before routing all 16 aligned stems through the 3D autonomous spectral mixing desk and exporting `verify-bundle.py`-compliant bundles (`16` stems, `15` MIDI tracks, `crosstalk-trace.json`).
- `afterglow.rs` implements [Afterglow](experiments/afterglow-01.md) (`bangerlab afterglow`), composing and synthesizing in strictly causal two-bar epochs where real FFT tail discoveries from live voices and `ModalChamber` steer subsequent reharmonization, replies, and causal Act IV self-sampled hook resynthesis, alongside a matched `--listen-coupling 0` control.
- `desk.rs` implements the native 3D acoustic world, 24-mode sympathetic `ModalChamber`, 8,192-sample FFT tail listener, strictly causal streaming `BeatListener` (rolling 4,096-sample mix and chamber ring buffers, pre-planned 4,096-point forward FFT, Parseval-calibrated band RMS, half-wave spectral flux, midrange `space_openness`, and excluded-fundamental chamber peak detection for [Crosstalk](experiments/crosstalk-01.md)), and autonomous 2,048-sample STFT spectral mixing desk (`bangerlab desk`), reading full bundle stem manifests (`manifest.json`), applying Mid-only dynamic unmasking (`side_carve = 0.0`), transient low-mid ducking, Woodworth binaural ITD/ILD, early reflections, and causal azimuth repulsion while grounding sub-bass mono correlation.
- `sampler.rs` implements the strictly causal native Rust self-sampling engine (`source_end <= dest_start`), rendering tempo- and meter-independent stereo granular shimmer clouds and expressive pitch-shifted hook resynthesis.
- `scatter.rs` reads a score and aligned stereo stems from an existing render bundle, then exports independently moving harmonic contributions, an optional additive voice and a raw mix. See [Sugar Circuit](experiments/parallax-03.md).
- `music.rs` owns the versioned score, genre blend and `Composer` trait. The phrase composer uses harmonically guided beam search and sectional motif transformations. `ExpressivePhrase` adds per-note gate variation and pad ties. `music/atlas.rs` holds six Atlas forms (`slingshot`, `nocturne`, `kinetic`, `monolith`, `afterhours`, and `colossus`) that emit schema 2 scores.
- `dsp.rs` owns 33 prepared voice kernels (including `hyper_glass` and `prism_pluck`), track effects, the four-line standard reverb, the modulated eight-line hall reverb, and the stereo master glue processor. `dsp/keyboards.rs` contains the pipe-organ ranks and the note-local piano strings. `dsp/concert.rs` models the concert-grand strings and provides the shared per-track soundboard. `dsp/flue.rs` implements the separate jet-driven organ with a note-local wind supply and bounded delay buffers. `render.rs` maps integer ticks into frame-addressed events, evaluates automation, dispatches independent track groups, and reduces track and reverb-return samples in canonical order. The score's optional room settings configure the shared send bus and its pre-delay independently of master glue.
- `music/variation.rs` applies musical memory and long-bass edits to a composed score, independently of the renderer. The `vary` command writes an ordinary score and reports the source and destination of each recall.
- `music/undertow.rs` implements [Undertow](experiments/undertow-01.md). The planner reads held pitches and rests, scores new chords and controls the rhythm section. It emits a schema 2 score and optional decision trace. `scripts/undertow_room.py` builds a stereo return from a rendered lead stem.
- `music/nca.rs` implements a composer that carries a small neural cellular automaton across bars. The same rollout handles warmup, cached and streamed song updates, and diagnostic traces. The lead can read the last state of a bar or the state at each note's step. Its output uses the existing symbolic score and renderer.
- `composer_evo.rs` defines hierarchical composer genotypes, structural mutation and crossover, and four independent objective archives. The `genome` commands compose and render genotypes through the same score and export paths as the hand-written composers.
- `graph.rs` validates and executes an independent mono signal patch with typed port signatures, explicit conversion, and causal feedback. It is used through `patch` and `synth --patch`.
- `modular/` (`contract.rs`, `library.rs`, `adapters/{voice,frontier,effects}.rs`, `ember/{mod,reservoir,network,predictor,controller,perception,evolution,study,ecology}.rs`, `graph.rs`, `harness.rs`, `presets.rs`) implements the **Core v1/v2 + Universal Patch Bay + Project Ember + Persistent Musical Ecology** extensible modular runtime (`RUNTIME_VERSION = 2`): **71** self-describing modules (23 foundational + 33 polyphonic `voice.<kind>` + 4 `frontier.*` + 9 `fx.*`/`stereo.*` + `ember.reservoir` & `ember.partial_network`) with typed `Audio`/`Control`/`Trigger` ports, semantic `PortRole` metadata, `ObservationSpec` readouts, absolute-frame `UpdateClock` scheduling, JSON graph compilation, role-aware `auto-wire`, explicit causal feedback delays, persistent controller worlds (`bangerlab modular world ...`), the separated 3-layer **Project Ember** ecosystem (`bangerlab modular ember study`: coupled energy reservoirs, implicit-midpoint 64-partial Laplacian resonator network, multi-horizon `K`-step BPTT VICReg `TinyJepaPredictor` + 6 benchmark arms, bounded discrete MPC controller, streaming perceptual reward evaluator `PerceptualV2`, counterfactual learning-progress evolution, MAP-Elites archive, equal-budget random control, and blinded loudness-matched listening copies), and **Phase 3 Persistent Musical Ecology** (`bangerlab modular ember ecology {create, perform, branch, status, compare, study}`: separated fast state / slow time-shifted relational edge plasticity / anchor-regularized JEPA adaptation with rollback guard, bit-exact atomic checkpoints, idempotent `history.jsonl`, and 7-arm musical history verification).
- `frontier/` contains opt-in mathematical kernels (`Hopf`, `Polygon`, `FractionalDft`, `Modes`, `RotatingNetwork`, `SpectralCascade`, `WavePacketField`, `SpectralCurve`), the library-only `frontier/lab_math.rs` research prototypes (`sethares_dissonance` / `dissonance_curve` / `find_local_consonance_minima`, 1D Wasserstein spectral transport `wasserstein_morph_1d` / `wasserstein_distance_1d`, 16-shell helical `SabraCascade`, and `KuramotoEnsemble` coupled-oscillator entrainment), a discrete equation representation and register VM, and evaluation, mutation, and audio controls.
- `oracle.rs` provides automated technical/spectral WAV evaluation (`AudioEvaluation`), symbolic score metrics including stagnation/development/coherence (`ScoreEvaluation`), held-out multi-register + $2\times$-oversampled equation audits (`audit_equation`), conditioning-survival comparisons (`compare_conditioning`), and minimal-friction human preference modeling + Bayesian Ridge active curation (`PreferenceLedger`, `curate`).
- `foundry.rs` generates provenance-tracked synthetic, counterfactual, equation, and conditioning curricula (`Primitives`, `Counterfactual`, `Equations`, `Conditioning`) with leakage-free family-grouped splits and deterministic recipe replay.
- `atlas.rs` provides comparative computational musicology: inverse `SpectralCurve` parameter recovery (`invert_spectrum`) and symbolic pitch-class graph Laplacian topology (`analyze_topology`).
- `export.rs` handles float WAV and MIDI. `analysis.rs` streams PCM/float WAV through validity, energy and FFT measures. `evolve.rs` implements the separate additive genome archive.

The offline renderer uses bounded, reusable slabs, immutable per-score neural
tables, and one worker layer. Workers own track state. The mixer consumes all
stems in score order even when their workers finish out of order. Fixed-width
lanes, direct enum operations and explicit ring buffers establish measurable
baselines for graph and instrument hot paths. Waveguide voices allocate their
excitation ring at note onset.

The signal patch and the Frontier equation VM are separate until a shared
intermediate representation can preserve both their rate and unit semantics.
Servoing arbitrary experimental equations through every stock voice would
obscure baseline performance and attribution. A future patch-to-voice adapter
will need pitch/control inputs, held gates, per-voice instance lifetimes, and
comparable resource accounting.

## Specifications and extension guides

- [User guide](../USER_GUIDE.md), [numerical policy](NUMERICAL_POLICY.md), [signal graph](GRAPH_SPECIFICATION.md), and [symbolic score](MUSIC_REPRESENTATION.md)
- [New voices, composers, graph nodes and evaluators](DEVELOPMENT.md)
- [Neural architecture](NEURAL_ARCHITECTURE.md) and [experiment protocol](EXPERIMENT_PROTOCOL.md)
- [Frontier math ledger](research/frontier_math/LEDGER.md), [research backlog](research/frontier_math/BACKLOG.md), and [hybrid conditioning](research/HYBRID_CONDITIONING.md)
- [Wave field & spatial acoustics](research/WAVE_FIELD_AND_SPATIAL.md), [experimental theory & synth](research/EXPERIMENTAL_THEORY_AND_SYNTH.md), and [frontier math synthesis survey](research/FRONTIER_MATH_SYNTHESIS_SURVEY.md)
- [Genesis decision record](decisions/0001-genesis.md) and [Frontier decision record](decisions/0002-frontier.md)
