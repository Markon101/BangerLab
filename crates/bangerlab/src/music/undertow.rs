//! Slow, event-driven form. A held melody can change the chord underneath
//! it. The resulting friction affects when the rhythm section enters next.
use super::*;
use ControlTarget::{Gain, Motion, Tone};
use SectionKind::*;

#[derive(Clone, Copy)]
pub struct Undertow {
    pub coupling: f32,
    pub sustain: f32,
}

impl Default for Undertow {
    fn default() -> Self {
        Self {
            coupling: 0.85,
            sustain: 0.82,
        }
    }
}

impl Composer for Undertow {
    fn compose(&self, options: ComposeOptions) -> Result<Score> {
        self.plan(options).map(|(s, _)| s)
    }
}

#[derive(Serialize)]
pub struct Decision {
    bar: u32,
    section: SectionKind,
    chord: &'static str,
    held_midi: Option<u8>,
    remembered_midi: Option<u8>,
    withheld: bool,
    friction: f32,
    lead_rest: f32,
    pressure_in: f32,
    fatigue_in: f32,
    bass: bool,
    kicks: usize,
    cell: Option<&'static str>,
}

// Open upper voicings, relative to a minor tonic. The bass is separate.
struct Color(&'static str, i16, [i16; 4]);
const COLORS: [Color; 8] = [
    Color("i9", 0, [3, 7, 10, 14]),
    Color("VImaj9", -4, [0, 3, 7, 10]),
    Color("IIImaj9", 3, [3, 7, 14, 17]),
    Color("VIIsus2", -2, [0, 5, 10, 12]),
    Color("iv7", 5, [3, 8, 12, 15]),
    Color("v7", -5, [2, 5, 7, 10]),
    Color("V7", -5, [2, 5, 7, 11]),
    Color("IVadd9", 5, [0, 5, 9, 14]),
];

fn pitch(base: u8, delta: i16) -> u8 {
    (base as i16 + delta) as u8
}

fn friction(note: u8, base: u8, color: usize) -> f32 {
    let Color(_, root, tones) = COLORS[color];
    let dist = |pc: i16| (note as i16 - base as i16 - pc).rem_euclid(12);
    if dist(root) == 0 || tones.iter().any(|&t| dist(t) == 0) {
        return 0.0;
    }
    if matches!(dist(root), 1 | 6 | 11) {
        1.0
    } else {
        0.58
    }
}

fn chord(
    rng: &mut Rng,
    last: usize,
    base: u8,
    held: Option<u8>,
    want: f32,
    o: &ComposeOptions,
    coupling: f32,
) -> usize {
    let mut best = f32::NEG_INFINITY;
    let mut choice = 0;
    for (k, Color(_, root, tones)) in COLORS.iter().enumerate() {
        let jitter = rng.unit();
        if k == last {
            continue;
        }
        let motion = tones
            .iter()
            .zip(COLORS[last].2)
            .map(|(a, b)| (a - b).abs())
            .sum::<i16>() as f32;
        let arrival = if last == 6 && k == 0 { 1.5 } else { 0. };
        let pull = held.map_or(0., |n| coupling * (2. * want - 1.) * friction(n, base, k));
        let bass = if (*root - COLORS[last].1).abs() >= 3 {
            0.15
        } else {
            0.
        };
        let borrowed = if k >= 6 {
            0.74 - 0.64 * o.creativity
        } else {
            0.
        };
        let score = 1.25 * jitter + arrival + pull + bass - 0.045 * motion - borrowed;
        if score > best {
            best = score;
            choice = k
        }
    }
    choice
}

// No prescribed bar partition. Percussion tires as it plays. While it
// rests, a suspension can postpone the next entrance.
#[derive(Default)]
struct Band {
    pressure: f32,
    fatigue: f32,
    playing: bool,
    age: u32,
    arrivals: u32,
    withheld: bool,
}

impl Band {
    fn section(&self, ending: bool) -> SectionKind {
        if ending {
            Coda
        } else if self.playing {
            if self.arrivals == 1 {
                Peak
            } else {
                Return
            }
        } else if self.withheld || self.pressure >= 0.45 {
            Build
        } else if self.arrivals > 0 {
            Break
        } else if self.age < 2 {
            Intro
        } else {
            Theme
        }
    }

    fn advance(&mut self, friction: f32, rest: f32, kicks: usize, coupling: f32, drive: f32) {
        self.age += 1;
        let rub = 0.30 + coupling * (friction - 0.30);
        if self.playing {
            self.pressure = (0.68 * self.pressure - 0.06 + 0.10 * rub).max(0.);
            self.fatigue += 0.045 + 0.026 * kicks as f32 + 0.185 * rub;
            if self.age >= 4 && self.fatigue >= 1.0 {
                self.playing = false;
                self.age = 0;
            }
        } else {
            self.fatigue = (self.fatigue - 0.25).max(0.);
            // After the first groove, a missing lead builds up a demand for
            // rhythm too. Silence must not trap the song in a long breakdown.
            let silence = if self.arrivals > 0 {
                0.135 * coupling * rest
            } else {
                0.
            };
            self.pressure =
                (0.96 * self.pressure + 0.063 + 0.04 * drive + 0.32 * rub + silence).min(1.);
            if self.age >= 3 && self.pressure >= 0.82 {
                if !self.withheld && coupling * friction > 0.23 {
                    self.withheld = true;
                } else {
                    self.playing = true;
                    self.age = 0;
                    self.arrivals += 1;
                    self.withheld = false;
                }
            }
        }
    }
}

fn lane(track: &mut Track, tick: u32, target: ControlTarget, value: f32) {
    track.automation.push(ControlPoint {
        tick,
        target,
        value,
    });
}

fn voice(
    name: &str,
    kind: Kind,
    program: u8,
    level: f32,
    pan: f32,
    attack: f32,
    release: f32,
    send: f32,
) -> Track {
    let mut t = track(name, kind, program, level, pan, 0., 0.);
    t.instrument.attack_s = attack;
    t.instrument.release_s = release;
    t.reverb = send;
    t
}

fn motif(rng: &mut Rng) -> [i16; 4] {
    // A small inflection, a leap and an open landing, or their reflection.
    let scale = [0, 2, 3, 5, 7, 8, 10, 12, 14, 15, 17, 19, 20, 22, 24];
    let i = 6 + rng.index(4);
    let reach = 2 + rng.index(3);
    if rng.unit() < 0.56 {
        [scale[i], scale[i - 1], scale[i + reach], scale[i + 1]]
    } else {
        [scale[i], scale[i + 1], scale[i - reach], scale[i - 1]]
    }
}

struct Cell {
    figure: [i16; 4],
    next: u32,
    count: u32,
    end: u32,
}

impl Cell {
    fn sing(
        &mut self,
        lead: &mut Track,
        echo: &mut Track,
        bar: u32,
        base: u8,
        band: &Band,
        rng: &mut Rng,
        sustain: f32,
        creativity: f32,
    ) -> Option<&'static str> {
        if bar < self.next {
            return None;
        }
        let start = bar * BAR;
        let roll = rng.unit();
        let pickup = [0, 540, 1200, 1620][rng.index(4)];
        let shift = if band.playing { 0 } else { pickup };
        let mut shape = self.figure;
        let bare = band.arrivals > 0 && !band.playing && band.age < 4;
        let change = if bare {
            // During a break the distant voice takes only the last two notes.
            "fragment"
        } else if self.count == 0 || (band.playing && band.age <= 1) {
            "call"
        } else if roll < creativity * 0.37 {
            shape[1] = shape[0] + (shape[0] - shape[1]);
            shape[2] = shape[0] + (shape[0] - shape[2]).clamp(-5, 5);
            shape[3] = shape[0];
            "reflection"
        } else if roll < 0.68 {
            shape[2] = shape[3];
            shape[3] = [7, 10, 12, 15][rng.index(4)];
            "answer"
        } else {
            "recall"
        };
        // Refrain durations are independent of the harmonic clock.
        let onset = start + shift;
        let turns = match change {
            "fragment" => [0, 480, 810, 2570],
            "answer" => [0, 360, 2120, 2610],
            "reflection" => [0, 1680, 1900, 2400],
            _ if band.playing && band.arrivals > 1 => [0, 415, 720, 2340],
            _ if band.playing => [0, 690, 1440, 3120],
            _ => [0, 1080, 1740, 3720],
        };
        let hold = (PPQ as f32 * (1.0 + sustain * (3.2 + 2.8 * rng.unit()))) as u32;
        let mut prev = None;
        for (i, step) in shape.into_iter().enumerate() {
            if bare && i < 2 {
                continue;
            }
            let at = onset + turns[i];
            if at >= self.end {
                break;
            }
            let length = if i == 3 {
                hold
            } else {
                turns[i + 1] - turns[i] - [96, 38, 140][i]
            };
            let midi = pitch(base, step);
            let bend = prev.map_or(-29, |n: i16| ((n - step) * 100).clamp(-320, 320));
            put_glide(
                if bare { echo } else { lead },
                at,
                length.min(self.end - at),
                midi,
                [91., 76., 106., 97.][i],
                bend,
                if i == 2 { 82 } else { 45 },
            );
            prev = Some(step);
            if !bare && i == 3 && at + 360 < self.end {
                let time = at + 360;
                put_glide(
                    echo,
                    time,
                    (length + 480).min(self.end - time),
                    midi + 12,
                    72.,
                    -52,
                    250,
                );
            }
        }
        self.next = (onset + turns[3] + hold + 360).div_ceil(BAR) + u32::from(rng.unit() < 0.26);
        self.count += 1;
        Some(change)
    }
}

