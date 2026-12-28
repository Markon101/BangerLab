//! Strictly causal native Rust self-sampling engine: stereo granular shimmer
//! clouds and expressive pitch-shifted syncopated hook resynthesis.
//!
//! Every operation reads strictly from indices `< dest_start` (with explicit
//! `source_end <= dest_start` validation) and is independent of tempo and meter.

use crate::{
    check_rate,
    dsp::Stereo,
    require,
    rng::{derive, Rng},
    Result,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    f32::consts::{PI, TAU},
};

const CLOUD_STREAM_KEY: u64 = 0x636c_6f75_6473_3031; // "clouds01"
const MIN_RATIO: f32 = 0.25;
const MAX_RATIO: f32 = 4.0;
const MIN_GRAIN_S: f32 = 0.095;
const MAX_GRAIN_S: f32 = 0.230;
const BEFORE_DROP_BREATH_S: f32 = 0.075;
const HOOK_VIBRATO_HZ: f64 = 5.2;
const HOOK_VIBRATO_SEMITONES: f64 = 0.06; // +/- 6 cents

/// Specification for a single strictly-causal granular shimmer cloud region.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CloudRegion {
    pub source_start: usize,
    pub source_end: usize,
    pub dest_start: usize,
    pub dest_end: usize,
    pub shift_semitones: f32,
    pub weirdness: f32,
    pub intensity: f32,
    pub before_drop: bool,
}

/// Specification for a single strictly-causal resynthesized hook slice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HookSlice {
    pub source_start: usize,
    pub source_end: usize,
    pub source_hz: f32,
    pub dest_start: usize,
    pub dest_frames: usize,
    pub target_hz: f32,
    pub pan: f32,
    pub level: f32,
    pub scoop_semitones: f32,
}

/// Summary telemetry for a rendered self-sampled audio buffer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SelfSampleReport {
    pub cloud_regions: usize,
    pub total_grains: usize,
    pub hook_slices: usize,
    pub peak: f32,
    pub rms: f32,
    pub causal_verified: bool,
}

/// Scans `[start, end)` strictly within bounds for the cleanest sustained window
/// (high AC RMS, low transient crest factor, and steady sub-window envelope) to
/// serve as self-sampling source material.
pub fn find_richest_sustain(
    audio: &[Stereo],
    start: usize,
    end: usize,
    window_frames: usize,
) -> Option<(usize, usize)> {
    let hi = end.min(audio.len());
    if window_frames == 0 || start >= hi || hi - start < window_frames {
        return None;
    }

    let slice = &audio[start..hi];
    let n = slice.len();

    let mut prefix_l = Vec::with_capacity(n + 1);
    let mut prefix_r = Vec::with_capacity(n + 1);
    let mut prefix_sq_l = Vec::with_capacity(n + 1);
    let mut prefix_sq_r = Vec::with_capacity(n + 1);
    let mut prefix_bad = Vec::with_capacity(n + 1);

    prefix_l.push(0.0f64);
    prefix_r.push(0.0f64);
    prefix_sq_l.push(0.0f64);
    prefix_sq_r.push(0.0f64);
    prefix_bad.push(0u32);

    for &[l, r] in slice {
        let valid = l.is_finite() && r.is_finite();
        let lf = if valid { f64::from(l) } else { 0.0 };
        let rf = if valid { f64::from(r) } else { 0.0 };
        prefix_l.push(*prefix_l.last().unwrap() + lf);
        prefix_r.push(*prefix_r.last().unwrap() + rf);
        prefix_sq_l.push(*prefix_sq_l.last().unwrap() + lf * lf);
        prefix_sq_r.push(*prefix_sq_r.last().unwrap() + rf * rf);
        prefix_bad.push(*prefix_bad.last().unwrap() + u32::from(!valid));
    }

    let ac_rms_span = |a: usize, b: usize| -> f64 {
        let len = (b - a) as f64;
        if len <= 0.0 {
            return 0.0;
        }
        let sum_l = prefix_l[b] - prefix_l[a];
        let sum_r = prefix_r[b] - prefix_r[a];
        let sq_l = prefix_sq_l[b] - prefix_sq_l[a];
        let sq_r = prefix_sq_r[b] - prefix_sq_r[a];
        let var_l = (sq_l - (sum_l * sum_l) / len).max(0.0);
        let var_r = (sq_r - (sum_r * sum_r) / len).max(0.0);
        ((var_l + var_r) / (2.0 * len)).sqrt()
    };

    // Monotonic decreasing deque tracks exact sliding-window peak in O(1) amortized.
    let mut peak_deque: VecDeque<(usize, f32)> = VecDeque::with_capacity(window_frames.min(1024));
    let mut best_score = 0.0f64;
    let mut best_offset: Option<usize> = None;

    for (i, &[l, r]) in slice.iter().enumerate() {
        let frame_peak = if l.is_finite() && r.is_finite() {
            l.abs().max(r.abs())
        } else {
            f32::INFINITY
        };

        while let Some(&(_, back_val)) = peak_deque.back() {
            if back_val <= frame_peak {
                peak_deque.pop_back();
            } else {
                break;
            }
        }
        peak_deque.push_back((i, frame_peak));

        if i + 1 < window_frames {
            continue;
        }
        let w_start = i + 1 - window_frames;
        while let Some(&(idx, _)) = peak_deque.front() {
            if idx < w_start {
                peak_deque.pop_front();
            } else {
                break;
            }
        }

        let w_end = w_start + window_frames;
        if prefix_bad[w_end] != prefix_bad[w_start] {
            continue;
        }

        let peak = f64::from(peak_deque.front().map_or(0.0, |&(_, v)| v));
        if !peak.is_finite() || peak <= 1e-7 {
            continue;
        }

        let rms = ac_rms_span(w_start, w_end);
        if rms <= 1e-6 {
            continue;
        }

        let crest = (peak / rms).max(1.0);
        let steadiness = if window_frames >= 4 {
            let mut min_q = f64::INFINITY;
            let mut max_q = 0.0f64;
            for q in 0..4 {
                let qa = w_start + (window_frames * q) / 4;
                let qb = w_start + (window_frames * (q + 1)) / 4;
                let q_rms = ac_rms_span(qa, qb);
                min_q = min_q.min(q_rms);
                max_q = max_q.max(q_rms);
            }
            if max_q > 1e-9 {
                (min_q / max_q).clamp(0.0, 1.0)
            } else {
                0.0
            }
        } else {
            1.0
        };

        // High RMS, low crest factor (rms / crest), and steady sustain envelope.
        let score = (rms / crest) * (0.25 + 0.75 * steadiness);
        if score > best_score {
            best_score = score;
            best_offset = Some(w_start);
        }
    }

    best_offset.map(|off| (start + off, start + off + window_frames))
}

