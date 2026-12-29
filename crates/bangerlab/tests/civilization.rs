//! Integration and invariant test suite for Frontier 1: Persistent Musical Civilizations.
//!
//! Covers:
//!   1. SHA-256 NIST vectors & input validation guards.
//!   2. Crash-safe atomic checkpoint save/load bit-exact equality, tamper rejection,
//!      and idempotent `chronicle.jsonl` replay.
//!   3. Strictly bounded memory (`MotifLexicon <= 16` across 25+ heavy updates, consolidation,
//!      selective forgetting) and strict founder L2 ball projection (`<= 0.25`, zero drift).
//!   4. Clean separation of fast (`CarryPolicy`), meso, and long-term (`EmberEcology`) timescales.
//!   5. Full controlled `run_civilization_study` proving divergence from `ZeroMemoryControl` on
//!      identical seeds, environmental branching divergence (`Cathedral` vs `NeonClub`),
//!      provenance-tagged `transmit_culture`, metric symmetry/identity, and reload bit-exactness.

use bangerlab::{
    band::{
        BandSummary, BandTrack, BeatTrace, EnsembleStyle, GrooveRegime, MotifTheft, MotifTransform,
        MusicianId, ACTIVE_MUSICIANS,
    },
    civilization::{
        compare_lineages, read_chronicle, run_civilization_study, sha256_hex, transmit_culture,
        verify_chronicle, Civilization, CivilizationStudyReport, EnvironmentProfile, MotifEntry,
        MotifLexicon, PerformanceRequest, DEFAULT_MAX_FOUNDER_L2_REL, MAX_LEXICON_ENTRIES,
        MAX_SIGNATURE_MOTIFS,
    },
    crosstalk::{CrosstalkOptions, CrosstalkTrace},
    desk::{DeskReport, TrackDeskTelemetry, TrackRole},
    load_json,
    modular::ember::ecology::{CarryPolicy, PlasticityMode},
    sampler::SelfSampleReport,
};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_DIR: AtomicUsize = AtomicUsize::new(1);

