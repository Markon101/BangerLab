"""Independent checks and playback index for the SW-02 listening study."""
import hashlib
import json
import math
from pathlib import Path
import subprocess
import sys

SONGS = ("01-Kinetic", "02-Prism", "03-Relay", "04-Velvet", "05-Glass", "06-Iron")
CONTROLS = ("Reply-adaptive", "Reply-gentle", "FB-adaptive", "FB-gentle",
            "Velvet-original", "Velvet-no-return", "Iron-recall", "Glass-gentle")
VOICES = {"spark": "spark-pluck", "glass": "glass-thread", "vox": "vox-lead"}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read(path):
    return json.loads(path.read_text())


def quoted_lines(folder, control):
    score = read(folder / "score.json")
    tracks = {t["name"]: t["notes"] for t in score["tracks"]}
    rows = read(folder / "band-decisions.json")["decisions"]
    events = [r["signature"] for r in rows if "signature" in r]
    require(len(events) == 2 and events[0]["notes"] == events[1]["notes"],
            f"{folder.name} needs two statements of the same line")
    first, second = events
    require(second["start_beat"] >= first["start_beat"] + 16 and
            first["start_beat"] >= score["bars"] * 2 and
            {first["from"], first["to"], second["to"]} == set(VOICES),
            "wrong spacing or owners")
    if folder.name == "06-Iron":
        at = first["recalled_at"]
        require(at < score["bars"] * 2 and rows[at]["recalled_from"] is not None,
                "missing first-half civilization recall")
    # Nominal ticks precede microtiming, bounded to 18 ms with integer rounding.
    tolerance = math.ceil(18000 * 960 / score["tempo_us"])
    errors = []
    start = first["notes"][0][0] // 960
    require(len(first["notes"]) == 4, "expected four notes")
    for tick, event in first["notes"]:
        require(event["track"] == VOICES[first["from"]] and tick < score["bars"] * 1920,
                "invalid source note")
        targets = [(event["track"], tick)]
        targets.extend((VOICES[q["to"]], tick + 960 * (q["start_beat"] - start)) for q in events)
        for track, onset in targets:
            hits = [n["tick"] - onset for n in tracks[track]
                    if n["pitch"]["midi"] == event["midi"] and n["duration"] == event["duration"]
                    and abs(n["tick"] - onset) <= tolerance]
            require(len(hits) == 1, f"{folder.name}: {track} at {onset}, got {hits}")
            errors.extend(hits)
    cutoff = first["start_beat"] * 960
    def prefix(s):
        return [(t["name"], n) for t in s["tracks"] for n in t["notes"] if n["tick"] < cutoff]
    prior = prefix(score)
    require(prefix(read(control / "score.json")) == prior, f"early divergence in {folder.name}")
    return dict(source_beat=start, pitches=[n["midi"] for _, n in first["notes"]],
                gaps=[b[0] - a[0] for a, b in zip(first["notes"], first["notes"][1:])],
                returns=[q["start_beat"] for q in events], provenance=first.get("recalled_at"),
                prefix_notes=len(prior), offsets_ticks=errors)


def audit(root, prior):
    tracks, meta = root / "tracks", root / "metadata"
    info = {}
    hashes = []
    playlist = ["#EXTM3U"]
    for name in SONGS + CONTROLS:
        path = root / ("Listening" if name in SONGS else "Controls") / (name + ".flac")
        fmt = json.loads(subprocess.check_output([
            "ffprobe", "-v", "error", "-show_streams", "-of", "json", path
        ]))["streams"][0]
        data = read(meta / (name + ".listening.json"))
        frames = read(meta / (name + ".verify.json"))["frames"]
        require(fmt["codec_name"] == "flac" and fmt["bits_per_raw_sample"] == "24"
                and fmt["sample_rate"] == "48000" and fmt["channels"] == 2
                and fmt["duration_ts"] == frames == data["stats"]["frames"]
                and data["technical"]["passed"] and data["output_dbtp"] <= -1
                and abs(data["output_lufs"] + 18) <= 0.11, f"invalid export {name}")
        info[name] = dict(frames=frames, gain=data["gain_db"], lufs=data["output_lufs"],
                          peak=data["output_dbtp"])
        rel = path.relative_to(root)
        hashes.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {rel}")
        if name in SONGS:
            playlist.extend([f"#EXTINF:{round(frames / 48000)},{name[3:]}", str(rel)])
        if name.startswith(("Reply-", "FB-")) or name == "Glass-gentle":
            folder = tracks / name
            decisions = read(folder / "band-decisions.json")["decisions"]
            beats = read(folder / "crosstalk-trace.json")["beats"]
            scales = []
            silence_beats = 0
            for row, beat in zip(decisions, beats, strict=True):
                m = row["math"]
                require(row["beat"] == beat["beat"], "trace alignment")
                if beat["regime"] == "vacuum":
                    silence_beats += 1
                    require(m["reply_scale"] == m["replies"] == 0, "reply in silence")
                if m["replies"]:
                    scales.extend([m["reply_scale"]] * m["replies"])
            ceiling = 2 if name.endswith("gentle") else 4
            require(0 < min(scales) < max(scales) <= ceiling, "invalid adaptive range")
            info[name]["reply_scales"] = scales
            info[name]["vacuum_beats"] = silence_beats
            if name.startswith("Reply-"):
                for control in ("Reply-0", "Reply-default", "Reply-4"):
                    for file in ("score.json", "score.mid"):
                        baseline = prior / "tracks" / control / file
                        require(baseline.read_bytes() == (folder / file).read_bytes(),
                                f"open-loop score mismatch in {name}")
    for song, control in [("04-Velvet", tracks / "Velvet-no-return"),
                          ("05-Glass", prior / "tracks" / "Glass-no-return"),
                          ("06-Iron", tracks / "Iron-recall")]:
        info[song]["memory"] = quoted_lines(tracks / song, control)
    for file in ("score.json", "score.mid", "master.wav", "raw.wav", "band-decisions.json"):
        require((tracks / "05-Glass" / file).read_bytes() == (tracks / "replay" / file).read_bytes(),
                f"replay mismatch in {file}")
    for song, changed in zip(SONGS[:3], [
        {"pilot"}, {"cantor-lead", "scavenger-reply", "scavenger-orbit", "loom-glass", "anchor-bass"},
        {"answer"}
    ]):
        old, new = (read(p / "tracks" / song / "score.json") for p in (prior, root))
        modified = set()
        for before, after in zip(old["tracks"], new["tracks"], strict=True):
            if before.pop("notes") != after.pop("notes"):
                modified.add(before["name"])
        require(old == new and modified == changed, f"unexpected edit in {song}")
    (meta / "summary.json").write_text(json.dumps(info, indent=2) + "\n")
    (root / "Second Wind II.m3u8").write_text("\n".join(playlist) + "\n")
    (root / "checksums.sha256").write_text("\n".join(hashes) + "\n")


if __name__ == "__main__":
    audit(Path(sys.argv[1]), Path(sys.argv[2]))
