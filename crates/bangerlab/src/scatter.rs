//! Offline, score-guided stereo motion. Only the side signal is resynthesized
//! from the input stems. Leave all unassigned bins and the dry signal alone.
use crate::{
    check_rate,
    dsp::Stereo,
    export, load_json,
    music::{Score, Track},
    require,
    rng::{derive, Rng},
    save_json, Result,
};
use rustfft::{num_complex::Complex32, FftPlanner};
use serde::Serialize;
use std::{
    f32::consts::{PI, TAU},
    path::Path,
};

const PARTIALS: usize = 24;
const MOTION: u64 = 0x73636174746572;
const VOLTAGE: u64 = 0x766f6c74616765;

#[derive(Serialize)]
pub struct Options {
    pub tracks: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub whole_song: bool,
    pub start_bar: u32,
    pub bars: u32,
    pub width: f32,
    pub speed: f32,
    pub synth: f32,
    pub morph: f32,
    pub arc: bool,
}

impl Options {
    fn check(&self, score: &Score) -> Result<()> {
        require(
            self.start_bar < score.bars
                && self.bars > 0
                && self.bars <= score.bars - self.start_bar,
            "invalid bar range",
        )?;
        require(
            !self.tracks.is_empty()
                && self
                    .tracks
                    .iter()
                    .enumerate()
                    .all(|(i, t)| !self.tracks[..i].contains(t)),
            "select distinct pitched tracks",
        )?;
        require(
            [self.width, self.synth, self.morph]
                .iter()
                .all(|x| (0.0..=1.0).contains(x))
                && (0.0..=4.0).contains(&self.speed),
            "width, synth and morph must be 0..1, speed 0..4",
        )
    }
}

#[derive(Serialize)]
pub struct Report {
    rate: u32,
    first_frame: usize,
    frames: usize,
    window: usize,
    raw_peak: f32,
    scatter_rms: f64,
    mono_error_peak: f32,
}

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

struct Tone {
    start: i64,
    gate: i64,
    hz: f32,
    cents: f32,
    glide: f32,
    level: f32,
}

impl Tone {
    fn pitch(&self, age: i64) -> f32 {
        self.hz * (self.cents * (1. - smooth(age as f32 / self.glide)) / 1200.).exp2()
    }
}

fn tones(score: &Score, track: &Track, rate: u32, first: usize, len: usize) -> Vec<Tone> {
    track
        .notes
        .iter()
        .filter_map(|n| {
            let at = score.frame(n.tick, rate) as i64;
            let start = at - first as i64;
            let gate = score.frame(n.tick + n.duration, rate) as i64 - at;
            if start >= len as i64 || start + gate + rate as i64 / 4 <= 0 {
                return None;
            }
            Some(Tone {
                start,
                gate,
                hz: n.pitch.hz(),
                cents: n.glide_cents as f32,
                glide: if n.glide_ms == 0 {
                    gate as f32
                } else {
                    n.glide_ms as f32 * rate as f32 / 1000.
                },
                level: track.gain * n.velocity as f32 / 127.,
            })
        })
        .collect()
}

// Each harmonic keeps its own trajectory through repeated notes. Order one
// stays in the source position. The track index separates the instruments.
struct Paths([(f32, f32); PARTIALS]);
impl Paths {
    fn new(key: u64) -> Self {
        let mut rng = Rng::new(key);
        Self(std::array::from_fn(|i| {
            let direction = if i % 2 == 0 { 1. } else { -1. };
            (
                TAU * rng.unit(),
                direction * TAU * (0.32 + 1.65 * rng.unit()),
            )
        }))
    }
    fn pan(&self, index: usize, t: f32) -> f32 {
        if index == 0 {
            return 0.;
        }
        let (phase, rate) = self.0[index];
        (phase + rate * t).sin()
    }
}

fn window_size(rate: u32) -> usize {
    (rate as usize / 32).next_power_of_two()
}