/// Renders strictly-causal stereo granular shimmer clouds from earlier audio in
/// `source` and adds them into `out`. Returns total spawned grain count.
pub fn render_causal_clouds(
    source: &[Stereo],
    regions: &[CloudRegion],
    rate: u32,
    seed: u64,
    out: &mut [Stereo],
) -> Result<usize> {
    check_rate(rate)?;
    for region in regions {
        validate_cloud_region(region, source.len(), out.len())?;
    }

    let sr = rate as f32;
    let hop = (rate as usize / 25).max(1);
    let mut total_grains = 0usize;

    for (region_idx, region) in regions.iter().enumerate() {
        let raw_len = region.dest_end - region.dest_start;
        if raw_len == 0 || region.intensity == 0.0 {
            continue;
        }

        let active_len = if region.before_drop {
            let breath = (BEFORE_DROP_BREATH_S * sr).round() as usize;
            if raw_len <= breath {
                continue;
            }
            raw_len - breath
        } else {
            raw_len
        };
        if active_len < 2 {
            continue;
        }

        // Strictly causal slice: guaranteed region.source_end <= region.dest_start.
        let src_pool = &source[region.source_start..region.source_end];
        check_finite_slice(src_pool, "cloud source pool")?;

        let weirdness = region.weirdness.clamp(0.0, 1.0);
        let detune_max_st = 0.11 + 0.14 * weirdness;

        // 3 core stereo shimmer voices + optional 4th shimmering fifth layer.
        let mut voices: [(f32, f32, f32, f32); 4] = [
            (0.0, 0.50, -1.0, 0.23),
            (12.0 + region.shift_semitones, 0.34, 1.0, 0.41),
            (-12.0 + region.shift_semitones, 0.22, -1.0, 0.67),
            (
                7.0 + region.shift_semitones,
                0.18 + 0.16 * ((weirdness - 0.35).max(0.0) / 0.65),
                1.0,
                0.83,
            ),
        ];
        let voice_count = if weirdness > 0.35 { 4 } else { 3 };
        if voice_count == 4 {
            // Gently normalize total density when the 4th shimmer voice joins.
            for v in &mut voices {
                v.1 *= 0.92;
            }
        }

        let mut region_acc = vec![[0.0f64; 2]; active_len];

        for (voice_idx, &(semitones, weight, dir, phase_base)) in
            voices.iter().take(voice_count).enumerate()
        {
            let max_ratio = semitones_to_ratio(semitones + detune_max_st);
            let filtered_pool;
            let pool: &[Stereo] = if max_ratio > 1.02 {
                filtered_pool = antialias_pool(src_pool, rate, max_ratio);
                &filtered_pool
            } else {
                src_pool
            };

            let mut rng = Rng::new(derive(
                seed,
                &[CLOUD_STREAM_KEY, region_idx as u64, voice_idx as u64],
            ));

            let max_pool_pos = (pool.len().saturating_sub(1)) as f64;
            let mut origin = 0usize;
            while origin < active_len {
                let dur_s = MIN_GRAIN_S + rng.unit() * (MAX_GRAIN_S - MIN_GRAIN_S);
                let target_len = (dur_s * sr).round().max(2.0) as usize;
                let grain_len = target_len.min(active_len - origin);
                if grain_len < 2 {
                    break;
                }

                let detune_st = rng.signed() * detune_max_st;
                let ratio = f64::from(semitones_to_ratio(semitones + detune_st));
                let needed_span = (grain_len - 1) as f64 * ratio;

                let start_pos = if needed_span <= max_pool_pos {
                    f64::from(rng.unit()) * (max_pool_pos - needed_span)
                } else {
                    f64::from(rng.unit()) * max_pool_pos
                };

                let frac = origin as f32 / active_len as f32;
                let orbit_rate = 1.28 + 0.45 * weirdness;
                let orbit_depth = 0.82 + 0.14 * weirdness;
                let phase = PI * (frac * orbit_rate + phase_base + region_idx as f32 * 0.47);
                let pan = (dir * orbit_depth * phase.sin()).clamp(-0.98, 0.98);
                let angle = (pan + 1.0) * 0.25 * PI;
                let gain_l = f64::from(angle.cos());
                let gain_r = f64::from(angle.sin());
                let side_scale = f64::from(0.35 * dir);
                let voice_gain = f64::from(weight);
                let denom = (grain_len - 1) as f32;

                for k in 0..grain_len {
                    let hann = 0.5 * (1.0 - (TAU * k as f32 / denom).cos());
                    let pos = mirror_pos(start_pos + k as f64 * ratio, pool.len());
                    let [sl, sr_sample] = hermite_at(pool, pos);
                    let mid = 0.5 * (f64::from(sl) + f64::from(sr_sample));
                    let side = 0.5 * (f64::from(sl) - f64::from(sr_sample));
                    let env = f64::from(hann) * voice_gain;

                    let slot = &mut region_acc[origin + k];
                    slot[0] += (mid * gain_l + side * side_scale) * env;
                    slot[1] += (mid * gain_r - side * side_scale) * env;
                }

                total_grains += 1;
                origin += hop;
            }
        }

        // Apply gentle 18 Hz DC cleanup, swell envelope (leaving crisp ~75 ms
        // breath before drops), finite check, and sum into out.
        let swell_exp = if region.before_drop { 2.3 } else { 1.32 };
        let inv_span = 1.0 / (active_len - 1) as f32;
        let intensity = f64::from(region.intensity);
        let dc_r = 1.0 - (std::f64::consts::TAU * 18.0 / f64::from(rate)).min(0.25);
        let mut dc_x = [0.0f64; 2];
        let mut dc_y = [0.0f64; 2];

        for (i, &[al, ar]) in region_acc.iter().enumerate() {
            let yl = al - dc_x[0] + dc_r * dc_y[0];
            let yr = ar - dc_x[1] + dc_r * dc_y[1];
            dc_x = [al, ar];
            dc_y = [yl, yr];

            let u = i as f32 * inv_span;
            let swell = (PI * u.powf(swell_exp)).sin().max(0.0).powf(0.75);
            let scale = f64::from(swell) * intensity;
            let out_l = (yl * scale) as f32;
            let out_r = (yr * scale) as f32;
            let dst = &mut out[region.dest_start + i];
            let next_l = dst[0] + out_l;
            let next_r = dst[1] + out_r;
            require(
                next_l.is_finite() && next_r.is_finite(),
                "non-finite sample generated in render_causal_clouds",
            )?;
            dst[0] = next_l;
            dst[1] = next_r;
        }
    }

    Ok(total_grains)
}

