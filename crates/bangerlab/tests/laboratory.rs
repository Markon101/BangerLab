use bangerlab::{
    atlas,
    composer_evo::{self, GroundingMode},
    dsp::{Instrument, Kind, Stereo, Voice},
    export,
    foundry::{self, CurriculumStage, GenerativeRecipe},
    frontier::{
        self,
        equation::{Equation, Expression, Unit},
        primitives::{modular_bootstrap_lambda, SpectralCurve},
    },
    load_json,
    music::{
        atlas::Atlas, variation, ComposeOptions, Composer, PhraseSearch, Room, RoomMode, Score, PPQ,
    },
    oracle::{self, CandidateItem, FeedbackLabel, PreferenceLedger, RatingRecord},
    render::{self, Options, Sink},
    rng::Rng,
    SCHEMA,
};
use std::{
    collections::{HashMap, HashSet},
    f32::consts::TAU,
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "bangerlab-lab-test-{}-{}",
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
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct NullSink;
impl Sink for NullSink {
    fn mix(&mut self, _: &[Stereo], _: &[Stereo]) -> bangerlab::Result<()> {
        Ok(())
    }
}

#[test]
fn room_preserves_legacy_reverb_and_delays_only_the_send() {
    #[derive(Default, PartialEq, Debug)]
    struct Capture {
        dry: Vec<Stereo>,
        wet: Vec<Stereo>,
        raw: Vec<Stereo>,
        master: Vec<Stereo>,
    }

    impl Sink for Capture {
        fn stem(&mut self, index: usize, samples: &[Stereo]) -> bangerlab::Result<()> {
            if index == 2 {
                self.wet.extend_from_slice(samples);
            } else if index == 0 {
                self.dry.extend_from_slice(samples);
            }
            Ok(())
        }

        fn mix(&mut self, raw: &[Stereo], master: &[Stereo]) -> bangerlab::Result<()> {
            self.raw.extend_from_slice(raw);
            self.master.extend_from_slice(master);
            Ok(())
        }
    }

    let rate = 8000;
    let mut score = PhraseSearch
        .compose(ComposeOptions {
            seed: 103,
            bars: 8,
            genre: bangerlab::music::blend("cinematic", None).unwrap(),
            creativity: 0.65,
            root: None,
        })
        .unwrap();
    score.tracks.truncate(2);
    let standard = Room {
        mode: RoomMode::Standard,
        decay_s: None,
        damping_hz: None,
        low_cut_hz: None,
        pre_delay_ms: 0,
    };
    score.room = Some(standard);
    assert!(score.validate().is_err(), "schema 1 accepted a room");
    score.schema = 2;
    score.tracks[0].reverb = 0.35;

    let capture = |score: &Score, threads, slab| {
        let mut sink = Capture::default();
        render::process(
            score,
            Options {
                rate,
                threads,
                slab,
                memory_mib: 96,
            },
            &mut sink,
        )
        .unwrap();
        sink
    };
    for (mode, glue) in [(RoomMode::Standard, false), (RoomMode::Hall, true)] {
        score.master_glue = glue;
        score.room = None;
        let implicit = capture(&score, 1, 517);
        score.room = Some(Room { mode, ..standard });
        let explicit = capture(&score, 2, 4096);
        assert!(
            implicit == explicit,
            "explicit stock room changed the default render"
        );
        assert!(explicit.wet.iter().flatten().any(|x| x.abs() > 0.001));
    }

    score.master_glue = false;
    score.room = Some(standard);
    let early = capture(&score, 1, 517);
    score.room = Some(Room {
        pre_delay_ms: 37,
        ..standard
    });
    let delayed = capture(&score, 2, 4096);
    let shift = 296; // 37 ms at 8 kHz
    let end = delayed.wet.len() - 800; // Before the common end fade.
    assert!(early.dry == delayed.dry);
    assert!(delayed.wet[..shift].iter().all(|&x| x == [0.0; 2]));
    assert!(early.wet[..end - shift] == delayed.wet[shift..end]);
    assert_eq!(delayed.master.last(), Some(&[0.0; 2]));

    score.master_glue = true;
    let glued = capture(&score, 1, 517);
    assert!(delayed.raw == glued.raw);
    assert!(delayed.master != glued.master);

    score.room.as_mut().unwrap().decay_s = Some(f32::NAN);
    assert!(score.validate().is_err(), "nonfinite room decay accepted");
}

#[test]
fn cascade_voice_replays_across_blocks_with_glides_and_automation() {
    let rate = 48_000;
    let inst = Instrument::preset(Kind::Cascade);
    let make = || Voice::new(inst, rate, 110.0, 0, 12_000, 110, 1729).with_glide(-500, 120);
    let tone: Vec<f32> = (0..18_000)
        .map(|i| 0.25 + 0.65 * (i as f32 / 18_000.0))
        .collect();
    let motion: Vec<f32> = (0..18_000)
        .map(|i| 0.85 - 0.50 * (i as f32 / 18_000.0))
        .collect();

    let mut full = vec![[0.0; 2]; 18_000];
    let mut split = vec![[0.0; 2]; 18_000];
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
    assert!(full.iter().flatten().all(|x| x.is_finite()));
    let rms = (full
        .iter()
        .map(|s| f64::from(s[0] * s[0] + s[1] * s[1]))
        .sum::<f64>()
        / (2.0 * full.len() as f64))
        .sqrt();
    assert!(rms > 0.02, "cascade voice too quiet: {rms}");

    // Verify integration inside render::process with Kind::Cascade.
    let mut score = Atlas::Kinetic
        .compose(ComposeOptions {
            seed: 1729,
            bars: 4,
            genre: bangerlab::music::blend("hyperpop:0.8,progressive:0.2", None).unwrap(),
            creativity: 0.75,
            root: Some(57),
        })
        .unwrap();
    score.tracks[0].instrument = inst;
    let rep = render::process(&score, Options::default(), &mut NullSink).unwrap();
    assert!(rep.raw_peak.is_finite() && rep.raw_peak > 0.01);
}

#[test]
fn oracle_audio_score_stagnation_equation_audit_and_curation() {
    let dir = Scratch::new();
    let rate = 48_000;

    // 1. Clean sine vs clipped signal.
    let clean_wav = dir.0.join("clean.wav");
    let mut w = export::float_wav(&clean_wav, rate).unwrap();
    for i in 0..rate as usize {
        let s = 0.5 * (TAU * 220.0 * i as f32 / rate as f32).sin();
        export::samples(&mut w, &[[s, s]]).unwrap();
    }
    w.finalize().unwrap();
    let clean_eval = oracle::evaluate_wav(&clean_wav).unwrap();
    assert!(clean_eval.technical.passed);
    assert!(clean_eval.spectral_flatness < 0.1);

    let clipped_wav = dir.0.join("clipped.wav");
    let mut w2 = export::float_wav(&clipped_wav, rate).unwrap();
    for i in 0..rate as usize {
        let s = if i % 40 < 20 { 1.15 } else { -1.15 };
        export::samples(&mut w2, &[[s, s]]).unwrap();
    }
    w2.finalize().unwrap();
    let clipped_eval = oracle::evaluate_wav(&clipped_wav).unwrap();
    assert!(!clipped_eval.technical.passed);
    assert!(!clipped_eval.technical.zero_clip);

    // 2. Conditioning survival self-comparison vs modified WAV.
    let self_cmp = oracle::compare_conditioning(&clean_wav, &clean_wav).unwrap();
    assert!(self_cmp.macro_energy_correlation > 0.999);
    assert!(self_cmp.band_balance_l1_shift < 1e-9);
    let cross_cmp = oracle::compare_conditioning(&clean_wav, &clipped_wav).unwrap();
    assert!(cross_cmp.band_balance_l1_shift > 0.1);

    // 3. Score evaluation: PhraseSearch vs Atlas::Kinetic.
    let genre = bangerlab::music::blend("hyperpop:0.85,progressive:0.15", None).unwrap();
    let kinetic = Atlas::Kinetic
        .compose(ComposeOptions {
            seed: 1729,
            bars: 16,
            genre: genre.clone(),
            creativity: 0.80,
            root: Some(57),
        })
        .unwrap();
    let phrase = PhraseSearch
        .compose(ComposeOptions {
            seed: 1729,
            bars: 16,
            genre,
            creativity: 0.65,
            root: Some(57),
        })
        .unwrap();
    let k_eval = oracle::evaluate_score(&kinetic).unwrap();
    let p_eval = oracle::evaluate_score(&phrase).unwrap();
    assert!(k_eval.unique_meters > 1);
    assert!(k_eval.motif_recurrence > 0.0);
    assert!(p_eval.harmonic_diversity_bits >= 0.0);

    // 4. Held-out equation audit: difference_product should pass cleanly; aliased cubic at high gain shows alias excess.
    let dp_audit = oracle::audit_equation(&Equation::difference_product()).unwrap();
    assert!(dp_audit.all_stable);
    assert!(dp_audit.max_alias_excess_db < 1.0);

    let naive_cubic = Equation {
        schema: SCHEMA,
        expressions: vec![
            Expression::Root,
            Expression::Phase { hz: 0 },
            Expression::Sine { phase: 1 },
            Expression::Constant {
                unit: Unit::Ratio,
                value: 3.5,
            },
            Expression::Gain { audio: 2, ratio: 3 },
            Expression::Ring { a: 4, b: 4 },
            Expression::Ring { a: 5, b: 4 },
        ],
        output: 6,
    };
    let cubic_audit = oracle::audit_equation(&naive_cubic).unwrap();
    assert!(
        cubic_audit.max_alias_excess_db > 5.0 || !cubic_audit.all_stable,
        "expected alias excess or peak violation on un-antialiased high-gain cubic: {cubic_audit:?}"
    );

    // 5. PreferenceLedger atomic persistence + Bayesian ridge curation.
    let ledger_path = dir.0.join("ledger.json");
    let mut ledger = PreferenceLedger::load_or_new(&ledger_path).unwrap();
    assert!(ledger.ratings.is_empty());

    let pool: Vec<CandidateItem> = (0..6)
        .map(|i| CandidateItem {
            id: format!("cand-{i}"),
            artifact: format!("audio/cand-{i}.wav"),
            family_id: Some(format!("fam-{i}")),
            features: vec![
                i as f64 * 0.8,
                (5 - i) as f64 * 0.4,
                10.0 + i as f64,
                0.5,
                0.2,
                0.3,
                0.1 + 0.05 * i as f64,
                0.1,
                0.2,
                3.0 + i as f64,
            ],
            technical_passed: i != 5,
        })
        .collect();

    let cold = oracle::curate(&pool, &ledger, 3).unwrap();
    assert_eq!(cold.rejected_technical, 1);
    assert_eq!(cold.selected.len(), 3);

    ledger.ratings.push(RatingRecord {
        id: "r1".into(),
        artifact: "cand-0".into(),
        rater: "tester".into(),
        label: FeedbackLabel::ThisRocks,
        notes: None,
        provenance: None,
        features: Some(pool[0].features.clone()),
    });
    ledger.ratings.push(RatingRecord {
        id: "r2".into(),
        artifact: "cand-4".into(),
        rater: "tester".into(),
        label: FeedbackLabel::Nahhh,
        notes: None,
        provenance: None,
        features: Some(pool[4].features.clone()),
    });
    ledger.ratings.push(RatingRecord {
        id: "r3".into(),
        artifact: "cand-2".into(),
        rater: "tester".into(),
        label: FeedbackLabel::WeirdButInteresting,
        notes: None,
        provenance: None,
        features: Some(pool[2].features.clone()),
    });
    ledger.save_atomic(&ledger_path).unwrap();
    let reloaded = PreferenceLedger::load_or_new(&ledger_path).unwrap();
    assert_eq!(reloaded.ratings.len(), 3);

    let active = oracle::curate(&pool, &reloaded, 2).unwrap();
    assert_eq!(active.selected.len(), 2);
    // cand-1 is closest to cand-0 (ThisRocks), so exploit_preference should prefer cand-1 over cand-3 (near Nahhh).
    assert_eq!(active.selected[0].id, "cand-1");
}

#[test]
fn foundry_counterfactual_conditioning_zero_leakage_and_replay() {
    let dir = Scratch::new();
    let cf_dir = dir.0.join("cf");
    let m1 = foundry::generate(
        &cf_dir,
        CurriculumStage::Counterfactual,
        1729,
        8000,
        12,
        false,
    )
    .unwrap();
    let cf_dir2 = dir.0.join("cf2");
    let m2 = foundry::generate(
        &cf_dir2,
        CurriculumStage::Counterfactual,
        1729,
        8000,
        12,
        false,
    )
    .unwrap();
    assert_eq!(
        serde_json::to_vec(&m1).unwrap(),
        serde_json::to_vec(&m2).unwrap()
    );

    // Zero family leakage across splits.
    let mut fam_splits: HashMap<&str, _> = HashMap::new();
    for rec in &m1.records {
        if let Some(prev) =
            fam_splits.insert(rec.provenance.family_id.as_str(), rec.provenance.split)
        {
            assert_eq!(prev, rec.provenance.split, "family leaked across splits");
        }
    }

    // Verify exact counterfactual score invariants.
    let base_rec: GenerativeRecipe =
        load_json(&cf_dir.join("recipes/cf-kinetic-base.json")).unwrap();
    let cascade_rec: GenerativeRecipe =
        load_json(&cf_dir.join("recipes/cf-kinetic-timbre-cascade.json")).unwrap();
    let dry_rec: GenerativeRecipe =
        load_json(&cf_dir.join("recipes/cf-kinetic-space-dry.json")).unwrap();

    let (
        GenerativeRecipe::ScoreArrangement { score: base_s, .. },
        GenerativeRecipe::ScoreArrangement {
            score: cascade_s, ..
        },
        GenerativeRecipe::ScoreArrangement { score: dry_s, .. },
    ) = (base_rec, cascade_rec, dry_rec)
    else {
        panic!("expected ScoreArrangement recipes");
    };
    assert_eq!(
        base_s.tracks[0].notes.len(),
        cascade_s.tracks[0].notes.len()
    );
    assert_eq!(cascade_s.tracks[0].instrument.kind, Kind::Cascade);
    assert!(dry_s
        .tracks
        .iter()
        .all(|t| t.reverb == 0.0 && t.space == 0.0));

    // Conditioning curriculum: stagnant 2-bar loop control must have higher stagnation than evolving Kinetic.
    let cond_dir = dir.0.join("cond");
    let cond = foundry::generate(
        &cond_dir,
        CurriculumStage::Conditioning,
        1729,
        8000,
        12,
        false,
    )
    .unwrap();
    let evolving = cond
        .records
        .iter()
        .find(|r| r.id == "cond-kinetic-evolving")
        .unwrap()
        .score_metrics
        .as_ref()
        .unwrap();
    let stagnant = cond
        .records
        .iter()
        .find(|r| r.id == "cond-stagnant-loop-control")
        .unwrap()
        .score_metrics
        .as_ref()
        .unwrap();
    assert!(
        stagnant.melodic_stagnation_index > evolving.melodic_stagnation_index + 0.15,
        "expected stagnant ({}) >> evolving ({})",
        stagnant.melodic_stagnation_index,
        evolving.melodic_stagnation_index
    );

    // Primitives stage + bit-identical recipe replay.
    let prim_dir = dir.0.join("prim");
    let prim =
        foundry::generate(&prim_dir, CurriculumStage::Primitives, 1729, 8000, 6, true).unwrap();
    assert_eq!(prim.records.len(), 6);
    let seen_families: HashSet<_> = prim
        .records
        .iter()
        .map(|r| r.provenance.family_id.as_str())
        .collect();
    assert_eq!(seen_families.len(), 6);

    let first = &prim.records[0];
    let rec_loaded: GenerativeRecipe = load_json(&prim_dir.join(&first.recipe_path)).unwrap();
    let replay_wav = dir.0.join("replay.wav");
    foundry::render_recipe(&rec_loaded, &replay_wav).unwrap();
    let orig_bytes = fs::read(prim_dir.join(first.audio_path.as_ref().unwrap())).unwrap();
    let replay_bytes = fs::read(&replay_wav).unwrap();
    assert_eq!(orig_bytes, replay_bytes);

    // Check Score validate round-trip on stagnant recipe.
    let stag_rec: GenerativeRecipe =
        load_json(&cond_dir.join("recipes/cond-stagnant-loop-control.json")).unwrap();
    if let GenerativeRecipe::ScoreArrangement { score, .. } = stag_rec {
        let _: Score = *score;
    } else {
        panic!("expected ScoreArrangement");
    }
}

#[test]
fn modern_voices_drive_and_monolith_replay_and_validate() {
    let rate = 48_000;
    for kind in [
        Kind::Reese,
        Kind::PunchKick,
        Kind::CrispSnare,
        Kind::SpectralPad,
        Kind::WavePacket,
    ] {
        let inst = Instrument::preset(kind);
        let make = || Voice::new(inst, rate, 110.0, 0, 12_000, 112, 5101).with_glide(-300, 90);
        let tone: Vec<f32> = (0..18_000)
            .map(|i| 0.3 + 0.5 * (i as f32 / 18_000.0))
            .collect();
        let motion: Vec<f32> = (0..18_000)
            .map(|i| 0.8 - 0.4 * (i as f32 / 18_000.0))
            .collect();

        let mut full = vec![[0.0; 2]; 18_000];
        let mut split = vec![[0.0; 2]; 18_000];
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
        assert_eq!(full, split, "block invariance failed for {kind:?}");
        assert!(full.iter().flatten().all(|x| x.is_finite()));
        let rms = (full
            .iter()
            .map(|s| f64::from(s[0] * s[0] + s[1] * s[1]))
            .sum::<f64>()
            / (2.0 * full.len() as f64))
            .sqrt();
        assert!(rms > 0.01, "voice {kind:?} too quiet: {rms}");
    }

    // Schema 1 rejects drive > 0; Schema 2 accepts drive and alters output vs drive == 0.
    let mut bad_s1 = PhraseSearch
        .compose(ComposeOptions {
            seed: 7,
            bars: 4,
            genre: bangerlab::music::blend("cinematic:0.8,hyperpop:0.6", None).unwrap(),
            creativity: 0.6,
            root: Some(53),
        })
        .unwrap();
    bad_s1.tracks[0].drive = 0.25;
    assert!(bad_s1.validate().is_err());

    let mono_a = Atlas::Monolith
        .compose(ComposeOptions {
            seed: 9001,
            bars: 16,
            genre: bangerlab::music::blend("industrial:0.45,cinematic:0.35,hyperpop:0.20", None)
                .unwrap(),
            creativity: 0.82,
            root: Some(38),
        })
        .unwrap();
    let mono_b = Atlas::Monolith
        .compose(ComposeOptions {
            seed: 9001,
            bars: 16,
            genre: bangerlab::music::blend("industrial:0.45,cinematic:0.35,hyperpop:0.20", None)
                .unwrap(),
            creativity: 0.82,
            root: Some(38),
        })
        .unwrap();
    assert_eq!(
        serde_json::to_vec(&mono_a).unwrap(),
        serde_json::to_vec(&mono_b).unwrap()
    );
    let rep = render::process(&mono_a, Options::default(), &mut NullSink).unwrap();
    assert!(rep.raw_peak.is_finite() && rep.raw_peak > 0.05);
    let eval = oracle::evaluate_score(&mono_a).unwrap();
    assert!(eval.melodic_stagnation_index < 0.2);
}

#[test]
fn atlas_inverse_spectrum_and_score_topology() {
    let dir = Scratch::new();
    let rate = 48_000;
    let curve = SpectralCurve::new(1.0, modular_bootstrap_lambda(), 0.25, 20).unwrap();
    let wav_path = dir.0.join("curve.wav");
    let period = f64::from(rate);
    frontier::write_sound(&wav_path, rate, 2.0, |start, buf| {
        for (i, frame) in buf.iter_mut().enumerate() {
            let t = (start + i) as f64 / period;
            let hit = t % 1.0;
            let mut s = 0.0f64;
            for (m, &r) in curve.ratios.iter().enumerate() {
                let hz = 146.83 * r;
                if hz < period * 0.45 {
                    s += (std::f64::consts::TAU * hz * hit).sin()
                        * r.powf(-0.9)
                        * (-hit * (1.8 + 0.1 * m as f64)).exp();
                }
            }
            let v = (s * 0.10) as f32;
            *frame = [v, v];
        }
        Ok(())
    })
    .unwrap();

    let recon_wav = dir.0.join("recon.wav");
    let inv = atlas::invert_spectrum(&wav_path, Some(&recon_wav)).unwrap();
    assert!(recon_wav.exists());
    assert!(
        inv.spectral_curve_lsd_db < inv.harmonic_control_lsd_db,
        "expected SpectralCurve LSD ({}) < harmonic control ({})",
        inv.spectral_curve_lsd_db,
        inv.harmonic_control_lsd_db
    );
    assert!((inv.recovered_root_hz - 146.83).abs() < 25.0);

    let score = Atlas::Monolith
        .compose(ComposeOptions {
            seed: 9001,
            bars: 16,
            genre: bangerlab::music::blend("industrial:0.45,cinematic:0.35,hyperpop:0.20", None)
                .unwrap(),
            creativity: 0.82,
            root: Some(38),
        })
        .unwrap();
    let topo = atlas::analyze_topology(&score).unwrap();
    assert!(topo.active_pitch_classes >= 4);
    assert!(topo.eigenvalues[0].abs() < 1e-9);
    assert!(topo
        .eigenvalues
        .iter()
        .all(|&ev| (0.0..=2.000001).contains(&ev)));
    assert!(topo.fiedler_connectivity > 0.0);
}

#[test]
fn studio_voices_are_finite_non_silent_and_block_invariant() {
    let rate = 48_000u32;
    for kind in [
        Kind::AnalogBrass,
        Kind::PulseBass,
        Kind::GatedSnare,
        Kind::AirChoir,
        Kind::SubBoom,
        Kind::TunedDrop,
        Kind::Rumble,
        Kind::PipeOrgan,
        Kind::GrandPiano,
        Kind::FlueOrgan,
        Kind::ConcertGrand,
    ] {
        let inst = Instrument::preset(kind);
        let make = || Voice::new(inst, rate, 110.0, 0, 24_000, 112, 7711);
        let tone: Vec<f32> = (0..32_000)
            .map(|i| 0.25 + 0.5 * (i as f32 / 32_000.0))
            .collect();
        let motion: Vec<f32> = (0..32_000)
            .map(|i| 0.75 - 0.5 * (i as f32 / 32_000.0))
            .collect();
        let mut full = vec![[0.0; 2]; 32_000];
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
        assert_eq!(full, split, "block invariance failed for {kind:?}");
        assert!(full.iter().flatten().all(|x| x.is_finite()));
        let peak = full.iter().flatten().fold(0.0f32, |m, &x| m.max(x.abs()));
        assert!(
            peak > 0.05 && peak <= 1.2,
            "unexpected peak {peak} for {kind:?}"
        );
    }
}

#[test]
fn musical_memory_and_long_bass_are_replayable_independent_score_edits() {
    let options = || ComposeOptions {
        seed: 12101,
        bars: 48,
        genre: bangerlab::music::blend(
            "cinematic:0.40,ambient:0.25,hyperpop:0.25,industrial:0.10",
            None,
        )
        .unwrap(),
        creativity: 0.76,
        root: Some(37),
    };
    let baseline = Atlas::AfterhoursLegacy.compose(options()).unwrap();
    let (memory, report) = variation::apply(&baseline, true, false).unwrap();
    let (again, _) = variation::apply(&baseline, true, false).unwrap();
    assert_eq!(
        serde_json::to_vec(&memory).unwrap(),
        serde_json::to_vec(&again).unwrap()
    );
    assert_eq!(report.recalls.len(), 2);
    assert_eq!(memory.total_ticks(), baseline.total_ticks());
    let original = &baseline.tracks[0].notes;
    let varied = &memory.tracks[0].notes;
    assert_eq!(original.len(), varied.len());
    for recall in &report.recalls {
        let pitches_in = |notes: &[bangerlab::music::Note], bar, bars| {
            let start = (bar - 1) * PPQ * 4;
            notes
                .iter()
                .filter(|n| (start..start + bars * PPQ * 4).contains(&n.tick))
                .take(recall.notes)
                .map(|n| i16::from(n.pitch.midi))
                .collect::<Vec<_>>()
        };
        let source = pitches_in(original, recall.source_bar, recall.source_bars);
        let returned = pitches_in(varied, recall.return_bar, recall.return_bars);
        assert!(recall.source_bar + 4 <= recall.return_bar);
        assert_eq!(source.len(), recall.notes);
        assert_eq!(
            source
                .into_iter()
                .map(|pitch| pitch + recall.transposition)
                .collect::<Vec<_>>(),
            returned
        );
    }
    for (base, edited) in baseline.tracks[1..].iter().zip(&memory.tracks[1..]) {
        assert_eq!(
            serde_json::to_value(base).unwrap(),
            serde_json::to_value(edited).unwrap()
        );
    }

    let (bass, bass_report) = variation::apply(&baseline, false, true).unwrap();
    let (both, both_report) = variation::apply(&baseline, true, true).unwrap();
    let promoted = Atlas::Afterhours.compose(options()).unwrap();
    assert_eq!(
        serde_json::to_vec(&promoted).unwrap(),
        serde_json::to_vec(&both).unwrap()
    );
    assert!(bass_report.tuned_drops > 0);
    assert!(bass_report.rumble_bars.is_some());
    assert_eq!(both_report.rumble_bars, bass_report.rumble_bars);
    assert_eq!(bass.total_ticks(), baseline.total_ticks());
    let rumble = bass.tracks.last().unwrap();
    assert_eq!(rumble.instrument.kind, Kind::Rumble);
    assert_eq!(rumble.notes.len(), 1);
    assert!(rumble.notes[0].duration >= 2 * PPQ * 4);
    assert_eq!(
        serde_json::to_value(&bass.tracks[0]).unwrap(),
        serde_json::to_value(&baseline.tracks[0]).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&both.tracks[0]).unwrap(),
        serde_json::to_value(&memory.tracks[0]).unwrap()
    );
    assert_eq!(
        serde_json::to_value(&both.tracks[1..]).unwrap(),
        serde_json::to_value(&bass.tracks[1..]).unwrap()
    );
}

