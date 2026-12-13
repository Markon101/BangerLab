# Orbit replies on Prism Relay

Can a second musician play the gaps without weakening the drop? The player
waits a sixteenth after the last held note, then answers with two or three
notes. The previous melodic interval sets the initial direction in reverse.
Each onset chooses a close chord tone in MIDI 52–88, avoiding immediate
repetition. Long answers turn back on the third note. A rest needs at least
960 ticks after accounting for the section reserve. No random draws are used.

The new track uses Orbit with a left pan and falling velocities. Schema 2 adds
65 ms slides of up to two semitones and changes the projection angle between
attacks. Schema 1 keeps plain notes. Existing tracks are unchanged when
running this operation alone. With other variations, replies come last.

## Replay

Use a fresh output directory. A and B share the same schema 2 copy of the
checked-in score. The original remains schema 1.

```sh
cargo build --release --locked --offline
b=target/release/bangerlab
d=runs/reply-reproduction
mkdir "$d"
python -c 'import json,sys; s=json.load(open("presets/composition/prism-relay.json")); s["schema"]=2; json.dump(s,sys.stdout)' > "$d/A.json"
$b vary "$d/A.json" --reply-to ribbon --reply-reserve 0 --out "$d/B.json"
$b vary "$d/A.json" --reply-to ribbon --out "$d/C.json"
for take in A B C; do
  $b render "$d/$take.json" --no-stems --out "$d/$take"
  python scripts/verify-bundle.py "$d/$take"
done
```

## Listening notes

I compared 96 kbps MP3 excerpts from the stereo masters at 0, 24, 47, 69
and 94 seconds, then listened to the remaining spans of both mixes. This was an unblinded machine listening pass. In B the
little upward scoops in the opening offer a nice contrast to the sustained
lead. At 24 and 69 seconds a high, whistle-like figure occupies the pause
before the bass returns. I preferred A's abrupt re-entry. B also answers
the closing chord when I wanted the chord to decay on its own. These
observations motivated the default 1,920-tick reserve. The reserve limits
note gates. Release tails and sends can still ring across a boundary.

I listened through C in four consecutive MP3 segments. With 44 reply notes
instead of 64, C keeps the opening interplay, brings back both sharp bass
entrances and lets the final chord settle. I prefer C. During the loudest
passages I find the replies much harder to pick out. A useful next experiment
would compare Orbit with a shorter, more percussive answering voice at matched
level, especially under the existing high countermelody around 82–94 s.
Human preference is pending.

## Technical checks

All three 48 kHz stereo exports have 5,138,528 frames and passed the
independent bundle checker without stems. B's raw WAV, master WAV and MIDI
matched byte for byte between 2 workers with 8,192-frame slabs and 1 worker
with 517-frame slabs. The lane cursor test compares float bits against
random access across repeated frame positions and varying slab starts.
No device speed measurements were collected.

An initial zero-reserve replay shortened some notes where rests crossed
section boundaries. Zero now disables the boundary restriction entirely.
Both B and C score JSON files matched the original study outputs byte for
byte after the fix.
