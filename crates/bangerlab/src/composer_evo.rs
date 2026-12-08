//! Emergent Evolutionary Composition Intelligence:
//! hierarchical typed musical genotypes, multi-timescale structural mutation &
//! cross-lineage subsystem crossover, configurable grounding, and multi-objective
//! evolutionary archives with persistent ancestry ledgers.
use crate::{
    atlas,
    dsp::{Instrument, Kind},
    export,
    music::{
        unit, ComposeOptions, ControlPoint, ControlTarget, Harmony, Note, Phrase, Pitch, Score,
        Section, SectionKind, TimingChange, Track, PPQ,
    },
    oracle::{self, AudioEvaluation, ScoreEvaluation},
    render, require,
    rng::{derive, Rng},
    save_json, Result, SCHEMA,
};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

pub const GENOTYPE_SCHEMA: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum GroundingMode {
    Grounded,
    Adaptive,
    Exploratory,
    Frontier,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundingProfile {
    pub mode: GroundingMode,
    /// 1.0 = strictly tonal/diatonic; 0.0 = free/microtonal.
    pub harmony: f32,
    /// 1.0 = steady conventional groove; 0.0 = odd/aperiodic/Euclidean meters.
    pub rhythm: f32,
    /// 1.0 = balanced sectional arc; 0.0 = experimental form.
    pub arrangement: f32,
    /// 1.0 = studio-matched voices; 0.0 = experimental Frontier synthesis.
    pub synthesis: f32,
    /// Optional drift across sections (-1.0..=1.0).
    pub adaptive_arc: f32,
}

impl GroundingProfile {
    pub fn for_mode(mode: GroundingMode) -> Self {
        match mode {
            GroundingMode::Grounded => Self {
                mode,
                harmony: 0.90,
                rhythm: 0.88,
                arrangement: 0.90,
                synthesis: 0.85,
                adaptive_arc: 0.0,
            },
            GroundingMode::Adaptive => Self {
                mode,
                harmony: 0.72,
                rhythm: 0.68,
                arrangement: 0.74,
                synthesis: 0.65,
                adaptive_arc: 0.15,
            },
            GroundingMode::Exploratory => Self {
                mode,
                harmony: 0.42,
                rhythm: 0.35,
                arrangement: 0.48,
                synthesis: 0.35,
                adaptive_arc: 0.30,
            },
            GroundingMode::Frontier => Self {
                mode,
                harmony: 0.18,
                rhythm: 0.15,
                arrangement: 0.25,
                synthesis: 0.15,
                adaptive_arc: 0.45,
            },
        }
    }

    pub fn validate(&self) -> Result<()> {
        require(
            unit(self.harmony)
                && unit(self.rhythm)
                && unit(self.arrangement)
                && unit(self.synthesis)
                && self.adaptive_arc.is_finite()
                && (-1.0..=1.0).contains(&self.adaptive_arc),
            "invalid grounding profile",
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionNode {
    pub kind: SectionKind,
    pub weight: u32,
    pub meter: [u8; 2],
    pub tempo_start: f32,
    pub tempo_end: f32,
    pub transpose: i16,
    pub energy: f32,
    pub brightness: f32,
    pub pre_drop_breath: bool,
    pub false_drop_tease: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemporalProgram {
    pub bpm_min: f32,
    pub bpm_max: f32,
    pub sections: Vec<SectionNode>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChordSpec {
    pub function: String,
    pub bass_offset: i16,
    pub voicing: Vec<i16>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionProgression {
    pub kind: SectionKind,
    pub chord_indices: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotifOp {
    Identity,
    Invert,
    Retrograde,
    Shift(i16),
    Fragment,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarmonicProgram {
    pub default_root: u8,
    pub chords: Vec<ChordSpec>,
    pub progressions: Vec<SectionProgression>,
    pub motif_intervals: Vec<i16>,
    pub motif_transforms: Vec<MotifOp>,
    /// Optional 12-pitch-class microtonal detuning offsets in cents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub microtonal_cents: Vec<i16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoleKind {
    Lead,
    Harmony,
    Pad,
    Brass,
    Arp,
    Bass,
    Sub,
    Impact,
    Kick,
    Snare,
    Hat,
    Transition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArpOrder {
    Up,
    Down,
    Bounce,
    Euclidean,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrumStyle {
    FourOnFloor,
    HalfTime,
    Syncopated,
    EuclideanKick,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternOp {
    SustainedChord {
        bars_per_hold: u32,
        octave_shift: i16,
    },
    VocalPhrase {
        glide_cents: i16,
        density: u8,
        octave_shift: i16,
    },
    ArpStream {
        step_ticks: u32,
        order: ArpOrder,
        octaves: u8,
    },
    EuclideanPulse {
        pulses: u8,
        steps: u8,
        step_ticks: u32,
        octave_shift: i16,
    },
    StabSyncopation {
        hits_per_bar: u8,
        octave_shift: i16,
    },
    ImpactMarker {
        every_bars: u32,
        include_riser: bool,
    },
    DrumPattern {
        style: DrumStyle,
        swing_pct: u8,
    },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackMix {
    pub gain: f32,
    pub pan: f32,
    pub space: f32,
    pub duck: f32,
    pub reverb: f32,
    pub drive: f32,
    pub chorus: f32,
    pub delay: f32,
    pub hpf_hz: f32,
    pub air: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleNode {
    pub name: String,
    pub role: RoleKind,
    pub instrument: Instrument,
    pub mix: TrackMix,
    pub active_sections: Vec<SectionKind>,
    pub pattern: PatternOp,
    pub energy_coupling: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductionPolicy {
    pub master_glue: bool,
    pub reverb_scale: f32,
    pub drive_scale: f32,
    pub chorus_scale: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComposerGenotype {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub lineage: String,
    #[serde(default)]
    pub parents: Vec<String>,
    pub generation: u32,
    #[serde(default)]
    pub mutations: Vec<String>,
    pub grounding: GroundingProfile,
    pub temporal: TemporalProgram,
    pub harmonic: HarmonicProgram,
    pub roles: Vec<RoleNode>,
    pub production: ProductionPolicy,
}

impl ComposerGenotype {
    pub fn validate(&self) -> Result<()> {
        require(
            self.schema == GENOTYPE_SCHEMA,
            "unsupported genotype schema",
        )?;
        require(
            !self.id.is_empty() && !self.name.is_empty(),
            "empty genotype id/name",
        )?;
        self.grounding.validate()?;
        require(
            self.temporal.bpm_min.is_finite()
                && self.temporal.bpm_max.is_finite()
                && (45.0..=210.0).contains(&self.temporal.bpm_min)
                && (self.temporal.bpm_min..=220.0).contains(&self.temporal.bpm_max)
                && !self.temporal.sections.is_empty()
                && self.temporal.sections.len() <= 16,
            "invalid temporal program",
        )?;
        for s in &self.temporal.sections {
            require(
                s.weight > 0
                    && (1..=12).contains(&s.meter[0])
                    && matches!(s.meter[1], 2 | 4 | 8 | 16)
                    && (0.45..=1.80).contains(&s.tempo_start)
                    && (0.45..=1.80).contains(&s.tempo_end)
                    && (-12..=12).contains(&s.transpose)
                    && unit(s.energy)
                    && unit(s.brightness),
                "invalid section node",
            )?;
        }
        require(
            (36..=69).contains(&self.harmonic.default_root)
                && !self.harmonic.chords.is_empty()
                && !self.harmonic.progressions.is_empty()
                && self.harmonic.motif_intervals.len() >= 3
                && !self.harmonic.motif_transforms.is_empty()
                && (self.harmonic.microtonal_cents.is_empty()
                    || self.harmonic.microtonal_cents.len() == 12),
            "invalid harmonic program",
        )?;
        for c in &self.harmonic.chords {
            require(
                !c.voicing.is_empty() && c.voicing.len() <= 6,
                "invalid chord voicing",
            )?;
        }
        for p in &self.harmonic.progressions {
            require(
                !p.chord_indices.is_empty()
                    && p.chord_indices
                        .iter()
                        .all(|&idx| idx < self.harmonic.chords.len()),
                "invalid chord index in progression",
            )?;
        }
        require(
            (1..=32).contains(&self.roles.len()),
            "genotype must define 1..=32 roles",
        )?;
        let mut names = HashSet::new();
        for r in &self.roles {
            require(
                !r.name.is_empty()
                    && r.name.len() <= 40
                    && r.name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    && names.insert(r.name.to_ascii_lowercase()),
                "invalid or duplicate role name",
            )?;
            r.instrument.validate()?;
            require(
                unit(r.mix.gain)
                    && r.mix.pan.abs() <= 1.0
                    && unit(r.mix.space)
                    && unit(r.mix.duck)
                    && unit(r.mix.reverb)
                    && unit(r.mix.drive)
                    && unit(r.mix.chorus)
                    && unit(r.mix.delay)
                    && (r.mix.hpf_hz == 0.0
                        || (r.mix.hpf_hz.is_finite() && (20.0..=2000.0).contains(&r.mix.hpf_hz)))
                    && unit(r.mix.air)
                    && r.energy_coupling.is_finite()
                    && (0.0..=1.5).contains(&r.energy_coupling),
                "invalid role mix parameters",
            )?;
        }
        require(
            (0.0..=1.5).contains(&self.production.reverb_scale)
                && (0.0..=1.5).contains(&self.production.drive_scale)
                && (0.0..=1.5).contains(&self.production.chorus_scale),
            "invalid production policy",
        )?;
        Ok(())
    }

    pub fn compose(&self, o: ComposeOptions) -> Result<Score> {
        self.validate()?;
        require(
            (1..=256).contains(&o.bars) && unit(o.creativity),
            "expected 1..=256 bars and creativity in 0..=1",
        )?;
        o.genre.validate()?;
        let mut rng = Rng::new(derive(o.seed, &[0x4745_4e4f, self.generation as u64 + 1]));
        let root = o.root.unwrap_or(self.harmonic.default_root);
        require(
            (36..=69).contains(&root),
            "composer tonic must be MIDI 36..=69",
        )?;
        let base_bpm = o
            .genre
            .bpm
            .clamp(self.temporal.bpm_min, self.temporal.bpm_max);

        let sec_nodes = allocate_sections(&self.temporal.sections, o.bars);
        let mut sections = Vec::with_capacity(sec_nodes.len());
        let mut bars_info = Vec::with_capacity(o.bars as usize);
        let mut timing = Vec::new();
        let mut phrases = Vec::new();
        let mut tick = 0u32;

        struct BarExec {
            sec_idx: usize,
            local_bar: u32,
            sec_bars: u32,
            tick: u32,
            length: u32,
        }

        for (sec_idx, (node, start_bar, count)) in sec_nodes.iter().enumerate() {
            sections.push(Section {
                start_bar: *start_bar,
                bars: *count,
                kind: node.kind,
            });
            let op = self.harmonic.motif_transforms[sec_idx % self.harmonic.motif_transforms.len()];
            phrases.push(Phrase {
                start_bar: *start_bar,
                bars: *count,
                motif: self.id.clone(),
                transform: format!("{op:?}"),
            });
            for offset in 0..*count {
                let bar = start_bar + offset;
                let u = offset as f32 / count.saturating_sub(1).max(1) as f32;
                let speed = node.tempo_start + (node.tempo_end - node.tempo_start) * u;
                let tempo_us =
                    (60_000_000.0 / (base_bpm * speed).clamp(40.0, 240.0)).round() as u32;
                let clock = TimingChange {
                    bar,
                    tempo_us,
                    meter: node.meter,
                };
                let length = clock.bar_ticks();
                if timing.last().is_none_or(|prev: &TimingChange| {
                    prev.tempo_us != clock.tempo_us || prev.meter != clock.meter
                }) {
                    timing.push(clock);
                }
                bars_info.push(BarExec {
                    sec_idx,
                    local_bar: offset,
                    sec_bars: *count,
                    tick,
                    length,
                });
                tick += length;
            }
        }
        let total_ticks = tick;

        let mut tracks: Vec<Track> = self
            .roles
            .iter()
            .enumerate()
            .map(|(i, r)| Track {
                name: r.name.clone(),
                program: (i as u8 * 7) % 120,
                instrument: r.instrument,
                gain: r.mix.gain,
                pan: r.mix.pan,
                space: r.mix.space,
                duck: r.mix.duck,
                reverb: (r.mix.reverb * self.production.reverb_scale).clamp(0.0, 1.0),
                drive: (r.mix.drive * self.production.drive_scale).clamp(0.0, 1.0),
                chorus: (r.mix.chorus * self.production.chorus_scale).clamp(0.0, 1.0),
                delay: r.mix.delay,
                hpf_hz: r.mix.hpf_hz,
                air: r.mix.air,
                automation: Vec::new(),
                notes: Vec::new(),
            })
            .collect();

        let mut harmony = Vec::with_capacity(bars_info.len());
        let cents_for = |midi: u8| -> i16 {
            if self.harmonic.microtonal_cents.is_empty() {
                0
            } else {
                self.harmonic.microtonal_cents[(midi as usize) % 12]
            }
        };

        for b in &bars_info {
            let node = &sec_nodes[b.sec_idx].0;
            let u = b.local_bar as f32 / b.sec_bars.saturating_sub(1).max(1) as f32;
            let pre_drop_breath = node.pre_drop_breath && b.local_bar + 1 == b.sec_bars;
            let false_drop_tease = node.false_drop_tease && b.sec_bars >= 4 && b.local_bar == 0;
            let lifted = node.kind == SectionKind::Return && b.local_bar >= 2;
            let transpose = node.transpose + if lifted && node.transpose == 0 { 2 } else { 0 };

            let prog = self
                .harmonic
                .progressions
                .iter()
                .find(|p| p.kind == node.kind)
                .unwrap_or(&self.harmonic.progressions[0]);
            let chord = &self.harmonic.chords
                [prog.chord_indices[b.local_bar as usize % prog.chord_indices.len()]];
            let bass_root = (i16::from(root) + transpose + chord.bass_offset).clamp(28, 72) as u8;
            let mut vo = [bass_root; 4];
            for (vi, dst) in vo.iter_mut().enumerate() {
                let off = chord.voicing[vi % chord.voicing.len()];
                *dst = (i16::from(root) + transpose + 12 + off).clamp(36, 96) as u8;
            }
            harmony.push(Harmony {
                tick: b.tick,
                duration: b.length,
                root: bass_root,
                function: chord.function.clone(),
                voicing: vo,
            });

            let motif_op =
                self.harmonic.motif_transforms[b.sec_idx % self.harmonic.motif_transforms.len()];
            let motif = transform_motif(&self.harmonic.motif_intervals, motif_op);

            for (ri, role) in self.roles.iter().enumerate() {
                let tr = &mut tracks[ri];
                let coupled_tone = (role.instrument.tone
                    * (0.65 + 0.55 * node.brightness * role.energy_coupling))
                    .clamp(0.05, 0.98);
                let coupled_gain =
                    (0.55 + 0.45 * node.energy * role.energy_coupling).clamp(0.35, 1.0);
                tr.automation.push(ControlPoint {
                    tick: b.tick,
                    target: ControlTarget::Tone,
                    value: coupled_tone,
                });
                tr.automation.push(ControlPoint {
                    tick: b.tick,
                    target: ControlTarget::Gain,
                    value: coupled_gain,
                });

                if !role.active_sections.contains(&node.kind) {
                    continue;
                }
                if pre_drop_breath && role.role != RoleKind::Transition {
                    continue;
                }
                if false_drop_tease
                    && !matches!(role.role, RoleKind::Kick | RoleKind::Snare | RoleKind::Pad)
                {
                    continue;
                }

                let vel_scale = (0.72 + 0.32 * node.energy).clamp(0.45, 1.12);
                match &role.pattern {
                    PatternOp::SustainedChord {
                        bars_per_hold,
                        octave_shift,
                    } => {
                        let hold = (*bars_per_hold).max(1);
                        if b.local_bar % hold == 0 {
                            let span = b.length * hold.min(b.sec_bars - b.local_bar);
                            let vel = (74.0 * vel_scale).clamp(24.0, 120.0) as u8;
                            for &off in &chord.voicing {
                                let m = (i16::from(root) + transpose + 12 + octave_shift * 12 + off)
                                    .clamp(36, 96) as u8;
                                push_note(tr, b.tick, span, m, cents_for(m), vel, 0, 0);
                            }
                        }
                    }
                    PatternOp::VocalPhrase {
                        glide_cents,
                        density,
                        octave_shift,
                    } => {
                        let hits = (*density).clamp(1, 6) as u32;
                        let slot = (b.length / hits).max(PPQ / 4);
                        for h in 0..hits {
                            if h + 1 == hits && b.local_bar % 4 == 3 && hits > 2 {
                                continue;
                            }
                            let step = motif[(h as usize + b.local_bar as usize) % motif.len()];
                            let m = (i16::from(root) + transpose + 12 + octave_shift * 12 + step)
                                .clamp(42, 90) as u8;
                            let vel =
                                ((100.0 - 5.0 * h as f32) * vel_scale).clamp(32.0, 122.0) as u8;
                            let gc = if h == 0 {
                                *glide_cents
                            } else {
                                -(*glide_cents / 2)
                            };
                            push_note(
                                tr,
                                b.tick + h * slot,
                                (slot * 3 / 4).max(PPQ / 4),
                                m,
                                cents_for(m),
                                vel,
                                gc,
                                if gc != 0 { 95 } else { 0 },
                            );
                        }
                    }
                    PatternOp::ArpStream {
                        step_ticks,
                        order,
                        octaves,
                    } => {
                        let st = (*step_ticks).clamp(PPQ / 8, PPQ);
                        let count = (b.length / st).max(1);
                        let oct_span = (*octaves).clamp(1, 3) as usize;
                        let mask = if *order == ArpOrder::Euclidean {
                            euclid((count * 5 / 8).max(1) as usize, count as usize)
                        } else {
                            vec![true; count as usize]
                        };
                        for idx in 0..count as usize {
                            if !mask[idx] {
                                continue;
                            }
                            let ci = match order {
                                ArpOrder::Up => idx % chord.voicing.len(),
                                ArpOrder::Down => {
                                    chord.voicing.len() - 1 - (idx % chord.voicing.len())
                                }
                                ArpOrder::Bounce => {
                                    let n = chord.voicing.len().max(2);
                                    let p = idx % (n * 2 - 2).max(1);
                                    if p < n {
                                        p
                                    } else {
                                        n * 2 - 2 - p
                                    }
                                }
                                ArpOrder::Euclidean => idx % chord.voicing.len(),
                            };
                            let oct = ((idx / chord.voicing.len()) % oct_span) as i16 * 12;
                            let m = (i16::from(root) + transpose + 12 + oct + chord.voicing[ci])
                                .clamp(40, 96) as u8;
                            let vel = if idx % 4 == 0 { 92 } else { 70 };
                            push_note(
                                tr,
                                b.tick + idx as u32 * st,
                                (st - 16).max(30),
                                m,
                                cents_for(m),
                                vel,
                                0,
                                0,
                            );
                        }
                    }
                    PatternOp::EuclideanPulse {
                        pulses,
                        steps,
                        step_ticks,
                        octave_shift,
                    } => {
                        let st = (*step_ticks).clamp(PPQ / 8, PPQ * 2);
                        let n_steps = (*steps).max(1) as usize;
                        let pat = euclid((*pulses).clamp(1, *steps) as usize, n_steps);
                        let bar_steps = (b.length / st).max(1) as usize;
                        for s in 0..bar_steps {
                            if !pat[s % n_steps] {
                                continue;
                            }
                            let oct = if s % 4 == 2 && role.role == RoleKind::Bass {
                                12
                            } else {
                                0
                            };
                            let base_m =
                                if role.role == RoleKind::Bass || role.role == RoleKind::Sub {
                                    i16::from(bass_root)
                                } else {
                                    i16::from(root) + 12 + chord.voicing[s % chord.voicing.len()]
                                };
                            let m =
                                (base_m + transpose + octave_shift * 12 + oct).clamp(28, 96) as u8;
                            let vel = ((if s == 0 { 108.0 } else { 86.0 }) * vel_scale)
                                .clamp(36.0, 124.0) as u8;
                            push_note(
                                tr,
                                b.tick + s as u32 * st,
                                (st - 18).max(36),
                                m,
                                cents_for(m),
                                vel,
                                0,
                                0,
                            );
                        }
                    }
                    PatternOp::StabSyncopation {
                        hits_per_bar,
                        octave_shift,
                    } => {
                        let hits = (*hits_per_bar).clamp(1, 6) as u32;
                        let eighth = PPQ / 2;
                        for h in 0..hits {
                            let off = (h * (b.length / hits) + if h % 2 == 1 { eighth } else { 0 })
                                .min(b.length - eighth);
                            let vel = ((if h == 0 { 96.0 } else { 78.0 }) * vel_scale)
                                .clamp(30.0, 120.0) as u8;
                            for &voff in chord.voicing.iter().take(3) {
                                let m =
                                    (i16::from(root) + transpose + 12 + octave_shift * 12 + voff)
                                        .clamp(36, 92) as u8;
                                push_note(tr, b.tick + off, eighth * 2, m, cents_for(m), vel, 0, 0);
                            }
                        }
                    }
                    PatternOp::ImpactMarker {
                        every_bars,
                        include_riser,
                    } => {
                        let eb = (*every_bars).max(1);
                        if *include_riser
                            && node.kind == SectionKind::Build
                            && b.local_bar + 1 == b.sec_bars
                        {
                            let r_start = b.tick.saturating_sub(b.length);
                            push_note(
                                tr,
                                r_start,
                                b.length + b.length / 2,
                                root + 24,
                                0,
                                100,
                                0,
                                0,
                            );
                        } else if !*include_riser && (b.local_bar == 0 || b.local_bar % eb == 0) {
                            let pitch = if role.instrument.kind.percussion() {
                                36
                            } else {
                                vo[0]
                            };
                            push_note(
                                tr,
                                b.tick,
                                b.length.min(PPQ * 3),
                                pitch,
                                if role.instrument.kind.percussion() {
                                    0
                                } else {
                                    cents_for(pitch)
                                },
                                (108.0 * vel_scale).clamp(45.0, 124.0) as u8,
                                0,
                                0,
                            );
                        }
                    }
                    PatternOp::DrumPattern { style, swing_pct } => {
                        let sixteenth = PPQ / 4;
                        let eighth = PPQ / 2;
                        match role.role {
                            RoleKind::Kick => {
                                let offsets: Vec<u32> = match style {
                                    DrumStyle::FourOnFloor => (0..4).map(|k| k * PPQ).collect(),
                                    DrumStyle::HalfTime => vec![0, PPQ * 2 + eighth],
                                    DrumStyle::Syncopated => {
                                        vec![0, PPQ + eighth, PPQ * 2 + eighth, PPQ * 3]
                                    }
                                    DrumStyle::EuclideanKick => {
                                        let steps = (b.length / eighth).max(1) as usize;
                                        euclid((steps * 3 / 8).max(1), steps)
                                            .into_iter()
                                            .enumerate()
                                            .filter_map(|(i, on)| on.then_some(i as u32 * eighth))
                                            .collect()
                                    }
                                };
                                for (ki, ko) in offsets.into_iter().enumerate() {
                                    if ko < b.length {
                                        push_note(
                                            tr,
                                            b.tick + ko,
                                            eighth,
                                            36,
                                            0,
                                            if ki == 0 { 118 } else { 102 },
                                            0,
                                            0,
                                        );
                                    }
                                }
                            }
                            RoleKind::Snare => {
                                if node.kind == SectionKind::Build {
                                    let count = if b.local_bar + 2 >= b.sec_bars { 8 } else { 4 };
                                    let st = (b.length / count).max(sixteenth);
                                    for i in 0..count {
                                        let v = (68.0 + 38.0 * (i as f32 / count as f32)) as u8;
                                        push_note(tr, b.tick + i * st, st / 2, 38, 0, v, 0, 0);
                                    }
                                } else {
                                    let hits = match style {
                                        DrumStyle::HalfTime => vec![PPQ * 2],
                                        _ => vec![PPQ, PPQ * 3],
                                    };
                                    for so in hits {
                                        if so < b.length {
                                            push_note(tr, b.tick + so, PPQ, 38, 0, 110, 0, 0);
                                        }
                                    }
                                }
                            }
                            _ => {
                                let steps = (b.length / sixteenth).max(1);
                                let swing = (u32::from(*swing_pct).min(35) * sixteenth) / 100;
                                for s in 0..steps {
                                    if s % 2 == 0 && rng.unit() < 0.20 {
                                        continue;
                                    }
                                    let t =
                                        b.tick + s * sixteenth + if s % 2 == 1 { swing } else { 0 };
                                    let vel = if s % 4 == 2 {
                                        86
                                    } else if s % 2 == 1 {
                                        64
                                    } else {
                                        48
                                    };
                                    push_note(tr, t, sixteenth / 2, 42, 0, vel, 0, 0);
                                }
                            }
                        }
                    }
                }
                let _ = u;
            }
        }

        for t in &mut tracks {
            t.notes.retain(|n| n.tick < total_ticks);
            t.notes.sort_by_key(|n| n.tick);
            for n in &mut t.notes {
                n.duration = n.duration.min(total_ticks - n.tick).max(1);
            }
            t.automation.sort_by_key(|p| p.tick);
        }

        let opening = timing.remove(0);
        let score = Score {
            schema: 2,
            seed: o.seed,
            bars: o.bars,
            tempo_us: opening.tempo_us,
            meter: opening.meter,
            timing,
            genre: o.genre,
            creativity: o.creativity,
            root_midi: root,
            motif: self.harmonic.motif_intervals.clone(),
            sections,
            phrases,
            harmony,
            master_glue: self.production.master_glue,
            room: None,
            tracks,
        };
        score.validate()?;
        Ok(score)
    }
}

fn push_note(
    track: &mut Track,
    tick: u32,
    duration: u32,
    midi: u8,
    cents: i16,
    velocity: u8,
    glide_cents: i16,
    glide_ms: u16,
) {
    track.notes.push(Note {
        tick,
        duration: duration.max(1),
        pitch: Pitch { midi, cents },
        velocity: velocity.clamp(1, 127),
        glide_cents,
        glide_ms,
    });
}

fn euclid(pulses: usize, steps: usize) -> Vec<bool> {
    let steps = steps.max(1);
    let pulses = pulses.min(steps);
    (0..steps)
        .map(|i| ((i * pulses) % steps) < pulses)
        .collect()
}

fn transform_motif(motif: &[i16], op: MotifOp) -> Vec<i16> {
    match op {
        MotifOp::Identity => motif.to_vec(),
        MotifOp::Invert => motif.iter().map(|&x| -x).collect(),
        MotifOp::Retrograde => motif.iter().copied().rev().collect(),
        MotifOp::Shift(delta) => motif.iter().map(|&x| x + delta).collect(),
        MotifOp::Fragment => motif
            .iter()
            .take((motif.len() / 2).max(2))
            .copied()
            .collect(),
    }
}

fn allocate_sections(nodes: &[SectionNode], bars: u32) -> Vec<(SectionNode, u32, u32)> {
    if bars <= 3 {
        return vec![(nodes[0].clone(), 0, bars)];
    }
    let count = nodes.len().min(bars as usize);
    let slice = &nodes[..count];
    let total_w: u32 = slice.iter().map(|s| s.weight).sum::<u32>().max(1);
    let mut start = 0u32;
    let mut acc_w = 0u32;
    slice
        .iter()
        .enumerate()
        .map(|(idx, node)| {
            acc_w += node.weight;
            let rem = (count - 1 - idx) as u32;
            let end = if idx + 1 == count {
                bars
            } else {
                ((bars * acc_w + total_w / 2) / total_w).clamp(start + 1, bars - rem)
            };
            let len = end - start;
            let out = (node.clone(), start, len);
            start = end;
            out
        })
        .collect()
}

fn role_mix(
    gain: f32,
    pan: f32,
    space: f32,
    duck: f32,
    reverb: f32,
    drive: f32,
    chorus: f32,
    delay: f32,
    hpf_hz: f32,
    air: f32,
) -> TrackMix {
    TrackMix {
        gain,
        pan,
        space,
        duck,
        reverb,
        drive,
        chorus,
        delay,
        hpf_hz,
        air,
    }
}

fn sec(
    kind: SectionKind,
    weight: u32,
    meter: [u8; 2],
    tempo_start: f32,
    tempo_end: f32,
    transpose: i16,
    energy: f32,
    brightness: f32,
    pre_drop_breath: bool,
    false_drop_tease: bool,
) -> SectionNode {
    SectionNode {
        kind,
        weight,
        meter,
        tempo_start,
        tempo_end,
        transpose,
        energy,
        brightness,
        pre_drop_breath,
        false_drop_tease,
    }
}

fn chord(function: &str, bass_offset: i16, voicing: &[i16]) -> ChordSpec {
    ChordSpec {
        function: function.into(),
        bass_offset,
        voicing: voicing.to_vec(),
    }
}

fn minor_chords() -> Vec<ChordSpec> {
    vec![
        chord("i9", 0, &[0, 7, 14, 15]),
        chord("VImaj7", 8, &[8, 12, 19, 23]),
        chord("III", 3, &[3, 10, 15, 19]),
        chord("VIIsus4", 10, &[10, 15, 17, 22]),
        chord("iv7", 5, &[5, 12, 15, 20]),
        chord("v7", 7, &[7, 14, 17, 22]),
    ]
}

fn standard_progressions() -> Vec<SectionProgression> {
    vec![
        SectionProgression {
            kind: SectionKind::Intro,
            chord_indices: vec![0, 1, 0, 4],
        },
        SectionProgression {
            kind: SectionKind::Theme,
            chord_indices: vec![0, 1, 2, 3, 0, 4, 1, 5],
        },
        SectionProgression {
            kind: SectionKind::Build,
            chord_indices: vec![4, 5, 1, 3],
        },
        SectionProgression {
            kind: SectionKind::Peak,
            chord_indices: vec![0, 1, 2, 3],
        },
        SectionProgression {
            kind: SectionKind::Break,
            chord_indices: vec![1, 4, 0, 5],
        },
        SectionProgression {
            kind: SectionKind::Return,
            chord_indices: vec![0, 3, 1, 5],
        },
        SectionProgression {
            kind: SectionKind::Coda,
            chord_indices: vec![0, 1, 4, 0],
        },
    ]
}

pub fn founding_population() -> Vec<ComposerGenotype> {
    use SectionKind::*;
    let all_active = vec![Intro, Theme, Build, Peak, Break, Return, Coda];
    let core_active = vec![Theme, Build, Peak, Return];
    let drop_active = vec![Peak, Return];

    let afterhours = ComposerGenotype {
        schema: GENOTYPE_SCHEMA,
        id: "founder-afterhours".into(),
        name: "Founder Afterhours".into(),
        lineage: "afterhours".into(),
        parents: vec![],
        generation: 0,
        mutations: vec![],
        grounding: GroundingProfile::for_mode(GroundingMode::Grounded),
        temporal: TemporalProgram {
            bpm_min: 90.0,
            bpm_max: 132.0,
            sections: vec![
                sec(Intro, 12, [4, 4], 0.98, 0.98, 0, 0.40, 0.35, false, false),
                sec(Theme, 16, [4, 4], 0.98, 1.00, 0, 0.72, 0.56, false, false),
                sec(Build, 12, [4, 4], 0.99, 1.03, 0, 0.84, 0.76, true, false),
                sec(Peak, 18, [4, 4], 1.02, 1.02, 0, 0.96, 0.88, false, false),
                sec(Break, 12, [4, 4], 0.94, 0.94, 0, 0.48, 0.42, false, false),
                sec(Return, 22, [4, 4], 1.02, 1.04, 2, 1.00, 0.94, false, true),
                sec(Coda, 8, [4, 4], 0.94, 0.80, 0, 0.32, 0.30, false, false),
            ],
        },
        harmonic: HarmonicProgram {
            default_root: 37,
            chords: minor_chords(),
            progressions: standard_progressions(),
            motif_intervals: vec![0, 3, 7, 5, 10, 2],
            motif_transforms: vec![
                MotifOp::Identity,
                MotifOp::Shift(0),
                MotifOp::Fragment,
                MotifOp::Retrograde,
                MotifOp::Invert,
                MotifOp::Shift(2),
                MotifOp::Fragment,
            ],
            microtonal_cents: vec![],
        },
        roles: vec![
            RoleNode {
                name: "lead".into(),
                role: RoleKind::Lead,
                instrument: Instrument::preset(Kind::AirChoir),
                mix: role_mix(0.46, -0.06, 0.14, 0.25, 0.56, 0.08, 0.35, 0.42, 220.0, 0.45),
                active_sections: vec![Theme, Build, Peak, Break, Return, Coda],
                pattern: PatternOp::VocalPhrase {
                    glide_cents: -250,
                    density: 3,
                    octave_shift: 1,
                },
                energy_coupling: 0.95,
            },
            RoleNode {
                name: "brass".into(),
                role: RoleKind::Brass,
                instrument: Instrument::preset(Kind::AnalogBrass),
                mix: role_mix(0.36, -0.08, 0.16, 0.48, 0.46, 0.16, 0.58, 0.0, 150.0, 0.25),
                active_sections: core_active.clone(),
                pattern: PatternOp::StabSyncopation {
                    hits_per_bar: 2,
                    octave_shift: 0,
                },
                energy_coupling: 0.90,
            },
            RoleNode {
                name: "atmosphere".into(),
                role: RoleKind::Pad,
                instrument: Instrument::preset(Kind::SpectralPad),
                mix: role_mix(0.34, 0.08, 0.24, 0.62, 0.62, 0.0, 0.50, 0.0, 170.0, 0.38),
                active_sections: all_active.clone(),
                pattern: PatternOp::SustainedChord {
                    bars_per_hold: 2,
                    octave_shift: 0,
                },
                energy_coupling: 0.70,
            },
            RoleNode {
                name: "arp".into(),
                role: RoleKind::Arp,
                instrument: Instrument::preset(Kind::Orbit),
                mix: role_mix(0.28, -0.24, 0.12, 0.35, 0.34, 0.08, 0.30, 0.48, 280.0, 0.32),
                active_sections: core_active.clone(),
                pattern: PatternOp::ArpStream {
                    step_ticks: PPQ / 4,
                    order: ArpOrder::Up,
                    octaves: 2,
                },
                energy_coupling: 0.85,
            },
            RoleNode {
                name: "pulse-bass".into(),
                role: RoleKind::Bass,
                instrument: Instrument::preset(Kind::PulseBass),
                mix: role_mix(0.52, 0.0, 0.0, 0.50, 0.0, 0.28, 0.0, 0.0, 0.0, 0.0),
                active_sections: core_active.clone(),
                pattern: PatternOp::EuclideanPulse {
                    pulses: 8,
                    steps: 8,
                    step_ticks: PPQ / 2,
                    octave_shift: 0,
                },
                energy_coupling: 0.80,
            },
            RoleNode {
                name: "sub".into(),
                role: RoleKind::Sub,
                instrument: Instrument::preset(Kind::Reese),
                mix: role_mix(0.44, 0.0, 0.0, 0.56, 0.0, 0.22, 0.0, 0.0, 0.0, 0.0),
                active_sections: vec![Intro, Peak, Return],
                pattern: PatternOp::EuclideanPulse {
                    pulses: 2,
                    steps: 4,
                    step_ticks: PPQ,
                    octave_shift: 0,
                },
                energy_coupling: 0.75,
            },
            RoleNode {
                name: "sub-boom".into(),
                role: RoleKind::Impact,
                instrument: Instrument::preset(Kind::SubBoom),
                mix: role_mix(0.50, 0.0, 0.0, 0.0, 0.28, 0.22, 0.0, 0.0, 0.0, 0.0),
                active_sections: vec![Intro, Peak, Return],
                pattern: PatternOp::ImpactMarker {
                    every_bars: 4,
                    include_riser: false,
                },
                energy_coupling: 1.0,
            },
            RoleNode {
                name: "kick".into(),
                role: RoleKind::Kick,
                instrument: Instrument::preset(Kind::PunchKick),
                mix: role_mix(0.64, 0.0, 0.0, 0.0, 0.0, 0.34, 0.0, 0.0, 0.0, 0.0),
                active_sections: vec![Theme, Peak, Return],
                pattern: PatternOp::DrumPattern {
                    style: DrumStyle::FourOnFloor,
                    swing_pct: 12,
                },
                energy_coupling: 0.90,
            },
            RoleNode {
                name: "snare".into(),
                role: RoleKind::Snare,
                instrument: Instrument::preset(Kind::GatedSnare),
                mix: role_mix(0.46, 0.02, 0.08, 0.0, 0.38, 0.26, 0.0, 0.0, 120.0, 0.32),
                active_sections: core_active,
                pattern: PatternOp::DrumPattern {
                    style: DrumStyle::FourOnFloor,
                    swing_pct: 12,
                },
                energy_coupling: 0.95,
            },
            RoleNode {
                name: "hat".into(),
                role: RoleKind::Hat,
                instrument: Instrument::preset(Kind::Hat),
                mix: role_mix(0.20, -0.22, 0.10, 0.0, 0.14, 0.08, 0.0, 0.0, 500.0, 0.42),
                active_sections: vec![Theme, Peak, Return],
                pattern: PatternOp::DrumPattern {
                    style: DrumStyle::FourOnFloor,
                    swing_pct: 18,
                },
                energy_coupling: 0.80,
            },
        ],
        production: ProductionPolicy {
            master_glue: true,
            reverb_scale: 1.0,
            drive_scale: 1.0,
            chorus_scale: 1.0,
        },
    };

    let mut colossus = afterhours.clone();
    colossus.id = "founder-colossus".into();
    colossus.name = "Founder Colossus".into();
    colossus.lineage = "colossus".into();
    colossus.temporal = TemporalProgram {
        bpm_min: 72.0,
        bpm_max: 118.0,
        sections: vec![
            sec(Intro, 12, [4, 4], 0.88, 0.90, 0, 0.30, 0.28, false, false),
            sec(Theme, 14, [6, 8], 0.95, 0.99, 0, 0.68, 0.55, false, false),
            sec(Build, 14, [4, 4], 0.96, 1.05, 0, 0.86, 0.78, true, false),
            sec(Peak, 18, [4, 4], 1.04, 1.04, 0, 0.98, 0.92, false, false),
            sec(Break, 12, [5, 4], 0.84, 0.80, 0, 0.42, 0.36, false, false),
            sec(Return, 22, [4, 4], 1.04, 1.06, 2, 1.00, 0.96, false, false),
            sec(Coda, 8, [6, 8], 0.90, 0.68, 0, 0.25, 0.25, false, false),
        ],
    };
    colossus.roles[0].mix.reverb = 0.70;
    colossus.roles[0].mix.air = 0.50;
    colossus.roles[1].name = "braaam".into();
    colossus.roles[1].mix = role_mix(0.46, 0.0, 0.16, 0.40, 0.58, 0.30, 0.62, 0.0, 90.0, 0.22);
    colossus.roles[1].pattern = PatternOp::SustainedChord {
        bars_per_hold: 1,
        octave_shift: -1,
    };
    colossus.roles[2].mix.reverb = 0.72;
    colossus.roles[2].mix.chorus = 0.60;
    colossus.roles.push(RoleNode {
        name: "cascade-storm".into(),
        role: RoleKind::Harmony,
        instrument: Instrument::preset(Kind::Cascade),
        mix: role_mix(0.32, 0.18, 0.18, 0.30, 0.56, 0.20, 0.38, 0.46, 220.0, 0.30),
        active_sections: vec![Build, Peak, Return],
        pattern: PatternOp::VocalPhrase {
            glide_cents: 0,
            density: 2,
            octave_shift: 1,
        },
        energy_coupling: 0.95,
    });
    colossus.roles.push(RoleNode {
        name: "riser".into(),
        role: RoleKind::Transition,
        instrument: Instrument::preset(Kind::Riser),
        mix: role_mix(0.34, 0.0, 0.20, 0.16, 0.52, 0.0, 0.0, 0.0, 180.0, 0.28),
        active_sections: vec![Build],
        pattern: PatternOp::ImpactMarker {
            every_bars: 1,
            include_riser: true,
        },
        energy_coupling: 1.0,
    });

    let mut monolith = afterhours.clone();
    monolith.id = "founder-monolith".into();
    monolith.name = "Founder Monolith".into();
    monolith.lineage = "monolith".into();
    monolith.temporal.bpm_min = 85.0;
    monolith.temporal.bpm_max = 145.0;
    monolith.temporal.sections[4].meter = [5, 4];
    monolith.temporal.sections[6].meter = [6, 8];
    monolith.roles[0].instrument = Instrument::preset(Kind::Cascade);
    monolith.roles[0].mix = role_mix(0.50, -0.08, 0.18, 0.30, 0.42, 0.22, 0.0, 0.25, 140.0, 0.15);
    monolith.roles[8].instrument = Instrument::preset(Kind::CrispSnare);
    monolith.production.master_glue = false;

    let mut kinetic = afterhours.clone();
    kinetic.id = "founder-kinetic".into();
    kinetic.name = "Founder Kinetic".into();
    kinetic.lineage = "kinetic".into();
    kinetic.harmonic.default_root = 48;
    kinetic.temporal = TemporalProgram {
        bpm_min: 110.0,
        bpm_max: 170.0,
        sections: vec![
            sec(Intro, 12, [7, 8], 0.92, 0.96, 0, 0.45, 0.50, false, false),
            sec(Theme, 14, [4, 4], 1.00, 1.00, 0, 0.78, 0.68, false, false),
            sec(Build, 14, [4, 4], 1.00, 1.07, 0, 0.88, 0.84, true, false),
            sec(Peak, 18, [4, 4], 1.08, 1.08, 0, 1.00, 0.95, false, false),
            sec(Break, 12, [5, 4], 0.84, 0.78, 0, 0.45, 0.40, false, false),
            sec(Return, 22, [4, 4], 1.06, 1.10, 2, 1.00, 0.96, false, false),
            sec(Coda, 8, [6, 8], 0.94, 0.72, 0, 0.35, 0.35, false, false),
        ],
    };
    kinetic.roles[0].instrument = Instrument::preset(Kind::Orbit);
    kinetic.roles[0].pattern = PatternOp::VocalPhrase {
        glide_cents: 200,
        density: 4,
        octave_shift: 1,
    };
    kinetic.roles[1].instrument = Instrument::preset(Kind::Formant);
    kinetic.roles[4].instrument = Instrument::preset(Kind::Bass);
    kinetic.roles[7].pattern = PatternOp::DrumPattern {
        style: DrumStyle::Syncopated,
        swing_pct: 16,
    };
    kinetic.production.master_glue = false;

    let mut nocturne = colossus.clone();
    nocturne.id = "founder-nocturne".into();
    nocturne.name = "Founder Nocturne".into();
    nocturne.lineage = "nocturne".into();
    nocturne.harmonic.default_root = 43;
    nocturne.temporal = TemporalProgram {
        bpm_min: 60.0,
        bpm_max: 108.0,
        sections: vec![
            sec(Intro, 14, [6, 8], 0.92, 0.95, 0, 0.32, 0.30, false, false),
            sec(Theme, 16, [6, 8], 0.94, 0.96, 0, 0.56, 0.46, false, false),
            sec(Build, 12, [5, 4], 0.93, 1.00, 0, 0.68, 0.60, false, false),
            sec(Peak, 16, [4, 4], 1.02, 1.02, 0, 0.80, 0.72, false, false),
            sec(Break, 14, [5, 4], 0.92, 0.98, 0, 0.40, 0.35, false, false),
            sec(Return, 18, [4, 4], 1.02, 0.98, 0, 0.82, 0.74, false, false),
            sec(Coda, 10, [6, 8], 0.90, 0.68, 0, 0.25, 0.24, false, false),
        ],
    };
    nocturne
        .roles
        .retain(|r| !matches!(r.role, RoleKind::Kick | RoleKind::Snare | RoleKind::Hat));
    nocturne.roles[0].instrument = Instrument::preset(Kind::Formant);
    nocturne.roles[1].instrument = Instrument::preset(Kind::CrossPm);
    nocturne.roles[1].pattern = PatternOp::VocalPhrase {
        glide_cents: 0,
        density: 2,
        octave_shift: 1,
    };
    nocturne.roles[3].instrument = Instrument::preset(Kind::Waveguide);
    nocturne.roles[3].mix.gain = 0.34;
    let _ = drop_active;

    vec![afterhours, colossus, monolith, kinetic, nocturne]
}

const ALL_KINDS: [Kind; 25] = [
    Kind::Neural,
    Kind::Additive,
    Kind::Bass,
    Kind::Waveguide,
    Kind::Modal,
    Kind::Kick,
    Kind::Snare,
    Kind::Hat,
    Kind::Swell,
    Kind::Orbit,
    Kind::Formant,
    Kind::CrossPm,
    Kind::Crash,
    Kind::Riser,
    Kind::Cascade,
    Kind::Reese,
    Kind::PunchKick,
    Kind::CrispSnare,
    Kind::SpectralPad,
    Kind::WavePacket,
    Kind::AnalogBrass,
    Kind::PulseBass,
    Kind::GatedSnare,
    Kind::AirChoir,
    Kind::SubBoom,
];

pub fn mutate(
    parent: &ComposerGenotype,
    rng: &mut Rng,
    mode: GroundingMode,
    generation: u32,
    idx: usize,
) -> ComposerGenotype {
    let mut g = parent.clone();
    g.generation = generation;
    g.id = format!("gen{generation:02}-m{idx:02}");
    g.name = format!("{} G{generation}.{idx}", parent.lineage);
    g.parents = vec![parent.id.clone()];
    g.grounding = GroundingProfile::for_mode(mode);

    let mut applied = Vec::new();
    let num_ops = match mode {
        GroundingMode::Grounded => 1,
        GroundingMode::Adaptive => 1 + rng.index(2),
        GroundingMode::Exploratory | GroundingMode::Frontier => 2 + rng.index(2),
    };

    for _ in 0..num_ops {
        match rng.index(6) {
            0 => {
                // Temporal architecture mutation: meter, tempo ramp, or section key lift.
                let si = rng.index(g.temporal.sections.len());
                let meters: &[[u8; 2]] = match mode {
                    GroundingMode::Grounded => &[[4, 4], [6, 8], [3, 4]],
                    GroundingMode::Adaptive => &[[4, 4], [6, 8], [5, 4], [7, 8], [3, 4]],
                    GroundingMode::Exploratory | GroundingMode::Frontier => {
                        &[[4, 4], [5, 4], [7, 8], [9, 8], [11, 8], [6, 8], [3, 4]]
                    }
                };
                let new_m = meters[rng.index(meters.len())];
                g.temporal.sections[si].meter = new_m;
                if rng.unit() < 0.5 {
                    let lift = [-2, 0, 2, 3, 5][rng.index(5)];
                    g.temporal.sections[si].transpose = lift;
                    applied.push(format!("sec[{si}].meter={new_m:?},transpose={lift}"));
                } else {
                    g.temporal.sections[si].tempo_end = (g.temporal.sections[si].tempo_end
                        + (rng.unit() - 0.5) * 0.24)
                        .clamp(0.55, 1.55);
                    applied.push(format!("sec[{si}].meter={new_m:?},tempo_ramp"));
                }
            }
            1 => {
                // Harmonic grammar / motif transform / microtonal exploration.
                if matches!(mode, GroundingMode::Exploratory | GroundingMode::Frontier)
                    && rng.unit() < 0.55
                {
                    let spread = if mode == GroundingMode::Frontier {
                        45
                    } else {
                        25
                    };
                    g.harmonic.microtonal_cents = (0..12)
                        .map(|pc| {
                            if pc == 0 {
                                0
                            } else {
                                (rng.index((spread * 2 + 1) as usize) as i16) - spread
                            }
                        })
                        .collect();
                    applied.push(format!("harmonic.microtonal(+/-{spread}c)"));
                } else {
                    let mi = rng.index(g.harmonic.motif_intervals.len());
                    let step = [-5, -3, -2, 2, 3, 5, 7, 10, 12][rng.index(9)];
                    g.harmonic.motif_intervals[mi] = step;
                    let ti = rng.index(g.harmonic.motif_transforms.len());
                    let ops = [
                        MotifOp::Identity,
                        MotifOp::Invert,
                        MotifOp::Retrograde,
                        MotifOp::Shift(2),
                        MotifOp::Shift(-3),
                        MotifOp::Fragment,
                    ];
                    let op = ops[rng.index(ops.len())];
                    g.harmonic.motif_transforms[ti] = op;
                    applied.push(format!("harmonic.motif[{mi}]={step},op[{ti}]={op:?}"));
                }
            }
            2 => {
                // Structural PatternOp mutation on a role.
                let ri = rng.index(g.roles.len());
                let r = &mut g.roles[ri];
                if !matches!(r.role, RoleKind::Kick | RoleKind::Snare | RoleKind::Hat) {
                    let orders = [
                        ArpOrder::Up,
                        ArpOrder::Down,
                        ArpOrder::Bounce,
                        ArpOrder::Euclidean,
                    ];
                    let new_pat = match rng.index(4) {
                        0 => PatternOp::EuclideanPulse {
                            pulses: (3 + rng.index(6)) as u8,
                            steps: [7, 8, 11, 12, 16][rng.index(5)],
                            step_ticks: [PPQ / 4, PPQ / 2, PPQ][rng.index(3)],
                            octave_shift: [-1, 0, 1][rng.index(3)],
                        },
                        1 => PatternOp::ArpStream {
                            step_ticks: [PPQ / 4, PPQ / 2][rng.index(2)],
                            order: orders[rng.index(orders.len())],
                            octaves: (1 + rng.index(2)) as u8,
                        },
                        2 => PatternOp::VocalPhrase {
                            glide_cents: [-350, -200, 0, 250][rng.index(4)],
                            density: (2 + rng.index(4)) as u8,
                            octave_shift: [0, 1][rng.index(2)],
                        },
                        _ => PatternOp::StabSyncopation {
                            hits_per_bar: (1 + rng.index(4)) as u8,
                            octave_shift: [-1, 0, 1][rng.index(3)],
                        },
                    };
                    r.pattern = new_pat.clone();
                    applied.push(format!("role[{}].pattern={new_pat:?}", r.name));
                }
            }
            3 => {
                // Voice kernel swap + studio FX evolution.
                let ri = rng.index(g.roles.len());
                let r = &mut g.roles[ri];
                let pitched_pool = [
                    Kind::AirChoir,
                    Kind::AnalogBrass,
                    Kind::Cascade,
                    Kind::SpectralPad,
                    Kind::WavePacket,
                    Kind::Orbit,
                    Kind::Formant,
                    Kind::CrossPm,
                    Kind::Waveguide,
                    Kind::Modal,
                    Kind::PulseBass,
                    Kind::Reese,
                ];
                let new_kind = match r.role {
                    RoleKind::Kick => [Kind::PunchKick, Kind::Kick, Kind::SubBoom][rng.index(3)],
                    RoleKind::Snare => {
                        [Kind::GatedSnare, Kind::CrispSnare, Kind::Snare][rng.index(3)]
                    }
                    RoleKind::Bass | RoleKind::Sub => {
                        [Kind::PulseBass, Kind::Reese, Kind::Bass][rng.index(3)]
                    }
                    RoleKind::Impact => {
                        [Kind::SubBoom, Kind::WavePacket, Kind::Crash][rng.index(3)]
                    }
                    RoleKind::Hat | RoleKind::Transition => r.instrument.kind,
                    _ => {
                        if mode == GroundingMode::Frontier {
                            ALL_KINDS[rng.index(ALL_KINDS.len())]
                        } else {
                            pitched_pool[rng.index(pitched_pool.len())]
                        }
                    }
                };
                if !new_kind.percussion() || r.instrument.kind.percussion() {
                    r.instrument = Instrument::preset(new_kind);
                }
                r.mix.chorus = (r.mix.chorus + (rng.unit() - 0.4) * 0.35).clamp(0.0, 0.75);
                r.mix.delay = (r.mix.delay + (rng.unit() - 0.4) * 0.35).clamp(0.0, 0.70);
                r.mix.drive = (r.mix.drive + (rng.unit() - 0.45) * 0.28).clamp(0.0, 0.55);
                r.mix.air = (r.mix.air + (rng.unit() - 0.4) * 0.30).clamp(0.0, 0.65);
                applied.push(format!("role[{}].voice={:?}+fx", r.name, r.instrument.kind));
            }
            4 => {
                // Active section topology + energy coupling mutation.
                let ri = rng.index(g.roles.len());
                let r = &mut g.roles[ri];
                let sec_pool = [
                    SectionKind::Intro,
                    SectionKind::Theme,
                    SectionKind::Build,
                    SectionKind::Peak,
                    SectionKind::Break,
                    SectionKind::Return,
                    SectionKind::Coda,
                ];
                let target_sec = sec_pool[rng.index(sec_pool.len())];
                if let Some(pos) = r.active_sections.iter().position(|&s| s == target_sec) {
                    if r.active_sections.len() > 1 {
                        r.active_sections.remove(pos);
                    }
                } else {
                    r.active_sections.push(target_sec);
                }
                r.energy_coupling = (0.5 + rng.unit() * 0.8).clamp(0.2, 1.4);
                applied.push(format!("role[{}].sections({target_sec:?})", r.name));
            }
            _ => {
                // Structural role addition or pruning within 5..=16 roles.
                if g.roles.len() < 15 && rng.unit() < 0.65 {
                    let kind = [
                        Kind::Cascade,
                        Kind::WavePacket,
                        Kind::AnalogBrass,
                        Kind::Orbit,
                        Kind::AirChoir,
                    ][rng.index(5)];
                    let new_name = format!("evo-{}-{}", g.generation, g.roles.len());
                    g.roles.push(RoleNode {
                        name: new_name.clone(),
                        role: RoleKind::Harmony,
                        instrument: Instrument::preset(kind),
                        mix: role_mix(
                            0.28,
                            (rng.unit() - 0.5) * 0.8,
                            0.16,
                            0.35,
                            0.52,
                            0.10,
                            0.38,
                            0.42,
                            240.0,
                            0.32,
                        ),
                        active_sections: vec![
                            SectionKind::Build,
                            SectionKind::Peak,
                            SectionKind::Return,
                        ],
                        pattern: PatternOp::EuclideanPulse {
                            pulses: 5,
                            steps: 8,
                            step_ticks: PPQ / 2,
                            octave_shift: 1,
                        },
                        energy_coupling: 0.95,
                    });
                    applied.push(format!("add_role({new_name}:{kind:?})"));
                } else if g.roles.len() > 6 {
                    let idx_rm = 1 + rng.index(g.roles.len() - 1);
                    let removed = g.roles.remove(idx_rm);
                    applied.push(format!("prune_role({})", removed.name));
                }
            }
        }
    }
    g.mutations.extend(applied);
    if g.mutations.len() > 24 {
        let drop = g.mutations.len() - 24;
        g.mutations.drain(0..drop);
    }
    g
}

pub fn crossover(
    a: &ComposerGenotype,
    b: &ComposerGenotype,
    rng: &mut Rng,
    mode: GroundingMode,
    generation: u32,
    idx: usize,
) -> ComposerGenotype {
    let mut child = a.clone();
    child.generation = generation;
    child.id = format!("gen{generation:02}-x{idx:02}");
    child.lineage = format!("{}x{}", a.lineage, b.lineage);
    child.name = format!("{} x {} G{generation}.{idx}", a.lineage, b.lineage);
    child.parents = vec![a.id.clone(), b.id.clone()];
    child.grounding = GroundingProfile::for_mode(mode);

    // Subsystem transplantation: take Harmonic from B, Temporal from A, mix Role subgraphs!
    child.harmonic = b.harmonic.clone();
    if rng.unit() < 0.5 {
        child.production = b.production;
    }

    let mut roles = Vec::new();
    let mut used = HashSet::new();
    for r in a.roles.iter().filter(|r| {
        matches!(
            r.role,
            RoleKind::Kick
                | RoleKind::Snare
                | RoleKind::Hat
                | RoleKind::Bass
                | RoleKind::Sub
                | RoleKind::Impact
        )
    }) {
        if used.insert(r.name.to_ascii_lowercase()) {
            roles.push(r.clone());
        }
    }
    for r in b.roles.iter().filter(|r| {
        !matches!(
            r.role,
            RoleKind::Kick | RoleKind::Snare | RoleKind::Hat | RoleKind::Bass | RoleKind::Sub
        )
    }) {
        let mut rc = r.clone();
        if !used.insert(rc.name.to_ascii_lowercase()) {
            rc.name = format!("{}-b", rc.name);
            used.insert(rc.name.to_ascii_lowercase());
        }
        roles.push(rc);
    }
    if roles.is_empty() {
        roles = a.roles.clone();
    }
    roles.truncate(16);
    child.roles = roles;
    child.mutations = vec![format!(
        "crossover(temporal={},harmonic={},rhythm={},melodic={})",
        a.id, b.id, a.id, b.id
    )];
    child
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CandidateRecord {
    pub id: String,
    pub lineage: String,
    pub generation: u32,
    pub parents: Vec<String>,
    pub mutations: Vec<String>,
    pub technical_passed: bool,
    pub grounded_quality: f64,
    pub cinematic_scale: f64,
    pub experimental_novelty: f64,
    pub unusual_math: f64,
    pub stagnation: f64,
    pub coherence: f64,
    pub section_contrast: f64,
    pub dynamic_contrast_db: f64,
    pub loudness_dbfs: f64,
    pub sub_share: f64,
    pub fiedler_connectivity: f64,
    pub unique_meters: usize,
    pub harmonic_entropy_bits: f64,
    pub role_count: usize,
    pub microtonal: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ArchiveEntry {
    pub archive: String,
    pub winner_id: String,
    pub score: f64,
    pub genotype_file: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EvolutionReport {
    pub schema: u32,
    pub mode: GroundingMode,
    pub seed: u64,
    pub generations: usize,
    pub population_size: usize,
    pub evaluations: usize,
    pub failures: usize,
    pub archives: Vec<ArchiveEntry>,
    pub records: Vec<CandidateRecord>,
}

fn evaluate_genotype(
    g: &ComposerGenotype,
    seed: u64,
    tmp_wav: &Path,
    founder_signatures: &[HashSet<String>],
) -> Result<(CandidateRecord, AudioEvaluation, ScoreEvaluation)> {
    let score = g.compose(ComposeOptions {
        seed,
        bars: 16,
        genre: crate::music::blend(
            "cinematic:0.45,ambient:0.25,hyperpop:0.20,industrial:0.10",
            None,
        )?,
        creativity: 0.75,
        root: None,
    })?;
    let opts = render::Options {
        rate: 16_000,
        threads: 2,
        memory_mib: 128,
        slab: 4096,
    };
    let mut writer = export::float_wav(tmp_wav, opts.rate)?;
    struct WavSink<'a> {
        writer: &'a mut export::FloatWav,
    }
    impl render::Sink for WavSink<'_> {
        fn mix(
            &mut self,
            _raw: &[crate::dsp::Stereo],
            master: &[crate::dsp::Stereo],
        ) -> Result<()> {
            export::samples(self.writer, master)
        }
    }
    let mut sink = WavSink {
        writer: &mut writer,
    };
    render::process(&score, opts, &mut sink)?;
    writer.finalize()?;

    let audio = oracle::evaluate_wav(tmp_wav)?;
    let _ = fs::remove_file(tmp_wav);
    let sym = oracle::evaluate_score(&score)?;
    let topo = atlas::analyze_topology(&score)?;

    // Structural signature for novelty comparison against founders.
    let mut sig = HashSet::new();
    for s in &g.temporal.sections {
        sig.insert(format!("m:{:?}", s.meter));
    }
    for r in &g.roles {
        sig.insert(format!("k:{:?}", r.instrument.kind));
        sig.insert(format!("p:{:?}", std::mem::discriminant(&r.pattern)));
    }
    if !g.harmonic.microtonal_cents.is_empty() {
        sig.insert("microtonal".into());
    }
    let novelty = founder_signatures
        .iter()
        .map(|fsig| {
            let inter = sig.intersection(fsig).count() as f64;
            let union = sig.union(fsig).count().max(1) as f64;
            1.0 - inter / union
        })
        .fold(1.0f64, f64::min);

    let tech_ok = audio.technical.passed;
    let valid_bonus = if tech_ok { 1.0 } else { -10.0 };
    let loud_pen = ((audio.loudness_proxy_dbfs + 15.0).abs() / 12.0).min(1.5);
    let grounded_quality = valid_bonus
        + (1.0 - sym.melodic_stagnation_index)
        + 0.40 * sym.long_range_coherence
        + 0.30 * sym.section_contrast
        + 0.30 * sym.motif_development_score
        + 0.04 * audio.dynamic_contrast_db
        - 0.25 * loud_pen;

    let cinematic_scale = valid_bonus
        + 0.07 * audio.dynamic_contrast_db
        + 1.60 * audio.sub_share
        + 0.45 * sym.section_contrast
        + 0.35 * topo.fiedler_connectivity
        - 0.20 * loud_pen;

    let experimental_novelty = if audio.technical.finite && audio.technical.non_silent {
        1.0 + 1.8 * novelty
            + 0.15 * sym.unique_meters as f64
            + 0.20 * sym.ioi_entropy_bits
            + 0.20 * sym.harmonic_diversity_bits
    } else {
        -10.0
    };

    let frontier_voices = g
        .roles
        .iter()
        .filter(|r| {
            matches!(
                r.instrument.kind,
                Kind::Cascade | Kind::WavePacket | Kind::Orbit | Kind::SpectralPad | Kind::CrossPm
            )
        })
        .count() as f64;
    let euc_patterns = g
        .roles
        .iter()
        .filter(|r| {
            matches!(
                r.pattern,
                PatternOp::EuclideanPulse { .. }
                    | PatternOp::ArpStream {
                        order: ArpOrder::Euclidean,
                        ..
                    }
            )
        })
        .count() as f64;
    let unusual_math = if audio.technical.finite && audio.technical.non_silent {
        (if g.harmonic.microtonal_cents.is_empty() {
            0.0
        } else {
            1.2
        }) + 0.25 * sym.unique_meters as f64
            + 0.30 * euc_patterns
            + 0.22 * frontier_voices
            + 0.20 * sym.ioi_entropy_bits
    } else {
        -10.0
    };

    let rec = CandidateRecord {
        id: g.id.clone(),
        lineage: g.lineage.clone(),
        generation: g.generation,
        parents: g.parents.clone(),
        mutations: g.mutations.clone(),
        technical_passed: tech_ok,
        grounded_quality,
        cinematic_scale,
        experimental_novelty,
        unusual_math,
        stagnation: sym.melodic_stagnation_index,
        coherence: sym.long_range_coherence,
        section_contrast: sym.section_contrast,
        dynamic_contrast_db: audio.dynamic_contrast_db,
        loudness_dbfs: audio.loudness_proxy_dbfs,
        sub_share: audio.sub_share,
        fiedler_connectivity: topo.fiedler_connectivity,
        unique_meters: sym.unique_meters,
        harmonic_entropy_bits: sym.harmonic_diversity_bits,
        role_count: g.roles.len(),
        microtonal: !g.harmonic.microtonal_cents.is_empty(),
    };
    Ok((rec, audio, sym))
}

fn signature_of(g: &ComposerGenotype) -> HashSet<String> {
    let mut sig = HashSet::new();
    for s in &g.temporal.sections {
        sig.insert(format!("m:{:?}", s.meter));
    }
    for r in &g.roles {
        sig.insert(format!("k:{:?}", r.instrument.kind));
        sig.insert(format!("p:{:?}", std::mem::discriminant(&r.pattern)));
    }
    sig
}

pub fn evolve_composers(
    out: &Path,
    mode: GroundingMode,
    generations: usize,
    population_size: usize,
    seed: u64,
) -> Result<EvolutionReport> {
    require(
        (1..=32).contains(&generations) && (4..=64).contains(&population_size),
        "expected 1..=32 generations and 4..=64 population size",
    )?;
    fs::create_dir_all(out)?;
    let geno_dir = out.join("genotypes");
    fs::create_dir_all(&geno_dir)?;

    let mut rng = Rng::new(derive(seed, &[0x4556_4f43]));
    let founders = founding_population();
    let founder_sigs: Vec<_> = founders.iter().map(signature_of).collect();

    let mut pool: Vec<ComposerGenotype> = Vec::with_capacity(population_size);
    for f in &founders {
        if pool.len() < population_size {
            let mut fc = f.clone();
            fc.grounding = GroundingProfile::for_mode(mode);
            pool.push(fc);
        }
    }
    while pool.len() < population_size {
        let idx = pool.len();
        let a = &founders[rng.index(founders.len())];
        let b = &founders[rng.index(founders.len())];
        let mut child = if a.id != b.id && rng.unit() < 0.45 {
            crossover(a, b, &mut rng, mode, 1, idx)
        } else {
            mutate(a, &mut rng, mode, 1, idx)
        };
        if child.validate().is_ok() {
            pool.push(child);
        } else {
            child = a.clone();
            pool.push(child);
        }
    }

    let mut all_genotypes: HashMap<String, ComposerGenotype> = HashMap::new();
    let mut all_records: Vec<CandidateRecord> = Vec::new();
    let mut failures = 0usize;
    let tmp_wav = out.join("_eval.wav");

    for gen in 1..=generations {
        let mut evaluated: Vec<(ComposerGenotype, CandidateRecord)> = Vec::new();
        for (i, cand) in pool.iter().enumerate() {
            match evaluate_genotype(
                cand,
                seed.wrapping_add((gen * 100 + i) as u64),
                &tmp_wav,
                &founder_sigs,
            ) {
                Ok((rec, _, _)) => {
                    all_genotypes.insert(cand.id.clone(), cand.clone());
                    all_records.push(rec.clone());
                    evaluated.push((cand.clone(), rec));
                }
                Err(_) => {
                    failures += 1;
                }
            }
        }
        if evaluated.is_empty() || gen == generations {
            break;
        }

        // Keep diverse elites from all 4 archives + breed next generation.
        let mut next_pool: Vec<ComposerGenotype> = Vec::with_capacity(population_size);
        let mut seen = HashSet::new();
        let pick_best = |score_fn: fn(&CandidateRecord) -> f64,
                         list: &[(ComposerGenotype, CandidateRecord)],
                         next: &mut Vec<ComposerGenotype>,
                         seen: &mut HashSet<String>| {
            if let Some((g, _)) = list
                .iter()
                .max_by(|a, b| score_fn(&a.1).total_cmp(&score_fn(&b.1)))
            {
                if seen.insert(g.id.clone()) {
                    next.push(g.clone());
                }
            }
        };
        pick_best(
            |r| r.grounded_quality,
            &evaluated,
            &mut next_pool,
            &mut seen,
        );
        pick_best(|r| r.cinematic_scale, &evaluated, &mut next_pool, &mut seen);
        pick_best(
            |r| r.experimental_novelty,
            &evaluated,
            &mut next_pool,
            &mut seen,
        );
        pick_best(|r| r.unusual_math, &evaluated, &mut next_pool, &mut seen);

        let next_gen = gen as u32 + 1;
        while next_pool.len() < population_size {
            let idx = next_pool.len();
            let p1 = &evaluated[rng.index(evaluated.len())].0;
            let p2 = &evaluated[rng.index(evaluated.len())].0;
            let cand = if p1.id != p2.id && rng.unit() < 0.45 {
                crossover(p1, p2, &mut rng, mode, next_gen, idx)
            } else {
                mutate(p1, &mut rng, mode, next_gen, idx)
            };
            if cand.validate().is_ok() {
                next_pool.push(cand);
            }
        }
        pool = next_pool;
    }

    let mut archives = Vec::new();
    let archive_defs: [(&str, fn(&CandidateRecord) -> f64); 4] = [
        ("grounded_quality", |r| r.grounded_quality),
        ("cinematic_scale", |r| r.cinematic_scale),
        ("experimental_novelty", |r| r.experimental_novelty),
        ("unusual_math", |r| r.unusual_math),
    ];
    for (aname, score_fn) in archive_defs {
        // Prefer evolved non-founder winners when available; fall back to overall best.
        let best = all_records
            .iter()
            .filter(|r| r.generation > 0)
            .max_by(|a, b| score_fn(a).total_cmp(&score_fn(b)))
            .or_else(|| {
                all_records
                    .iter()
                    .max_by(|a, b| score_fn(a).total_cmp(&score_fn(b)))
            });
        if let Some(win) = best {
            let file_name = format!("{aname}-{}.genotype.json", win.id);
            let dst = geno_dir.join(&file_name);
            if !dst.exists() {
                if let Some(g) = all_genotypes.get(&win.id) {
                    save_json(&dst, g)?;
                }
            }
            archives.push(ArchiveEntry {
                archive: aname.into(),
                winner_id: win.id.clone(),
                score: score_fn(win),
                genotype_file: format!("genotypes/{file_name}"),
            });
        }
    }

    let report = EvolutionReport {
        schema: SCHEMA,
        mode,
        seed,
        generations,
        population_size,
        evaluations: all_records.len(),
        failures,
        archives,
        records: all_records,
    };
    save_json(&out.join("ledger.json"), &report)?;
    Ok(report)
}