fn temp_dir(label: &str) -> PathBuf {
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "bangerlab-civ-test-{}-{}-{}",
        std::process::id(),
        id,
        label
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn synthetic_extreme_trace(step: usize, rate: u32) -> CrosstalkTrace {
    let mut beats = Vec::with_capacity(64);
    let mut thefts = Vec::new();
    let transforms = [
        MotifTransform::Echo,
        MotifTransform::Invert,
        MotifTransform::Diminish,
        MotifTransform::Augment,
        MotifTransform::OctaveLift,
        MotifTransform::ChamberBend,
    ];
    let regimes = [
        GrooveRegime::Stillness,
        GrooveRegime::MicroPulse,
        GrooveRegime::HalftimeCavern,
        GrooveRegime::SyncopatedBounce,
        GrooveRegime::PolyrhythmicDrive,
        GrooveRegime::Vacuum,
    ];

    for b in 0..64u32 {
        let lead = MusicianId::from_active_index(((b as usize / 8) + step) % 3);
        let dom = MusicianId::from_active_index(((b as usize / 4) + step + 1) % ACTIVE_MUSICIANS);
        let handoff = b > 0 && b % 8 == 0;
        let regime = regimes[((b as usize / 12) + step) % regimes.len()];

        let theft = if b % 5 == 0 {
            let from = MusicianId::from_active_index((b as usize + step) % 3);
            let to = MusicianId::from_active_index((b as usize + step + 1) % 3);
            let tx = transforms[(b as usize + step) % transforms.len()];
            // Generate many distinct interval signatures across steps to stress lexicon eviction!
            let base = ((step as i16 * 3 + b as i16) % 11) - 5;
            let intervals = vec![
                base,
                base + 2 + ((step % 5) as i16),
                base + 5 + ((b % 4) as i16),
                base + 1,
                base - 2,
            ];
            let mt = MotifTheft {
                beat: b,
                from,
                to,
                transform: tx,
                intervals,
                target_midi: 64,
                target_cents: 0,
                chamber_hz: Some(440.0 + (step as f32 * 13.0)),
            };
            thefts.push(mt.clone());
            Some(mt)
        } else {
            None
        };

        beats.push(BeatTrace {
            beat: b,
            bar: b / 4,
            beat_in_bar: (b % 4) as u8,
            lead_owner: lead,
            regime,
            chord_label: "i9".into(),
            chord_changed: b % 8 == 0,
            off_grid_chord: b % 16 == 6,
            tension: 0.92,
            fatigue: 0.88,
            openness: 0.12,
            flux: 1.35,
            dominant_audio_musician: dom,
            handoff,
            turnaround: b % 16 == 12,
            theft,
            chamber_hz: Some(523.25),
        });
    }

    let tracks: Vec<TrackDeskTelemetry> = BandTrack::ALL
        .iter()
        .map(|bt| TrackDeskTelemetry {
            name: bt.name().into(),
            role: TrackRole::Lead,
            avg_carve_db: -4.5,
            max_carve_db: -7.0,
            mean_azimuth_deg: 0.0,
            azimuth_travel_deg: 10.0,
            mean_distance_m: 1.2,
            output_rms: 0.18,
        })
        .collect();

    CrosstalkTrace {
        options: CrosstalkOptions {
            seed: 1000 + step as u64,
            bars: 16,
            root: Some(52),
            ensemble: EnsembleStyle::NeonBounce,
            competition: 0.98,
            listen_coupling: 0.96,
            weirdness: 0.95,
            density: 0.94,
            space: 0.92,
            desk: 0.80,
            scatter: 0.90,
            chamber: 0.90,
            binaural: true,
            rate,
            write_stems: false,
        },
        tempo_bpm: 124.0,
        root_midi: 52,
        summary: BandSummary {
            regime_sequence: vec![(0, GrooveRegime::PolyrhythmicDrive)],
            lead_handoffs: 7,
            motif_thefts: thefts.len(),
            off_grid_chord_changes: 4,
            vacuum_drops: 1,
            chamber_adoptions: 8,
            thefts,
        },
        beats,
        self_sample: SelfSampleReport {
            cloud_regions: 2,
            total_grains: 16,
            hook_slices: 3,
            peak: 0.25,
            rms: 0.04,
            causal_verified: true,
        },
        desk: DeskReport {
            rate,
            frames: rate as usize * 16,
            raw_peak: 0.72,
            master_peak: 0.88,
            master_rms: 0.16,
            mono_sub_corr: 0.98,
            avg_repulsion_deg: 12.0,
            tracks,
        },
    }
}

#[test]
fn sha256_vectors_and_validation_guards() {
    // Standard NIST FIPS 180-4 SHA-256 test vectors
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    // Lexicon capacity guards
    assert!(MotifLexicon::new(0).is_err());
    assert!(MotifLexicon::new(MAX_LEXICON_ENTRIES + 1).is_err());
    assert!(MotifLexicon::new(MAX_LEXICON_ENTRIES).is_ok());

    // Founder creation & performance request guards
    let dir = temp_dir("guards");
    assert!(Civilization::create_founder(
        &dir,
        "",
        EnsembleStyle::VelvetBand,
        EnvironmentProfile::Cathedral,
        12_000,
        1
    )
    .is_err());
    assert!(Civilization::create_founder(
        &dir,
        "bad-rate",
        EnsembleStyle::VelvetBand,
        EnvironmentProfile::Cathedral,
        4_000,
        1
    )
    .is_err());

    let mut bad_req = PerformanceRequest::standard("p1", 7, 16);
    bad_req.bars = 8;
    assert!(bad_req.validate().is_err());
    bad_req.bars = 16;
    bad_req.virtual_gap_seconds = f64::NAN;
    assert!(bad_req.validate().is_err());
    bad_req.virtual_gap_seconds = 0.0;
    bad_req.performance_id = "   ".into();
    assert!(bad_req.validate().is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn atomic_checkpoint_bit_exact_and_idempotent_chronicle_replay() {
    let dir = temp_dir("ckpt-idempotent");
    let mut civ = Civilization::create_founder(
        &dir,
        "velvet-founder",
        EnsembleStyle::VelvetBand,
        EnvironmentProfile::GlassChamber,
        12_000,
        2026,
    )
    .unwrap();

    // Verify compose_band_config matches compose_crosstalk_options cleanly
    let req1 = PerformanceRequest::standard("perf-001", 4242, 16);
    let opts1 = civ.compose_crosstalk_options(&req1).unwrap();
    let band_cfg1 = civ.compose_band_config(&req1).unwrap();
    assert_eq!(band_cfg1.seed, opts1.seed);
    assert_eq!(band_cfg1.bars, opts1.bars);
    assert_eq!(band_cfg1.style, opts1.ensemble);
    assert_eq!(band_cfg1.competition.to_bits(), opts1.competition.to_bits());

    // Execute real coupled Crosstalk + EmberEcology performance
    let outcome1 = civ.perform(Some(&dir), &req1).unwrap();
    assert_eq!(outcome1.trace.beats.len(), 64);
    assert_eq!(
        outcome1.chronicle_entry.plasticity_mode,
        PlasticityMode::Weights
    );
    assert!(
        outcome1
            .ember_report
            .ledger_entry
            .effective_operator_delta_k
            > 0.0
    );
    assert!(dir.join("civilization.json").exists());
    assert!(dir.join("chronicle.jsonl").exists());
    assert!(dir.join("ember/ecology.json").exists());

    // Reload from disk and verify exact IEEE-754 bit-identity across ALL state fields
    let reloaded = Civilization::open(&dir).unwrap();
    assert_eq!(
        civ.lineage.checkpoint_digest,
        reloaded.lineage.checkpoint_digest
    );
    assert_eq!(civ.snapshot_bits(), reloaded.snapshot_bits());
    assert_eq!(civ.fast, reloaded.fast);
    assert_eq!(civ.meso, reloaded.meso);
    assert_eq!(
        civ.ecology.identity.checkpoint_digest,
        reloaded.ecology.identity.checkpoint_digest
    );
    for m in 0..ACTIVE_MUSICIANS {
        let a = civ.meso.musicians[m].trait_array();
        let b = reloaded.meso.musicians[m].trait_array();
        for k in 0..a.len() {
            assert_eq!(a[k].to_bits(), b[k].to_bits());
        }
        assert_eq!(
            civ.meso.musicians[m].lexicon.entries.len(),
            reloaded.meso.musicians[m].lexicon.entries.len()
        );
        for (ea, eb) in civ.meso.musicians[m]
            .lexicon
            .entries
            .iter()
            .zip(reloaded.meso.musicians[m].lexicon.entries.iter())
        {
            assert_eq!(ea.salience.to_bits(), eb.salience.to_bits());
            assert_eq!(ea.intervals, eb.intervals);
            assert_eq!(ea.lineage_birth_id, eb.lineage_birth_id);
        }
    }
    for i in 0..ACTIVE_MUSICIANS {
        for j in 0..ACTIVE_MUSICIANS {
            assert_eq!(
                civ.meso.affinity.handoff_fluency[i][j].to_bits(),
                reloaded.meso.affinity.handoff_fluency[i][j].to_bits()
            );
            assert_eq!(
                civ.meso.affinity.theft_reciprocity[i][j].to_bits(),
                reloaded.meso.affinity.theft_reciprocity[i][j].to_bits()
            );
            assert_eq!(
                civ.meso.affinity.spotlight_deference[i][j].to_bits(),
                reloaded.meso.affinity.spotlight_deference[i][j].to_bits()
            );
        }
    }

    // Strict idempotency guard: calling `perform` with duplicate performance_id MUST fail with zero side effects
    let json_before = fs::read(dir.join("civilization.json")).unwrap();
    let chronicle_before = fs::read(dir.join("chronicle.jsonl")).unwrap();
    let digest_before = civ.lineage.checkpoint_digest.clone();
    assert!(
        civ.perform(Some(&dir), &req1).is_err(),
        "duplicate performance_id must be rejected to prevent double-learning"
    );
    assert_eq!(civ.lineage.checkpoint_digest, digest_before);
    assert_eq!(
        fs::read(dir.join("civilization.json")).unwrap(),
        json_before
    );
    assert_eq!(
        fs::read(dir.join("chronicle.jsonl")).unwrap(),
        chronicle_before
    );

    // Idempotent chronicle replay via `perform_idempotent` returns committed entry as an exact no-op
    let mut reopened = Civilization::open(&dir).unwrap();
    let replayed = reopened.perform_idempotent(&dir, &req1).unwrap();
    assert_eq!(replayed, outcome1.chronicle_entry);
    assert_eq!(reopened.lineage.checkpoint_digest, digest_before);
    assert_eq!(
        fs::read(dir.join("civilization.json")).unwrap(),
        json_before
    );
    assert_eq!(
        fs::read(dir.join("chronicle.jsonl")).unwrap(),
        chronicle_before
    );
    assert_eq!(read_chronicle(&dir).unwrap().len(), 1);

    let ver = verify_chronicle(&dir).unwrap();
    assert_eq!(ver.entry_count, 1);
    assert_eq!(ver.unique_event_ids, 1);
    assert!(ver.chain_intact);
    assert!(ver.matches_checkpoint);
    assert_eq!(ver.final_digest, digest_before);

    // Tamper detection: corrupting civilization.json must fail digest check on open
    let mut tampered: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("civilization.json")).unwrap()).unwrap();
    tampered["lineage"]["performances_committed"] = serde_json::json!(999);
    fs::write(
        dir.join("civilization.json"),
        serde_json::to_vec_pretty(&tampered).unwrap(),
    )
    .unwrap();
    assert!(
        Civilization::open(&dir).is_err(),
        "tampered civilization.json must fail checkpoint digest verification"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn bounded_memory_and_strict_founder_l2_invariant_over_25_updates() {
    let dir = temp_dir("bounds-25");
    let mut civ = Civilization::create_founder(
        &dir,
        "bounds-sentinel",
        EnsembleStyle::IronChoir,
        EnvironmentProfile::Cathedral,
        12_000,
        777,
    )
    .unwrap();

    // 1. Verify consolidation reinforces matching motifs instead of duplicating them
    let repeated_motif = MotifEntry {
        intervals: vec![0, 3, 7, 10, 14],
        transform: MotifTransform::Echo,
        salience: 0.60,
        age: 0,
        reinforcements: 1,
        lineage_birth_id: civ.lineage.lineage_id.clone(),
        origin_musician: MusicianId::Vox,
        transmitted_from: None,
        chamber_hz: Some(440.0),
    };
    civ.meso.musicians[0]
        .lexicon
        .observe_or_consolidate(repeated_motif.clone());
    civ.meso.musicians[0]
        .lexicon
        .observe_or_consolidate(repeated_motif.clone());
    assert_eq!(
        civ.meso.musicians[0].lexicon.entries.len(),
        1,
        "identical interval signatures must consolidate rather than duplicate"
    );
    assert_eq!(civ.meso.musicians[0].lexicon.entries[0].reinforcements, 2);
    assert!(civ.meso.musicians[0].lexicon.entries[0].salience > 0.60);

    // 2. Hammer meso consolidation with 28 consecutive extreme updates (>> 16 unique motifs per musician)
    let mut max_aff_rel = 0.0_f64;
    let mut max_trait_rel = 0.0_f64;
    for step in 0..28usize {
        let trace = synthetic_extreme_trace(step, 12_000);
        civ.consolidate_observation(&trace, None, None, None, &format!("stress-{step}"))
            .unwrap();

        // Check lexicon hard cap <= 16 on ALL 5 musicians at every single step
        for m in &civ.meso.musicians {
            assert!(
                m.lexicon.entries.len() <= MAX_LEXICON_ENTRIES,
                "step {step}: musician {:?} lexicon {} exceeded {MAX_LEXICON_ENTRIES}",
                m.musician,
                m.lexicon.entries.len()
            );
            for e in &m.lexicon.entries {
                assert!(e.salience.is_finite() && (0.0..=1.0).contains(&e.salience));
                assert!(!e.intervals.is_empty() && e.intervals.len() <= 8);
            }
        }
        assert!(civ.meso.tradition.signature_motifs.len() <= MAX_SIGNATURE_MOTIFS);

        // Strict founder-anchored L2 ball invariant (zero drift / zero catastrophic forgetting!)
        let aff_rel = civ.affinity_founder_l2_rel();
        let trait_rel = civ.trait_founder_l2_rel();
        max_aff_rel = max_aff_rel.max(aff_rel);
        max_trait_rel = max_trait_rel.max(trait_rel);

        assert!(
            aff_rel <= DEFAULT_MAX_FOUNDER_L2_REL + 1e-12,
            "step {step}: affinity founder L2 rel {aff_rel:.6} exceeded {DEFAULT_MAX_FOUNDER_L2_REL}"
        );
        assert!(
            trait_rel <= DEFAULT_MAX_FOUNDER_L2_REL + 1e-12,
            "step {step}: trait founder L2 rel {trait_rel:.6} exceeded {DEFAULT_MAX_FOUNDER_L2_REL}"
        );

        // Probability simplex sums remain exact
        let reg_sum: f64 = civ.meso.tradition.regime_dist.iter().sum();
        let tx_sum: f64 = civ.meso.tradition.transform_dist.iter().sum();
        assert!((reg_sum - 1.0).abs() < 1e-12);
        assert!((tx_sum - 1.0).abs() < 1e-12);
    }

    // Confirm plasticity genuinely moved inside the ball (not frozen at 0!)
    assert!(
        max_aff_rel > 0.05 && max_aff_rel <= DEFAULT_MAX_FOUNDER_L2_REL,
        "expected active bounded affinity adaptation in (0.05, 0.25], got {max_aff_rel}"
    );
    assert!(
        max_trait_rel > 0.02 && max_trait_rel <= DEFAULT_MAX_FOUNDER_L2_REL,
        "expected active bounded trait adaptation in (0.02, 0.25], got {max_trait_rel}"
    );
    // Melodic musicians received >> 16 unique motifs and must be cleanly saturated at exactly 16
    assert_eq!(
        civ.meso.musicians[0].lexicon.entries.len(),
        MAX_LEXICON_ENTRIES
    );
    assert_eq!(
        civ.meso.musicians[1].lexicon.entries.len(),
        MAX_LEXICON_ENTRIES
    );
    assert_eq!(
        civ.meso.musicians[2].lexicon.entries.len(),
        MAX_LEXICON_ENTRIES
    );

    // 3. Also verify repeated cultural transmission NEVER breaks lexicon cap or founder L2 ball
    let donor_dir = temp_dir("bounds-donor");
    let mut donor = Civilization::create_founder(
        &donor_dir,
        "extreme-donor",
        EnsembleStyle::NeonBounce,
        EnvironmentProfile::Wilderness,
        12_000,
        9999,
    )
    .unwrap();
    for step in 50..60 {
        let trace = synthetic_extreme_trace(step, 12_000);
        donor
            .consolidate_observation(&trace, None, None, None, &format!("donor-{step}"))
            .unwrap();
    }
    for round in 0..6u64 {
        let rep = transmit_culture(&donor, &mut civ, 1.0, 500 + round).unwrap();
        assert!(rep.receiver_founder_affinity_rel_after <= DEFAULT_MAX_FOUNDER_L2_REL + 1e-12);
        assert!(rep.receiver_founder_trait_rel_after <= DEFAULT_MAX_FOUNDER_L2_REL + 1e-12);
        assert!(civ.max_lexicon_len() <= MAX_LEXICON_ENTRIES);
    }

    // 4. Zero-rate transmission must be an exact no-op
    let snap_before = civ.snapshot_bits();
    let noop = transmit_culture(&donor, &mut civ, 0.0, 123).unwrap();
    assert_eq!(noop.motifs_transferred, 0);
    assert_eq!(noop.affinity_delta_frobenius, 0.0);
    assert_eq!(noop.trait_delta_l2, 0.0);
    assert_eq!(civ.snapshot_bits(), snap_before);

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&donor_dir);
}

#[test]
fn timescale_separation_fast_carry_vs_meso_and_long_term() {
    let dir = temp_dir("timescales");
    let mut civ = Civilization::create_founder(
        &dir,
        "timescale-test",
        EnsembleStyle::GlassQuartet,
        EnvironmentProfile::Wilderness,
        12_000,
        31415,
    )
    .unwrap();

    // Perform once with Continuous carry policy so fast state holds real post-performance energy
    let req1 = PerformanceRequest {
        carry_policy: CarryPolicy::Continuous,
        virtual_gap_seconds: 0.5,
        ..PerformanceRequest::standard("ts-p1", 8080, 16)
    };
    let opts_before_p1 = civ.compose_crosstalk_options(&req1).unwrap();
    let outcome1 = civ.perform(Some(&dir), &req1).unwrap();
    assert_eq!(
        outcome1.effective_options.competition.to_bits(),
        opts_before_p1.competition.to_bits(),
        "performance #1 on a fresh founder must not inject phantom fast carryover"
    );
    assert_eq!(
        outcome1.effective_options.space.to_bits(),
        opts_before_p1.space.to_bits(),
    );
    assert_eq!(
        outcome1.effective_options.density.to_bits(),
        opts_before_p1.density.to_bits(),
    );
    assert_eq!(
        outcome1.effective_options.chamber.to_bits(),
        opts_before_p1.chamber.to_bits(),
    );
    assert!(civ.fast.has_prior_performance);
    assert!(civ.fast.carryover_reservoir_energy > 0.0);

    // Steering with Continuous carryover vs Reset must differ ONLY via fast state
    let next_cont = PerformanceRequest {
        carry_policy: CarryPolicy::Continuous,
        virtual_gap_seconds: 0.5,
        ..PerformanceRequest::standard("ts-p2", 9090, 16)
    };
    let next_reset = PerformanceRequest {
        carry_policy: CarryPolicy::Reset,
        virtual_gap_seconds: 0.0,
        ..PerformanceRequest::standard("ts-p2", 9090, 16)
    };
    let opts_cont = civ.compose_crosstalk_options(&next_cont).unwrap();
    let opts_reset = civ.compose_crosstalk_options(&next_reset).unwrap();
    assert_ne!(
        (opts_cont.space.to_bits(), opts_cont.competition.to_bits()),
        (opts_reset.space.to_bits(), opts_reset.competition.to_bits()),
        "fast carryover under CarryPolicy::Continuous must steer differently from CarryPolicy::Reset"
    );

    // Resetting fast state must NOT disturb meso memory or EmberEcology active genome!
    let meso_before = civ.meso.clone();
    let ember_digest_before = civ.ecology.identity.checkpoint_digest.clone();
    civ.reset_fast_state();
    assert!(!civ.fast.has_prior_performance);
    assert_eq!(civ.fast.carryover_reservoir_energy, 0.0);
    assert_eq!(civ.meso, meso_before);
    assert_eq!(civ.ecology.identity.checkpoint_digest, ember_digest_before);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn full_civilization_study_proves_control_divergence_branching_and_cultural_transmission() {
    let study_dir = temp_dir("study");
    let report = run_civilization_study(&study_dir, 1729, 12_000).unwrap();

    // Verify civilization-study.json artifact written and deserializes identically
    let study_json = study_dir.join("civilization-study.json");
    assert!(study_json.exists());
    let loaded_report: CivilizationStudyReport = load_json(&study_json).unwrap();
    assert_eq!(loaded_report.founder_lineage_id, report.founder_lineage_id);
    assert_eq!(loaded_report.checkpoints, report.checkpoints);

    // 1. Learned identity vs matched ZeroMemoryControl (identical seeds, fast state RESET!)
    assert!(
        report.zero_memory_control.perf1_options_identical,
        "Performance 1 (clean founder vs zero-memory control) must have identical steered options"
    );
    assert!(
        report.zero_memory_control.perf2_options_l2_delta > 0.01,
        "Performance 2 learned priors must measurably diverge from zero-memory control (delta={})",
        report.zero_memory_control.perf2_options_l2_delta
    );
    assert!(
        report.zero_memory_control.perf2_master_rms_diff > 0.005,
        "Performance 2 rendered master.wav must measurably diverge from zero-memory control (rms={})",
        report.zero_memory_control.perf2_master_rms_diff
    );
    assert!(
        report
            .zero_memory_control
            .learned_vs_control_lineage
            .relational_frobenius_delta
            > 0.0,
        "learned civilization AffinityMatrix must diverge from zero-memory control"
    );
    assert!(
        report
            .zero_memory_control
            .learned_vs_control_lineage
            .motif_jaccard_distance
            > 0.0,
        "learned civilization MotifLexicon must diverge from zero-memory control"
    );
    assert!(
        report.zero_memory_control.learned_vs_control_lineage.ember_operator_distance_frob > 0.0,
        "learned civilization EmberEcology stiffness operator must diverge from zero-memory control"
    );

    // 2. Branching Founder into Cathedral vs NeonClub yields measurable multi-metric lineage divergence
    let branch_cmp = &report.cathedral_vs_neon_club;
    assert_eq!(branch_cmp.environment_a, EnvironmentProfile::Cathedral);
    assert_eq!(branch_cmp.environment_b, EnvironmentProfile::NeonClub);
    assert!(
        branch_cmp.motif_jaccard_distance > 0.0,
        "Cathedral vs NeonClub must diverge in motif Jaccard distance"
    );
    assert!(
        branch_cmp.relational_frobenius_delta > 0.0,
        "Cathedral vs NeonClub must diverge in relational Frobenius delta"
    );
    assert!(
        branch_cmp.regime_js_divergence > 0.0,
        "Cathedral vs NeonClub must diverge in groove regime Jensen-Shannon divergence"
    );
    assert!(
        branch_cmp.spectral_acoustic_divergence > 0.0,
        "Cathedral vs NeonClub must diverge in spectral/acoustic divergence"
    );
    assert!(
        branch_cmp.ember_operator_distance_frob > 0.0,
        "Cathedral vs NeonClub linked EmberEcology networks must diverge"
    );

    // Verify metric identity (d(A, A) == 0) and symmetry (d(A, B) == d(B, A)) on real branches
    let cathedral = Civilization::open(&study_dir.join("branch_cathedral")).unwrap();
    let neon_club = Civilization::open(&study_dir.join("branch_neon_club")).unwrap();
    let self_cmp = compare_lineages(&cathedral, &cathedral).unwrap();
    assert_eq!(self_cmp.motif_jaccard_distance, 0.0);
    assert_eq!(self_cmp.relational_frobenius_delta, 0.0);
    assert_eq!(self_cmp.regime_js_divergence, 0.0);
    assert_eq!(self_cmp.spectral_acoustic_divergence, 0.0);
    assert_eq!(self_cmp.ember_operator_distance_frob, 0.0);

    let rev_cmp = compare_lineages(&neon_club, &cathedral).unwrap();
    assert!((rev_cmp.motif_jaccard_distance - branch_cmp.motif_jaccard_distance).abs() < 1e-12);
    assert!(
        (rev_cmp.relational_frobenius_delta - branch_cmp.relational_frobenius_delta).abs() < 1e-12
    );
    assert!((rev_cmp.regime_js_divergence - branch_cmp.regime_js_divergence).abs() < 1e-12);
    assert!(
        (rev_cmp.spectral_acoustic_divergence - branch_cmp.spectral_acoustic_divergence).abs()
            < 1e-12
    );

    // 3. Cultural transmission measurably transfers donor motifs & relational norms with provenance
    let tx = &report.cultural_transmission;
    assert!(tx.report.motifs_transferred > 0);
    assert!(
        !tx.report.transferred_provenance_tags.is_empty(),
        "cultural transmission must emit explicit provenance tags"
    );
    assert!(
        tx.jaccard_reduced,
        "cultural transmission must reduce motif Jaccard distance toward donor (before={}, after={})",
        tx.donor_vs_receiver_before.motif_jaccard_distance,
        tx.donor_vs_receiver_after.motif_jaccard_distance
    );
    assert!(
        tx.relational_delta_reduced,
        "cultural transmission must reduce relational Frobenius delta toward donor (before={}, after={})",
        tx.donor_vs_receiver_before.relational_frobenius_delta,
        tx.donor_vs_receiver_after.relational_frobenius_delta
    );
    let infused = Civilization::open(&study_dir.join("cathedral_infused")).unwrap();
    let tagged_count: usize = infused
        .meso
        .musicians
        .iter()
        .flat_map(|m| m.lexicon.entries.iter())
        .filter(|e| e.transmitted_from.as_deref() == Some(neon_club.lineage.lineage_id.as_str()))
        .count();
    assert!(
        tagged_count > 0,
        "reloaded infused civilization must retain explicit donor provenance tags on imported motifs"
    );

    // 4. All strict bounds, reload bit-exactness, and chronicle verifications hold across all lineages
    assert!(report.bounds.max_observed_lexicon_len > 0);
    assert!(report.bounds.max_observed_lexicon_len <= MAX_LEXICON_ENTRIES);
    assert!(
        report.bounds.max_observed_affinity_founder_l2_rel <= DEFAULT_MAX_FOUNDER_L2_REL + 1e-12
    );
    assert!(report.bounds.max_observed_trait_founder_l2_rel <= DEFAULT_MAX_FOUNDER_L2_REL + 1e-12);
    assert!(report.bounds.all_reloads_bit_exact);
    assert!(report.bounds.all_chronicles_verified);

    let _ = fs::remove_dir_all(&study_dir);
}
