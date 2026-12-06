//! Mixed-meter theme and variation, with pedal tones sustained through harmonic changes.
use super::*;
use SectionKind::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Atlas {
    Slingshot,
    Nocturne,
}

impl Atlas {
    fn clock(self, section: &Section, bar: u32, bpm: f32) -> TimingChange {
        let u = (bar - section.start_bar) as f32 / section.bars.saturating_sub(1).max(1) as f32;
        let (meter, speed) = match (self, section.kind) {
            (Self::Slingshot, Intro | Theme) => ([7, 8], 0.86 + 0.10 * u),
            (Self::Slingshot, Build) => ([7, 8], 0.95 + 0.16 * u),
            (Self::Slingshot, Break) => ([5, 4], 0.82 - 0.08 * u),
            (Self::Slingshot, Coda) => ([3, 4], 0.99 - 0.28 * u),
            (Self::Slingshot, _) => ([4, 4], 1.08),
            (Self::Nocturne, Intro | Theme) => {
                ([6, 8], 0.92 + 0.05 * (std::f32::consts::PI * u).sin())
            }
            (Self::Nocturne, Build | Break) => ([5, 4], 0.93 + 0.08 * u),
            (Self::Nocturne, Peak | Return) => ([4, 4], 1.07 - 0.05 * u),
            (Self::Nocturne, Coda) => ([6, 8], 0.91 - 0.27 * u),
        };
        TimingChange {
            bar,
            meter,
            tempo_us: (60_000_000.0 / (bpm * speed).clamp(40.0, 240.0)).round() as u32,
        }
    }
}

