#!/usr/bin/env python3
"""Independent checks for a BangerLab float-WAV / MIDI bundle (standard library only)."""
import argparse
from contextlib import ExitStack
import json
import math
import mmap
from pathlib import Path
import random
import struct


def read_wave(path, stack):
    file = stack.enter_context(path.open("rb"))
    data = stack.enter_context(mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ))
    assert data[:4] == b"RIFF" and data[8:12] == b"WAVE"
    offset = 12
    format_info = payload = None
    while offset + 8 <= len(data):
        tag, size = struct.unpack_from("<4sI", data, offset)
        start = offset + 8
        assert start + size <= len(data)
        if tag == b"fmt ":
            fmt, channels, rate, _, align, bits = struct.unpack_from("<HHIIHH", data, start)
            if fmt == 0xFFFE:
                assert size >= 40
                fmt, = struct.unpack_from("<I", data, start + 24)
            assert (fmt, channels, align, bits) == (3, 2, 8, 32)
            format_info = rate
        elif tag == b"data":
            assert size % 8 == 0
            payload = (start, size // 8)
        offset = start + size + (size & 1)
    assert format_info and payload
    return data, payload[0], payload[1], format_info


def sample(wav, frame):
    return struct.unpack_from("<2f", wav[0], wav[1] + frame * 8)


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


def verify_midi(path, score, rate, frames):
    midi = path.read_bytes()
    header, len_header, kind, tracks, ppq = struct.unpack_from(">4sIHHH", midi)
    assert (header, len_header, kind, tracks, ppq) == (b"MThd", 6, 1, len(score["tracks"]) + 1, 960)
    clock = [{"bar": 0, "tempo_us": score["tempo_us"], "meter": score["meter"]}, *score.get("timing", [])]
    wanted_tempos, wanted_meters = [], []
    ticks = elapsed = 0
    for i, point in enumerate(clock):
        stop = clock[i+1]["bar"] if i+1 < len(clock) else score["bars"]
        num, den = point["meter"]
        wanted_tempos.append((ticks,point["tempo_us"]))
        wanted_meters.append((ticks,num,den))
        span = (stop-point["bar"])*num*ppq*4//den
        assert span > 0
        ticks += span
        elapsed += span*point["tempo_us"]
    divisor = ppq*1_000_000
    assert frames == (elapsed*rate+divisor//2)//divisor + 6*rate
    offset = 14
    notes = []
    tempos, meters = [], []
    for track in range(tracks):
        tag, size = struct.unpack_from(">4sI", midi, offset)
        assert tag == b"MTrk"
        offset += 8
        end = offset + size
        assert end <= len(midi)

        def number():
            nonlocal offset
            value = 0
            for _ in range(4):
                assert offset < end
                byte = midi[offset]
                offset += 1
                value = (value << 7) | (byte & 127)
                if byte < 128:
                    return value
            raise ValueError("invalid MIDI variable-length quantity")

        active = set()
        tick = count = 0
        terminated = False
        while offset < end:
            tick += number()
            assert tick <= ticks and offset < end
            event = midi[offset]
            offset += 1
            if event == 0xFF:
                tag = midi[offset]
                offset += 1
                n = number()
                assert offset + n <= end
                if tag == 0x2F:
                    assert tick == ticks and n == 0 and offset == end
                    terminated = True
                if tag == 0x51:
                    assert track == 0 and n == 3
                    tempos.append((tick,int.from_bytes(midi[offset:offset + n], "big")))
                if tag == 0x58:
                    assert track == 0 and n == 4
                    meters.append((tick,midi[offset],2**midi[offset+1]))
                offset += n
            elif event >> 4 == 0xC:
                assert midi[offset] < 128
                offset += 1
            else:
                assert event >> 4 in (8, 9) and offset + 2 <= end
                key, velocity = midi[offset:offset + 2]
                assert key < 128 and velocity < 128
                identity = (event & 15, key)
                if event >> 4 == 9 and velocity > 0:
                    assert identity not in active
                    active.add(identity)
                    count += 1
                else:
                    active.remove(identity)
                offset += 2
        assert terminated and not active
        notes.append(count)
    assert offset == len(midi) and tempos == wanted_tempos and meters == wanted_meters
    return {"type": kind, "tracks": tracks, "conductor_points": len(tempos), "musical_ticks": ticks, "note_on_per_track": notes}


def verify(directory):
    manifest = json.loads((directory / "manifest.json").read_text())
    score = json.loads((directory / manifest["score"]).read_text())
    with ExitStack() as stack:
        raw, master, *stems = [read_wave(directory / name, stack)
            for name in [manifest["raw"], manifest["master"], *manifest["stems"]]]
        count, rate = raw[2:]
        assert (count, rate) == (manifest["render"]["frames"], manifest["render"]["rate"])
        assert all(wav[2:] == (count, rate) for wav in [master, *stems])
        rng = random.Random(1729)
        frames = sorted({0, count - 1, *(rng.randrange(count) for _ in range(4096))})
        for i in frames:
            left, right = sample(raw, i)
            assert math.isfinite(left) and math.isfinite(right)
            assert all(math.isfinite(x) and abs(x) < 1.0 for x in sample(master, i))
            if stems:
                mix = [0.0, 0.0]
                for stem in stems:
                    mix = [f32(a + b) for a, b in zip(mix, sample(stem, i))]
                assert mix == [left, right]
        assert sample(master, count - 1) == (0.0, 0.0)
    return {"schema": 1, "frames": count, "rate": rate, "stem_count": len(stems), "checked_frames": len(frames),
        "midi": verify_midi(directory / manifest["midi"], score, rate, count)}


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("bundle", type=Path)
    print(json.dumps(verify(cli.parse_args().bundle), indent=2))
