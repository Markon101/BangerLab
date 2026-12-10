"""Fit Concert Grand presets to strike recordings, then search for novel voicings."""

import argparse
import hashlib
import json
import math
from pathlib import Path
import random
import subprocess

RATE = 16000
TRAIN = [
    ("C3", 48, 32, "C3v4"),
    ("C3", 48, 64, "C3v8"),
    ("C3", 48, 104, "C3v13"),
    ("A4", 69, 64, "A4v8"),
    ("C5", 72, 64, "C5v8"),
]
HELD_OUT = [("C2", 36, 64, "C2v8"), ("F#4", 66, 64, "F#4v8")]
ACOUSTIC = {
    "hammer_hardness": (0.18, 0.85),
    "strike_position": (0.12, 0.50),
    "string_stiffness": (0.10, 0.40),
    "unison_spread": (0.10, 0.47),
    "bridge_coupling": (0.10, 0.75),
    "soundboard": (0.18, 0.88),
}


def pcm(path):
    data = subprocess.check_output([
        "ffmpeg", "-nostdin", "-v", "error", "-i", path,
        "-t", "2.4", "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-",
    ])
    samples = memoryview(data).cast("f")
    if len(samples) < RATE * 2 or not all(math.isfinite(x) for x in samples):
        raise ValueError(f"Expected at least two seconds of finite audio in {path}")
    return samples


def rms(samples):
    return math.sqrt(math.fsum(x * x for x in samples) / len(samples))


def db(ratio):
    return 20 * math.log10(max(abs(ratio), 1e-6))


