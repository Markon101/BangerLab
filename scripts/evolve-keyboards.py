"""Bounded keyboard preset search with an equal-budget random control."""
from pathlib import Path
import argparse
import json
import math
import random
import struct
import subprocess

repo = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--out", type=Path, required=True, help="Fresh output directory")
parser.add_argument("--binary", type=Path, default=repo / "target/release/bangerlab")
parser.add_argument("--seed", type=int, default=77302)
parser.add_argument("--instrument", choices=("pipe_organ", "grand_piano"), action="append")
args = parser.parse_args()
root = args.out
binary = args.binary.resolve()
rate = 16000
hz = 440.0 * 2.0 ** ((48 - 69) / 12)
presets = {x["kind"]: x for x in json.loads(subprocess.check_output([binary, "instruments"]))}
root.mkdir(parents=True)

def dump(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")

def midpoint(path):
    with path.open("rb") as f:
        f.seek(12)
        while header := f.read(8):
            kind, size = struct.unpack("<4sI", header)
            if kind == b"data":
                return [(l+r)*.5 for l,r in struct.iter_unpack("<ff",f.read(size))]
            f.seek(size+size%2,1)
    raise ValueError("Missing RIFF data")

def window(samples, start, end):
    return samples[round(start*rate):round(end*rate)]

def rms(samples):
    return math.sqrt(math.fsum(x*x for x in samples)/len(samples))

def component(samples, f):
    w=math.tau*f/rate
    a=math.fsum(x*math.cos(i*w) for i,x in enumerate(samples))
    b=math.fsum(x*math.sin(i*w) for i,x in enumerate(samples))
    return math.hypot(a,b) * 2/len(samples)

def measures(samples):
    assert all(math.isfinite(x) for x in samples)
    early=rms(window(samples,.035,.175))
    body=window(samples,.35,.65)
    late=rms(window(samples,.83,1.15))
    fundamental=component(body,hz)
    assert fundamental>.005 and early>.002
    return dict(sustain_ratio=late/early, pedal_ratio=component(body,hz*.5)/fundamental,
                brightness=component(body,hz*2)/fundamental, peak=max(map(abs,samples)))

def loss(kind,m):
    if kind=="pipe_organ":
        return abs(m["sustain_ratio"]-1.08)+abs(m["pedal_ratio"]-.43)+abs(m["brightness"]-.48)
    return 2*abs(m["sustain_ratio"]-.34)+abs(m["brightness"]-.24)

limits={
 "pipe_organ":{"attack_s":(.035,.17),"release_s":(.23,.52),"tone":(.30,.90),"motion":(.08,.67)},
 "grand_piano":{"attack_s":(.0015,.009),"release_s":(.20,.46),"tone":(.28,.91),"motion":(.19,.82)},
}
for kind in dict.fromkeys(args.instrument or limits):
    bounds = limits[kind]
    rng = random.Random(f"{args.seed}:{kind}")
    folder=root/kind
    folder.mkdir()
    rows=[]
    def evaluate(inst,group,gen=None,parent=None):
        i=len(rows)
        preset=folder/f"{i:02}.json"
        wav=preset.with_suffix(".wav")
        dump(preset,inst)
        subprocess.run([binary,"synth","--instrument",preset,"--note","C3","--rate",str(rate),
                        "--seed","1729","--duration","1.8","--out",wav],check=True,stdout=subprocess.DEVNULL)
        stats=measures(midpoint(wav))
        row=dict(index=i,group=group,generation=gen,parent=parent,preset=inst,stats=stats,loss=loss(kind,stats))
        rows.append(row)
        return row
    factory=evaluate(presets[kind],"factory")
    vals=[]
    parents=[factory]
    for generation in range(1,4):
        batch=[]
        for slot in range(4):
            parent=parents[slot%len(parents)]
            inst=dict(parent["preset"])
            for key,(lo,hi) in bounds.items():
                inst[key]=round(min(hi,max(lo,inst[key]+rng.uniform(-.28,.28)*(hi-lo))),6)
            batch.append(evaluate(inst,"evolved",generation,parent["index"]))
        vals.extend(batch)
        parents=sorted(batch,key=lambda r:r["loss"])[:2]
    random_rows=[]
    for _ in range(12):
        inst=dict(presets[kind])
        inst.update({key:round(rng.uniform(lo,hi),6) for key,(lo,hi) in bounds.items()})
        random_rows.append(evaluate(inst,"random"))
    winners={"factory":factory,"evolved":min(vals,key=lambda r:r["loss"]),"random":min(random_rows,key=lambda r:r["loss"])}
    for label,row in winners.items():
        dump(folder/f"{label}.json",row["preset"])
    dump(folder/"ledger.json",dict(search_seed=args.seed,dry_note="C3",rate=rate,winners=winners,trials=rows))
    print(kind, {label:round(row["loss"],4) for label,row in winners.items()},flush=True)
