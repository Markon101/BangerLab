"""Prepare the PAR-03 Homecoming listening set using an existing PAR-02 final/."""
import argparse
import json
from pathlib import Path
import subprocess

import numpy as np

from parallax import RATE, read


def write(path, samples):
    fmt = ['-c:a', 'pcm_s24le'] if path.suffix == '.wav' else ['-b:a', '256k']
    subprocess.run(['ffmpeg', '-v', 'error', '-n', '-f', 'f32le', '-ar', str(RATE),
                    '-ac', '2', '-i', '-', *fmt, str(path)],
                   input=samples.astype('<f4').tobytes(), check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path, help='PAR-02 final directory')
    parser.add_argument('out', type=Path, help='new listening directory')
    args = parser.parse_args()
    root = args.out
    root.mkdir(parents=True)
    stems = root/'stems'
    subprocess.run(['target/release/bangerlab', 'scatter', str(args.source/'arc'),
                    '--tracks', 'ribbon,answer,prism-stabs', '--start-bar', '44',
                    '--bars', '16', '--arc', '--width', '1', '--speed', '1.2',
                    '--synth', '.83', '--morph', '.68', '--out', str(stems)], check=True)
    source = json.loads((args.source/'report.json').read_text())
    report = json.loads((stems/'report.json').read_text())
    n = report['frames']
    if report['rate'] != RATE or n != source['E-follow']['frames']:
        raise ValueError('expected PAR-02 at 48 kHz')

    def load(path):
        return read(path, 0, n).astype(np.float64)

    dry = load(args.source/'E-follow.wav')
    side = load(stems/'scatter.wav') * source['gain']
    voltage = load(stems/'voltage.wav') * source['gain']
    np.testing.assert_array_equal(side[:, 0], -side[:, 1])
    mixes = {'A-Homecoming': dry, 'B-Scatter': dry+side, 'C-Sugar-Circuit': dry+side+voltage}
    gain = .87 / max(np.max(np.abs(x)) for x in mixes.values())
    stats = {'common_gain': float(gain)}
    for name, mix in mixes.items():
        x = mix*gain
        if not np.isfinite(x).all():
            raise ValueError(name)
        np.testing.assert_array_equal(mix[n*7//8+1:], dry[n*7//8+1:])
        write(root/(name+'.wav'), x)
        stats[name] = dict(rms=float(np.mean(x*x)**.5), side_rms=float(np.std(x[:,0]-x[:,1])/2))
    a, b, c = [load(root/(name+'.wav')) for name in mixes]
    error = float(np.max(np.abs(a.sum(axis=1)-b.sum(axis=1)))*2**23)
    if error > 2:
        raise ValueError('fold-down mismatch')
    stats['mono_sum_error_pcm24'] = error
    write(root/'Sugar-Circuit.mp3', c)
    # Four bars in the middle of each take. A short fade avoids cut clicks.
    parts = []
    for mix in (a, b, c):
        clip = mix[n//2:round(n*.75)].copy()
        fade = np.linspace(0, 1, 240)[:, None]
        clip[:240] *= fade
        clip[-240:] *= fade[::-1]
        parts.append(clip)
    write(root/'Compare-ABC.mp3', np.concatenate(parts))
    (root/'listening.json').write_text(json.dumps(stats, indent=2))


if __name__ == '__main__':
    main()