#[test]
fn key_strength_preserves_zero_and_adjusts_only_selected_note_targets() {
    use bangerlab::music::{variation, Pitch};

    let mut score = Atlas::Nocturne
        .compose(ComposeOptions {
            seed: 431,
            bars: 8,
            genre: bangerlab::music::blend("ambient", None).unwrap(),
            creativity: 0.6,
            root: Some(50),
        })
        .unwrap();
    let chosen = vec![score.tracks[0].name.clone()];
    score.tracks[0].notes[0].pitch = Pitch {
        midi: 61,
        cents: 35,
    };
    let original = serde_json::to_vec(&score).unwrap();
    assert_eq!(variation::adjust_key(&mut score, 0.0, &chosen).unwrap(), 0);
    assert_eq!(serde_json::to_vec(&score).unwrap(), original);

    let note = score.tracks[0].notes[0];
    let backing = serde_json::to_vec(&score.tracks[1..]).unwrap();
    assert!(variation::adjust_key(&mut score, 1.0, &chosen).unwrap() > 0);
    let adjusted = score.tracks[0].notes[0];
    assert_eq!(adjusted.pitch.cents, 0);
    assert_eq!(
        (adjusted.tick, adjusted.duration, adjusted.glide_cents),
        (note.tick, note.duration, note.glide_cents)
    );
    assert_eq!(serde_json::to_vec(&score.tracks[1..]).unwrap(), backing);
    assert!(variation::adjust_key(&mut score, f32::NAN, &chosen).is_err());
}

