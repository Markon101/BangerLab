# Extension guide

## Voices

Add a `Kind` and factory preset in `dsp.rs`, then implement the associated
state and rendering kernel. Keep per-voice state local, set bounds on memory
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

## Composers and evaluators

Implement the `Composer` trait, return a validated score, and keep seeds keyed
to independent musical responsibilities. Preserve explicit motifs and structure
so recurrence can be audited. Produce a contrasting seed and an ablation for a
claimed improvement. Evaluators can use the symbolic `Score`, streaming
`Sink`, or finalized WAV. State what a metric measures and keep it separate
from the candidate's intended aesthetic.
