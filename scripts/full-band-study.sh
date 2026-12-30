#!/usr/bin/env bash
# Run from the repository root with an existing release build and a fresh study path.
set -euo pipefail

d=${1:?Usage: bash scripts/full-band-study.sh NEW_DIRECTORY}
b=./target/release/bangerlab
if [ ! -x "$b" ]; then
    echo "Release binary missing or not executable: $b" >&2
    exit 1
fi

mkdir "$d"
abs_d=$(cd "$d" && pwd)
mkdir -p "$abs_d/logs" "$abs_d/metadata"
sha256sum "$b" > "$abs_d/logs/build.sha256"
printf 'label\telapsed_s\tkind\n' > "$abs_d/logs/timings.tsv"

# Record build, git, and device telemetry per AGENTS.md.
python3 -B - "$abs_d/metadata/telemetry.json" "$b" <<'PY'
import datetime, hashlib, json, os, platform, subprocess, sys
from pathlib import Path

out_path, bin_path = Path(sys.argv[1]), Path(sys.argv[2])

def cmd(*args):
    try:
        return subprocess.check_output(args, stderr=subprocess.STDOUT, text=True).strip()
    except Exception:
        return "unknown"

telemetry = {
    "timestamp_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
    "git_head": cmd("git", "rev-parse", "HEAD"),
    "git_status_lines": len(cmd("git", "status", "--porcelain").splitlines()),
    "uname": cmd("uname", "-a"),
    "arch": platform.machine(),
    "cpu_count": os.cpu_count(),
    "rustc_version": cmd("rustc", "--version"),
    "cargo_version": cmd("cargo", "--version"),
    "python_version": platform.python_version(),
    "bangerlab_path": str(bin_path),
    "bangerlab_bytes": bin_path.stat().st_size,
    "bangerlab_sha256": hashlib.sha256(bin_path.read_bytes()).hexdigest(),
}
out_path.write_text(json.dumps(telemetry, indent=2) + "\n", encoding="utf-8")
PY

now_s() {
    python3 -B -c 'import time; print(f"{time.monotonic():.3f}")'
}

log_timing() {
    local label=$1 start=$2 kind=$3
    local end
    end=$(now_s)
    python3 -B - "$abs_d/logs/timings.tsv" "$label" "$start" "$end" "$kind" <<'PY'
import sys
path, label, start, end, kind = sys.argv[1:]
with open(path, "a", encoding="utf-8") as fh:
    fh.write(f"{label}\t{float(end) - float(start):.3f}\t{kind}\n")
PY
}

verify_take() {
    local label=$1 bundle=$2
    "$b" oracle evaluate "$bundle/master.wav" > "$bundle/oracle.json"
    python3 -B - "$bundle/oracle.json" "$label" <<'PY'
import json, sys
from pathlib import Path

oracle = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
label = sys.argv[2]
tech = oracle["technical"]
stats = oracle["stats"]
assert tech["passed"] is True, f"{label}: oracle technical.passed != True"
assert tech["finite"] is True, f"{label}: oracle non-finite"
assert tech["zero_clip"] is True, f"{label}: oracle zero_clip != True"
assert stats["clip_samples"] == 0, f"{label}: clip_samples={stats['clip_samples']}"
assert stats["sample_rate"] == 48000, f"{label}: sample_rate={stats['sample_rate']}"
assert 0.0 < stats["peak"] < 1.0, f"{label}: peak={stats['peak']}"
PY
    python3 -B scripts/verify-bundle.py "$bundle" > "$abs_d/logs/$label.verify.json"
    sha256sum "$bundle/master.wav" >> "$abs_d/logs/masters.sha256"
    printf 'Verified %s\n' "$label"
}

take() {
    local label=$1
    shift
    local t0
    t0=$(now_s)
    "$b" crosstalk --out "$abs_d/$label" --rate 48000 "$@" > "$abs_d/logs/$label.json"
    verify_take "$label" "$abs_d/$label"
    log_timing "$label" "$t0" "crosstalk"
}

# ---------------------------------------------------------------------------
# Suite A: Glass Quartet (seed 7319, 24 bars, root E2)
# Core ablation, feedback-off & controller-off controls, extra-line isolation,
# voice casting, and 48 kHz deterministic replay.
# ---------------------------------------------------------------------------
glass_base=(--seed 7319 --bars 24 --root E2 --competition 0.82
    --weirdness 0.52 --density 0.58 --space 0.82)
glass=("${glass_base[@]}" --listen-coupling 0.92)

take A1_baseline --ensemble glass-quartet "${glass[@]}" --no-stems
take A2_contour --ensemble glass-quartet "${glass[@]}" --preserve-contour
take A3_math_static --ensemble glass-quartet "${glass[@]}" \
    --preserve-contour --living-math 0.75 --partial-motion 0.0 --conductor 0
