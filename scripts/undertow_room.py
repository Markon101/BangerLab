"""Arrange a stereo return from each take's own held lead. No sample library."""
import argparse
import json
from pathlib import Path
import random

import numpy as np

from parallax import RATE, BAR, read
from sugar_circuit import write


def clock(score):
    """Single-origin integer ticks with the same nearest-frame rule as Score."""
    tempo = score['tempo_us']

    def frame(tick):
        return (tick * tempo * RATE + 480_000_000) // 960_000_000

    return frame


def reprise(score, source):
    """Cut one earlier sustained vowel into a second, syncopated hook."""
    frame = clock(score)

    notes = score['tracks'][0]['notes']
    wet = np.zeros_like(source)
    log = []
    for section in score['sections']:
        if section['kind'] != 'return':
            continue
        start = section['start_bar']*BAR
        old = [n for n in notes if n['tick']+n['duration'] < start and n['duration'] >= 2400]
        if not old:
            continue
        # Bring back an earlier exposed landing. Its pitch is the hook anchor.
        vowel = old[0]
        midi = vowel['pitch']['midi']
        src = frame(vowel['tick']+300)
        pool = source[src:frame(vowel['tick']+vowel['duration'])].mean(axis=1)
        # Limit resampling bandwidth before pitching the vocal slice up.
        kernel = np.hanning(9)
        pool = np.convolve(pool, kernel/kernel.sum(), mode='same')
        base = midi+4
        first = next(h for h in score['harmony'] if h['tick']<=start<h['tick']+h['duration'])
        anchor = min([p+o for p in first['voicing'] for o in (-12,0,12)], key=lambda p: abs(p-base))
        sequence = [(380, 350, 0), (835, 210, 0), (1230, 1310, 3),
                    (3180, 470, 0), (4370, 1610, -2)]
        for cycle in range(0, section['bars'], 2):
            for slot, (off, length, delta) in enumerate(sequence):
                tick = start + cycle*BAR + off
                if tick+length > start + section['bars']*BAR:
                    break
                if cycle%4 and slot==1:
                    continue
                harmony = next(h for h in score['harmony'] if h['tick']<=tick<h['tick']+h['duration'])
                target = anchor+delta
                if slot == 4:
                    target = min([p+o for p in harmony['voicing'] for o in (-12,0,12)],
                                 key=lambda p: abs(p-target))
                dest = frame(tick)
                count = min(frame(tick+length)-dest,int((len(pool)-1)/2**((target-midi+.1)/12)))
                t = np.arange(count)/RATE
                ramp = np.linspace(0., 1., count)
                factor = 2.**((target-midi-1.1*np.exp(-t*22.)+.04*np.sin(32*t))/12.)
                piece = np.interp(np.cumsum(factor),np.arange(len(pool)),pool)
                piece *= np.minimum(1.,t*80)*np.minimum(1.,(1.-ramp)*4)**2
                occupied = any(n['tick']<tick+length and n['tick']+n['duration']>tick for n in notes)
                pan = (-1 if slot%2 else 1)*.24
                level = .38 if occupied else .85
                wet[dest:dest+count] += (piece*level)[:,None] * np.array([1+pan,1-pan])
                log.append(dict(source=src, dest=dest, samples=count, target=target, level=level))
    return wet, log


