# Roadmap and research questions

The 64-voice catalog direction starts with conventional instrument families
and clear audition roles. The keyboard, organ, `hyper_glass`, and `prism_pluck`
models bring the built-in count to 33 (71 modular catalog entries). The studies
compare factory voicings, independent random search, and evolutionary search on
playable scores.
[Grand Keys](experiments/grand-keys.md) · [Concert Grand](experiments/concert-grand-01.md)

1. Run matched, loudness-controlled listening on the full arrangements and the finite-chain pair. Evaluate motif recurrence, arrangement dynamics, bass weight, depth, and sustained interest separately.
2. Connect score expression to reusable pitch/gate-aware subgraphs before placing Frontier equations inside multitrack instruments. Compare exact execution with fused render kernels at equal samples and budgets.
3. Run device-placement-stratified baselines and measure per-track load. Compare contiguous groups against weighted scheduling using deterministic ordered reduction. Test one kernel at a time under native Rust and portable flags.
4. Extend Frontier held-out evaluation across registers and durations, with bandwidth, DC, alias and control-envelope checks (`oracle audit-equation` now implements multi-register + $2\times$-oversampled checks; integrating it into `math evolve` selection remains open). Investigate which descriptors predict useful listening distinctions and which rewards favor brittle results.
5. Compare frozen and learned contractive modal couplings against the same nonlinear physical target. Explore 3D aperiodic lattice mode families and define what finite-boundary controls establish.
6. Build cross-run archive snapshots with replayable provenance and blind listening labels (`foundry` datasets + `oracle rate`/`curate` ledgers are live; human rating rounds and cross-run Treblo conditioning evaluations via `oracle compare-conditioning` are next). Add agent proposals as versioned equation or score data, compare against unaided mutation, and record proposed alternatives and failures.
7. Add a shared musical event graph with multiple composition engines, section-relative automation and procedural self-sampling. Verify Linux portability and explore MIDI pitch expression. Extend the bar-aligned conductor (GEN-05) with in-bar ramps and per-track gate policies.
8. Prototype FERAL-free emergent arrangement quirks identified in [REF-01](experiments/reference-01.md) against matched controls: causal gated/chopped delay tails (`graph.rs` → `dsp.rs`), controlled local timbre drift under crisp distant anchors, telescoped motif recalls (`reprise.rs`), and formant/noise seam morphing.
9. Wire and audition the four `frontier/lab_math.rs` research kernels inside live musical engines: timbre-adapted Sethares/Plomp–Levelt tuning inside `band.rs` / `ModalChamber`, 1D Wasserstein spectral portamento morphing between `SpectralCurve`/additive states, `SabraCascade` helicity-coupled stereo turbulence modulation, and `KuramotoEnsemble` phase-entrained rubato & drop snap-back in `crosstalk.rs` — alongside the spatial/theory/frontier experiments cataloged in [Wave Field & Spatial](research/WAVE_FIELD_AND_SPATIAL.md), [Experimental Theory & Synth](research/EXPERIMENTAL_THEORY_AND_SYNTH.md), and [Frontier Math Survey](research/FRONTIER_MATH_SYNTHESIS_SURVEY.md).

See [the autonomous research backlog](research/frontier_math/BACKLOG.md) and [the hybrid conditioning program](research/HYBRID_CONDITIONING.md) for active experiment items.
