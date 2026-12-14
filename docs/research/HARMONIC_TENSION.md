# Harmonic tension and delayed resolution

Research log, 2026-12-14. See [TEN-01](../experiments/tension-01.md)
for the recorded listening experiment. The question was whether a small,
auditable change in pitch and timing could make the return of an established
theme feel more consequential while keeping its notes intact.

## Source audit

This is a focused survey. I searched for quantitative tonal tension, recent
controllable symbolic generation, mathematical models of dissonance,
instrument synthesis and evaluation of generated music. The entries below
distinguish paper findings from the engineering choices made here. ArXiv
links identify preprints. I did not reproduce the authors' training,
listening studies or reported performance.

### Tonal geometry and search

- Herremans and Chew, [Tension ribbons](https://zenodo.org/records/923909)
  (2016, abstract). Their Spiral Array framework distinguishes spread,
  movement and distance to a tonal reference. That distinction matters when
  a chord changes underneath a sustained note. Here the reference is the
  written chord at each onset. Movement is a separate cost. This study
  does not estimate global tonal strain or compute a Spiral Array.
- [Explicit Tonal Tension Conditioning via Dual-Level Beam Search for
  Symbolic Music Generation](https://arxiv.org/abs/2511.19342) (2025,
  [methods](https://arxiv.org/pdf/2511.19342), pp. 3–7). The authors use
  Fourier-derived tonal interval vectors and separate local generation
  from matching tension at bar scale. TEN-01 uses a much smaller state
  space, allowing an exact path search with no learned probability model.
  The frequency-five geometry below is a design choice. It does not
  reproduce the paper's six-component representation or fitted weights.
- [Harmonic Representations in Symbolic Music Transformers are Localized
  and Controllable](https://arxiv.org/abs/2610.15957) (October 2026,
  abstract). Their Aria/Bach case study intervenes on harmonic decisions
  near cadences, including deceptive and minor resolutions. This motivated
  testing a localized arrival without regenerating the song. TEN-01
  postpones a note's landing over the existing chord. It does not replace
  the cadence or claim the same effect as latent steering.

### Acoustics and mathematical limits

- [Musical consonance, theory and evidence on auditory
  roughness](https://arxiv.org/abs/2510.14159) (2025, abstract). The
  review examines roughness, harmonicity and learned preferences, and
  critiques circular definitions and dependent measurements. A score
  selected by a low objective value cannot validate that objective as a
  model of emotion. We therefore separate optimality checks from listening.
- [Dissonance Spectrum](https://arxiv.org/abs/2608.25621) (August 2026,
  [methods](https://arxiv.org/pdf/2608.25621)). It applies a rational
  pitch-relation kernel to pairs of spectral components and retains
  frequency localization. The authors report stronger agreement on basic
  interval tests than on varied voicings. Two instruments playing one
  pitch class can have different partials. Our score calculation cannot
  infer those interactions. A future test could compare matched organ and
  piano realizations against a separately implemented spectral measure.

### Generative music and synthesis

- [YuE2](https://arxiv.org/abs/2609.33757) (September 2026, abstract)
  uses an explicit symbolic plan before semantic tokens and audio. A
  useful control here is to archive the exact notes independently of the
  renderer so a listener can trace what changed.
- [P-MUSE](https://arxiv.org/abs/2608.01920) (December 2026 revision,
  abstract) studies instrumental synthesis and editing with optional
  aligned prompt MIDI. The transferable question is how to isolate an
  edit from its context. Here the new voice is appended and existing
  events retain their indices. No reference recording or weights are needed.
- [LiveSynth](https://arxiv.org/abs/2610.13054) (October 2026, abstract)
  uses MIDI and time-varying timbre conditioning in streaming synthesis.
  For this first experiment timbre stays fixed so register and interval
  changes can be heard without an added filter sweep. A future factorial
  test could vary tone at fixed pitches and then pitches at fixed tone.

### Evaluation

- [Benchmarking Music Generation Models and Metrics via Human Preference
  Studies](https://arxiv.org/abs/2506.19085) (2025, abstract) compares
  automatic measures with pairwise human preferences. It motivates a
  matched chord-tone control in addition to the original mix.
- [Evaluating the Evaluation of Music Generation Models with Generative
  Psychometrics](https://arxiv.org/abs/2611.21809) (November 2026,
  abstract) examines stability and redundancy of subjective evaluation
  items. For this study judge the buildup, resolution timing and clarity
  of the returning theme separately. A preference for one does not imply
  the others improved.

Search leads with insufficient access were excluded from the derivation.
The [OpenReview PDF](https://openreview.net/pdf?id=A5OnFNe23x) presented a
browser challenge. The [elementary spectrum article](https://doi.org/10.1080/17459737.2026.2628778)
and [tonal interval space repository record](https://repositorio.inesctec.pt/items/228de2c7-59c1-4919-beeb-64ac2fcb683d)
did not expose usable full text in this session. The
[makam study](https://doi.org/10.5334/tismir.353) surfaced in search.
Its tuning and melodic assumptions deserve a dedicated test before
transfer to this twelve-class Western score model.

## Local math audit

The [Frontier studies](mathematical_synthesis/README.md) manipulate
oscillators, resonator graphs, transforms and energy. They address how a
voice sounds. The [research ledger](frontier_math/LEDGER.md) and
[backlog](frontier_math/BACKLOG.md) also suggest lattice rhythms, spectral
voices and shared ensemble trajectories. The useful abstraction here is
finite Fourier geometry on twelve pitch classes. Fractional transforms,
fluid analogies, theta series and the equation VM add no necessary state
to this six-onset selection problem. No equation candidate was introduced.
This review concerns applicability and does not independently validate
the ledger's mathematical claims. GENESIS-AGENTS-01 remains open because
a separately scored voice is only one player.

Phrase search in `music.rs` already penalizes non-chord tones, chromatic
motion and large leaps. Dialogue fits counterpoint to written voicings.
Reprise transposes a contour as a unit. Ensemble adjusts velocities. This
experiment asks for a planned departure and return with a measurable delay.
Those other paths and their defaults remain unchanged.

## Derivation and controls

For each onset construct C from the declared root and distinct pitch
classes of the four written chord notes. For candidate pitch p use
z(p) = exp(2πi·5p/12). Using 7 instead of 5 gives the conjugate on integer
pitch classes, so both traverse the same circle of fifths up to direction.
For any c in C,

    |z(p) − z(c)|² / 4 = sin²(5π(p−c)/12).

This gives seven distinct values by reflection. A fixed lookup table
avoids per-candidate trigonometry. Define distance as zero for members
of C. Otherwise use

    d = 0.25 + 0.50 mean_c sin²(5π(p−c)/12) + 0.25 I(semitone neighbor).

The last term fires once if any class is one semitone away modulo 12.
The mean is bounded by one. The score is transposition invariant and
ignores octave except for the separate voice-leading and register costs.
The weights are hand-set hypotheses. A major seventh and a minor second
share the neighbor flag. A written chord member costs zero even if it
forms a close cluster. This is harmonic fit, not acoustic roughness.

For six target values g = amount × (0, .25, .55, .85, 1, 0), minimize

    Σ [12(d_i − g_i)² + .002(p_i − 70)²]
    + Σ [ .035(p_i − p_previous)² + .16 I(repeat) ].

Each pitch is MIDI 60 through 79. Zero targets require chord membership.
Moves are at most five semitones, the final move at most two. At amount
0.5 or higher the arrival must be outside the chord and must move one or
two semitones into the resolution chord. Below that threshold the approach
can be entirely consonant. The control at zero uses the same timing and
velocities. The unmodified input is the separate no-layer control.

The optimal prefix ending at p needs only the previous pitch. For each
candidate add its local cost to the minimum over feasible predecessor costs
plus movement cost. Backtrack from the least costly endpoint. Complexity
is O(6 × 20²) per eligible boundary with 6 × 20 predecessor indices.
Ascending iteration resolves exact ties. No sampling or trained parameters
are involved. The Python verifier enumerates every feasible sequence with
direct sine calculations. It tests the optimizer, not listener response.