def clouds(score, source, activity):
    """Overlap grains from previously sung notes. Record each source and destination."""
    if score.get('timing'):
        raise ValueError('constant conductor required')
    if score['meter'] != [4, 4]:
        raise ValueError('expected 4/4')
    frame = clock(score)

    notes = score['tracks'][0]['notes']
    rng = random.Random(f"undertow.clouds.{score['seed']}")
    wet = np.zeros((len(source), 2), dtype=np.float32)
    log = []
    for i, note in enumerate(notes):
        a, b = note['tick'], note['tick']+note['duration']
        if note['duration'] < 2250:
            continue
        upcoming = next((x for x in activity if x['kicks'] and b < x['bar']*BAR < b+BAR), None)
        next_tick = notes[i+1]['tick'] if i+1 < len(notes) else score['bars']*BAR
        finish = min(upcoming['bar']*BAR, next_tick) if upcoming else next_tick
        stop = min(finish, b+3150)
        if stop-b < 450:
            continue
        start, end = frame(b), frame(stop)
        # Stretch the last vowel, approach a pitch of the destination chord.
        chord = next(x for x in score['harmony'] if x['tick'] <= stop-1 < x['tick']+x['duration'])
        midi = note['pitch']['midi']
        pcs = {p % 12 for p in chord['voicing']} | {chord['root'] % 12}
        offsets = [j for j in range(-5, 6) if (midi+j)%12 in pcs]
        shift = min(offsets, key=abs, default=0)
        # Reserve a clean gap immediately before a drum entrance.
        if upcoming:
            end -= int(.085*RATE)
        if end-start < .16*RATE:
            continue
        pool = source[frame(a+460):start].mean(axis=1)
        pool_frames = np.arange(len(pool))
        envelope = np.linspace(0., 1., end-start)
        swell = np.sin(np.pi*envelope**(2.4 if upcoming else 1.35))**.75
        out = np.zeros((end-start, 2))
        # The low shadow and upper reflection move in opposite directions.
        for voice, semitones in enumerate((0, 12+shift, shift-12)):
            for origin in range(0, len(out), RATE//25):
                length = min(round(RATE*rng.uniform(.105, .24)), len(out)-origin)
                frac = origin/len(out)
                ratio = 2.**((semitones+rng.uniform(-.13,.13))/12.)
                index = np.arange(length)*ratio
                index += rng.uniform(0., max(0., len(pool)-index[-1]-2))
                grain = np.interp(index, pool_frames, pool, right=0.)
                pan = (1 if voice == 1 else -1)*.96*np.sin(np.pi*(frac*1.34+i*.47))
                grain *= np.hanning(length)*[.52,.34,.21][voice]
                out[origin:origin+length,0] += grain*(1+pan)
                out[origin:origin+length,1] += grain*(1-pan)
        wet[start:end] += out*swell[:,None]
        log.append(dict(note=i, midi=midi, source_end=start, end=end, shift=shift, before_kick=bool(upcoming)))
    return wet, log


def carve(backing, hook, depth):
    """Attenuate only overlapping midrange in the center of the backing.

    Measure the two audio inputs in adjacent FFT bins. Work only near
    nonzero hook samples. This is an offline, centered-window process.
    """
    size = 4096
    hop = size // 4
    window = np.hanning(size + 1)[:-1]
    bins = np.fft.rfftfreq(size, 1/RATE)
    band = np.interp(bins, [0, 160, 340, 3600, 5200], [0, 0, 1, 1, 0])
    active = np.flatnonzero(np.any(hook != 0, axis=1))
    if not depth or not len(active):
        return backing
    kernel = np.hanning(19)
    kernel /= kernel.sum()

    def energy(z):
        return np.convolve(np.abs(z)**2, kernel, mode='same')

    start = max(0, int(active[0])-size)
    stop = min(len(backing), int(active[-1])+size)
    change = np.zeros(stop-start, dtype=np.float64)
    for i in range(start, stop-size+1, hop):
        note = hook[i:i+size].mean(axis=1)
        if not np.any(note):
            continue
        music = np.fft.rfft(backing[i:i+size].mean(axis=1)*window)
        foreground = energy(np.fft.rfft(note*window))
        background = energy(music)
        region = foreground/(foreground + .003*foreground.max() + .01)
        clash = background/(background + .22*foreground + .01)
        cut = music * band * depth * region * clash
        change[i-start:i-start+size] += np.fft.irfft(cut)*window/1.5
    mix = backing.copy()
    mix[start:stop] -= change[:,None]
    return mix


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('study', type=Path)
    parser.add_argument('destination', type=Path)
    parser.add_argument('--send', type=float, default=1.)
    parser.add_argument('--hook', type=float, default=1.)
    parser.add_argument('--carve', type=float, default=0.,
                        help='hook-driven center attenuation (0..1)')
    parser.add_argument('--only', choices=('A', 'B'))
    args = parser.parse_args()
    if not 0 <= args.carve <= 1:
        parser.error('carve must be in [0,1]')
    if not all(0 <= x <= 2 for x in (args.send, args.hook)):
        parser.error('send and hook must be in [0,2]')
    args.destination.mkdir(parents=True)
    for tag in ([args.only] if args.only else ['A', 'B']):
        root = args.study/tag
        score = json.loads((root/'score.json').read_text())
        report = json.loads((root/'manifest.json').read_text())['render']
        activity = json.loads((args.study/(tag+'-trace.json')).read_text())
        if report['rate'] != RATE or score['tracks'][0]['name'] != 'lead':
            raise ValueError('expected 48 kHz Undertow bundle')
        n = report['frames']
        source = read(root/'stems/01-lead.wav', 0, n)
        wet, log = clouds(score, source, activity)
        hook, cuts = reprise(score, source)
        bed = read(root/'master.wav', 0, n) + args.send*wet
        foreground = args.hook*hook
        mix = carve(bed, foreground, args.carve) + foreground
        if not log or not np.isfinite(mix).all():
            raise ValueError('missing or nonfinite return')
        gain = min(1., .9/float(np.max(np.abs(mix))))
        path = args.destination
        write(path/(tag+'.wav'), mix*gain)
        write(path/(tag+'.mp3'), mix*gain)
        (path/(tag+'.json')).write_text(json.dumps(dict(gain=gain, send=args.send, hook=args.hook, carve=args.carve, events=log, cuts=cuts),indent=2))


if __name__ == '__main__':
    main()
