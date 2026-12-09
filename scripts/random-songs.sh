#!/usr/bin/env bash
# Generate fresh BangerLab arrangements and save a replay command for each.
set -euo pipefail

if [[ ${1:-} == --help || ${1:-} == -h ]]; then
    cat <<'HELP'
Usage: bash scripts/random-songs.sh [extra BangerLab generate flags]

Environment settings:
  COUNT=1  MIN_BARS=12  MAX_BARS=24
  COMPOSER=random  GENRE=random  CREATIVITY=random
  THREADS=4  RATE=48000  STEMS=0
  ROOT and KEY_STRENGTH are optional.
  OUT_DIR defaults to runs/random-songs in the repository.
  BANGERLAB_BIN defaults to target/release/bangerlab in the repository.

Each song gets a fresh seed, a bundle directory, and a replay.sh script.
HELP
    exit 0
fi

repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
binary=${BANGERLAB_BIN:-"$repo/target/release/bangerlab"}
output=${OUT_DIR:-"$repo/runs/random-songs"}

count=${COUNT:-1}
min_bars=${MIN_BARS:-12}
max_bars=${MAX_BARS:-24}
composer=${COMPOSER:-random}
genre=${GENRE:-random}
creative=${CREATIVITY:-random}
threads=${THREADS:-4}
rate=${RATE:-48000}
stems=${STEMS:-0}

die() {
    printf '%s\n' "$*" >&2
    exit 2
}

[[ $count =~ ^[1-9][0-9]{0,2}$ ]] || die 'COUNT must be an integer from 1 to 999.'
[[ $min_bars =~ ^[1-9][0-9]{0,2}$ && $max_bars =~ ^[1-9][0-9]{0,2}$ ]] &&
    (( min_bars <= max_bars && max_bars <= 256 )) ||
    die 'Set bar bounds so that 1 <= MIN_BARS <= MAX_BARS <= 256.'
[[ $stems == 0 || $stems == 1 ]] || die 'STEMS must be 0 or 1.'
binary=$(command -v -- "$binary") || die 'Build BangerLab or set BANGERLAB_BIN to its executable.'
binary=$(cd -- "$(dirname -- "$binary")" && pwd)/$(basename -- "$binary")

composers=(phrase slingshot nocturne kinetic monolith afterhours colossus nca)
genres=(
    'hyperpop:0.75,progressive:0.25'
    'progressive:0.65,cinematic:0.35'
    'cinematic:0.70,ambient:0.30'
    'industrial:0.70,hyperpop:0.30'
    'ambient:0.70,progressive:0.30'
)
creativities=(0.55 0.65 0.75 0.85 0.95)

mkdir -p -- "$output"
output=$(cd -- "$output" && pwd)
for ((i=0; i<count; i++)); do
    seed=$(od -An -N8 -tu8 /dev/urandom)
    seed=${seed//[[:space:]]/}
    [[ $seed =~ ^[0-9]+$ ]] || die 'Could not read a song seed from /dev/urandom.'
    bars=$((min_bars + RANDOM % (max_bars - min_bars + 1)))

    song_composer=$composer
    song_genre=$genre
    song_creativity=$creative
    [[ $composer != random ]] || song_composer=${composers[RANDOM % ${#composers[@]}]}
    [[ $genre != random ]] || song_genre=${genres[RANDOM % ${#genres[@]}]}
    [[ $creative != random ]] || song_creativity=${creativities[RANDOM % ${#creativities[@]}]}

    song=$(mktemp -d "$output/song-XXXXXXXX")
    args=(generate --seed "$seed" --bars "$bars" --composer "$song_composer"
        --genre "$song_genre" --creativity "$song_creativity" --threads "$threads" --rate "$rate")
    if [[ -n ${ROOT:-} ]]; then args+=(--root "$ROOT"); fi
    if [[ -n ${KEY_STRENGTH:-} ]]; then args+=(--key-strength "$KEY_STRENGTH"); fi
    if [[ $stems == 0 ]]; then args+=(--no-stems); fi
    args+=("$@")

    {
        printf '%s\n' '#!/usr/bin/env bash' 'set -euo pipefail'
        printf 'exec '
        printf '%q ' "$binary" "${args[@]}"
        printf '%s\n' '--out "${1:?Pass a new output directory to replay.sh}"'
    } > "$song/replay.sh"
    chmod +x "$song/replay.sh"

    printf 'Song %d/%d — %s, %d bars, seed %s\n' "$((i+1))" "$count" "$song_composer" "$bars" "$seed"
    "$binary" "${args[@]}" --out "$song/bundle" > "$song/render.json"
    printf 'Audio %s/bundle/master.wav\nReplay %s/replay.sh\n' "$song" "$song"
done
