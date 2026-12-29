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
`pitch` without emitting pitch-bend or CC lanes. Nine `--composer` modes emit
schema 2 scores (`slingshot`, `nocturne`, `kinetic`, `monolith`, `afterhours`,
`afterhours-legacy`, `colossus`, `undertow`, and `nca`, plus `genome`,
`afterglow`, and `crosstalk`); `phrase` and `phrase-legacy` emit schema 1.

Schema 2 also supports track `chorus`, `delay`, and `air` in `[0, 1]` and
`hpf_hz` in `[0, 2000]`. A zero value bypasses the corresponding effect.
The delay uses the opening tempo. The score-level `master_glue` flag enables
the master bus processor. Schema 1 requires these track fields to be zero,
`master_glue` to be false, and `room` to be absent.

Schema 2 accepts an optional score-level `room` object. Set `mode` to
`standard` for the four-line FDN or `hall` for the modulated eight-line FDN.
The other fields are optional.

| Field | Valid range | Standard default | Hall default |
|---|---|---:|---:|
| `decay_s` | 0.3–6 s nominal RT60 | 2.1 | 3.4 |
| `damping_hz` | 800–16,000 Hz | 4,200 | 5,200 |
| `low_cut_hz` | 20–600 Hz | 160 | 140 |
| `pre_delay_ms` | 0–120 whole milliseconds | 0 | 0 |

The pre-delay shifts the summed reverb send by the nearest whole frame.
Room settings are active when at least one track has a positive `reverb` send.
The damping filter coefficient respects the sample-rate guard in the DSP.
With `room` omitted, the established render uses the stock hall when
`master_glue` is true and the stock standard reverb otherwise. Composers
leave `room` absent by default. Older binaries reject score files containing
the new field.

The `tuned_drop`, `rumble`, `pipe_organ`, `flue_organ`, `grand_piano`, and `concert_grand` instrument kinds
use the existing instrument fields and note format. All are pitched.
`tuned_drop` also triggers ducking at its onset, as `sub_boom` does.
Older binaries require an upgrade to read scores with these kind names.
Only `concert_grand` accepts an optional `piano_model` object. It holds
normalized `hammer_hardness`, `strike_position`, `string_stiffness`,
`unison_spread`, `bridge_coupling`, and `soundboard` controls, each finite
and in `[0, 1]`. Missing values use the factory model. The renderer sums
the track's string voices into one soundboard before track effects.
The `vary` command writes ordinary score files, and reports phrase
recall provenance separately on standard output.

A genre profile contains BPM and scalar priors in `[0,1]` for darkness,
density, swing, tension, drive, space, and motif recurrence. A blend forms a
positive-weight arithmetic mean of each prior. Absolute weights can be
multiplied by a common constant without changing the intended result.
`--genre-dir` reads editable profiles by ID. Runtime `--root`,
`--creativity`, and `--seed` override their corresponding inputs.
This small profile vocabulary is a starting point for richer compositional
priors, including distributions, tunings, and instrumentation choices.
