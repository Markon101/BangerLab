#!/bin/sh
set -eu

if [ "$#" -lt 2 ]; then
    printf 'Usage: %s BINARY NEW_OUTPUT_DIRECTORY [bench flags...]\n' "$0" >&2
    exit 2
fi
binary=$1
out=$2
shift 2
mkdir "$out"
{
    date -u
    uname -a
    rustc -vV
    printf 'revision '
    git rev-parse HEAD
    sha256sum "$binary"
    nproc
    getprop ro.soc.model 2>/dev/null || :
    getprop ro.product.model 2>/dev/null || :
} > "$out/host.txt"
"$binary" bench "$@" > "$out/bench.json" 2> "$out/stderr.txt" &
child=$!
while kill -0 "$child" 2>/dev/null; do
    {
        date -u +%FT%TZ
        cat "/proc/$child/cgroup" 2>/dev/null || :
        awk '/^Cpus_allowed_list:|^VmHWM:|^Threads:/ {print}' "/proc/$child/status" 2>/dev/null || :
        for policy in /sys/devices/system/cpu/cpufreq/policy*; do
            [ -r "$policy/scaling_cur_freq" ] || continue
            printf '%s ' "${policy##*/}"
            cat "$policy/scaling_cur_freq" 2>/dev/null || :
        done
    } >> "$out/placement.txt"
    sleep 1
done
wait "$child"
