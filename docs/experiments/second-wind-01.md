# SW-01 · Second Wind, part one

On 2026-12-31 we took five arrangements past the one-minute mark, tried
passing a rhythm and its pitches to another player, and isolated the level
of the Wasserstein reply. The starting points were the short returns in
[Wild Musical Combos](../listening/2026-12-30-wild-combos.md), the listening
response to [Prism Relay](prism-relay.md) and the masked extra voice and
uncertain recall in [FB-01](full-band-01.md).

Open **Download/BangerLab/2026-12-31_second-wind/Listening** on Android.
The study root includes a relative `Second Wind.m3u8` playlist. The four
comparison files are in the adjacent **Controls** directory.
Use the FLACs for playback. The float mixes in `tracks` can exceed full scale.

## Listening notes

I heard all five stereo listening files in full via contiguous 128 kbps
MP3 excerpts over multimodal input. I knew their identities. I also
sampled the original source masters before Scatter at 85–102 s in Kinetic,
63–80 s in Prism and 44–61 s in Relay. These observations reflect one
machine listener. Human preference remains open.

| File | What I heard |
|---|---|
| 01-Kinetic.flac | The sliding lead gathers momentum against clipped chords. The long, floating break around 0:58 risks losing it. At about 1:27 the beat comes back and the higher ringing answers around 1:37 give that return a second lift. My first choice for another arrangement pass. |
| 02-Prism.flac | Short metallic answers keep interrupting a much smoother flute-like line. The space around 0:38 makes the beat re-entry feel larger. The final rippling figure comes back so regularly that I wanted the last repeat to change or end sooner. |
| 03-Relay.flac | Orbit has a springy, almost conversational attack. The sudden stops still read clearly. The soft bridge at 0:44 and the buzzing low notes that follow make room for the returning hook. The upper answers get busy late in the track. |
| 04-Velvet.flac | A deep, slow pulse breaks off before the first kick entry. The room hanging in that gap is worth keeping. A short falling answer near 1:09 blends into the string swell. I couldn't confidently connect it to the opening. The pause near 1:24 is more memorable. |
| 05-Glass.flac | The high cries hang above a much rounder bass. The stop near 0:53 sets up a clear exchange. Some upper accents around 1:22–1:30 are piercing. I would leave more space around them. |

### Comparisons with clip order hidden

The selection windows and source notes were known. Clip identities were
shuffled separately for each comparison and revealed after the judgment.
This was exploratory, with one trial apiece.

- **Memory.** I heard the opening of Glass at 1–14 s and then the two master
  WAVs at 52–76 s, via stereo MP3. I picked clip 2 with low confidence for
  its sustained upper answer and preferred its closing exchange. Clip 1
  was Glass-no-return, clip 2 was 05-Glass. I could not identify all three
  quotes. These were native master levels, with 0.1 LU difference. Later
  closed-loop decisions can diverge following the first quote. The first
  decision difference occurred at beat 96. All 636 score notes starting
  before that beat matched exactly.
- **Reply.** At 14.5–27.5 s in the matched FLAC controls I identified clips
  1 and 3 as the repeated default, 2 as boosted and 4 as muted. The order
  was Reply-default, Reply-4, Reply-default, Reply-0. The boosted horn-like
  attacks are easy to hear but take over the piano line. I preferred the
  lighter edge of the default pair. This establishes a useful audible range
  in one arrangement. It leaves the original FB-01 seed and settings as a
  separate question.

I kept the original preset levels. The observations above motivate the
selective emphasis and arrangement changes proposed for part two.

## Implementation and controls

- `scatter --whole-song` processes all bars plus the existing aligned release
  tail in one run. The motion arc uses the musical duration. The new upper
  bound of 10 million frames allows roughly 208 s at 48 kHz and limits
  buffer allocation on the phone. Excerpts retain the four-million-frame
  cap. Explicit bar selection conflicts with whole-song mode.
- `--signature-return` records the first qualifying four attacks per melodic
  player in the first half, after beat planning and before microtiming.
  Attacks span at most four beats with at least two pitches and gates
  contained in a six-beat window. An existing second-half theft can quote
  that player once, at least 16 beats after the last captured attack.
  A pending civilization motif takes priority. The existing spotlight makes
  room, and the receiving player keeps its own instrument. A later silence
  can still interrupt a quote. No checkpoint or score format changes.
- `--reply-gain` scales only the spectral reply, from 0 to 6 with unity by
  default. Zero skips reply creation. It requires nonzero living math.
  Existing automation still gates the voice. In a live band the listener
  hears the result. For the three reply controls we disabled feedback and
  the conductor and used weirdness 0.28 to keep chamber tuning out of the
  score. All three scores and MIDI files matched byte for byte. The default
  and 4× cases emitted 14 replies apiece, muted emitted zero.

## Measurements and replay

