# UND-01 · Undertow

## Musical question

Can the length of one lingering note change the arrangement around it?
The goal was a slow, full electronic song in which a recurring melody feels
different the second time. The reference was the listener's description
of long sustained synths and emotional tension. No reference recording,
transcription, external samples, model training or artist similarity metric
entered the experiment.

## How the band decides

A seeded four-note figure has a short inflection, a leap and an open landing.
The landing can last across chord changes. In a break the distant additive
voice can sing just its last two notes. Answers, reflections and compressed
recalls change the spacing between attacks. The independent harmony clock
tries alternative chords against the pitch held over the barline. The
generator rewards a clash while pressure is building and favors a fit on
arrival. One inner voice can continue across changes. The other three
voices release briefly before the next chord.

On beats one and three Undertow checks the written lead target against the
root and upper voices. Only notes at least a quarter long contribute
friction. Form decisions use this symbolic measure. A drum entrance can be
deferred by an unresolved suspension, with a short dip in the main parts.
An earlier unsettled pitch can return as a piano answer. The number of
kicks and friction help decide when the band rests. After a groove, missing
lead notes also increase the demand for rhythm. This lets a quiet bridge
trigger a new entrance.

These are designed rules. A groove lasts at least four bars unless the
ending cuts it short. A second entrance changes the backbeat, with a higher
top voice when available. The last two bars of pieces at least eight bars
long are reserved for the coda. The number and timing of the intervening
arrivals come from the interaction of the parts. This is score feedback
with a hand-authored vocabulary. It cannot hear its own mix.

## Replay

Run from the repository root. Use a fresh destination. The study uses
FFmpeg, Python with NumPy and the locked Rust build.

```sh
cargo build --release --locked --offline
d=/sdcard/Download/BangerLab/Undertow-replay
bash scripts/undertow-study.sh "$d"
python -B scripts/undertow_room.py "$d" "$d/room"
```

The first command below only writes a score and a bar trace. The second
renders a standard BangerLab bundle. The main study uses the same two
operations together via generate.

```sh
b=target/release/bangerlab
"$b" compose --composer undertow --seed 19087 --root D3 --bars 28 \
  --genre ambient:0.70,hyperpop:0.30 --creativity .91 \
  --coupling .85 --sustain .82 --undertow-trace "$d/bar-decisions.json" \
  --out "$d/score.json"
"$b" render "$d/score.json" --out "$d/another-render"
```

- Sustain scales the long note durations and the probability of a two-bar
  harmony. Coupling controls the effect of held notes, their absence and
  harmonic friction. Both take values from 0 to 1. No gate policy is forced.
- At zero coupling the feedback contribution to pressure and fatigue is
  constant, with no pitch-conditioned chord reward, delayed entry or piano
  memory. The score can diverge after any changed decision. The control
  is an alternate composition using the same seed.
- Genre sets tempo and contributes drive. The tonic selects a pitch class
  in a bounded register. Creativity influences reflections and borrowed
  chords. The optional trace records the initial planning decisions before
  any subsequent gate or key edits.
- The Python return takes grains from the rendered lead after a long note
  ends. It spreads pitch-shifted copies across the stereo field. On a
  return it can cut the first long landing into a syncopated hook guided
  by the destination harmony. These effects use the completed arrangement
  for timing. They add to the native master and apply a common peak ceiling
  per take. The base stems, MIDI and native master exclude these additions.
  Set --send or --hook independently from 0 to 2. This study script expects
  the specific constant-tempo 4/4, 48 kHz A and B bundles.

## Listening and revision history

Find the listening set in `/sdcard/Download/BangerLab/Undertow-01/Listening`.
The files 01 and 02 are the MP3 copies of r3/room/A and B, with the
24-bit stereo WAVs beside the original MP3s in r3/room. File 03 plays
seconds 46–65 of Second Wind from rounds two and three, switching at
19 seconds. File 04 compares seconds 50–63 of two mixes, switching at
13 seconds. File 05 is the full alternate. The study directory also holds
bar traces, MIDI, stems, audio and review notes from each round.

