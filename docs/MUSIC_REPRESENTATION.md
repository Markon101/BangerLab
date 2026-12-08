# Score and genre formats

Schema 1 stores score seed, constant tempo, meter, resolved genre priors,
creativity, tonic, a motif contour, sections, phrases, harmonic regions
and tracks. A note carries start tick, positive duration, MIDI number,
integer cents and velocity. Motion belongs in the note timing, note velocity,
voice configuration, or a future typed control stream. The phrase composers
emit 4/4. The Atlas composers emit mixed meters. All composers use equal temperament. The renderer accepts the validated supported
meters and cent offsets in hand-edited scores. MIDI rounds tuning to a nearest
semitone and reports the number of affected notes. Where same-pitch MIDI
overlaps cannot be represented unambiguously, the file reports trimmed gates.
The float WAV uses the full score tuning and gate.

Schema 2 adds an optional `timing` list of bar-aligned conductor points.
Each point is `{bar, tempo_us, meter}`. The score's top-level `tempo_us` and
`meter` apply from bar 0. Bars must be strictly increasing inside
`1..bars`. Every point must satisfy the same tempo (40–240 BPM) and meter
limits as the opening. Schema 1 scores must have an empty conductor. Tempo is a step
function at each point. Ramps are expressed as one point per bar. Ticks
remain the single musical clock. Harmony, sections and notes are laid out in ticks,
and a bar's tick length follows its meter.

Note duration is independent of onset. Composers may hold a note across
barlines and conductor points. A duration policy can be applied after
composition or before rendering. `--gate-quantum N` rounds each pitched
duration to the nearest multiple of `N` ticks (minimum `N`). `--fixed-gate N`
sets every pitched duration to `N`. Both clip at the score end, and
percussion gates are left unchanged. The two policies are mutually exclusive.
Without either flag, the composer's gates are used as written.

Schema 2 also adds optional per-note pitch glides (`glide_cents` in
`[-2400, 2400]`, `glide_ms` in `[0, 5000]` where `0` glides across the full
note gate) and per-track mixing/automation fields: `reverb` (`[0, 1]` send level
into the shared stereo FDN reverb bus), `drive` (`[0, 1]` asymmetric soft
saturation), and `automation` (`ControlPoint { tick, target, value }` with
`target` in `{tone, motion, gain}`, `value` in `[0, 1]`, non-decreasing ticks
overall, strictly increasing ticks per target, max 4,096 points per track).
Schema 1 scores must keep `reverb == 0.0`, `drive == 0.0`, empty `automation`,
and zero `glide_cents`/`glide_ms`. MIDI exports still use each note's target
`pitch` without emitting pitch-bend or CC lanes. All six Atlas composers emit
schema 2 scores.

Schema 2 also supports track `chorus`, `delay`, and `air` in `[0, 1]` and
`hpf_hz` in `[0, 2000]`. A zero value bypasses the corresponding effect.
The delay uses the opening tempo. The score-level `master_glue` flag enables
the master bus processor and selects the modulated hall when any track sends
to reverb. Schema 1 requires the new track fields to be zero and
`master_glue` to be false. Omitted fields use those defaults.

A genre profile contains BPM and scalar priors in `[0,1]` for darkness,
density, swing, tension, drive, space, and motif recurrence. A blend forms a
positive-weight arithmetic mean of each prior. Absolute weights can be
multiplied by a common constant without changing the intended result.
`--genre-dir` reads editable profiles by ID. Runtime `--root`,
`--creativity`, and `--seed` override their corresponding inputs.
This small profile vocabulary is a starting point for richer compositional
priors, including distributions, tunings, and instrumentation choices.