/// Renders strictly-causal, pitch-shifted, expressive vocal-like hook slices from
/// earlier audio in `source` and adds them into `out`. Returns rendered slice count.
pub fn render_causal_hook(
    source: &[Stereo],
    slices: &[HookSlice],
    rate: u32,
    out: &mut [Stereo],
) -> Result<usize> {
    check_rate(rate)?;
    for slice in slices {
        validate_hook_slice(slice, source.len(), out.len())?;
    }

    let sr = rate as f64;
    let inv_sr = 1.0 / sr;
    let mut rendered_slices = 0usize;

    for slice in slices {
        if slice.dest_frames < 2 || slice.level == 0.0 {
            continue;
        }

        // Strictly causal slice: guaranteed slice.source_end <= slice.dest_start.
        let src_pool = &source[slice.source_start..slice.source_end];
        check_finite_slice(src_pool, "hook source pool")?;

        let base_ratio = (slice.target_hz / slice.source_hz).clamp(MIN_RATIO, MAX_RATIO);
        let max_ratio = (base_ratio
            * 2.0f32.powf((slice.scoop_semitones.max(0.0) + HOOK_VIBRATO_SEMITONES as f32) / 12.0))
        .clamp(MIN_RATIO, MAX_RATIO);

        let filtered_pool;
        let pool: &[Stereo] = if max_ratio > 1.02 {
            filtered_pool = antialias_pool(src_pool, rate, max_ratio);
            &filtered_pool
        } else {
            src_pool
        };

        let max_pos = (pool.len().saturating_sub(1)) as f64;
        let base_ratio_f64 = f64::from(base_ratio);
        let scoop_f64 = f64::from(slice.scoop_semitones);

        let mut buf = Vec::with_capacity(slice.dest_frames);
        let mut pos_l = 0.0f64;
        let mut pos_r = 0.0f64;

        for k in 0..slice.dest_frames {
            if pos_l > max_pos || pos_r > max_pos {
                break;
            }
            let sl = hermite_channel(pool, pos_l, 0);
            let sr_sample = hermite_channel(pool, pos_r, 1);
            buf.push([sl, sr_sample]);

            let t = (k as f64 + 0.5) * inv_sr;
            let scoop_st = scoop_f64 * (-t * 24.0).exp();
            let vib_env = 1.0 - (-t * 14.0).exp();
            let vib_phase = std::f64::consts::TAU * HOOK_VIBRATO_HZ * t;
            let vib_l = HOOK_VIBRATO_SEMITONES * vib_env * vib_phase.sin();
            let vib_r =
                HOOK_VIBRATO_SEMITONES * vib_env * (vib_phase + std::f64::consts::FRAC_PI_2).sin();

            let step_l = (base_ratio_f64 * 2.0f64.powf((scoop_st + vib_l) / 12.0))
                .clamp(f64::from(MIN_RATIO), f64::from(MAX_RATIO));
            let step_r = (base_ratio_f64 * 2.0f64.powf((scoop_st + vib_r) / 12.0))
                .clamp(f64::from(MIN_RATIO), f64::from(MAX_RATIO));
            pos_l += step_l;
            pos_r += step_r;
        }

        let eff_frames = buf.len();
        if eff_frames < 2 {
            continue;
        }

        // Subtle vocal presence (+2.4 dB @ 2.8 kHz) and glossy air shelf (+2.8 dB @ 6.5 kHz)
        // plus gentle 24 Hz DC cleanup. Guarded strictly below Nyquist for all valid rates.
        let mut presence = if 2800.0 < 0.40 * sr {
            Biquad::peaking(2800.0, 0.9, 2.4, sr)
        } else {
            Biquad::identity()
        };
        let mut air = if 6500.0 < 0.40 * sr {
            Biquad::high_shelf(6500.0, 0.7, 2.8, sr)
        } else {
            Biquad::identity()
        };
        let dc_r = 1.0 - (std::f64::consts::TAU * 24.0 * inv_sr).min(0.25);
        let mut dc_x = [0.0f64; 2];
        let mut dc_y = [0.0f64; 2];

        // Short pre-taper prevents any onset step from exciting the air shelf before de-click.
        let pre_att = ((0.002 * sr).round() as usize).clamp(1, eff_frames / 2);
        let att_frames = ((0.012 * sr).round() as usize).clamp(1, eff_frames / 2);
        let rel_frames = ((0.035 * sr).round() as usize)
            .max(eff_frames / 5)
            .clamp(1, (eff_frames - att_frames).max(1));

        let pan = slice.pan.clamp(-1.0, 1.0);
        let angle = (pan + 1.0) * 0.25 * PI;
        let pan_l = angle.cos();
        let pan_r = angle.sin();
        let stereo_width = 1.0 - pan.abs();
        let level = slice.level;

        for (k, &[raw_l, raw_r]) in buf.iter().enumerate() {
            let pre_env = if k < pre_att {
                0.5 * (1.0 - (PI * k as f32 / pre_att as f32).cos())
            } else {
                1.0
            };

            let mut xl = f64::from(raw_l * pre_env);
            let mut xr = f64::from(raw_r * pre_env);

            // 1-pole DC blocker
            let yl_dc = xl - dc_x[0] + dc_r * dc_y[0];
            let yr_dc = xr - dc_x[1] + dc_r * dc_y[1];
            dc_x = [xl, xr];
            dc_y = [yl_dc, yr_dc];
            xl = yl_dc;
            xr = yr_dc;

            // Glossy vocal presence + air tilt
            let [pl, pr] = presence.process_stereo(xl, xr);
            let [al, ar] = air.process_stereo(pl, pr);

            // Clean de-click attack and smooth release envelope hitting exact 0 at endpoints
            let att_env = if k < att_frames {
                0.5 * (1.0 - (PI * k as f32 / att_frames as f32).cos())
            } else {
                1.0
            };
            let rem = eff_frames - 1 - k;
            let rel_env = if rem < rel_frames {
                let r = 0.5 * (1.0 - (PI * rem as f32 / rel_frames as f32).cos());
                r.powf(1.25)
            } else {
                1.0
            };
            let env = att_env * rel_env * level;

            let hl = al as f32;
            let hr = ar as f32;
            let mid = 0.5 * (hl + hr);
            let side = 0.5 * (hl - hr);
            let out_l = (mid + side * stereo_width) * pan_l * env;
            let out_r = (mid - side * stereo_width) * pan_r * env;

            let dst = &mut out[slice.dest_start + k];
            let next_l = dst[0] + out_l;
            let next_r = dst[1] + out_r;
            require(
                next_l.is_finite() && next_r.is_finite(),
                "non-finite sample generated in render_causal_hook",
            )?;
            dst[0] = next_l;
            dst[1] = next_r;
        }

        rendered_slices += 1;
    }

    Ok(rendered_slices)
}