#[test]
fn nca_carries_state_across_sections_with_the_same_backing_and_articulation() {
    use bangerlab::music::nca::Nca;

    let options = || ComposeOptions {
        seed: 12101,
        bars: 48,
        genre: bangerlab::music::blend(
            "cinematic:0.40,ambient:0.25,hyperpop:0.25,industrial:0.10",
            None,
        )
        .unwrap(),
        creativity: 0.76,
        root: Some(37),
    };
    let carry = Nca::Carry.compose(options()).unwrap();
    let reset = Nca::ResetSections.compose(options()).unwrap();
    let again = Nca::Carry.compose(options()).unwrap();
    assert_eq!(
        serde_json::to_vec(&carry).unwrap(),
        serde_json::to_vec(&again).unwrap()
    );

    let backing = Atlas::AfterhoursLegacy.compose(options()).unwrap();
    assert_eq!(carry.total_ticks(), backing.total_ticks());
    for variant in [&carry, &reset] {
        assert_eq!(
            serde_json::to_value(&variant.tracks[1..]).unwrap(),
            serde_json::to_value(&backing.tracks[1..]).unwrap()
        );
        assert_eq!(
            serde_json::to_value(&variant.harmony).unwrap(),
            serde_json::to_value(&backing.harmony).unwrap()
        );
        let gates = |score: &Score| {
            score.tracks[0]
                .notes
                .iter()
                .map(|n| (n.tick, n.duration))
                .collect::<Vec<_>>()
        };
        assert_eq!(gates(variant), gates(&backing));
    }

    let boundary = carry.sections[1].start_bar * 4 * PPQ;
    let first = carry.tracks[0].notes.partition_point(|n| n.tick < boundary);
    assert!(first > 0);
    assert_eq!(
        serde_json::to_value(&carry.tracks[0].notes[..first]).unwrap(),
        serde_json::to_value(&reset.tracks[0].notes[..first]).unwrap()
    );
    assert!(carry.tracks[0].notes[first..]
        .iter()
        .zip(&reset.tracks[0].notes[first..])
        .any(|(a, b)| a.pitch.midi != b.pitch.midi));
    let mut pitches = [0; 128];
    for note in &carry.tracks[0].notes {
        pitches[usize::from(note.pitch.midi)] += 1;
    }
    assert!(
        pitches
            .into_iter()
            .all(|count| count * 2 < carry.tracks[0].notes.len()),
        "carried state collapsed most lead events onto one pitch in the audition seed"
    );
}