// A periodic Hann at analysis and synthesis sums to 3/2 after squaring
// at 75% overlap. Each bin belongs to at most one, nearest partial.
fn separate(
    stem: &[Stereo],
    notes: &[Tone],
    rate: u32,
    paths: &Paths,
    speed: f32,
    side: &mut [f32],
) {
    let n = window_size(rate);
    let mut planner = FftPlanner::new();
    let forward = planner.plan_fft_forward(n);
    let inverse = planner.plan_fft_inverse(n);
    let mut scratch = vec![
        Complex32::default();
        forward
            .get_inplace_scratch_len()
            .max(inverse.get_inplace_scratch_len())
    ];
    let window: Vec<f32> = (0..n)
        .map(|i| (PI * i as f32 / n as f32).sin().powi(2))
        .collect();
    let mut bins = vec![Complex32::default(); n];
    let mut weights = vec![(0f32, 0f32); n / 2 + 1];
    let bin_hz = rate as f32 / n as f32;
    for center in (0..stem.len() + n / 2).step_by(n / 4) {
        weights.fill((0., 0.));
        let t = center as f32 / rate as f32 * speed;
        for note in notes {
            let age = center as i64 - note.start;
            if age < 0 || age > note.gate + rate as i64 / 10 {
                continue;
            }
            let f = note.pitch(age);
            let tail = 1. - smooth((age - note.gate) as f32 / (0.1 * rate as f32));
            for h in 1..=PARTIALS {
                let hz = h as f32 * f;
                if hz >= 0.48 * rate as f32 {
                    break;
                }
                let pos = hz / bin_hz;
                let span = (0.43 * f / bin_hz).min(2.5 + 0.022 * pos);
                let pan = paths.pan(h - 1, t) * tail;
                let lo = ((pos - span) as usize).max(1);
                let hi = ((pos + span) as usize).min(n / 2 - 1);
                for k in lo..=hi {
                    let weight = smooth(1.5 * (1. - (k as f32 - pos).abs() / span));
                    if weight > weights[k].0 {
                        weights[k] = (weight, pan);
                    }
                }
            }
        }
        for (j, z) in bins.iter_mut().enumerate() {
            let i = (center + j).wrapping_sub(n / 2);
            let mid = stem.get(i).map_or(0., |s| (s[0] + s[1]) * 0.5);
            *z = Complex32::new(mid * window[j], 0.);
        }
        forward.process_with_scratch(&mut bins, &mut scratch);
        bins[0] = Complex32::default();
        bins[n / 2] = Complex32::default();
        for k in 1..n / 2 {
            let (weight, pan) = weights[k];
            bins[k] *= weight * pan;
            bins[n - k] = bins[k].conj();
        }
        inverse.process_with_scratch(&mut bins, &mut scratch);
        for (j, z) in bins.iter().enumerate() {
            if let Some(x) = side.get_mut((center + j).wrapping_sub(n / 2)) {
                *x += z.re * window[j] / (1.5 * n as f32);
            }
        }
    }
}

// Voltage: band-limited additive pulse/saw with symmetric detuned voices.
// The pitch oscillator is integrated once, including glide. No panning of
// the summed voice: every partial is routed before the stereo reduction.
fn voltage(notes: &[Tone], rate: u32, paths: &Paths, opts: &Options, layer: &mut [Stereo]) {
    let sr = rate as f32;
    for note in notes {
        let end = (note.start + note.gate + rate as i64 / 6).min(layer.len() as i64);
        let mut phase = 0f64;
        for i in note.start..end {
            let age = i - note.start;
            let hz = 0.5 * note.pitch(age);
            phase = (phase + hz as f64 / rate as f64).fract();
            if i < 0 {
                continue;
            }
            let a = age as f32 / sr;
            let t = i as f32 / sr;
            let env = smooth(a / 0.005)
                * (1. - smooth((age - note.gate) as f32 / (sr / 6.)))
                * (0.62 + 0.38 * (-a * 14.).exp());
            let width = 0.24 + 0.115 * (TAU * 1.28 * t).sin();
            let resonance = 1250. + 2400. * (-a * 11.).exp() + 450. * (TAU * 0.64 * t).sin();
            let mut mid = 0.;
            let mut side = 0.;
            for h in 1..=PARTIALS {
                let k = h as f32;
                let f = k * hz;
                if f >= 0.44 * sr {
                    break;
                }
                let taper = 1. - smooth((f / sr - 0.37) / 0.07);
                let pulse = (PI * width * k).sin();
                let saw = 0.64 + 0.36 * (TAU * f * 0.004 * a).cos();
                let color = (1. - opts.morph) * pulse + opts.morph * saw;
                let peak = 1. + 1.4 / (1. + ((f - resonance) / 420.).powi(2));
                let partial = (TAU * phase as f32 * k).sin() * taper * color * peak / k.powf(0.92);
                mid += partial;
                side += partial * paths.pan(h - 1, t * opts.speed);
            }
            let gain = 0.34 * env * note.level * opts.synth;
            let dest = &mut layer[i as usize];
            dest[0] += gain * (mid + opts.width * side);
            dest[1] += gain * (mid - opts.width * side);
        }
    }
}