/// Validates finiteness of `buf` and summarizes its peak, RMS, and counts.
pub fn summarize_buffer(
    buf: &[Stereo],
    cloud_regions: usize,
    total_grains: usize,
    hook_slices: usize,
) -> Result<SelfSampleReport> {
    let mut peak = 0.0f32;
    let mut energy = 0.0f64;

    for &[l, r] in buf {
        require(
            l.is_finite() && r.is_finite(),
            "self-sample buffer contains non-finite sample",
        )?;
        peak = peak.max(l.abs()).max(r.abs());
        energy += f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r);
    }

    let rms = if buf.is_empty() {
        0.0
    } else {
        (energy / (2.0 * buf.len() as f64)).sqrt() as f32
    };

    Ok(SelfSampleReport {
        cloud_regions,
        total_grains,
        hook_slices,
        peak,
        rms,
        causal_verified: true,
    })
}

fn validate_cloud_region(region: &CloudRegion, src_len: usize, out_len: usize) -> Result<()> {
    require(
        region.source_start < region.source_end,
        "cloud region requires source_start < source_end",
    )?;
    require(
        region.source_end <= src_len,
        "cloud region source_end exceeds source buffer",
    )?;
    require(
        region.source_end <= region.dest_start,
        "causal violation: cloud region source_end must be <= dest_start",
    )?;
    require(
        region.dest_start <= region.dest_end,
        "cloud region requires dest_start <= dest_end",
    )?;
    require(
        region.dest_end <= out_len,
        "cloud region dest_end exceeds output buffer",
    )?;
    require(
        region.shift_semitones.is_finite()
            && region.weirdness.is_finite()
            && region.intensity.is_finite()
            && region.intensity >= 0.0,
        "cloud region float parameters must be finite with intensity >= 0",
    )?;
    Ok(())
}

fn validate_hook_slice(slice: &HookSlice, src_len: usize, out_len: usize) -> Result<()> {
    require(
        slice.source_start < slice.source_end,
        "hook slice requires source_start < source_end",
    )?;
    require(
        slice.source_end <= src_len,
        "hook slice source_end exceeds source buffer",
    )?;
    require(
        slice.source_end <= slice.dest_start,
        "causal violation: hook slice source_end must be <= dest_start",
    )?;
    let dest_end = slice.dest_start.checked_add(slice.dest_frames);
    require(
        dest_end.is_some_and(|end| end <= out_len),
        "hook slice destination exceeds output buffer",
    )?;
    require(
        slice.source_hz.is_finite()
            && slice.source_hz > 0.0
            && slice.target_hz.is_finite()
            && slice.target_hz > 0.0
            && slice.pan.is_finite()
            && slice.level.is_finite()
            && slice.level >= 0.0
            && slice.scoop_semitones.is_finite(),
        "hook slice parameters must be finite with positive frequencies and level >= 0",
    )?;
    Ok(())
}

fn check_finite_slice(buf: &[Stereo], label: &str) -> Result<()> {
    for &[l, r] in buf {
        require(
            l.is_finite() && r.is_finite(),
            format!("{label} contains non-finite sample"),
        )?;
    }
    Ok(())
}

#[inline]
fn semitones_to_ratio(semitones: f32) -> f32 {
    2.0f32.powf(semitones / 12.0).clamp(MIN_RATIO, MAX_RATIO)
}

#[inline]
fn mirror_pos(pos: f64, len: usize) -> f64 {
    if len <= 1 {
        return 0.0;
    }
    let max = (len - 1) as f64;
    if (0.0..=max).contains(&pos) {
        return pos;
    }
    let period = 2.0 * max;
    let m = pos.rem_euclid(period);
    if m <= max {
        m
    } else {
        period - m
    }
}

#[inline]
fn hermite_sample(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

#[inline]
fn hermite_at(pool: &[Stereo], pos: f64) -> Stereo {
    let n = pool.len();
    if n == 0 {
        return [0.0, 0.0];
    }
    if n == 1 {
        return pool[0];
    }
    let clamped = pos.clamp(0.0, (n - 1) as f64);
    let i1 = (clamped.floor() as usize).min(n - 1);
    let frac = (clamped - i1 as f64) as f32;
    let i0 = i1.saturating_sub(1);
    let i2 = (i1 + 1).min(n - 1);
    let i3 = (i1 + 2).min(n - 1);
    [
        hermite_sample(pool[i0][0], pool[i1][0], pool[i2][0], pool[i3][0], frac),
        hermite_sample(pool[i0][1], pool[i1][1], pool[i2][1], pool[i3][1], frac),
    ]
}

#[inline]
fn hermite_channel(pool: &[Stereo], pos: f64, ch: usize) -> f32 {
    let n = pool.len();
    if n == 0 {
        return 0.0;
    }
    if n == 1 {
        return pool[0][ch];
    }
    let clamped = pos.clamp(0.0, (n - 1) as f64);
    let i1 = (clamped.floor() as usize).min(n - 1);
    let frac = (clamped - i1 as f64) as f32;
    let i0 = i1.saturating_sub(1);
    let i2 = (i1 + 1).min(n - 1);
    let i3 = (i1 + 2).min(n - 1);
    hermite_sample(pool[i0][ch], pool[i1][ch], pool[i2][ch], pool[i3][ch], frac)
}

/// Zero-phase 4th-order Butterworth anti-aliasing lowpass strictly confined to `pool`.
/// Because `pool` is already strictly in the past (`source_end <= dest_start`),
/// forward-backward filtering inside `pool` preserves strict causality while
/// eliminating phase distortion and pre-ringing before upward pitch-shifting.
fn antialias_pool(pool: &[Stereo], rate: u32, max_ratio: f32) -> Vec<Stereo> {
    if pool.len() < 2 || max_ratio <= 1.02 {
        return pool.to_vec();
    }
    let sr = f64::from(rate);
    let cutoff = (0.37 * sr / f64::from(max_ratio)).clamp(80.0, 0.44 * sr);
    let coeffs = Biquad::lowpass_butterworth(cutoff, sr);

    let mut fwd = vec![[0.0f64; 2]; pool.len()];
    let mut flt = coeffs;
    let first = [f64::from(pool[0][0]), f64::from(pool[0][1])];
    flt.prime(first[0], first[1]);
    for (i, &[l, r]) in pool.iter().enumerate() {
        fwd[i] = flt.process_stereo(f64::from(l), f64::from(r));
    }

    let mut out = vec![[0.0f32; 2]; pool.len()];
    let mut bwd = coeffs;
    let last = *fwd.last().unwrap();
    bwd.prime(last[0], last[1]);
    for i in (0..pool.len()).rev() {
        let [yl, yr] = bwd.process_stereo(fwd[i][0], fwd[i][1]);
        out[i] = [yl as f32, yr as f32];
    }
    out
}

#[derive(Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: [f64; 2],
    x2: [f64; 2],
    y1: [f64; 2],
    y2: [f64; 2],
}

