//! Acceptance tests for BangerLab Core v1: Universal Modular Runtime & Persistent Controller Harness.

use bangerlab::{
    modular::{
        contract::{
            CostEstimate, ModulationRate, Module, ModuleCategory, ModuleDescriptor, ParamScale,
            ParamSpec, PortSpec, SignalDomain,
        },
        default_registry, ember_pulse, self_regulating_synth, Connection, ModularGraph,
        ModularHarness, ModuleNode, OutputBinding, PersistentWorld, ResourceBudget,
    },
    Result, SCHEMA,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("bangerlab_core_v1_{tag}_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

// Custom third-party module added strictly via Module trait + registry (zero scheduler changes).
struct CustomInverter {
    desc: ModuleDescriptor,
    gain: f32,
}

impl CustomInverter {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "custom_inverter".into(),
            category: ModuleCategory::Mathematics,
            description: "Test custom module registered externally".into(),
            inputs: vec![PortSpec::audio_in("in", true, "Input")],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "Inverted output")],
            params: vec![ParamSpec::float(
                "gain",
                "ratio",
                0.0,
                2.0,
                1.0,
                ParamScale::Linear,
                false,
                true,
                0.1,
                ModulationRate::Block,
                "Inversion gain",
            )],
            cost: CostEstimate {
                cpu_units: 1,
                memory_bytes: 32,
            },
            is_causal_delay: false,
        }
    }
    fn create(_rate: u32, _seed: u64, params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        let gain = params.get("gain").copied().unwrap_or(1.0);
        Ok(Box::new(Self {
            desc: Self::desc(),
            gain,
        }))
    }
}

impl Module for CustomInverter {
    fn descriptor(&self) -> ModuleDescriptor {
        self.desc.clone()
    }
    fn set_param(&mut self, name: &str, value: f32) -> Result<()> {
        if name == "gain" {
            self.gain = value;
            Ok(())
        } else {
            Err(format!("unknown param {name}").into())
        }
    }
    fn params(&self) -> BTreeMap<String, f32> {
        BTreeMap::from([("gain".into(), self.gain)])
    }
    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        for i in 0..len {
            outputs[0][i] = -inputs[0][i] * self.gain;
        }
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({})
    }
    fn restore_state(&mut self, _state: &Value) -> Result<()> {
        Ok(())
    }
}

struct NanEmitter;
impl NanEmitter {
    fn desc() -> ModuleDescriptor {
        ModuleDescriptor {
            kind: "nan_emitter".into(),
            category: ModuleCategory::Generator,
            description: "Fault injection module emitting NaN".into(),
            inputs: vec![],
            outputs: vec![PortSpec::out("out", SignalDomain::Audio, "NaN output")],
            params: vec![],
            cost: CostEstimate {
                cpu_units: 1,
                memory_bytes: 16,
            },
            is_causal_delay: false,
        }
    }
    fn create(_rate: u32, _seed: u64, _params: &BTreeMap<String, f32>) -> Result<Box<dyn Module>> {
        Ok(Box::new(Self))
    }
}
impl Module for NanEmitter {
    fn descriptor(&self) -> ModuleDescriptor {
        Self::desc()
    }
    fn set_param(&mut self, name: &str, _value: f32) -> Result<()> {
        Err(format!("unknown param {name}").into())
    }
    fn params(&self) -> BTreeMap<String, f32> {
        BTreeMap::new()
    }
    fn process(&mut self, _inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        outputs[0][..len].fill(f32::NAN);
        Ok(())
    }
    fn snapshot_state(&self) -> Value {
        json!({})
    }
    fn restore_state(&mut self, _state: &Value) -> Result<()> {
        Ok(())
    }
}

