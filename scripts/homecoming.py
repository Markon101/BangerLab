"""Parallax 02. Four statements of Prism Relay's return, with stereo array controls."""
import argparse
import json
import random
import subprocess
from pathlib import Path

import numpy as np

from parallax import BAR, RATE, SOURCE, read


def develop(score, variation, freedom, seed):
    """Remember the previous four bars. Reverse their intervals within each bar."""
    rng = random.Random(f"homecoming.contour.{seed}")
    harmony = random.Random(f"homecoming.harmony.{seed}")
    memory = {}
    edits = []
    for bar in range(44, 60):
        notes = [n for n in score["tracks"][0]["notes"] if n["tick"] // BAR == bar]
        line = [n["pitch"]["midi"] for n in notes]
        phase = (bar-44)//4
        intensity = (0, .65, 1, 0)[phase] * variation
        previous = memory.get(bar % 4, line)
        intervals = [b-a for a,b in zip(previous, previous[1:])]
        chord = score["harmony"][bar]["voicing"]
        for i in range(1, len(line)-1):
            draw, escape = rng.random(), harmony.random()
            if draw >= intensity or (bar % 4 == 0 and i <= 2):
                continue
            # Reflect the remembered intervals, then sequence the result higher.
            target = line[i-1] - intervals[-i] + (3 if phase == 2 else 0)
            pool = [p for p in range(60, 89) if p not in (line[i], line[i-1])
                    and (escape < freedom*intensity or any((p-c)%12 == 0 for c in chord))]
            pitch = min(pool, key=lambda p: abs(p-target) + (1-intensity)*abs(p-line[i])
                        + .3*abs(p-line[i+1]))
            edits.append([notes[i]["tick"], line[i], pitch])
            notes[i]["pitch"]["midi"] = line[i] = pitch
        memory[bar % 4] = line
    return edits


# Nine ideal point sources on a horizontal rail 45 cm ahead of the listener.
RAIL = np.linspace(-.36, .36, 9)


def path(x, receiver):
    return np.hypot(x-receiver, .45)


def delay(x, focus):
    # True-time steering: all paths to the focus total 0.70 m.
    return .70 - path(x, focus)


def field(lead, bars, steering, direct=False):
    """Return received L-R difference. Equal drive delay is the unsteered control."""
    mono = lead.mean(axis=1)
    frames = np.arange(len(lead))
    ears = np.zeros((2, len(lead)))
    focus = .09*np.cos(np.pi*bars) if steering else None
    for x in RAIL:
        drive = delay(x, focus) if steering else .2
        for index, ear in enumerate((-.09, .09)):
            r = path(x, ear)
            source = frames - (drive+r)*RATE/343
            ears[index] += np.interp(source, frames, mono, left=0)*(.45/r)
    left, right = ears / len(RAIL)
    side = left - right
    if direct:
        # Use 50 ms received energy to steer the undelayed lead too.
        def energy(signal):
            sums = np.cumsum(np.r_[0., signal**2])
            end = np.arange(1, len(signal)+1)
            return sums[end] - sums[np.maximum(0, end-RATE//20)]
        a, b = energy(left), energy(right)
        balance = (a-b)/(a+b+1e-6)
        side += .85 * mono * np.tanh(3*balance)
    return side


def spatial(mix, side, bars, motion):
    # Rise during statement two, close back to center before the hook returns.
    arc = np.minimum(np.clip((bars-4)/4, 0, 1), np.clip((12-bars)/1.5, 0, 1))
    send = motion * side * np.sin(.5*np.pi*arc)**2
    wet = mix + np.column_stack((send, -send))
    np.testing.assert_allclose(wet.sum(axis=1), mix.astype(float).sum(axis=1), atol=1e-7, rtol=0)
    return wet


def render(root, name, score):
    path = root/(name+'.json')
    path.write_text(json.dumps(score))
    folder = root/name
    subprocess.run(['target/release/bangerlab','render',str(path),'--out',str(folder)],
                   check=True, stdout=subprocess.DEVNULL)
    length = RATE*4*score['tempo_us']/1e6
    start, end = round(44*length), round(60*length)
    return (read(folder/'raw.wav', start, end), read(folder/'stems/01-ribbon.wav', start, end),
            np.arange(end-start)/length)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--variation', type=float, default=.92)
    parser.add_argument('--freedom', type=float, default=.45)
    parser.add_argument('--motion', type=float, default=.85)
    parser.add_argument('--seed', type=int, default=8173)
    args = parser.parse_args()
    if not all(0 <= x <= 1 for x in (args.variation, args.freedom, args.motion)):
        parser.error("controls must be in [0,1]")
    root = args.directory
    root.mkdir(parents=True)
    takes = {}
    report = dict(variation=args.variation, freedom=args.freedom, motion=args.motion, seed=args.seed)
    for changed in (False, True):
        score = json.loads(SOURCE.read_text())
        if changed:
            report['edits'] = develop(score, args.variation, args.freedom, args.seed)
        mix, lead, bars = render(root, 'arc' if changed else 'base', score)
        takes['B-melody' if changed else 'A-original'] = mix
        side = field(lead, bars, True)
        takes['D-homecoming' if changed else 'C-array'] = spatial(mix, side, bars, args.motion)
        if changed:
            takes['E-follow'] = spatial(mix, field(lead, bars, True, direct=True), bars, args.motion)
            null = field(lead, bars, False)
            report['unsteered_peak'] = float(np.max(np.abs(null)))
            assert report['unsteered_peak'] < 1e-7
    gain = .88/max(np.abs(x).max() for x in takes.values())
    report['gain'] = float(gain)
    for name, samples in sorted(takes.items()):
        x = (samples*gain).astype('<f4')
        if not np.isfinite(x).all():
            raise ValueError(name)
        report[name] = dict(frames=len(x), rms=float(np.sqrt(np.mean(x*x))),
                            side_rms=float(np.std(x[:,0]-x[:,1])/2))
        subprocess.run(['ffmpeg','-v','error','-f','f32le','-ar',str(RATE),'-ac','2','-i','-',
                        '-c:a','pcm_s24le',str(root/(name+'.wav'))],input=x.tobytes(),check=True)
    (root/'report.json').write_text(json.dumps(report, indent=2))


if __name__ == '__main__':
    main()