#[test]
fn nca_warmup_and_step_readout_match_streaming_and_pregen() {
    use bangerlab::music::nca::{Nca, Readout, Settings};

    let options = || ComposeOptions {
        seed: 12101,
        bars: 16,
        genre: bangerlab::music::blend("cinematic", None).unwrap(),
        creativity: 0.76,
        root: Some(37),
    };
    let settings = Settings {
        warmup_steps: 17,
        steps_per_bar: 5,
        readout: Readout::Step,
        ..Settings::default()
    };
    let streaming = Nca::ResetSections.with_settings(settings);
    let cached = Nca::ResetSections.with_settings(Settings {
        pregen_steps: 13,
        ..settings
    });
    let varied = streaming.compose(options()).unwrap();
    let reference = Nca::ResetSections.compose(options()).unwrap();
    assert_eq!(
        serde_json::to_vec(&varied).unwrap(),
        serde_json::to_vec(&cached.compose(options()).unwrap()).unwrap()
    );
    let lead = &varied.tracks[0].notes;
    let original = &reference.tracks[0].notes;
    assert_eq!(lead.len(), original.len());
    assert!(lead.iter().zip(original).all(|(a, b)| {
        (a.tick, a.duration, a.glide_cents, a.glide_ms)
            == (b.tick, b.duration, b.glide_cents, b.glide_ms)
    }));
    assert!(lead
        .iter()
        .zip(original)
        .any(|(a, b)| a.pitch.midi != b.pitch.midi));
    assert_eq!(
        serde_json::to_value(&varied.tracks[1..]).unwrap(),
        serde_json::to_value(&reference.tracks[1..]).unwrap()
    );

    let trace = serde_json::to_value(cached.trace(&reference, 20).unwrap()).unwrap();
    let streamed_trace = serde_json::to_value(streaming.trace(&reference, 20).unwrap()).unwrap();
    assert_eq!(trace["warmup"].as_array().unwrap().len(), 17);
    assert_eq!(trace["pregenerated_steps"], 13);
    let song = trace["song"].as_array().unwrap();
    let streamed_song = streamed_trace["song"].as_array().unwrap();
    assert_eq!(song.len(), 20);
    assert_eq!(song[12]["pregenerated"], true);
    assert_eq!(song[13]["pregenerated"], false);
    assert!(song
        .iter()
        .zip(streamed_song)
        .all(|(a, b)| a["state"] == b["state"]));
    assert!(song.iter().any(|s| s["section_reset"] == true));
    let initial = &trace["initial_state"];
    assert_ne!(initial, &trace["warmup"][16]);
}