#[test]
fn catalog_exposes_all_registered_introspectable_modules() {
    let reg = default_registry();
    let descs = reg.descriptors();
    assert_eq!(descs.len(), 69);
    for d in &descs {
        assert!(!d.kind.is_empty());
        assert!(!d.outputs.is_empty());
        for p in &d.params {
            assert!(p.min <= p.default && p.default <= p.max, "bad bounds on {}.{}", d.kind, p.name);
            assert!(p.validate_value(p.default).is_ok());
            assert!(p.validate_value(f32::NAN).is_err());
        }
    }
    // Verify JSON introspection schema matches evolutionary discovery needs
    let filter_desc = reg.descriptor("filter").unwrap();
    let cutoff = filter_desc.param_spec("cutoff").unwrap();
    let j = serde_json::to_value(cutoff).unwrap();
    assert_eq!(j["name"], "cutoff");
    assert_eq!(j["unit"], "Hz");
    assert_eq!(j["scale"], "logarithmic");
    assert_eq!(j["modulatable"], true);
    assert_eq!(j["mutable"], true);
}

#[test]
fn custom_module_works_without_modifying_scheduler() {
    let mut reg = default_registry();
    reg.register(CustomInverter::desc(), CustomInverter::create)
        .unwrap();

    let graph = ModularGraph {
        schema: SCHEMA,
        name: "custom-ext".into(),
        nodes: vec![
            ModuleNode {
                id: "osc".into(),
                kind: "oscillator".into(),
                params: BTreeMap::from([("hz".into(), 220.0), ("waveform".into(), 0.0)]),
                config: Value::Null,
            },
            ModuleNode {
                id: "inv".into(),
                kind: "custom_inverter".into(),
                params: BTreeMap::from([("gain".into(), 0.5)]),
                config: Value::Null,
            },
        ],
        connections: vec![Connection {
            from_node: "osc".into(),
            from_port: "out".into(),
            to_node: "inv".into(),
            to_port: "in".into(),
            gain: 1.0,
            offset: 0.0,
        }],
        output: OutputBinding {
            node: "inv".into(),
            port: "out".into(),
        },
        right_output: None,
        budgets: ResourceBudget::default(),
    };

    let mut h = ModularHarness::new(&graph, &reg, 48_000, 1729).unwrap();
    let mut samples = Vec::new();
    h.render_frames(512, |chunk| {
        samples.extend_from_slice(chunk);
        Ok(())
    })
    .unwrap();
    assert_eq!(samples.len(), 512);
    assert!(samples.iter().any(|s| s[0].abs() > 0.1));
}

#[test]
fn auto_wire_connects_compatible_typed_modules_cleanly() {
    let reg = default_registry();
    let bare = ModularGraph {
        schema: SCHEMA,
        name: "unwired-synth".into(),
        nodes: vec![
            ModuleNode {
                id: "lfo".into(),
                kind: "lfo".into(),
                params: BTreeMap::new(),
                config: Value::Null,
            },
            ModuleNode {
                id: "osc".into(),
                kind: "oscillator".into(),
                params: BTreeMap::new(),
                config: Value::Null,
            },
            ModuleNode {
                id: "flt".into(),
                kind: "filter".into(),
                params: BTreeMap::new(),
                config: Value::Null,
            },
            ModuleNode {
                id: "sat".into(),
                kind: "saturation".into(),
                params: BTreeMap::new(),
                config: Value::Null,
            },
        ],
        connections: vec![],
        output: OutputBinding {
            node: "sat".into(),
            port: "out".into(),
        },
        right_output: None,
        budgets: ResourceBudget::default(),
    };

    // Unwired graph fails required input check
    assert!(bare.compile(&reg, 48_000, 1).is_err());

    // Auto-wired graph compiles and produces valid audio
    let wired = bare.auto_wire(&reg).unwrap();
    assert!(wired.connections.len() >= 3);
    let mut h = ModularHarness::new(&wired, &reg, 48_000, 1).unwrap();
    let telemetry = h.render_frames(1024, |_| Ok(())).unwrap();
    assert!(telemetry.peak > 0.05 && telemetry.peak.is_finite());
}

