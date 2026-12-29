use bangerlab::{
    dsp::{Instrument, Kind},
    frontier::equation::Equation,
    unified_graph::{
        build_vertical_slice_spec, hot_swap_node, mutate_graph_deterministic,
        query_nodes_by_capability, run_vertical_slice_demo, sort_beat_events, sort_note_events,
        trace_causal_paths, AgentIntentPayload, DiagnosticCode, ExecRate, MathKernelBackend,
        NodeCapability, PortDomain, PortValue, SignalUnit, StateOwnership, TimedBeatEvent,
        TimedNoteEvent, UnifiedEdgeSpec, UnifiedGraphSpec, UnifiedNodeConfig, UnifiedNodeSpec,
        DEFAULT_BLOCK_FRAMES, UNIFIED_GRAPH_SCHEMA,
    },
};

#[test]
fn rejects_algebraic_feedback_loop_without_causal_delay_and_accepts_with_delay() {
    let valid_spec = build_vertical_slice_spec(7, 0.85).expect("build valid spec");
    let compiled = valid_spec
        .compile(48_000, 7)
        .expect("closed-loop graph with CausalDelay must compile");
    assert_eq!(compiled.summary().causal_delay_nodes, vec!["causal_delay"]);
    assert!(
        compiled.stages().len() >= 4,
        "expected layered DAG stages, got {:?}",
        compiled.stages()
    );

    // Strip CausalDelay and close the loop directly: spectral_observer -> math_kernel.
    let mut cyclic = valid_spec.clone();
    cyclic.nodes.retain(|n| n.id != "causal_delay");
    cyclic
        .edges
        .retain(|e| e.from_node != "causal_delay" && e.to_node != "causal_delay");
    cyclic.edges.push(UnifiedEdgeSpec {
        from_node: "spectral_observer".into(),
        from_port: "energy_norm".into(),
        to_node: "math_kernel".into(),
        to_port: "feedback_in".into(),
        gain: 0.85,
    });

    let err = cyclic
        .compile(48_000, 7)
        .err()
        .expect("instantaneous cycle must be rejected");
    assert!(
        err.has_code(DiagnosticCode::InstantaneousCycle),
        "expected InstantaneousCycle diagnostic, got {:?}",
        err.diagnostics
    );
    let cyc_diag = err
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::InstantaneousCycle)
        .unwrap();
    assert!(
        cyc_diag.cycle_nodes.len() >= 4,
        "expected explicit cycle path, got {:?}",
        cyc_diag.cycle_nodes
    );
    assert!(cyc_diag.cycle_nodes.contains(&"math_kernel".to_string()));
    assert!(cyc_diag.cycle_nodes.contains(&"dsp_voice".to_string()));
    assert!(cyc_diag
        .cycle_nodes
        .contains(&"spectral_observer".to_string()));
    assert!(cyc_diag
        .suggestion
        .as_deref()
        .is_some_and(|s| s.contains("CausalDelay")));
}