fn drums(rng: &mut Rng, at: u32, band: &Band, tracks: &mut [Track]) -> usize {
    let [kick, clap, hat] = tracks else {
        unreachable!()
    };
    let active = band.playing;
    let mut hits = 0;
    if active {
        let pattern = match (band.age + rng.index(3) as u32) % 3 {
            0 => [0, 1440, 2640],
            1 => [0, 1200, 2880],
            _ => [0, 1680, 3120],
        };
        for t in pattern {
            if t > 0 && rng.unit() < 0.24 {
                continue;
            }
            let tick = if t == 0 {
                at
            } else {
                at + t - 10 + rng.index(26) as u32
            };
            put(kick, tick, 192, 36, if t == 0 { 120. } else { 101. });
            hits += 1;
        }
        if band.arrivals > 1 && band.fatigue < 0.66 {
            for pos in [973, 2886] {
                put(clap, at + pos, 153, 38, 93.)
            }
        } else {
            put(clap, at + 1937, 186, 38, 109.);
        }
        if rng.unit() < 0.31 {
            put(clap, at + 3320, 105, 38, 43.)
        }
    }
    if active || (band.pressure > 0.42 && !band.withheld) {
        for t in [480, 960, 1504, 2400, 2880, 3424, 3600] {
            if rng.unit() < if active { 0.63 } else { 0.18 } {
                put(
                    hat,
                    at + t - 12 + rng.index(26) as u32,
                    74,
                    42,
                    39. + 40. * rng.unit(),
                )
            }
        }
    }
    hits
}

