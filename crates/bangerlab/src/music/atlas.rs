//! Mixed-meter theme and variation, with pedal tones sustained through harmonic changes.
use super::*;
use SectionKind::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Atlas {
    Slingshot,
    Nocturne,
    Kinetic,
    Monolith,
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
            (Self::Kinetic, Intro) => ([7, 8], 0.90 + 0.06 * u),
            (Self::Kinetic, Theme) => ([4, 4], 1.00),
            (Self::Kinetic, Build) => ([4, 4], 1.00 + 0.07 * u),
            (Self::Kinetic, Peak) => ([4, 4], 1.08),
            (Self::Kinetic, Break) => ([5, 4], 0.84 - 0.06 * u),
            (Self::Kinetic, Return) => {
                let local = bar - section.start_bar;
                if section.bars >= 6 && local < 2 {
                    ([4, 4], 1.02 + 0.05 * local as f32)
                } else {
                    ([4, 4], 1.10)
                }
            }
            (Self::Kinetic, Coda) => ([6, 8], 0.94 - 0.26 * u),
            (Self::Monolith, Intro | Theme) => ([4, 4], 0.96),
            (Self::Monolith, Build) => ([4, 4], 0.98 + 0.04 * u),
            (Self::Monolith, Peak) => ([4, 4], 1.04),
            (Self::Monolith, Break) => ([5, 4], 0.90 - 0.05 * u),
            (Self::Monolith, Return) => ([4, 4], 1.04),
            (Self::Monolith, Coda) => ([6, 8], 0.90 - 0.18 * u),
        };
        TimingChange {
            bar,
            meter,
            tempo_us: (60_000_000.0 / (bpm * speed).clamp(40.0, 240.0)).round() as u32,
        }
    }
}

fn push_auto(track: &mut Track, tick: u32, target: ControlTarget, value: f32) {
    let value = value.clamp(0.0, 1.0);
    if let Some(last) = track
        .automation
        .iter_mut()
        .rev()
        .find(|p| p.target == target)
    {
        if last.tick == tick {
            last.value = value;
            return;
        }
        if last.tick > tick {
            return;
        }
    }
    track.automation.push(ControlPoint {
        tick,
        target,
        value,
    });
}