The two first-round masters, both second-round masters and both third-round
room mixes were heard in full through stereo MP3 input in successive 25 or
28 s windows. I also heard the second-round room returns (A at 0–26 and
50–75 s, B at 6–31 and 48–70 s), controls (second at 0–24 and 42–67 s,
third at 0–24 and 40–66 s), third-round native returns (A at 48–75 and B
at 41–68 s), fourth-round B at 46–71 s and both comparison reels. The
separate Gemini Neon reviewer reported direct audio input on both first
round pieces, second-round room B and control, both third-round room
mixes and the last comparison. Models can miss or disagree about details.
Human listening preference remains open.

Scores are subjective out of ten. Each pair is my score / Gemini's score.
The first three rounds were unblinded. The tracks were not loudness matched
across versions.

| Piece | Fullness and sustain | Melodic identity | Tension and release | Depth | Form surprise |
|---|---:|---:|---:|---:|---:|
| First A | 8 / 6.5 | 7 / 6 | 6.5 / 5.5 | 5 / 7 | 4.5 / 4.5 |
| First B | 7.5 / 7.5 | 5.5 / 6.5 | 6 / 7 | 5 / 7.5 | 5 / 5 |
| Second B with room | 7.5 / 8 | 6 / 6 | 6 / 5.5 | 7.5 / 8 | 6.5 / 6.5 |
| Second control | 7.5 / 7 | 6.5 / 6.5 | 7.5 / 7.5 | 6 / 6.5 | 5 / 6 |
| Slow Glass, third A | 8.5 / 8.5 | 8 / 8 | 8 / 8.5 | 8 / 8.5 | 6.5 / 7.5 |
| Second Wind, third B | 8 / 7.5 | 7 / 6.5 | 7.5 / 7 | 7.5 / 7 | 6.5 / 6 |

1. The first pair had a warm sustained bed, but the continuous brassy glide
   and repeated attack pattern felt like game music. A's second drum entry
   at 61 s sounded too close to the first. I shortened bends, added a close
   hammer attack, broke phrases into fragments passed to the distant voice
   and changed the backbeat on return. The first trace also missed some held
   pitches behind future events. The corrected lookup searches the active
   interval.
2. The grains added a string-like shimmer. Both reviewers preferred the
   control for pacing. In B the bridge around 39–51 s stalled and the beat
   returned for only one bar. In that trial B also had the extra spatial
   return and the zero-coupling baseline always waited one extra bar.
   The next pass fixed the delay rule, let rests build momentum, preserved
   part of the pulse in the bridge, thinned the low mids and added the
   sliced hook. Gain dips now include the doubled hammer attacks. Earlier
   rounds are historical files. The commands reproduce the third round.
3. Both reviewers preferred A. At 43–54 s the hook becomes a soft distant
   fragment, then the stronger backbeat enters at 55.5 s. The higher reply
   at 66–68 s was easy to pick out. Both songs still share the reedy solo
   sound and two broad waves. B had stronger low end and its 50.4 s
   return now lasted five bars. The cut-up reply blended into the chord
   stack around 56–61 s.
4. An optional pass increases the hook and cuts competing energy from the
   center of the backing in overlapping time and frequency regions. A
   4,096-sample Hann window at 75% overlap measures both signals, with
   tapered limits at 160 and 5,200 Hz. On the order-masked stereo RMS
   comparison I slightly preferred the earlier mix. Gemini preferred
   the alternate. I had already heard the revision in isolation. Keep both.
   The two controls changed together, so this cannot isolate the effect
   of the frequency-selective attenuation.

```sh
python -B scripts/undertow_room.py "$d" "$d/alternate" --only B --carve .78 --hook 1.35
```

## Checks

Both final scores have ten instrument tracks and a shared hall return.
The 48 kHz listening WAVs contain 4,019,175 and 3,510,380 frames including
the six-second tail. Sample peaks were .758 and .828. Both use seven
granular responses. The returning hook uses 14 and 13 cuts respectively.
The longest single inner gate in A is 24.99 seconds. Its lead and B's lead
span up to 3.54 and 3.38 seconds. The score with feedback starts B's two
grooves at zero-based bars 8 and 21. With coupling zero they start at 6
and 19. Compare r3/B/master.wav with r3/control/master.wav to hold the
postprocessing path constant. All bundles passed scripts/verify-bundle.py.
The two B mixes matched on all 3,118,669 frames outside the cuts and one
FFT window of margin. No timing claim or subjective result follows from
these numerical checks.
