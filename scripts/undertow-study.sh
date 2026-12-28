#!/usr/bin/env bash
# Run from the repository root after an offline release build.
set -euo pipefail
d=${1:?Pass a new study directory}
mkdir "$d"
b=target/release/bangerlab
"$b" --help > "$d/help.log"
undertow_render() {
    local tag=$1
    shift
    "$b" generate --composer undertow --bars 28 --undertow-trace "$d/$tag-trace.json" \
        "$@" --out "$d/$tag" > "$d/$tag-render.json"
    ffmpeg -v error -n -i "$d/$tag/master.wav" -b:a 160k "$d/$tag.mp3"
    python -B scripts/verify-bundle.py "$d/$tag" > "$d/$tag-check.json"
}
undertow_render A --seed 7319 --genre ambient:0.73,cinematic:0.27 --creativity .67 --root F3
undertow_render B --seed 19087 --genre ambient:0.70,hyperpop:0.30 --creativity .91 --root D3
undertow_render control --seed 19087 --genre ambient:0.70,hyperpop:0.30 --creativity .91 --root D3 --coupling 0 --no-stems