fn clip(path: &Path, rate: u32, first: usize, len: usize) -> Result<Vec<Stereo>> {
    let mut wav = hound::WavReader::open(path)?;
    let spec = wav.spec();
    require(
        spec.sample_rate == rate
            && spec.channels == 2
            && spec.sample_format == hound::SampleFormat::Float
            && wav.duration() as usize >= first + len,
        "expected aligned stereo float WAV",
    )?;
    wav.seek(first as u32)?;
    let mut samples = wav.samples::<f32>();
    let mut data = vec![[0.; 2]; len];
    for x in data.iter_mut().flatten() {
        *x = samples.next().ok_or("truncated WAV")??;
        require(x.is_finite(), "nonfinite stem")?;
    }
    Ok(data)
}

pub fn run(bundle: &Path, out: &Path, opts: &Options) -> Result<Report> {
    let score: Score = load_json(&bundle.join("score.json"))?;
    score.validate()?;
    opts.check(&score)?;
    let raw = bundle.join("raw.wav");
    let wav = hound::WavReader::open(&raw)?;
    let rate = wav.spec().sample_rate;
    check_rate(rate)?;
    let bounds = score.bar_boundaries();
    let frame = |b: u32| score.frame(bounds[b as usize], rate);
    let first = frame(opts.start_bar);
    let musical_frames = frame(opts.start_bar + opts.bars) - first;
    let len = if opts.whole_song {
        require(
            opts.start_bar == 0 && opts.bars == score.bars,
            "expected the entire score",
        )?;
        let frames = wav.duration() as usize;
        require(
            (musical_frames..=10_000_000).contains(&frames),
            "whole song needs the complete score and at most 10 million frames including tail",
        )?;
        frames
    } else {
        require(
            musical_frames <= 4_000_000,
            "select at most 4 million frames per excerpt",
        )?;
        musical_frames
    };
    let mut mix = clip(&raw, rate, first, len)?;
    let mut layer = vec![[0.; 2]; len];
    let mut side = vec![0.; len];
    for (slot, name) in opts.tracks.iter().enumerate() {
        let index = score
            .tracks
            .iter()
            .position(|tr| tr.name == *name)
            .ok_or("unknown track")?;
        let track = &score.tracks[index];
        require(!track.instrument.kind.percussion(), "select pitched stems")?;
        let stem = clip(
            &bundle.join(format!("stems/{:02}-{name}.wav", index + 1)),
            rate,
            first,
            len,
        )?;
        let notes = tones(&score, track, rate, first, len);
        let paths = |stream| Paths::new(derive(score.seed, &[stream, index as u64]));
        separate(&stem, &notes, rate, &paths(MOTION), opts.speed, &mut side);
        if slot == 0 && opts.synth > 0. {
            voltage(&notes, rate, &paths(VOLTAGE), opts, &mut layer);
        }
    }
    let mut report = Report {
        rate,
        first_frame: first,
        frames: len,
        window: window_size(rate),
        raw_peak: 0.,
        scatter_rms: 0.,
        mono_error_peak: 0.,
    };
    let mut delta = Vec::with_capacity(len);
    for (i, (dry, voice)) in mix.iter_mut().zip(&mut layer).enumerate() {
        let pos = i as f32 / (musical_frames - 1) as f32;
        let arc = if opts.arc {
            smooth(pos * 4.) * smooth((0.875 - pos) * 8.)
        } else {
            1.
        };
        let send = side[i] * opts.width * arc;
        delta.push([send, -send]);
        report.scatter_rms += (send as f64).powi(2);
        let before = dry[0] + dry[1];
        for ch in 0..2 {
            voice[ch] *= arc;
            dry[ch] += voice[ch] + delta[i][ch];
            require(
                dry[ch].is_finite() && voice[ch].is_finite(),
                "nonfinite scatter output",
            )?;
            report.raw_peak = report.raw_peak.max(dry[ch].abs());
        }
        report.mono_error_peak = report
            .mono_error_peak
            .max((dry[0] + dry[1] - before - voice[0] - voice[1]).abs());
    }
    report.scatter_rms = (report.scatter_rms / len as f64).sqrt();
    std::fs::create_dir(out)?;
    for (file, data) in [
        ("mix.wav", mix),
        ("scatter.wav", delta),
        ("voltage.wav", layer),
    ] {
        let mut writer = export::float_wav(&out.join(file), rate)?;
        export::samples(&mut writer, &data)?;
        writer.finalize()?;
    }
    save_json(&out.join("options.json"), opts)?;
    save_json(&out.join("report.json"), &report)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone() -> Tone {
        Tone {
            start: 0,
            gate: 24000,
            hz: 375.,
            cents: 0.,
            glide: 1.,
            level: 1.,
        }
    }

    #[test]
    fn stationary_masks_recover_individual_partials_and_reject_root_and_residual() {
        // Bin-aligned independent sines at 375, 750 and 1125 Hz and an
        // unrelated 937.5 Hz tone exactly between harmonics.
        let paths = Paths(std::array::from_fn(|i| match i {
            1 => (PI / 2., 0.),
            2 => (-PI / 2., 0.),
            _ => (0., 0.),
        }));
        let osc = |i: usize, k: f32| (TAU * (i % 256) as f32 * k / 256.).sin();
        let stem: Vec<_> = (0..24000)
            .map(|i| [osc(i, 2.) + osc(i, 4.) + osc(i, 5.) + osc(i, 6.); 2])
            .collect();
        let mut side = vec![0.; stem.len()];
        separate(&stem, &[tone()], 48000, &paths, 0., &mut side);
        for i in 2048..22000 {
            assert!((side[i] - (osc(i, 4.) - osc(i, 6.))).abs() < 1e-5);
        }
    }

    #[test]
    fn independent_paths_and_synth_mono_invariance() {
        let paths = Paths::new(8173);
        assert_eq!(paths.pan(0, 0.25), 0.);
        assert_ne!(paths.pan(1, 0.25), paths.pan(2, 0.25));
        assert_ne!(paths.pan(1, 0.25), paths.pan(1, 0.5));
        let mut opts = Options {
            tracks: vec!["ribbon".into()],
            whole_song: false,
            start_bar: 0,
            bars: 1,
            width: 1.,
            speed: 1.,
            synth: 1.,
            morph: 0.5,
            arc: false,
        };
        let render = |o: &Options| {
            let mut layer = vec![[0.; 2]; 12341];
            voltage(&[tone()], 48000, &paths, o, &mut layer);
            layer
        };
        let wet = render(&opts);
        assert_eq!(wet, render(&opts));
        assert!(wet.iter().any(|[l, r]| (l - r).abs() > 0.05));
        opts.width = 0.;
        let dry = render(&opts);
        for (a, b) in wet.iter().zip(&dry) {
            assert_eq!(b[0], b[1]);
            assert!((a[0] + a[1] - 2. * b[0]).abs() < 3e-7);
        }
        opts.morph = 0.;
        assert_ne!(dry, render(&opts));
    }
}
