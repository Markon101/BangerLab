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

- `music.rs` owns the versioned score, genre blend and `Composer` trait. The phrase composer uses harmonically guided beam search and sectional motif transformations. `ExpressivePhrase` adds per-note gate variation and pad ties on top of it. `music/atlas.rs` holds the Atlas forms (`slingshot`, `nocturne`, `kinetic`, and `monolith`) that emit schema 2 conductor points, pitch glides, transitions, track `drive`, and track automation.
- `dsp.rs` owns prepared voice state (20 voice kernels including `Cascade`, `Reese`, `PunchKick`, `CrispSnare`, `SpectralPad`, and `WavePacket`) and the shared 4-channel Hadamard FDN stereo `Reverb` bus. `render.rs` maps integer ticks into frame-addressed events, evaluates track automation lanes and per-track `drive` saturation, dispatches independent track groups, and reduces track and reverb-return samples in canonical order.
- `graph.rs` validates and executes an independent mono signal patch with typed port signatures, explicit conversion, and causal feedback. It is used through `patch` and `synth --patch`.
- `frontier/` contains opt-in mathematical kernels (`Hopf`, `Polygon`, `FractionalDft`, `Modes`, `RotatingNetwork`, `SpectralCascade`, `WavePacketField`, `SpectralCurve`), a discrete equation representation and register VM, and evaluation, mutation, and audio controls.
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
- [Genesis decision record](decisions/0001-genesis.md) and [Frontier decision record](decisions/0002-frontier.md)