take A4_fixed --ensemble random "${glass[@]}" --full-band --conductor 0
take A5_full_band --ensemble random "${glass[@]}" --full-band
take A6_open_loop --ensemble random "${glass_base[@]}" \
    --listen-coupling 0.0 --full-band --no-stems
take A7_recast --ensemble random "${glass[@]}" --full-band --voice-seed 41 --no-stems
take A5_replay --ensemble glass-quartet "${glass[@]}" --full-band --no-stems

# Deterministic replay & --ensemble random parity check at 48 kHz.
for f in master.wav score.json score.mid band-decisions.json; do
    cmp "$abs_d/A5_full_band/$f" "$abs_d/A5_replay/$f"
done

# Verify feedback-off control keeps conductor dormant while math/replies remain active,
# and verify voice-selection provenance on A7_recast.
python3 -B - "$abs_d" <<'PY'
import json, sys
from pathlib import Path

root = Path(sys.argv[1])
open_dec = json.loads((root / "A6_open_loop/band-decisions.json").read_text(encoding="utf-8"))
rows = open_dec["decisions"]
assert len(rows) == 96, f"A6_open_loop expected 96 decisions, got {len(rows)}"
assert all(r["previous_openness"] is None for r in rows), "A6_open_loop had non-null previous_openness"
assert all(r["gain"] == 1.0 for r in rows), "A6_open_loop conductor altered gain without feedback"
assert any(r["math"] and r["math"]["replies"] > 0 for r in rows), "A6_open_loop had zero replies"

vs = json.loads((root / "A7_recast/voice-selection.json").read_text(encoding="utf-8"))
assert vs["voice_seed"] == 41, f"A7_recast voice_seed={vs['voice_seed']}"
PY

# ---------------------------------------------------------------------------
# Suite B: Second ensemble (iron-choir via --ensemble random --seed 3141, 16 bars)
# Multi-ensemble contour check + cross-piece read-only recall + same-lineage
# second performance (--recall true vs matched --recall false clone).
# ---------------------------------------------------------------------------
iron=(--ensemble random --seed 3141 --bars 16 --no-stems)

take B1_iron_base "${iron[@]}"
take B2_iron_contour "${iron[@]}" --preserve-contour
take B3_iron_full "${iron[@]}" --full-band

t0=$(now_s)
"$b" civilization create --name perigee-iron --ensemble random --env cathedral \
    --seed 3141 --rate 48000 --dir "$abs_d/civ_source" > "$abs_d/logs/civ_create.json"
log_timing "civ_create" "$t0" "civilization-create"

t0=$(now_s)
"$b" civilization perform --dir "$abs_d/civ_source" --id origin --seed 4409 --bars 16 \
    --full-band --no-stems > "$abs_d/logs/B0_origin.json"
verify_take B0_origin "$abs_d/civ_source/performances/origin"
log_timing "B0_origin" "$t0" "civilization-perform"

# Snapshot full post-origin source state before read-only recall, and clone for
# a matched --recall false second-performance control.
"$b" civilization status --dir "$abs_d/civ_source" > "$abs_d/logs/civ_before.json"
(
    cd "$abs_d/civ_source"
    sha256sum civilization.json chronicle.jsonl ember/ecology.json ember/history.jsonl
) > "$abs_d/logs/civ_source.before.sha256"
cp -r "$abs_d/civ_source" "$abs_d/civ_source_norecall"

take B4_recall_standalone "${iron[@]}" --full-band --recall-from "$abs_d/civ_source"

# Prove strict read-only immutability on civ_source across --recall-from.
"$b" civilization status --dir "$abs_d/civ_source" > "$abs_d/logs/civ_after.json"
cmp "$abs_d/logs/civ_before.json" "$abs_d/logs/civ_after.json"
(
    cd "$abs_d/civ_source"
    sha256sum -c "$abs_d/logs/civ_source.before.sha256"
) > "$abs_d/logs/civ_immutability.txt"

t0=$(now_s)
"$b" civilization perform --dir "$abs_d/civ_source" --id perf2 --seed 6053 --bars 16 \
    --full-band --recall true --no-stems > "$abs_d/logs/B5_civ_perf2_recall.json"
verify_take B5_civ_perf2_recall "$abs_d/civ_source/performances/perf2"
log_timing "B5_civ_perf2_recall" "$t0" "civilization-perform"

t0=$(now_s)
"$b" civilization perform --dir "$abs_d/civ_source_norecall" --id perf2 --seed 6053 --bars 16 \
    --full-band --recall false --no-stems > "$abs_d/logs/B6_civ_perf2_norecall.json"
verify_take B6_civ_perf2_norecall "$abs_d/civ_source_norecall/performances/perf2"
log_timing "B6_civ_perf2_norecall" "$t0" "civilization-perform"