#[test]
fn afterhours_and_colossus_determinism_and_schema1_guards() {
    #[derive(Default)]
    struct Capture {
        raw: Vec<Stereo>,
        master: Vec<Stereo>,
    }
    impl Sink for Capture {
        fn mix(&mut self, raw: &[Stereo], master: &[Stereo]) -> bangerlab::Result<()> {
            self.raw.extend_from_slice(raw);
            self.master.extend_from_slice(master);
            Ok(())
        }
    }

    for (composer, genre_spec, root) in [
        (
            Atlas::Afterhours,
            "cinematic:0.4,ambient:0.25,hyperpop:0.25,industrial:0.1",
            Some(37),
        ),
        (
            Atlas::Colossus,
            "cinematic:0.55,ambient:0.3,industrial:0.15",
            Some(38),
        ),
    ] {
        let score = composer
            .compose(ComposeOptions {
                seed: 12101,
                bars: 16,
                genre: bangerlab::music::blend(genre_spec, None).unwrap(),
                creativity: 0.76,
                root,
            })
            .unwrap();
        assert!(score.master_glue);
        assert!(score.tracks.iter().any(|t| t.chorus > 0.0));
        assert!(score.tracks.iter().any(|t| t.delay > 0.0));
        assert!(score.tracks.iter().any(|t| t.hpf_hz > 0.0));
        assert!(score.tracks.iter().any(|t| t.air > 0.0));

        let mut single = Capture::default();
        let mut multi = Capture::default();
        let rep1 = render::process(
            &score,
            Options {
                rate: 16_000,
                threads: 1,
                memory_mib: 128,
                slab: 517,
            },
            &mut single,
        )
        .unwrap();
        let rep4 = render::process(
            &score,
            Options {
                rate: 16_000,
                threads: 4,
                memory_mib: 128,
                slab: 4096,
            },
            &mut multi,
        )
        .unwrap();
        assert_eq!(single.raw, multi.raw);
        assert_eq!(single.master, multi.master);
        assert_eq!(single.master.last().copied(), Some([0.0, 0.0]));
        let n = single.master.len().max(1) as f64;
        let dc_l = single
            .master
            .iter()
            .map(|s| f64::from(s[0]))
            .sum::<f64>()
            .abs()
            / n;
        let dc_r = single
            .master
            .iter()
            .map(|s| f64::from(s[1]))
            .sum::<f64>()
            .abs()
            / n;
        assert!(
            dc_l <= 0.005 && dc_r <= 0.005,
            "excessive master DC: {dc_l}, {dc_r}"
        );
        assert!(rep1.raw_peak.is_finite() && rep1.master_peak.is_finite());
        assert!(rep4.master_peak > 0.05 && rep4.master_peak < 1.0);
    }

    // Schema 1 must reject studio effects and master_glue.
    let mut legacy = PhraseSearch
        .compose(ComposeOptions {
            seed: 1729,
            bars: 4,
            genre: bangerlab::music::blend("cinematic:0.8,hyperpop:0.6", None).unwrap(),
            creativity: 0.65,
            root: None,
        })
        .unwrap();
    legacy.master_glue = true;
    assert!(legacy.validate().is_err());
    legacy.master_glue = false;
    legacy.tracks[0].chorus = 0.2;
    assert!(legacy.validate().is_err());
}