#[test]
fn rejects_unit_domain_rate_and_required_input_errors_with_structured_diagnostics() {
    let base = build_vertical_slice_spec(11, 0.85).expect("base spec");

    // 1. Unit mismatch: Hz -> Cents directly (without UnitConvert) must fail.
    let mut unit_bad = base.clone();
    unit_bad
        .edges
        .retain(|e| !(e.to_node == "dsp_voice" && e.to_port == "detune_cents"));
    unit_bad.edges.push(UnifiedEdgeSpec {
        from_node: "math_kernel".into(),
        from_port: "pitch_hz".into(),
        to_node: "dsp_voice".into(),
        to_port: "detune_cents".into(),
        gain: 1.0,
    });
    let err = unit_bad
        .validate(48_000)
        .expect_err("Hz -> Cents direct wire must fail");
    assert!(err.has_code(DiagnosticCode::UnitMismatch));
    let ud = err
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::UnitMismatch)
        .unwrap();
    assert_eq!(ud.node_id.as_deref(), Some("dsp_voice"));
    assert!(ud.edge_index.is_some());
    assert!(ud
        .suggestion
        .as_deref()
        .is_some_and(|s| s.contains("UnitConvert")));

    // 1b. Inserting explicit UnitConvert (Hz -> Cents) makes it compile and execute cleanly.
    let mut unit_ok = base.clone();
    unit_ok
        .edges
        .retain(|e| !(e.to_node == "dsp_voice" && e.to_port == "detune_cents"));
    unit_ok.nodes.push(UnifiedNodeSpec {
        id: "hz_to_cents".into(),
        config: UnifiedNodeConfig::UnitConvert {
            from_unit: SignalUnit::Hz,
            to_unit: SignalUnit::Cents,
            rate: ExecRate::ControlBlock(DEFAULT_BLOCK_FRAMES),
            ref_hz: 220.0,
            min_val: 20.0,
            max_val: 4000.0,
        },
    });
    unit_ok.edges.push(UnifiedEdgeSpec {
        from_node: "math_kernel".into(),
        from_port: "pitch_hz".into(),
        to_node: "hz_to_cents".into(),
        to_port: "in".into(),
        gain: 1.0,
    });
    unit_ok.edges.push(UnifiedEdgeSpec {
        from_node: "hz_to_cents".into(),
        from_port: "out".into(),
        to_node: "dsp_voice".into(),
        to_port: "detune_cents".into(),
        gain: 1.0,
    });
    let mut compiled_unit_ok = unit_ok
        .compile(48_000, 11)
        .expect("explicit UnitConvert should compile");
    let (_, tel) = compiled_unit_ok
        .render_blocks(16)
        .expect("render with UnitConvert");
    assert!(tel.finite);

    // 2. Domain mismatch: Audio -> NoteEvent.
    let mut domain_bad = base.clone();
    domain_bad.edges.push(UnifiedEdgeSpec {
        from_node: "dsp_voice".into(),
        from_port: "audio_out".into(),
        to_node: "dsp_voice".into(),
        to_port: "notes_in".into(),
        gain: 1.0,
    });
    let err = domain_bad
        .validate(48_000)
        .expect_err("Audio -> NoteEvent must fail");
    assert!(err.has_code(DiagnosticCode::DomainMismatch));

    // 3. Invalid implicit rate conversion: ControlBlock(128) -> Beat directly.
    let mut rate_bad = base.clone();
    rate_bad.nodes.push(UnifiedNodeSpec {
        id: "beat_memory".into(),
        config: UnifiedNodeConfig::MemorySlot {
            capacity: 16,
            decay: 0.9,
            rate: ExecRate::Beat,
        },
    });
    rate_bad.edges.push(UnifiedEdgeSpec {
        from_node: "spectral_observer".into(),
        from_port: "spectral_obs".into(),
        to_node: "beat_memory".into(),
        to_port: "obs_in".into(),
        gain: 1.0,
    });
    let err = rate_bad
        .validate(48_000)
        .expect_err("implicit ControlBlock -> Beat edge must fail");
    assert!(err.has_code(DiagnosticCode::InvalidRateConversion));
    let rd = err
        .diagnostics
        .iter()
        .find(|d| d.code == DiagnosticCode::InvalidRateConversion)
        .unwrap();
    assert!(rd
        .suggestion
        .as_deref()
        .is_some_and(|s| s.contains("RateConvert")));

    // 3b. Explicit RateConvert bridges ControlBlock(128) -> Beat cleanly.
    let mut rate_ok = base.clone();
    rate_ok.nodes.push(UnifiedNodeSpec {
        id: "obs_rate_bridge".into(),
        config: UnifiedNodeConfig::RateConvert {
            domain: PortDomain::SpectralObs,
            unit: SignalUnit::Dimensionless,
            from_rate: ExecRate::ControlBlock(DEFAULT_BLOCK_FRAMES),
            to_rate: ExecRate::Beat,
        },
    });
    rate_ok.nodes.push(UnifiedNodeSpec {
        id: "beat_memory".into(),
        config: UnifiedNodeConfig::MemorySlot {
            capacity: 16,
            decay: 0.9,
            rate: ExecRate::Beat,
        },
    });
    rate_ok.edges.push(UnifiedEdgeSpec {
        from_node: "spectral_observer".into(),
        from_port: "spectral_obs".into(),
        to_node: "obs_rate_bridge".into(),
        to_port: "in".into(),
        gain: 1.0,
    });
    rate_ok.edges.push(UnifiedEdgeSpec {
        from_node: "obs_rate_bridge".into(),
        from_port: "out".into(),
        to_node: "beat_memory".into(),
        to_port: "obs_in".into(),
        gain: 1.0,
    });
    rate_ok
        .compile(48_000, 11)
        .expect("explicit RateConvert should compile");

    // 4. Missing required input (`dsp_voice.notes_in`).
    let mut missing_req = base.clone();
    missing_req
        .edges
        .retain(|e| !(e.to_node == "dsp_voice" && e.to_port == "notes_in"));
    let err = missing_req
        .validate(48_000)
        .expect_err("missing required input must fail");
    assert!(err.has_code(DiagnosticCode::MissingRequiredInput));
}