# Verify SHA-256 of all masters, check multi-ensemble resolution & recall provenance,
# verify conductor_preferences.py schema compatibility (no fabricated votes), and
# write a compact study summary JSON.
sha256sum -c "$abs_d/logs/masters.sha256" > "$abs_d/logs/masters.sha256.check"

python3 -B - "$abs_d" <<'PY'
import json, sys
from pathlib import Path

sys.path.insert(0, str(Path("scripts").resolve()))
import conductor_preferences as cp

root = Path(sys.argv[1])

def load(p):
    return json.loads(Path(p).read_text(encoding="utf-8"))

# Multi-ensemble check: Suite B resolved to iron-choir (not glass-quartet)
b1_trace = load(root / "B1_iron_base/crosstalk-trace.json")
assert b1_trace["options"]["ensemble"] == "iron-choir", b1_trace["options"]["ensemble"]
civ_before = load(root / "logs/civ_before.json")
assert civ_before["lineage"]["ensemble_style"] == "iron-choir", civ_before["lineage"]
expected_cp = civ_before["lineage"]["checkpoint_digest"]

# Recall provenance checks
b4_dec = load(root / "B4_recall_standalone/band-decisions.json")
b5_dec = load(root / "civ_source/performances/perf2/band-decisions.json")
b6_dec = load(root / "civ_source_norecall/performances/perf2/band-decisions.json")
assert b4_dec["memory_checkpoint"] == expected_cp, "B4 memory_checkpoint mismatch"
assert b5_dec["memory_checkpoint"] == expected_cp, "B5 memory_checkpoint mismatch"
assert b6_dec["memory_checkpoint"] is None, "B6 --recall false unexpectedly loaded memory"
assert any(r["recalled_from"] is not None for r in b4_dec["decisions"]), "B4 fired zero recalls"
assert any(r["recalled_from"] is not None for r in b5_dec["decisions"]), "B5 fired zero recalls"
assert all(r["recalled_from"] is None for r in b6_dec["decisions"]), "B6 fired recall despite --recall false"

# Verify conductor_preferences.py accepts matched A4_fixed vs A5_full_band (no votes fabricated)
d_lo, m_lo = cp.arm(root / "A4_fixed")
d_hi, m_hi = cp.arm(root / "A5_full_band")
assert d_lo == 0.0 and d_hi == 0.65 and m_lo == m_hi, "A4_fixed/A5_full_band mismatch for preference ledger"
d_base, _ = cp.arm(root / "A1_baseline")
assert d_base == 0.0

arms = [
    ("A1_baseline", root / "A1_baseline"),
    ("A2_contour", root / "A2_contour"),
    ("A3_math_static", root / "A3_math_static"),
    ("A4_fixed", root / "A4_fixed"),
    ("A5_full_band", root / "A5_full_band"),
    ("A6_open_loop", root / "A6_open_loop"),
    ("A7_recast", root / "A7_recast"),
    ("A5_replay", root / "A5_replay"),
    ("B1_iron_base", root / "B1_iron_base"),
    ("B2_iron_contour", root / "B2_iron_contour"),
    ("B3_iron_full", root / "B3_iron_full"),
    ("B0_origin", root / "civ_source/performances/origin"),
    ("B4_recall_standalone", root / "B4_recall_standalone"),
    ("B5_civ_perf2_recall", root / "civ_source/performances/perf2"),
    ("B6_civ_perf2_norecall", root / "civ_source_norecall/performances/perf2"),
]

summary = {}
for label, bundle in arms:
    tr = load(bundle / "crosstalk-trace.json")
    ora = load(bundle / "oracle.json")
    ver = load(root / "logs" / f"{label}.verify.json")
    dec_p = bundle / "band-decisions.json"
    dec = load(dec_p) if dec_p.exists() else None
    entry = {
        "ensemble": tr["options"]["ensemble"],
        "seed": tr["options"]["seed"],
        "bars": tr["options"]["bars"],
        "root_midi": tr["root_midi"],
        "listen_coupling": tr["options"]["listen_coupling"],
        "frames": ver["frames"],
        "stem_count": ver["stem_count"],
        "notes_total": sum(ver["midi"]["note_on_per_track"]),
        "oracle_passed": ora["technical"]["passed"],
        "peak": ora["stats"]["peak"],
        "rms": ora["stats"]["rms"],
        "clip_samples": ora["stats"]["clip_samples"],
    }
    if dec:
        rows = dec["decisions"]
        entry["features"] = dec["features"]
        entry["memory_checkpoint"] = dec["memory_checkpoint"]
        entry["reply_beats"] = [r["beat"] for r in rows if r["math"] and r["math"]["replies"] > 0]
        entry["replies_total"] = sum(r["math"]["replies"] for r in rows if r["math"])
        entry["recalls"] = [[r["beat"], r["recalled_from"]] for r in rows if r["recalled_from"] is not None]
    summary[label] = entry

(root / "metadata/study-summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
print(f"Study summary written ({len(summary)} arms verified).")
PY
