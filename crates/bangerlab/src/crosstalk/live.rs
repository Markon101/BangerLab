//! Optional beat-loop controls. No new score fields or extra audio buses.
#![forbid(unsafe_code)]
use super::{CrosstalkOptions, ModalChamber};
use crate::{
    band::{BandEcology, BandTrack, BeatObservation, BeatPlan, GrooveRegime, MusicianId},
    civilization::{Civilization, MotifEntry},
    dsp::Stereo,
    living_math::{self as lm, SpectralPreset, TimbreSpectrum},
    music::{Pitch, Score, PPQ},
    require,
    rng::derive,
    Result,
};
use serde::Serialize;

#[derive(Clone, Debug, Default, Serialize)]
pub struct BandFeatures {
    pub voice_seed: Option<u64>,
    pub preserve_contour: bool,
    pub living_math: f64,
    pub partial_motion: f64,
    pub conductor: f32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub signature_return: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub signature_refrain: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub adaptive_reply: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply_gain: Option<f32>,
}

impl BandFeatures {
    pub fn full() -> Self {
        Self {
            preserve_contour: true,
            living_math: 0.75,
            partial_motion: 0.8,
            conductor: 0.65,
            voice_seed: None,
            signature_return: false,
            signature_refrain: false,
            adaptive_reply: false,
            reply_gain: None,
        }
    }

    pub fn validate(&self) -> Result<()> {
        require(
            [
                self.living_math,
                self.partial_motion,
                f64::from(self.conductor),
            ]
            .iter()
            .all(|x| (0.0..=1.0).contains(x)),
            "band depths must be finite in 0..=1",
        )?;
        require(
            !(self.signature_return && self.signature_refrain),
            "select either signature return or signature refrain",
        )?;
        require(
            !self.adaptive_reply || self.living_math > 0.0,
            "adaptive replies require nonzero living math",
        )?;
        if let Some(gain) = self.reply_gain {
            require(
                self.living_math > 0.0 && (0.0..=6.0).contains(&gain),
                "reply gain needs nonzero living math and a finite multiplier in 0..=6",
            )?;
        }
        require(
            self.living_math > 0.0 || self.partial_motion == 0.0,
            "partial motion needs nonzero living math",
        )
    }
}

#[derive(Serialize)]
pub(super) struct Performance {
    features: BandFeatures,
    memory_checkpoint: Option<String>,
    // Vox, Glass and Spark in canonical musician order.
    motifs: [Option<MotifEntry>; 3],
    decisions: Vec<Decision>,
    #[serde(skip)]
    math: Option<MathBand>,
    #[serde(skip)]
    density: f32,
    #[serde(skip)]
    competition: f32,
    #[serde(skip)]
    openness: f32,
}

#[derive(Serialize)]
struct Decision {
    beat: u32,
    previous_openness: Option<f32>,
    density: f32,
    competition: f32,
    gain: f32,
    theft: bool,
    recalled_from: Option<MusicianId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    signature: Option<crate::band::SignatureReturn>,
    math: Option<MathDecision>,
}

#[derive(Serialize)]
struct MathDecision {
    coherence: f64,
    burst: f64,
    pan: f64,
    morph: f64,
    shifted_notes: usize,
    tuned_notes: usize,
    replies: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_scale: Option<f32>,
}

impl Performance {
    pub(super) fn new(
        opts: &CrosstalkOptions,
        features: &BandFeatures,
        memory: Option<&Civilization>,
        band: &mut BandEcology,
        root: u8,
    ) -> Result<Self> {
        let motifs = std::array::from_fn(|i| {
            memory?.meso.musicians[i]
                .lexicon
                .entries
                .iter()
                .filter(|e| {
                    (4..=6).contains(&e.intervals.len())
                        && e.intervals.iter().all(|x| (-48..=48).contains(x))
                        && e.intervals
                            .iter()
                            .min()
                            .zip(e.intervals.iter().max())
                            .is_some_and(|(&lo, &hi)| hi > lo && hi - lo <= 28)
                })
                .max_by(|a, b| a.utility().total_cmp(&b.utility()))
                .cloned()
        });
        band.preserve_contour = features.preserve_contour;
        if features.signature_return || features.signature_refrain {
            band.enable_signatures(features.signature_refrain);
        }
        band.remembered = std::array::from_fn(|i| {
            motifs[i]
                .as_ref()
                .map(|m| rebase_recalled_motif(&m.intervals))
        });
        let math = if features.living_math > 0.0 {
            Some(MathBand::new(opts, root, band.tempo_bpm())?)
        } else {
            None
        };
        Ok(Self {
            features: features.clone(),
            math,
            motifs,
            memory_checkpoint: memory.map(|m| m.lineage.checkpoint_digest.clone()),
            decisions: Vec::new(),
            density: opts.density,
            competition: opts.competition,
            openness: 0.5,
        })
    }

