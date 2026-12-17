"""Read-only full-mix recurrence, stereo, tempo, and loop-drift analysis for REF-01."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path

import numpy as np


def decode(path, min_seconds=261):
    data = subprocess.check_output([
        "ffmpeg", "-v", "error", "-i", str(path), "-map", "0:a:0",
        "-ar", "12000", "-ac", "2", "-f", "f32le", "-"
    ])
    x = np.frombuffer(data, dtype="<f4").reshape(-1, 2).astype(np.float64)
    if not np.isfinite(x).all() or len(x) < 12000 * min_seconds:
        raise ValueError(f"expected a finite stereo recording of at least {min_seconds} s")
    return x


def features(mono):
    frames = np.lib.stride_tricks.sliding_window_view(mono, 1200)[::240]
    window = np.hanning(1200)
    blocks = []
    for start in range(0, len(frames), 256):
        spectrum = np.abs(np.fft.rfft(frames[start:start + 256] * window))
        blocks.append(np.log(np.maximum(spectrum[:, 4:301], 1e-3)))
    return np.concatenate(blocks)


def matches(feat, start, seconds):
    # Subtract each bin's temporal mean inside each window before correlation.
    # Guard near-silent/constant windows against floating-point cancellation.
    n = round(seconds * 50)
    s0 = round(start * 50)
    ref = feat[s0:s0 + n]
    ref = ref - ref.mean(axis=0)
    norm = float(np.linalg.norm(ref))
    if norm <= 1e-9:
        raise ValueError(f"reference window at {start}s has negligible variance")
    dots = np.zeros(len(feat) - n + 1, dtype=np.float64)
    power = np.zeros_like(dots)
    for col, kernel in zip(feat.T, ref.T):
        dots += np.correlate(col, kernel, "valid")
        sums = np.cumsum(np.r_[0.0, col])
        squares = np.cumsum(np.r_[0.0, col * col])
        power += squares[n:] - squares[:-n] - (sums[n:] - sums[:-n]) ** 2 / n
    valid = power >= (1e-6 * norm * norm)
    r = np.zeros_like(dots)
    r[valid] = np.clip(dots[valid] / (norm * np.sqrt(power[valid])), -1.0, 1.0)
    times = np.arange(len(r)) / 50.0
    outside = (np.abs(times - start) >= seconds) & valid
    allowed = outside.copy()
    ranked = []
    for _ in range(5):
        i = int(np.argmax(np.where(allowed, r, -np.inf)))
        if not allowed[i]:
            break
        ranked.append([float(times[i]), round(float(r[i]), 4)])
        allowed &= np.abs(times - times[i]) >= seconds
    med = round(float(np.median(r[outside])), 4) if np.any(outside) else 0.0
    return dict(start=start, seconds=seconds, top=ranked, median=med)


def section(x, start, end):
    y = x[start * 12000:end * 12000]
    mid = y.mean(axis=1)
    side = (y[:, 0] - y[:, 1]) / 2.0

    def level(z):
        return float(10.0 * np.log10(max(1e-15, float(np.mean(z * z)))))

    # Positive spectral flux, 10 ms step. Peak lags include subdivisions.
    frames = np.lib.stride_tricks.sliding_window_view(mid, 480)[::120]
    mag = np.abs(np.fft.rfft(frames * np.hanning(480)))
    flux = np.maximum(0.0, np.diff(np.sqrt(mag), axis=0)).sum(axis=1)
    flux -= flux.mean()
    ac = np.correlate(flux, flux, "full")[len(flux) - 1:]
    ac /= max(float(ac[0]), 1e-12)
    peaks = [i for i in range(10, 101) if ac[i - 1] < ac[i] >= ac[i + 1]]
    return dict(
        span=[start, end],
        rms_dbfs=round(level(y), 2),
        side_minus_mid_db=round(level(side) - level(mid), 2),
        lags_ms_r=[[10 * i, round(float(ac[i]), 3)] for i in sorted(peaks, key=lambda i: -ac[i])[:4]],
    )


def fine_tempo(mono, start, end, lo_ms=500, hi_ms=700):
    y = mono[int(start * 12000):int(end * 12000)]
    frames = np.lib.stride_tricks.sliding_window_view(y, 480)[::60]  # 5 ms hop
    mag = np.abs(np.fft.rfft(frames * np.hanning(480)))
    flux = np.maximum(0.0, np.diff(np.sqrt(mag), axis=0)).sum(axis=1)
    flux -= flux.mean()
    ac = np.correlate(flux, flux, "full")[len(flux) - 1:]
    ac /= max(float(ac[0]), 1e-12)
    lo, hi = lo_ms // 5, hi_ms // 5 + 1
    k = lo + int(np.argmax(ac[lo:hi]))
    delta = 0.0
    if lo < k < hi - 1:
        y0, y1, y2 = float(ac[k - 1]), float(ac[k]), float(ac[k + 1])
        denom = y0 - 2.0 * y1 + y2
        if abs(denom) > 1e-12:
            delta = 0.5 * (y0 - y2) / denom
    lag_ms = (k + delta) * 5.0
    return dict(
        span=[start, end],
        beat_lag_ms=round(lag_ms, 2),
        bpm=round(60000.0 / lag_ms, 3),
        peak_r=round(float(ac[k]), 3),
    )


def loop_drift(feat, label, start_s, step_s, count):
    n = round(step_s * 50)
    vals = []
    for i in range(count):
        a = round((start_s + i * step_s) * 50)
        b = round((start_s + (i + 1) * step_s) * 50)
        if b + n > len(feat):
            break
        u = feat[a:a + n]
        v = feat[b:b + n]
        u = u - u.mean(axis=0)
        v = v - v.mean(axis=0)
        denom = float(np.linalg.norm(u) * np.linalg.norm(v))
        vals.append(round(float(np.clip(np.sum(u * v) / max(denom, 1e-12), -1.0, 1.0)), 4))
    return dict(label=label, start_s=start_s, cycle_s=step_s, consecutive_r=vals)


def stereo_and_flatness(stereo):
    mono = stereo.mean(axis=1)
    side = (stereo[:, 0] - stereo[:, 1]) / 2.0
    sr = 12000
    freqs = np.fft.rfftfreq(1024, 1.0 / sr)
    blocks = []
    active_rms = []
    active_ms = []
    for s in range(len(mono) // sr):
        m = mono[s * sr:(s + 1) * sr]
        sd = side[s * sr:(s + 1) * sr]
        rms_db = float(10.0 * np.log10(max(1e-15, float(np.mean(m * m + sd * sd)))))
        ms_db = float(10.0 * np.log10(max(1e-15, float(np.mean(sd * sd))) / max(1e-15, float(np.mean(m * m)))))
        frames = np.lib.stride_tricks.sliding_window_view(m, 1024)[::256]
        spec = np.abs(np.fft.rfft(frames * np.hanning(1024)))
        pwr = spec * spec + 1e-18
        cent = float(np.mean(np.sum(spec * freqs, axis=1) / np.maximum(np.sum(spec, axis=1), 1e-12)))
        flat = float(np.mean(np.exp(np.mean(np.log(pwr[:, 4:]), axis=1)) / np.mean(pwr[:, 4:], axis=1)))
        if rms_db > -40.0:
            active_rms.append(rms_db)
            active_ms.append(ms_db)
            blocks.append(dict(
                second=s,
                rms_dbfs=round(rms_db, 2),
                side_minus_mid_db=round(ms_db, 2),
                centroid_hz=round(cent, 1),
                flatness=round(flat, 4),
            ))
    rms_arr = np.array(active_rms)
    ms_arr = np.array(active_ms)
    return dict(
        duration_s=round(len(mono) / sr, 2),
        active_seconds=len(blocks),
        rms_dbfs_p10_p90=[round(float(np.percentile(rms_arr, 10)), 2), round(float(np.percentile(rms_arr, 90)), 2)],
        side_minus_mid_db_stats=dict(
            min=round(float(ms_arr.min()), 2),
            p10=round(float(np.percentile(ms_arr, 10)), 2),
            median=round(float(np.median(ms_arr)), 2),
            p90=round(float(np.percentile(ms_arr, 90)), 2),
            max=round(float(ms_arr.max()), 2),
            p90_minus_p10=round(float(np.percentile(ms_arr, 90) - np.percentile(ms_arr, 10)), 2),
        ),
        widest_seconds=sorted(blocks, key=lambda d: -d["side_minus_mid_db"])[:6],
        narrowest_seconds=sorted(blocks, key=lambda d: d["side_minus_mid_db"])[:6],
        highest_flatness_seconds=sorted(blocks, key=lambda d: -d["flatness"])[:8],
    )


def novelty_peaks(feat, count=12):
    n5 = (len(feat) // 10) * 10
    f5 = feat[:n5].reshape(-1, 10, feat.shape[1]).mean(axis=1)
    f5 = f5 - f5.mean(axis=1, keepdims=True)
    f5 = f5 / np.maximum(np.linalg.norm(f5, axis=1, keepdims=True), 1e-12)
    sim = f5 @ f5.T
    half = 20  # 4 s at 5 Hz
    g = np.exp(-0.5 * (np.arange(-half, half) / (half / 2.5)) ** 2)
    k1 = np.r_[-np.ones(half), np.ones(half)]
    kernel = np.outer(k1, k1) * np.outer(g, g)
    nov = np.zeros(len(f5), dtype=np.float64)
    for i in range(half, len(f5) - half):
        nov[i] = float(np.sum(sim[i - half:i + half, i - half:i + half] * kernel))
    mask = np.ones(len(nov), dtype=bool)
    mask[:half] = False
    mask[-half:] = False
    peaks = []
    for _ in range(count):
        idx = int(np.argmax(np.where(mask, nov, -np.inf)))
        if not mask[idx] or nov[idx] <= 0.0:
            break
        peaks.append([round(idx / 5.0, 1), round(float(nov[idx]), 2)])
        mask[max(0, idx - 20):min(len(mask), idx + 21)] = False
    return sorted(peaks)


def analyze_ref01(path):
    stereo = decode(path, min_seconds=261)
    mono = stereo.mean(axis=1)
    feat = features(mono)
    refs = [(19.5, 4), (43, 2), (57.5, 4), (57.5, 8), (95, 4), (183, 3), (208, 2)]
    spans = [
        (0, 19), (20, 29), (30, 43), (44, 55), (58, 74), (76, 94), (96, 130),
        (134, 180), (182, 186), (187, 196), (198, 207), (208, 213), (215, 224),
        (228, 248), (253, 260),
    ]
    tempo_spans = [
        (20, 42), (44, 56), (58, 74), (76, 94), (96, 130),
        (134, 180), (182, 196), (198, 224), (228, 248), (253, 260),
    ]
    drifts = [
        loop_drift(feat, "intro_pluck_2bar", 19.5, 4.8, 4),
        loop_drift(feat, "verse1_groove_4bar", 96.0, 9.6, 3),
        loop_drift(feat, "verse2_groove_4bar", 134.4, 9.6, 4),
        loop_drift(feat, "outro_groove_4bar", 228.0, 9.6, 2),
    ]
    return dict(
        mode="ref01",
        sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
        recurrence=[matches(feat, *r) for r in refs],
        sections=[section(stereo, *s) for s in spans],
        tempo_drift=[fine_tempo(mono, *s) for s in tempo_spans],
        loop_drift=drifts,
        stereo_summary=stereo_and_flatness(stereo),
        novelty_peaks_s=novelty_peaks(feat, count=12),
    )


def analyze_sto01(path):
    stereo = decode(path, min_seconds=220)
    mono = stereo.mean(axis=1)
    feat = features(mono)
    refs = [(0.0, 4), (97.0, 4), (97.0, 8), (179.0, 4)]
    drifts = [
        loop_drift(feat, "drop1_4bar", 97.0, 6.316, 4),
        loop_drift(feat, "return_4bar", 166.0, 6.316, 4),
    ]
    return dict(
        mode="sto01-control",
        sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
        recurrence=[matches(feat, *r) for r in refs],
        loop_drift=drifts,
        stereo_summary=stereo_and_flatness(stereo),
        novelty_peaks_s=novelty_peaks(feat, count=12),
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("audio", type=Path)
    parser.add_argument("--mode", choices=("ref01", "sto01-control"), default="ref01")
    args = parser.parse_args()
    out = analyze_ref01(args.audio) if args.mode == "ref01" else analyze_sto01(args.audio)
    print(json.dumps(out, indent=2, allow_nan=False))
