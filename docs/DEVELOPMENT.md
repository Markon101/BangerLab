# Extension guide

## Voices

Add a `Kind` variant and factory preset in `crates/bangerlab/src/dsp.rs`, then
implement the associated state and rendering kernel (larger voice families live
in `crates/bangerlab/src/dsp/keyboards.rs`, `crates/bangerlab/src/dsp/flue.rs`,
and `crates/bangerlab/src/dsp/concert.rs`). Register the variant in `KINDS` in
`crates/bangerlab/src/main.rs` so `bangerlab instruments` exposes it, and wire
it into `crates/bangerlab/src/modular/adapters/voice.rs` when exposing it in
the modular catalog. Keep per-voice state local, set bounds on memory
and release time, and return finite stereo samples. If a kernel allocates a
buffer at note start, add its worst active memory to render preflight.
Use `synth --instrument` for isolated audition and test pitch and onset before
placing it in an arrangement. Embed resolved presets into new score files.

## Signal nodes and mathematical operations

For a stable patch node, define a serialized operation and its input and
output domains, validate the parameters against the sample rate, prepare state
once, and execute its buffer operation under caller-controlled chunk sizes.
Use explicit delay edges for new feedback paths. For exploratory equations,
extend the Frontier typed compiler and budget its instructions. Add one
analytic control, plus a candidate stability probe before allowing an operation
in mutation.

## Composers, Evaluators, Datasets, and Analysis

Implement the `Composer` trait, return a validated score, and keep seeds keyed
to independent musical responsibilities. Preserve explicit motifs and structure
so recurrence can be audited. Produce a contrasting seed and an ablation for a
claimed improvement. Evaluators in `oracle.rs` can use the symbolic `Score`,
streaming `Sink`, or finalized WAV; keep stagnation, development, coherence,
and technical validity as separate metrics rather than a single opaque score.
For `foundry.rs` curricula, assign `family_id` cleanly so counterfactual siblings
and evolutionary lineages never leak across splits, and verify `render_recipe`
replay. For `atlas.rs` inverse models, pair every fit with a matched baseline
control and document negative controls. See the [User Guide](../USER_GUIDE.md)
for CLI entry points.