    pub(super) fn enabled(&self) -> bool {
        self.features.signature_return
            || self.features.signature_refrain
            || self.features.preserve_contour
            || self.math.is_some()
            || self.features.conductor > 0.0
            || self.memory_checkpoint.is_some()
    }

    // Negative feedback: ease off in crowded passages. Hold slower decisions
    // between boundaries, respecting the user's base settings and quiet sections.
    pub(super) fn plan(
        &mut self,
        band: &mut BandEcology,
        opts: &CrosstalkOptions,
        beat: u32,
        obs: Option<&BeatObservation>,
        chamber: &ModalChamber,
    ) -> Result<BeatPlan> {
        let depth = self.features.conductor;
        let mut gain = 1.0;
        if let Some(o) = obs.filter(|_| depth > 0.0) {
            let space = if o.space_openness.is_finite() {
                o.space_openness.clamp(0.0, 1.0)
            } else {
                self.openness
            };
            self.openness += 0.25 * (space - self.openness);
            gain += depth * 0.24 * (space - 0.5);
            if beat % 4 == 0 {
                self.density =
                    (opts.density * (1.0 + depth * 0.52 * (self.openness - 0.5))).clamp(0.0, 1.0);
            }
            if beat % 16 == 0 && opts.competition > 0.15 {
                let transfers = self
                    .decisions
                    .iter()
                    .rev()
                    .take(16)
                    .filter(|d| d.theft)
                    .count();
                let change = 0.08 * (1.0 - transfers as f32) + 0.24 * (self.openness - 0.5);
                self.competition =
                    (opts.competition + depth * change.clamp(-0.16, 0.16)).clamp(0.16, 1.0);
            }
            band.conduct(self.density, self.competition);
        }
        let waiting = band.remembered.each_ref().map(Option::is_some);
        let mut plan = band.step_beat(beat, obs);
        let recalled_from = plan.trace.theft.as_ref().and_then(|t| {
            let i = t.from.index();
            (i < 3 && waiting[i] && band.remembered[i].is_none()).then_some(t.from)
        });
        if gain != 1.0 {
            for n in &mut plan.notes {
                if matches!(
                    n.track,
                    BandTrack::VoxTouch | BandTrack::GlassThread | BandTrack::SparkOrbit
                ) {
                    n.velocity = (f32::from(n.velocity) * gain).round().clamp(1.0, 127.0) as u8;
                }
            }
        }
        let math = if let Some(m) = &mut self.math {
            let mut decision = m.shape(&mut plan, obs, chamber, self.features.living_math, opts)?;
            if self.features.adaptive_reply {
                // The trace contains the already fused prior-beat space estimate.
                // With coupling off this is the band's symbolic prior alone.
                let silence = plan.trace.regime == GrooveRegime::Vacuum;
                if silence {
                    m.active.clear();
                    m.last_reply = None;
                }
                decision.reply_scale = Some(reply_scale(
                    self.features.reply_gain.unwrap_or(3.0),
                    plan.trace.openness,
                    m.last_reply.map(|last| beat.saturating_sub(last)),
                    silence,
                ));
            }
            Some(decision)
        } else {
            None
        };
        self.decisions.push(Decision {
            beat,
            previous_openness: obs
                .and_then(|o| o.space_openness.is_finite().then_some(o.space_openness)),
            density: self.density,
            competition: self.competition,
            gain,
            recalled_from,
            signature: band.take_signature_return(),
            theft: plan.trace.theft.is_some(),
            math,
        });
        Ok(plan)
    }