The Kinetic, Prism and Relay sources used the release binary from `afaef91`. The new Scatter
pass, band and controls used the working tree for this commit. The replay
script runs every stage with the updated build. Sources and controls use
48 kHz stereo. This is a single run on Termux aarch64 Android with Rust
1.100.1. No performance comparison was attempted.

| Take | Bars | Frames | Gain dB | FLAC dBTP |
|---|---:|---:|---:|---:|
| Kinetic | 64 | 5,778,966 | −4.3 | −5.3 |
| Prism | 56 | 5,407,995 | −4.9 | −4.4 |
| Relay | 64 | 5,138,528 | −4.7 | −4.2 |
| Velvet | 48 | 6,170,554 | −1.7 | −2.7 |
| Glass | 48 | 5,504,606 | −2.7 | −4.3 |
| Glass-no-return | 48 | 5,504,606 | −2.8 | −4.1 |
| Reply-0 | 16 | 2,026,869 | −1.5 | −4.7 |
| Reply-default | 16 | 2,026,869 | −1.5 | −4.5 |
| Reply-4 | 16 | 2,026,869 | −1.9 | −4.4 |

All nine bundles passed `verify-bundle.py`. ORACLE passed on all nine
source masters and all nine decoded FLACs. FFprobe confirmed stereo 24-bit
48 kHz and exact frame counts. Constant gain brought each copy to −18.0 LUFS
at FFmpeg EBU R128 display precision. The unscaled Prism and Relay Scatter
mixes both reached +0.5 dBTP. All nine FLAC checksums verified.

`metadata/returns.json` checks final source and destination score events
against the pre-groove trace. All 20 quoted MIDI pitches and gates matched.
For each attack the allowed deviation is 18 ms rounded up to a tick.
The largest observed absolute offset was 27 ticks. Beats are zero-based.

| Take | From → to | Source beat | Return beat | MIDI |
|---|---|---:|---:|---|
| Velvet | Spark → Vox | 4 | 108 | 65 65 62 62 |
| Velvet | Vox → Spark | 24 | 121 | 48 55 65 60 |
| Glass | Glass → Spark | 17 | 96 | 71 82 66 74 |
| Glass | Vox → Spark | 4 | 116 | 84 84 79 79 |
| Glass | Spark → Vox | 14 | 126 | 70 67 69 66 |

The study took about 4.2 GiB with stems and replays. Use a fresh directory with
room for temporary decoding. The runner uses Bash, Python 3.10+ and FFmpeg.
It retains individual recipes, score edits, decision traces and measurements.

```sh
cargo build --release --locked --offline
target/release/bangerlab --help
base=${BANGERLAB_STUDY_DIR:-/sdcard/Download/BangerLab}
d="$base/$(date +%Y%m%d-%H%M%S)-second-wind"
bash scripts/second-wind.sh "$d"
(cd "$d" && sha256sum -c checksums.sha256)
```

The initial build lacked cached clap sources. `cargo fetch --locked`
restored the dependencies. The debug run passed 49 library tests and was
interrupted during Afterglow to finish the suite in the release profile.
The completed `cargo test --release --locked --offline` run passed 179 tests.
`python3 -B -m unittest discover -s scripts -p 'test_*.py'` passed 13.
Logs are in `metadata/`, including the interrupted run.

Two historical replays tested the unselected paths. Using the FB-01
`A5_replay` command from [the original runner](../../scripts/full-band-study.sh)
produced byte-identical master WAV, score, MIDI and band decisions against
the stored `A5_full_band`. Re-running the original
[09 Kinetic Scatter command](../listening/2026-12-30-wild-combos.md)
on its saved source matched `mix.wav`, `scatter.wav`, `voltage.wav`,
`options.json` and `report.json` byte for byte. The replay directories
are `replay-A5` and `replay-09` in the study. Neither original was modified.

## Part two plan

1. **Arrangement.** Keep these five as references. Compare Kinetic's
   current break with a sparse lead pickup, shorten or vary the last Prism
   repeat and give Relay a new answering melody. Hold voice seeds and mix
   settings fixed. Audition complete versions for momentum and payoff.
2. **Memory.** Prefer a distinctive contour with unequal attack spacing.
   Compare current quotes, no quotes and one repeated quote over a sparser
   backing on Glass and a new Velvet seed. Try the winning approach with
   a read-only civilization motif on Iron Choir. Check source attribution
   against an unrelated phrase and a repeated identity control.
3. **Mathematical replies.** Test a bounded, phrase-local gain envelope
   using previous-beat space and explicit silence gates. Compare muted,
   unity, fixed boost and adaptive replies on the same open-loop score
   before enabling feedback. Include the original FB-01 case. Check that
   listeners can distinguish the voice and still prefer the full mix.

Keep each control independently selectable. Require exact replay, finite
outputs, matching frame boundaries and a separate listening record before
considering any preset changes.