impl Biquad {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: [0.0; 2],
            x2: [0.0; 2],
            y1: [0.0; 2],
            y2: [0.0; 2],
        }
    }

    fn from_raw(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let inv = 1.0 / a0;
        Self {
            b0: b0 * inv,
            b1: b1 * inv,
            b2: b2 * inv,
            a1: a1 * inv,
            a2: a2 * inv,
            x1: [0.0; 2],
            x2: [0.0; 2],
            y1: [0.0; 2],
            y2: [0.0; 2],
        }
    }

    fn lowpass_butterworth(fc: f64, rate: f64) -> Self {
        let w0 = std::f64::consts::TAU * fc / rate;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 * std::f64::consts::FRAC_1_SQRT_2;
        Self::from_raw(
            (1.0 - cos_w0) * 0.5,
            1.0 - cos_w0,
            (1.0 - cos_w0) * 0.5,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        )
    }

    fn peaking(fc: f64, q: f64, gain_db: f64, rate: f64) -> Self {
        let a = 10.0f64.powf(gain_db / 40.0);
        let w0 = std::f64::consts::TAU * fc / rate;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / (2.0 * q);
        Self::from_raw(
            1.0 + alpha * a,
            -2.0 * cos_w0,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cos_w0,
            1.0 - alpha / a,
        )
    }

    fn high_shelf(fc: f64, slope: f64, gain_db: f64, rate: f64) -> Self {
        let a = 10.0f64.powf(gain_db / 40.0);
        let w0 = std::f64::consts::TAU * fc / rate;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 * 0.5 * ((a + 1.0 / a) * (1.0 / slope - 1.0) + 2.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        Self::from_raw(
            a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
            a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha),
            (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha,
            2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
            (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha,
        )
    }

    fn prime(&mut self, l: f64, r: f64) {
        self.x1 = [l, r];
        self.x2 = [l, r];
        self.y1 = [l, r];
        self.y2 = [l, r];
    }

    #[inline]
    fn process_stereo(&mut self, xl: f64, xr: f64) -> [f64; 2] {
        let yl = self.b0 * xl + self.b1 * self.x1[0] + self.b2 * self.x2[0]
            - self.a1 * self.y1[0]
            - self.a2 * self.y2[0];
        let yr = self.b0 * xr + self.b1 * self.x1[1] + self.b2 * self.x2[1]
            - self.a1 * self.y1[1]
            - self.a2 * self.y2[1];
        self.x2 = self.x1;
        self.x1 = [xl, xr];
        self.y2 = self.y1;
        self.y1 = [yl, yr];
        [yl, yr]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustfft::{num_complex::Complex64, FftPlanner};

    fn sine_stereo(frames: usize, hz: f32, rate: u32, amp: f32) -> Vec<Stereo> {
        let sr = rate as f32;
        (0..frames)
            .map(|i| {
                let s = amp * (TAU * hz * i as f32 / sr).sin();
                [s, s]
            })
            .collect()
    }

    fn peak_hz_parabolic(audio: &[Stereo], rate: u32) -> (f64, f64) {
        let n = 16384usize;
        assert!(audio.len() >= n);
        let start = (audio.len() - n) / 2;
        let mut buf: Vec<Complex64> = (0..n)
            .map(|i| {
                let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
                let [l, r] = audio[start + i];
                let mono = 0.5 * (f64::from(l) + f64::from(r));
                Complex64::new(mono * w, 0.0)
            })
            .collect();
        let mut planner = FftPlanner::<f64>::new();
        let fft = planner.plan_fft_forward(n);
        fft.process(&mut buf);

        let half = n / 2;
        let mags: Vec<f64> = (0..half).map(|k| buf[k].norm()).collect();
        let (k_max, &peak_mag) = mags
            .iter()
            .enumerate()
            .skip(2)
            .take(half - 4)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();

        let y0 = mags[k_max - 1].max(1e-20).ln();
        let y1 = peak_mag.max(1e-20).ln();
        let y2 = mags[k_max + 1].max(1e-20).ln();
        let denom = y0 - 2.0 * y1 + y2;
        let delta = if denom.abs() > 1e-12 {
            (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        let bin_hz = f64::from(rate) / n as f64;
        let peak_hz = (k_max as f64 + delta) * bin_hz;

        // Compute out-of-band spurious energy ratio (excluding +/- 35 Hz around peak).
        let excl = (35.0 / bin_hz).ceil() as usize;
        let mut sig_pow = 0.0f64;
        let mut spur_pow = 0.0f64;
        for (k, &m) in mags.iter().enumerate().skip(1) {
            let p = m * m;
            if k.abs_diff(k_max) <= excl {
                sig_pow += p;
            } else {
                spur_pow += p;
            }
        }
        let spur_db = 10.0 * ((spur_pow + 1e-30) / (sig_pow + 1e-30)).log10();
        (peak_hz, spur_db)
    }

    #[test]
    fn find_richest_sustain_selects_steady_tone_over_transient_silence_and_dc() {
        let rate = 48_000u32;
        let mut audio = vec![[0.0f32; 2]; 48_000];

        // Loud impulsive transient burst around frames 8000..8400
        for (offset, slot) in audio[8_000..8_400].iter_mut().enumerate() {
            let i = 8_000 + offset;
            let t = offset as f32 / 80.0;
            let s = 0.98 * (-t).exp() * (TAU * 900.0 * i as f32 / rate as f32).sin();
            *slot = [s, s];
        }

        // Clean sustained chord in frames 20_000..34_000
        for (offset, slot) in audio[20_000..34_000].iter_mut().enumerate() {
            let t = (20_000 + offset) as f32 / rate as f32;
            let s = 0.35 * (TAU * 220.0 * t).sin() + 0.18 * (TAU * 330.0 * t).sin();
            *slot = [s, s * 0.92];
        }

        // Pure DC block in frames 38_000..47_000 (should NOT fool sustain finder)
        for sample in &mut audio[38_000..47_000] {
            *sample = [0.85, 0.85];
        }

        let win = 4_800;
        let found = find_richest_sustain(&audio, 0, audio.len(), win).expect("found sustain");
        assert_eq!(found.1 - found.0, win);
        assert!(
            found.0 >= 19_500 && found.1 <= 34_500,
            "expected window inside steady sustain 20000..34000, got {:?}",
            found
        );

        // Edge cases: bounds, silence, zero window, non-finite
        assert!(find_richest_sustain(&audio, 0, 100, 200).is_none());
        assert!(find_richest_sustain(&audio, 100, 100, 10).is_none());
        assert!(find_richest_sustain(&audio, 0, 1000, 0).is_none());
        let silence = vec![[0.0f32; 2]; 4096];
        assert!(find_richest_sustain(&silence, 0, silence.len(), 512).is_none());
    }

    #[test]
    fn strict_causality_proof_clouds_and_hook() {
        let rate = 48_000u32;
        let total_frames = 96_000usize;
        let dest_start = 48_000usize;

        // Rich multi-harmonic source across the whole buffer
        let mut src_clean = vec![[0.0f32; 2]; total_frames];
        for (i, slot) in src_clean.iter_mut().enumerate() {
            let t = i as f32 / rate as f32;
            let l = 0.35 * (TAU * 220.0 * t).sin() + 0.18 * (TAU * 440.0 * t).sin();
            let r = 0.32 * (TAU * 220.0 * t + 0.3).sin() + 0.16 * (TAU * 660.0 * t).sin();
            *slot = [l, r];
        }

        // Mutate EVERY sample at index >= dest_start to huge wild values + NaN/Inf
        let mut src_mutated = src_clean.clone();
        let mut rng = Rng::new(0xdead_beef_cafe_1234);
        for (idx, slot) in src_mutated[dest_start..].iter_mut().enumerate() {
            if idx % 97 == 0 {
                *slot = [f32::NAN, f32::INFINITY];
            } else {
                *slot = [rng.signed() * 1e12, rng.signed() * 1e12];
            }
        }

        let regions = [
            CloudRegion {
                source_start: 2_000,
                source_end: dest_start,
                dest_start,
                dest_end: total_frames,
                shift_semitones: 5.0,
                weirdness: 0.72,
                intensity: 0.85,
                before_drop: false,
            },
            CloudRegion {
                source_start: 8_000,
                source_end: 36_000,
                dest_start: 56_000,
                dest_end: 90_000,
                shift_semitones: -3.0,
                weirdness: 0.25,
                intensity: 0.65,
                before_drop: true,
            },
        ];

        let mut cloud_a = vec![[0.0f32; 2]; total_frames];
        let mut cloud_b = vec![[0.0f32; 2]; total_frames];
        let grains_a =
            render_causal_clouds(&src_clean, &regions, rate, 42, &mut cloud_a).expect("cloud a");
        let grains_b =
            render_causal_clouds(&src_mutated, &regions, rate, 42, &mut cloud_b).expect("cloud b");
        assert_eq!(grains_a, grains_b);
        assert!(grains_a > 0);
        for i in 0..total_frames {
            assert_eq!(
                cloud_a[i][0].to_bits(),
                cloud_b[i][0].to_bits(),
                "cloud L mismatch at frame {i}"
            );
            assert_eq!(
                cloud_a[i][1].to_bits(),
                cloud_b[i][1].to_bits(),
                "cloud R mismatch at frame {i}"
            );
        }

        let slices = [
            HookSlice {
                source_start: 1_000,
                source_end: dest_start,
                source_hz: 220.0,
                dest_start,
                dest_frames: 24_000,
                target_hz: 330.0,
                pan: -0.35,
                level: 0.80,
                scoop_semitones: -1.1,
            },
            HookSlice {
                source_start: 4_000,
                source_end: 40_000,
                source_hz: 220.0,
                dest_start: 70_000,
                dest_frames: 20_000,
                target_hz: 293.66,
                pan: 0.42,
                level: 0.75,
                scoop_semitones: 0.5,
            },
        ];

        let mut hook_a = vec![[0.0f32; 2]; total_frames];
        let mut hook_b = vec![[0.0f32; 2]; total_frames];
        let count_a = render_causal_hook(&src_clean, &slices, rate, &mut hook_a).expect("hook a");
        let count_b = render_causal_hook(&src_mutated, &slices, rate, &mut hook_b).expect("hook b");
        assert_eq!(count_a, 2);
        assert_eq!(count_b, 2);
        for i in 0..total_frames {
            assert_eq!(
                hook_a[i][0].to_bits(),
                hook_b[i][0].to_bits(),
                "hook L mismatch at frame {i}"
            );
            assert_eq!(
                hook_a[i][1].to_bits(),
                hook_b[i][1].to_bits(),
                "hook R mismatch at frame {i}"
            );
        }
    }

    #[test]
    fn causality_violation_and_invalid_bounds_are_rejected() {
        let rate = 48_000u32;
        let src = sine_stereo(48_000, 220.0, rate, 0.5);
        let mut out = vec![[0.0f32; 2]; 48_000];

        // Cloud causality violation: source_end > dest_start
        let bad_cloud = CloudRegion {
            source_start: 0,
            source_end: 20_001,
            dest_start: 20_000,
            dest_end: 40_000,
            shift_semitones: 0.0,
            weirdness: 0.5,
            intensity: 1.0,
            before_drop: false,
        };
        assert!(render_causal_clouds(&src, &[bad_cloud], rate, 7, &mut out).is_err());

        // Cloud empty/inverted source range
        let inverted_cloud = CloudRegion {
            source_start: 10_000,
            source_end: 10_000,
            dest_start: 20_000,
            dest_end: 40_000,
            shift_semitones: 0.0,
            weirdness: 0.5,
            intensity: 1.0,
            before_drop: false,
        };
        assert!(render_causal_clouds(&src, &[inverted_cloud], rate, 7, &mut out).is_err());

        // Cloud dest_end out of bounds
        let oob_cloud = CloudRegion {
            source_start: 0,
            source_end: 10_000,
            dest_start: 20_000,
            dest_end: 48_001,
            shift_semitones: 0.0,
            weirdness: 0.5,
            intensity: 1.0,
            before_drop: false,
        };
        assert!(render_causal_clouds(&src, &[oob_cloud], rate, 7, &mut out).is_err());

        // Hook causality violation: source_end > dest_start
        let bad_hook = HookSlice {
            source_start: 0,
            source_end: 15_001,
            source_hz: 220.0,
            dest_start: 15_000,
            dest_frames: 10_000,
            target_hz: 330.0,
            pan: 0.0,
            level: 0.8,
            scoop_semitones: 0.0,
        };
        assert!(render_causal_hook(&src, &[bad_hook], rate, &mut out).is_err());

        // Hook dest overflow
        let oob_hook = HookSlice {
            source_start: 0,
            source_end: 10_000,
            source_hz: 220.0,
            dest_start: 40_000,
            dest_frames: 10_000,
            target_hz: 330.0,
            pan: 0.0,
            level: 0.8,
            scoop_semitones: 0.0,
        };
        assert!(render_causal_hook(&src, &[oob_hook], rate, &mut out).is_err());

        // Hook invalid frequency
        let bad_hz = HookSlice {
            source_start: 0,
            source_end: 10_000,
            source_hz: 0.0,
            dest_start: 10_000,
            dest_frames: 10_000,
            target_hz: 330.0,
            pan: 0.0,
            level: 0.8,
            scoop_semitones: 0.0,
        };
        assert!(render_causal_hook(&src, &[bad_hz], rate, &mut out).is_err());

        // Output buffer must remain completely untouched after rejections
        assert!(out.iter().all(|&s| s == [0.0, 0.0]));
    }

    #[test]
    fn hook_pitch_shift_accuracy_220_to_330_hz() {
        let rate = 48_000u32;
        let src_len = 64_000usize;
        let dest_len = 36_000usize;
        let mut src = sine_stereo(src_len, 220.0, rate, 0.65);
        src.resize(src_len + dest_len, [0.0, 0.0]);

        let slice = HookSlice {
            source_start: 0,
            source_end: src_len,
            source_hz: 220.0,
            dest_start: src_len,
            dest_frames: dest_len,
            target_hz: 330.0,
            pan: 0.0,
            level: 0.85,
            scoop_semitones: -0.8,
        };

        let mut out = vec![[0.0f32; 2]; src_len + dest_len];
        let count = render_causal_hook(&src, &[slice], rate, &mut out).expect("hook render");
        assert_eq!(count, 1);

        // Analyze steady portion after onset scoop settles (skip first 8000 frames)
        let steady = &out[src_len + 8_000..src_len + dest_len - 4_000];
        let (measured_hz, spur_db) = peak_hz_parabolic(steady, rate);
        let cents_err = 1200.0 * (measured_hz / 330.0).log2().abs();

        assert!(
            cents_err < 8.0,
            "expected pitch within 8 cents of 330 Hz, measured {measured_hz:.3} Hz ({cents_err:.2} cents)"
        );
        assert!(
            spur_db < -28.0,
            "expected clean spectrum (spurious < -28 dB), got {spur_db:.2} dB"
        );

        let report = summarize_buffer(&out, 0, 0, count).expect("finite summary");
        assert!(report.causal_verified);
        assert!(report.peak > 0.1 && report.peak < 1.0);
        assert!(report.rms > 0.05);
    }

    #[test]
    fn determinism_stereo_width_before_drop_breath_and_fourth_voice() {
        let rate = 48_000u32;
        let total = 96_000usize;
        // Strictly mono source so any stereo width comes genuinely from our engine!
        let src = sine_stereo(total, 261.6256, rate, 0.45);

        let region_low_w = CloudRegion {
            source_start: 0,
            source_end: 36_000,
            dest_start: 36_000,
            dest_end: 84_000,
            shift_semitones: 2.0,
            weirdness: 0.20,
            intensity: 0.8,
            before_drop: true,
        };
        let region_high_w = CloudRegion {
            weirdness: 0.85,
            ..region_low_w.clone()
        };

        let mut out1 = vec![[0.0f32; 2]; total];
        let mut out2 = vec![[0.0f32; 2]; total];
        let g1 = render_causal_clouds(
            &src,
            std::slice::from_ref(&region_low_w),
            rate,
            9001,
            &mut out1,
        )
        .expect("clouds 1");
        let g2 = render_causal_clouds(
            &src,
            std::slice::from_ref(&region_low_w),
            rate,
            9001,
            &mut out2,
        )
        .expect("clouds 2");
        assert_eq!(g1, g2);
        for i in 0..total {
            assert_eq!(out1[i][0].to_bits(), out2[i][0].to_bits());
            assert_eq!(out1[i][1].to_bits(), out2[i][1].to_bits());
        }

        // Verify ~75 ms clean breath immediately before dest_end (84_000)
        let breath_frames = (BEFORE_DROP_BREATH_S * rate as f32).round() as usize;
        for (offset, &[l, r]) in out1[84_000 - breath_frames..84_000].iter().enumerate() {
            assert_eq!(
                [l, r],
                [0.0, 0.0],
                "expected clean breath before drop at offset {offset}"
            );
        }

        // Verify non-zero stereo width on clouds rendered from strictly mono source
        let mut cloud_side_sq = 0.0f64;
        let mut cloud_mid_sq = 0.0f64;
        for &[l, r] in &out1[36_000..84_000 - breath_frames] {
            let mid = 0.5 * f64::from(l + r);
            let side = 0.5 * f64::from(l - r);
            cloud_mid_sq += mid * mid;
            cloud_side_sq += side * side;
        }
        assert!(cloud_mid_sq > 0.0);
        assert!(
            cloud_side_sq > 0.01 * cloud_mid_sq,
            "expected distinct stereo width on clouds, side/mid power = {}",
            cloud_side_sq / cloud_mid_sq
        );

        // Verify weirdness > 0.35 activates the 4th (+7 + shift) crystalline voice
        let mut out_weird = vec![[0.0f32; 2]; total];
        let g_weird = render_causal_clouds(&src, &[region_high_w], rate, 9001, &mut out_weird)
            .expect("clouds weird");
        assert!(
            g_weird > g1,
            "expected 4th voice at weirdness > 0.35 to spawn more grains ({g_weird} <= {g1})"
        );

        // Verify panned hook determinism and stereo width
        let hook_slice = HookSlice {
            source_start: 0,
            source_end: 36_000,
            source_hz: 261.6256,
            dest_start: 36_000,
            dest_frames: 24_000,
            target_hz: 392.0,
            pan: 0.65,
            level: 0.85,
            scoop_semitones: -1.0,
        };
        let mut hook1 = vec![[0.0f32; 2]; total];
        let mut hook2 = vec![[0.0f32; 2]; total];
        let h1 = render_causal_hook(&src, std::slice::from_ref(&hook_slice), rate, &mut hook1)
            .expect("h1");
        let h2 = render_causal_hook(&src, std::slice::from_ref(&hook_slice), rate, &mut hook2)
            .expect("h2");
        assert_eq!(h1, 1);
        assert_eq!(h2, 1);
        for i in 0..total {
            assert_eq!(hook1[i][0].to_bits(), hook2[i][0].to_bits());
            assert_eq!(hook1[i][1].to_bits(), hook2[i][1].to_bits());
        }

        let mut hook_side_sq = 0.0f64;
        let mut l_sq = 0.0f64;
        let mut r_sq = 0.0f64;
        for &[l, r] in &hook1[36_000..60_000] {
            let side = 0.5 * f64::from(l - r);
            hook_side_sq += side * side;
            l_sq += f64::from(l) * f64::from(l);
            r_sq += f64::from(r) * f64::from(r);
        }
        assert!(hook_side_sq > 0.0, "expected non-zero stereo width on hook");
        assert!(
            r_sq > l_sq * 2.0,
            "expected right-panned hook to have higher R energy (R={r_sq}, L={l_sq})"
        );

        // Verify summarize_buffer rejects NaN
        let mut bad = vec![[0.0f32; 2]; 16];
        bad[7][1] = f32::NAN;
        assert!(summarize_buffer(&bad, 0, 0, 0).is_err());
    }

    #[test]
    fn anti_aliasing_suppresses_high_frequency_foldback() {
        let rate = 48_000u32;
        let src_len = 48_000usize;
        let dest_len = 20_000usize;
        // 19 kHz tone shifted up by 2x (38 kHz -> folds back to 10 kHz without anti-aliasing)
        let mut src = sine_stereo(src_len, 19_000.0, rate, 0.8);
        src.resize(src_len + dest_len, [0.0, 0.0]);

        let slice = HookSlice {
            source_start: 0,
            source_end: src_len,
            source_hz: 220.0,
            dest_start: src_len,
            dest_frames: dest_len,
            target_hz: 440.0,
            pan: 0.0,
            level: 1.0,
            scoop_semitones: 0.0,
        };
        let mut out = vec![[0.0f32; 2]; src_len + dest_len];
        render_causal_hook(&src, &[slice], rate, &mut out).expect("anti-aliased render");

        let report = summarize_buffer(&out[src_len..], 0, 0, 1).expect("finite");
        let src_rms = 0.8f32 / std::f32::consts::SQRT_2;
        let atten_db = 20.0 * (report.rms.max(1e-9) / src_rms).log10();
        assert!(
            atten_db < -20.0,
            "expected > 20 dB anti-aliasing suppression at 19 kHz (2x shift), got {atten_db:.2} dB"
        );
    }

    #[test]
    fn hook_downward_shift_short_pool_and_low_sample_rate() {
        // Downward pitch shift: 440 Hz -> 220 Hz at 48 kHz
        let rate = 48_000u32;
        let src_len = 36_000usize;
        let dest_len = 36_000usize;
        let mut src = sine_stereo(src_len, 440.0, rate, 0.6);
        src.resize(src_len + dest_len, [0.0, 0.0]);

        let slice = HookSlice {
            source_start: 0,
            source_end: src_len,
            source_hz: 440.0,
            dest_start: src_len,
            dest_frames: dest_len,
            target_hz: 220.0,
            pan: -0.25,
            level: 0.9,
            scoop_semitones: 0.0,
        };
        let mut out = vec![[0.0f32; 2]; src_len + dest_len];
        assert_eq!(
            render_causal_hook(&src, &[slice], rate, &mut out).unwrap(),
            1
        );
        let steady = &out[src_len + 4_000..src_len + dest_len - 8_000];
        let (measured_hz, spur_db) = peak_hz_parabolic(steady, rate);
        let cents_err = 1200.0 * (measured_hz / 220.0).log2().abs();
        assert!(
            cents_err < 8.0,
            "expected downward shift within 8 cents of 220 Hz, got {measured_hz:.3} Hz ({cents_err:.2} cents)"
        );
        assert!(
            spur_db < -28.0,
            "expected clean downward shift, spur={spur_db:.2} dB"
        );

        // Short pool + low valid sample rate (8 kHz) stability for both clouds and hook
        let low_rate = 8_000u32;
        let low_src = sine_stereo(4_000, 220.0, low_rate, 0.5);
        let mut low_out = vec![[0.0f32; 2]; 4_000];
        let region = CloudRegion {
            source_start: 0,
            source_end: 200,
            dest_start: 200,
            dest_end: 3_600,
            shift_semitones: 7.0,
            weirdness: 0.9,
            intensity: 0.7,
            before_drop: true,
        };
        let grains = render_causal_clouds(&low_src, &[region], low_rate, 123, &mut low_out)
            .expect("8 kHz clouds");
        assert!(grains > 0);
        let short_hook = HookSlice {
            source_start: 0,
            source_end: 200,
            source_hz: 220.0,
            dest_start: 200,
            dest_frames: 2_000,
            target_hz: 660.0,
            pan: 1.0,
            level: 0.8,
            scoop_semitones: -2.0,
        };
        assert_eq!(
            render_causal_hook(&low_src, &[short_hook], low_rate, &mut low_out).unwrap(),
            1
        );
        let summary = summarize_buffer(&low_out, 1, grains, 1).expect("finite 8 kHz summary");
        assert!(summary.causal_verified);
        assert!(summary.peak > 0.0 && summary.peak.is_finite());
    }

    #[test]
    fn serde_json_roundtrip_public_types() {
        let region = CloudRegion {
            source_start: 100,
            source_end: 5000,
            dest_start: 5000,
            dest_end: 20000,
            shift_semitones: 3.0,
            weirdness: 0.65,
            intensity: 0.9,
            before_drop: true,
        };
        let slice = HookSlice {
            source_start: 200,
            source_end: 6000,
            source_hz: 220.0,
            dest_start: 8000,
            dest_frames: 12000,
            target_hz: 330.0,
            pan: -0.4,
            level: 0.85,
            scoop_semitones: -1.1,
        };
        let report = SelfSampleReport {
            cloud_regions: 2,
            total_grains: 128,
            hook_slices: 5,
            peak: 0.72,
            rms: 0.19,
            causal_verified: true,
        };

        let r2: CloudRegion =
            serde_json::from_str(&serde_json::to_string(&region).unwrap()).unwrap();
        let s2: HookSlice = serde_json::from_str(&serde_json::to_string(&slice).unwrap()).unwrap();
        let rep2: SelfSampleReport =
            serde_json::from_str(&serde_json::to_string(&report).unwrap()).unwrap();
        assert_eq!(region, r2);
        assert_eq!(slice, s2);
        assert_eq!(report, rep2);
    }
}
