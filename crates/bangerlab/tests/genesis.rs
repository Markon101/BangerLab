use bangerlab::{
    analysis,
    dsp::{Instrument, Kind, Reverb, Stereo, Voice},
    evolve, export,
    graph::{Node, Op, Patch},
    music::{
        self, ComposeOptions, Composer, ControlPoint, ControlTarget, PhraseSearch, Pitch, Score,
    },
    neural::Model,
    render::{self, Options, Sink},
    rng::Rng,
    Result,
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

fn score(seed: u64, bars: u32) -> Score {
    PhraseSearch
        .compose(ComposeOptions {
            seed,
            bars,
            genre: music::blend("cinematic:0.8,hyperpop:0.6", None).unwrap(),
            creativity: 0.6,
            root: Some(53),
        })
        .unwrap()
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "bangerlab-test-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let exe = std::env::current_exe().unwrap();
        let path = exe.parent().unwrap().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn seeds_and_form_replay() {
    assert_eq!(Rng::new(0).next_u64(), 0xe220_a839_7b1d_cdaf);
    for bars in [1, 2, 3, 4, 5, 6, 7, 8, 13, 24, 64, 256] {
        let a = score(9, bars);
        let b = score(9, bars);
        assert_eq!(
            serde_json::to_vec(&a).unwrap(),
            serde_json::to_vec(&b).unwrap()
        );
        assert_eq!(a.sections.iter().map(|s| s.bars).sum::<u32>(), bars);
        assert_eq!(a.harmony.last().unwrap().root, a.root_midi);
        assert_eq!(
            a.tracks[0].notes.last().unwrap().pitch.midi % 12,
            a.root_midi % 12
        );
        assert_eq!(a.tracks.len(), 9);
    }
    assert_ne!(
        serde_json::to_vec(&score(1, 8)).unwrap(),
        serde_json::to_vec(&score(2, 8)).unwrap()
    );
    assert_eq!(
        music::blend("cinematic:2,industrial:3", None).unwrap().bpm,
        music::blend("cinematic:4,industrial:6", None).unwrap().bpm
    );
    assert!(music::blend("cinematic:0,ambient:0", None).is_err());
    assert!(music::blend("cinematic:NaN", None).is_err());
}

fn node(id: &str, op: Op, inputs: &[&str]) -> Node {
    Node {
        id: id.into(),
        op,
        inputs: inputs.iter().map(ToString::to_string).collect(),
    }
}

#[test]
fn graph_feedback_is_causal_and_block_invariant() {
    let patch = Patch {
        schema: 1,
        output: "sum".into(),
        nodes: vec![
            node("sum", Op::Sum, &["src", "delay"]),
            node(
                "delay",
                Op::Delay {
                    samples: 3,
                    gain: 0.75,
                },
                &["sum"],
            ),
            node(
                "src",
                Op::Sine {
                    hz: 1000.0,
                    phase: 0.25,
                },
                &[],
            ),
            node("dead", Op::Noise, &[]),
        ],
    };
    let mut first = patch.compile(8000, 1).unwrap();
    assert_eq!(first.active_nodes(), 3);
    assert_eq!(first.quantum(), 3);
    let mut out = [0.0; 257];
    let mut split = out;
    first.process(&mut out).unwrap();
    let mut second = patch.compile(8000, 1).unwrap();
    for chunk in split.chunks_mut(19) {
        second.process(chunk).unwrap();
    }
    assert_eq!(out, split);
    for i in 0..out.len() {
        let source = ((i as f64 / 8.0 + 0.25).fract() * std::f64::consts::TAU).sin() as f32;
        let want = source + if i >= 3 { 0.75 * out[i - 3] } else { 0.0 };
        assert!((out[i] - want).abs() < 7e-7);
    }
}

#[test]
fn invalid_patch_types_cycles_and_rates_are_rejected() {
    let mut patch = Patch {
        schema: 1,
        output: "audio".into(),
        nodes: vec![
            node(
                "ctrl",
                Op::Lfo {
                    hz: 2.0,
                    period: 16,
                    center: 0.0,
                    depth: 1.0,
                },
                &[],
            ),
            node("audio", Op::Gain { gain: 1.0 }, &["ctrl"]),
        ],
    };
    assert!(patch.compile(48_000, 0).is_err());
    patch.nodes[1].op = Op::Hold;
    assert!(patch.compile(48_000, 0).is_ok());
    patch.nodes[1] = node("audio", Op::Gain { gain: 1.0 }, &["audio"]);
    assert!(patch.compile(48_000, 0).is_err());
    patch.nodes[1] = node(
        "audio",
        Op::Sine {
            hz: 4000.0,
            phase: 0.25,
        },
        &[],
    );
    assert!(patch.compile(8000, 0).is_err());
}

#[derive(Default)]
struct Capture {
    raw: Vec<Stereo>,
    master: Vec<Stereo>,
    stems: Vec<Vec<Stereo>>,
}
impl Sink for Capture {
    fn stem(&mut self, index: usize, data: &[Stereo]) -> Result<()> {
        if index >= self.stems.len() {
            self.stems.resize_with(index + 1, Vec::new);
        }
        self.stems[index].extend_from_slice(data);
        Ok(())
    }
    fn mix(&mut self, raw: &[Stereo], master: &[Stereo]) -> Result<()> {
        self.raw.extend_from_slice(raw);
        self.master.extend_from_slice(master);
        Ok(())
    }
}

#[test]
fn mix_and_stems_are_invariant_across_workers_and_slab_sizes() {
    let score = score(1729, 8);
    let mut one = Capture::default();
    let mut many = Capture::default();
    let a = render::process(
        &score,
        Options {
            rate: 8000,
            threads: 1,
            slab: 517,
            ..Options::default()
        },
        &mut one,
    )
    .unwrap();
    let b = render::process(
        &score,
        Options {
            rate: 8000,
            threads: 8,
            slab: 2048,
            ..Options::default()
        },
        &mut many,
    )
    .unwrap();
    assert_eq!(
        a.frames,
        score.frame(score.total_ticks(), a.rate) + a.rate as usize * 6
    );
    assert_eq!(a.frames, b.frames);
    assert_eq!(one.raw, many.raw);
    assert_eq!(one.master, many.master);
    assert_eq!(one.stems, many.stems);
    for (i, frame) in one.raw.iter().enumerate() {
        let accum = one
            .stems
            .iter()
            .fold([0.0; 2], |[l, r], stem| [l + stem[i][0], r + stem[i][1]]);
        assert_eq!(*frame, accum);
    }
    assert!(a.master_peak > 0.05 && a.master_peak < 1.0);
    assert_eq!(one.master.last().unwrap(), &[0.0; 2]);
}

#[test]
fn renderer_cancels_workers_on_sink_error_and_preflights_limits() {
    struct Broken;
    impl Sink for Broken {
        fn mix(&mut self, _: &[Stereo], _: &[Stereo]) -> Result<()> {
            Err("intentional sink failure".into())
        }
    }
    let a = score(91, 4);
    let err = render::process(
        &a,
        Options {
            rate: 8000,
            threads: 8,
            ..Options::default()
        },
        &mut Broken,
    )
    .unwrap_err();
    assert_eq!(err.to_string(), "intentional sink failure");
    assert!(render::process(
        &a,
        Options {
            rate: 192_000,
            slab: 65_536,
            memory_mib: 4,
            ..Options::default()
        },
        &mut Broken
    )
    .unwrap_err()
    .to_string()
    .contains("MiB"));
    let mut bad = a;
    let original = bad.tracks[0].notes[0];
    bad.tracks[0].notes = vec![original; 129];
    assert!(render::process(&bad, Options::default(), &mut Broken)
        .unwrap_err()
        .to_string()
        .contains("128 simultaneous"));
}

#[test]
fn pitch_envelope_and_fft_have_independent_references() {
    let rate = 8192;
    let mut voice = Voice::new(
        Instrument::preset(Kind::Bass),
        rate,
        128.0,
        32,
        7000,
        125,
        12,
    );
    let mut frames = vec![[0.0; 2]; 8192];
    voice.render(0, &mut frames, [0.8; 2], None);
    assert_eq!(frames[31], [0.0; 2]);
    assert_eq!(frames[voice.end - 1], [0.0; 2]);
    let energy = |hz: f64| {
        let (real, imag) =
            frames[1024..5120]
                .iter()
                .enumerate()
                .fold((0.0, 0.0), |(r, i), (k, s)| {
                    let w = std::f64::consts::TAU * hz * k as f64 / f64::from(rate);
                    (r + f64::from(s[0]) * w.cos(), i + f64::from(s[0]) * w.sin())
                });
        real * real + imag * imag
    };
    assert!(energy(128.0) > 1000.0 * energy(130.0));
    assert!(
        (Pitch {
            midi: 69,
            cents: 1200
        }
        .hz()
            - 880.0)
            .abs()
            < 1e-5
    );

    let tmp = Scratch::new();
    let wav = tmp.0.join("sine.wav");
    let mut file = export::float_wav(&wav, rate).unwrap();
    for i in 0..8192 {
        let x = 0.4 * (std::f32::consts::TAU * 256.0 * i as f32 / rate as f32).sin();
        export::samples(&mut file, &[[x, -x]]).unwrap();
    }
    file.finalize().unwrap();
    let stats = analysis::wav(&wav).unwrap();
    assert_eq!(stats.strongest_bin_hz.unwrap(), 256.0);
    assert!((stats.spectral_centroid_hz.unwrap() - 256.0).abs() < 0.03);
    assert!((stats.rms[0] - 0.4 * 0.5f64.sqrt()).abs() < 1e-6);
    assert!((stats.stereo_correlation.unwrap() + 1.0).abs() < 1e-9);
}

#[test]
fn bundle_finalizes_all_formats_and_reports_midi_rounding() {
    let tmp = Scratch::new();
    let mut a = score(9, 2);
    a.tracks[0].notes[0].pitch.cents = -31;
    let out = tmp.0.join("bundle");
    let info = export::bundle(
        &out,
        &a,
        Options {
            rate: 8000,
            ..Options::default()
        },
        true,
    )
    .unwrap();
    let manifest: serde_json::Value = bangerlab::load_json(&out.join("manifest.json")).unwrap();
    assert_eq!(manifest["midi_notes_rounded"], 1);
    let bytes = fs::read(out.join("score.mid")).unwrap();
    assert_eq!(&bytes[..14], b"MThd\0\0\0\x06\0\x01\0\x0a\x03\xc0");
    let mut pos = 14;
    let mut chunks = 0;
    while pos < bytes.len() {
        assert_eq!(&bytes[pos..pos + 4], b"MTrk");
        let len = u32::from_be_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        pos += 8 + len;
        assert_eq!(&bytes[pos - 3..pos], &[0xff, 0x2f, 0]);
        chunks += 1;
    }
    assert_eq!((pos, chunks), (bytes.len(), 10));
    for entry in manifest["stems"].as_array().unwrap() {
        let reader = hound::WavReader::open(out.join(entry.as_str().unwrap())).unwrap();
        assert_eq!(reader.duration() as usize, info.frames);
    }
    assert!(export::bundle(&out, &a, Options::default(), false).is_err());
}

#[test]
fn fitting_beats_controls_and_harmonic_archive_preserves_lineage() {
    for seed in [1, 41, 1729] {
        let (_, report) = Model::fit(seed);
        assert!(report.validation_mse < 0.45 * report.fundamental_validation_mse);
        assert!(report.validation_mse < 0.15 * report.unfitted_validation_mse);
    }
    let a = evolve::search(1729, 10, 6).unwrap();
    let b = evolve::search(1729, 10, 6).unwrap();
    assert_eq!(
        serde_json::to_vec(&a).unwrap(),
        serde_json::to_vec(&b).unwrap()
    );
    assert!(a.occupancy.windows(2).all(|pair| pair[1] >= pair[0]));
    for g in &a.lineage {
        if let Some(p) = g.parent {
            assert!(p < g.id && a.lineage.iter().any(|g| g.id == p));
        }
    }
    for elite in &a.elites {
        elite
            .genome
            .patch(110.0)
            .unwrap()
            .compile(48_000, 0)
            .unwrap();
    }
}

#[test]
fn four_minute_render_streams_under_the_engine_budget() {
    struct Count(usize);
    impl Sink for Count {
        fn mix(&mut self, raw: &[Stereo], master: &[Stereo]) -> Result<()> {
            assert_eq!(raw.len(), master.len());
            self.0 += raw.len();
            Ok(())
        }
    }
    let a = score(42, 128);
    let mut sink = Count(0);
    let report = render::process(
        &a,
        Options {
            rate: 8000,
            threads: 4,
            slab: 4096,
            memory_mib: 16,
        },
        &mut sink,
    )
    .unwrap();
    assert!(report.frames >= 8_000 * 240);
    assert_eq!(sink.0, report.frames);
    assert!(report.estimated_engine_memory_bytes < 16 * 1024 * 1024);
    assert!(report.master_peak > 0.08 && report.master_peak < 1.0);
}

#[test]
fn orbit_tracks_pitch_and_replays_across_block_boundaries() {
    let rate = 8192;
    for hz in [128.0, 1024.0, 3072.0] {
        let inst = Instrument::preset(Kind::Orbit);
        let voice = || Voice::new(inst, rate, hz, 0, 8192, 110, 8173);
        let mut all = vec![[0.0; 2]; 8192];
        voice().render(0, &mut all, [1.0; 2], None);
        let mut split = all.clone();
        split.fill([0.0; 2]);
        let mut other = voice();
        for (i, chunk) in split.chunks_mut(113).enumerate() {
            other.render(i * 113, chunk, [1.0; 2], None);
        }
        assert_eq!(all, split);
        let magnitude = |frequency: f32| {
            let mut z = [0.0f64; 2];
            for (i, sample) in all[4096..5120].iter().enumerate() {
                let phase =
                    std::f64::consts::TAU * i as f64 * f64::from(frequency) / f64::from(rate);
                z[0] += f64::from(sample[0]) * phase.cos();
                z[1] += f64::from(sample[0]) * phase.sin();
            }
            z[0].hypot(z[1])
        };
        assert!(magnitude(hz) > 20.0 * magnitude(hz - 32.0));
        assert!(all.iter().any(|s| (s[0] - s[1]).abs() > 0.02));
    }
}

#[test]
fn conductor_integrates_across_meters_and_holds() {
    use music::TimingChange;
    let mut s = score(8, 3);
    s.schema = 2;
    s.tempo_us = 500000;
    s.timing = vec![
        TimingChange {
            bar: 1,
            meter: [7, 8],
            tempo_us: 400000,
        },
        TimingChange {
            bar: 2,
            meter: [5, 4],
            tempo_us: 600000,
        },
    ];
    s.harmony.clear();
    for t in &mut s.tracks {
        t.notes.clear();
    }
    let note = music::Note {
        tick: 3800,
        duration: 3500,
        pitch: Pitch { midi: 60, cents: 0 },
        velocity: 99,
        glide_cents: 0,
        glide_ms: 0,
    };
    s.tracks[0].notes.push(note);
    s.validate().unwrap();
    assert_eq!(s.total_ticks(), 12000);
    assert_eq!(s.frame(3840, 48000), 96000);
    assert_eq!(s.frame(7200, 48000), 163200);
    assert_eq!(s.frame(7300, 48000) - s.frame(3800, 48000), 71200);
    s.set_gates(None, Some(240)).unwrap();
    assert_eq!(s.tracks[0].notes[0].duration, 3600);
    s.set_gates(Some(1900), None).unwrap();
    assert_eq!(s.tracks[0].notes[0].duration, 1900);
    assert_eq!(s.tracks[0].notes[0].tick, 3800);
    assert!(s.set_gates(Some(10), Some(5)).is_err());
    s.timing[1].bar = 1;
    assert!(s.validate().is_err());
}

#[test]
fn atlas_forms_and_sustained_voices_replay() {
    for composer in [
        music::atlas::Atlas::Slingshot,
        music::atlas::Atlas::Nocturne,
    ] {
        for bars in [1, 3, 8, 48, 256] {
            let s = composer
                .compose(ComposeOptions {
                    seed: 51,
                    bars,
                    genre: music::blend("hyperpop", None).unwrap(),
                    creativity: 0.7,
                    root: None,
                })
                .unwrap();
            if bars >= 48 {
                assert!(s.tracks[2]
                    .notes
                    .iter()
                    .any(|n| n.duration > 2 * music::BAR));
                assert!(s.timing.len() > 5);
            }
        }
    }
    for kind in [Kind::CrossPm, Kind::Formant] {
        let make = || Voice::new(Instrument::preset(kind), 8000, 220.0, 0, 80000, 116, 15);
        let mut reference = vec![[0.0; 2]; 82000];
        let mut split = reference.clone();
        make().render(0, &mut reference, [0.8; 2], None);
        let mut voice = make();
        for (i, chunk) in split.chunks_mut(127).enumerate() {
            voice.render(i * 127, chunk, [0.8; 2], None);
        }
        assert_eq!(reference, split);
        assert!(split.iter().flatten().all(|x| x.is_finite()));
        assert!(split[72000..79000].iter().any(|s| s[0].abs() > 0.05));
    }
}

#[test]
fn reverb_glides_automation_and_kinetic_replay() {
    #[derive(Default)]
    struct Capture {
        stems: Vec<Vec<Stereo>>,
        raw: Vec<Stereo>,
        master: Vec<Stereo>,
    }
    impl Sink for Capture {
        fn stem(&mut self, index: usize, data: &[Stereo]) -> Result<()> {
            if self.stems.len() <= index {
                self.stems.resize_with(index + 1, Vec::new);
            }
            self.stems[index].extend_from_slice(data);
            Ok(())
        }
        fn mix(&mut self, raw: &[Stereo], master: &[Stereo]) -> Result<()> {
            self.raw.extend_from_slice(raw);
            self.master.extend_from_slice(master);
            Ok(())
        }
    }

    for bars in [1, 3, 8, 48, 64, 256] {
        let s = music::atlas::Atlas::Kinetic
            .compose(ComposeOptions {
                seed: 4099,
                bars,
                genre: music::blend("hyperpop:0.85,progressive:0.15", None).unwrap(),
                creativity: 0.8,
                root: Some(57),
            })
            .unwrap();
        if bars >= 48 {
            assert!(s.tracks.iter().any(|t| t.reverb > 0.0));
            assert!(s.tracks.iter().any(|t| !t.automation.is_empty()));
            assert!(s
                .tracks
                .iter()
                .flat_map(|t| &t.notes)
                .any(|n| n.glide_cents != 0));
            assert!(s
                .tracks
                .iter()
                .any(|t| t.instrument.kind == Kind::Crash && !t.notes.is_empty()));
            assert!(s
                .tracks
                .iter()
                .any(|t| t.instrument.kind == Kind::Riser && !t.notes.is_empty()));
            assert!(s.timing.len() > 5);
            assert!(s.tracks[2]
                .notes
                .iter()
                .any(|n| n.duration > 2 * music::BAR));
        }
    }

    // Worker & slab invariance with reverb + automation + glides.
    let k = music::atlas::Atlas::Kinetic
        .compose(ComposeOptions {
            seed: 4099,
            bars: 16,
            genre: music::blend("hyperpop:0.85,progressive:0.15", None).unwrap(),
            creativity: 0.8,
            root: Some(57),
        })
        .unwrap();
    let mut single = Capture::default();
    let mut multi = Capture::default();
    render::process(
        &k,
        Options {
            rate: 8000,
            threads: 1,
            memory_mib: 96,
            slab: 517,
        },
        &mut single,
    )
    .unwrap();
    render::process(
        &k,
        Options {
            rate: 8000,
            threads: 4,
            memory_mib: 96,
            slab: 4096,
        },
        &mut multi,
    )
    .unwrap();
    assert_eq!(single.raw, multi.raw);
    assert_eq!(single.master, multi.master);
    assert_eq!(single.stems.len(), k.tracks.len() + 1);
    assert_eq!(single.stems, multi.stems);
    let reverb_stem = single.stems.last().unwrap();
    assert!(reverb_stem.iter().flatten().all(|x| x.is_finite()));
    assert!(reverb_stem.iter().flatten().any(|x| x.abs() > 1e-4));

    // Voice block invariance for Crash, Riser, glides and control automation.
    for kind in [Kind::Crash, Kind::Riser] {
        let make = || Voice::new(Instrument::preset(kind), 8000, 220.0, 0, 8000, 118, 29);
        let mut full = vec![[0.0; 2]; 12000];
        let mut split = full.clone();
        make().render(0, &mut full, [0.8; 2], None);
        let mut v = make();
        for (i, chunk) in split.chunks_mut(127).enumerate() {
            v.render(i * 127, chunk, [0.8; 2], None);
        }
        assert_eq!(full, split);
        assert!(split.iter().flatten().all(|x| x.is_finite()));
        assert!(split.iter().flatten().any(|x| x.abs() > 0.05));
    }
    for kind in [Kind::Orbit, Kind::Formant] {
        for glide in [-1200, 700] {
            let make = || {
                Voice::new(Instrument::preset(kind), 8000, 220.0, 0, 8000, 116, 17)
                    .with_glide(glide, 80)
            };
            let mut full = vec![[0.0; 2]; 10000];
            let mut split = full.clone();
            make().render(0, &mut full, [0.8; 2], None);
            let mut v = make();
            for (i, chunk) in split.chunks_mut(127).enumerate() {
                v.render(i * 127, chunk, [0.8; 2], None);
            }
            assert_eq!(full, split);
            assert!(split.iter().flatten().all(|x| x.is_finite()));
        }
    }
    for kind in [Kind::Formant, Kind::Bass] {
        let make = || Voice::new(Instrument::preset(kind), 8000, 110.0, 0, 8000, 112, 7);
        let tone: Vec<f32> = (0..8000).map(|i| i as f32 / 8000.0).collect();
        let motion: Vec<f32> = (0..8000).map(|i| 1.0 - i as f32 / 8000.0).collect();
        let mut full = vec![[0.0; 2]; 8000];
        let mut split = full.clone();
        make().render_controlled(0, &mut full, [0.8; 2], None, Some((&tone, &motion)));
        let mut v = make();
        for (i, chunk) in split.chunks_mut(127).enumerate() {
            let lo = i * 127;
            let hi = lo + chunk.len();
            v.render_controlled(
                lo,
                chunk,
                [0.8; 2],
                None,
                Some((&tone[lo..hi], &motion[lo..hi])),
            );
        }
        assert_eq!(full, split);
        assert!(split.iter().flatten().all(|x| x.is_finite()));
    }

    // Standalone Reverb impulse decay, stereo decorrelation & block invariance.
    let mut impulse = vec![[0.0; 2]; 24000];
    impulse[0] = [1.0, 0.5];
    let mut rev_full = vec![[0.0; 2]; 24000];
    let mut rev_split = vec![[0.0; 2]; 24000];
    Reverb::new(8000).process(&impulse, &mut rev_full);
    let mut rev = Reverb::new(8000);
    for (in_chunk, out_chunk) in impulse.chunks(127).zip(rev_split.chunks_mut(127)) {
        rev.process(in_chunk, out_chunk);
    }
    assert_eq!(rev_full, rev_split);
    assert!(rev_full.iter().flatten().all(|x| x.is_finite()));
    assert!(rev_full.iter().any(|s| (s[0] - s[1]).abs() > 1e-3));
    let early_rms = (rev_full[..2000]
        .iter()
        .map(|s| f64::from(s[0] * s[0] + s[1] * s[1]))
        .sum::<f64>()
        / 4000.0)
        .sqrt();
    let late_rms = (rev_full[22000..24000]
        .iter()
        .map(|s| f64::from(s[0] * s[0] + s[1] * s[1]))
        .sum::<f64>()
        / 4000.0)
        .sqrt();
    assert!(early_rms > 0.002 && late_rms < early_rms * 0.01);

    // Schema & validation negative checks.
    let mut bad = k.clone();
    bad.tracks[0].reverb = 1.2;
    assert!(bad.validate().is_err());

    let mut bad = k.clone();
    bad.tracks[0].notes[0].glide_cents = 3000;
    assert!(bad.validate().is_err());

    let mut bad = k.clone();
    bad.tracks[0].automation = vec![
        ControlPoint {
            tick: 0,
            target: ControlTarget::Tone,
            value: 0.2,
        },
        ControlPoint {
            tick: 0,
            target: ControlTarget::Tone,
            value: 0.8,
        },
    ];
    assert!(bad.validate().is_err());

    let mut bad_s1 = score(7, 4);
    bad_s1.tracks[0].reverb = 0.2;
    assert!(bad_s1.validate().is_err());

    let mut bad_s1 = score(7, 4);
    bad_s1.tracks[0].automation.push(ControlPoint {
        tick: 0,
        target: ControlTarget::Gain,
        value: 0.5,
    });
    assert!(bad_s1.validate().is_err());

    let mut bad_s1 = score(7, 4);
    bad_s1.tracks[0].notes[0].glide_cents = -200;
    assert!(bad_s1.validate().is_err());
}