#[test]
fn vertical_slice_audio_open_loop_divergence_and_checkpoint_bit_exactness() {
    let seed = 42u64;
    let rate = 48_000u32;

    // 1. Run end-to-end demo
    let demo = run_vertical_slice_demo(seed, rate).expect("vertical slice demo");
    assert!(demo.telemetry.finite);
    assert!(
        demo.telemetry.peak > 0.01
            && demo.telemetry.rms_left > 0.002
            && demo.telemetry.rms_right > 0.002,
        "expected non-silent stereo audio, got peak={} rms=({}, {})",
        demo.telemetry.peak,
        demo.telemetry.rms_left,
        demo.telemetry.rms_right
    );
    assert!(demo.telemetry.notes_emitted > 0);
    assert!(demo.telemetry.beats_emitted > 0);
    let mem = demo
        .telemetry
        .last_memory
        .as_ref()
        .expect("memory slot telemetry");
    assert_eq!(mem.updates, demo.telemetry.blocks_rendered);
    assert!(mem.energy_ema > 0.0);
    assert!(demo
        .telemetry
        .last_spectral
        .as_ref()
        .is_some_and(|s| s.centroid_hz > 20.0));

    // 2. Closed-loop (delay_gain = 0.85) diverges from matched open-loop control (delay_gain = 0.0).
    let closed_spec = build_vertical_slice_spec(seed, 0.85).expect("closed spec");
    let open_spec = build_vertical_slice_spec(seed, 0.0).expect("open spec");
    let mut closed = closed_spec.compile(rate, seed).expect("compile closed");
    let mut open = open_spec.compile(rate, seed).expect("compile open");

    let n_blocks = 400usize;
    let (closed_audio, closed_tel) = closed.render_blocks(n_blocks).expect("render closed");
    let (open_audio, open_tel) = open.render_blocks(n_blocks).expect("render open");
    assert_eq!(closed_audio.len(), open_audio.len());
    assert!(closed_tel.finite && open_tel.finite);

    let mut max_diff = 0.0f32;
    let mut l2_sq = 0.0f64;
    for (a, b) in closed_audio.iter().zip(open_audio.iter()) {
        let dl = a[0] - b[0];
        let dr = a[1] - b[1];
        max_diff = max_diff.max(dl.abs()).max(dr.abs());
        l2_sq += f64::from(dl) * f64::from(dl) + f64::from(dr) * f64::from(dr);
    }
    let l2_rms = (l2_sq / (2.0 * closed_audio.len() as f64)).sqrt();
    assert!(
        max_diff > 1e-3 && l2_rms > 1e-4,
        "expected closed-loop audio to diverge from open-loop control: max_diff={max_diff}, l2_rms={l2_rms}"
    );
    let m_closed = closed_tel.last_math.as_ref().unwrap();
    let m_open = open_tel.last_math.as_ref().unwrap();
    assert!(
        (m_closed.primary - m_open.primary).abs() > 1e-3
            || (m_closed.secondary - m_open.secondary).abs() > 1e-3,
        "expected Kuramoto math state divergence: closed={m_closed:?}, open={m_open:?}"
    );

    // 3. Pause / JSON-checkpoint / fresh-compile / restore is BIT-IDENTICAL to uninterrupted run.
    let split_a = 175usize;
    let split_b = n_blocks - split_a;

    let mut paused = closed_spec.compile(rate, seed).expect("compile paused");
    let (part_a, _) = paused.render_blocks(split_a).expect("render part A");
    let ckpt = paused.checkpoint().expect("checkpoint");
    let ckpt_json = serde_json::to_string(&ckpt).expect("serialize checkpoint");
    let restored_ckpt = serde_json::from_str(&ckpt_json).expect("deserialize checkpoint");

    let mut resumed = closed_spec.compile(rate, seed).expect("compile fresh");
    resumed.restore(&restored_ckpt).expect("restore checkpoint");
    assert_eq!(resumed.blocks_executed(), split_a as u64);
    assert_eq!(resumed.time(), paused.time());

    let (part_b, resumed_tel) = resumed.render_blocks(split_b).expect("render part B");
    let mut combined = part_a;
    combined.extend_from_slice(&part_b);

    assert_eq!(combined.len(), closed_audio.len());
    for (frame_idx, (u, s)) in closed_audio.iter().zip(combined.iter()).enumerate() {
        assert_eq!(
            (u[0].to_bits(), u[1].to_bits()),
            (s[0].to_bits(), s[1].to_bits()),
            "audio sample diverged at frame {frame_idx}: uninterrupted={u:?}, split={s:?}"
        );
    }
    assert_eq!(closed_tel.last_memory, resumed_tel.last_memory);
    assert_eq!(closed_tel.last_math, resumed_tel.last_math);
    assert_eq!(closed_tel.last_spectral, resumed_tel.last_spectral);
    assert_eq!(closed_tel.final_time, resumed_tel.final_time);

    // 4. Tampered checkpoint digest is rejected cleanly without mutating live graph.
    let mut tampered = ckpt.clone();
    tampered.state_digest = "0000000000000000".into();
    let before_blocks = resumed.blocks_executed();
    assert!(resumed.restore(&tampered).is_err());
    assert_eq!(resumed.blocks_executed(), before_blocks);
}