#[test]
fn founding_genotypes_validate_compose_and_render_deterministically() {
    #[derive(Default)]
    struct Capture {
        raw: Vec<Stereo>,
        master: Vec<Stereo>,
    }
    impl Sink for Capture {
        fn mix(&mut self, raw: &[Stereo], master: &[Stereo]) -> bangerlab::Result<()> {
            self.raw.extend_from_slice(raw);
            self.master.extend_from_slice(master);
            Ok(())
        }
    }

    let founders = composer_evo::founding_population();
    assert_eq!(founders.len(), 5);
    let genre = bangerlab::music::blend("cinematic:0.5,ambient:0.25,hyperpop:0.25", None).unwrap();
    for f in &founders {
        f.validate().unwrap();
        let s = f
            .compose(ComposeOptions {
                seed: 777,
                bars: 12,
                genre: genre.clone(),
                creativity: 0.72,
                root: None,
            })
            .unwrap();
        let mut c1 = Capture::default();
        let mut c4 = Capture::default();
        let rep = render::process(
            &s,
            Options {
                rate: 16_000,
                threads: 1,
                memory_mib: 128,
                slab: 517,
            },
            &mut c1,
        )
        .unwrap();
        render::process(
            &s,
            Options {
                rate: 16_000,
                threads: 4,
                memory_mib: 128,
                slab: 4096,
            },
            &mut c4,
        )
        .unwrap();
        assert_eq!(c1.raw, c4.raw);
        assert_eq!(c1.master, c4.master);
        assert!(rep.master_peak.is_finite() && rep.master_peak > 0.05);
    }
}

#[test]
fn structural_mutation_and_crossover_preserve_validity_and_ancestry() {
    let founders = composer_evo::founding_population();
    let mut rng = Rng::new(98765);
    for mode in [
        GroundingMode::Grounded,
        GroundingMode::Adaptive,
        GroundingMode::Exploratory,
        GroundingMode::Frontier,
    ] {
        let mut child = composer_evo::mutate(&founders[0], &mut rng, mode, 1, 0);
        child.validate().unwrap();
        assert_eq!(child.generation, 1);
        assert_eq!(child.parents, vec![founders[0].id.clone()]);
        assert!(!child.mutations.is_empty());
        child = composer_evo::mutate(&child, &mut rng, mode, 2, 1);
        child.validate().unwrap();
        assert_eq!(child.generation, 2);
    }
    let cross = composer_evo::crossover(
        &founders[0],
        &founders[1],
        &mut rng,
        GroundingMode::Adaptive,
        2,
        3,
    );
    cross.validate().unwrap();
    assert_eq!(
        cross.parents,
        vec![founders[0].id.clone(), founders[1].id.clone()]
    );
    let score = cross
        .compose(ComposeOptions {
            seed: 555,
            bars: 16,
            genre: bangerlab::music::blend("cinematic:0.6,industrial:0.4", None).unwrap(),
            creativity: 0.75,
            root: None,
        })
        .unwrap();
    assert!(!score.tracks.is_empty());
}

#[test]
fn bounded_composer_evolution_populates_four_archives_and_ledger() {
    let dir = Scratch::new();
    let out = dir.0.join("evo");
    let report = composer_evo::evolve_composers(&out, GroundingMode::Adaptive, 2, 6, 4242).unwrap();
    assert_eq!(report.archives.len(), 4);
    assert!(report.evaluations >= 6);
    assert!(out.join("ledger.json").exists());
    for entry in &report.archives {
        let gpath = out.join(&entry.genotype_file);
        assert!(gpath.exists(), "missing archive genotype {:?}", gpath);
        let loaded: composer_evo::ComposerGenotype = load_json(&gpath).unwrap();
        loaded.validate().unwrap();
    }
}

#[test]
fn replies_respect_overlapping_calls_and_schema() {
    let mut score = PhraseSearch
        .compose(ComposeOptions {
            seed: 103,
            bars: 8,
            genre: bangerlab::music::blend("cinematic", None).unwrap(),
            creativity: 0.65,
            root: None,
        })
        .unwrap();
    score
        .tracks
        .retain(|t| !t.instrument.kind.percussion() && !t.notes.is_empty());
    score.tracks.truncate(1);
    score.sections.truncate(1);
    score.sections[0].bars = score.bars;
    let lead = &mut score.tracks[0];
    let name = lead.name.clone();
    let mut n = lead.notes[0];
    n.tick = 0;
    n.duration = PPQ * 5;
    n.pitch.midi = 64;
    lead.notes = vec![n];
    n.tick = PPQ;
    n.duration = PPQ;
    n.pitch.midi = 69;
    lead.notes.push(n);
    for schema in [1, 2] {
        score.schema = schema;
        let varied = variation::reply(&score, &name, 2 * PPQ).unwrap();
        let part = &varied.tracks[1];
        assert_eq!(part.notes.len(), 3);
        assert_eq!(part.notes[0].tick, 5 * PPQ + PPQ / 4);
        assert!(part.notes[0].pitch.midi < 69);
        assert_eq!(part.automation.is_empty(), schema == 1);
        assert_eq!(part.notes[1].glide_ms > 0, schema == 2);
        assert_eq!(
            serde_json::to_vec(&varied.tracks[0]).unwrap(),
            serde_json::to_vec(&score.tracks[0]).unwrap()
        );
    }
    assert!(variation::reply(&score, &name, score.total_ticks()).is_err());
    score.tracks[0].notes.truncate(1);
    assert!(variation::reply(&score, &name, 2 * PPQ).is_err());
}

#[test]
fn ensemble_uses_held_pitches_and_preserves_time_and_rhythm_section() {
    use bangerlab::music::ensemble::arrange;
    let mut score: Score = load_json(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../presets/composition/prism-relay.json")
            .as_path(),
    )
    .unwrap();
    let mut note = score.tracks[0].notes[0];
    note.pitch.midi = 65;
    note.velocity = 80;
    note.tick = 0;
    note.duration = PPQ * 2;
    let mut short = note;
    short.tick = PPQ / 2;
    short.duration = PPQ / 4;
    score.tracks[0].notes = vec![note, short];
    note.duration = PPQ / 2;
    let mut far = note;
    far.pitch.midi = 86;
    score.tracks[1].notes = vec![note, far];
    note.tick = PPQ;
    score.tracks[1].notes.push(note);
    note.tick = 2 * PPQ;
    score.tracks[1].notes.push(note);
    score.tracks[2].notes = vec![note];
    let bytes = |s: &Score| serde_json::to_vec(s).unwrap();
    assert_eq!(
        bytes(&score),
        bytes(&arrange(&score, "ribbon", "answer", 0.0).unwrap().0)
    );
    for bad in [f32::NAN, -0.01, 1.1] {
        assert!(arrange(&score, "ribbon", "answer", bad).is_err());
    }
    for bad in ["kick", "missing", "RIBBON", "rubber"] {
        assert!(arrange(&score, "ribbon", bad, 1.0).is_err());
    }
    let (mut out, _) = arrange(&score, "ribbon", "answer", 1.0).unwrap();
    let notes = &out.tracks[1].notes;
    assert!(notes[0].velocity < notes[2].velocity && notes[2].velocity < 80);
    assert_eq!(notes[1].velocity, 80);
    assert!(notes[3].velocity > 80);
    assert!(out.tracks[2].notes[0].velocity < 80);
    for (a, b) in out.tracks.iter_mut().zip(&score.tracks) {
        if !matches!(
            a.name.as_str(),
            "ribbon" | "rubber" | "kick" | "foil" | "clap" | "lift"
        ) {
            for (x, y) in a.notes.iter_mut().zip(&b.notes) {
                x.velocity = y.velocity;
            }
        }
    }
    assert_eq!(bytes(&out), bytes(&score));
}

