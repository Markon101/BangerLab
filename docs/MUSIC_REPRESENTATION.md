# Score and genre formats

Schema 1 stores score seed, constant tempo, meter, resolved genre priors,
creativity, tonic, a motif contour, sections, phrases, harmonic regions
and tracks. A note carries start tick, positive duration, MIDI number,
integer cents and velocity. Motion belongs in the note timing, note velocity,
voice configuration, or a future typed control stream. The current composer
emits 4/4 and equal temperament. The renderer accepts the validated supported
meters and cent offsets in hand-edited scores. MIDI rounds tuning to a nearest
semitone and reports the number of affected notes. Where same-pitch MIDI
overlaps cannot be represented unambiguously, the file reports trimmed gates.
The float WAV uses the full score tuning and gate.

A genre profile contains BPM and scalar priors in `[0,1]` for darkness,
density, swing, tension, drive, space, and motif recurrence. A blend forms a
positive-weight arithmetic mean of each prior. Absolute weights can be
multiplied by a common constant without changing the intended result.
`--genre-dir` reads editable profiles by ID. Runtime `--root`,
`--creativity`, and `--seed` override their corresponding inputs.
This small profile vocabulary is a starting point for richer compositional
priors, including distributions, tunings, and instrumentation choices.
