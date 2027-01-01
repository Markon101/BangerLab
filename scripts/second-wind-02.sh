#!/usr/bin/env bash
# From the repository root. Input studies stay read-only. Choose a fresh destination.
set -euo pipefail
d=${1:?Usage: bash scripts/second-wind-02.sh NEW_STUDY [stage]}
d=$(realpath -m "$d")
parent=${BANGERLAB_STUDY_DIR:-/sdcard/Download/BangerLab}
prior=${SW01_DIR:-"$parent/2026-12-31_second-wind"}
fb=${FB01_DIR:-"$parent/2026-12-30_full-band-study"}
b=target/release/bangerlab
t=$d/tracks
m=$d/metadata
if [[ ${2:-all} == all ]]; then
    mkdir "$d"
    mkdir "$t" "$m" "$d/edits"
fi
verify() {
    python3 -B scripts/verify-bundle.py "$t/$1" > "$m/$1.verify.json"
    "$b" oracle evaluate "$t/$1/master.wav" > "$m/$1.oracle.json"
    python3 -c 'import sys,json; a=json.load(open(sys.argv[1])); sys.exit(not a["technical"]["passed"] or a["stats"]["sample_rate"]!=48000)' "$m/$1.oracle.json"
    echo "Verified $1"
}
finish_song() {
    local name=$1
    verify "$name"
    python3 - "$b" "$prior/tracks/$name/scatter/options.json" "$t/$name" <<'PY'
import json, subprocess, sys
binary, options, path = sys.argv[1:]
x = json.load(open(options))
args = [binary, "scatter", path, "--whole-song", "--arc", "--tracks", ",".join(x["tracks"])]
for param in ("width", "speed", "morph", "synth"):
    args.extend(["--"+param, str(x[param])])
subprocess.run(args + ["--out", path+"/scatter"], check=True)
PY
    cmp "$prior/tracks/$name/scatter/options.json" "$t/$name/scatter/options.json"
    bash scripts/second-wind.sh "$d" package "$name"
}
scores() {
    for name in 01-Kinetic 03-Relay; do
        python3 -B scripts/second_wind_edits.py "$prior" "$d/edits/$name.json" "$name"
        "$b" render "$d/edits/$name.json" --rate 48000 --threads 3 --out "$t/$name" > "$m/$name.json"
        finish_song "$name"
    done
}
prism() {
    "$b" afterglow --out "$t/02-Prism" --style prism --seed 6203 --voice-seed 4219 \
        --bars 56 --root G3 --listen-coupling 0.94 --weirdness 0.78 --sustain 0.78 \
        --space 0.72 --desk 0.78 --scatter 0.42 --chamber 0.52 --rate 48000 --coda-answer > "$m/02-Prism.json"
    finish_song 02-Prism
}
band_take() {
    local name=$1
    shift
    "$b" crosstalk --rate 48000 --full-band --no-stems --out "$t/$name" "$@" > "$m/$name.json"
    verify "$name"
    bash scripts/second-wind.sh "$d" package "$name"
}
fixed=(--ensemble glass-quartet --seed 7319 --bars 16 --root E2 --competition 0.82
    --weirdness 0.28 --density 0.58 --space 0.82 --listen-coupling 0 --conductor 0)
open_loop() {
    band_take Reply-adaptive "${fixed[@]}" --adaptive-reply --reply-gain 4
    for name in Reply-0 Reply-default Reply-4; do
        for f in score.json score.mid; do
            cmp "$prior/tracks/$name/$f" "$t/Reply-adaptive/$f"
        done
    done
}
closed_loop() {
    local name=${1:-FB-adaptive} ceiling=${2:-4}
    band_take "$name" --ensemble glass-quartet --seed 7319 --bars 24 --root E2 \
        --competition 0.82 --weirdness 0.52 --density 0.58 --space 0.82 --listen-coupling 0.92 \
        --adaptive-reply --reply-gain "$ceiling"
}
gentle() {
    band_take Reply-gentle "${fixed[@]}" --adaptive-reply --reply-gain 2
    cmp "$prior/tracks/Reply-default/score.json" "$t/Reply-gentle/score.json"
    cmp "$prior/tracks/Reply-default/score.mid" "$t/Reply-gentle/score.mid"
    closed_loop FB-gentle 2
}
glass=(--ensemble glass-quartet --seed 5527 --voice-seed 9913 --bars 48
    --root E3 --weirdness 0.72 --competition 0.96 --listen-coupling 0.94
    --density 0.30 --space 0.90 --desk 0.86 --scatter 0.68 --chamber 0.74
    --living-math 0.90 --partial-motion 1 --conductor 0.85)
velvet=(--ensemble velvet-band --seed 2093 --voice-seed 7741 --bars 40
    --root C2 --weirdness 0.28 --competition 0.58 --listen-coupling 0.95
    --density 0.36 --space 0.94 --desk 0.82 --scatter 0.42 --chamber 0.78
    --living-math 0.76 --partial-motion 0.85 --conductor 0.80 --reply-gain 2)
combined() {
    # Same Glass score inputs, now let the band react to the quieter replies.
    band_take Glass-gentle "${glass[@]}" --signature-refrain --adaptive-reply --reply-gain 2
}
memory() {
    band_take 05-Glass "${glass[@]}" --signature-refrain --reply-gain 3
    band_take 04-Velvet "${velvet[@]}" --signature-refrain
    band_take Velvet-original "${velvet[@]}" --signature-return
    band_take Velvet-no-return "${velvet[@]}"
}
iron() {
    local civ=$fb/civ_source
    local opts=(--ensemble iron-choir --seed 3141 --bars 32 --recall-from "$civ")
    (cd "$civ" && sha256sum civilization.json chronicle.jsonl ember/ecology.json ember/history.jsonl) > "$m/civ.sha256"
    band_take 06-Iron "${opts[@]}" --signature-refrain
    band_take Iron-recall "${opts[@]}"
    (cd "$civ" && sha256sum -c "$m/civ.sha256")
}
replay() {
    "$b" crosstalk --rate 48000 --full-band --no-stems --out "$t/replay" \
        "${glass[@]}" --signature-refrain --reply-gain 3 > "$m/replay.json"
    verify replay
    for f in score.json score.mid master.wav raw.wav band-decisions.json; do
        cmp "$t/05-Glass/$f" "$t/replay/$f"
    done
}
audit() {
    python3 -B scripts/second_wind_audit.py "$d" "$prior"
    (cd "$d" && sha256sum -c checksums.sha256)
}
case ${2:-all} in
    scores) scores ;;
    prism) prism ;;
    open) open_loop ;;
    closed) closed_loop ;;
    gentle) gentle ;;
    memory) memory ;;
    combined) combined ;;
    fb-gentle) closed_loop FB-gentle 2 ;;
    iron) iron ;;
    replay) replay ;;
    audit) audit ;;
    all) scores; prism; open_loop; closed_loop; gentle; memory; iron; replay; combined; audit ;;
    *) echo "Unknown study stage" >&2; exit 2 ;;
esac
