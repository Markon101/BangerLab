#!/usr/bin/env bash
# Run from the checkout with a release build. Each named output must be fresh.
set -euo pipefail
d=${1:?Usage: bash scripts/second-wind.sh STUDY [sources|scatter|band|controls|audit|package]}
b=target/release/bangerlab
if [[ ${2:-all} == all ]]; then
    mkdir "$d"
fi
mkdir -p "$d"/{metadata,tracks}
meta=$d/metadata
t=$d/tracks
check() {
    python3 -B scripts/verify-bundle.py "$t/$1" > "$meta/$1.verify.json"
    "$b" oracle evaluate "$t/$1/master.wav" > "$meta/$1.oracle.json"
    python3 -c 'import json,sys; a=json.load(open(sys.argv[1])); sys.exit(not (a["technical"]["passed"] and a["stats"]["sample_rate"]==48000))' "$meta/$1.oracle.json"
    echo "Verified $1"
}
sources() {
    "$b" generate --composer kinetic --genre progressive:0.95,hyperpop:0.75 --seed 9137 \
        --bars 64 --root 'C#3' --creativity 0.90 --voice-seed 9923 --rate 48000 \
        --threads 3 --out "$t/01-Kinetic" > "$meta/01.json"
    check 01-Kinetic
    "$b" afterglow --out "$t/02-Prism" --style prism --seed 6203 --voice-seed 4219 \
        --bars 56 --root G3 --listen-coupling 0.94 --weirdness 0.78 --sustain 0.78 \
        --space 0.72 --desk 0.78 --scatter 0.42 --chamber 0.52 --rate 48000 > "$meta/02.json"
    check 02-Prism
    mkdir "$d/relay"
    local r=$d/relay
    python3 -c 'import json,sys; s=json.load(open("presets/composition/prism-relay.json")); s["schema"]=2; json.dump(s,sys.stdout)' > "$r/base.json"
    "$b" vary "$r/base.json" --reply-to ribbon --out "$r/answer.json" > "$r/vary.log"
    "$b" ensemble "$r/answer.json" --lead ribbon --partner orbit-reply --strength 0.75 --out "$r/pair.json" > "$r/ensemble.log"
    "$b" dialogue "$r/pair.json" --lead ribbon --partner answer --density 0.4 --out "$r/dialogue.json" > "$r/dialogue.log"
    "$b" reprise "$r/dialogue.json" --source ribbon --voice formant --gain 0.68 --bridge --out "$r/score.json" > "$r/reprise.log"
    "$b" render "$r/score.json" --threads 3 --rate 48000 --out "$t/03-Relay" > "$meta/03.json"
    check 03-Relay
}
scatter() {
    local name=$1
    shift
    "$b" scatter "$t/$name" --whole-song --arc --out "$t/$name/scatter" "$@" > "$meta/$name.scatter.json"
}
spatial() {
    scatter 01-Kinetic --tracks pilot,common-tones,chime,sparkle --width 1 --speed 2.6 --synth 0.68 --morph 0.78
    scatter 02-Prism --tracks cantor-lead,scavenger-reply,loom-glass --width 0.96 --speed 2.6 --synth 0.60 --morph 0.82
    scatter 03-Relay --tracks ribbon,answer,prism-stabs --width 0.86 --speed 1.2 --synth 0.38 --morph 0.68
}
take() {
    local label=$1
    shift
    "$b" crosstalk --out "$t/$label" --rate 48000 --full-band "$@" > "$meta/$label.json"
    check "$label"
}
glass=(--ensemble glass-quartet --seed 5527 --voice-seed 9913 --bars 48
    --root E3 --weirdness 0.72 --competition 0.96 --listen-coupling 0.94
    --density 0.30 --space 0.90 --desk 0.86 --scatter 0.68 --chamber 0.74
    --living-math 0.90 --partial-motion 1 --conductor 0.85 --reply-gain 3)
