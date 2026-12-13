# ENS-01 · Trading attention on Prism Relay

The [Orbit reply](orbit-reply.md) study added a second line. Here every
version has those same notes. Only their velocities can change. The lead is
always ribbon. Each player reads the original score so processing order
does not feed changes back into the decisions.

At each onset, compare the target pitch, including cents, with the closest
held pitch of each featured player. Influence falls linearly to zero at an
octave. It is strongest within 120 ticks of that player's latest attack,
then drops to 65%. Each extra held pitch adds 12% weight up to three extra
pitches, with final influence capped at one. An overlapping unison counts
once until the longest gate ends. The backing follows whichever featured
player has more influence. Percussion, dedicated bass voices, swells and
risers stay intact. Other backing notes below MIDI 48 stay intact too.

## Replay

Run from the repository root using a fresh directory.

```sh
set -e
cargo build --release --locked --offline
b=target/release/bangerlab
d=runs/ensemble-reproduction
mkdir -p "$d"
python -c 'import json,sys; s=json.load(open("presets/composition/prism-relay.json")); s["schema"]=2; json.dump(s,sys.stdout)' > "$d/base.json"
$b vary "$d/base.json" --reply-to ribbon --out "$d/source.json"
for take in 'A orbit-reply 0' 'B orbit-reply 0.75' 'C orbit-reply 1' 'D answer 0.75' 'E prism-stabs 0.75'; do
  set -- $take
  $b ensemble "$d/source.json" --lead ribbon --partner "$2" --strength "$3" --out "$d/$1.json"
  $b render "$d/$1.json" --out "$d/$1" --no-stems
  python scripts/verify-bundle.py "$d/$1"
done
```

## Listening

I compared stereo 96 kbps MP3 excerpts through audio input, unblinded.
For A/B/C I sampled 0–14, 43–57 and 80–94 seconds. B brings the sliding
replies forward in the opening and bridge without losing the space before
the bass enters. I could not reliably favor C over B in the busy return.
For A/D/E I compared 25–40 and 68–83 seconds. D emphasizes the high
three-note figures. E gives the offbeat chords a more uneven bounce.
I prefer B for following the tune and E for hearing the rhythm change.
These are machine listening impressions. Human preference is open.

## Controls and limits

All five stereo bundles passed independent verification at 48 kHz with
5,138,528 frames each, without stems. A's master matched the prior Orbit
C master byte for byte. B raised all 44 reply velocities and softened 252
backing notes. Its raw WAV, master and MIDI matched exactly across two
workers with 8,192-frame slabs and one worker with 517-frame slabs.
D raised 32 partner notes and softened none, so it did not demonstrate
both directions. E softened 211 partner notes and raised 184. Note counts
describe the edits and cannot establish audibility.