#[test]
fn rejects_instantaneous_cycles_domain_mismatches_budget_overflow_and_nans() {
    let mut reg = default_registry();
    reg.register(NanEmitter::desc(), NanEmitter::create).unwrap();

    // 1. Instantaneous cycle (add -> filter -> add without causal delay)
    let cycle_graph = ModularGraph {
        schema: SCHEMA,
        name: "bad-cycle".into(),
        nodes: vec![
            ModuleNode { id: "a".into(), kind: "add".into(), params: BTreeMap::new(), config: Value::Null },
            ModuleNode { id: "f".into(), kind: "filter".into(), params: BTreeMap::new(), config: Value::Null },
        ],
        connections: vec![
            Connection { from_node: "a".into(), from_port: "out".into(), to_node: "f".into(), to_port: "in".into(), gain: 1.0, offset: 0.0 },
            Connection { from_node: "f".into(), from_port: "out".into(), to_node: "a".into(), to_port: "a".into(), gain: 0.5, offset: 0.0 },
        ],
        output: OutputBinding { node: "f".into(), port: "out".into() },
        right_output: None,
        budgets: ResourceBudget::default(),
    };
    let err = cycle_graph.compile(&reg, 48_000, 1).err().unwrap().to_string();
    assert!(err.contains("cycle"), "expected cycle error, got: {err}");

    // 2. Domain mismatch (Audio -> Control)
    let bad_domain = ModularGraph {
        schema: SCHEMA,
        name: "bad-domain".into(),
        nodes: vec![
            ModuleNode { id: "osc".into(), kind: "oscillator".into(), params: BTreeMap::new(), config: Value::Null },
            ModuleNode { id: "flt".into(), kind: "filter".into(), params: BTreeMap::new(), config: Value::Null },
        ],
        connections: vec![
            Connection { from_node: "osc".into(), from_port: "out".into(), to_node: "flt".into(), to_port: "in".into(), gain: 1.0, offset: 0.0 },
            Connection { from_node: "osc".into(), from_port: "out".into(), to_node: "flt".into(), to_port: "cutoff_mod".into(), gain: 1.0, offset: 0.0 },
        ],
        output: OutputBinding { node: "flt".into(), port: "out".into() },
        right_output: None,
        budgets: ResourceBudget::default(),
    };
    assert!(bad_domain.compile(&reg, 48_000, 1).is_err());

    // 3. Budget overflow
    let mut over_budget = self_regulating_synth(true);
    over_budget.budgets.max_nodes = 3;
    assert!(over_budget.compile(&reg, 48_000, 1).is_err());

    // 4. Non-finite sample guard
    let nan_graph = ModularGraph {
        schema: SCHEMA,
        name: "nan-check".into(),
        nodes: vec![ModuleNode { id: "bad".into(), kind: "nan_emitter".into(), params: BTreeMap::new(), config: Value::Null }],
        connections: vec![],
        output: OutputBinding { node: "bad".into(), port: "out".into() },
        right_output: None,
        budgets: ResourceBudget::default(),
    };
    let mut h = ModularHarness::new(&nan_graph, &reg, 48_000, 1).unwrap();
    let proc_err = h.render_frames(64, |_| Ok(())).err().unwrap().to_string();
    assert!(proc_err.contains("non-finite"), "expected non-finite error, got: {proc_err}");
}