    pub(super) fn replies(
        &mut self,
        score: &Score,
        previous: &[usize],
        gain_lanes: &[&[(usize, f32)]],
        stems: &mut [Vec<Stereo>],
        start: usize,
        end: usize,
    ) -> Result<()> {
        let Some(math) = &mut self.math else {
            return Ok(());
        };
        let decision = self.decisions.last_mut().ok_or("missing beat decision")?;
        let d = decision.math.as_mut().ok_or("missing math decision")?;
        let scale = d.reply_scale.or(self.features.reply_gain).unwrap_or(1.0);
        if scale == 0.0 {
            return Ok(());
        }
        // Double the band's actual accent notes. No independent clock, no
        // invented notes in a rest, and the desk and listener both hear it.
        for track in [BandTrack::VoxTouch, BandTrack::SparkOrbit] {
            let t = track.index();
            for (i, n) in score.tracks[t].notes[previous[t]..].iter().enumerate() {
                let rate = math.rate;
                let at = score.frame(n.tick, rate);
                let gate = score.frame(n.tick + n.duration, rate).saturating_sub(at);
                let hz = f64::from(n.pitch.hz());
                if hz <= 16.0 || hz >= 0.44 * f64::from(rate) || gate == 0 {
                    continue;
                }
                let seed = derive(
                    score.seed,
                    &[
                        u64::from_be_bytes(*b"reply.ot"),
                        t as u64,
                        (previous[t] + i) as u64,
                    ],
                );
                let mut voice = lm::WassersteinMorphVoice::new(
                    rate,
                    hz,
                    TimbreSpectrum::preset(SpectralPreset::Choir, hz)?,
                    TimbreSpectrum::preset(SpectralPreset::Glass, hz)?,
                    lm::MorphMode::WassersteinTransport,
                    seed,
                )?;
                voice.set_partial_motion(self.features.partial_motion)?;
                voice.set_pan(d.pan)?;
                voice.set_morph_immediate(0.08)?;
                voice.set_morph(d.morph)?;
                let gain = 0.085 * self.features.living_math as f32 * f32::from(n.velocity) / 127.0;
                math.active.push(Reply {
                    track: t,
                    at,
                    gate,
                    gain: gain * scale,
                    voice,
                });
                d.replies += 1;
                math.last_reply = Some(decision.beat);
            }
        }
        math.mix(stems, gain_lanes, start, end)
    }

    pub(super) fn tail(
        &mut self,
        gain_lanes: &[&[(usize, f32)]],
        stems: &mut [Vec<Stereo>],
        start: usize,
        end: usize,
    ) -> Result<()> {
        if let Some(math) = &mut self.math {
            math.mix(stems, gain_lanes, start, end)?;
        }
        Ok(())
    }
}

struct Reply {
    track: usize,
    at: usize,
    gate: usize,
    gain: f32,
    voice: lm::WassersteinMorphVoice,
}

// Hold one scale for the lifetime of a note. A gap of four beats lets
// the next accent step out. Rapid replies sit behind the original lead.
fn reply_scale(ceiling: f32, openness: f32, gap: Option<u32>, silence: bool) -> f32 {
    if silence || ceiling == 0.0 {
        return 0.0;
    }
    let space = if openness.is_finite() { openness } else { 0.0 };
    let room = crate::dsp::smooth((space - 0.25) / 0.55);
    let rest = crate::dsp::smooth(gap.unwrap_or(4) as f32 / 4.0);
    let floor = ceiling.min(0.72);
    floor + (ceiling - floor) * room * rest
}

struct MathBand {
    last_reply: Option<u32>,
    root: u8,
    rate: u32,
    seconds: f64,
    tuning: lm::AdaptiveTuningEngine,
    spectrum: TimbreSpectrum,
    groove: lm::KuramotoGrooveEngine,
    sabra: lm::SabraTurbulenceEngine,
    active: Vec<Reply>,
}

impl MathBand {
    fn new(opts: &CrosstalkOptions, root: u8, bpm: f32) -> Result<Self> {
        let hz = f64::from(
            Pitch {
                midi: root,
                cents: 0,
            }
            .hz(),
        );
        let tuning = lm::AdaptiveTuningEngine::new(
            hz,
            lm::AdaptiveTuningConfig {
                curve_steps: 193,
                max_shift_cents: 22.0,
                sample_rate: opts.rate,
                ..Default::default()
            },
        )?;
        let groove = lm::KuramotoGrooveEngine::new(
            lm::KuramotoGrooveConfig {
                base_bpm: bpm.into(),
                ..Default::default()
            },
            derive(opts.seed, &[u64::from_be_bytes(*b"band.kur")]),
        )?;
        let sabra = lm::SabraTurbulenceEngine::new(
            lm::SabraTurbulenceConfig::default(),
            derive(opts.seed, &[u64::from_be_bytes(*b"band.sab")]),
        )?;
        Ok(Self {
            root,
            rate: opts.rate,
            seconds: 60.0 / f64::from(bpm),
            tuning,
            spectrum: TimbreSpectrum::preset(SpectralPreset::Choir, hz)?,
            groove,
            sabra,
            active: Vec::new(),
            last_reply: None,
        })
    }

