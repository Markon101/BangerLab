//! CLI integration tests for Wave 2 ("The Living Mathematical Orchestra"):
//! `bangerlab civilization`, `bangerlab orchestra`, and `bangerlab unified-graph`.
#![forbid(unsafe_code)]

use bangerlab::{
    load_json, save_json,
    unified_graph::{UnifiedEdgeSpec, UnifiedGraphSpec},
};
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

const BIN: &str = env!("CARGO_BIN_EXE_bangerlab");
static NEXT_DIR: AtomicUsize = AtomicUsize::new(1);

fn fresh_temp_dir(label: &str) -> PathBuf {
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "bangerlab-cli-living-orch-{}-{}-{}",
        std::process::id(),
        id,
        label
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("failed to execute bangerlab binary")
}

fn run_cli_json(args: &[&str]) -> Value {
    let out = run_cli(args);
    assert!(
        out.status.success(),
        "command {:?} failed with status {:?}\nstdout:\n{}\nstderr:\n{}",
        args,
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "command {:?} did not emit valid JSON: {e}\nstdout:\n{}",
            args,
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

#[test]
fn help_surfaces_for_living_orchestra_and_legacy_commands() {
    // Top-level help preserves legacy commands and registers all three new subcommands.
    let top = run_cli(&["--help"]);
    assert!(top.status.success());
    let top_text = String::from_utf8_lossy(&top.stdout);
    for cmd in [
        "civilization",
        "orchestra",
        "unified-graph",
        "crosstalk",
        "afterglow",
        "modular",
        "generate",
        "render",
    ] {
        assert!(
            top_text.contains(cmd),
            "top-level --help missing '{cmd}':\n{top_text}"
        );
    }

    // Civilization subcommands
    let civ_help = run_cli(&["civilization", "--help"]);
    assert!(civ_help.status.success());
    let civ_text = String::from_utf8_lossy(&civ_help.stdout);
    for action in [
        "create", "perform", "branch", "transmit", "compare", "status", "study",
    ] {
        assert!(
            civ_text.contains(action),
            "civilization --help missing '{action}':\n{civ_text}"
        );
    }

    // Orchestra subcommands & render flags
    let orch_help = run_cli(&["orchestra", "--help"]);
    assert!(orch_help.status.success());
    let orch_text = String::from_utf8_lossy(&orch_help.stdout);
    for action in ["render", "ablation"] {
        assert!(
            orch_text.contains(action),
            "orchestra --help missing '{action}':\n{orch_text}"
        );
    }

    let orch_render_help = run_cli(&["orchestra", "render", "--help"]);
    assert!(orch_render_help.status.success());
    let orch_render_text = String::from_utf8_lossy(&orch_render_help.stdout);
    for flag in [
        "--out",
        "--seed",
        "--bars",
        "--root",
        "--tempo",
        "--rate",
        "--sethares",
        "--wasserstein",
        "--sabra",
        "--kuramoto",
        "--sabra-to-kuramoto",
        "--kuramoto-to-sethares",
        "--chamber-to-sethares",
        "--tension-to-wasserstein",
        "--anchor-strength",
        "--reynolds-drive",
        "--groove-grounding",
        "--no-coupling",
    ] {
        assert!(
            orch_render_text.contains(flag),
            "orchestra render --help missing '{flag}':\n{orch_render_text}"
        );
    }

    // Unified-graph subcommands
    let ug_help = run_cli(&["unified-graph", "--help"]);
    assert!(ug_help.status.success());
    let ug_text = String::from_utf8_lossy(&ug_help.stdout);
    for action in ["demo", "validate", "inspect"] {
        assert!(
            ug_text.contains(action),
            "unified-graph --help missing '{action}':\n{ug_text}"
        );
    }
}

#[test]
fn unified_graph_demo_validate_inspect_and_diagnostics() {
    let root = fresh_temp_dir("unified-graph");
    let closed_dir = root.join("demo-closed");
    let open_dir = root.join("demo-open");
    let closed_str = closed_dir.to_str().unwrap();
    let open_str = open_dir.to_str().unwrap();

    // 1. Closed-loop vertical slice demo with --out export
    let demo_json = run_cli_json(&[
        "unified-graph",
        "demo",
        "--out",
        closed_str,
        "--seed",
        "1729",
        "--rate",
        "12000",
    ]);
    assert_eq!(demo_json["open_loop"], Value::Bool(false));
    assert_eq!(demo_json["telemetry"]["finite"], Value::Bool(true));
    assert!(
        demo_json["telemetry"]["frames_rendered"]
            .as_u64()
            .unwrap_or(0)
            > 0
    );
    assert!(
        demo_json["telemetry"]["peak"].as_f64().unwrap_or(0.0) > 0.0,
        "expected non-silent unified-graph demo audio"
    );
    let closed_digest = demo_json["spec_digest"].as_str().unwrap().to_string();
    assert!(!closed_digest.is_empty());

    // 1b. Closed-loop demo without --out prints matching deterministic telemetry only
    let stdout_only_json =
        run_cli_json(&["unified-graph", "demo", "--seed", "1729", "--rate", "12000"]);
    assert_eq!(
        stdout_only_json["spec_digest"].as_str(),
        Some(closed_digest.as_str())
    );
    assert!(stdout_only_json["out"].is_null());

    let wav_path = closed_dir.join("master.wav");
    let graph_path = closed_dir.join("graph.json");
    let report_path = closed_dir.join("report.json");
    assert!(wav_path.is_file(), "master.wav not written");
    assert!(graph_path.is_file(), "graph.json not written");
    assert!(report_path.is_file(), "report.json not written");

    // 2. Overwrite refusal on existing --out directory
    let overwrite = run_cli(&[
        "unified-graph",
        "demo",
        "--out",
        closed_str,
        "--seed",
        "1729",
        "--rate",
        "12000",
    ]);
    assert!(
        !overwrite.status.success(),
        "unified-graph demo must refuse to overwrite existing output directory"
    );

    // 3. Matched open-loop counterfactual demo
    let open_json = run_cli_json(&[
        "unified-graph",
        "demo",
        "--out",
        open_str,
        "--seed",
        "1729",
        "--rate",
        "12000",
        "--open-loop",
    ]);
    assert_eq!(open_json["open_loop"], Value::Bool(true));
    assert_eq!(open_json["delay_gain"].as_f64(), Some(0.0));
    assert_ne!(
        open_json["spec_digest"].as_str(),
        Some(closed_digest.as_str())
    );

    // 4. Validate valid graph JSON
    let graph_str = graph_path.to_str().unwrap();
    let val_ok = run_cli_json(&["unified-graph", "validate", graph_str, "--rate", "12000"]);
    assert_eq!(val_ok["valid"], Value::Bool(true));
    assert_eq!(val_ok["diagnostics"].as_array().unwrap().len(), 0);
    assert_eq!(
        val_ok["summary"]["graph_digest"].as_str(),
        Some(closed_digest.as_str())
    );

    // 5. Validate invalid cyclic graph JSON -> non-zero exit + structured GraphDiagnostic JSON
    let mut bad_spec: UnifiedGraphSpec = load_json(&graph_path).expect("load exported graph.json");
    bad_spec.nodes.retain(|n| n.id != "causal_delay");
    bad_spec
        .edges
        .retain(|e| e.from_node != "causal_delay" && e.to_node != "causal_delay");
    bad_spec.edges.push(UnifiedEdgeSpec {
        from_node: "spectral_observer".into(),
        from_port: "energy_norm".into(),
        to_node: "math_kernel".into(),
        to_port: "feedback_in".into(),
        gain: 0.85,
    });
    let bad_path = root.join("cyclic-invalid.json");
    save_json(&bad_path, &bad_spec).expect("write cyclic spec");

    let bad_out = run_cli(&[
        "unified-graph",
        "validate",
        bad_path.to_str().unwrap(),
        "--rate",
        "12000",
    ]);
    assert!(
        !bad_out.status.success(),
        "cyclic spec must return non-zero exit code"
    );
    let bad_json: Value = serde_json::from_slice(&bad_out.stdout)
        .expect("invalid validate must still emit structured GraphDiagnostic JSON");
    assert_eq!(bad_json["valid"], Value::Bool(false));
    let diags = bad_json["diagnostics"].as_array().unwrap();
    assert!(
        diags
            .iter()
            .any(|d| d["code"].as_str() == Some("instantaneous_cycle")),
        "expected instantaneous_cycle diagnostic, got: {bad_json}"
    );

    // 6. Inspect with capability query & causal path trace
    let inspect_json = run_cli_json(&[
        "unified-graph",
        "inspect",
        graph_str,
        "--rate",
        "12000",
        "--capability",
        "feedback_breaker",
        "--from",
        "score_source",
        "--to",
        "memory_slot",
    ]);
    assert_eq!(
        inspect_json["graph_digest"].as_str(),
        Some(closed_digest.as_str())
    );
    assert_eq!(inspect_json["nodes"].as_array().unwrap().len(), 6);
    assert!(inspect_json["stages"].as_array().unwrap().len() >= 4);
    let cap_matches = inspect_json["capability_query"]["matches"]
        .as_array()
        .unwrap();
    assert_eq!(cap_matches.len(), 1);
    assert_eq!(cap_matches[0]["node_id"].as_str(), Some("causal_delay"));
    let paths = inspect_json["causal_paths"]["paths"].as_array().unwrap();
    assert!(
        !paths.is_empty(),
        "expected causal paths from score_source to memory_slot"
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn orchestra_render_4bar_12khz_and_coupling_controls() {
    let root = fresh_temp_dir("orchestra");
    let full_dir = root.join("full-4bar");
    let uncoupled_dir = root.join("uncoupled-4bar");

    // 1. Short 4-bar fast cross-coupled render at 12 kHz
    let full_json = run_cli_json(&[
        "orchestra",
        "render",
        "--out",
        full_dir.to_str().unwrap(),
        "--seed",
        "1729",
        "--bars",
        "4",
        "--root",
        "D3",
        "--tempo",
        "116",
        "--rate",
        "12000",
    ]);
    assert_eq!(full_json["bars"].as_u64(), Some(4));
    assert_eq!(full_json["root_midi"].as_u64(), Some(50));
    assert_eq!(full_json["rate"].as_u64(), Some(12000));
    assert_eq!(full_json["all_finite"], Value::Bool(true));
    assert_eq!(full_json["clip_samples"].as_u64(), Some(0));
    let peak = full_json["peak"].as_f64().unwrap();
    assert!(peak > 0.01 && peak <= 1.0, "unexpected peak {peak}");
    assert!(full_json["rms_left"].as_f64().unwrap() > 0.0);
    assert!(full_json["rms_right"].as_f64().unwrap() > 0.0);
    assert_eq!(full_json["kernels"]["sethares"], Value::Bool(true));
    assert_eq!(full_json["kernels"]["wasserstein"], Value::Bool(true));
    assert_eq!(full_json["kernels"]["sabra"], Value::Bool(true));
    assert_eq!(full_json["kernels"]["kuramoto"], Value::Bool(true));
    assert_eq!(full_json["coupling_disabled"], Value::Bool(false));
    assert!(
        full_json["reduced_order_caveat"]
            .as_str()
            .unwrap()
            .contains("Navier-Stokes"),
        "missing reduced-order Sabra caveat"
    );
    assert!(full_dir.join("master.wav").is_file());
    assert!(full_dir.join("living-math-trace.json").is_file());
    assert!(full_dir.join("manifest.json").is_file());

    // 2. Verify kernel toggle + --no-coupling flag + bare flags
    let uncoupled_json = run_cli_json(&[
        "orchestra",
        "render",
        "--out",
        uncoupled_dir.to_str().unwrap(),
        "--seed",
        "1729",
        "--bars",
        "4",
        "--rate",
        "12000",
        "--sethares=false",
        "--wasserstein=false",
        "--sabra",
        "--kuramoto",
        "--anchor-strength",
        "0.75",
        "--reynolds-drive",
        "0.45",
        "--groove-grounding",
        "0.80",
        "--no-coupling",
    ]);
    assert_eq!(uncoupled_json["kernels"]["sethares"], Value::Bool(false));
    assert_eq!(uncoupled_json["kernels"]["wasserstein"], Value::Bool(false));
    assert_eq!(uncoupled_json["kernels"]["sabra"], Value::Bool(true));
    assert_eq!(uncoupled_json["kernels"]["kuramoto"], Value::Bool(true));
    assert_eq!(uncoupled_json["coupling_disabled"], Value::Bool(true));
    assert_eq!(
        uncoupled_json["coupling"]["sabra_to_kuramoto"].as_f64(),
        Some(0.0)
    );
    assert_eq!(
        uncoupled_json["coupling"]["kuramoto_to_sethares"].as_f64(),
        Some(0.0)
    );
    assert_eq!(
        uncoupled_json["coupling"]["chamber_to_sethares"].as_f64(),
        Some(0.0)
    );
    assert_eq!(
        uncoupled_json["coupling"]["tension_to_wasserstein"].as_f64(),
        Some(0.0)
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn civilization_create_status_branch_compare_and_transmit() {
    let root = fresh_temp_dir("civilization");
    let founder_dir = root.join("founder");
    let cathedral_dir = root.join("cathedral");
    let founder_str = founder_dir.to_str().unwrap();
    let cathedral_str = cathedral_dir.to_str().unwrap();

    // 1. Create founder civilization
    let created = run_cli_json(&[
        "civilization",
        "create",
        "--dir",
        founder_str,
        "--name",
        "aurora",
        "--ensemble",
        "velvet-band",
        "--env",
        "glass-chamber",
        "--seed",
        "1729",
        "--rate",
        "12000",
    ]);
    assert_eq!(created["lineage"]["name"].as_str(), Some("aurora"));
    assert_eq!(
        created["lineage"]["ensemble_style"].as_str(),
        Some("velvet-band")
    );
    assert_eq!(
        created["lineage"]["environment"].as_str(),
        Some("glass-chamber")
    );
    assert_eq!(created["lineage"]["sample_rate"].as_u64(), Some(12000));
    let founder_id = created["lineage"]["lineage_id"]
        .as_str()
        .unwrap()
        .to_string();
    let founder_digest = created["lineage"]["checkpoint_digest"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(founder_digest.len(), 64);

    // 2. Verify status on founder
    let status = run_cli_json(&["civilization", "status", "--dir", founder_str]);
    assert_eq!(
        status["lineage"]["checkpoint_digest"].as_str(),
        Some(founder_digest.as_str())
    );
    assert_eq!(status["chronicle"]["chain_intact"], Value::Bool(true));
    assert_eq!(status["chronicle"]["matches_checkpoint"], Value::Bool(true));
    assert_eq!(status["musicians"].as_array().unwrap().len(), 5);

    // 3. Branch founder into Cathedral environment
    let branched = run_cli_json(&[
        "civilization",
        "branch",
        "--from",
        founder_str,
        "--to",
        cathedral_str,
        "--name",
        "aurora-cathedral",
        "--env",
        "cathedral",
        "--seed",
        "1729",
    ]);
    assert_eq!(branched["lineage"]["generation"].as_u64(), Some(1));
    assert_eq!(
        branched["lineage"]["environment"].as_str(),
        Some("cathedral")
    );
    assert_eq!(
        branched["lineage"]["parent_lineage_id"].as_str(),
        Some(founder_id.as_str())
    );
    let cathedral_id = branched["lineage"]["lineage_id"]
        .as_str()
        .unwrap()
        .to_string();

    // 4. Compare lineages
    let cmp = run_cli_json(&[
        "civilization",
        "compare",
        "--a",
        founder_str,
        "--b",
        cathedral_str,
    ]);
    assert_eq!(cmp["lineage_a_id"].as_str(), Some(founder_id.as_str()));
    assert_eq!(cmp["lineage_b_id"].as_str(), Some(cathedral_id.as_str()));
    assert_eq!(cmp["environment_a"].as_str(), Some("glass-chamber"));
    assert_eq!(cmp["environment_b"].as_str(), Some("cathedral"));

    // 5. Transmit culture & re-verify receiver status + chronicle continuity
    let tx = run_cli_json(&[
        "civilization",
        "transmit",
        "--donor",
        founder_str,
        "--receiver",
        cathedral_str,
        "--rate",
        "0.5",
        "--seed",
        "99",
    ]);
    assert_eq!(tx["donor_lineage_id"].as_str(), Some(founder_id.as_str()));
    assert_eq!(
        tx["receiver_lineage_id"].as_str(),
        Some(cathedral_id.as_str())
    );

    let after_status = run_cli_json(&["civilization", "status", "--dir", cathedral_str]);
    assert_eq!(after_status["chronicle"]["chain_intact"], Value::Bool(true));
    assert_eq!(
        after_status["chronicle"]["matches_checkpoint"],
        Value::Bool(true)
    );
    assert_eq!(after_status["chronicle"]["entry_count"].as_u64(), Some(2));

    // 6. Perform + idempotent replay on founder civilization (16 bars at 12 kHz, --no-stems)
    let perf1 = run_cli_json(&[
        "civilization",
        "perform",
        "--dir",
        founder_str,
        "--id",
        "cli-p1",
        "--seed",
        "1729",
        "--bars",
        "16",
        "--carry",
        "reset",
        "--plasticity",
        "weights",
        "--gap-s",
        "0.5",
        "--no-stems",
    ]);
    assert_eq!(perf1["idempotent"], Value::Bool(false));
    assert_eq!(perf1["performances_committed"].as_u64(), Some(1));
    let post_p1_digest = perf1["checkpoint_digest"].as_str().unwrap().to_string();
    assert_ne!(post_p1_digest, founder_digest);

    // Idempotent replay with same --id must not mutate state or double-learn
    let perf1_replay = run_cli_json(&[
        "civilization",
        "perform",
        "--dir",
        founder_str,
        "--id",
        "cli-p1",
        "--seed",
        "1729",
        "--bars",
        "16",
        "--no-stems",
        "--idempotent",
    ]);
    assert_eq!(perf1_replay["idempotent"], Value::Bool(true));
    assert_eq!(perf1_replay["performances_committed"].as_u64(), Some(1));
    assert_eq!(
        perf1_replay["checkpoint_digest"].as_str(),
        Some(post_p1_digest.as_str())
    );

    let final_status = run_cli_json(&["civilization", "status", "--dir", founder_str]);
    assert_eq!(final_status["chronicle"]["chain_intact"], Value::Bool(true));
    assert_eq!(
        final_status["chronicle"]["matches_checkpoint"],
        Value::Bool(true)
    );
    assert_eq!(final_status["chronicle"]["entry_count"].as_u64(), Some(1));

    let _ = fs::remove_dir_all(&root);
}