band() {
    take 04-Velvet --ensemble velvet-band --seed 2089 --voice-seed 7741 --bars 48 \
        --root C2 --weirdness 0.28 --competition 0.58 --listen-coupling 0.95 \
        --density 0.36 --space 0.94 --desk 0.82 --scatter 0.42 --chamber 0.78 \
        --living-math 0.76 --partial-motion 0.85 --conductor 0.80 --signature-return --reply-gain 2
    take 05-Glass "${glass[@]}" --signature-return
    audit_returns
}
audit_returns() {
    # Check the final score as well as the decisions that scheduled each quote.
    python3 -B - "$t" > "$meta/returns.json" <<'PY'
import json, math, sys
from pathlib import Path

voices = {"spark": "spark-pluck", "glass": "glass-thread", "vox": "vox-lead"}
report = {}
for name in ("04-Velvet", "05-Glass"):
    path = Path(sys.argv[1]) / name
    score = json.loads((path / "score.json").read_text())
    rows = json.loads((path / "band-decisions.json").read_text())["decisions"]
    tracks = {t["name"]: t["notes"] for t in score["tracks"]}
    # The groove engine shifts attacks by at most 18 ms before rounding.
    limit = math.ceil(18000 * 960 / score["tempo_us"])
    events = []
    for q in (r["signature"] for r in rows if "signature" in r):
        first = q["notes"][0][0] // 960
        delta = (q["start_beat"] - first) * 960
        errors = []
        for tick, note in q["notes"]:
            for who, at in [(q["from"], tick), (q["to"], tick + delta)]:
                found = [n["tick"] - at for n in tracks[voices[who]]
                         if abs(n["tick"] - at) <= limit and n["pitch"]["midi"] == note["midi"]
                         and n["duration"] == note["duration"]]
                if len(found) != 1:
                    raise RuntimeError(f"{name} {who} at tick {at} has {len(found)} matches")
                errors.append(found[0])
        if len(errors) != 8:
            raise RuntimeError("Incomplete quote")
        events.append(dict(source_beat=first, target_beat=q["start_beat"], offsets_ticks=errors))
    if not events:
        raise RuntimeError(f"No signature returns in {name}")
    report[name] = events
print(json.dumps(report, indent=2))
PY
}
controls() {
    take Glass-no-return "${glass[@]}" --no-stems
    local fixed=(--ensemble glass-quartet --seed 7319 --bars 16 --root E2 --competition 0.82
        --weirdness 0.28 --density 0.58 --space 0.82 --listen-coupling 0 --conductor 0 --no-stems)
    take Reply-default "${fixed[@]}"
    for gain in 0 4; do
        take "Reply-$gain" "${fixed[@]}" --reply-gain "$gain"
        cmp "$t/Reply-default/score.json" "$t/Reply-$gain/score.json"
        cmp "$t/Reply-default/score.mid" "$t/Reply-$gain/score.mid"
    done
}
package() {
    python3 -B - "$d" "$b" "$@" <<'PY'
import json, re, subprocess, sys, tempfile
from pathlib import Path

root, binary = Path(sys.argv[1]), sys.argv[2]
meta = root / "metadata"
dest = root / "Listening"
dest.mkdir(exist_ok=True)

def measure(path):
    log = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", path,
                          "-af", "ebur128=peak=true:framelog=verbose", "-f", "null", "-"],
                         stderr=subprocess.PIPE, check=True, text=True).stderr.split("Summary:")[-1]
    return [float(re.search(key + r":\s+(-?[\d.]+)", log)[1]) for key in ("I", "Peak")]

def convert(path, *args):
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-n", "-i", path, *args], check=True)

for name in sys.argv[3:] or ("01-Kinetic", "02-Prism", "03-Relay", "04-Velvet", "05-Glass",
             "Glass-no-return", "Reply-default", "Reply-0", "Reply-4"):
    folder = root / "tracks" / name
    src = folder / ("scatter/mix.wav" if name[:2] in ("01", "02", "03") else "master.wav")
    out = dest if name[0].isdigit() else root / "Controls"
    out.mkdir(exist_ok=True)
    flac = out / (name + ".flac")
    level, peak = measure(src)
    gain = min(-18 - level, -1.3 - peak)
    convert(src, "-af", f"volume={gain:.2f}dB", "-sample_fmt", "s32", "-bits_per_raw_sample", "24", flac)
    final = measure(flac)
    expected = json.loads((meta / (name + ".verify.json")).read_text())["frames"]
    with tempfile.TemporaryDirectory(dir=meta) as tmp:
        pcm = Path(tmp) / "decoded.wav"
        convert(flac, "-c:a", "pcm_f32le", pcm)
        data = json.loads(subprocess.check_output([binary, "oracle", "evaluate", pcm]))
    data.update(input_lufs=level, input_dbtp=peak, gain_db=round(gain, 2),
                output_lufs=final[0], output_dbtp=final[1])
    (meta / (name + ".listening.json")).write_text(json.dumps(data, indent=2) + "\n")
    if not (data["technical"]["passed"] and data["stats"]["frames"] == expected
            and data["stats"]["sample_rate"] == 48000 and final[1] <= -1):
        raise RuntimeError(name + " failed playback checks")
    print(name, expected, final, flush=True)

if not sys.argv[3:]:
    titles = ["Kinetic Glides II", "Afterglow Prism II", "Prism Relay – Second Wind",
              "Velvet Subzero II", "Glass Vacuum II"]
    with (root / "Second Wind.m3u8").open("x", encoding="utf-8") as playlist:
        print("#EXTM3U", file=playlist)
        for song, title in zip(sorted(dest.glob("*.flac")), titles, strict=True):
            data = json.loads((meta / (song.stem + ".listening.json")).read_text())
            print(f'#EXTINF:{round(data["stats"]["frames"]/48000)},{title}', file=playlist)
            print(song.relative_to(root).as_posix(), file=playlist)
PY
    if [[ $# -gt 0 ]]; then return; fi
    (cd "$d" && sha256sum Listening/*.flac Controls/*.flac > checksums.sha256 && sha256sum -c checksums.sha256)
}
case ${2:-all} in
    sources) sources ;;
    scatter) spatial ;;
    band) band ;;
    controls) controls ;;
    audit) audit_returns ;;
    package) package "${@:3}" ;;
    all) sources; spatial; band; controls; package ;;
    *) echo "Unknown stage: $2" >&2; exit 2 ;;
esac
