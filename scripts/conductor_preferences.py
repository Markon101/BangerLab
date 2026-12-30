"""Learn a conservative depth suggestion from explicit, matched listening votes.

Multi-seed ledgers require matched fixed parameters across all voted pairs
(including explicit ``--root`` and resolved ``ensemble``). For voice casting,
all pairs in a ledger must share either default casting (``voice_seed = None``),
one fixed ``--voice-seed``, or per-song ``--random-voices`` (``voice_seed ==
song_seed`` for every pair, matched within each pair). Standalone
``--conductor 0`` control bundles that omit ``band-decisions.json`` are treated
as default ``BandFeatures`` (``conductor = 0.0``, no recall or living math).
"""
import argparse
import json
import math
from pathlib import Path


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def _valid_voice_seed(value):
    return value is None or (type(value) is int and value >= 0)


def arm(directory):
    """Reject technical failures and require complete experimental provenance."""
    trace = read(directory / "crosstalk-trace.json")
    check = read(directory / "oracle.json")
    if check["technical"]["passed"] is not True:
        raise ValueError(f"technical check failed for {directory}")
    options = trace["options"].copy()
    options.pop("write_stems")
    options["root"] = trace["root_midi"]
    bars = options.get("bars")
    if type(bars) is not int or bars <= 0:
        raise ValueError("invalid bar count")
    expected_beats = 4 * bars
    if len(trace.get("beats", [])) != expected_beats:
        raise ValueError("incomplete crosstalk beat trace")

    voice_selection_path = directory / "voice-selection.json"
    selected_voice_seed = None
    if voice_selection_path.exists():
        selected_voice_seed = read(voice_selection_path).get("voice_seed")
        if not _valid_voice_seed(selected_voice_seed):
            raise ValueError("invalid voice seed in voice-selection.json")

    decisions_path = directory / "band-decisions.json"
    if decisions_path.exists():
        report = read(decisions_path)
        features = report["features"].copy()
        if "conductor" not in features:
            raise ValueError("missing conductor depth")
        depth = features.pop("conductor")
        if (
            type(depth) not in (int, float)
            or not math.isfinite(depth)
            or not 0 <= depth <= 1
        ):
            raise ValueError("invalid conductor depth")
        if not _valid_voice_seed(features.get("voice_seed")):
            raise ValueError("invalid voice seed in band-decisions.json")
        if voice_selection_path.exists() and features.get("voice_seed") != selected_voice_seed:
            raise ValueError("voice-selection.json disagrees with band-decisions.json")
        if len(report["decisions"]) != expected_beats:
            raise ValueError("incomplete decision trace")
        memory_checkpoint = report["memory_checkpoint"]
        motifs = report["motifs"]
    else:
        # Standalone --conductor 0 controls omit band-decisions.json when
        # performance.enabled() is false (default BandFeatures, no recall).
        depth = 0.0
        features = {
            "voice_seed": selected_voice_seed,
            "preserve_contour": False,
            "living_math": 0.0,
            "partial_motion": 0.0,
        }
        memory_checkpoint = None
        motifs = [None, None, None]

    return depth, (options, features, memory_checkpoint, motifs)


def fit(votes, base):
    """One listener, goal, ensemble, and pair of depths per ledger."""
    seen = set()
    group = None
    voice_pairs = []
    wins = losses = ties = 0
    for row in votes:
        choice = row.get("choice")
        if choice in ("", None):
            continue
        if choice not in ("a", "b", "tie"):
            raise ValueError("choose a, b, tie or leave blank")
        if not all(
            isinstance(row.get(k), str) and row[k].strip() for k in ("rater", "goal")
        ):
            raise ValueError("name the rater and the listening goal")
        a, control = arm(base / row["a"])
        b, variant = arm(base / row["b"])
        if control != variant or a == b:
            raise ValueError("each pair must differ only in conductor depth")
        options, features, checkpoint, motifs = control
        options = options.copy()
        features = features.copy()
        seed = options.pop("seed")
        if seed in seen:
            raise ValueError("at most one vote per song seed")
        seen.add(seed)
        has_voice_seed = "voice_seed" in features
        voice_seed = features.pop("voice_seed", None) if has_voice_seed else None
        conditions = (
            row["rater"],
            row["goal"],
            min(a, b),
            max(a, b),
            options,
            features,
            checkpoint,
            motifs,
            has_voice_seed,
        )
        if group is not None and group != conditions:
            raise ValueError("different conditions require separate ledgers")
        voice_pairs.append((seed, voice_seed))
        if has_voice_seed:
            distinct_voice_seeds = {vs for _, vs in voice_pairs}
            all_random_voices = all(
                vs is not None and vs == s for s, vs in voice_pairs
            )
            if len(distinct_voice_seeds) > 1 and not all_random_voices:
                raise ValueError("different conditions require separate ledgers")
        group = conditions
        if choice == "tie":
            ties += 1
        elif (choice == "b") == (b > a):
            wins += 1
        else:
            losses += 1
    if group is None:
        return {"votes": 0, "suggested_depth": None}
    rater, goal, low, high, options, features, checkpoint, _, has_voice_seed = group
    out_features = features.copy()
    if has_voice_seed:
        distinct_voice_seeds = {vs for _, vs in voice_pairs}
        if len(distinct_voice_seeds) == 1:
            out_features["voice_seed"] = voice_pairs[0][1]
        else:
            out_features["voice_seed"] = "random-voices"
    # Two neutral pseudo-votes. Ties count equally for both choices.
    mean = (1 + wins + 0.5 * ties) / (2 + len(seen))
    suggestion = None
    if wins + losses >= 3 and abs(mean - 0.5) >= 0.25:
        suggestion = high if mean > 0.5 else low
    return dict(
        rater=rater,
        goal=goal,
        options=options,
        features=out_features,
        checkpoint=checkpoint,
        seeds=sorted(seen),
        votes=len(seen),
        low=low,
        high=high,
        low_wins=losses,
        high_wins=wins,
        ties=ties,
        smoothed_high_share=mean,
        suggested_depth=suggestion,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", type=Path, help="JSON array of matched listening votes")
    path = parser.parse_args().ledger
    print(json.dumps(fit(read(path), path.parent), indent=2, allow_nan=False))