impl Composer for Atlas {
    fn compose(&self, o: ComposeOptions) -> Result<Score> {
        require(
            (1..=256).contains(&o.bars) && unit(o.creativity),
            "invalid composition length or creativity",
        )?;
        o.genre.validate()?;
        let mut rng = Rng::new(derive(o.seed, &[0x41544c4153]));
        let root = o.root.unwrap_or([48, 50, 53, 55, 57][rng.index(5)]);
        require(
            (36..=69).contains(&root),
            "composer tonic must be MIDI 36..=69",
        )?;
        let fast = *self == Self::Slingshot;
        let sections = sections(o.bars);
        let bpm = o.genre.bpm * if fast { 1.0 } else { 0.90 };
        let mut timing = Vec::new();
        let mut harmony = Vec::new();
        let mut phrases = Vec::new();
        let mut tracks = vec![
            track(
                "pilot",
                if fast { Kind::Orbit } else { Kind::Formant },
                81,
                0.65,
                -0.05,
                0.32,
                0.29,
            ),
            track(
                "response",
                if fast { Kind::Formant } else { Kind::CrossPm },
                85,
                0.39,
                0.26,
                0.53,
                0.20,
            ),
            track("common-tones", Kind::Additive, 89, 0.44, -0.17, 0.64, 0.40),
            track("struck-metal", Kind::CrossPm, 11, 0.32, 0.34, 0.50, 0.30),
            track("floor", Kind::Bass, 38, 0.62, 0.0, 0.0, 0.51),
            track("kick", Kind::Kick, 0, 0.68, 0.0, 0.0, 0.0),
            track("snare", Kind::Snare, 0, 0.45, 0.05, 0.13, 0.0),
            track("dust", Kind::Hat, 0, 0.23, -0.32, 0.16, 0.0),
            track("reflection", Kind::Waveguide, 12, 0.36, -0.35, 0.68, 0.22),
        ];
        tracks[2].instrument.attack_s = if fast { 0.13 } else { 0.47 };
        tracks[2].instrument.release_s = if fast { 0.31 } else { 0.82 };
        let motif = if fast {
            [0, 7, 12, 11, 4]
        } else {
            [7, 4, 2, 0, 9]
        };
        let mut tick = 0;
        let palette = if fast { &MAJOR } else { &MINOR };
        let mut previous = [52, 57, 64, 69];
        let mut pedal: [Option<usize>; 128] = [None; 128];
        for section in &sections {
            for phrase in (section.start_bar..section.start_bar + section.bars).step_by(4) {
                phrases.push(Phrase {
                    start_bar: phrase,
                    bars: (section.start_bar + section.bars - phrase).min(4),
                    motif: "flight".into(),
                    transform: match section.kind {
                        Intro => "fragment",
                        Break => "augmentation",
                        Build => "diminution",
                        Return => "octave answer",
                        Coda => "cadence",
                        _ => "statement",
                    }
                    .into(),
                });
            }
            for bar in section.start_bar..section.start_bar + section.bars {
                let clock = self.clock(section, bar, bpm);
                if timing.last().is_none_or(|p: &TimingChange| {
                    (p.meter, p.tempo_us) != (clock.meter, clock.tempo_us)
                }) {
                    timing.push(clock);
                }
                let length = clock.bar_ticks();
                let local = bar - section.start_bar;
                let closing = bar + 1 == o.bars;
                let sparse = matches!(section.kind, Intro | Break | Coda);
                let crest = matches!(section.kind, Peak | Return);
                let cell = if sparse { bar / 2 } else { bar };
                let cycle = if section.kind == Break {
                    [4, 1, 6, 5]
                } else if fast {
                    [0, 1, 3, 5]
                } else {
                    [0, 4, 1, 3]
                };
                let degree = if closing { 0 } else { cycle[cell as usize % 4] };
                let chord = palette[degree];
                let chord_root = root + chord.offset;
                let voicing = voice(chord_root % 12, chord, previous);
                previous = voicing;
                harmony.push(Harmony {
                    tick,
                    duration: length,
                    root: chord_root,
                    function: chord.label.into(),
                    voicing,
                });
                // Reuse the same note for common tones. There is no envelope restart at a barline.
                for (i, &pitch) in voicing.iter().enumerate() {
                    let held = &mut tracks[2];
                    let prior = pedal[pitch as usize].filter(|&idx| {
                        let n = &held.notes[idx];
                        n.tick + n.duration == tick
                    });
                    let continues = !closing && (sparse || rng.unit() < 0.79);
                    let breath = if continues {
                        0
                    } else {
                        (length as f32 * (0.09 + 0.32 * rng.unit())) as u32
                    };
                    if let Some(idx) = prior {
                        held.notes[idx].duration += length - breath;
                    } else {
                        let onset = (i as f32 * (9.0 + 19.0 * rng.unit())) as u32;
                        pedal[pitch as usize] = Some(held.notes.len());
                        put(
                            held,
                            tick + onset,
                            length - onset - breath,
                            pitch,
                            if crest { 77.0 } else { 67.0 },
                        );
                    }
                }
                // The clock sets accents; breath and articulation draw independent gate lengths.
                let eighth = PPQ / 2;
                let slots = length / eighth;
                let bass_key = 36 + chord_root % 12;
                let mut phrase_note = |idx: usize, at: u32, span: u32, pitch: u8, velocity: f32| {
                    let jitter = (rng.unit() * o.creativity * 34.0) as u32;
                    let onset = tick + (at + jitter).min(length - 1);
                    let gate = (span as f32 * (0.70 + 0.29 * rng.unit())).round() as u32;
                    put(&mut tracks[idx], onset, gate.max(1), pitch, velocity);
                };
                if closing {
                    phrase_note(0, 0, length * 3 / 4, root + 12, 91.0);
                    phrase_note(3, eighth, length / 2, root + 24, 68.0);
                } else if sparse || !fast {
                    if local % 2 == 0 || crest {
                        let n = motif[(local / 2) as usize % 5];
                        let span = if sparse && local + 1 < section.bars {
                            length + length / 3
                        } else {
                            length * 3 / 4
                        };
                        phrase_note(0, 0, span, root + 12 + n, if crest { 106.0 } else { 84.0 });
                    } else {
                        phrase_note(1, length / 2, length / 2, voicing[3] + 12, 78.0);
                    }
                    if !sparse && local % 2 == 0 {
                        for (j, &pitch) in voicing.iter().enumerate() {
                            phrase_note(8, j as u32 * length / 5, length / 4, pitch + 12, 73.0);
                        }
                    }
                } else {
                    let positions = if slots == 7 {
                        [0, 2, 3, 5, 6]
                    } else {
                        [0, 2, 3, 5, 7]
                    };
                    for (j, &pos) in positions.iter().enumerate() {
                        if local % 2 == 1 && j >= 3 {
                            continue;
                        }
                        let key = if section.kind == Build {
                            voicing[j % 4] + 12
                        } else {
                            root + 12 + motif[j]
                        };
                        phrase_note(
                            0,
                            pos * eighth,
                            if j == 2 { eighth * 2 } else { eighth },
                            key,
                            if crest { 116.0 } else { 101.0 },
                        );
                    }
                    if local % 2 == 1 {
                        phrase_note(1, length - 2 * eighth, 2 * eighth, voicing[2] + 12, 100.0);
                    }
                    if section.kind == Return {
                        phrase_note(8, 3 * eighth, eighth, root + 36, 94.0);
                    }
                }
                if !closing {
                    phrase_note(
                        4,
                        0,
                        if sparse { length * 3 / 4 } else { 2 * eighth },
                        bass_key,
                        if crest { 117.0 } else { 92.0 },
                    );
                    if !sparse {
                        phrase_note(4, (slots / 2) * eighth, 2 * eighth, bass_key, 106.0);
                        if crest {
                            phrase_note(4, (slots - 1) * eighth, eighth, bass_key + 12, 99.0);
                        }
                    }
                    let beat_grid = match clock.meter {
                        [7, 8] => [0, 3, 5],
                        [5, 4] => [0, 4, 7],
                        _ => [0, 2, 4],
                    };
                    for step in 0..slots {
                        let at = step * eighth;
                        if (!sparse && beat_grid.contains(&step)) || (crest && step == 6) {
                            phrase_note(
                                5,
                                at,
                                eighth / 2,
                                36,
                                if step == 0 { 121.0 } else { 103.0 },
                            );
                        }
                        if !sparse && (step == 3 || (crest && step == 6)) {
                            phrase_note(6, at, eighth / 2, 38, if fast { 109.0 } else { 81.0 });
                        }
                        if !sparse && (step % 2 == 1 || (fast && crest)) {
                            phrase_note(
                                7,
                                at + eighth / 3,
                                eighth / 4,
                                42,
                                if step % 2 == 0 { 55.0 } else { 79.0 },
                            );
                        }
                        if (step + local) % 5 == 2 && (!sparse || local % 2 == 1) {
                            let key = voicing[(step + bar) as usize % 4] + 12;
                            phrase_note(3, at, eighth, key, if crest { 93.0 } else { 66.0 });
                        }
                    }
                }
                tick += length;
            }
        }
        for t in &mut tracks {
            t.notes.sort_by_key(|n| n.tick);
            for n in &mut t.notes {
                n.duration = n.duration.min(tick - n.tick);
            }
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
            motif: motif.map(i16::from).to_vec(),
            sections,
            phrases,
            harmony,
            tracks,
        };
        score.validate()?;
        Ok(score)
    }
}