#[test]
fn hot_swap_node_preserves_untouched_state_and_rolls_back_on_error() {
    let seed = 99u64;
    let rate = 48_000u32;
    let spec = build_vertical_slice_spec(seed, 0.85).expect("build spec");
    let mut compiled = spec.compile(rate, seed).expect("compile");

    let pre_blocks = 180usize;
    compiled.render_blocks(pre_blocks).expect("render pre-swap");

    let mem_before = compiled
        .node_state_snapshot("memory_slot")
        .expect("memory snapshot before");
    let score_before = compiled
        .node_state_snapshot("score_source")
        .expect("score snapshot before");
    let voice_before = compiled
        .node_state_snapshot("dsp_voice")
        .expect("voice snapshot before");
    let delay_before = compiled
        .node_state_snapshot("causal_delay")
        .expect("delay snapshot before");
    let obs_before = compiled
        .node_state_snapshot("spectral_observer")
        .expect("observer snapshot before");
    let time_before = compiled.time();
    let digest_before = compiled.graph_digest().to_string();

    // Attempt an invalid hot-swap (replace math_kernel with an AgentIntent node lacking ports).
    let invalid_replacement = UnifiedNodeSpec {
        id: "math_kernel".into(),
        config: UnifiedNodeConfig::AgentIntent {
            rate: ExecRate::ControlBlock(DEFAULT_BLOCK_FRAMES),
            initial_intent: AgentIntentPayload::default(),
        },
    };
    let bad_err = hot_swap_node(&mut compiled, "math_kernel", invalid_replacement)
        .expect_err("incompatible hot-swap must fail");
    assert!(
        bad_err.has_code(DiagnosticCode::UnknownSourcePort)
            || bad_err.has_code(DiagnosticCode::UnknownTargetPort)
    );
    // Live graph must be completely untouched after failed swap.
    assert_eq!(compiled.graph_digest(), digest_before);
    assert_eq!(compiled.blocks_executed(), pre_blocks as u64);
    assert_eq!(
        compiled.node_state_snapshot("memory_slot").unwrap().state,
        mem_before.state
    );

    // Perform a valid hot-swap: Kuramoto -> SabraCascade math kernel!
    let sabra_replacement = UnifiedNodeSpec {
        id: "math_kernel".into(),
        config: UnifiedNodeConfig::MathKernel {
            backend: MathKernelBackend::Sabra {
                k0: 1.0,
                lambda: 2.0,
                viscosity: 1e-6,
                base_forcing: 0.4,
                feedback_forcing_gain: 1.6,
                detune_span_cents: 35.0,
            },
            block_frames: DEFAULT_BLOCK_FRAMES,
        },
    };
    let report = hot_swap_node(&mut compiled, "math_kernel", sabra_replacement)
        .expect("valid Sabra hot-swap must succeed");
    assert_eq!(report.swapped_node, "math_kernel");
    assert_ne!(report.old_digest, report.new_digest);
    assert_eq!(report.reinitialized_nodes, vec!["math_kernel"]);
    for expected in [
        "causal_delay",
        "dsp_voice",
        "memory_slot",
        "score_source",
        "spectral_observer",
    ] {
        assert!(
            report.preserved_nodes.contains(&expected.to_string()),
            "expected '{expected}' in preserved_nodes: {:?}",
            report.preserved_nodes
        );
    }

    // Verify exact bit-level preservation of every untouched node and transport clock!
    assert_eq!(compiled.time(), time_before);
    assert_eq!(compiled.blocks_executed(), pre_blocks as u64);
    assert_eq!(
        compiled.node_state_snapshot("memory_slot").unwrap().state,
        mem_before.state
    );
    assert_eq!(
        compiled.node_state_snapshot("score_source").unwrap().state,
        score_before.state
    );
    assert_eq!(
        compiled.node_state_snapshot("dsp_voice").unwrap().state,
        voice_before.state
    );
    assert_eq!(
        compiled.node_state_snapshot("causal_delay").unwrap().state,
        delay_before.state
    );
    assert_eq!(
        compiled
            .node_state_snapshot("spectral_observer")
            .unwrap()
            .state,
        obs_before.state
    );

    // Continue rendering after hot-swap: Sabra kernel takes over seamlessly while MemorySlot continues.
    let post_blocks = 120usize;
    let (_, post_tel) = compiled
        .render_blocks(post_blocks)
        .expect("render post-swap");
    assert!(post_tel.finite && post_tel.peak > 0.005);
    assert_eq!(
        post_tel.last_math.as_ref().map(|m| m.kernel.as_str()),
        Some("sabra")
    );
    assert_eq!(
        post_tel.last_memory.as_ref().map(|m| m.updates),
        Some((pre_blocks + post_blocks) as u64)
    );
}