#[test]
fn persistent_world_pause_resume_and_live_control_are_bit_identical_to_uninterrupted_run() {
    let reg = default_registry();
    let graph = self_regulating_synth(true);

    // JSON round-trip check
    let json_text = serde_json::to_string_pretty(&graph).unwrap();
    let parsed: ModularGraph = serde_json::from_str(&json_text).unwrap();

    let total_a: u64 = 12_345; // deliberately not a multiple of MODULAR_BLOCK (128)
    let total_b: u64 = 15_655;
    let total_all = total_a + total_b;
    let mid_event_frame = total_a + 2_111;

    // Reference uninterrupted run with the exact same scheduled control events
    let mut ref_harness = ModularHarness::new(&parsed, &reg, 48_000, 4242).unwrap();
    ref_harness
        .schedule_event(total_a, "controller".into(), "target".into(), 0.42, Some("raise target".into()))
        .unwrap();
    ref_harness
        .schedule_event(mid_event_frame, "filter".into(), "cutoff".into(), 1950.0, Some("open filter".into()))
        .unwrap();

    let mut ref_audio = Vec::with_capacity(total_all as usize);
    ref_harness
        .render_frames(total_all, |chunk| {
            ref_audio.extend_from_slice(chunk);
            Ok(())
        })
        .unwrap();
    let ref_ckpt = ref_harness.checkpoint(None).unwrap();

    // Persistent on-disk world: create -> run(A) -> fresh open -> queue controls -> run(B)
    let dir = temp_dir("pause_resume");
    let world_dir = dir.join("world");
    let wav_a = dir.join("part_a.wav");
    let wav_b = dir.join("part_b.wav");

    PersistentWorld::create(&world_dir, "test-world".into(), parsed, &reg, 48_000, 4242).unwrap();
    let w1 = PersistentWorld::open(&world_dir).unwrap();
    w1.run(&reg, total_a, Some(&wav_a)).unwrap();

    // Simulate process restart: open fresh PersistentWorld, queue live control updates, resume
    let w2 = PersistentWorld::open(&world_dir).unwrap();
    w2.queue_control(&reg, "controller".into(), "target".into(), 0.42, None, Some("raise target".into()))
        .unwrap();
    w2.queue_control(&reg, "filter".into(), "cutoff".into(), 1950.0, Some(mid_event_frame), Some("open filter".into()))
        .unwrap();
    let (_tel_b, resumed_ckpt) = w2.run(&reg, total_b, Some(&wav_b)).unwrap();

    // Concatenate WAV A + WAV B and verify bit-for-bit equality against uninterrupted ref_audio!
    let mut resumed_audio = Vec::with_capacity(total_all as usize);
    for p in [&wav_a, &wav_b] {
        let mut reader = hound::WavReader::open(p).unwrap();
        let samps: Vec<f32> = reader.samples::<f32>().map(|s| s.unwrap()).collect();
        for pair in samps.chunks_exact(2) {
            resumed_audio.push([pair[0], pair[1]]);
        }
    }

    assert_eq!(resumed_audio.len(), ref_audio.len());
    for (idx, (a, b)) in resumed_audio.iter().zip(ref_audio.iter()).enumerate() {
        assert_eq!(
            a[0].to_bits(),
            b[0].to_bits(),
            "left channel bit mismatch at frame {idx}: {} vs {}",
            a[0],
            b[0]
        );
        assert_eq!(
            a[1].to_bits(),
            b[1].to_bits(),
            "right channel bit mismatch at frame {idx}: {} vs {}",
            a[1],
            b[1]
        );
    }
    assert_eq!(resumed_ckpt.frame, ref_ckpt.frame);
    assert_eq!(resumed_ckpt.state_digest, ref_ckpt.state_digest);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn self_regulating_synth_differs_from_open_loop_control_and_ember_preset_runs_cleanly() {
    let reg = default_registry();
    let closed = self_regulating_synth(true);
    let open = self_regulating_synth(false);

    let mut h_closed = ModularHarness::new(&closed, &reg, 48_000, 1729).unwrap();
    let mut h_open = ModularHarness::new(&open, &reg, 48_000, 1729).unwrap();

    let mut a_closed = Vec::new();
    let mut a_open = Vec::new();
    let t_closed = h_closed
        .render_frames(48_000 * 3, |c| {
            a_closed.extend_from_slice(c);
            Ok(())
        })
        .unwrap();
    let t_open = h_open
        .render_frames(48_000 * 3, |c| {
            a_open.extend_from_slice(c);
            Ok(())
        })
        .unwrap();

    assert_eq!(t_closed.clipped_samples, 0);
    assert!(t_closed.rms_left > 0.05);
    assert!(t_open.rms_left > 0.05);
    let max_diff = a_closed
        .iter()
        .zip(a_open.iter())
        .map(|(x, y)| (x[0] - y[0]).abs())
        .fold(0.0f32, f32::max);
    assert!(
        max_diff > 0.05,
        "closed-loop regulator should measurably alter waveform vs open-loop control (max_diff={max_diff})"
    );

    // Also verify ember_pulse dual-regulator preset compiles and runs cleanly
    let ember = ember_pulse();
    let mut h_ember = ModularHarness::new(&ember, &reg, 48_000, 1729).unwrap();
    let t_ember = h_ember.render_frames(48_000 * 2, |_| Ok(())).unwrap();
    assert_eq!(t_ember.clipped_samples, 0);
    assert!(t_ember.rms_left > 0.05);
    assert!(t_ember.control_readouts.contains_key("brightness.out"));
    assert!(t_ember.control_readouts.contains_key("rms.out"));
}