    fn shape(
        &mut self,
        plan: &mut BeatPlan,
        obs: Option<&BeatObservation>,
        chamber: &ModalChamber,
        depth: f64,
        opts: &CrosstalkOptions,
    ) -> Result<MathDecision> {
        let (rms, flux) = obs.map_or((0.0, 0.0), |o| {
            let power = o
                .musician_rms
                .iter()
                .map(|&v| {
                    let x = if v.is_finite() { f64::from(v) } else { 0.0 };
                    x * x
                })
                .sum::<f64>();
            let flux = if o.spectral_flux.is_finite() {
                f64::from(o.spectral_flux).max(0.0)
            } else {
                0.0
            };
            (power.sqrt(), flux)
        });
        let trace = &plan.trace;
        self.groove.set_regime(match trace.regime {
            GrooveRegime::Vacuum | GrooveRegime::MicroPulse => lm::GrooveRegime::Fragmenting,
            _ if trace.handoff => lm::GrooveRegime::Reunifying,
            _ => lm::GrooveRegime::Grounded,
        });
        let dt = self.seconds / 64.0;
        let mut advance = || -> Result<_> {
            let s = self.sabra.step(dt, rms, flux)?;
            self.groove.set_turbulence_loosen(0.6 * s.burst_intensity)?;
            Ok((s, self.groove.step(dt)?))
        };
        let mut state = advance()?;
        for _ in 1..64 {
            state = advance()?;
        }
        let (s, g) = state;
        if trace.beat_in_bar == 0 || trace.chord_changed {
            self.tuning
                .set_target_roughness((1.0 - g.order_r).clamp(0.0, 1.0))?;
            self.tuning.update_with_chamber(
                self.spectrum.freqs[0],
                &self.spectrum.freqs,
                &self.spectrum.amplitudes(),
                chamber,
            )?;
        }
        let mut shifted_notes = 0;
        let mut tuned_notes = 0;
        for n in &mut plan.notes {
            let role = match n.track.musician() {
                Some(MusicianId::Vox) => lm::GrooveMusician::Lead,
                Some(MusicianId::Glass | MusicianId::Spark) => lm::GrooveMusician::Shimmer,
                _ if n.track == BandTrack::PulseHat => lm::GrooveMusician::Hat,
                _ => continue,
            };
            let dt = g.micro_timing_s[role as usize].clamp(-0.018, 0.018) * depth;
            let delta = (dt * f64::from(PPQ) / self.seconds).round() as i32;
            let offset = (n.tick_offset as i32 + delta).clamp(0, PPQ as i32 - 1) as u32;
            shifted_notes += usize::from(offset != n.tick_offset);
            n.tick_offset = offset;
            if n.track != BandTrack::PulseHat && opts.weirdness >= 0.35 {
                let degree = (i32::from(n.midi) - i32::from(self.root)).rem_euclid(12) as usize;
                let delta = (self.tuning.snapshot().offsets_cents[degree] * depth).round() as i16;
                n.cents = (n.cents + delta).clamp(-1200, 1200);
                tuned_notes += usize::from(delta != 0);
            }
        }
        Ok(MathDecision {
            coherence: g.order_r,
            burst: s.burst_intensity,
            pan: s.stereo_azimuth * 0.6,
            morph: (0.20 + 0.45 * f64::from(trace.tension) + 0.22 * s.high_shell_share)
                .clamp(0.0, 1.0),
            shifted_notes,
            tuned_notes,
            replies: 0,
            reply_scale: None,
        })
    }

