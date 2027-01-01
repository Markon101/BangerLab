"""Two score-only variations on the frozen SW-01 takes. Bars are zero-based."""
import json
from pathlib import Path
import sys


def boundaries(score):
    clock = {p["bar"]: p["meter"] for p in score.get("timing", [])}
    meter = score["meter"]
    ticks = [0]
    for bar in range(score["bars"]):
        meter = clock.get(bar, meter)
        ticks.append(ticks[-1] + 3840 * meter[0] // meter[1])
    return ticks


def edit(score, take):
    ticks = boundaries(score)
    tracks = {t["name"]: t["notes"] for t in score["tracks"]}

    def play(track, bar, offset, midi, gate, velocity, bend=0):
        note = dict(tick=ticks[bar] + offset, pitch=dict(midi=midi, cents=0),
                    duration=gate, velocity=velocity)
        if bend:
            note.update(glide_cents=bend, glide_ms=85)
        tracks[track].append(note)

    if take == "01-Kinetic":
        if score["seed"] != 9137 or score["bars"] != 64 or any(
                ticks[b+1] - ticks[b] != 4800 for b in range(40, 45)):
            raise ValueError("expected the SW-01 five-beat break")
        # Leave the long downbeats alone. Let the falling figure answer itself
        # at the end of the intervening quiet bars, a little sooner each time.
        for bar, offset, pitch, gate, vel, bend in [
            (40, 3360, 80, 490, 65, -90), (40, 4080, 73, 595, 71, 0),
            (42, 2640, 78, 690, 72, -120), (42, 3600, 73, 382, 67, 0),
            (42, 4080, 66, 536, 75, 90), (44, 1920, 63, 608, 78, -90),
            (44, 2640, 65, 360, 72, 0), (44, 3240, 72, 755, 81, -190),
        ]:
            play("pilot", bar, offset, pitch, gate, vel, bend)
    elif take == "03-Relay":
        if score["bars"] != 64 or ticks[-1] != 64 * 3840:
            raise ValueError("expected the SW-01 Relay return")
        # Trade the high octave doubling for a lower syncopated answer.
        # Keep ribbon, the formant reprise, both stops and the coda intact.
        line = tracks["answer"]
        line[:] = [n for n in line if not ticks[52] <= n["tick"] < ticks[60]]
        for bar, pitches in [(52, (76, 71, 73)), (54, (78, 74, 71)),
                             (56, (80, 76, 73)), (58, (81, 76, 78))]:
            for i, (offset, gate, vel) in enumerate([(1740, 510, 78), (2460, 263, 67),
                                                    (3000, 775, 82)]):
                play("answer", bar, offset, pitches[i], gate, vel)
            if bar < 58:
                play("answer", bar + 1, 900, pitches[2] + 7, 391, 67)
    else:
        raise ValueError(take)
    for notes in tracks.values():
        notes.sort(key=lambda n: n["tick"])


if __name__ == "__main__":
    prior, output, take = sys.argv[1:]
    score = json.loads((Path(prior) / "tracks" / take / "score.json").read_text())
    edit(score, take)
    with Path(output).open("x") as handle:
        json.dump(score, handle, indent=2)
