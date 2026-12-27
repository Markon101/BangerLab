"""Prism Relay first-drop study. Run from the repository root."""
import argparse
import json
import math
from pathlib import Path
import random
import subprocess

import numpy as np

RATE = 48000
BAR = 3840
SOURCE = Path("presets/composition/prism-relay.json")


def vary(score, amount, seed):
    rng = random.Random(f"parallax.ribbon.{seed}")
    history = []
    changed = []
    for bar in range(16, 28):
        notes = [n for n in score["tracks"][0]["notes"] if n["tick"] // BAR == bar]
        pitches = [n["pitch"]["midi"] for n in notes]
        chord = score["harmony"][bar]["voicing"]
        for i in range(1, len(notes)-1):
            # Keep the call, each landing and the final bar. Draw even for bypass.
            if (bar % 4 == 0 and i <= 2) or bar == 27:
                continue
            draw, escape = rng.random(), rng.random()
            if draw >= amount:
                continue
            step = history[(-i) % len(history)] if history else pitches[i]-pitches[i-1]
            prev = notes[i-1]["pitch"]["midi"]
            target = prev - step
            choices = [p for p in range(58, 89) if p not in (prev, pitches[i])
                       and (escape < amount**3 or any((p-c)%12 == 0 for c in chord))]
            new = min(choices, key=lambda p: abs(p-target) + (1-amount)*abs(p-pitches[i])
                      + .25*abs(p-pitches[i+1]))
            notes[i]["pitch"]["midi"] = new
            changed.append([notes[i]["tick"], pitches[i], new])
        line = [n["pitch"]["midi"] for n in notes]
        history = [b-a for a,b in zip(line, line[1:])]
    return changed


def move(mix, lead, bars, depth):
    if depth == 0:
        return mix.copy()
    # Two virtual speakers trade the lead once per two bars.
    # Write only to side so delayed paths cancel in mono.
    phase = bars * np.pi
    mono = lead.mean(axis=1)
    frames = np.arange(len(lead))
    side = np.zeros(len(lead))
    for sign in (-1, 1):
        x = sign * (1.1 + .45*np.sin(phase*.5))
        z = 1.25 + sign*.55*np.sin(phase)
        weight = .5 + .5*sign*np.cos(phase)
        for ear in (-1, 1):
            r = np.hypot(x-ear*.09, z)
            side -= ear*weight*np.interp(frames-r*RATE/343, frames, mono, left=0)/r
    side *= depth * np.minimum(1, np.minimum(bars, 12-bars)*8)
    return mix + np.column_stack((side, -side))


def read(path, start, end):
    data = subprocess.check_output(["ffmpeg","-v","error","-i",str(path),"-af",
        f"atrim=start_sample={start}:end_sample={end}","-f","f32le","-"])
    return np.frombuffer(data, "<f4").reshape(end-start, 2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--seed", type=int, default=8173)
    parser.add_argument("--variation", type=float, default=.6)
    parser.add_argument("--motion", type=float, default=.65)
    args = parser.parse_args()
    if not all(0 <= v <= 1 for v in (args.variation, args.motion)):
        parser.error("amounts must lie in [0,1]")
    root = args.directory
    root.mkdir(parents=True, exist_ok=True)
    takes = {}
    for name, amount in [('base',0), ('reply',args.variation), ('wild',1)]:
        score = json.loads(SOURCE.read_text())
        edits = vary(score, amount, args.seed)
        print(name, len(edits), edits)
        path = root / (name+'.json')
        path.write_text(json.dumps(score))
        folder = root/name
        subprocess.run(["target/release/bangerlab","render",str(path),"--out",str(folder)],
                       check=True, stdout=subprocess.DEVNULL)
        length = RATE*4*score['tempo_us']/1e6
        start, end = round(16*length), round(28*length)
        mix = read(folder/'raw.wav', start, end)
        lead = read(folder/'stems/01-ribbon.wav', start, end)
        bars = np.arange(len(mix))/length
        if name != 'wild':
            takes['A-original' if name == "base" else 'B-melody'] = mix
        wet = move(mix, lead, bars, 1 if name=='wild' else args.motion)
        np.testing.assert_allclose(wet.sum(axis=1), mix.astype(float).sum(axis=1), atol=1e-7, rtol=0)
        takes[dict(base='C-space',reply='D-both',wild='E-wild')[name]] = wet
    gain = .88/max(np.abs(x).max() for x in takes.values())
    for name, samples in sorted(takes.items()):
        x = (samples*gain).astype('<f4')
        if not np.isfinite(x).all():
            raise ValueError(name)
        print(name,len(x), 'rms', math.sqrt(np.mean(x*x)), 'side rms', np.std(x[:,0]-x[:,1])/2)
        subprocess.run(['ffmpeg','-v','error','-f','f32le','-ar',str(RATE),'-ac','2','-i','-',
                        '-c:a','pcm_s24le',str(root/(name+'.wav'))],input=x.tobytes(),check=True)


if __name__ == '__main__':
    main()
