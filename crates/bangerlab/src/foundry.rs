//! FOUNDRY: Provenance-preserving synthetic music, physics, and counterfactual dataset generator.
//! Ensures leakage-free family-grouped splits and compact generative recipes with exact replay.
use crate::{
    check_rate,
    dsp::{smooth, Instrument, Kind, Stereo, Voice},
    export,
    frontier::{
        self,
        equation::{discover, Equation},
        primitives::{SpectralCascade, WavePacketField},
    },
    music::{
        self, atlas::Atlas, ComposeOptions, Composer, ExpressivePhrase, Harmony, Pitch, Score,
        SectionKind, TimingChange,
    },
    neural::{Model, WaveBank},
    oracle::{self, AudioEvaluation, EquationAudit, ScoreEvaluation},
    render::{self, Sink},
    require,
    rng::{derive, Rng},
    save_json, Result, SCHEMA,
};
use clap::ValueEnum;
use rustfft::num_complex::Complex64;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashSet, f64::consts::TAU, fs, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    Train,
    Val,
    Test,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum CurriculumStage {
    Primitives,
    Counterfactual,
    Equations,
    Conditioning,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Intervention {
    pub variable: String,
    pub baseline_value: String,
    pub intervened_value: String,
    pub expected_causal_scope: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Provenance {
    pub schema: u32,
    pub engine_version: String,
    pub seed: u64,
    pub stream_key: String,
    pub family_id: String,
    pub split: Split,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intervention: Option<Intervention>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GenerativeRecipe {
    InstrumentNote {
        instrument: Instrument,
        pitch: Pitch,
        duration_s: f32,
        rate: u32,
        seed: u64,
    },
    CascadeStudy {
        root_hz: f64,
        shells: usize,
        stretch: f64,
        coupling: f64,
        viscosity_base: f64,
        viscosity_high: f64,
        duration_s: f32,
        rate: u32,
    },
    WavePacketStudy {
        root_hz: f64,
        count: usize,
        focus_t: f64,
        sigma_t: f64,
        time_spread_s: f64,
        phase_chirp: f64,
        duration_s: f32,
        rate: u32,
    },
    ScoreArrangement {
        score: Box<Score>,
        rate: u32,
    },
    FrontierEquation {
        equation: Equation,
        root_hz: f64,
        duration_s: f32,
        rate: u32,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DatasetRecord {
    pub id: String,
    pub provenance: Provenance,
    pub recipe_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_path: Option<String>,
    pub generative_summary: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acoustic_metrics: Option<AudioEvaluation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score_metrics: Option<ScoreEvaluation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equation_audit: Option<EquationAudit>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SplitCounts {
    pub train: usize,
    pub val: usize,
    pub test: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DatasetManifest {
    pub schema: u32,
    pub stage: CurriculumStage,
    pub seed: u64,
    pub rate: u32,
    pub rendered_audio: bool,
    pub split_counts: SplitCounts,
    pub family_count: usize,
    pub records: Vec<DatasetRecord>,
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Deterministic leakage-free group split keyed strictly by family_id.
/// Ensures counterfactual siblings, conditioning controls, and evolutionary lineages
/// never cross train/val/test boundaries.
pub fn assign_split(seed: u64, family_id: &str) -> Split {
    let bucket = derive(seed, &[0x464f_554e, fnv1a_64(family_id.as_bytes())]) % 100;
    if bucket < 70 {
        Split::Train
    } else if bucket < 85 {
        Split::Val
    } else {
        Split::Test
    }
}

struct MasterWavSink {
    writer: export::FloatWav,
}

impl Sink for MasterWavSink {
    fn mix(&mut self, _raw: &[Stereo], master: &[Stereo]) -> Result<()> {
        export::samples(&mut self.writer, master)
    }
}

pub fn render_recipe(recipe: &GenerativeRecipe, out_wav: &Path) -> Result<()> {
    match recipe {
        GenerativeRecipe::InstrumentNote {
            instrument,
            pitch,
            duration_s,
            rate,
            seed,
        } => {
            check_rate(*rate)?;
            instrument.validate()?;
            let frames = (*duration_s * *rate as f32).round() as usize;
            let hz = pitch.hz();
            require(
                instrument.kind.percussion() || hz < *rate as f32 * 0.45,
                "note exceeds synthesis guard band",
            )?;
            let bank = (instrument.kind == Kind::Neural)
                .then(|| WaveBank::bake(&Model::fit(*seed).0, *rate));
            let release = ((instrument.release_s * *rate as f32).ceil() as usize).min(frames / 2);
            let mut voice = Voice::new(*instrument, *rate, hz, 0, frames - release, 111, *seed);
            let mut wav = export::float_wav(out_wav, *rate)?;
            let mut buf = [[0.0f32; 2]; 1024];
            let fade = (*rate as usize / 50).min(frames / 2).max(1);
            for start in (0..frames).step_by(buf.len()) {
                let n = (frames - start).min(buf.len());
                let slice = &mut buf[..n];
                slice.fill([0.0; 2]);
                voice.render(start, slice, [0.75; 2], bank.as_ref());
                for (i, frame) in slice.iter_mut().enumerate() {
                    let idx = start + i;
                    let edge = idx.min(frames - 1 - idx).min(fade);
                    let g = smooth(edge as f32 / fade as f32);
                    for ch in frame {
                        require(ch.is_finite(), "nonfinite recipe sample")?;
                        *ch = (*ch * g).clamp(-0.999, 0.999);
                    }
                }
                export::samples(&mut wav, slice)?;
            }
            wav.finalize()?;
            Ok(())
        }
        GenerativeRecipe::CascadeStudy {
            root_hz,
            shells,
            stretch,
            coupling,
            viscosity_base,
            viscosity_high,
            duration_s,
            rate,
        } => {
            let mut sc = SpectralCascade::new(
                *rate,
                *root_hz,
                *shells,
                *stretch,
                *coupling,
                *viscosity_base,
                *viscosity_high,
            )?;
            let period = f64::from(*rate);
            let gate_end = f64::from(*duration_s) - 0.5;
            frontier::write_sound(out_wav, *rate, *duration_s, |start, buf| {
                for (i, frame) in buf.iter_mut().enumerate() {
                    let t = (start + i) as f64 / period;
                    let gate = if t < gate_end { 1.0 } else { 0.0 };
                    let swell = 0.65 + 0.35 * (TAU * 0.25 * t).sin();
                    let f = [
                        Complex64::new(2.1 * swell * gate, 0.45 * gate * (TAU * 0.4 * t).sin()),
                        Complex64::new(1.4 * gate * (TAU * 0.5 * t).cos(), 0.65 * swell * gate),
                    ];
                    let s = sc.advance(f);
                    *frame = [s[0] * 0.72, s[1] * 0.72];
                }
                Ok(())
            })
        }
        GenerativeRecipe::WavePacketStudy {
            root_hz,
            count,
            focus_t,
            sigma_t,
            time_spread_s,
            phase_chirp,
            duration_s,
            rate,
        } => {
            let base = WavePacketField::focused(*rate, *root_hz, *count, *focus_t, *sigma_t)?;
            let field = if *time_spread_s == 0.0 && *phase_chirp == 0.0 {
                base
            } else {
                base.dispersed(*time_spread_s, *phase_chirp)?
            };
            let period = f64::from(*rate);
            frontier::write_sound(out_wav, *rate, *duration_s, |start, buf| {
                for (i, frame) in buf.iter_mut().enumerate() {
                    let t = (start + i) as f64 / period;
                    let s = field.sample(t);
                    *frame = [
                        (s[0] * 0.22).clamp(-0.99, 0.99),
                        (s[1] * 0.22).clamp(-0.99, 0.99),
                    ];
                }
                Ok(())
            })
        }
        GenerativeRecipe::ScoreArrangement { score, rate } => {
            let mut sink = MasterWavSink {
                writer: export::float_wav(out_wav, *rate)?,
            };
            let opts = render::Options {
                rate: *rate,
                threads: 2,
                memory_mib: 96,
                slab: 8192,
            };
            render::process(score, opts, &mut sink)?;
            sink.writer.finalize()?;
            Ok(())
        }
        GenerativeRecipe::FrontierEquation {
            equation,
            root_hz,
            duration_s,
            rate,
        } => {
            frontier::render_equation(out_wav, equation, *rate, *root_hz, *duration_s)?;
            Ok(())
        }
    }
}

fn recipe_summary(recipe: &GenerativeRecipe) -> Value {
    match recipe {
        GenerativeRecipe::InstrumentNote {
            instrument,
            pitch,
            duration_s,
            rate,
            seed,
        } => json!({
            "kind": "instrument_note",
            "instrument": instrument.kind,
            "tone": instrument.tone,
            "motion": instrument.motion,
            "midi": pitch.midi,
            "duration_s": duration_s,
            "rate": rate,
            "seed": seed
        }),
        GenerativeRecipe::CascadeStudy {
            root_hz,
            shells,
            stretch,
            coupling,
            ..
        } => json!({
            "kind": "cascade_study",
            "root_hz": root_hz,
            "shells": shells,
            "stretch": stretch,
            "coupling": coupling
        }),
        GenerativeRecipe::WavePacketStudy {
            root_hz,
            count,
            time_spread_s,
            phase_chirp,
            ..
        } => json!({
            "kind": "wave_packet_study",
            "root_hz": root_hz,
            "packets": count,
            "time_spread_s": time_spread_s,
            "phase_chirp": phase_chirp
        }),
        GenerativeRecipe::ScoreArrangement { score, rate } => json!({
            "kind": "score_arrangement",
            "bars": score.bars,
            "tracks": score.tracks.len(),
            "rate": rate,
            "seed": score.seed
        }),
        GenerativeRecipe::FrontierEquation {
            equation,
            root_hz,
            duration_s,
            rate,
        } => json!({
            "kind": "frontier_equation",
            "expressions": equation.expressions.len(),
            "root_hz": root_hz,
            "duration_s": duration_s,
            "rate": rate
        }),
    }
}

fn score_bar_ticks(score: &Score) -> Vec<(u32, TimingChange)> {
    let mut segs: Vec<(u32, TimingChange)> = Vec::new();
    for (tick, change) in score.conductor() {
        segs.push((tick, change));
    }
    let mut out = Vec::with_capacity(score.bars as usize);
    for bar in 0..score.bars {
        let idx = segs.partition_point(|&(_, c)| c.bar <= bar) - 1;
        let (seg_tick, change) = segs[idx];
        out.push((seg_tick + (bar - change.bar) * change.bar_ticks(), change));
    }
    out
}

/// Build an exact 2-bar verbatim loop control from a multi-section score's Theme section
/// (preserving instruments, mix, tonic, and cell tempo/meter while removing long-range variation).
fn stagnant_loop_control(base: &Score) -> Result<Score> {
    let bars_info = score_bar_ticks(base);
    let cell_bar = base
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Theme && s.start_bar + 2 <= base.bars)
        .map_or(0, |s| s.start_bar as usize);
    let (cell_start, cell_change) = bars_info[cell_bar];
    let bar_ticks = cell_change.bar_ticks();
    let cell_len = 2 * bar_ticks;
    let cell_end = cell_start + cell_len;

    let mut looped = base.clone();
    looped.tempo_us = cell_change.tempo_us;
    looped.meter = cell_change.meter;
    looped.timing.clear();
    let total = looped.total_ticks();

    // Tile harmony events strictly inside [cell_start, cell_end).
    let mut cell_harmony: Vec<Harmony> = Vec::new();
    for h in &base.harmony {
        let h_end = h.tick + h.duration;
        if h_end <= cell_start || h.tick >= cell_end {
            continue;
        }
        let s = h.tick.max(cell_start) - cell_start;
        let e = h_end.min(cell_end) - cell_start;
        if e > s {
            cell_harmony.push(Harmony {
                tick: s,
                duration: e - s,
                ..h.clone()
            });
        }
    }
    looped.harmony.clear();
    if !cell_harmony.is_empty() {
        let mut cursor = 0u32;
        while cursor < total {
            for h in &cell_harmony {
                let tick = cursor + h.tick;
                if tick >= total {
                    break;
                }
                let dur = h.duration.min(total - tick);
                if dur > 0 {
                    looped.harmony.push(Harmony {
                        tick,
                        duration: dur,
                        ..h.clone()
                    });
                }
            }
            cursor += cell_len;
        }
    }

    // Tile notes from [cell_start, cell_end) verbatim across the entire score.
    for track in &mut looped.tracks {
        track.automation.clear();
        let cell_notes: Vec<_> = track
            .notes
            .iter()
            .filter(|n| n.tick >= cell_start && n.tick < cell_end)
            .map(|&n| {
                let rel = n.tick - cell_start;
                music::Note {
                    tick: rel,
                    duration: n.duration.min(cell_len - rel).max(1),
                    ..n
                }
            })
            .collect();
        track.notes.clear();
        let mut cursor = 0u32;
        while cursor < total {
            for &n in &cell_notes {
                let tick = cursor + n.tick;
                if tick >= total {
                    break;
                }
                let duration = n.duration.min(total - tick);
                if duration > 0 {
                    track.notes.push(music::Note {
                        tick,
                        duration,
                        ..n
                    });
                }
            }
            cursor += cell_len;
        }
        track.notes.sort_by_key(|n| n.tick);
    }

    looped.validate()?;
    Ok(looped)
}

pub fn generate(
    out: &Path,
    stage: CurriculumStage,
    seed: u64,
    rate: u32,
    count: usize,
    render_audio: bool,
) -> Result<DatasetManifest> {
    check_rate(rate)?;
    require((1..=256).contains(&count), "foundry count must be 1..=256")?;
    fs::create_dir(out)?;
    fs::create_dir(out.join("recipes"))?;
    if render_audio {
        fs::create_dir(out.join("audio"))?;
    }

    struct Spec {
        id: String,
        stream_key: String,
        family_id: String,
        parent_id: Option<String>,
        intervention: Option<Intervention>,
        recipe: GenerativeRecipe,
        audit_eq: Option<Equation>,
    }

    let mut specs: Vec<Spec> = Vec::new();
    match stage {
        CurriculumStage::Primitives => {
            let kinds = [
                Kind::Cascade,
                Kind::Orbit,
                Kind::Formant,
                Kind::CrossPm,
                Kind::Additive,
                Kind::Modal,
                Kind::Waveguide,
                Kind::Bass,
            ];
            let pitches = [36u8, 45, 50, 57, 62, 69];
            for i in 0..count {
                let item_seed = derive(seed, &[0x5052_494d, i as u64]);
                let mut rng = Rng::new(item_seed);
                let family_id = format!("prim-fam-{:03}", i);
                let (id, recipe) = if i % 5 == 3 {
                    let root_hz = 65.0 + f64::from(rng.unit()) * 140.0;
                    let coupling = 6.0 + f64::from(rng.unit()) * 22.0;
                    (
                        format!("prim-{:03}-cascade-study", i),
                        GenerativeRecipe::CascadeStudy {
                            root_hz,
                            shells: 16,
                            stretch: 1.0 + f64::from(rng.unit()) * 0.08,
                            coupling,
                            viscosity_base: 1.3,
                            viscosity_high: 16.0,
                            duration_s: 2.0,
                            rate,
                        },
                    )
                } else if i % 5 == 4 {
                    let root_hz = 90.0 + f64::from(rng.unit()) * 110.0;
                    (
                        format!("prim-{:03}-wavepacket", i),
                        GenerativeRecipe::WavePacketStudy {
                            root_hz,
                            count: 16,
                            focus_t: 1.0,
                            sigma_t: 0.04,
                            time_spread_s: if i % 2 == 0 { 0.0 } else { 0.30 },
                            phase_chirp: if i % 2 == 0 { 0.0 } else { 1.4 },
                            duration_s: 2.0,
                            rate,
                        },
                    )
                } else {
                    let kind = kinds[i % kinds.len()];
                    let mut inst = Instrument::preset(kind);
                    inst.tone = 0.2 + 0.7 * rng.unit();
                    inst.motion = 0.2 + 0.7 * rng.unit();
                    let midi = pitches[rng.index(pitches.len())];
                    (
                        format!("prim-{:03}-{:?}", i, kind).to_lowercase(),
                        GenerativeRecipe::InstrumentNote {
                            instrument: inst,
                            pitch: Pitch { midi, cents: 0 },
                            duration_s: 2.0,
                            rate,
                            seed: item_seed,
                        },
                    )
                };
                specs.push(Spec {
                    id,
                    stream_key: format!("primitives/{i}"),
                    family_id,
                    parent_id: None,
                    intervention: None,
                    recipe,
                    audit_eq: None,
                });
            }
        }
        CurriculumStage::Counterfactual => {
            // Family 1: 8-bar Atlas::Kinetic arrangement + 5 single-factor interventions.
            let genre = music::blend("hyperpop:0.85,progressive:0.15", None)?;
            let base_score = Atlas::Kinetic.compose(ComposeOptions {
                seed,
                bars: 8,
                genre,
                creativity: 0.80,
                root: Some(57),
            })?;
            let fam1 = "cf-kinetic-arrangement".to_string();
            let base_id = "cf-kinetic-base".to_string();
            specs.push(Spec {
                id: base_id.clone(),
                stream_key: "counterfactual/kinetic/base".into(),
                family_id: fam1.clone(),
                parent_id: None,
                intervention: None,
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(base_score.clone()),
                    rate,
                },
                audit_eq: None,
            });

            let mut swap_cascade = base_score.clone();
            if let Some(t) = swap_cascade.tracks.iter_mut().find(|t| t.name == "pilot") {
                t.instrument = Instrument::preset(Kind::Cascade);
            }
            specs.push(Spec {
                id: "cf-kinetic-timbre-cascade".into(),
                stream_key: "counterfactual/kinetic/timbre-cascade".into(),
                family_id: fam1.clone(),
                parent_id: Some(base_id.clone()),
                intervention: Some(Intervention {
                    variable: "pilot.instrument".into(),
                    baseline_value: "orbit".into(),
                    intervened_value: "cascade".into(),
                    expected_causal_scope: "spectral_evolution_and_timbre_only".into(),
                }),
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(swap_cascade),
                    rate,
                },
                audit_eq: None,
            });

            let mut swap_formant = base_score.clone();
            if let Some(t) = swap_formant.tracks.iter_mut().find(|t| t.name == "pilot") {
                t.instrument = Instrument::preset(Kind::Formant);
            }
            specs.push(Spec {
                id: "cf-kinetic-timbre-formant".into(),
                stream_key: "counterfactual/kinetic/timbre-formant".into(),
                family_id: fam1.clone(),
                parent_id: Some(base_id.clone()),
                intervention: Some(Intervention {
                    variable: "pilot.instrument".into(),
                    baseline_value: "orbit".into(),
                    intervened_value: "formant".into(),
                    expected_causal_scope: "spectral_envelope_and_timbre_only".into(),
                }),
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(swap_formant),
                    rate,
                },
                audit_eq: None,
            });

            let mut gate_fixed = base_score.clone();
            gate_fixed.set_gates(Some(240), None)?;
            specs.push(Spec {
                id: "cf-kinetic-gate-fixed-240".into(),
                stream_key: "counterfactual/kinetic/gate-fixed-240".into(),
                family_id: fam1.clone(),
                parent_id: Some(base_id.clone()),
                intervention: Some(Intervention {
                    variable: "pitched.note_duration".into(),
                    baseline_value: "expressive_variable".into(),
                    intervened_value: "fixed_240_ticks".into(),
                    expected_causal_scope: "articulation_and_sustain_envelope".into(),
                }),
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(gate_fixed),
                    rate,
                },
                audit_eq: None,
            });

            let mut space_dry = base_score.clone();
            for t in &mut space_dry.tracks {
                t.reverb = 0.0;
                t.space = 0.0;
            }
            specs.push(Spec {
                id: "cf-kinetic-space-dry".into(),
                stream_key: "counterfactual/kinetic/space-dry".into(),
                family_id: fam1.clone(),
                parent_id: Some(base_id.clone()),
                intervention: Some(Intervention {
                    variable: "tracks.reverb_and_space".into(),
                    baseline_value: "shared_fdn_plus_delay".into(),
                    intervened_value: "0.0".into(),
                    expected_causal_scope: "spatial_depth_and_tail_removal".into(),
                }),
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(space_dry),
                    rate,
                },
                audit_eq: None,
            });

            let mut motif_ablated = base_score;
            if let Some(t) = motif_ablated.tracks.iter_mut().find(|t| t.name == "pilot") {
                t.notes.clear();
            }
            specs.push(Spec {
                id: "cf-kinetic-motif-ablation".into(),
                stream_key: "counterfactual/kinetic/motif-ablation".into(),
                family_id: fam1,
                parent_id: Some(base_id),
                intervention: Some(Intervention {
                    variable: "pilot.notes".into(),
                    baseline_value: "full_lead_motif".into(),
                    intervened_value: "empty".into(),
                    expected_causal_scope: "lead_motif_presence".into(),
                }),
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(motif_ablated),
                    rate,
                },
                audit_eq: None,
            });

            // Family 2: Nonlinear SpectralCascade coupling intervention.
            let fam2 = "cf-cascade-physics".to_string();
            let base2 = "cf-cascade-linear-0".to_string();
            for (idx, (id, coupling, interv)) in [
                (base2.as_str(), 0.0, None),
                (
                    "cf-cascade-coupled-12",
                    12.0,
                    Some(Intervention {
                        variable: "cascade.coupling".into(),
                        baseline_value: "0.0".into(),
                        intervened_value: "12.0".into(),
                        expected_causal_scope: "moderate_upward_spectral_cascade".into(),
                    }),
                ),
                (
                    "cf-cascade-coupled-24",
                    24.0,
                    Some(Intervention {
                        variable: "cascade.coupling".into(),
                        baseline_value: "0.0".into(),
                        intervened_value: "24.0".into(),
                        expected_causal_scope: "turbulent_high_shell_redistribution".into(),
                    }),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                specs.push(Spec {
                    id: id.into(),
                    stream_key: format!("counterfactual/cascade/{idx}"),
                    family_id: fam2.clone(),
                    parent_id: interv.as_ref().map(|_| base2.clone()),
                    intervention: interv,
                    recipe: GenerativeRecipe::CascadeStudy {
                        root_hz: 110.0,
                        shells: 16,
                        stretch: 1.04,
                        coupling,
                        viscosity_base: 1.4,
                        viscosity_high: 18.0,
                        duration_s: 3.0,
                        rate,
                    },
                    audit_eq: None,
                });
            }

            // Family 3: WavePacketField focusing vs dispersion at conserved L2 energy.
            let fam3 = "cf-wavepacket-focus".to_string();
            let base3 = "cf-wavepacket-focused".to_string();
            specs.push(Spec {
                id: base3.clone(),
                stream_key: "counterfactual/wavepacket/focused".into(),
                family_id: fam3.clone(),
                parent_id: None,
                intervention: None,
                recipe: GenerativeRecipe::WavePacketStudy {
                    root_hz: 110.0,
                    count: 24,
                    focus_t: 1.25,
                    sigma_t: 0.045,
                    time_spread_s: 0.0,
                    phase_chirp: 0.0,
                    duration_s: 2.5,
                    rate,
                },
                audit_eq: None,
            });
            specs.push(Spec {
                id: "cf-wavepacket-dispersed".into(),
                stream_key: "counterfactual/wavepacket/dispersed".into(),
                family_id: fam3,
                parent_id: Some(base3),
                intervention: Some(Intervention {
                    variable: "wavepacket.dispersion".into(),
                    baseline_value: "time_spread=0,chirp=0".into(),
                    intervened_value: "time_spread=0.35,chirp=1.7".into(),
                    expected_causal_scope: "spacetime_concentration_with_l2_invariance".into(),
                }),
                recipe: GenerativeRecipe::WavePacketStudy {
                    root_hz: 110.0,
                    count: 24,
                    focus_t: 1.25,
                    sigma_t: 0.045,
                    time_spread_s: 0.35,
                    phase_chirp: 1.7,
                    duration_s: 2.5,
                    rate,
                },
                audit_eq: None,
            });
        }
        CurriculumStage::Equations => {
            let budget = count.clamp(16, 256);
            let archive = discover(seed, budget)?;
            for elite in archive.elites {
                let [a, b] = elite.niche;
                let mut root_id = elite.id;
                let mut steps = 0usize;
                while let Some(pid) = archive
                    .lineage
                    .iter()
                    .find(|d| d.id == root_id)
                    .and_then(|d| d.parent)
                {
                    root_id = pid;
                    steps += 1;
                    if steps > budget {
                        break;
                    }
                }
                let eq = elite.equation;
                specs.push(Spec {
                    id: format!("eq-niche-{a}-{b}-id-{}", elite.id),
                    stream_key: format!("equations/{}/{}", a, b),
                    family_id: format!("eq-lineage-root-{root_id}"),
                    parent_id: elite.parent.map(|p| format!("eq-id-{p}")),
                    intervention: None,
                    recipe: GenerativeRecipe::FrontierEquation {
                        equation: eq.clone(),
                        root_hz: 146.83,
                        duration_s: 3.0,
                        rate,
                    },
                    audit_eq: Some(eq),
                });
            }
        }
        CurriculumStage::Conditioning => {
            // Hybrid Procedural-Neural Conditioning Curriculum (16 bars each + matched stagnant control).
            let genre = music::blend("hyperpop:0.85,progressive:0.15", None)?;
            let opts = |sub_seed| ComposeOptions {
                seed: sub_seed,
                bars: 16,
                genre: genre.clone(),
                creativity: 0.80,
                root: Some(57),
            };
            let kinetic = Atlas::Kinetic.compose(opts(seed))?;
            let stagnant = stagnant_loop_control(&kinetic)?;
            let mut kinetic_cascade = kinetic.clone();
            if let Some(t) = kinetic_cascade
                .tracks
                .iter_mut()
                .find(|t| t.name == "pilot")
            {
                t.instrument = Instrument::preset(Kind::Cascade);
            }
            let phrase_motif = ExpressivePhrase.compose(opts(derive(seed, &[0x5048_5241])))?;
            let nocturne = Atlas::Nocturne.compose(opts(derive(seed, &[0x4e4f_4354])))?;
            let slingshot = Atlas::Slingshot.compose(opts(derive(seed, &[0x534c_494e])))?;

            specs.push(Spec {
                id: "cond-kinetic-evolving".into(),
                stream_key: "conditioning/kinetic/evolving".into(),
                family_id: "cond-fam-kinetic".into(),
                parent_id: None,
                intervention: None,
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(kinetic),
                    rate,
                },
                audit_eq: None,
            });
            specs.push(Spec {
                id: "cond-stagnant-loop-control".into(),
                stream_key: "conditioning/kinetic/stagnant-control".into(),
                family_id: "cond-fam-kinetic".into(),
                parent_id: Some("cond-kinetic-evolving".into()),
                intervention: Some(Intervention {
                    variable: "arrangement.temporal_evolution".into(),
                    baseline_value: "16_bar_evolving_form".into(),
                    intervened_value: "2_bar_theme_verbatim_loop_8x".into(),
                    expected_causal_scope: "melodic_stagnation_and_short_range_control".into(),
                }),
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(stagnant),
                    rate,
                },
                audit_eq: None,
            });
            specs.push(Spec {
                id: "cond-kinetic-cascade-lead".into(),
                stream_key: "conditioning/kinetic/cascade-lead".into(),
                family_id: "cond-fam-kinetic".into(),
                parent_id: Some("cond-kinetic-evolving".into()),
                intervention: Some(Intervention {
                    variable: "pilot.instrument".into(),
                    baseline_value: "orbit".into(),
                    intervened_value: "cascade".into(),
                    expected_causal_scope: "nonstandard_nonlinear_timbre_conditioning".into(),
                }),
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(kinetic_cascade),
                    rate,
                },
                audit_eq: None,
            });
            specs.push(Spec {
                id: "cond-phrase-motif".into(),
                stream_key: "conditioning/phrase/motif".into(),
                family_id: "cond-fam-phrase".into(),
                parent_id: None,
                intervention: None,
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(phrase_motif),
                    rate,
                },
                audit_eq: None,
            });
            specs.push(Spec {
                id: "cond-nocturne-harmonic".into(),
                stream_key: "conditioning/atlas/nocturne".into(),
                family_id: "cond-fam-nocturne".into(),
                parent_id: None,
                intervention: None,
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(nocturne),
                    rate,
                },
                audit_eq: None,
            });
            specs.push(Spec {
                id: "cond-slingshot-metric".into(),
                stream_key: "conditioning/atlas/slingshot".into(),
                family_id: "cond-fam-slingshot".into(),
                parent_id: None,
                intervention: None,
                recipe: GenerativeRecipe::ScoreArrangement {
                    score: Box::new(slingshot),
                    rate,
                },
                audit_eq: None,
            });
        }
    }

    let mut records = Vec::with_capacity(specs.len());
    let mut split_counts = SplitCounts::default();
    let mut families = HashSet::new();

    for spec in specs {
        let split = assign_split(seed, &spec.family_id);
        match split {
            Split::Train => split_counts.train += 1,
            Split::Val => split_counts.val += 1,
            Split::Test => split_counts.test += 1,
        }
        families.insert(spec.family_id.clone());

        let recipe_rel = format!("recipes/{}.json", spec.id);
        save_json(&out.join(&recipe_rel), &spec.recipe)?;

        let score_metrics = match &spec.recipe {
            GenerativeRecipe::ScoreArrangement { score, .. } => {
                Some(oracle::evaluate_score(score)?)
            }
            _ => None,
        };
        let equation_audit = spec
            .audit_eq
            .as_ref()
            .map(oracle::audit_equation)
            .transpose()?;

        let (audio_path, acoustic_metrics) = if render_audio {
            let wav_rel = format!("audio/{}.wav", spec.id);
            let wav_abs = out.join(&wav_rel);
            render_recipe(&spec.recipe, &wav_abs)?;
            let eval = oracle::evaluate_wav(&wav_abs)?;
            (Some(wav_rel), Some(eval))
        } else {
            (None, None)
        };

        records.push(DatasetRecord {
            id: spec.id,
            provenance: Provenance {
                schema: SCHEMA,
                engine_version: env!("CARGO_PKG_VERSION").into(),
                seed,
                stream_key: spec.stream_key,
                family_id: spec.family_id,
                split,
                parent_id: spec.parent_id,
                intervention: spec.intervention,
            },
            recipe_path: recipe_rel,
            audio_path,
            generative_summary: recipe_summary(&spec.recipe),
            acoustic_metrics,
            score_metrics,
            equation_audit,
        });
    }

    let manifest = DatasetManifest {
        schema: SCHEMA,
        stage,
        seed,
        rate,
        rendered_audio: render_audio,
        split_counts,
        family_count: families.len(),
        records,
    };
    save_json(&out.join("dataset.json"), &manifest)?;
    Ok(manifest)
}