impl Undertow {
    pub fn plan(&self, o: ComposeOptions) -> Result<(Score, Vec<Decision>)> {
        require(
            (1..=256).contains(&o.bars)
                && unit(o.creativity)
                && unit(self.coupling)
                && unit(self.sustain),
            "invalid undertow length, creativity, coupling or sustain",
        )?;
        o.genre.validate()?;
        let stream = |key| Rng::new(derive(o.seed, &[0x554e444552544f57, key]));
        let mut form = stream(0x464f524d);
        let mut thread_rng = stream(0x544945);
        let mut tune = stream(0x4d454c4f4459);
        let mut beat = stream(0x4452554d);
        let mut bass = stream(0x42415353);
        let root = o.root.unwrap_or([45, 47, 48, 50, 52, 53][form.index(6)]);
        require(
            (36..=69).contains(&root),
            "undertow tonic must be MIDI 36..69",
        )?;
        let base = 45 + (root as i16 - 45).rem_euclid(12) as u8;
        let end = o.bars * BAR;
        let hook = motif(&mut tune);
        let mut cell = Cell {
            figure: hook,
            next: 0,
            count: 0,
            end,
        };
        let mut lead = voice("lead", Kind::AirChoir, 54, 0.42, 0., 0.047, 0.43, 0.16);
        lead.delay = 0.19;
        lead.hpf_hz = 135.;
        lead.air = 0.46;
        let mut echo = voice("veil", Kind::Additive, 89, 0.24, 0.19, 0.57, 1.85, 0.73);
        echo.chorus = 0.64;
        echo.hpf_hz = 315.;
        let mut pad = voice("body", Kind::AnalogBrass, 89, 0.32, -0.09, 0.36, 0.62, 0.29);
        pad.chorus = 0.42;
        pad.hpf_hz = 205.;
        pad.duck = 0.62;
        let mut tie = voice("thread", Kind::Additive, 89, 0.24, -0.20, 0.56, 1.26, 0.46);
        tie.hpf_hz = 140.;
        tie.chorus = 0.55;
        let mut low = voice("floor", Kind::Reese, 38, 0.48, 0., 0.026, 0.34, 0.);
        low.duck = 0.69;
        low.drive = 0.16;
        low.instrument.motion = 0.22;
        let mut keys = voice("felt", Kind::GrandPiano, 0, 0.37, 0.21, 0.003, 1.56, 0.52);
        keys.hpf_hz = 165.;
        let mut rhythm = [
            voice("kick", Kind::PunchKick, 0, 0.76, 0., 0.001, 0.33, 0.02),
            voice("clap", Kind::CrispSnare, 38, 0.62, 0.02, 0.001, 0.25, 0.28),
            voice("dust", Kind::Hat, 42, 0.21, -0.28, 0.001, 0.08, 0.20),
        ];
        let mut band = Band::default();
        let mut sections: Vec<Section> = Vec::new();
        let mut harmony: Vec<Harmony> = Vec::new();
        let mut decisions = Vec::new();
        let mut remembered = None;
        let mut color = 0;
        let mut due = 0;
        for bar in 0..o.bars {
            let at = bar * BAR;
            let final_bar = bar + 1 == o.bars;
            let coda = o.bars >= 8 && bar + 2 >= o.bars;
            let section = band.section(coda);
            if let Some(s) = sections.last_mut().filter(|s| s.kind == section) {
                s.bars += 1
            } else {
                sections.push(Section {
                    start_bar: bar,
                    bars: 1,
                    kind: section,
                })
            }
            let held = lead
                .notes
                .iter()
                .rev()
                .find(|n| n.tick < at && n.tick + n.duration > at)
                .map(|n| n.pitch.midi);
            let entry = band.playing && band.age == 0 && !coda;
            let mut changed = false;
            if bar >= due || entry || final_bar {
                let want = if entry || band.withheld || coda {
                    0.
                } else {
                    0.62 + 0.38 * band.pressure
                };
                let next = if bar == 0 || final_bar {
                    0
                } else {
                    // Give the outstanding note a second meaning on arrival.
                    let anchor = if entry { remembered.or(held) } else { held };
                    chord(&mut form, color, base, anchor, want, &o, self.coupling)
                };
                changed = harmony.is_empty() || next != color;
                color = next;
                due = bar
                    + if form.unit() < 0.4 + 0.35 * self.sustain {
                        2
                    } else {
                        1
                    };
            }
            let Color(label, offset, tones) = COLORS[color];
            let pitches = tones.map(|p| pitch(base, p));
            if changed {
                harmony.push(Harmony {
                    tick: at,
                    duration: BAR,
                    root: pitch(base, offset),
                    function: label.into(),
                    voicing: pitches,
                });
                // One voice ties a common tone across chords. Keep the bed
                // wide and leave a short breath before its next new onset.
                let shared = tie
                    .notes
                    .last_mut()
                    .filter(|n| pitches.contains(&n.pitch.midi));
                if let Some(n) = shared {
                    n.duration += BAR
                } else {
                    let inner = pitches[1 + thread_rng.index(2)];
                    put(&mut tie, at, BAR, inner, 79.);
                }
                let thread = tie.notes.last().unwrap().pitch.midi;
                for (j, n) in pitches.into_iter().enumerate() {
                    if n != thread {
                        let top = if !coda && band.playing && band.arrivals > 1 && j == 3 {
                            12
                        } else {
                            0
                        };
                        put(&mut pad, at, BAR - 126, n + top, 83. - j as f32 * 3.)
                    }
                }
                if !band.playing || coda {
                    for (i, p) in [pitches[0], pitches[2]].into_iter().enumerate() {
                        put(
                            &mut keys,
                            at + 43 * i as u32,
                            BAR - 170,
                            p,
                            78. - 8. * i as f32,
                        )
                    }
                }
            } else {
                harmony.last_mut().unwrap().duration += BAR;
                tie.notes.last_mut().unwrap().duration += BAR;
                for n in pad.notes.iter_mut().rev().take(3) {
                    n.duration += BAR
                }
            }
            // A note that rubbed against a previous chord returns from the
            // other side of the room, with a delayed resolution in the keys.
            let memory = if entry { remembered.take() } else { None };
            if let Some(midi) = memory {
                let target = *pitches.iter().min_by_key(|&&p| p.abs_diff(midi)).unwrap();
                put(&mut keys, at + 206, 1460, midi, 98.);
                if target != midi {
                    put(&mut keys, at + 1710, 1580, target, 83.)
                }
            }
            if self.coupling > 0.0 {
                if let Some(p) = held.filter(|&p| friction(p, base, color) * self.coupling > 0.25) {
                    remembered = Some(p);
                }
            }
            let cell_kind = if !coda {
                cell.sing(
                    &mut lead,
                    &mut echo,
                    bar,
                    base,
                    &band,
                    &mut tune,
                    self.sustain,
                    o.creativity,
                )
            } else {
                None
            };
            let mut rub = 0.;
            let mut rest = 1.;
            for off in [0, BAR / 2] {
                let time = at + off;
                if let Some(n) = lead
                    .notes
                    .iter()
                    .rev()
                    .find(|n| n.tick <= time && n.tick + n.duration > time)
                {
                    rest -= 0.5;
                    if n.duration >= PPQ {
                        rub += 0.5 * friction(n.pitch.midi, base, color)
                    }
                }
            }
            let playing = band.playing && !coda;
            let sub = !coda
                && !band.withheld
                && (playing || (bar > 0 && (band.pressure > 0.31 || band.fatigue > 0.55)));
            if sub {
                let start = if playing { 0 } else { 360 };
                let midi = pitch(base, offset - 12);
                let split = playing && bass.unit() < 0.48;
                let bend = low
                    .notes
                    .last()
                    .filter(|n| n.tick + n.duration + 500 >= at)
                    .map_or(0, |n| {
                        ((n.pitch.midi as i16 - midi as i16) * 100).clamp(-500, 500)
                    });
                put_glide(
                    &mut low,
                    at + start,
                    if split { 2020 } else { BAR - start - 152 },
                    midi,
                    if playing { 102. } else { 83. },
                    bend,
                    138,
                );
                if split {
                    put_glide(&mut low, at + 2610, 1040, midi, 98., -94, 92)
                }
            }
            // When the hook has disappeared, retain just its rhythm under
            // the veil. This never counts as a kick for the feedback loop.
            if section == Break && band.age > 0 && rest >= 0.5 {
                for (offset, velocity) in [(0, 56.), (1080, 37.), (1740, 50.)] {
                    put(&mut rhythm[2], at + offset, 84, 42, velocity);
                }
            }
            let hits = if coda || section == Break {
                0
            } else {
                drums(&mut beat, at, &band, &mut rhythm)
            };
            let pressure = band.pressure;
            let open = if playing {
                1. - 0.48 * band.fatigue.min(1.)
            } else {
                0.
            };
            lane(&mut lead, at, Tone, 0.18 + 0.42 * open);
            lane(&mut lead, at, Motion, 0.25 + 0.28 * pressure);
            lane(&mut pad, at, Tone, 0.21 + 0.53 * open - 0.13 * pressure);
            lane(&mut pad, at, Motion, 0.28 + 0.51 * pressure);
            lane(&mut low, at, Tone, 0.04 + 0.18 * open);
            lane(
                &mut pad,
                at,
                Gain,
                if band.withheld || (band.arrivals > 0 && !playing && band.age == 1) {
                    0.04
                } else if coda {
                    0.34
                } else {
                    0.71 + 0.22 * open
                },
            );
            lane(&mut echo, at, Gain, if playing { 0.31 } else { 0.94 });
            // Leave only the room tails for a breath before a return.
            if !coda && band.withheld {
                for tr in [&mut pad, &mut tie, &mut echo, &mut lead, &mut keys] {
                    if tr
                        .automation
                        .last()
                        .is_none_or(|p| p.tick != at || p.target != Gain)
                    {
                        lane(tr, at, Gain, 1.);
                    }
                    lane(tr, at + BAR - 790, Gain, 0.);
                    lane(tr, at + BAR - 90, Gain, 0.);
                    if !matches!(tr.name.as_str(), "body" | "veil") {
                        lane(tr, at + BAR, Gain, 1.);
                    }
                }
            }
            decisions.push(Decision {
                bar,
                section,
                chord: label,
                held_midi: held,
                remembered_midi: memory,
                withheld: band.withheld && !coda,
                friction: rub,
                lead_rest: rest,
                pressure_in: pressure,
                fatigue_in: band.fatigue,
                bass: sub,
                kicks: hits,
                cell: cell_kind,
            });
            band.advance(rub, rest, hits, self.coupling, o.genre.drive);
        }
        // Double selected short attacks with a close hammer sound. Let
        // the long held notes keep their slower, continuous envelope.
        let mut touch = voice("touch", Kind::GrandPiano, 0, 0.38, -0.07, 0.001, 0.42, 0.10);
        touch.hpf_hz = 185.;
        let mut accent = stream(0x544f554348);
        touch
            .automation
            .extend(lead.automation.iter().filter(|p| p.target == Gain).copied());
        for n in &lead.notes {
            if n.duration < PPQ || n.velocity > 100 {
                put(
                    &mut touch,
                    n.tick,
                    n.duration.min(480),
                    n.pitch.midi,
                    n.velocity as f32 * (0.67 + 0.38 * accent.unit()),
                );
            }
        }
        let mut tracks = vec![lead, echo, pad, tie, low, keys, touch];
        tracks.extend(rhythm);
        let score = Score {
            schema: 2,
            seed: o.seed,
            bars: o.bars,
            tempo_us: (60_000_000. / o.genre.bpm).round() as u32,
            meter: [4, 4],
            timing: vec![],
            genre: o.genre,
            creativity: o.creativity,
            root_midi: root,
            motif: hook.to_vec(),
            phrases: vec![],
            sections,
            harmony,
            tracks,
            master_glue: true,
            room: Some(Room {
                mode: RoomMode::Hall,
                decay_s: Some(4.35),
                damping_hz: Some(5200.),
                low_cut_hz: Some(240.),
                pre_delay_ms: 42,
            }),
        };
        score.validate()?;
        Ok((score, decisions))
    }
}