#[test]
fn dialogue_trades_motifs_without_overwriting_or_crossing_stops() {
    use bangerlab::music::{dialogue::compose, BAR};
    let score: Score = load_json(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../presets/composition/prism-relay.json"),
    )
    .unwrap();
    let run = |density| compose(&score, "ribbon", "answer", density);
    let bytes = |s: &Score| serde_json::to_vec(s).unwrap();
    let (control, empty) = run(0.0).unwrap();
    assert!(empty.is_empty());
    assert_eq!(bytes(&control), bytes(&score));
    for bad in [f32::NAN, -0.1, 1.01] {
        assert!(run(bad).is_err());
    }
    for bad in ["kick", "ribbon", "missing"] {
        assert!(compose(&score, "ribbon", bad, 1.0).is_err());
    }
    let (mut output, report) = run(1.0).unwrap();
    assert_eq!(bytes(&output), bytes(&run(1.0).unwrap().0));
    assert!(report.iter().any(|x| x.pickup));
    assert!(report.iter().any(|x| x.simultaneous_notes > 0));
    for name in ["ribbon", "answer"] {
        assert!(report.iter().any(|x| x.from == name));
    }
    assert!(report.iter().any(|x| x.compact));
    assert!(report
        .windows(2)
        .all(|w| w[0].to != w[1].to
            || w[1].response[0].tick / BAR >= w[0].response[0].tick / BAR + 3));
    for x in report {
        let caller = score.tracks.iter().find(|t| t.name == x.from).unwrap();
        let track = output.tracks.iter_mut().find(|t| t.name == x.to).unwrap();
        assert!(x.source[2].tick < x.response[0].tick);
        let section = score
            .sections
            .iter()
            .rev()
            .find(|s| s.start_bar * BAR <= x.response[0].tick)
            .unwrap();
        for n in x.response {
            let end = n.tick + n.duration;
            for held in caller
                .notes
                .iter()
                .filter(|p| p.tick < end && p.tick + p.duration > n.tick)
            {
                assert!(matches!(
                    held.pitch.midi.abs_diff(n.pitch.midi) % 12,
                    3 | 4 | 5 | 7 | 8 | 9
                ));
            }
            assert!(end + 2 * PPQ <= (section.start_bar + section.bars) * BAR);
            let chord = score
                .harmony
                .iter()
                .rev()
                .find(|c| c.tick <= n.tick)
                .unwrap();
            assert!(chord.voicing.iter().any(|p| p % 12 == n.pitch.midi % 12));
            let i = track.notes.iter().position(|p| p.tick == n.tick).unwrap();
            track.notes.remove(i);
            assert!(track
                .notes
                .iter()
                .all(|p| p.tick >= end || p.tick + p.duration <= n.tick));
        }
    }
    assert_eq!(bytes(&output), bytes(&score));
}

#[test]
fn reprise_transfers_intervals_and_keeps_original_performances() {
    use bangerlab::music::{reprise::compose, SectionKind, BAR};
    let score: Score = load_json(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../presets/composition/prism-relay.json"),
    )
    .unwrap();
    let piano = Instrument::preset(Kind::ConcertGrand);
    let run = |s: &Score| compose(s, "ribbon", 0, 2, piano, 0.45, false);
    let (mut output, memory) = run(&score).unwrap();
    assert_eq!(
        serde_json::to_vec(&output).unwrap(),
        serde_json::to_vec(&run(&score).unwrap().0).unwrap()
    );
    let added = output.tracks.pop().unwrap();
    assert_eq!(
        serde_json::to_vec(&output).unwrap(),
        serde_json::to_vec(&score).unwrap()
    );
    assert_eq!(added.instrument.kind, Kind::ConcertGrand);
    assert_eq!(memory.motif.len(), 3);
    assert_eq!(memory.recalls.len(), 3);
    assert_eq!(added.notes.len(), 9);
    assert_eq!(memory.recalls[0].bar, 16);
    assert!(memory.recalls[0].compressed);
    assert_eq!(memory.recalls[1].bar, 44);
    assert!(!memory.recalls[1].compressed);
    for recall in memory.recalls {
        let divisor = if recall.compressed { 2 } else { 1 };
        for (old, new) in memory.motif.iter().zip(&recall.notes) {
            assert_eq!(new.tick, recall.bar * BAR + old.tick / divisor);
            assert_eq!(new.duration, old.duration / divisor);
            assert_eq!(
                i16::from(new.pitch.midi) - i16::from(old.pitch.midi),
                recall.transposition
            );
        }
    }
    for (name, start, bars) in [
        ("kick", 0, 2),
        ("ribbon", 0, 0),
        ("ribbon", 64, 2),
        ("missing", 0, 2),
        ("ribbon", 0, u32::MAX),
    ] {
        assert!(compose(&score, name, start, bars, piano, 0.4, false).is_err());
    }
    assert!(compose(&score, "ribbon", 0, 2, piano, f32::NAN, false).is_err());
    assert!(compose(
        &score,
        "ribbon",
        0,
        2,
        Instrument::preset(Kind::Kick),
        0.4,
        false
    )
    .is_err());
    let (_, expanded) = compose(&score, "ribbon", 0, 2, piano, 0.45, true).unwrap();
    let bridge = expanded
        .recalls
        .iter()
        .find(|r| r.section == SectionKind::Break)
        .unwrap();
    for (old, new) in expanded.motif.iter().zip(&bridge.notes) {
        assert_eq!(new.tick, bridge.bar * BAR + 2 * old.tick);
        assert_eq!(new.duration, 2 * old.duration);
    }
    // One shorter bar before the peak and one longer bar after it
    // shift the preview but leave the total length and return unchanged.
    let mut mixed = score.clone();
    mixed.schema = 2;
    mixed.timing = [(15, 3), (16, 5), (17, 4)]
        .into_iter()
        .map(|(bar, beats)| bangerlab::music::TimingChange {
            bar,
            meter: [beats, 4],
            tempo_us: 500_000,
        })
        .collect();
    let (_, changed) = run(&mixed).unwrap();
    assert_eq!(changed.recalls[0].notes[0].tick, 16 * BAR - PPQ + 120);
    assert_eq!(changed.recalls[1].notes[0].tick, 44 * BAR + 240);
    let mut no_peak = score.clone();
    for section in &mut no_peak.sections {
        section.kind = SectionKind::Theme;
    }
    assert!(run(&no_peak).is_err());
}

