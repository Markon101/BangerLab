"""Independent exhaustive path check for the tension command's JSON report."""
import argparse
import json
import math
import struct
from pathlib import Path

def pressure(p, chord):
    chord = sorted({q % 12 for q in chord})
    if p % 12 in chord:
        return 0.0
    # Evaluate the circle directly, independently of the Rust lookup table.
    distances = [math.sin(5 * math.pi * (p - q) / 12) ** 2 for q in chord]
    clash = any((p - q) % 12 in (1, 11) for q in chord)
    return 0.25 + sum(distances) / (2*len(chord)) + 0.25 * clash

def verify(score, arc, amount, delay):
    t = arc['arrival_tick']
    ticks = [t - n * 960 for n in (8, 6, 4, 3, 0)] + [t + delay]
    chords = [next([c['root'], *c['voicing']] for c in score['harmony']
                   if c['tick'] <= x < c['tick'] + c['duration']) for x in ticks]
    amount = struct.unpack("f", struct.pack("f", amount))[0]
    targets = [amount * f for f in (0, .25, .55, .85, 1, 0)]
    assert [n['tick'] for n in arc['notes']] == ticks
    assert len(arc["notes"]) == len(arc["distance"]) == 6
    observed = tuple(n['pitch']['midi'] for n in arc['notes'])
    assert all(abs(x-y) < 1e-6 for x,y in zip(targets,arc['target'],strict=True))
    costs = []
    for i, (chord, goal) in enumerate(zip(chords, targets)):
        choices = {}
        for p in range(60, 80):
            d = pressure(p, chord)
            if (goal == 0 and d) or (i == 4 and amount >= .5 and not d):
                continue
            choices[p] = 12 * (d - goal)**2 + .002 * (p - 70)**2
        costs.append(choices)
        assert abs(pressure(observed[i], chord) - arc['distance'][i]) < 1e-12

    def paths(path, total):
        i = len(path)
        if i == 6:
            yield total, path
            return
        for p, local in costs[i].items():
            extra = 0
            if path:
                step = abs(p-path[-1])
                if step > 5 or (i == 5 and (step > 2 or (amount >= .5 and not step))):
                    continue
                extra = .035 * step**2 + .16 * (step == 0)
            yield from paths(path + (p,), total + local + extra)

    best = actual = math.inf
    count = 0
    for total, path in paths((), 0):
        count += 1
        best = min(best, total)
        if path == observed:
            actual = total
    assert abs(best-actual) < 1e-9 and abs(actual-arc['total_cost']) < 1e-6
    return dict(bar=arc['bar'], paths=count, optimum=best, pitches=observed,
                at_arrival=arc['distance'][4], after=arc['distance'][5])

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('score', type=Path)
    parser.add_argument('report', type=Path)
    parser.add_argument('amount', type=float)
    parser.add_argument('delay', type=int)
    args = parser.parse_args()
    if not __debug__:
        parser.error('run without -O to enable assertions')
    base = json.loads(args.score.read_text())
    arcs = json.loads(args.report.read_text())
    assert arcs
    print(json.dumps([verify(base, a, args.amount, args.delay) for a in arcs], indent=2))