    fn mix(
        &mut self,
        stems: &mut [Vec<Stereo>],
        gain_lanes: &[&[(usize, f32)]],
        start: usize,
        end: usize,
    ) -> Result<()> {
        let release = (self.rate as usize / 8).max(1);
        let attack = (self.rate as usize / 80).max(1);
        let mut scratch = [[0.0; 2]; 256];
        for a in &mut self.active {
            let first = start.max(a.at);
            let last = end.min(a.at + a.gate + release);
            if first >= last {
                continue;
            }
            let lane = gain_lanes.get(a.track).copied().unwrap_or(&[]);
            let mut gain_cursor = lane.partition_point(|p| p.0 < first);
            for (chunk, dst) in stems[a.track][first..last].chunks_mut(256).enumerate() {
                a.voice.render_block(&mut scratch[..dst.len()])?;
                for (j, (y, x)) in dst.iter_mut().zip(scratch.iter()).enumerate() {
                    let frame = first + chunk * 256 + j;
                    let age = frame - a.at;
                    let track_gain = super::eval_lane(&mut gain_cursor, lane, frame, 1.0);
                    let envelope = crate::dsp::smooth(age as f32 / attack as f32)
                        * crate::dsp::smooth((a.gate + release - age) as f32 / release as f32);
                    let scale = a.gain * envelope * track_gain;
                    for c in 0..2 {
                        y[c] += x[c] * scale;
                    }
                }
            }
        }
        self.active.retain(|a| a.at + a.gate + release > end);
        Ok(())
    }
}

