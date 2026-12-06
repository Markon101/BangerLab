# ML-01 · Multimodal machine listening (Gemini Pro subagent)

A Gemini Pro research subagent listened to 96 kbps stereo MP3 copies of Prism Relay,
Gravity Assist and The Long Parallax. It also received 16 kHz mono WAV excerpts. It got no score,
structure or tempo information and read only the audio files. Its
claims were then checked against the scores. This is a machine critique, kept
separate from the human listener's judgments.

## Validation against score ground truth

Kick-active spans are taken from the score conductor. The listener's reported drum spans are
estimates by ear.

| Track | Score kick spans | Listener drum spans | Score clock | Listener clock |
|---|---|---|---|---|
| Prism Relay | 3.2–43.8, 56.8–93.6 s; peak 25.3, return 69.5 | ~9–44, ~53–92 s; drop 25, drop 2 ~70 | 4/4, 152 BPM | 4/4, “108–115 or 140–160” |
| Gravity Assist | 12.5–52.4, 78.9–99.6 s | ~16–50, ~67–100 s | 7/8→4/4→5/4→4/4→3/4, 105–164 BPM | steady 4/4, ~115 BPM, “no changes” |
| The Long Parallax | 10.0–60.2, 81.2–104.6 s | ~17–50, ~83–100 s | 6/8→5/4→4/4→5/4→4/4→6/8, 49–82 BPM | steady 4/4, ~58–60 BPM, “no changes” |

The listener perceived real audio. Major texture boundaries usually landed within about 2–4 s.
Prism Relay's drop at 0:25, bridge at 0:44 and return at about 1:10 were accurate.
Some boundaries were off by 7–12 s. These were Gravity Assist's return and The Long
Parallax's drum entry and break. **Tempo, meter and tempo-change perception failed.** The listener reported
steady 4/4 for every track and missed the 7/8, 5/4, 6/8 and 3/4 sections and 50+ BPM swings.
It also reported no vocal-like timbre, although both Atlas tracks use the formant voice.
Treat this listener as a coarse critic of form, balance and timbre. Do not use it to measure rhythm.

## Critiques consistent with the engine's known limits

- The Atlas tracks have no fills, risers or crash impacts into section changes. Atlas does not compose any. Prism Relay's hand-authored stops were heard as builds.
- Percussion sounds dry against the pads. The renderer has no reverb, only a short stereo delay.
- Low-mid density, roughly 150–500 Hz, in Gravity Assist pads and The Long Parallax. The engine has no frequency-aware mastering.
- Prism Relay drops are harsh at 2–8 kHz and light on sub-bass.
- Breakdown harmony repeats the main progression. Drop 2 mirrors drop 1, and the final climaxes do not escalate.
- Genre fit: Prism Relay was closest to A. G. Cook/PC Music. Gravity Assist read as synthwave/chiptune pop. The Long Parallax was a strong ambient/cinematic match.
- Ranking: Prism Relay, then The Long Parallax, then Gravity Assist. The human listener rated both Atlas tracks “amazing.”