#[test]
fn semantic_queries_causal_paths_deterministic_mutation_and_equation_backend() {
    let spec = build_vertical_slice_spec(123, 0.80).expect("build spec");
    assert_eq!(spec.schema, UNIFIED_GRAPH_SCHEMA);

    // JSON roundtrip + structural digest determinism
    let json = spec.to_json_pretty().expect("serialize spec");
    let parsed = UnifiedGraphSpec::from_json(&json).expect("deserialize spec");
    assert_eq!(spec.digest().unwrap(), parsed.digest().unwrap());

    // Capability queries
    let breakers = query_nodes_by_capability(&spec, NodeCapability::FeedbackBreaker);
    assert_eq!(breakers.len(), 1);
    assert_eq!(breakers[0].node_id, "causal_delay");
    assert_eq!(
        breakers[0].state_ownership,
        StateOwnership::NodeLocalDelayed
    );

    let persistent = query_nodes_by_capability(&spec, NodeCapability::PersistentState);
    assert_eq!(persistent.len(), 1);
    assert_eq!(persistent[0].node_id, "memory_slot");
    assert_eq!(
        persistent[0].state_ownership,
        StateOwnership::CrossBoundaryMemory
    );

    let audio_producers = query_nodes_by_capability(&spec, NodeCapability::AudioProducer);
    assert_eq!(audio_producers.len(), 1);
    assert_eq!(audio_producers[0].node_id, "dsp_voice");

    // Causal path tracing (feedforward & closed feedback loop)
    let ff_paths =
        trace_causal_paths(&spec, "score_source", "spectral_observer").expect("trace ff");
    assert!(
        ff_paths.len() >= 2,
        "expected direct note path and math_kernel modulation paths, got {ff_paths:?}"
    );
    assert!(ff_paths.iter().any(|p| p.total_delay_blocks == 0));

    let loop_paths =
        trace_causal_paths(&spec, "math_kernel", "math_kernel").expect("trace feedback loop");
    assert!(
        !loop_paths.is_empty(),
        "expected closed feedback loop path on math_kernel"
    );
    assert!(loop_paths
        .iter()
        .all(|p| p.is_feedback_loop && p.total_delay_blocks == 1));
    assert!(loop_paths
        .iter()
        .all(|p| p.hops.iter().any(|h| h.crosses_causal_delay)));

    // Deterministic graph mutation
    let mut_a = mutate_graph_deterministic(&spec, 555, 0).expect("mutate A");
    let mut_b = mutate_graph_deterministic(&spec, 555, 0).expect("mutate B");
    let mut_c = mutate_graph_deterministic(&spec, 555, 1).expect("mutate C");
    assert_eq!(mut_a.after_digest, mut_b.after_digest);
    assert_eq!(mut_a.mutation_summary, mut_b.mutation_summary);
    assert_ne!(mut_a.before_digest, mut_a.after_digest);
    assert_ne!(mut_a.after_digest, mut_c.after_digest);
    mut_a
        .mutated_spec
        .compile(48_000, 555)
        .expect("mutated graph must compile cleanly");

    // Canonical event tie-breaking: (sample_offset, node_stable_id, seq)
    let mut notes = vec![
        TimedNoteEvent {
            sample_offset: 16,
            node_stable_id: "b_node".into(),
            seq: 2,
            tick: 0,
            duration_frames: 100,
            midi: 60,
            cents: 0,
            hz: 261.63,
            velocity: 100,
            glide_cents: 0,
            glide_ms: 0,
            track_name: "lead".into(),
        },
        TimedNoteEvent {
            sample_offset: 16,
            node_stable_id: "a_node".into(),
            seq: 9,
            tick: 0,
            duration_frames: 100,
            midi: 62,
            cents: 0,
            hz: 293.66,
            velocity: 100,
            glide_cents: 0,
            glide_ms: 0,
            track_name: "lead".into(),
        },
        TimedNoteEvent {
            sample_offset: 4,
            node_stable_id: "z_node".into(),
            seq: 5,
            tick: 0,
            duration_frames: 100,
            midi: 64,
            cents: 0,
            hz: 329.63,
            velocity: 100,
            glide_cents: 0,
            glide_ms: 0,
            track_name: "lead".into(),
        },
        TimedNoteEvent {
            sample_offset: 16,
            node_stable_id: "a_node".into(),
            seq: 3,
            tick: 0,
            duration_frames: 100,
            midi: 65,
            cents: 0,
            hz: 349.23,
            velocity: 100,
            glide_cents: 0,
            glide_ms: 0,
            track_name: "lead".into(),
        },
    ];
    sort_note_events(&mut notes);
    let ordered_keys: Vec<(u32, &str, u64)> = notes.iter().map(TimedNoteEvent::order_key).collect();
    assert_eq!(
        ordered_keys,
        vec![
            (4, "z_node", 5),
            (16, "a_node", 3),
            (16, "a_node", 9),
            (16, "b_node", 2),
        ]
    );

    let mut beats = vec![
        TimedBeatEvent {
            sample_offset: 0,
            node_stable_id: "s2".into(),
            seq: 1,
            beat: 0,
            bar: 0,
            beat_in_bar: 0,
            tick: 0,
            bpm: 120.0,
            meter: [4, 4],
        },
        TimedBeatEvent {
            sample_offset: 0,
            node_stable_id: "s1".into(),
            seq: 4,
            beat: 0,
            bar: 0,
            beat_in_bar: 0,
            tick: 0,
            bpm: 120.0,
            meter: [4, 4],
        },
    ];
    sort_beat_events(&mut beats);
    assert_eq!(beats[0].node_stable_id, "s1");
    assert_eq!(beats[1].node_stable_id, "s2");

    // Frontier Equation backend + AgentIntent node integration & checkpointing
    let mut eq_spec = spec.clone();
    for node in &mut eq_spec.nodes {
        if node.id == "math_kernel" {
            node.config = UnifiedNodeConfig::MathKernel {
                backend: MathKernelBackend::Equation {
                    equation: Equation::difference_product(),
                    base_root_hz: 110.0,
                    feedback_hz_span: 55.0,
                },
                block_frames: DEFAULT_BLOCK_FRAMES,
            };
        }
        if node.id == "dsp_voice" {
            node.config = UnifiedNodeConfig::DspVoice {
                instrument: Instrument::preset(Kind::Bass),
                max_voices: 4,
                gain: 0.45,
                tone_mod_depth: 0.85,
                motion_mod_depth: 0.5,
                block_frames: DEFAULT_BLOCK_FRAMES,
            };
        }
    }
    eq_spec.nodes.push(UnifiedNodeSpec {
        id: "agent_intent".into(),
        config: UnifiedNodeConfig::AgentIntent {
            rate: ExecRate::ControlBlock(DEFAULT_BLOCK_FRAMES),
            initial_intent: AgentIntentPayload {
                energy: 0.78,
                brightness: 0.72,
                tension: 0.45,
                coupling: 0.65,
                target_hz: Some(220.0),
                regime: "drive".into(),
            },
        },
    });
    eq_spec.edges.push(UnifiedEdgeSpec {
        from_node: "agent_intent".into(),
        from_port: "intent_out".into(),
        to_node: "dsp_voice".into(),
        to_port: "intent_in".into(),
        gain: 1.0,
    });

    let mut eq_run = eq_spec
        .compile(48_000, 123)
        .expect("compile equation graph");
    let (full_audio, full_tel) = eq_run.render_blocks(80).expect("render equation graph");
    assert!(full_tel.finite && full_tel.peak > 0.01);
    assert_eq!(
        full_tel.last_math.as_ref().map(|m| m.kernel.as_str()),
        Some("equation")
    );
    assert!(matches!(
        eq_run.node_output("agent_intent", "intent_out"),
        Some(PortValue::AgentIntent(_))
    ));

    // Bit-exact checkpoint/restore on Equation + Bass + AgentIntent graph
    let mut eq_split = eq_spec.compile(48_000, 123).expect("compile eq split");
    let (a, _) = eq_split.render_blocks(35).expect("eq part A");
    let ckpt = eq_split.checkpoint().expect("eq checkpoint");
    let mut eq_resumed = eq_spec.compile(48_000, 123).expect("compile eq resumed");
    eq_resumed.restore(&ckpt).expect("eq restore");
    let (b, _) = eq_resumed.render_blocks(45).expect("eq part B");
    let mut joined = a;
    joined.extend_from_slice(&b);
    assert_eq!(joined.len(), full_audio.len());
    for (u, s) in full_audio.iter().zip(joined.iter()) {
        assert_eq!(
            (u[0].to_bits(), u[1].to_bits()),
            (s[0].to_bits(), s[1].to_bits())
        );
    }
}

