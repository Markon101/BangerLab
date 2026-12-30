//! Symbolic score, editable genre priors and the first phrase-search composer.
pub mod atlas;
pub mod dialogue;
pub mod ensemble;
pub mod nca;
pub mod orchestration;
pub mod reprise;
pub mod story;
pub mod tension;
pub mod undertow;
pub mod variation;
pub mod voices;
use crate::{
    dsp::{Instrument, Kind},
    load_json, require,
    rng::{derive, Rng},
    Result, SCHEMA,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

pub const PPQ: u32 = 960;
pub const BAR: u32 = 4 * PPQ;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pitch {
    pub midi: u8,
    pub cents: i16,
}
impl Pitch {
    pub fn hz(self) -> f32 {
        440.0 * 2.0f32.powf((f32::from(self.midi) - 69.0 + f32::from(self.cents) / 100.0) / 12.0)
    }
}

fn is_zero_f32(x: &f32) -> bool {
    *x == 0.0
}

fn is_zero_i16(x: &i16) -> bool {
    *x == 0
}

fn is_zero_u16(x: &u16) -> bool {
    *x == 0
}

fn is_false(x: &bool) -> bool {
    !*x
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub tick: u32,
    pub duration: u32,
    pub pitch: Pitch,
    pub velocity: u8,
    #[serde(default, skip_serializing_if = "is_zero_i16")]
    pub glide_cents: i16,
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub glide_ms: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlTarget {
    Tone,
    Motion,
    Gain,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlPoint {
    pub tick: u32,
    pub target: ControlTarget,
    pub value: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub name: String,
    pub program: u8,
    pub instrument: Instrument,
    pub gain: f32,
    pub pan: f32,
    pub space: f32,
    pub duck: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub reverb: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub drive: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub chorus: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub delay: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub hpf_hz: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub air: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub automation: Vec<ControlPoint>,
    pub notes: Vec<Note>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionKind {
    Intro,
    Theme,
    Build,
    Peak,
    Break,
    Return,
    Coda,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub start_bar: u32,
    pub bars: u32,
    pub kind: SectionKind,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Harmony {
    pub tick: u32,
    pub duration: u32,
    pub root: u8,
    pub function: String,
    pub voicing: [u8; 4],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phrase {
    pub start_bar: u32,
    pub bars: u32,
    pub motif: String,
    pub transform: String,
}

/// A bar-aligned conductor change. Tempo is microseconds per quarter note.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimingChange {
    pub bar: u32,
    pub tempo_us: u32,
    pub meter: [u8; 2],
}

impl TimingChange {
    pub fn bar_ticks(self) -> u32 {
        u32::from(self.meter[0]) * (PPQ * 4 / u32::from(self.meter[1]))
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomMode {
    Standard,
    Hall,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Room {
    pub mode: RoomMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decay_s: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damping_hz: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low_cut_hz: Option<f32>,
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub pre_delay_ms: u16,
}

impl Room {
    fn validate(self) -> Result<()> {
        require(
            self.decay_s.is_none_or(|x| (0.3..=6.0).contains(&x))
                && self.damping_hz.is_none_or(|x| (800.0..=16_000.0).contains(&x))
                && self.low_cut_hz.is_none_or(|x| (20.0..=600.0).contains(&x))
                && self.pre_delay_ms <= 120,
            "invalid room settings (decay 0.3..=6 s, damping 800..=16000 Hz, low cut 20..=600 Hz, pre-delay 0..=120 ms)",
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Score {
    pub schema: u32,
    pub seed: u64,
    pub bars: u32,
    pub tempo_us: u32,
    pub meter: [u8; 2],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub timing: Vec<TimingChange>,
    pub genre: Genre,
    pub creativity: f32,
    pub root_midi: u8,
    pub motif: Vec<i16>,
    pub phrases: Vec<Phrase>,
    pub sections: Vec<Section>,
    pub harmony: Vec<Harmony>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub master_glue: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<Room>,
    pub tracks: Vec<Track>,
}

impl Score {
    pub fn conductor(&self) -> impl Iterator<Item = (u32, TimingChange)> + '_ {
        let first = TimingChange {
            bar: 0,
            tempo_us: self.tempo_us,
            meter: self.meter,
        };
        std::iter::once(first)
            .chain(self.timing.iter().copied())
            .scan((0, first), |state, next| {
                let (tick, previous) = *state;
                let at = tick + (next.bar - previous.bar) * previous.bar_ticks();
                *state = (at, next);
                Some(*state)
            })
    }

    pub(crate) fn bar_boundaries(&self) -> Vec<u32> {
        let mut bounds = Vec::with_capacity(self.bars as usize + 1);
        let mut segs: Vec<(u32, u32, u32)> = Vec::new();
        for (at, change) in self.conductor() {
            segs.push((change.bar, at, change.bar_ticks()));
        }
        for bar in 0..self.bars {
            let idx = segs.partition_point(|&(b, _, _)| b <= bar) - 1;
            let (seg_bar, seg_tick, bar_ticks) = segs[idx];
            bounds.push(seg_tick + (bar - seg_bar) * bar_ticks);
        }
        bounds.push(self.total_ticks());
        bounds
    }

    pub fn total_ticks(&self) -> u32 {
        let (tick, last) = self.conductor().last().expect("initial meter");
        tick + (self.bars - last.bar) * last.bar_ticks()
    }

    pub fn frame(&self, tick: u32, rate: u32) -> usize {
        let mut elapsed = 0u128;
        let mut start = 0;
        let mut tempo = self.tempo_us;
        for (at, change) in self.conductor().skip(1).take_while(|(at, _)| *at <= tick) {
            elapsed += u128::from(at - start) * u128::from(tempo);
            start = at;
            tempo = change.tempo_us;
        }
        elapsed += u128::from(tick - start) * u128::from(tempo);
        let den = u128::from(PPQ) * 1_000_000;
        ((elapsed * u128::from(rate) + den / 2) / den) as usize
    }

    /// Apply a chosen duration policy to pitched notes. Preserve their onset positions.
    pub fn set_gates(&mut self, fixed: Option<u32>, quantum: Option<u32>) -> Result<()> {
        self.validate()?;
        require(
            !(fixed.is_some() && quantum.is_some()) && fixed != Some(0) && quantum != Some(0),
            "choose a positive fixed gate or a positive gate quantum",
        )?;
        let total = self.total_ticks();
        for track in self
            .tracks
            .iter_mut()
            .filter(|t| !t.instrument.kind.percussion())
        {
            for note in &mut track.notes {
                let length = if let Some(grid) = quantum {
                    let grid = u64::from(grid);
                    ((u64::from(note.duration) + grid / 2) / grid).max(1) * grid
                } else {
                    u64::from(fixed.unwrap_or(note.duration))
                };
                note.duration = length.min(u64::from(total - note.tick)) as u32;
            }
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<()> {
        require(
            (self.schema == 2
                || (self.schema == SCHEMA
                    && self.timing.is_empty()
                    && !self.master_glue
                    && self.room.is_none()))
                && (1..=256).contains(&self.bars),
            "invalid score schema or bar count",
        )?;
        if let Some(room) = self.room {
            room.validate()?;
        }
        let valid_clock = |tempo, meter: [u8; 2]| {
            (250_000..=1_500_000).contains(&tempo)
                && (1..=12).contains(&meter[0])
                && matches!(meter[1], 2 | 4 | 8 | 16)
        };
        require(
            valid_clock(self.tempo_us, self.meter),
            "invalid initial tempo or meter",
        )?;
        let mut previous = 0;
        for point in &self.timing {
            require(
                point.bar > previous
                    && point.bar < self.bars
                    && valid_clock(point.tempo_us, point.meter),
                "timing changes must be valid and strictly increasing inside the score",
            )?;
            previous = point.bar;
        }
        let total_ticks = self.total_ticks();
        self.genre.validate()?;
        require(
            unit(self.creativity) && self.root_midi < 128 && self.motif.len() <= 128,
            "invalid score priors",
        )?;
        let mut next_bar = 0;
        for segment in &self.sections {
            require(
                segment.start_bar == next_bar && (1..=self.bars - next_bar).contains(&segment.bars),
                "invalid section partition",
            )?;
            next_bar += segment.bars;
        }
        require(next_bar == self.bars, "sections must cover the score")?;
        let mut next_phrase = 0;
        for phrase in &self.phrases {
            require(
                phrase.start_bar == next_phrase
                    && (1..=self.bars - next_phrase).contains(&phrase.bars)
                    && !phrase.motif.is_empty()
                    && !phrase.transform.is_empty(),
                "invalid phrase partition",
            )?;
            next_phrase += phrase.bars;
        }
        require(
            self.phrases.is_empty() || next_phrase == self.bars,
            "phrases must cover the score when present",
        )?;
        let mut next_tick = 0;
        for chord in &self.harmony {
            require(
                chord.tick == next_tick
                    && (1..=total_ticks - next_tick).contains(&chord.duration)
                    && chord.root < 128
                    && chord.voicing.iter().all(|&pitch| pitch < 128),
                "invalid harmonic timeline",
            )?;
            next_tick += chord.duration;
        }
        require(
            self.harmony.is_empty() || next_tick == total_ticks,
            "harmony must cover the score when present",
        )?;
        require(
            (1..=32).contains(&self.tracks.len()),
            "render needs 1..=32 tracks",
        )?;
        let mut names = HashSet::new();
        let mut notes = 0;
        for track in &self.tracks {
            require(
                !track.name.is_empty()
                    && track.name.len() <= 40
                    && track
                        .name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    && names.insert(track.name.to_ascii_lowercase()),
                "invalid or duplicate track name",
            )?;
            track.instrument.validate()?;
            require(
                track.program < 128
                    && unit(track.gain)
                    && track.pan.abs() <= 1.0
                    && unit(track.space)
                    && unit(track.duck)
                    && unit(track.reverb)
                    && unit(track.drive)
                    && unit(track.chorus)
                    && unit(track.delay)
                    && (track.hpf_hz == 0.0
                        || (track.hpf_hz.is_finite() && (20.0..=2000.0).contains(&track.hpf_hz)))
                    && unit(track.air),
                "invalid track mixer settings",
            )?;
            require(
                self.schema == 2
                    || (track.reverb == 0.0
                        && track.drive == 0.0
                        && track.chorus == 0.0
                        && track.delay == 0.0
                        && track.hpf_hz == 0.0
                        && track.air == 0.0
                        && track.automation.is_empty()),
                "schema 1 tracks cannot use reverb, drive, studio effects, or automation",
            )?;
            require(
                track.automation.len() <= 4096,
                "track exceeds 4096 automation points",
            )?;
            let mut auto_tick = 0;
            let mut target_tick: [Option<u32>; 3] = [None; 3];
            for point in &track.automation {
                let slot = match point.target {
                    ControlTarget::Tone => 0,
                    ControlTarget::Motion => 1,
                    ControlTarget::Gain => 2,
                };
                require(
                    (auto_tick..=total_ticks).contains(&point.tick)
                        && target_tick[slot].is_none_or(|prev| point.tick > prev)
                        && unit(point.value),
                    "invalid, unsorted or out-of-bounds automation point",
                )?;
                auto_tick = point.tick;
                target_tick[slot] = Some(point.tick);
            }
            notes += track.notes.len();
            require(notes <= 100_000, "score exceeds 100000 notes")?;
            let mut prior_tick = 0;
            for note in &track.notes {
                require(
                    (prior_tick..total_ticks).contains(&note.tick)
                        && (1..=total_ticks - note.tick).contains(&note.duration)
                        && note.pitch.midi < 128
                        && (-1200..=1200).contains(&note.pitch.cents)
                        && (-2400..=2400).contains(&note.glide_cents)
                        && note.glide_ms <= 5000
                        && (self.schema == 2 || (note.glide_cents == 0 && note.glide_ms == 0))
                        && (1..=127).contains(&note.velocity),
                    "invalid, unsorted or out-of-bounds note",
                )?;
                prior_tick = note.tick;
            }
        }
        Ok(())
    }
}

pub fn unit(x: f32) -> bool {
    (0.0..=1.0).contains(&x)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Genre {
    pub schema: u32,
    pub name: String,
    pub bpm: f32,
    pub darkness: f32,
    pub density: f32,
    pub swing: f32,
    pub tension: f32,
    pub drive: f32,
    pub space: f32,
    pub motif: f32,
}

impl Genre {
    pub fn validate(&self) -> Result<()> {
        require(
            self.schema == SCHEMA
                && !self.name.is_empty()
                && self.name.len() <= 1024
                && (40.0..=240.0).contains(&self.bpm)
                && [
                    self.darkness,
                    self.density,
                    self.swing,
                    self.tension,
                    self.drive,
                    self.space,
                    self.motif,
                ]
                .into_iter()
                .all(unit),
            "invalid genre profile",
        )
    }
}

const GENRES: &[(&str, &str)] = &[
    (
        "ambient",
        include_str!("../../../presets/genres/ambient.json"),
    ),
    (
        "cinematic",
        include_str!("../../../presets/genres/cinematic.json"),
    ),
    (
        "hyperpop",
        include_str!("../../../presets/genres/hyperpop.json"),
    ),
    (
        "industrial",
        include_str!("../../../presets/genres/industrial.json"),
    ),
    (
        "progressive",
        include_str!("../../../presets/genres/progressive.json"),
    ),
];

pub fn genre_names() -> impl Iterator<Item = &'static str> {
    GENRES.iter().map(|(id, _)| *id)
}

pub fn blend(spec: &str, directory: Option<&Path>) -> Result<Genre> {
    require(
        !spec.is_empty() && spec.len() <= 1024,
        "invalid genre blend",
    )?;
    let mut weighted = [0.0f64; 8];
    let mut total = 0.0;
    for term in spec.split(',') {
        let (id, weight) = term.split_once(':').unwrap_or((term, "1"));
        require(
            !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
            "invalid genre id",
        )?;
        let weight = weight.parse::<f64>()?;
        require(
            (0.0..=100.0).contains(&weight),
            "genre weights must be finite in 0..=100",
        )?;
        let profile: Genre = if let Some(dir) = directory {
            load_json(&dir.join(format!("{id}.json")))?
        } else {
            let source = GENRES
                .iter()
                .find(|(name, _)| *name == id)
                .ok_or_else(|| format!("unknown genre {id}"))?
                .1;
            serde_json::from_str(source)?
        };
        profile.validate()?;
        total += weight;
        for (sum, field) in weighted.iter_mut().zip([
            profile.bpm,
            profile.darkness,
            profile.density,
            profile.swing,
            profile.tension,
            profile.drive,
            profile.space,
            profile.motif,
        ]) {
            *sum += weight * f64::from(field);
        }
    }
    require(total > 0.0, "genre weights must have a positive sum")?;
    let [bpm, darkness, density, swing, tension, drive, space, motif] =
        weighted.map(|x| (x / total) as f32);
    Ok(Genre {
        schema: SCHEMA,
        name: spec.into(),
        bpm,
        darkness,
        density,
        swing,
        tension,
        drive,
        space,
        motif,
    })
}

pub struct ComposeOptions {
    pub seed: u64,
    pub bars: u32,
    pub genre: Genre,
    pub creativity: f32,
    pub root: Option<u8>,
}

pub trait Composer {
    fn compose(&self, options: ComposeOptions) -> Result<Score>;
}
pub struct PhraseSearch;

/// Genesis phrase search with independent gate articulation and ties for common pad tones.
pub struct ExpressivePhrase;
impl Composer for ExpressivePhrase {
    fn compose(&self, options: ComposeOptions) -> Result<Score> {
        let mut score = PhraseSearch.compose(options)?;
        let end = score.total_ticks();
        for (index, track) in score.tracks.iter_mut().enumerate() {
            if track.instrument.kind.percussion() {
                continue;
            }
            let mut rng = Rng::new(derive(score.seed, &[0x47415445, index as u64]));
            let mut played: Vec<Note> = Vec::with_capacity(track.notes.len());
            let mut latest = [None::<usize>; 128];
            for mut note in track.notes.drain(..) {
                let previous = &mut latest[note.pitch.midi as usize];
                let nominal_end = note.tick + note.duration;
                if track.instrument.kind == Kind::Additive {
                    if let Some(idx) = *previous {
                        let last = &mut played[idx];
                        let gap = note.tick.saturating_sub(last.tick + last.duration);
                        if gap <= PPQ / 2 && rng.unit() < 0.72 {
                            last.duration = nominal_end - last.tick;
                            continue;
                        }
                    }
                }
                let scale = 0.82 + 0.28 * rng.unit();
                note.duration =
                    ((note.duration as f32 * scale).round() as u32).clamp(1, end - note.tick);
                *previous = Some(played.len());
                played.push(note);
            }
            track.notes = played;
        }
        Ok(score)
    }
}

const FORM: &[SectionKind] = &[
    SectionKind::Intro,
    SectionKind::Theme,
    SectionKind::Build,
    SectionKind::Peak,
    SectionKind::Break,
    SectionKind::Return,
    SectionKind::Coda,
];

fn sections(bars: u32) -> Vec<Section> {
    let shape: &[(u32, SectionKind)] = match bars {
        1..=3 => &[(100, SectionKind::Theme)],
        4..=7 => &[
            (50, SectionKind::Theme),
            (25, SectionKind::Break),
            (25, SectionKind::Return),
        ],
        _ => &[
            (12, FORM[0]),
            (14, FORM[1]),
            (13, FORM[2]),
            (16, FORM[3]),
            (15, FORM[4]),
            (22, FORM[5]),
            (8, FORM[6]),
        ],
    };
    let mut start = 0;
    let mut boundary = 0;
    shape
        .iter()
        .map(|&(weight, kind)| {
            boundary += weight;
            let end = ((bars * boundary + 50) / 100).clamp(
                start + 1,
                bars - shape
                    .iter()
                    .skip_while(|(_, candidate)| *candidate != kind)
                    .skip(1)
                    .count() as u32,
            );
            let section = Section {
                start_bar: start,
                bars: end - start,
                kind,
            };
            start = end;
            section
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Chord {
    offset: u8,
    intervals: [u8; 4],
    label: &'static str,
}
const MINOR: [Chord; 7] = [
    Chord {
        offset: 0,
        intervals: [0, 3, 7, 14],
        label: "i(add9)",
    },
    Chord {
        offset: 8,
        intervals: [0, 4, 7, 11],
        label: "VImaj7",
    },
    Chord {
        offset: 3,
        intervals: [0, 4, 7, 11],
        label: "IIImaj7",
    },
    Chord {
        offset: 10,
        intervals: [0, 4, 7, 14],
        label: "VII(add9)",
    },
    Chord {
        offset: 5,
        intervals: [0, 3, 7, 10],
        label: "iv7",
    },
    Chord {
        offset: 7,
        intervals: [0, 4, 7, 10],
        label: "V7",
    },
    Chord {
        offset: 1,
        intervals: [0, 4, 7, 11],
        label: "bIImaj7",
    },
];
const MAJOR: [Chord; 7] = [
    Chord {
        offset: 0,
        intervals: [0, 4, 7, 14],
        label: "I(add9)",
    },
    Chord {
        offset: 9,
        intervals: [0, 3, 7, 10],
        label: "vi7",
    },
    Chord {
        offset: 4,
        intervals: [0, 3, 7, 10],
        label: "iii7",
    },
    Chord {
        offset: 5,
        intervals: [0, 4, 7, 11],
        label: "IVmaj7",
    },
    Chord {
        offset: 5,
        intervals: [0, 3, 7, 14],
        label: "iv(add9)",
    },
    Chord {
        offset: 7,
        intervals: [0, 4, 7, 10],
        label: "V7",
    },
    Chord {
        offset: 8,
        intervals: [0, 4, 7, 11],
        label: "bVImaj7",
    },
];

fn voice(root: u8, chord: Chord, previous: [u8; 4]) -> [u8; 4] {
    let pcs = chord.intervals.map(|i| (root + i) % 12);
    let mut best = (i32::MAX, previous);
    for bass in 48u8..=62 {
        let Some(inversion) = pcs.iter().position(|pc| *pc == bass % 12) else {
            continue;
        };
        let mut v = [bass; 4];
        let mut sorted = pcs.map(|pc| (pc + 12 - bass % 12) % 12);
        sorted.sort_unstable();
        for i in 1..4 {
            v[i] = bass + sorted[i];
        }
        // Also evaluate an open voicing that moves the second-lowest tone up an octave.
        let open = [v[0], v[2], v[3], v[1] + 12];
        for candidate in [v, open] {
            let movement: i32 = candidate
                .iter()
                .zip(previous)
                .map(|(&a, b)| i32::from(a.abs_diff(b)))
                .sum();
            let cost =
                movement * 3 + i32::from(candidate[0].abs_diff(55)) + i32::from(inversion != 0);
            if cost < best.0 {
                best = (cost, candidate);
            }
        }
    }
    best.1
}

fn energy(kind: SectionKind) -> f32 {
    match kind {
        SectionKind::Intro => 0.27,
        SectionKind::Theme => 0.64,
        SectionKind::Build => 0.78,
        SectionKind::Peak => 0.98,
        SectionKind::Break => 0.22,
        SectionKind::Return => 1.0,
        SectionKind::Coda => 0.38,
    }
}

#[derive(Clone, Copy)]
struct Slot {
    tick: u32,
    duration: u32,
    target: i16,
}

#[derive(Clone)]
struct Candidate {
    cost: f32,
    notes: [u8; 24],
    last: u8,
    direction: i8,
}

struct MelodyContext<'a> {
    root: u8,
    minor: bool,
    chords: &'a [Harmony],
    creativity: f32,
    motif_weight: f32,
}

fn search(
    slots: &[Slot],
    context: &MelodyContext<'_>,
    initial: u8,
    final_phrase: bool,
    rng: &mut Rng,
) -> Vec<u8> {
    let scale = if context.minor {
        [0, 2, 3, 5, 7, 8, 10]
    } else {
        [0, 2, 4, 5, 7, 9, 11]
    };
    let mut beam = vec![Candidate {
        cost: 0.0,
        notes: [0; 24],
        last: initial,
        direction: 0,
    }];
    for (i, slot) in slots.iter().enumerate() {
        let chord = &context.chords[context.chords.partition_point(|c| c.tick <= slot.tick) - 1];
        let strong = slot.tick % (2 * PPQ) < 100 || slot.duration >= PPQ;
        let cadential = final_phrase && i + 1 == slots.len();
        let mut next = Vec::with_capacity(256);
        for mut state in beam.drain(..) {
            for pitch in context.root + 7..=context.root + 29 {
                let pc = (pitch + 12 - context.root) % 12;
                let chord_tone = chord.voicing.iter().any(|note| note % 12 == pitch % 12);
                if cadential && pc != 0 {
                    continue;
                }
                let step = pitch as i16 - state.last as i16;
                let direction = step.signum() as i8;
                let previous_step = if i >= 2 {
                    state.last as i16 - state.notes[i - 2] as i16
                } else {
                    0
                };
                let oblige = previous_step.abs() > 5 && direction == state.direction;
                let dissonance = if chord_tone {
                    0.0
                } else if strong {
                    3.1
                } else {
                    0.40
                };
                let chromatic = if scale.contains(&pc) || chord_tone {
                    0.0
                } else {
                    4.0 - 2.9 * context.creativity
                };
                let profile = 0.25 + 0.54 * context.motif_weight;
                let cost = state.cost
                    + dissonance
                    + chromatic
                    + (step.abs() as f32 - 4.0).max(0.0) * 0.25
                    + if oblige { 1.15 } else { 0.0 }
                    + if step == 0 { 0.38 } else { 0.0 }
                    + (pitch as i16 - slot.target).abs() as f32 * profile
                    + rng.unit() * (0.12 + 0.75 * context.creativity);
                state.notes[i] = pitch;
                next.push(Candidate {
                    cost,
                    notes: state.notes,
                    last: pitch,
                    direction,
                });
            }
        }
        next.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        next.truncate(10);
        beam = next;
    }
    beam[0].notes[..slots.len()].to_vec()
}

fn track(name: &str, kind: Kind, program: u8, gain: f32, pan: f32, space: f32, duck: f32) -> Track {
    Track {
        name: name.into(),
        program,
        instrument: Instrument::preset(kind),
        gain,
        pan,
        space,
        duck,
        reverb: 0.0,
        drive: 0.0,
        chorus: 0.0,
        delay: 0.0,
        hpf_hz: 0.0,
        air: 0.0,
        automation: Vec::new(),
        notes: Vec::new(),
    }
}

fn put(track: &mut Track, tick: u32, duration: u32, midi: u8, velocity: f32) {
    put_glide(track, tick, duration, midi, velocity, 0, 0);
}

fn put_glide(
    track: &mut Track,
    tick: u32,
    duration: u32,
    midi: u8,
    velocity: f32,
    glide_cents: i16,
    glide_ms: u16,
) {
    track.notes.push(Note {
        tick,
        duration,
        pitch: Pitch { midi, cents: 0 },
        velocity: velocity.round().clamp(1.0, 127.0) as u8,
        glide_cents,
        glide_ms,
    });
}

impl Composer for PhraseSearch {
    fn compose(&self, o: ComposeOptions) -> Result<Score> {
        require(
            (1..=256).contains(&o.bars) && unit(o.creativity),
            "expected 1..=256 bars and creativity in 0..=1",
        )?;
        o.genre.validate()?;
        let g = &o.genre;
        let mut harmony_rng = Rng::new(derive(o.seed, &[1]));
        let root = o
            .root
            .unwrap_or([48, 50, 51, 53, 55, 57][harmony_rng.index(6)]);
        require(
            (36..=69).contains(&root),
            "composer tonic must be MIDI 36..=69",
        )?;
        let minor = harmony_rng.unit() < 0.13 + g.darkness * 0.81;
        let palette = if minor { &MINOR } else { &MAJOR };
        let sections = sections(o.bars);
        let form: Vec<_> = sections
            .iter()
            .flat_map(|s| std::iter::repeat_n(s.kind, s.bars as usize))
            .collect();
        let home = [[0, 1, 2, 3], [0, 3, 1, 4], [0, 2, 3, 1], [0, 4, 1, 5]][harmony_rng.index(4)];
        let mut harmony = Vec::new();
        let mut prev = [53, 59, 62, 67];
        let mut active = 0;
        for bar in 0..o.bars {
            let kind = form[bar as usize];
            let cadence = bar + 2 >= o.bars;
            let refresh = bar == 0
                || bar % 2 == 0
                || cadence
                || form[bar as usize - 1] != kind
                || kind == SectionKind::Build
                || (kind != SectionKind::Intro && harmony_rng.unit() < 0.35 * g.tension);
            if refresh {
                active = if bar + 1 == o.bars {
                    0
                } else if bar + 2 == o.bars {
                    5
                } else {
                    match kind {
                        SectionKind::Break => [1, 4, 6, 5][(bar % 4) as usize],
                        SectionKind::Build => [4, 1, 6, 5][(bar % 4) as usize],
                        _ => home[((bar / if o.bars < 12 { 1 } else { 2 }) % 4) as usize],
                    }
                };
                if active == 6 && harmony_rng.unit() > (0.2 + g.tension * o.creativity) {
                    active = 4;
                }
            }
            let chord = palette[active];
            prev = voice((root + chord.offset) % 12, chord, prev);
            harmony.push(Harmony {
                tick: bar * BAR,
                duration: BAR,
                root: root + chord.offset,
                function: chord.label.into(),
                voicing: prev,
            });
        }

        let mut tracks = vec![
            track(
                "lead",
                Kind::Neural,
                81,
                0.28,
                0.03,
                g.space * 0.60,
                g.drive * 0.33,
            ),
            track(
                "pad",
                Kind::Additive,
                89,
                0.30,
                -0.08,
                g.space * 0.77,
                g.drive * 0.54,
            ),
            track("bass", Kind::Bass, 38, 0.40, 0.0, 0.0, g.drive * 0.64),
            track(
                "pluck",
                Kind::Waveguide,
                12,
                0.24,
                0.37,
                g.space * 0.85,
                g.drive * 0.38,
            ),
            track(
                "bell",
                Kind::Modal,
                9,
                0.21,
                -0.38,
                g.space * 0.87,
                g.drive * 0.42,
            ),
            track("kick", Kind::Kick, 0, 0.42, 0.0, 0.0, 0.0),
            track("snare", Kind::Snare, 0, 0.24, 0.08, g.space * 0.18, 0.0),
            track("hat", Kind::Hat, 0, 0.16, -0.29, g.space * 0.18, 0.0),
            track("swell", Kind::Swell, 99, 0.20, 0.09, g.space * 0.72, 0.0),
        ];
        tracks[2].instrument.tone = 0.28 + g.drive * 0.55;
        tracks[0].instrument.motion = 0.24 + g.tension * 0.60;

        let context = MelodyContext {
            root,
            minor,
            chords: &harmony,
            creativity: o.creativity,
            motif_weight: g.motif,
        };
        let hook = [[0, 240, 540, 840], [120, 420, 600, 840], [0, 360, 660, 840]]
            [(derive(o.seed, &[9]) % 3) as usize];
        let contour = [0, 2, 5, 3, 1, 4, 2, -1];
        let mut identity: Vec<i16> = Vec::new();
        let mut phrases = Vec::new();
        let mut last = root + 17;
        for section in &sections {
            let end_bar = section.start_bar + section.bars;
            for start in (section.start_bar..end_bar).step_by(4) {
                let stop = (start + 4).min(end_bar);
                let mut rng = Rng::new(derive(o.seed, &[2, u64::from(start)]));
                let label = if identity.is_empty() {
                    "statement"
                } else {
                    match section.kind {
                        SectionKind::Break => "inversion",
                        SectionKind::Build => "sequence",
                        SectionKind::Return => "recapitulation",
                        SectionKind::Coda => "augmentation",
                        SectionKind::Intro => "fragment",
                        _ if start % 8 < 4 => "answer",
                        _ => "recurrence",
                    }
                };
                let mut slots = Vec::new();
                for bar in start..stop {
                    let offsets: &[u32] = if bar + 1 == o.bars {
                        &[0, 370, 555]
                    } else if label == "inversion" || label == "augmentation" {
                        &[180, 680]
                    } else if section.kind == SectionKind::Intro && bar % 2 != 0 {
                        &[240, 900]
                    } else {
                        &hook
                    };
                    let mut positions = Vec::new();
                    for (i, &offset) in offsets.iter().enumerate() {
                        if i == 3 && rng.unit() > 0.32 + g.density * 0.52 {
                            continue;
                        }
                        let swing = if i % 2 == 1 {
                            (g.swing * 95.0) as i32
                        } else {
                            0
                        };
                        let timing = (rng.signed() * 12.0) as i32;
                        positions.push(((offset as i32 + swing + timing).max(0) as u32) * 4);
                    }
                    for (i, &offset) in positions.iter().enumerate() {
                        let gap = positions.get(i + 1).copied().unwrap_or(BAR) - offset;
                        let len = ((gap as f32 * (0.64 + 0.22 * rng.unit())) as u32).max(24);
                        let j =
                            ((bar - start) as usize * 4 + i) % identity.len().max(contour.len());
                        let base = identity
                            .get(j)
                            .copied()
                            .unwrap_or(contour[j % contour.len()]);
                        let offset_key = match label {
                            "inversion" => -base - 1,
                            "sequence" => base + ((bar - start) * 2) as i16,
                            "answer" => base + if i > 1 { -3 } else { 1 },
                            "recapitulation" => base + 4,
                            _ => base,
                        };
                        slots.push(Slot {
                            tick: bar * BAR + offset,
                            duration: len,
                            target: i16::from(root) + 17 + offset_key,
                        });
                    }
                }
                let chosen = search(&slots, &context, last, stop == o.bars, &mut rng);
                if identity.is_empty() {
                    identity = chosen
                        .iter()
                        .map(|&m| i16::from(m) - i16::from(root) - 17)
                        .collect();
                }
                last = chosen.last().copied().unwrap_or(last);
                phrases.push(Phrase {
                    start_bar: start,
                    bars: stop - start,
                    motif: "A".into(),
                    transform: label.into(),
                });
                for (i, (s, pitch)) in slots.iter().zip(chosen).enumerate() {
                    put(
                        &mut tracks[0],
                        s.tick,
                        s.duration,
                        pitch,
                        56.0 + 35.0 * energy(section.kind) + rng.signed() * 8.0,
                    );
                    if section.kind == SectionKind::Return && i % 4 == 1 {
                        let tick = s.tick + PPQ / 3;
                        if tick + PPQ / 2 <= o.bars * BAR {
                            put(
                                &mut tracks[4],
                                tick,
                                PPQ / 2,
                                pitch + 12,
                                45.0 + 22.0 * g.space,
                            );
                        }
                    }
                }
            }
        }

        for (bar, chord) in harmony.iter().enumerate() {
            let kind = form[bar];
            let e = energy(kind);
            let tick = chord.tick;
            let bass = 33 + ((chord.root + 3) % 12);
            let mut rng = Rng::new(derive(o.seed, &[3, bar as u64]));
            for (i, &pitch) in chord.voicing.iter().enumerate() {
                if e > 0.4 || i != 2 {
                    put(
                        &mut tracks[1],
                        tick + i as u32 * 34,
                        BAR - 240,
                        pitch,
                        48.0 + e * 28.0 - i as f32 * 2.0,
                    );
                }
            }
            if e > 0.42 {
                let bass_offsets: &[(u32, u32, u8)] = if e > 0.85 {
                    &[
                        (0, 610, 0),
                        (PPQ + 240, 320, 0),
                        (2 * PPQ, 735, 0),
                        (3 * PPQ + 360, 320, 12),
                    ]
                } else {
                    &[(0, 1250, 0), (2 * PPQ + 240, 810, 0)]
                };
                for &(at, len, octave) in bass_offsets {
                    put(
                        &mut tracks[2],
                        tick + at,
                        len,
                        bass + octave,
                        76.0 + e * 29.0,
                    );
                }
            }
            if e > 0.45 && rng.unit() < 0.50 + g.density * 0.5 {
                for (i, at) in [PPQ * 3 / 4, PPQ * 7 / 4, PPQ * 13 / 4]
                    .into_iter()
                    .enumerate()
                {
                    put(
                        &mut tracks[3],
                        tick + at,
                        PPQ / 3,
                        chord.voicing[(bar + i * 2) % 4] + 12,
                        55.0 + rng.unit() * 24.0,
                    );
                }
            }
            if kind == SectionKind::Intro || kind == SectionKind::Break {
                put(
                    &mut tracks[4],
                    tick + PPQ * 3 / 2,
                    PPQ,
                    chord.voicing[(bar + 2) % 4] + 12,
                    59.0,
                );
            }
            let kit = e * (0.45 + g.drive * 0.55);
            if kit > 0.31 {
                put(&mut tracks[5], tick, PPQ / 4, 36, 91.0 + kit * 28.0);
                put(
                    &mut tracks[5],
                    tick + PPQ * 2,
                    PPQ / 4,
                    36,
                    86.0 + kit * 29.0,
                );
                if kit > 0.63 {
                    put(&mut tracks[5], tick + PPQ, PPQ / 4, 36, 100.0);
                    put(&mut tracks[5], tick + PPQ * 3, PPQ / 4, 36, 103.0);
                }
                for beat in [1, 3] {
                    put(
                        &mut tracks[6],
                        tick + PPQ * beat + 13,
                        PPQ / 4,
                        38,
                        60.0 + 47.0 * kit,
                    );
                }
                for step in 0..8 {
                    if step % 2 == 1 || rng.unit() < kit * g.density * 0.8 {
                        let swing = if step % 2 == 1 {
                            (g.swing * 100.0) as u32
                        } else {
                            0
                        };
                        put(
                            &mut tracks[7],
                            tick + step * PPQ / 2 + swing,
                            PPQ / 8,
                            42,
                            42.0 + kit * 27.0 + rng.unit() * 16.0,
                        );
                    }
                }
            }
            if kind == SectionKind::Build && form.get(bar + 1) != Some(&SectionKind::Build) {
                put(&mut tracks[8], tick, BAR - 8, chord.root, 114.0);
            }
        }
        for t in &mut tracks {
            t.notes.sort_by_key(|n| n.tick);
        }
        let score = Score {
            schema: SCHEMA,
            seed: o.seed,
            bars: o.bars,
            tempo_us: (60_000_000.0 / g.bpm).round() as u32,
            meter: [4, 4],
            timing: vec![],
            genre: o.genre,
            creativity: o.creativity,
            root_midi: root,
            motif: identity,
            phrases,
            sections,
            harmony,
            master_glue: false,
            room: None,
            tracks,
        };
        score.validate()?;
        Ok(score)
    }
}
