#!/bin/sh
set -eu

if [ "$#" -ne 2 ]; then
    printf 'Usage: %s BINARY NEW_OUTPUT_DIRECTORY\n' "$0" >&2
    exit 2
fi
binary=$1
out=$2
mkdir "$out"
for seed in 42 101 533 1729 2401 4093 6053 9001; do
    "$binary" math evolve --seed "$seed" --budget 256 --out "$out/elite-$seed" > "$out/elite-$seed.json"
    "$binary" math evolve --seed "$seed" --budget 256 --independent --out "$out/independent-$seed" > "$out/independent-$seed.json"
done