#[test]
fn rate_convert_downsampling_latches_strictly_on_beat_and_bar_transitions() {
    let seed = 31415u64;
    let rate = 48_000u32;
    let horizon_frames = 192_000u64; // 4.0 s = 2 bars = 8 beats at 120 BPM, 4/4.

    let build_latch_spec = |block_frames: u32| {
        let mut spec = build_vertical_slice_spec(seed, 0.85).expect("base spec");
        spec.bpm = 120.0;
        spec.meter = [4, 4];
        spec.block_frames = block_frames;
        for node in &mut spec.nodes {
            match &mut node.config {
                UnifiedNodeConfig::ScoreSource {
                    block_frames: bf, ..
                }
                | UnifiedNodeConfig::MathKernel {
                    block_frames: bf, ..
                }
                | UnifiedNodeConfig::DspVoice {
                    block_frames: bf, ..
                }
                | UnifiedNodeConfig::SpectralObserver {
                    block_frames: bf, ..
                } => *bf = block_frames,
                UnifiedNodeConfig::CausalDelay { rate: r, .. }
                | UnifiedNodeConfig::MemorySlot { rate: r, .. } => {
                    *r = ExecRate::ControlBlock(block_frames);
                }
                _ => {}
            }
        }
        spec.nodes.push(UnifiedNodeSpec {
            id: "beat_latch".into(),
            config: UnifiedNodeConfig::RateConvert {
                domain: PortDomain::Control,
                unit: SignalUnit::Normalized,
                from_rate: ExecRate::ControlBlock(block_frames),
                to_rate: ExecRate::Beat,
            },
        });
        spec.nodes.push(UnifiedNodeSpec {
            id: "beat_mem".into(),
            config: UnifiedNodeConfig::MemorySlot {
                capacity: 16,
                decay: 0.9,
                rate: ExecRate::Beat,
            },
        });
        spec.nodes.push(UnifiedNodeSpec {
            id: "bar_latch".into(),
            config: UnifiedNodeConfig::RateConvert {
                domain: PortDomain::Control,
                unit: SignalUnit::Normalized,
                from_rate: ExecRate::ControlBlock(block_frames),
                to_rate: ExecRate::Bar,
            },
        });
        spec.nodes.push(UnifiedNodeSpec {
            id: "bar_mem".into(),
            config: UnifiedNodeConfig::MemorySlot {
                capacity: 16,
                decay: 0.9,
                rate: ExecRate::Bar,
            },
        });
        spec.edges.push(UnifiedEdgeSpec {
            from_node: "math_kernel".into(),
            from_port: "tone_mod".into(),
            to_node: "beat_latch".into(),
            to_port: "in".into(),
            gain: 1.0,
        });
        spec.edges.push(UnifiedEdgeSpec {
            from_node: "beat_latch".into(),
            from_port: "out".into(),
            to_node: "beat_mem".into(),
            to_port: "ctrl_in".into(),
            gain: 1.0,
        });
        spec.edges.push(UnifiedEdgeSpec {
            from_node: "math_kernel".into(),
            from_port: "tone_mod".into(),
            to_node: "bar_latch".into(),
            to_port: "in".into(),
            gain: 1.0,
        });
        spec.edges.push(UnifiedEdgeSpec {
            from_node: "bar_latch".into(),
            from_port: "out".into(),
            to_node: "bar_mem".into(),
            to_port: "ctrl_in".into(),
            gain: 1.0,
        });
        spec
    };

    fn control_val(
        g: &bangerlab::unified_graph::CompiledUnifiedGraph,
        node: &str,
        port: &str,
    ) -> f64 {
        match g.node_output(node, port) {
            Some(PortValue::Control(v)) => *v,
            other => panic!("expected Control output for {node}.{port}, got {other:?}"),
        }
    }

    let mut uninterrupted_128 = Vec::new();
    for block_frames in [64u32, 128u32, 256u32] {
        let spec = build_latch_spec(block_frames);
        let mut graph = spec.compile(rate, seed).expect("compile latch graph");
        let n_blocks = (horizon_frames / u64::from(block_frames)) as usize;

        let mut prev_beat: Option<u64> = None;
        let mut prev_bar: Option<u64> = None;
        let mut held_beat = 0.0f64;
        let mut held_bar = 0.0f64;
        let mut beat_latches = 0usize;
        let mut bar_latches = 0usize;
        let mut ignored_upstream_changes = 0usize;

        for _ in 0..n_blocks {
            let t = graph.time();
            graph.step_block().expect("step block");
            let upstream = control_val(&graph, "math_kernel", "tone_mod");
            let beat_out = control_val(&graph, "beat_latch", "out");
            let bar_out = control_val(&graph, "bar_latch", "out");

            if prev_beat != Some(t.beat) {
                assert_eq!(
                    beat_out.to_bits(),
                    upstream.to_bits(),
                    "block_frames={block_frames}: beat_latch must update on beat transition {} -> {}",
                    prev_beat.map_or("init".into(), |b| b.to_string()),
                    t.beat
                );
                held_beat = beat_out;
                prev_beat = Some(t.beat);
                beat_latches += 1;
            } else {
                assert_eq!(
                    beat_out.to_bits(),
                    held_beat.to_bits(),
                    "block_frames={block_frames}: beat_latch changed mid-beat at frame {} (beat {})",
                    t.sample_frame,
                    t.beat
                );
                if upstream.to_bits() != held_beat.to_bits() {
                    ignored_upstream_changes += 1;
                }
            }

            if prev_bar != Some(t.bar) {
                assert_eq!(
                    bar_out.to_bits(),
                    upstream.to_bits(),
                    "block_frames={block_frames}: bar_latch must update on bar transition {} -> {}",
                    prev_bar.map_or("init".into(), |b| b.to_string()),
                    t.bar
                );
                held_bar = bar_out;
                prev_bar = Some(t.bar);
                bar_latches += 1;
            } else {
                assert_eq!(
                    bar_out.to_bits(),
                    held_bar.to_bits(),
                    "block_frames={block_frames}: bar_latch changed mid-bar at frame {} (bar {})",
                    t.sample_frame,
                    t.bar
                );
            }

            if block_frames == 128 {
                uninterrupted_128.push((beat_out.to_bits(), bar_out.to_bits()));
            }
        }

        assert_eq!(
            beat_latches, 8,
            "block_frames={block_frames}: expected 8 beat latches across 2 bars"
        );
        assert_eq!(
            bar_latches, 2,
            "block_frames={block_frames}: expected 2 bar latches across 2 bars"
        );
        assert!(
            ignored_upstream_changes > n_blocks / 4,
            "block_frames={block_frames}: expected non-vacuous mid-beat upstream changes, got {ignored_upstream_changes}"
        );
    }

    // Mid-beat checkpoint/restore preserves last_latched_index without spurious re-latching.
    let spec_128 = build_latch_spec(128);
    let mut paused = spec_128.compile(rate, seed).expect("compile paused");
    paused.render_blocks(50).expect("render pre-checkpoint");
    assert_eq!(paused.time().beat, 0);
    let ckpt = paused.checkpoint().expect("checkpoint mid-beat");
    let ckpt_json = serde_json::to_string(&ckpt).expect("serialize ckpt");
    let restored_ckpt = serde_json::from_str(&ckpt_json).expect("deserialize ckpt");

    let mut resumed = spec_128.compile(rate, seed).expect("compile resumed");
    resumed.restore(&restored_ckpt).expect("restore ckpt");
    for block_idx in 50..300 {
        resumed.step_block().expect("step resumed");
        let beat_bits = control_val(&resumed, "beat_latch", "out").to_bits();
        let bar_bits = control_val(&resumed, "bar_latch", "out").to_bits();
        assert_eq!(
            (beat_bits, bar_bits),
            uninterrupted_128[block_idx],
            "mid-beat checkpoint/restore diverged at block {block_idx}"
        );
    }
}