fn compose_monolith(o: ComposeOptions) -> Result<Score> {
    require(
        (1..=256).contains(&o.bars) && unit(o.creativity),
        "invalid composition length or creativity",
    )?;
    o.genre.validate()?;
    let mut rng = Rng::new(derive(o.seed, &[0x4d4f_4e4f]));
    let root = o.root.unwrap_or([38, 41, 43, 45, 48][rng.index(5)]);
    require(
        (36..=69).contains(&root),
        "composer tonic must be MIDI 36..=69",
    )?;
    let sections = sections(o.bars);
    let bpm = o.genre.bpm.clamp(85.0, 145.0);

    let mut tracks = vec![
        track("lead", Kind::Cascade, 81, 0.56, -0.08, 0.18, 0.48),
        track("atmosphere", Kind::SpectralPad, 89, 0.40, 0.06, 0.36, 0.72),
        track("focus", Kind::WavePacket, 99, 0.38, 0.14, 0.28, 0.45),
        track("vocal", Kind::Formant, 85, 0.42, -0.18, 0.32, 0.50),
        track("sub", Kind::Reese, 38, 0.66, 0.0, 0.0, 0.62),
        track("kick", Kind::PunchKick, 0, 0.78, 0.0, 0.0, 0.0),
        track("snare", Kind::CrispSnare, 0, 0.58, 0.03, 0.10, 0.0),
        track("hat", Kind::Hat, 0, 0.22, -0.26, 0.12, 0.0),
        track("crash", Kind::Crash, 0, 0.38, 0.10, 0.24, 0.25),
        track("riser", Kind::Riser, 95, 0.40, 0.0, 0.24, 0.22),
    ];
    let sends = [0.42, 0.56, 0.52, 0.58, 0.0, 0.0, 0.26, 0.14, 0.52, 0.36];
    let drives = [0.22, 0.08, 0.0, 0.14, 0.34, 0.42, 0.34, 0.12, 0.0, 0.0];
    for ((t, send), drv) in tracks.iter_mut().zip(sends).zip(drives) {
        t.reverb = send;
        t.drive = drv;
    }
    tracks[0].instrument.attack_s = 0.065;
    tracks[0].instrument.release_s = 0.72;
    tracks[0].instrument.tone = 0.44;
    tracks[0].instrument.motion = 0.65;
    tracks[1].instrument.attack_s = 0.36;
    tracks[1].instrument.release_s = 1.25;
    tracks[1].instrument.tone = 0.42;
    tracks[1].instrument.motion = 0.68;
    tracks[2].instrument.attack_s = 0.02;
    tracks[2].instrument.release_s = 0.90;
    tracks[2].instrument.tone = 0.48;
    tracks[2].instrument.motion = 0.72;
    tracks[3].instrument.attack_s = 0.09;
    tracks[3].instrument.release_s = 0.55;
    tracks[3].instrument.tone = 0.40;
    tracks[3].instrument.motion = 0.70;
    tracks[4].instrument.tone = 0.46;
    tracks[4].instrument.motion = 0.55;

    struct BarInfo {
        section_idx: usize,
        bar: u32,
        tick: u32,
        length: u32,
    }
    let mut bars = Vec::with_capacity(o.bars as usize);
    let mut timing = Vec::new();
    let mut phrases = Vec::new();
    let mut tick = 0u32;
    for (section_idx, section) in sections.iter().enumerate() {
        phrases.push(Phrase {
            start_bar: section.start_bar,
            bars: section.bars,
            motif: "monolith".into(),
            transform: match section.kind {
                Intro => "ambient_prelude",
                Theme => "pocket_statement",
                Build => "filter_swell",
                Peak => "saturated_drop",
                Break => "spectral_detour",
                Return => "false_drop_lift",
                Coda => "dissolve",
            }
            .into(),
        });
        for offset in 0..section.bars {
            let bar = section.start_bar + offset;
            let clock = Atlas::Monolith.clock(section, bar, bpm);
            let length = clock.bar_ticks();
            if timing.last().is_none_or(|prev: &TimingChange| {
                prev.tempo_us != clock.tempo_us || prev.meter != clock.meter
            }) {
                timing.push(clock);
            }
            bars.push(BarInfo {
                section_idx,
                bar,
                tick,
                length,
            });
            tick += length;
        }
    }

    let motif: [i16; 6] = [
        0,
        [2, 3, 5][rng.index(3)],
        [7, 8, 10][rng.index(3)],
        [5, 3, 2][rng.index(3)],
        [10, 7, 12][rng.index(3)],
        [3, 0, -2][rng.index(3)],
    ];
    let chord_choices: [(&str, i16, [i16; 4]); 5] = [
        ("i", 0, [0, 7, 15, 19]),
        ("VI", 8, [8, 15, 19, 24]),
        ("iv", 5, [5, 12, 19, 22]),
        ("VII", 10, [10, 17, 22, 26]),
        ("v", 7, [7, 14, 19, 22]),
    ];

    let mut harmony = Vec::with_capacity(bars.len());
    let mut last_vocal: Option<u8> = None;
    let total_ticks = tick;

    let micro_at = |rng: &mut Rng, base: u32, jitter: i32| -> u32 {
        let j = (rng.index((jitter * 2 + 1) as usize) as i32) - jitter;
        (i64::from(base) + i64::from(j)).clamp(0, i64::from(total_ticks - 1)) as u32
    };

    for info in &bars {
        let section = &sections[info.section_idx];
        let local = info.bar - section.start_bar;
        let u = local as f32 / section.bars.saturating_sub(1).max(1) as f32;
        let false_drop_tease = section.kind == Return && section.bars >= 4 && local == 0;
        let lifted = section.kind == Return && local >= 2;
        let transpose = if lifted { 2i16 } else { 0i16 };
        let pre_drop_breath = section.kind == Build && local + 1 == section.bars;
        let is_drop = (section.kind == Peak && local == 0)
            || (section.kind == Return
                && ((section.bars >= 4 && local == 1) || (section.bars < 4 && local == 0)))
            || (section.kind == Return && local == 2);

        let degree = match section.kind {
            Intro | Coda => [0, 1, 0, 2][local as usize % 4],
            Theme => [0, 2, 1, 3][local as usize % 4],
            Build => [2, 4, 1, 3][local as usize % 4],
            Peak => [0, 1, 3, 2][local as usize % 4],
            Break => [1, 2, 4, 0][local as usize % 4],
            Return => [0, 3, 1, 2][local as usize % 4],
        };
        let (fn_name, bass_off, vo_off) = chord_choices[degree];
        let bass_root = (i16::from(root) + transpose + bass_off).clamp(28, 72) as u8;
        let voicing: [u8; 4] =
            vo_off.map(|off| (i16::from(root) + transpose + 12 + off).clamp(36, 96) as u8);

        harmony.push(Harmony {
            tick: info.tick,
            duration: info.length,
            root: bass_root,
            function: fn_name.into(),
            voicing,
        });

        let bar_start = info.tick;
        let length = info.length;
        let sixteenth = PPQ / 4;
        let eighth = PPQ / 2;

        // Track automation (in strictly monotonic bar-start tick order).
        let (lead_tone, lead_motion) = match section.kind {
            Intro | Coda => (0.30, 0.55),
            Theme => (0.42 + 0.12 * u, 0.62),
            Build => (0.36 + 0.42 * u, 0.55 + 0.30 * u),
            Peak | Return => (0.62, 0.78),
            Break => (0.34, 0.74),
        };
        push_auto(&mut tracks[0], bar_start, ControlTarget::Tone, lead_tone);
        push_auto(
            &mut tracks[0],
            bar_start,
            ControlTarget::Motion,
            lead_motion,
        );

        let sub_tone = match section.kind {
            Intro | Coda => 0.24,
            Theme => 0.44 + 0.14 * u,
            Build => 0.32 + 0.54 * u,
            Peak | Return => 0.68,
            Break => 0.28,
        };
        push_auto(&mut tracks[4], bar_start, ControlTarget::Tone, sub_tone);

        let pad_tone = match section.kind {
            Intro | Break => 0.36 + 0.20 * u,
            Build => 0.40 + 0.40 * u,
            Peak | Return => 0.64,
            _ => 0.46,
        };
        push_auto(&mut tracks[1], bar_start, ControlTarget::Tone, pad_tone);

        // 1. Atmosphere SpectralPad: long held chords across barlines.
        if local.is_multiple_of(2) || is_drop {
            let span = if local + 1 < section.bars {
                length * 2
            } else {
                length
            };
            let pad_vel = match section.kind {
                Peak | Return => 86.0,
                Build => 68.0 + 18.0 * u,
                _ => 66.0,
            };
            for &p in &voicing {
                put(&mut tracks[1], bar_start, span, p, pad_vel);
            }
        }

        // 2. Focus WavePacket: binaural impact on drops, section openings, and sparse break calls.
        if is_drop || (local == 0 && matches!(section.kind, Intro | Break | Coda)) {
            put_glide(
                &mut tracks[2],
                bar_start,
                length.min(PPQ * 3),
                voicing[0],
                if is_drop { 104.0 } else { 78.0 },
                0,
                0,
            );
        } else if section.kind == Break && local % 2 == 1 {
            put(
                &mut tracks[2],
                bar_start + PPQ * 2,
                PPQ * 2,
                voicing[2],
                74.0,
            );
        }

        // 3. Lead Cascade: breathing hooks with rests & glides (no VGM 8th-note runs).
        let active_lead = matches!(section.kind, Theme | Peak | Return) && !false_drop_tease;
        if active_lead && !pre_drop_breath {
            if local.is_multiple_of(2) {
                // Call motif: 3 expressive notes, leaving beats 3.5-4+ open to breathe.
                let slots = [0u32, sixteenth * 6, sixteenth * 10];
                let durs = [sixteenth * 5, sixteenth * 3, PPQ + eighth];
                for k in 0..3 {
                    let step = motif[(k + local as usize / 2) % motif.len()];
                    let p = (i16::from(root) + transpose + 12 + step).clamp(42, 84) as u8;
                    let glide = if k == 0 && is_drop {
                        (-500, 95)
                    } else if k == 2 {
                        (-200, 110)
                    } else {
                        (0, 0)
                    };
                    let t = micro_at(&mut rng, bar_start + slots[k], 10);
                    put_glide(
                        &mut tracks[0],
                        t,
                        durs[k],
                        p,
                        if k == 0 { 108.0 } else { 88.0 - 8.0 * k as f32 },
                        glide.0,
                        glide.1,
                    );
                }
            } else if local % 4 == 1 {
                // Answer phrase in bar 2, leaving bar 4 resting for space.
                let p1 = (i16::from(root) + transpose + 12 + motif[3]).clamp(42, 84) as u8;
                let p2 = (i16::from(root) + transpose + 12 + motif[5]).clamp(42, 84) as u8;
                put_glide(
                    &mut tracks[0],
                    micro_at(&mut rng, bar_start + eighth * 3, 12),
                    PPQ,
                    p1,
                    92.0,
                    200,
                    90,
                );
                put_glide(
                    &mut tracks[0],
                    micro_at(&mut rng, bar_start + PPQ * 3, 12),
                    PPQ,
                    p2,
                    78.0,
                    -200,
                    110,
                );
            }
        }

        // 4. Vocal Formant: sparse low-mid legato phrases in breaks & second bars.
        if (section.kind == Break && local.is_multiple_of(2))
            || (matches!(section.kind, Theme | Peak | Return) && local % 4 == 3 && !pre_drop_breath)
        {
            let vp = voicing[1];
            let glide = last_vocal.map_or(-400, |prev| {
                ((i16::from(prev) - i16::from(vp)) * 100).clamp(-1200, 1200)
            });
            last_vocal = Some(vp);
            put_glide(
                &mut tracks[3],
                bar_start + PPQ,
                PPQ * 2,
                vp,
                92.0,
                glide,
                130,
            );
        }

        // 5. Sub Reese bass: driving pocket with 808 glides (mute in pre-drop breath & false drop).
        let bass_active =
            !matches!(section.kind, Break | Coda) && !pre_drop_breath && !false_drop_tease;
        if bass_active {
            if section.kind == Intro {
                if local.is_multiple_of(2) {
                    put(
                        &mut tracks[4],
                        bar_start,
                        length * 2.min(section.bars - local),
                        bass_root,
                        72.0,
                    );
                }
            } else {
                let glide = if is_drop { (-700, 85) } else { (0, 0) };
                put_glide(
                    &mut tracks[4],
                    bar_start,
                    PPQ + eighth,
                    bass_root,
                    108.0,
                    glide.0,
                    glide.1,
                );
                if length >= PPQ * 3 {
                    put(&mut tracks[4], bar_start + PPQ * 2, PPQ, bass_root, 96.0);
                }
                if matches!(section.kind, Peak | Return) && length >= PPQ * 4 {
                    put_glide(
                        &mut tracks[4],
                        bar_start + PPQ * 3 + eighth,
                        eighth,
                        bass_root + 12,
                        88.0,
                        -500,
                        60,
                    );
                }
            }
        }

        // 6. Drums: PunchKick, CrispSnare, swung microtimed Hat, Crash, Riser.
        let full_drums =
            matches!(section.kind, Theme | Peak | Return) && !false_drop_tease && !pre_drop_breath;
        if is_drop {
            put(&mut tracks[8], bar_start, length, 49, 106.0);
        }
        if section.kind == Build && local + 1 == section.bars {
            // Riser spans build climax into the drop; mute drums on last half bar for breath.
            let r_start = bar_start.saturating_sub(length);
            if local == 0 {
                put(&mut tracks[9], bar_start, length / 2, root + 24, 96.0);
            } else {
                put(
                    &mut tracks[9],
                    r_start,
                    length + length / 2,
                    root + 24,
                    104.0,
                );
            }
        }
        if false_drop_tease {
            // 1-bar delayed impact tease: sparse kick + snare fill at the end of bar 0.
            put(&mut tracks[5], bar_start, eighth, 36, 98.0);
            put(&mut tracks[6], bar_start + PPQ * 3, eighth, 38, 94.0);
        }
        if full_drums {
            // Four-on-the-floor / syncopated electronic kick pocket.
            let kicks = [0u32, PPQ, PPQ * 2 + eighth, PPQ * 3];
            for (ki, &ko) in kicks.iter().enumerate() {
                if ko < length
                    && (matches!(section.kind, Peak | Return) || ki != 2 || local % 2 == 1)
                {
                    put(
                        &mut tracks[5],
                        bar_start + ko,
                        eighth,
                        36,
                        if ki == 0 { 120.0 } else { 104.0 },
                    );
                }
            }
            // Backbeat CrispSnare on beats 2 & 4 + quiet ghost snare.
            for &so in &[PPQ, PPQ * 3] {
                if so < length {
                    put(
                        &mut tracks[6],
                        micro_at(&mut rng, bar_start + so, 8),
                        eighth,
                        38,
                        110.0,
                    );
                }
            }
            if local % 2 == 1 && length >= PPQ * 4 {
                put(
                    &mut tracks[6],
                    micro_at(&mut rng, bar_start + PPQ * 2 + sixteenth * 3, 10),
                    sixteenth,
                    38,
                    54.0,
                );
            }
            // Swung 16th-note Hat pocket with velocity contour and ±12 tick microtiming.
            let steps = length / sixteenth;
            for step in 0..steps {
                if step % 2 == 0 && rng.unit() < 0.22 {
                    continue;
                }
                let swing = if step % 2 == 1 { sixteenth / 5 } else { 0 };
                let t = micro_at(&mut rng, bar_start + step * sixteenth + swing, 12);
                let vel = match step % 4 {
                    2 => 88.0,
                    0 => 46.0,
                    _ => 62.0,
                };
                put(&mut tracks[7], t, sixteenth / 2, 42, vel);
            }
        } else if section.kind == Build && !pre_drop_breath {
            let count = if local + 2 >= section.bars { 8 } else { 4 };
            let step = length / count;
            for i in 0..count {
                put(
                    &mut tracks[6],
                    bar_start + i * step,
                    step / 2,
                    38,
                    70.0 + 38.0 * (i as f32 / count as f32),
                );
            }
        }
    }

    for t in &mut tracks {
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
        motif: motif.to_vec(),
        sections,
        phrases,
        harmony,
        tracks,
    };
    score.validate()?;
    Ok(score)
}