/// Shift recalled lexicon motifs by whole octaves into `BandEcology`'s `root + 12`
/// interval window (`[-5, 16]`) so relative intervals and pitch classes stay intact
/// even when source entries were stored relative to `root_midi`.
fn rebase_recalled_motif(intervals: &[i16]) -> Vec<i16> {
    let (Some(&min), Some(&max)) = (intervals.iter().min(), intervals.iter().max()) else {
        return Vec::new();
    };
    let shift = (-4_i32..=4)
        .min_by_key(|&oct| {
            let s = oct * 12;
            let lo = i32::from(min) + s;
            let hi = i32::from(max) + s;
            let overshoot = (-5 - lo).max(0) + (hi - 16).max(0);
            (overshoot, oct.abs())
        })
        .unwrap_or(0)
        * 12;
    intervals
        .iter()
        .map(|&iv| (i32::from(iv) + shift) as i16)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::band::{BandConfig, EnsembleStyle, ACTIVE_MUSICIANS};

    #[test]
    fn rebase_recalled_motif_preserves_contour_and_pitch_classes() {
        // Already in BandEcology's nominal `root + 12` window: unchanged.
        assert_eq!(
            rebase_recalled_motif(&[0, 3, 7, 10, 7, 5]),
            vec![0, 3, 7, 10, 7, 5]
        );
        // Score-extracted `+12` motifs shift down cleanly by one octave.
        assert_eq!(
            rebase_recalled_motif(&[12, 15, 19, 22, 19]),
            vec![0, 3, 7, 10, 7]
        );
        assert_eq!(
            rebase_recalled_motif(&[13, 16, 18, 24, 23, 16]),
            vec![1, 4, 6, 12, 11, 4]
        );
        // Far-offset motifs shift by exact octaves into `[-5, 16]`.
        let low = rebase_recalled_motif(&[-24, -21, -17, -14]);
        assert_eq!(low, vec![0, 3, 7, 10]);
        let high = rebase_recalled_motif(&[26, 29, 33, 36]);
        assert_eq!(high, vec![2, 5, 9, 12]);
        for (src, dst) in [
            (&[13, 16, 18, 24, 23, 16][..], vec![1, 4, 6, 12, 11, 4]),
            (&[26, 29, 33, 36][..], high),
        ] {
            for (&a, &b) in src.iter().zip(dst.iter()) {
                assert_eq!((a - b).rem_euclid(12), 0);
                assert_eq!(a - src[0], b - dst[0]);
            }
        }
    }

    #[test]
    fn reply_mix_obeys_track_gain_lane_for_vacuum_and_ducking() {
        let rate = 12_000;
        let opts = CrosstalkOptions {
            rate,
            ..Default::default()
        };
        let make_reply = || {
            let mut voice = lm::WassersteinMorphVoice::new(
                rate,
                440.0,
                TimbreSpectrum::preset(SpectralPreset::Choir, 440.0).unwrap(),
                TimbreSpectrum::preset(SpectralPreset::Glass, 440.0).unwrap(),
                lm::MorphMode::WassersteinTransport,
                42,
            )
            .unwrap();
            voice.set_morph_immediate(0.2).unwrap();
            Reply {
                track: 0,
                at: 0,
                gate: 6000,
                gain: 0.25,
                voice,
            }
        };

        let mut math_unity = MathBand::new(&opts, 50, 120.0).unwrap();
        math_unity.active.push(make_reply());
        let mut stems_unity = vec![vec![[0.0_f32; 2]; 4000]];
        math_unity
            .mix(&mut stems_unity, &[&[(0, 1.0)]], 0, 4000)
            .unwrap();
        let unity_mid_peak = stems_unity[0][1500..2500]
            .iter()
            .flat_map(|s| s.iter())
            .map(|x| x.abs())
            .fold(0.0_f32, f32::max);
        assert!(unity_mid_peak > 1e-3);

        // Vacuum mute from frame 1500..2500 produces exact zero, spotlight duck 0.42 scales cleanly.
        let mut math_gated = MathBand::new(&opts, 50, 120.0).unwrap();
        math_gated.active.push(make_reply());
        let mut stems_gated = vec![vec![[0.0_f32; 2]; 4000]];
        let lane: &[(usize, f32)] = &[
            (0, 1.0),
            (1400, 1.0),
            (1500, 0.0),
            (2500, 0.0),
            (2600, 0.42),
            (4000, 0.42),
        ];
        math_gated.mix(&mut stems_gated, &[lane], 0, 4000).unwrap();
        assert!(
            stems_gated[0][1500..2500]
                .iter()
                .all(|&s| s[0] == 0.0 && s[1] == 0.0),
            "Vacuum gain=0.0 must silence reply audio completely"
        );
        for frame in 2600..3500 {
            for c in 0..2 {
                let expected = stems_unity[0][frame][c] * 0.42;
                assert!(
                    (stems_gated[0][frame][c] - expected).abs() < 1e-6,
                    "spotlight ducking mismatch at frame {frame}"
                );
            }
        }
    }

    #[test]
    fn adaptive_scale_is_bounded_and_respects_silence() {
        for ceiling in [0.0, 0.3, 1.0, 3.0, 4.0, 6.0] {
            for openness in [f32::NAN, f32::INFINITY, -1.0, 0.3, 0.6, 0.9, 1.0] {
                let mut last = 0.0;
                for gap in 0..8 {
                    let value = reply_scale(ceiling, openness, Some(gap), false);
                    assert!((last..=ceiling).contains(&value));
                    assert_eq!(reply_scale(ceiling, openness, Some(gap), true), 0.0);
                    last = value;
                }
            }
        }
        assert!(reply_scale(4.0, 0.8, None, false) > reply_scale(4.0, 0.3, None, false));
        assert!(reply_scale(4.0, 0.8, Some(1), false) < reply_scale(4.0, 0.8, None, false));
        assert!(BandFeatures {
            adaptive_reply: true,
            ..Default::default()
        }
        .validate()
        .is_err());
        assert!(BandFeatures {
            signature_return: true,
            signature_refrain: true,
            ..Default::default()
        }
        .validate()
        .is_err());
    }

    #[test]
    fn nonfinite_observation_does_not_poison_conductor_or_math() {
        let opts = CrosstalkOptions {
            rate: 12_000,
            bars: 16,
            ensemble: EnsembleStyle::GlassQuartet,
            ..Default::default()
        };
        let cfg = BandConfig {
            seed: opts.seed,
            bars: opts.bars,
            root_midi: 40,
            style: opts.ensemble,
            competition: opts.competition,
            listen_coupling: opts.listen_coupling,
            weirdness: opts.weirdness,
            density: opts.density,
        };
        let mut band = BandEcology::new(cfg).unwrap();
        let features = BandFeatures::full();
        let mut perf = Performance::new(&opts, &features, None, &mut band, 40).unwrap();
        let chamber = ModalChamber::new(opts.rate, 82.4, 0.4, 99);
        let poisoned = BeatObservation {
            sub_rms: f32::NAN,
            low_mid_rms: f32::INFINITY,
            mid_rms: f32::NEG_INFINITY,
            high_rms: f32::NAN,
            spectral_flux: f32::NAN,
            space_openness: f32::NAN,
            musician_rms: [f32::NAN; ACTIVE_MUSICIANS],
            chamber_peak_hz: None,
            chamber_peak_midi: None,
            chamber_peak_cents: 0,
            chamber_prominence_db: 0.0,
        };
        let _ = perf
            .plan(&mut band, &opts, 0, Some(&poisoned), &chamber)
            .unwrap();
        let d = perf.decisions.last().unwrap();
        assert!(d.previous_openness.is_none());
        assert!(d.density.is_finite());
        assert!(d.competition.is_finite());
        assert!(d.gain.is_finite());
        assert!(perf.openness.is_finite());
        let md = d.math.as_ref().unwrap();
        assert!(md.coherence.is_finite());
        assert!(md.burst.is_finite());
        assert!(md.pan.is_finite());
        assert!(md.morph.is_finite());
    }
}
