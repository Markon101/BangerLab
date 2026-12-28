"""Render one or more PAR-03 seed recipes with replayable bundles and listening copies."""
import argparse
import hashlib
import json
from pathlib import Path
import shlex
import subprocess

import numpy as np

from parallax import RATE, read
from sugar_circuit import write


# Title, seed, composer, bars, genre, creativity, extra score flags, stems,
# width, speed, Voltage level and pulse-to-saw morph.
RECIPES = [
    ('01-Candy-Rush', 27481, 'kinetic', 20, 'hyperpop:0.86,progressive:0.14',
     .88, '--key-strength .38', 'pilot,vocal,common-tones', .98, 1.4, .76, .83),
    ('02-Static-Kiss', 90517, 'kinetic', 20, 'hyperpop:0.86,progressive:0.14',
     .88, '--key-strength .38', 'pilot,vocal,common-tones', .98, 1.4, .76, .83),
    ('03-Vinyl-Teeth', 39107, 'monolith', 16, 'industrial:0.75,hyperpop:0.25',
     .9, '', 'lead,focus,vocal', .88, 1.75, .93, .08),
    ('04-Sideways', 61243, 'slingshot', 20, 'progressive:0.72,hyperpop:0.28',
     .76, '--memory', 'pilot,response,common-tones', .91, .82, .56, .94),
    ('05-Glass-Garden', 83059, 'nca', 16, 'ambient:0.4,progressive:0.6',
     .93, '--nca-warmup-steps 48 --nca-steps-per-bar 8 --nca-readout step --key-strength .48',
     'lead,harmony,brass', 1., .51, .39, .41),
    ('06-Blue-Hour', 14633, 'nocturne', 16, 'cinematic:0.55,ambient:0.45',
     .62, '', 'pilot,response,reflection', .94, .37, 0., .5),
]


# A second seed with precisely the same NCA settings as 05.
RECIPES.append(('07-Ice-Orchard', 42871, *RECIPES[4][2:]))


def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def session(root, recipe, override):
    title, seed, composer, bars, genre, creativity, extra, tracks, width, speed, synth, morph = recipe
    if override is not None:
        seed = override
    name = f'{title}-{seed}'
    folder = root/'sessions'/name
    folder.mkdir(parents=True)
    b = 'target/release/bangerlab'
    generate = [b, 'generate', '--seed', str(seed), '--bars', str(bars),
                '--composer', composer, '--genre', genre, '--creativity', str(creativity),
                '--rate', str(RATE), *shlex.split(extra), '--out', str(folder/'bundle')]
    scatter = [b, 'scatter', str(folder/'bundle'), '--tracks', tracks, '--bars', str(bars),
               '--width', str(width), '--speed', str(speed), '--synth', str(synth),
               '--morph', str(morph), '--arc', '--out', str(folder/'scatter')]
    commands = [shlex.join(cmd) for cmd in [generate, scatter]]
    replay = shlex.join(['python', '-B', 'scripts/scatter_sessions.py', '--only', title[:2],
                         '--seed', str(seed)])
    (folder/'replay.sh').write_text('#!/bin/sh\nset -eu\nexec '+replay+' "${1:?Pass a fresh output directory}"\n')
    print(name, flush=True)
    for cmd in [generate, scatter]:
        with (folder/(cmd[1]+'.json')).open('x') as f:
            subprocess.run(cmd, check=True, stdout=f)
    report = json.loads((folder/'scatter.json').read_text())
    frames = json.loads((folder/'generate.json').read_text())['frames']
    n = report['frames']
    dry = read(folder/'bundle/raw.wav', 0, frames)
    wet = dry.copy()
    wet[:n] = read(folder/'scatter/mix.wav', 0, n)
    np.testing.assert_array_equal(wet[n*7//8+1:], dry[n*7//8+1:])
    if not np.isfinite(wet).all() or not report['scatter_rms'] > 0:
        raise ValueError('missing signal or motion')
    gain = .86 / max(np.max(np.abs(dry)), np.max(np.abs(wet)))
    output = folder/'processed.wav'
    write(folder/'original.wav', dry*gain)
    write(output, wet*gain)
    write(root/(name+'.mp3'), wet*gain)
    # Audition eight seconds at the same relative point, excluding the six-second tail.
    start = round(.39*n)
    entry = dict(name=name, seed=seed, composer=composer, genre=genre, bars=bars,
                 commands=commands, replay=replay+' NEW_DIRECTORY', gain=float(gain),
                 frames=frames, preview_frame=start, scatter=report,
                 processed_sha256=digest(output), score_sha256=digest(folder/'bundle/score.json'))
    (folder/'recipe.json').write_text(json.dumps(entry, indent=2))
    return entry


def sampler(root, catalogue):
    clips = []
    for entry in catalogue:
        start = entry['preview_frame']
        path = root/'sessions'/entry['name']/'processed.wav'
        clip = read(path, start, start+8*RATE).copy()
        fade = np.linspace(0, 1, 960)[:, None]
        clip[:960] *= fade
        clip[-960:] *= fade[::-1]
        clips.append(clip)
    write(root/'00-Sampler.mp3', np.concatenate(clips))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    parser.add_argument('--only', choices=[r[0][:2] for r in RECIPES])
    parser.add_argument('--seed', type=int)
    args = parser.parse_args()
    if args.seed is not None and not args.only:
        parser.error('--seed requires --only')
    root = args.directory
    root.mkdir(parents=True)
    catalogue = []
    for recipe in RECIPES:
        if args.only and not recipe[0].startswith(args.only):
            continue
        entry = session(root, recipe, args.seed)
        catalogue.append(entry)
        (root/'seeds.json').write_text(json.dumps(catalogue, indent=2))
    if len(catalogue) > 1:
        sampler(root, catalogue)


if __name__ == '__main__':
    main()