fn compose_kinetic(o: ComposeOptions) -> Result<Score> {
    require(
        (1..=256).contains(&o.bars) && unit(o.creativity),
        "invalid composition length or creativity",
    )?;
    o.genre.validate()?;
    let mut rng = Rng::new(derive(o.seed, &[0x4b494e45]));
    let root = o.root.unwrap_or([48, 50, 53, 55, 57][rng.index(5)]);
    require(
        (36..=69).contains(&root),
        "composer tonic must be MIDI 36..=69",
    )?;
    let sections = sections(o.bars);
    let bpm = o.genre.bpm.clamp(60.0, 190.0);

    let mut tracks = vec![
        track("pilot", Kind::Orbit, 81, 0.60, -0.06, 0.20, 0.36),
        track("vocal", Kind::Formant, 85, 0.44, 0.24, 0.34, 0.32),
        track("common-tones", Kind::Additive, 89, 0.34, -0.14, 0.44, 0.58),
        track("chime", Kind::CrossPm, 11, 0.28, 0.36, 0.34, 0.28),
        track("sub", Kind::Bass, 38, 0.68, 0.0, 0.0, 0.54),
        track("kick", Kind::Kick, 0, 0.72, 0.0, 0.0, 0.0),
        track("snare", Kind::Snare, 0, 0.50, 0.04, 0.10, 0.0),
        track("hat", Kind::Hat, 0, 0.23, -0.30, 0.10, 0.0),
        track("crash", Kind::Crash, 0, 0.42, 0.10, 0.22, 0.16),
        track("riser", Kind::Riser, 95, 0.44, 0.0, 0.24, 0.18),
        track("sparkle", Kind::Waveguide, 12, 0.32, -0.34, 0.42, 0.24),
    ];
    let sends = [
        0.28, 0.38, 0.48, 0.42, 0.0, 0.0, 0.24, 0.14, 0.46, 0.32, 0.44,
    ];
    for (t, send) in tracks.iter_mut().zip(sends) {
        t.reverb = send;
    }
    tracks[2].instrument.attack_s = 0.16;
    tracks[2].instrument.release_s = 0.45;

    struct BarInfo {
        section_idx: usize,
        bar: u32,
        tick: u32,
        length: u32,
        clock: TimingChange,
    }
    let mut bars = Vec::with_capacity(o.bars as usize);
    let mut timing = Vec::new();
    let mut phrases = Vec::new();
    let mut tick = 0u32;
    let mut drop_bars = Vec::new();
    let mut lift_bar = None;

    for (section_idx, section) in sections.iter().enumerate() {
        for phrase in (section.start_bar..section.start_bar + section.bars).step_by(4) {
            phrases.push(Phrase {
                start_bar: phrase,
                bars: (section.start_bar + section.bars - phrase).min(4),
                motif: "prism-flight".into(),
                transform: match section.kind {
                    Intro => "7/8 prelude",
                    Break => "5/4 detour",
                    Build => "riser build",
                    Peak => "drop 1",
                    Return => "re-build & key lift",
                    Coda => "6/8 ritardando",
                    Theme => "statement",
                }
                .into(),
            });
        }
        if section.kind == Peak && section.start_bar > 0 {
            drop_bars.push(section.start_bar);
        }
        if section.kind == Return {
            let drop_at = if section.bars >= 6 {
                section.start_bar + 2
            } else {
                section.start_bar
            };
            if drop_at > 0 {
                drop_bars.push(drop_at);
            }
            if section.bars >= 6 {
                lift_bar = Some(drop_at + (section.bars - 2) / 2);
            }
        }
        for bar in section.start_bar..section.start_bar + section.bars {
            let clock = Atlas::Kinetic.clock(section, bar, bpm);
            if timing.last().is_none_or(|p: &TimingChange| {
                (p.meter, p.tempo_us) != (clock.meter, clock.tempo_us)
            }) {
                timing.push(clock);
            }
            let length = clock.bar_ticks();
            bars.push(BarInfo {
                section_idx,
                bar,
                tick,
                length,
                clock,
            });
            tick += length;
        }
    }
    let total_ticks = tick;
    let motif = [0i16, 7, 12, 11, 4, 9];
    let mut harmony = Vec::with_capacity(bars.len());
    let mut previous = [52u8, 57, 64, 69];
    let mut pedal: [Option<usize>; 128] = [None; 128];
    let mut last_vocal: Option<u8> = None;

    for info in &bars {
        let section = &sections[info.section_idx];
        let bar = info.bar;
        let tick = info.tick;
        let length = info.length;
        let local = bar - section.start_bar;
        let u = local as f32 / section.bars.saturating_sub(1).max(1) as f32;
        let closing = bar + 1 == o.bars;
        let lifted = lift_bar.is_some_and(|lb| bar >= lb);
        let transpose = if lifted { 2u8 } else { 0u8 };
        let rebuild = section.kind == Return && section.bars >= 6 && local < 2;
        let sparse = matches!(section.kind, Intro | Break | Coda) || rebuild;
        let crest = section.kind == Peak || (section.kind == Return && !rebuild);
        let is_drop_bar = drop_bars.contains(&bar) || lift_bar == Some(bar);
        let pre_drop = drop_bars.contains(&(bar + 1));
        let pre_lift = lift_bar == Some(bar + 1);

        let cell = if matches!(section.kind, Intro | Break | Coda) {
            bar / 2
        } else {
            bar
        };
        let cycle = match section.kind {
            Break => [1, 3, 2, 4],
            _ => [0, 5, 3, 1],
        };
        let degree = if closing { 0 } else { cycle[cell as usize % 4] };
        let chord = MAJOR[degree];
        let chord_root = root + transpose + chord.offset;
        let voicing = voice(chord_root % 12, chord, previous);
        previous = voicing;
        harmony.push(Harmony {
            tick,
            duration: length,
            root: chord_root,
            function: chord.label.into(),
            voicing,
        });

        // Sustained common tones across barlines and meter changes.
        for (i, &pitch) in voicing.iter().enumerate() {
            let held = &mut tracks[2];
            let prior = pedal[pitch as usize].filter(|&idx| {
                let n = &held.notes[idx];
                n.tick + n.duration == tick
            });
            let continues = !closing && !pre_drop && (sparse || rng.unit() < 0.78);
            let breath = if pre_drop {
                length / 8
            } else if continues {
                0
            } else {
                (length as f32 * (0.08 + 0.28 * rng.unit())) as u32
            };
            if let Some(idx) = prior {
                held.notes[idx].duration += length - breath;
            } else {
                let onset = (i as f32 * (8.0 + 16.0 * rng.unit())) as u32;
                pedal[pitch as usize] = Some(held.notes.len());
                put(
                    held,
                    tick + onset,
                    length - onset - breath,
                    pitch,
                    if crest { 74.0 } else { 64.0 },
                );
            }
        }

        // Section-level automation curves.
        let (pilot_tone, pilot_motion) = match section.kind {
            Intro => (0.34, 0.36 + 0.14 * u),
            Theme => (0.48 + 0.12 * u, 0.56 + 0.10 * u),
            Build => (0.44 + 0.42 * u, 0.45 + 0.48 * u),
            Peak => (0.74, 0.88),
            Break => (0.36, 0.40 + 0.20 * u),
            Return if rebuild => (0.50 + 0.36 * u, 0.52 + 0.38 * u),
            Return if lifted => (0.86, 0.94),
            Return => (0.78, 0.90),
            Coda => (0.58 - 0.34 * u, 0.62 - 0.38 * u),
        };
        push_auto(&mut tracks[0], tick, ControlTarget::Tone, pilot_tone);
        push_auto(&mut tracks[0], tick, ControlTarget::Motion, pilot_motion);

        let vocal_tone = match section.kind {
            Intro => 0.24,
            Theme => 0.42 + 0.16 * u,
            Build => 0.24 + 0.70 * u,
            Peak => 0.84,
            Break => 0.30 + 0.42 * u,
            Return if rebuild => 0.38 + 0.52 * u,
            Return if lifted => 0.94,
            Return => 0.86,
            Coda => 0.52 - 0.28 * u,
        };
        push_auto(&mut tracks[1], tick, ControlTarget::Tone, vocal_tone);
        push_auto(
            &mut tracks[1],
            tick,
            ControlTarget::Motion,
            if crest { 0.84 } else { 0.62 },
        );

        let pad_tone = match section.kind {
            Intro | Break => 0.74,
            Build => 0.66 - 0.26 * u,
            Peak => 0.30,
            Return if rebuild => 0.58 - 0.22 * u,
            Return => 0.36,
            Coda => 0.68 - 0.46 * u,
            Theme => 0.52,
        };
        push_auto(&mut tracks[2], tick, ControlTarget::Tone, pad_tone);

        let sub_tone = match section.kind {
            Intro | Break | Coda => 0.24,
            Build => 0.36 + 0.32 * u,
            Peak => 0.72,
            Return if rebuild => 0.45 + 0.30 * u,
            Return if lifted => 0.84,
            Return => 0.74,
            Theme => 0.56,
        };
        push_auto(&mut tracks[4], tick, ControlTarget::Tone, sub_tone);
        push_auto(
            &mut tracks[3],
            tick,
            ControlTarget::Motion,
            if lifted {
                0.92
            } else if crest {
                0.78
            } else {
                0.34
            },
        );

        // Drop crashes and multi-bar risers.
        if is_drop_bar && !closing {
            put(&mut tracks[8], tick, PPQ.min(total_ticks - tick), 49, 118.0);
        }
        if drop_bars.contains(&(bar + 2)) {
            let riser_end = bars.get((bar + 2) as usize).map_or(total_ticks, |b| b.tick);
            if riser_end > tick {
                put(
                    &mut tracks[9],
                    tick,
                    riser_end - tick,
                    root + 12 + transpose,
                    108.0,
                );
            }
        }
        if pre_drop && bar == 0 {
            put(&mut tracks[9], tick, length, root + 12 + transpose, 108.0);
        }
        if pre_lift {
            let half = length / 2;
            put(&mut tracks[9], tick + half, length - half, root + 14, 104.0);
        }

        let eighth = PPQ / 2;
        let slots = length / eighth;
        let bass_key = 36 + chord_root % 12;
        let mut phrase_note =
            |idx: usize, at: u32, span: u32, pitch: u8, velocity: f32, glide: (i16, u16)| {
                let jitter = (rng.unit() * o.creativity * 26.0) as u32;
                let onset = tick + (at + jitter).min(length - 1);
                let gate = (span as f32 * (0.74 + 0.24 * rng.unit())).round() as u32;
                put_glide(
                    &mut tracks[idx],
                    onset,
                    gate.max(1),
                    pitch,
                    velocity,
                    glide.0,
                    glide.1,
                );
            };

        if closing {
            phrase_note(
                0,
                0,
                length * 3 / 4,
                root + transpose + 12,
                92.0,
                (-1200, 120),
            );
            phrase_note(3, eighth, length / 2, root + transpose + 24, 70.0, (0, 0));
            continue;
        }

        // Melody: Orbit pilot & Formant vocal call-and-response with glides.
        if sparse && !rebuild {
            if local.is_multiple_of(2) {
                let step = motif[(local / 2) as usize % motif.len()];
                let pitch = (i16::from(root + transpose + 12) + step) as u8;
                let span = if local + 1 < section.bars {
                    length + length / 4
                } else {
                    length * 3 / 4
                };
                phrase_note(0, 0, span, pitch, 88.0, (-200, 90));
            } else {
                let pitch = voicing[3] + 12;
                let glide = last_vocal.map_or(0, |prev| {
                    ((i16::from(prev) - i16::from(pitch)) * 100).clamp(-1200, 1200)
                });
                last_vocal = Some(pitch);
                phrase_note(1, length / 2, length / 2, pitch, 84.0, (glide, 110));
            }
            if local.is_multiple_of(2) {
                for (j, &pitch) in voicing.iter().enumerate() {
                    phrase_note(
                        10,
                        j as u32 * length / 5,
                        length / 4,
                        pitch + 12,
                        72.0,
                        (0, 0),
                    );
                }
            }
        } else {
            let pattern: &[u32] = match slots {
                7 => &[0, 2, 3, 5, 6],
                8 => &[0, 2, 3, 5, 6, 7],
                _ => &[0, 2, 4, 5, 7],
            };
            for (j, &pos) in pattern.iter().enumerate() {
                if pre_drop && pos * eighth >= length / 2 {
                    continue;
                }
                if local % 2 == 1 && j >= 4 {
                    continue;
                }
                let octave = if (crest && j % 3 == 2) || (lifted && j % 2 == 1) {
                    24
                } else {
                    12
                };
                let step = motif[(j + local as usize) % motif.len()];
                let pitch = if section.kind == Build || rebuild {
                    voicing[j % 4] + 12
                } else {
                    (i16::from(root + transpose + octave) + step) as u8
                };
                let scoop = if j == 0 && (is_drop_bar || crest) {
                    (-1200, 75)
                } else if j % 2 == 1 {
                    (-200, 65)
                } else {
                    (0, 0)
                };
                phrase_note(
                    0,
                    pos * eighth,
                    if j == 2 { eighth * 2 } else { eighth },
                    pitch,
                    if crest { 116.0 } else { 100.0 },
                    scoop,
                );
            }
            // Vocal formant hook answer with legato pitch glides.
            let v_at = if local.is_multiple_of(2) {
                length - 2 * eighth
            } else {
                eighth * 3
            };
            if !pre_drop || v_at < length / 2 {
                let v_pitch = voicing[if lifted { 3 } else { 2 }] + 12;
                let glide = last_vocal.map_or(-500, |prev| {
                    ((i16::from(prev) - i16::from(v_pitch)) * 100).clamp(-1200, 1200)
                });
                last_vocal = Some(v_pitch);
                phrase_note(
                    1,
                    v_at,
                    2 * eighth,
                    v_pitch,
                    if crest { 104.0 } else { 92.0 },
                    (glide, 95),
                );
            }
            if lifted && !pre_drop {
                for (j, &pitch) in voicing.iter().enumerate() {
                    phrase_note(
                        10,
                        ((j as u32 * 2 + 1) * eighth).min(length - eighth),
                        eighth / 2,
                        pitch + 24,
                        88.0,
                        (0, 0),
                    );
                }
            } else if section.kind == Peak && local % 2 == 1 {
                phrase_note(10, 3 * eighth, eighth, root + transpose + 36, 86.0, (0, 0));
            }
        }

        // Sub bass with 808 glides at turnarounds and drops.
        let bass_glide = if is_drop_bar {
            (-1200, 85)
        } else if local % 4 == 3 {
            (500, 80)
        } else {
            (0, 0)
        };
        phrase_note(
            4,
            0,
            if sparse && !rebuild {
                length * 3 / 4
            } else {
                2 * eighth
            },
            bass_key,
            if crest { 118.0 } else { 94.0 },
            bass_glide,
        );
        if (!sparse || rebuild) && !pre_drop {
            phrase_note(4, (slots / 2) * eighth, 2 * eighth, bass_key, 108.0, (0, 0));
            if crest {
                phrase_note(
                    4,
                    (slots - 1) * eighth,
                    eighth,
                    bass_key + 12,
                    100.0,
                    (-1200, 65),
                );
            }
        }

        // Drums & chime stabs, plus accelerating pre-drop rolls & 4-bar fills.
        let beat_grid = match info.clock.meter {
            [7, 8] => [0, 3, 5],
            [5, 4] => [0, 4, 7],
            _ => [0, 2, 4],
        };
        let half_tick = length / 2;
        for step in 0..slots {
            let at = step * eighth;
            if pre_drop && at >= half_tick {
                continue;
            }
            if (!sparse && beat_grid.contains(&step))
                || (crest && step == 6)
                || (rebuild && step % 2 == 0)
            {
                phrase_note(
                    5,
                    at,
                    eighth / 2,
                    36,
                    if step == 0 { 122.0 } else { 104.0 },
                    (0, 0),
                );
            }
            if (!sparse || rebuild) && (step == 2 || step == 6) {
                phrase_note(6, at, eighth / 2, 38, 108.0, (0, 0));
            }
            if !sparse && !rebuild {
                let hats_per = if lifted { 2 } else { 1 };
                for sub in 0..hats_per {
                    let hat_at = at + sub * (eighth / 2);
                    if hat_at < length {
                        phrase_note(
                            7,
                            hat_at,
                            eighth / 4,
                            42,
                            if (step + sub) % 2 == 0 { 56.0 } else { 82.0 },
                            (0, 0),
                        );
                    }
                }
            }
            if (!sparse || local % 2 == 1) && ((step + local) % 4 == 2 || (lifted && step % 3 == 1))
            {
                let key = voicing[(step + bar) as usize % 4] + 12;
                phrase_note(3, at, eighth, key, if crest { 94.0 } else { 68.0 }, (0, 0));
            }
        }

        if pre_drop {
            // Accelerating snare roll leaving a crisp 16th gap before the drop.
            let roll_offsets = [
                half_tick,
                half_tick + eighth,
                half_tick + 2 * eighth,
                half_tick + 2 * eighth + eighth / 2,
                half_tick + 3 * eighth,
                half_tick + 3 * eighth + eighth / 4,
                half_tick + 3 * eighth + eighth / 2,
                half_tick + 3 * eighth + (3 * eighth) / 4,
            ];
            for (k, &pos) in roll_offsets.iter().enumerate() {
                if pos + eighth / 4 < length {
                    let vel = 70.0 + (k as f32 / (roll_offsets.len() - 1) as f32) * 54.0;
                    put(&mut tracks[6], tick + pos, eighth / 4, 38, vel);
                }
            }
        } else if pre_lift || (local % 4 == 3 && !sparse) {
            // 4-bar turnaround fill.
            let start_fill = length.saturating_sub(eighth * 2);
            for (k, step) in [0, eighth / 2, eighth, (3 * eighth) / 2]
                .into_iter()
                .enumerate()
            {
                if start_fill + step < length {
                    put(
                        &mut tracks[6],
                        tick + start_fill + step,
                        eighth / 3,
                        38,
                        78.0 + k as f32 * 12.0,
                    );
                }
            }
        }
    }

    for t in &mut tracks {
        t.notes.sort_by_key(|n| n.tick);
        for n in &mut t.notes {
            n.duration = n.duration.min(total_ticks - n.tick);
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
        motif: motif.to_vec(),
        sections,
        phrases,
        harmony,
        tracks,
    };
    score.validate()?;
    Ok(score)
}

impl Composer for Atlas {
    fn compose(&self, o: ComposeOptions) -> Result<Score> {
        if *self == Self::Kinetic {
            return compose_kinetic(o);
        }
        if *self == Self::Monolith {
            return compose_monolith(o);
        }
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
                    if local.is_multiple_of(2) || crest {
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
                    if !sparse && local.is_multiple_of(2) {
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