def profile(samples, midi):
    peak = max(map(abs, samples[: RATE // 2]))
    start = next(i for i, x in enumerate(samples) if abs(x) >= peak * 0.025)

    def window(lo, hi):
        return samples[start + round(lo * RATE): start + round(hi * RATE)]

    attack = window(0.03, 0.14)
    level = max(1e-8, rms(attack))
    weighted = [x * (0.5 - 0.5 * math.cos(math.tau * i / len(attack))) for i, x in enumerate(attack)]
    fundamental = 440 * 2 ** ((midi - 69) / 12)

    def band_power(index):
        # Sum a narrow group so small stretch tuning offsets remain comparable.
        power = 0.0
        for offset in (-0.006, 0, 0.006):
            omega = math.tau * fundamental * index * (1 + offset) / RATE
            if omega >= math.pi:
                continue
            a = math.fsum(x * math.cos(i * omega) for i, x in enumerate(weighted))
            b = math.fsum(x * math.sin(i * omega) for i, x in enumerate(weighted))
            power += a * a + b * b
        return power

    partials = [band_power(i) for i in range(1, 9)]
    brightness = 10 * math.log10(max(sum(partials[2:]), 1e-12) / max(sum(partials[:2]), 1e-12))
    return {
        "attack_dbfs": db(level),
        "early_decay_db": db(rms(window(0.19, 0.34)) / level),
        "late_decay_db": db(rms(window(0.78, 1.14)) / level),
        "tail_db": db(rms(window(1.48, 1.86)) / level),
        "upper_partial_db": brightness,
    }


def differences(a, b):
    return (
        abs(a["early_decay_db"] - b["early_decay_db"])
        + abs(a["late_decay_db"] - b["late_decay_db"])
        + 0.75 * abs(a["tail_db"] - b["tail_db"])
        + 0.55 * abs(a["upper_partial_db"] - b["upper_partial_db"])
    ) / 3.3


def comparison(a, b):
    mean = sum(differences(x, y) for x, y in zip(a, b, strict=True)) / len(a)
    if len(a) >= 3:
        spread_a = a[2]["attack_dbfs"] - a[0]["attack_dbfs"]
        spread_b = b[2]["attack_dbfs"] - b[0]["attack_dbfs"]
        mean += 0.20 * abs(spread_a - spread_b)
    return mean


def dump(path, obj):
    path.write_text(json.dumps(obj, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--refs", type=Path, required=True, help="Directory with the seven Salamander FLACs")
    parser.add_argument("--out", type=Path, required=True, help="Fresh output directory")
    parser.add_argument("--seed", type=int, default=302617)
    parser.add_argument("--binary", type=Path,
                        default=Path(__file__).resolve().parent.parent / "target/release/bangerlab")
    args = parser.parse_args()
    binary = args.binary.resolve()
    presets = {p["kind"]: p for p in json.loads(subprocess.check_output([binary, "instruments"]))}
    reference_paths = {name: args.refs / f"{name}.flac" for _, _, _, name in TRAIN + HELD_OUT}
    ref = {name: profile(pcm(reference_paths[name]), midi) for _, midi, _, name in TRAIN + HELD_OUT}
    args.out.mkdir(parents=True)
    trials = []
    pros = [ref[name] for _, _, _, name in TRAIN]

    def evaluate(preset, group, generation=None, parent=None, notes=TRAIN):
        index = len(trials)
        name = args.out / f"{index:02d}.json"
        dump(name, preset)
        metrics = []
        for i, (note, midi, velocity, _) in enumerate(notes):
            wav = args.out / f"{index:02d}-{i}.wav"
            subprocess.run([binary, "synth", "--instrument", name, "--rate", str(RATE),
                            "--duration", "2.5", "--note", note, "--velocity", str(velocity),
                            "--seed", "1730", "--out", wav], check=True, stdout=subprocess.DEVNULL)
            metrics.append(profile(pcm(wav), midi))
        row = {"id": index, "group": group, "generation": generation,
               "parent": parent, "preset": preset, "metrics": metrics,
               "fit": comparison(metrics, [ref[x[-1]] for x in notes])}
        trials.append(row)
        return row

    factory = evaluate(presets["concert_grand"], "factory")
    old = evaluate(presets["grand_piano"], "legacy")

    def with_genes(template, genes):
        return dict(template, piano_model=genes)

    def evolve(start, group, bounds, rank):
        rng = random.Random(f"{args.seed}:{group}")
        parents = [start]
        children = []
        for generation in range(1, 4):
            batch = []
            for slot in range(5):
                parent = parents[slot % len(parents)]
                genes = {
                    k: min(hi, max(lo, parent["preset"]["piano_model"][k] + rng.uniform(-.30, .30) * (hi - lo)))
                    for k, (lo, hi) in bounds.items()
                }
                batch.append(evaluate(with_genes(start["preset"], genes), group, generation, parent["id"]))
            parents = sorted(parents + batch, key=rank)[:2]
            children.extend(batch)
        return min(children, key=rank)

    acoustic = evolve(factory, "acoustic", ACOUSTIC, lambda row: row["fit"])
    rng = random.Random(f"{args.seed}:random")
    random_control = min([
        evaluate(with_genes(factory["preset"], {k: rng.uniform(lo, hi) for k, (lo, hi) in ACOUSTIC.items()}), "random")
        for _ in range(15)
    ], key=lambda row: row["fit"])
    # Keep aspects of the struck decay while rewarding audible differences.
    def wild_rank(row):
        gap = comparison(row["metrics"], acoustic["metrics"])
        decay = sum(abs(a["late_decay_db"] - b["late_decay_db"]) for a, b in zip(row["metrics"], pros, strict=True)) / len(pros)
        return -gap + 0.48 * max(0.0, decay - 6.0)

    wild = evolve(acoustic, "wild", {k: (0.0, 1.0) for k in ACOUSTIC}, wild_rank)
    winners = {"legacy": old, "factory": factory, "random": random_control, "acoustic": acoustic, "wild": wild}
    for label, row in winners.items():
        dump(args.out / f"{label}.json", row["preset"])
    validation = {
        label: evaluate(row["preset"], f"held-out-{label}", notes=HELD_OUT)
        for label, row in winners.items()
    }
    hashes = {k: hashlib.sha256(p.read_bytes()).hexdigest() for k, p in reference_paths.items()}
    dump(args.out / "ledger.json", {
        "seed": args.seed, "reference_sha256": hashes, "training": TRAIN, "held_out": HELD_OUT,
        "reference_profiles": ref, "winners": winners, "validation": validation, "trials": trials,
    })
    for label, row in winners.items():
        print(f"{label:>8} training fit {row['fit']:.3f} | held-out fit {validation[label]['fit']:.3f}")


if __name__ == "__main__":
    main()
