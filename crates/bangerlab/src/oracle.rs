//! ORACLE: Automated acoustic, symbolic, held-out synthesis, and conditioning evaluation,
//! plus minimal-friction human preference modeling and Bayesian active audition curation.
use crate::{
    analysis::{self, AudioStats},
    frontier::equation::{Cost, Equation},
    music::{Score, Track},
    require, Result, SCHEMA,
};
use clap::ValueEnum;
use hound::{SampleFormat, WavReader};
use rustfft::{num_complex::Complex64, FftPlanner};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    f64::consts::TAU,
    fs::{self, File},
    io::{BufWriter, Read, Write},
    path::Path,
};

const EVAL_FFT: usize = 2048;
const AUDIT_RATE_1X: u32 = 48_000;
const AUDIT_RATE_2X: u32 = 96_000;
const AUDIT_FFT_1X: usize = 4096;
const AUDIT_FFT_2X: usize = 8192;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TechnicalCheck {
    pub finite: bool,
    pub zero_clip: bool,
    pub low_dc: bool,
    pub non_silent: bool,
    pub passed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AudioEvaluation {
    pub technical: TechnicalCheck,
    pub stats: AudioStats,
    pub loudness_proxy_dbfs: f64,
    pub sub_share: f64,
    pub low_mid_share: f64,
    pub mid_share: f64,
    pub high_share: f64,
    pub spectral_flatness: f64,
    pub spectral_flux_mean: f64,
    pub spectral_flux_std: f64,
    pub dynamic_contrast_db: f64,
}

impl AudioEvaluation {
    /// Fixed 10D numeric feature vector used for active diversity and preference modeling.
    /// Excludes `mid_share` (= 1 - sub - low_mid - high) to avoid exact linear collinearity.
    pub fn feature_vector(&self) -> [f64; 10] {
        [
            self.stats
                .spectral_centroid_hz
                .unwrap_or(20.0)
                .max(20.0)
                .ln(),
            self.stats
                .spectral_bandwidth_hz
                .unwrap_or(1.0)
                .max(1.0)
                .ln(),
            self.stats.crest_factor_db.unwrap_or(0.0),
            self.stats.stereo_correlation.unwrap_or(0.0),
            self.sub_share,
            self.low_mid_share,
            self.high_share,
            self.spectral_flatness,
            self.spectral_flux_mean,
            self.dynamic_contrast_db,
        ]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConditioningSurvival {
    pub source_frames: u32,
    pub downstream_frames: u32,
    pub compared_windows: usize,
    pub macro_energy_correlation: f64,
    pub rhythmic_activity_correlation: f64,
    pub spectral_arc_correlation: f64,
    pub band_balance_l1_shift: f64,
    pub dynamic_contrast_delta_db: f64,
    pub loudness_delta_db: f64,
    pub flatness_delta: f64,
    pub source_eval: AudioEvaluation,
    pub downstream_eval: AudioEvaluation,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScoreEvaluation {
    pub bars: u32,
    pub tracks: usize,
    pub total_notes: usize,
    pub glide_notes: usize,
    pub automation_points: usize,
    pub unique_meters: usize,
    pub unique_chord_functions: usize,
    pub melodic_stagnation_index: f64,
    pub motif_recurrence: f64,
    pub motif_development_score: f64,
    pub harmonic_diversity_bits: f64,
    pub pitch_class_entropy_bits: f64,
    pub interval_entropy_bits: f64,
    pub rhythmic_density_mean: f64,
    pub rhythmic_density_cv: f64,
    pub ioi_entropy_bits: f64,
    pub long_range_coherence: f64,
    pub section_contrast: f64,
    pub voice_independence: f64,
    pub compression_ratio_proxy: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegisterAudit {
    pub hz: f64,
    pub rms: f64,
    pub peak: f32,
    pub dc: f64,
    pub late_to_early_rms_ratio: f64,
    pub inharmonic_share: f64,
    pub alias_excess_db: f64,
    pub stable: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EquationAudit {
    pub registers: Vec<RegisterAudit>,
    pub all_stable: bool,
    pub max_alias_excess_db: f64,
    pub max_dc: f64,
    pub cost: Cost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackLabel {
    ThisRocks,
    Ehhh,
    Nahhh,
    WeirdButInteresting,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RatingRecord {
    pub id: String,
    pub artifact: String,
    pub rater: String,
    pub label: FeedbackLabel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<Vec<f64>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairwiseComparison {
    pub winner: String,
    pub loser: String,
    pub rater: String,
    pub criterion: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PreferenceLedger {
    pub schema: u32,
    pub ratings: Vec<RatingRecord>,
    #[serde(default)]
    pub comparisons: Vec<PairwiseComparison>,
}

impl Default for PreferenceLedger {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            ratings: Vec::new(),
            comparisons: Vec::new(),
        }
    }
}

impl PreferenceLedger {
    pub fn load_or_new(path: &Path) -> Result<Self> {
        if path.exists() {
            crate::load_json(path)
        } else {
            Ok(Self::default())
        }
    }

    pub fn save_atomic(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        {
            let file = File::create(&tmp)?;
            let mut writer = BufWriter::new(file);
            serde_json::to_writer_pretty(&mut writer, self)?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
        fs::rename(tmp, path)?;
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct CandidateItem {
    pub id: String,
    pub artifact: String,
    pub family_id: Option<String>,
    pub features: Vec<f64>,
    pub technical_passed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CuratedCandidate {
    pub id: String,
    pub artifact: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family_id: Option<String>,
    pub selection_reason: String,
    pub pred_preference: f64,
    pub uncertainty: f64,
    pub feature_novelty: f64,
    pub pred_weird_interest: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditionManifest {
    pub schema: u32,
    pub requested_count: usize,
    pub candidate_pool_size: usize,
    pub rejected_technical: usize,
    pub rated_count: usize,
    pub selected: Vec<CuratedCandidate>,
}

fn decode_mono_frames<R: Read>(
    reader: &mut WavReader<R>,
    channels: u16,
) -> Result<(Vec<f64>, bool)> {
    let mut mono = Vec::with_capacity(reader.duration() as usize);
    let mut finite = true;
    let mut lane = 0u16;
    let mut acc = 0.0f64;
    if reader.spec().sample_format == SampleFormat::Float {
        for x in reader.samples::<f32>() {
            let v = f64::from(x?);
            if !v.is_finite() {
                finite = false;
            }
            acc += v;
            lane += 1;
            if lane == channels {
                mono.push(acc / f64::from(channels));
                acc = 0.0;
                lane = 0;
            }
        }
    } else {
        let scale = 2.0f64.powi(i32::from(reader.spec().bits_per_sample) - 1);
        for x in reader.samples::<i32>() {
            let v = f64::from(x?) / scale;
            acc += v;
            lane += 1;
            if lane == channels {
                mono.push(acc / f64::from(channels));
                acc = 0.0;
                lane = 0;
            }
        }
    }
    Ok((mono, finite))
}

struct WavTrajectories {
    eval: AudioEvaluation,
    rms_frames: Vec<f64>,
    flux_frames: Vec<f64>,
    centroid_frames: Vec<f64>,
}

fn evaluate_wav_with_trajectories(path: &Path) -> Result<WavTrajectories> {
    let stats = analysis::wav(path)?;
    let mut reader = WavReader::open(path)?;
    let spec = reader.spec();
    let (mono, finite) = decode_mono_frames(&mut reader, spec.channels)?;
    require(!mono.is_empty(), "empty WAV")?;

    let mean_rms = ((stats.rms[0] * stats.rms[0] + stats.rms[1] * stats.rms[1]) * 0.5).sqrt();
    let loudness_proxy_dbfs = 20.0 * mean_rms.max(1e-12).log10();
    let low_dc = stats.dc[0].abs().max(stats.dc[1].abs()) < 0.01;
    let zero_clip = stats.clip_samples == 0;
    let non_silent = mean_rms > 1e-4;
    let technical = TechnicalCheck {
        finite,
        zero_clip,
        low_dc,
        non_silent,
        passed: finite && zero_clip && low_dc && non_silent,
    };

    // 100 ms blocks for macro RMS envelope and dynamic contrast.
    let block_len = (spec.sample_rate as usize / 10).max(256);
    let mut rms_frames = Vec::new();
    let mut rms_db = Vec::new();
    for chunk in mono.chunks(block_len) {
        let r = (chunk.iter().map(|&x| x * x).sum::<f64>() / chunk.len() as f64).sqrt();
        rms_frames.push(r);
        rms_db.push(20.0 * r.max(1e-9).log10());
    }
    let dynamic_contrast_db = if rms_db.len() >= 2 {
        let mut sorted = rms_db;
        sorted.sort_by(f64::total_cmp);
        let p20 = sorted[(sorted.len() - 1) * 20 / 100];
        let p90 = sorted[(sorted.len() - 1) * 90 / 100];
        (p90 - p20).max(0.0)
    } else {
        0.0
    };

    // Spectral bands, flatness, flux, and per-window centroid trajectories.
    let bins = EVAL_FFT / 2 + 1;
    let hann: Vec<f64> = (0..EVAL_FFT)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / EVAL_FFT as f64).cos())
        .collect();
    let fft = FftPlanner::new().plan_fft_forward(EVAL_FFT);
    let mut scratch = vec![Complex64::default(); fft.get_inplace_scratch_len()];
    let mut buf = vec![Complex64::default(); EVAL_FFT];

    let hop_base = EVAL_FFT / 2;
    let max_windows = 1024usize;
    let total_hops = mono.len().saturating_sub(EVAL_FFT) / hop_base + 1;
    let hop = if total_hops > max_windows {
        (mono.len() / max_windows).max(hop_base)
    } else {
        hop_base
    };

    let mut mean_power = vec![0.0f64; bins];
    let mut prev_mag: Option<Vec<f64>> = None;
    let mut flux_frames = Vec::new();
    let mut centroid_frames = Vec::new();
    let mut cur_mag = vec![0.0f64; bins];
    let hz_step = f64::from(spec.sample_rate) / EVAL_FFT as f64;
    let mut windows = 0usize;

    let mut pos = 0usize;
    while pos < mono.len() && (pos + EVAL_FFT <= mono.len() || windows == 0) {
        let end = (pos + EVAL_FFT).min(mono.len());
        let len = end - pos;
        for i in 0..len {
            buf[i] = Complex64::new(mono[pos + i] * hann[i], 0.0);
        }
        buf[len..].fill(Complex64::default());
        fft.process_with_scratch(&mut buf, &mut scratch);

        let mut mag_norm = 0.0f64;
        let mut p_sum = 0.0f64;
        let mut p_cent = 0.0f64;
        for i in 1..bins {
            let p = buf[i].norm_sqr();
            let m = p.sqrt();
            mean_power[i] += p;
            cur_mag[i] = m;
            mag_norm += p;
            p_sum += p;
            p_cent += (i as f64 * hz_step) * p;
        }
        let norm_sqrt = mag_norm.sqrt().max(1e-18);
        for m in &mut cur_mag[1..bins] {
            *m /= norm_sqrt;
        }
        if let Some(prev) = &mut prev_mag {
            let diff_sq: f64 = cur_mag[1..bins]
                .iter()
                .zip(&prev[1..bins])
                .map(|(a, b)| (a - b).powi(2))
                .sum();
            flux_frames.push(diff_sq.sqrt());
            prev.copy_from_slice(&cur_mag);
        } else {
            prev_mag = Some(cur_mag.clone());
        }
        centroid_frames.push(if p_sum > 1e-24 { p_cent / p_sum } else { 0.0 });
        windows += 1;
        if pos + EVAL_FFT >= mono.len() {
            break;
        }
        pos += hop;
    }

    let mut sub = 0.0f64;
    let mut low_mid = 0.0f64;
    let mut mid = 0.0f64;
    let mut high = 0.0f64;
    let mut log_sum = 0.0f64;
    let mut lin_sum = 0.0f64;
    let mut flat_count = 0usize;
    for (i, &p_raw) in mean_power.iter().enumerate().skip(1) {
        let p = p_raw / windows.max(1) as f64;
        let f = i as f64 * hz_step;
        if f >= 20.0 {
            if f < 80.0 {
                sub += p;
            } else if f < 400.0 {
                low_mid += p;
            } else if f < 2500.0 {
                mid += p;
            } else {
                high += p;
            }
            log_sum += p.max(1e-24).ln();
            lin_sum += p;
            flat_count += 1;
        }
    }
    let band_total = (sub + low_mid + mid + high).max(1e-24);
    let spectral_flatness = if flat_count > 0 && lin_sum > 1e-24 {
        ((log_sum / flat_count as f64).exp() / (lin_sum / flat_count as f64)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (spectral_flux_mean, spectral_flux_std) = if flux_frames.is_empty() {
        (0.0, 0.0)
    } else {
        let n = flux_frames.len() as f64;
        let mean = flux_frames.iter().sum::<f64>() / n;
        let var = flux_frames.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
        (mean, var.sqrt())
    };

    Ok(WavTrajectories {
        eval: AudioEvaluation {
            technical,
            stats,
            loudness_proxy_dbfs,
            sub_share: sub / band_total,
            low_mid_share: low_mid / band_total,
            mid_share: mid / band_total,
            high_share: high / band_total,
            spectral_flatness,
            spectral_flux_mean,
            spectral_flux_std,
            dynamic_contrast_db,
        },
        rms_frames,
        flux_frames,
        centroid_frames,
    })
}

pub fn evaluate_wav(path: &Path) -> Result<AudioEvaluation> {
    Ok(evaluate_wav_with_trajectories(path)?.eval)
}

fn pearson(xs: &[f64], ys: &[f64]) -> f64 {
    let n = xs.len().min(ys.len());
    if n < 2 {
        return 0.0;
    }
    let mx = xs[..n].iter().sum::<f64>() / n as f64;
    let my = ys[..n].iter().sum::<f64>() / n as f64;
    let mut num = 0.0;
    let mut vx = 0.0;
    let mut vy = 0.0;
    for (&x, &y) in xs[..n].iter().zip(&ys[..n]) {
        let dx = x - mx;
        let dy = y - my;
        num += dx * dy;
        vx += dx * dx;
        vy += dy * dy;
    }
    let den = (vx * vy).sqrt();
    if den <= 1e-24 {
        0.0
    } else {
        (num / den).clamp(-1.0, 1.0)
    }
}

pub fn compare_conditioning(
    source_wav: &Path,
    downstream_wav: &Path,
) -> Result<ConditioningSurvival> {
    let src = evaluate_wav_with_trajectories(source_wav)?;
    let dst = evaluate_wav_with_trajectories(downstream_wav)?;
    let compared_windows = src
        .rms_frames
        .len()
        .min(dst.rms_frames.len())
        .min(src.centroid_frames.len())
        .min(dst.centroid_frames.len());
    let band_balance_l1_shift = (src.eval.sub_share - dst.eval.sub_share).abs()
        + (src.eval.low_mid_share - dst.eval.low_mid_share).abs()
        + (src.eval.mid_share - dst.eval.mid_share).abs()
        + (src.eval.high_share - dst.eval.high_share).abs();
    Ok(ConditioningSurvival {
        source_frames: src.eval.stats.frames,
        downstream_frames: dst.eval.stats.frames,
        compared_windows,
        macro_energy_correlation: pearson(&src.rms_frames, &dst.rms_frames),
        rhythmic_activity_correlation: pearson(&src.flux_frames, &dst.flux_frames),
        spectral_arc_correlation: pearson(&src.centroid_frames, &dst.centroid_frames),
        band_balance_l1_shift,
        dynamic_contrast_delta_db: dst.eval.dynamic_contrast_db - src.eval.dynamic_contrast_db,
        loudness_delta_db: dst.eval.loudness_proxy_dbfs - src.eval.loudness_proxy_dbfs,
        flatness_delta: dst.eval.spectral_flatness - src.eval.spectral_flatness,
        source_eval: src.eval,
        downstream_eval: dst.eval,
    })
}

fn shannon_entropy_bits<T: Eq + std::hash::Hash>(items: impl Iterator<Item = T>) -> f64 {
    let mut counts: HashMap<T, usize> = HashMap::new();
    let mut total = 0usize;
    for item in items {
        *counts.entry(item).or_insert(0) += 1;
        total += 1;
    }
    if total == 0 {
        return 0.0;
    }
    let n = total as f64;
    let mut vals: Vec<usize> = counts.into_values().collect();
    vals.sort_unstable();
    -vals
        .into_iter()
        .map(|c| {
            let p = c as f64 / n;
            p * p.ln() / std::f64::consts::LN_2
        })
        .sum::<f64>()
}

fn cosine(a: &[f64], b: &[f64]) -> f64 {
    let mut dot = 0.0;
    let mut na = 0.0;
    let mut nb = 0.0;
    for (&x, &y) in a.iter().zip(b) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let den = (na * nb).sqrt();
    if den <= 1e-24 {
        0.0
    } else {
        (dot / den).clamp(0.0, 1.0)
    }
}

fn primary_melodic_track(score: &Score) -> Option<&Track> {
    for preferred in ["pilot", "lead", "vocal"] {
        if let Some(t) = score
            .tracks
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(preferred) && !t.notes.is_empty())
        {
            return Some(t);
        }
    }
    score
        .tracks
        .iter()
        .filter(|t| {
            !t.instrument.kind.percussion()
                && !t.notes.is_empty()
                && !t.name.eq_ignore_ascii_case("sub")
                && !t.name.eq_ignore_ascii_case("bass")
        })
        .max_by_key(|t| t.notes.len())
        .or_else(|| {
            score
                .tracks
                .iter()
                .filter(|t| !t.instrument.kind.percussion() && !t.notes.is_empty())
                .max_by_key(|t| t.notes.len())
        })
}

fn bar_boundaries(score: &Score) -> Vec<u32> {
    let mut bounds = Vec::with_capacity(score.bars as usize + 1);
    let mut segs: Vec<(u32, u32, u32)> = Vec::new();
    for (at, change) in score.conductor() {
        segs.push((change.bar, at, change.bar_ticks()));
    }
    for bar in 0..score.bars {
        let idx = segs.partition_point(|&(b, _, _)| b <= bar) - 1;
        let (seg_bar, seg_tick, bar_ticks) = segs[idx];
        bounds.push(seg_tick + (bar - seg_bar) * bar_ticks);
    }
    bounds.push(score.total_ticks());
    bounds
}

fn bar_repeat_ratio(track: &Track, bounds: &[u32]) -> f64 {
    let bars = bounds.len().saturating_sub(1);
    if bars < 3 {
        return 0.0;
    }
    let mut per_bar: Vec<Vec<(u32, u8, u32)>> = vec![Vec::new(); bars];
    for n in &track.notes {
        let b = (bounds.partition_point(|&t| t <= n.tick).saturating_sub(1)).min(bars - 1);
        let rel_tick = n.tick - bounds[b];
        per_bar[b].push((rel_tick, n.pitch.midi, n.duration));
    }
    let mut checked = 0usize;
    let mut repeated = 0usize;
    for b in 2..bars {
        if per_bar[b].is_empty() {
            continue;
        }
        checked += 1;
        if per_bar[b] == per_bar[b - 1] || per_bar[b] == per_bar[b - 2] {
            repeated += 1;
        }
    }
    if checked == 0 {
        0.0
    } else {
        repeated as f64 / checked as f64
    }
}

pub fn evaluate_score(score: &Score) -> Result<ScoreEvaluation> {
    score.validate()?;
    let bounds = bar_boundaries(score);
    let bars = score.bars as usize;

    let mut total_notes = 0usize;
    let mut glide_notes = 0usize;
    let mut automation_points = 0usize;
    let mut pitched_tracks = Vec::new();
    for t in &score.tracks {
        total_notes += t.notes.len();
        glide_notes += t.notes.iter().filter(|n| n.glide_cents != 0).count();
        automation_points += t.automation.len();
        if !t.instrument.kind.percussion() && !t.notes.is_empty() {
            pitched_tracks.push(t);
        }
    }

    let mut meters = HashSet::new();
    meters.insert(score.meter);
    for point in &score.timing {
        meters.insert(point.meter);
    }
    let unique_chord_functions = score
        .harmony
        .iter()
        .map(|h| h.function.as_str())
        .collect::<HashSet<_>>()
        .len();

    let harmonic_diversity_bits = shannon_entropy_bits(
        score
            .harmony
            .iter()
            .map(|h| (h.root % 12, h.function.as_str())),
    );

    let mut pcs = Vec::new();
    let mut intervals = Vec::new();
    let mut iois = Vec::new();
    let mut onset_track_counts: HashMap<u32, usize> = HashMap::new();
    let mut total_pitched_notes = 0usize;
    let mut bigrams = HashSet::new();
    let mut total_bigrams = 0usize;
    let mut bar_pc_hist = vec![[0.0f64; 12]; bars];
    let mut bar_density = vec![0usize; bars];

    for t in &pitched_tracks {
        total_pitched_notes += t.notes.len();
        let mut prev_token: Option<(i32, u8)> = None;
        let mut track_ticks = HashSet::new();
        for w in t.notes.windows(2) {
            let iv = (i32::from(w[1].pitch.midi) - i32::from(w[0].pitch.midi)).clamp(-24, 24);
            intervals.push(iv);
            let dt = w[1].tick.saturating_sub(w[0].tick);
            iois.push((dt / 60).min(64));
            let dur_bucket = (w[1].duration / 120).min(16) as u8;
            let token = (iv, dur_bucket);
            if let Some(prev) = prev_token {
                bigrams.insert((prev, token));
                total_bigrams += 1;
            }
            prev_token = Some(token);
        }
        for n in &t.notes {
            pcs.push(n.pitch.midi % 12);
            let b = (bounds.partition_point(|&bt| bt <= n.tick).saturating_sub(1)).min(bars - 1);
            bar_pc_hist[b][usize::from(n.pitch.midi % 12)] += 1.0;
            bar_density[b] += 1;
            if track_ticks.insert(n.tick) {
                *onset_track_counts.entry(n.tick).or_insert(0) += 1;
            }
        }
    }
    for t in &score.tracks {
        if t.instrument.kind.percussion() {
            for n in &t.notes {
                let b =
                    (bounds.partition_point(|&bt| bt <= n.tick).saturating_sub(1)).min(bars - 1);
                bar_density[b] += 1;
            }
        }
    }

    // Stagnation: primary track consecutive same-PC + mean pitched bar-repeat ratio.
    let same_pc_ratio = primary_melodic_track(score).map_or(0.0, |t| {
        if t.notes.len() < 2 {
            0.0
        } else {
            let same = t
                .notes
                .windows(2)
                .filter(|w| w[0].pitch.midi % 12 == w[1].pitch.midi % 12)
                .count();
            same as f64 / (t.notes.len() - 1) as f64
        }
    });
    let mean_bar_repeat = if pitched_tracks.is_empty() {
        0.0
    } else {
        pitched_tracks
            .iter()
            .map(|t| bar_repeat_ratio(t, &bounds))
            .sum::<f64>()
            / pitched_tracks.len() as f64
    };
    let melodic_stagnation_index = (0.35 * same_pc_ratio + 0.65 * mean_bar_repeat).clamp(0.0, 1.0);

    // Motif recurrence across bar lags 1..=bars/2.
    let max_lag = (bars / 2).max(1);
    let mut rec_sum = 0.0;
    let mut rec_count = 0usize;
    for lag in 1..=max_lag {
        for b in 0..bars.saturating_sub(lag) {
            rec_sum += cosine(&bar_pc_hist[b], &bar_pc_hist[b + lag]);
            rec_count += 1;
        }
    }
    let motif_recurrence = if rec_count > 0 {
        rec_sum / rec_count as f64
    } else {
        0.0
    };

    // Motif development: recurring 3-note interval shapes on the primary melodic track
    // that appear transposed or rhythmically re-scaled (excluding exact verbatim copies).
    let motif_development_score = primary_melodic_track(score).map_or(0.0, |t| {
        if t.notes.len() < 4 {
            return 0.0;
        }
        type Shape = ([i32; 2], u8, u8);
        let mut seen: HashMap<[i32; 2], Vec<(u8, [u32; 2])>> = HashMap::new();
        let mut windows = 0usize;
        let mut developed = 0usize;
        for w in t.notes.windows(3) {
            let ivs = [
                (i32::from(w[1].pitch.midi) - i32::from(w[0].pitch.midi)).clamp(-12, 12),
                (i32::from(w[2].pitch.midi) - i32::from(w[1].pitch.midi)).clamp(-12, 12),
            ];
            let entry = seen.entry(ivs).or_default();
            let durs = [w[0].duration / 60, w[1].duration / 60];
            if entry
                .iter()
                .any(|&(p0, d0)| p0 != w[0].pitch.midi || d0 != durs)
            {
                developed += 1;
            }
            let _unused: Shape = (ivs, 0, 0);
            entry.push((w[0].pitch.midi, durs));
            windows += 1;
        }
        if windows == 0 {
            0.0
        } else {
            (developed as f64 / windows as f64).clamp(0.0, 1.0)
        }
    });

    // Long-range coherence: distant bar cosine similarity discounted by verbatim loop ratio.
    let min_dist = (bars / 3).max(2);
    let mut lr_sum = 0.0;
    let mut lr_count = 0usize;
    for b1 in 0..bars {
        for b2 in (b1 + min_dist)..bars {
            lr_sum += cosine(&bar_pc_hist[b1], &bar_pc_hist[b2]);
            lr_count += 1;
        }
    }
    let long_range_coherence = if lr_count > 0 {
        (lr_sum / lr_count as f64) * (1.0 - 0.5 * mean_bar_repeat)
    } else {
        0.0
    };

    let density_mean = bar_density.iter().sum::<usize>() as f64 / bars.max(1) as f64;
    let density_std = (bar_density
        .iter()
        .map(|&d| (d as f64 - density_mean).powi(2))
        .sum::<f64>()
        / bars.max(1) as f64)
        .sqrt();
    let rhythmic_density_cv = if density_mean > 1e-9 {
        density_std / density_mean
    } else {
        0.0
    };

    // Section contrast across adjacent sections.
    let mut section_stats = Vec::with_capacity(score.sections.len());
    for s in &score.sections {
        let start_b = s.start_bar as usize;
        let end_b = (start_b + s.bars as usize).min(bars);
        let d = bar_density[start_b..end_b].iter().sum::<usize>() as f64
            / (end_b - start_b).max(1) as f64;
        let lo_t = bounds[start_b];
        let hi_t = bounds[end_b];
        let mut p_sum = 0.0;
        let mut p_cnt = 0usize;
        for t in &pitched_tracks {
            for n in &t.notes {
                if n.tick >= lo_t && n.tick < hi_t {
                    p_sum += f64::from(n.pitch.midi);
                    p_cnt += 1;
                }
            }
        }
        let mean_p = if p_cnt > 0 {
            p_sum / p_cnt as f64
        } else {
            60.0
        };
        section_stats.push((d / (density_mean.max(1.0)), mean_p / 127.0));
    }
    let section_contrast = if section_stats.len() < 2 {
        0.0
    } else {
        section_stats
            .windows(2)
            .map(|w| (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs())
            .sum::<f64>()
            / (section_stats.len() - 1) as f64
    };

    let independent_notes = pitched_tracks
        .iter()
        .flat_map(|t| t.notes.iter())
        .filter(|n| onset_track_counts.get(&n.tick).copied().unwrap_or(1) == 1)
        .count();
    let voice_independence = if total_pitched_notes > 0 {
        independent_notes as f64 / total_pitched_notes as f64
    } else {
        0.0
    };
    let compression_ratio_proxy = if total_bigrams > 0 {
        bigrams.len() as f64 / total_bigrams as f64
    } else {
        0.0
    };

    Ok(ScoreEvaluation {
        bars: score.bars,
        tracks: score.tracks.len(),
        total_notes,
        glide_notes,
        automation_points,
        unique_meters: meters.len(),
        unique_chord_functions,
        melodic_stagnation_index,
        motif_recurrence,
        motif_development_score,
        harmonic_diversity_bits,
        pitch_class_entropy_bits: shannon_entropy_bits(pcs.into_iter()),
        interval_entropy_bits: shannon_entropy_bits(intervals.into_iter()),
        rhythmic_density_mean: density_mean,
        rhythmic_density_cv,
        ioi_entropy_bits: shannon_entropy_bits(iois.into_iter()),
        long_range_coherence,
        section_contrast,
        voice_independence,
        compression_ratio_proxy,
    })
}

fn power_spectrum(samples: &[f32], fft_size: usize) -> Vec<f64> {
    let mut buf: Vec<Complex64> = samples
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let w = 0.5 - 0.5 * (TAU * i as f64 / fft_size as f64).cos();
            Complex64::new(f64::from(x) * w, 0.0)
        })
        .collect();
    FftPlanner::new()
        .plan_fft_forward(fft_size)
        .process(&mut buf);
    (0..=fft_size / 2).map(|k| buf[k].norm_sqr()).collect()
}

pub fn audit_equation(equation: &Equation) -> Result<EquationAudit> {
    let probe = equation.compile(AUDIT_RATE_1X, 110.0)?;
    let cost = probe.cost();
    let registers_hz = [55.0, 146.83, 440.0, 1318.5];
    let mut registers = Vec::with_capacity(registers_hz.len());

    let n_1x = AUDIT_RATE_1X as usize / 2;
    let n_2x = AUDIT_RATE_2X as usize / 2;
    let mut buf_1x = vec![0.0f32; n_1x];
    let mut buf_2x = vec![0.0f32; n_2x];

    for hz in registers_hz {
        let mut p1 = equation.compile(AUDIT_RATE_1X, hz)?;
        let mut p2 = equation.compile(AUDIT_RATE_2X, hz)?;
        if p1.process(&mut buf_1x).is_err() || p2.process(&mut buf_2x).is_err() {
            registers.push(RegisterAudit {
                hz,
                rms: 0.0,
                peak: f32::INFINITY,
                dc: 0.0,
                late_to_early_rms_ratio: 0.0,
                inharmonic_share: 1.0,
                alias_excess_db: 0.0,
                stable: false,
            });
            continue;
        }
        let mut peak = 0.0f32;
        let mut sum = 0.0f64;
        let mut sq = 0.0f64;
        let mut finite = true;
        for &x in &buf_1x {
            if !x.is_finite() {
                finite = false;
                break;
            }
            peak = peak.max(x.abs());
            let xf = f64::from(x);
            sum += xf;
            sq += xf * xf;
        }
        let rms = (sq / n_1x as f64).sqrt();
        let dc = (sum / n_1x as f64).abs();
        let early_sq = buf_1x[n_1x / 4..n_1x / 2]
            .iter()
            .map(|&x| f64::from(x) * f64::from(x))
            .sum::<f64>()
            / (n_1x / 4) as f64;
        let late_sq = buf_1x[n_1x * 3 / 4..]
            .iter()
            .map(|&x| f64::from(x) * f64::from(x))
            .sum::<f64>()
            / (n_1x - n_1x * 3 / 4) as f64;
        let ratio = late_sq.sqrt() / early_sq.sqrt().max(1e-12);

        let pow_1x = power_spectrum(&buf_1x[n_1x - AUDIT_FFT_1X..], AUDIT_FFT_1X);
        let pow_2x = power_spectrum(&buf_2x[n_2x - AUDIT_FFT_2X..], AUDIT_FFT_2X);
        let bin_hz = f64::from(AUDIT_RATE_1X) / AUDIT_FFT_1X as f64;
        let fund_bins = hz / bin_hz;
        let mut tot_1x = 0.0;
        let mut inh_1x = 0.0;
        let mut tot_2x = 0.0;
        let mut inh_2x = 0.0;
        for k in 1..pow_1x.len() {
            let m = ((k as f64) / fund_bins).round().max(1.0);
            let is_harmonic = (k as f64 - m * fund_bins).abs() <= 1.5;
            tot_1x += pow_1x[k];
            tot_2x += pow_2x[k];
            if !is_harmonic {
                inh_1x += pow_1x[k];
                inh_2x += pow_2x[k];
            }
        }
        let share_1x = inh_1x / tot_1x.max(1e-24);
        let share_2x = inh_2x / tot_2x.max(1e-24);
        let alias_excess_db = 10.0 * ((share_1x + 1e-6) / (share_2x + 1e-6)).log10();
        let stable =
            finite && peak <= 2.0 && rms > 1e-4 && dc < 0.1 && (0.05..=4.0).contains(&ratio);
        registers.push(RegisterAudit {
            hz,
            rms,
            peak,
            dc,
            late_to_early_rms_ratio: ratio,
            inharmonic_share: share_2x,
            alias_excess_db,
            stable,
        });
    }

    let all_stable = registers.iter().all(|r| r.stable);
    let max_alias_excess_db = registers
        .iter()
        .map(|r| r.alias_excess_db)
        .fold(f64::NEG_INFINITY, f64::max);
    let max_dc = registers.iter().map(|r| r.dc).fold(0.0f64, f64::max);
    Ok(EquationAudit {
        registers,
        all_stable,
        max_alias_excess_db,
        max_dc,
        cost,
    })
}

fn invert_spd(mat: &[Vec<f64>]) -> Result<Vec<Vec<f64>>> {
    let n = mat.len();
    let mut a = vec![vec![0.0; 2 * n]; n];
    for i in 0..n {
        for j in 0..n {
            a[i][j] = mat[i][j];
        }
        a[i][n + i] = 1.0;
    }
    for col in 0..n {
        let mut pivot = col;
        let mut best = a[col][col].abs();
        for (r, row) in a.iter().enumerate().skip(col + 1) {
            if row[col].abs() > best {
                best = row[col].abs();
                pivot = r;
            }
        }
        require(best > 1e-12, "singular design matrix in ridge regression")?;
        a.swap(col, pivot);
        let div = a[col][col];
        for v in &mut a[col] {
            *v /= div;
        }
        let pivot_row = a[col].clone();
        for (r, row) in a.iter_mut().enumerate() {
            if r == col {
                continue;
            }
            let factor = row[col];
            for (dst, &src) in row.iter_mut().zip(&pivot_row) {
                *dst -= factor * src;
            }
        }
    }
    Ok(a.into_iter().map(|row| row[n..].to_vec()).collect())
}

struct RidgePosterior {
    weights: Vec<f64>,
    cov: Vec<Vec<f64>>,
    means: Vec<f64>,
    stds: Vec<f64>,
    dim: usize,
}

impl RidgePosterior {
    fn fit(
        xs: &[&[f64]],
        ys: &[f64],
        means: Vec<f64>,
        stds: Vec<f64>,
        lambda: f64,
    ) -> Result<Self> {
        let dim = means.len();
        let p = dim + 1;
        let mut xtx = vec![vec![0.0; p]; p];
        for (i, row) in xtx.iter_mut().enumerate() {
            row[i] = lambda;
        }
        let mut xty = vec![0.0; p];
        for (&x, &y) in xs.iter().zip(ys) {
            let mut phi = Vec::with_capacity(p);
            phi.push(1.0);
            for d in 0..dim {
                phi.push((x[d] - means[d]) / stds[d]);
            }
            for i in 0..p {
                xty[i] += phi[i] * y;
                for j in 0..p {
                    xtx[i][j] += phi[i] * phi[j];
                }
            }
        }
        let cov = invert_spd(&xtx)?;
        let mut weights = vec![0.0; p];
        for i in 0..p {
            weights[i] = (0..p).map(|j| cov[i][j] * xty[j]).sum();
        }
        Ok(Self {
            weights,
            cov,
            means,
            stds,
            dim,
        })
    }

    fn predict(&self, x: &[f64]) -> (f64, f64) {
        let mut phi = Vec::with_capacity(self.dim + 1);
        phi.push(1.0);
        for d in 0..self.dim {
            phi.push((x[d] - self.means[d]) / self.stds[d]);
        }
        let mean: f64 = self.weights.iter().zip(&phi).map(|(w, v)| w * v).sum();
        let mut var = 0.0;
        for (i, row) in self.cov.iter().enumerate() {
            let s: f64 = row.iter().zip(&phi).map(|(c, v)| c * v).sum();
            var += phi[i] * s;
        }
        (mean, var.max(0.0).sqrt())
    }
}

fn standardize_params(pool: &[&CandidateItem]) -> Result<(Vec<f64>, Vec<f64>)> {
    let dim = pool.first().map_or(0, |c| c.features.len());
    require(dim > 0, "candidate features cannot be empty")?;
    for c in pool {
        require(
            c.features.len() == dim,
            "inconsistent candidate feature length",
        )?;
    }
    let n = pool.len() as f64;
    let mut means = vec![0.0; dim];
    for c in pool {
        for (d, &v) in c.features.iter().enumerate() {
            means[d] += v / n;
        }
    }
    let mut stds = vec![0.0; dim];
    for c in pool {
        for (d, &v) in c.features.iter().enumerate() {
            stds[d] += (v - means[d]).powi(2) / n;
        }
    }
    for s in &mut stds {
        *s = s.sqrt();
        if *s < 1e-9 {
            *s = 1.0;
        }
    }
    Ok((means, stds))
}

fn std_dist(a: &[f64], b: &[f64], means: &[f64], stds: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .enumerate()
        .map(|(d, (&x, &y))| ((x - means[d]) / stds[d] - (y - means[d]) / stds[d]).powi(2))
        .sum::<f64>()
        .sqrt()
}

pub fn curate(
    pool: &[CandidateItem],
    ledger: &PreferenceLedger,
    count: usize,
) -> Result<AuditionManifest> {
    require(count > 0, "curation count must be positive")?;
    let valid: Vec<&CandidateItem> = pool.iter().filter(|c| c.technical_passed).collect();
    let rejected_technical = pool.len() - valid.len();
    require(!valid.is_empty(), "no candidates passed technical checks")?;

    let rated_ids: HashSet<&str> = ledger.ratings.iter().map(|r| r.artifact.as_str()).collect();
    let mut unrated: Vec<&CandidateItem> = valid
        .iter()
        .copied()
        .filter(|c| !rated_ids.contains(c.id.as_str()) && !rated_ids.contains(c.artifact.as_str()))
        .collect();
    if unrated.is_empty() {
        unrated = valid.clone();
    }

    let (means, stds) = standardize_params(&valid)?;
    let dim = means.len();
    let mut rated_xs: Vec<&[f64]> = Vec::new();
    let mut pref_ys = Vec::new();
    let mut weird_ys = Vec::new();
    for r in &ledger.ratings {
        let feat = r.features.as_deref().or_else(|| {
            pool.iter()
                .find(|c| c.id == r.artifact || c.artifact == r.artifact)
                .map(|c| c.features.as_slice())
        });
        if let Some(f) = feat {
            if f.len() == dim {
                rated_xs.push(f);
                let (p, w) = match r.label {
                    FeedbackLabel::ThisRocks => (1.0, 0.35),
                    FeedbackLabel::Ehhh => (0.0, 0.0),
                    FeedbackLabel::Nahhh => (-1.0, -0.25),
                    FeedbackLabel::WeirdButInteresting => (0.0, 1.0),
                };
                pref_ys.push(p);
                weird_ys.push(w);
            }
        }
    }

    let target = count.min(unrated.len());
    let mut selected = Vec::with_capacity(target);
    let mut reference_feats: Vec<Vec<f64>> = rated_xs.iter().map(|f| f.to_vec()).collect();
    let mut used = vec![false; unrated.len()];

    if rated_xs.len() < 2 {
        // Cold-start diversity: pick nearest to pool centroid, then greedy farthest-point (k-center).
        let first_idx = unrated
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let da = std_dist(&a.features, &means, &means, &stds);
                let db = std_dist(&b.features, &means, &means, &stds);
                da.total_cmp(&db)
            })
            .map(|(i, _)| i)
            .unwrap();
        let mut pick_idx = first_idx;
        for step in 0..target {
            if step > 0 {
                pick_idx = (0..unrated.len())
                    .filter(|&i| !used[i])
                    .max_by(|&a, &b| {
                        let na = reference_feats
                            .iter()
                            .map(|f| std_dist(&unrated[a].features, f, &means, &stds))
                            .fold(f64::INFINITY, f64::min);
                        let nb = reference_feats
                            .iter()
                            .map(|f| std_dist(&unrated[b].features, f, &means, &stds))
                            .fold(f64::INFINITY, f64::min);
                        na.total_cmp(&nb)
                    })
                    .unwrap();
            }
            used[pick_idx] = true;
            let c = unrated[pick_idx];
            let novelty = if reference_feats.is_empty() {
                0.0
            } else {
                reference_feats
                    .iter()
                    .map(|f| std_dist(&c.features, f, &means, &stds))
                    .fold(f64::INFINITY, f64::min)
            };
            selected.push(CuratedCandidate {
                id: c.id.clone(),
                artifact: c.artifact.clone(),
                family_id: c.family_id.clone(),
                selection_reason: if step == 0 {
                    "cold_start_centroid".into()
                } else {
                    "cold_start_diversity".into()
                },
                pred_preference: 0.0,
                uncertainty: 1.0,
                feature_novelty: novelty,
                pred_weird_interest: 0.0,
            });
            reference_feats.push(c.features.clone());
        }
    } else {
        let pref_model =
            RidgePosterior::fit(&rated_xs, &pref_ys, means.clone(), stds.clone(), 1.0)?;
        let weird_model =
            RidgePosterior::fit(&rated_xs, &weird_ys, means.clone(), stds.clone(), 1.0)?;
        let slots = [
            "exploit_preference",
            "max_uncertainty",
            "max_novelty",
            "weird_interest",
        ];
        for step in 0..target {
            let slot = slots[step % slots.len()];
            let pick_idx = (0..unrated.len())
                .filter(|&i| !used[i])
                .max_by(|&a, &b| {
                    let score_of = |idx: usize| {
                        let c = unrated[idx];
                        let (pref, unc) = pref_model.predict(&c.features);
                        let (weird, _) = weird_model.predict(&c.features);
                        let nov = reference_feats
                            .iter()
                            .map(|f| std_dist(&c.features, f, &means, &stds))
                            .fold(f64::INFINITY, f64::min);
                        match slot {
                            "exploit_preference" => pref + 0.1 * nov.min(3.0),
                            "max_uncertainty" => unc + 0.15 * nov.min(3.0),
                            "max_novelty" => nov,
                            _ => weird + 0.2 * unc + 0.1 * nov.min(3.0),
                        }
                    };
                    score_of(a).total_cmp(&score_of(b))
                })
                .unwrap();
            used[pick_idx] = true;
            let c = unrated[pick_idx];
            let (pred_preference, uncertainty) = pref_model.predict(&c.features);
            let (pred_weird_interest, _) = weird_model.predict(&c.features);
            let feature_novelty = reference_feats
                .iter()
                .map(|f| std_dist(&c.features, f, &means, &stds))
                .fold(f64::INFINITY, f64::min);
            selected.push(CuratedCandidate {
                id: c.id.clone(),
                artifact: c.artifact.clone(),
                family_id: c.family_id.clone(),
                selection_reason: slot.into(),
                pred_preference,
                uncertainty,
                feature_novelty,
                pred_weird_interest,
            });
            reference_feats.push(c.features.clone());
        }
    }

    Ok(AuditionManifest {
        schema: SCHEMA,
        requested_count: count,
        candidate_pool_size: pool.len(),
        rejected_technical,
        rated_count: ledger.ratings.len(),
        selected,
    })
}
