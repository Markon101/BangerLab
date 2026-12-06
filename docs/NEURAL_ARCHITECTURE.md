# Neural architecture

The Genesis lead has 28 fixed, seeded tanh units. Inputs are sine and cosine
phase, a continuous timbre control, phase–control interactions, and a bias.
A 29-parameter readout is fitted with ridge regression against 640 procedural
targets. A disjoint 497-row phase and control grid is held out. The renderer
truncates the fitted spectra by pitch and bakes seven control slices per pitch
band. The immutable bank is shared across workers. The audio-rate voice
interpolates in phase and timbre with two detuned phasors.

Use `bangerlab experiment neural` for fitted, zero-readout, and fundamental-only
controls, plus live-to-baked error at A2. This is a synthetic-target fit
and an interactive waveshape generator. Models replay from seed and engine
version. Model checkpoint import, audio-derived targets, training recurrent
networks and scheduled live production inference remain open.

The Frontier rotating network is a separate seeded experiment. Its tanh
network chooses angles for orthogonal state rotations, so damping controls
unforced norm decay even when the couplings depend on the state. Its initial
weights are random. See the [research notes](research/mathematical_synthesis/README.md).
