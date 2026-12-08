//! Streaming statistics and a bounded sample of Hann-windowed spectra.
use crate::{require, Result};
use hound::{SampleFormat, WavReader};
use rustfft::{num_complex::Complex, FftPlanner};
use serde::{Deserialize, Serialize};
use std::{f64::consts::TAU, io::Read, path::Path};

const FFT: usize = 2048;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioStats {
    pub sample_rate: u32,
    pub frames: u32,
    pub channels: u16,
    pub peak: f64,
    pub rms: [f64; 2],
    pub dc: [f64; 2],
    pub stereo_correlation: Option<f64>,
    pub clip_samples: u64,
    pub spectral_centroid_hz: Option<f64>,
    pub spectral_bandwidth_hz: Option<f64>,
    pub strongest_bin_hz: Option<f64>,
    pub spectrum_windows: usize,
    pub crest_factor_db: Option<f64>,
}

fn decode<R: Read>(
    reader: &mut WavReader<R>,
    mut write: impl FnMut(f64) -> Result<()>,
) -> Result<()> {
    if reader.spec().sample_format == SampleFormat::Float {
        for x in reader.samples::<f32>() {
            write(f64::from(x?))?;
        }
    } else {
        let scale = 2.0f64.powi(i32::from(reader.spec().bits_per_sample) - 1);
        for x in reader.samples::<i32>() {
            write(f64::from(x?) / scale)?;
        }
    }
    Ok(())
}

pub fn wav(path: &Path) -> Result<AudioStats> {
    let mut reader = WavReader::open(path)?;
    let spec = reader.spec();
    require(
        (1..=2).contains(&spec.channels) && spec.sample_rate > 0,
        "analysis expects mono or stereo PCM WAV",
    )?;
    let frames = reader.duration();
    require(frames > 0, "empty WAV")?;
    let mut power = [0.0f64; 2];
    let mut sum = [0.0f64; 2];
    let mut cross = 0.0;
    let mut clip_samples = 0;
    let mut peak = 0.0f64;
    let mut left = 0.0f64;
    let mut frame = 0usize;
    let mut lane = 0;
    let bins = FFT / 2 + 1;
    let mut spectral = vec![0.0; bins];
    let mut window = vec![Complex::default(); FFT];
    let hann: Vec<_> = (0..FFT)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / FFT as f64).cos())
        .collect();
    let fft = FftPlanner::new().plan_fft_forward(FFT);
    let mut fft_work = vec![Complex::default(); fft.get_inplace_scratch_len()];
    let stride = (frames as usize).div_ceil(FFT * 1024).max(1) * FFT;
    let mut spectrum_windows = 0;
    decode(&mut reader, |x| {
        require(x.is_finite(), "WAV contains a nonfinite sample")?;
        peak = peak.max(x.abs());
        clip_samples += u64::from(x.abs() >= 1.0);
        sum[lane] += x;
        power[lane] += x * x;
        if lane == 0 {
            left = x;
        }
        lane += 1;
        if lane == usize::from(spec.channels) {
            lane = 0;
            cross += left * x;
            let pos = frame % stride;
            if pos < FFT {
                // Average channel power so wide or anti-phase material remains visible.
                window[pos] = Complex::new(left * hann[pos], x * hann[pos]);
                if pos == FFT - 1 || frame + 1 == frames as usize {
                    window[pos + 1..].fill(Complex::default());
                    fft.process_with_scratch(&mut window, &mut fft_work);
                    for i in 1..bins {
                        spectral[i] += (window[i].norm_sqr() + window[FFT - i].norm_sqr()) * 0.5;
                    }
                    spectrum_windows += 1;
                }
            }
            frame += 1;
        }
        Ok(())
    })?;
    require(
        frame == frames as usize && lane == 0,
        "WAV sample count disagrees with its header",
    )?;
    let n = f64::from(frames);
    if spec.channels == 1 {
        sum[1] = sum[0];
        power[1] = power[0];
    }
    let rms = power.map(|p| (p / n).sqrt());
    let variance =
        std::array::from_fn::<_, 2, _>(|ch| (power[ch] - sum[ch] * sum[ch] / n).max(0.0));
    let norm = (variance[0] * variance[1]).sqrt();
    let stereo_correlation = (spec.channels == 2 && norm > f64::EPSILON)
        .then(|| ((cross - sum[0] * sum[1] / n) / norm).clamp(-1.0, 1.0));
    let spectral_energy: f64 = spectral.iter().sum();
    let hz = |i| i as f64 * f64::from(spec.sample_rate) / FFT as f64;
    let centroid = (spectral_energy > 1e-20).then(|| {
        spectral
            .iter()
            .enumerate()
            .map(|(i, p)| hz(i) * p)
            .sum::<f64>()
            / spectral_energy
    });
    let bandwidth = centroid.map(|c| {
        (spectral
            .iter()
            .enumerate()
            .map(|(i, p)| (hz(i) - c).powi(2) * p)
            .sum::<f64>()
            / spectral_energy)
            .sqrt()
    });
    let strongest_bin_hz = centroid.and_then(|_| {
        spectral
            .iter()
            .enumerate()
            .skip(1)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| hz(i))
    });
    let mean_rms = ((power[0] + power[1]) / (2.0 * n)).sqrt();
    Ok(AudioStats {
        sample_rate: spec.sample_rate,
        frames,
        channels: spec.channels,
        peak,
        rms,
        dc: sum.map(|x| x / n),
        stereo_correlation,
        clip_samples,
        spectral_centroid_hz: centroid,
        spectral_bandwidth_hz: bandwidth,
        strongest_bin_hz,
        spectrum_windows,
        crest_factor_db: (mean_rms > 0.0).then(|| 20.0 * (peak / mean_rms).log10()),
    })
}