#[test]
fn tension_preserves_the_control_and_resolves_by_step() {
    use bangerlab::music::tension::compose;
    let score: Score = load_json(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../presets/composition/prism-relay.json"),
    )
    .unwrap();
    let organ = Instrument::preset(Kind::FlueOrgan);
    let run = |amount, delay| compose(&score, organ, 0.48, amount, delay);
    let (_, plain) = run(0., 720).unwrap();
    let (mut out, arcs) = run(0.75, 720).unwrap();
    assert_eq!(arcs.len(), 2);
    assert_eq!(plain.len(), arcs.len());
    assert_eq!(
        serde_json::to_vec(&out).unwrap(),
        serde_json::to_vec(&run(0.75, 720).unwrap().0).unwrap()
    );
    assert_eq!(out.tracks.pop().unwrap().notes.len(), 12);
    assert_eq!(
        serde_json::to_vec(&out).unwrap(),
        serde_json::to_vec(&score).unwrap()
    );
    for (a, b) in arcs.iter().zip(plain) {
        assert!(a.total_cost.is_finite());
        assert_eq!(b.distance, [0.; 6]);
        assert_eq!(a.distance[0], 0.);
        assert!(a.distance[4] > 0.);
        assert_eq!(a.distance[5], 0.);
        assert!((1..=2).contains(&a.notes[4].pitch.midi.abs_diff(a.notes[5].pitch.midi)));
        assert!(a.notes[3].tick + a.notes[3].duration <= a.arrival_tick - 2 * PPQ);
        assert_eq!(a.notes[5].tick, a.arrival_tick + 720);
        for (n, m) in a.notes.iter().zip(b.notes) {
            assert_eq!(
                (n.tick, n.duration, n.velocity),
                (m.tick, m.duration, m.velocity)
            );
        }
    }
    for bad in [f32::NAN, -0.1, 1.1] {
        assert!(run(bad, 720).is_err());
    }
    for bad in [0, 239, 1441, u32::MAX] {
        assert!(run(0.75, bad).is_err());
    }
    for delay in [240, 1440] {
        assert_eq!(run(1., delay).unwrap().1.len(), 2);
    }
    assert!(compose(&score, Instrument::preset(Kind::Kick), 0.5, 0.5, 720).is_err());
}

#[test]
fn orchestration_separates_expression_and_rhythm_and_protects_stops() {
    use bangerlab::music::{orchestration::apply, tension, ControlPoint, ControlTarget};
    let base: Score = load_json(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../presets/composition/prism-relay.json"),
    )
    .unwrap();
    let build = |amount| {
        tension::compose(
            &base,
            Instrument::preset(Kind::FlueOrgan),
            0.48,
            amount,
            720,
        )
        .unwrap()
        .0
    };
    let bytes = |s: &Score| serde_json::to_vec(s).unwrap();
    let flat = build(0.);
    assert_eq!(bytes(&flat), bytes(&apply(&flat, 1., 1., false).unwrap().0));
    let mut input = build(0.75);
    assert!(apply(&base, 1., 1., false).is_err());
    assert!(apply(&input, f32::NAN, 1., false).is_err());
    assert!(apply(&input, 1., 1.1, false).is_err());
    assert_eq!(
        bytes(&input),
        bytes(&apply(&input, 0., 0., false).unwrap().0)
    );
    let (expressive, _) = apply(&input, 1., 0., false).unwrap();
    assert_eq!(expressive.schema, 2);
    assert_eq!(expressive.tracks.len(), input.tracks.len());
    let (mut rhythm, events) = apply(&input, 0., 1., false).unwrap();
    let hats = rhythm.tracks.split_off(input.tracks.len());
    assert_eq!(bytes(&rhythm), bytes(&input));
    assert_eq!(hats.len(), 2);
    assert_eq!(events.len(), 2);
    for n in hats.iter().flat_map(|t| &t.notes) {
        assert!(events
            .iter()
            .any(|a| n.tick >= a.arrival - 8 * PPQ && n.tick + n.duration <= a.arrival - 2 * PPQ));
    }
    input.schema = 2;
    input.tracks[0].automation.push(ControlPoint {
        tick: 0,
        target: ControlTarget::Tone,
        value: 0.2,
    });
    let (both, report) = apply(&input, 0.75, 0.75, false).unwrap();
    assert_eq!(
        bytes(&both),
        bytes(&apply(&input, 0.75, 0.75, false).unwrap().0)
    );
    assert!(report
        .iter()
        .all(|a| a.shortened > 0 && a.pulses > 0 && a.resolution == a.arrival + 720));
    assert_eq!(
        both.tracks[0]
            .automation
            .iter()
            .filter(|p| p.target == ControlTarget::Tone)
            .map(|p| p.value)
            .collect::<Vec<_>>(),
        vec![0.2]
    );
    for (a, b) in input.tracks.iter().zip(&both.tracks) {
        assert_eq!(a.notes.len(), b.notes.len());
        for (n, m) in a.notes.iter().zip(&b.notes) {
            assert_eq!(
                (n.tick, n.pitch.midi, n.velocity),
                (m.tick, m.pitch.midi, m.velocity)
            );
            if n.duration > PPQ || a.name == "tension" {
                assert_eq!(n.duration, m.duration);
            }
        }
    }
    let (bells, _) = apply(&input, 0., 1., true).unwrap();
    for part in &bells.tracks[input.tracks.len()..] {
        assert_eq!(part.instrument.kind, Kind::Modal);
        for n in &part.notes {
            let c = input
                .harmony
                .iter()
                .rev()
                .find(|c| c.tick <= n.tick)
                .unwrap();
            assert!(c.voicing.iter().any(|p| p % 12 == n.pitch.midi % 12));
        }
    }
    input.tracks.last_mut().unwrap().notes.pop();
    assert!(apply(&input, 1., 1., false).is_err());
}

#[test]
fn borrowed_light_keeps_the_control_local_and_the_waltz_in_time() {
    use bangerlab::music::{story::compose, BAR};
    let (story, report) = compose(8173, false).unwrap();
    let (mut control, baseline) = compose(8173, true).unwrap();
    let bytes = |s: &Score| serde_json::to_vec(s).unwrap();
    assert_eq!(story.bars, 128);
    assert_eq!(story.total_ticks(), 112 * BAR + 16 * 3 * PPQ);
    assert_eq!(
        story.frame(48 * BAR - 16 * PPQ, 48000) - story.frame(32 * BAR, 48000),
        30 * 48000
    );
    assert!(report.withheld > 0);
    assert_eq!(baseline.withheld, 0);
    assert_eq!(report.arcs.len(), report.gestures.len());
    assert!(report.exchanges.len() > 1 && report.memory.recalls.len() > 1);
    let mut count = 0;
    for track in &mut control.tracks {
        if matches!(
            track.name.as_str(),
            "kick" | "rubber" | "clap" | "foil" | "prism-stabs"
        ) {
            let edited = story.tracks.iter().find(|t| t.name == track.name).unwrap();
            count += track
                .notes
                .iter()
                .filter(|n| (16 * BAR..24 * BAR).contains(&n.tick))
                .count();
            let gain = |t: &bangerlab::music::Track| {
                t.automation
                    .iter()
                    .filter(|p| {
                        p.target == bangerlab::music::ControlTarget::Gain && p.tick == 16 * BAR
                    })
                    .map(|p| p.value)
                    .collect::<Vec<_>>()
            };
            assert_eq!(gain(edited), vec![0.]);
            assert!(!gain(track).contains(&0.));
            track.automation = edited.automation.clone();
        }
    }
    assert_eq!(count, report.withheld);
    assert_eq!(bytes(&control), bytes(&story));
    assert_eq!(bytes(&story), bytes(&compose(8173, false).unwrap().0));
    let (other, _) = compose(23, false).unwrap();
    assert_ne!(
        serde_json::to_vec(&story.tracks).unwrap(),
        serde_json::to_vec(&other.tracks).unwrap()
    );
}
