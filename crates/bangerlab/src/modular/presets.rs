//! Flagship BangerLab Core v1 modular presets (Self-Regulating Evolving Synthesizer & controls).

use crate::{
    modular::graph::{Connection, ModularGraph, ModuleNode, OutputBinding, ResourceBudget},
    Result, SCHEMA,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn node(id: &str, kind: &str, p: &[(&str, f32)], config: Value) -> ModuleNode {
    ModuleNode {
        id: id.into(),
        kind: kind.into(),
        params: params(p),
        config,
    }
}

fn params(items: &[(&str, f32)]) -> BTreeMap<String, f32> {
    items.iter().map(|&(k, v)| (k.to_string(), v)).collect()
}

fn conn(from_node: &str, from_port: &str, to_node: &str, to_port: &str, gain: f32) -> Connection {
    Connection {
        from_node: from_node.into(),
        from_port: from_port.into(),
        to_node: to_node.into(),
        to_port: to_port.into(),
        gain,
        offset: 0.0,
    }
}

/// Core v1 signature experiment: Self-Regulating Evolving Synthesizer.
///
/// Topology:
/// ```text
///   Sequencer (slow harmonic roots) ──► Oscillator (warm saw) ──► Filter ──► Saturation ──► Delay ──► Output
///                                              ▲                    ▲            ▲                     │
///   Random Walk ───────────────────────────────┼────────────────────┘            │                     ▼
///                                              │                   LFO ◄── Regulator ◄── ControlDelay ◄── RMS
/// ```
/// The synthesizer continuously measures its own RMS output through a causal feedback delay,
/// regulates filter breathing and LFO depth toward a live-adjustable energy target, and drifts
/// organically via the mean-reverting random walk.
/// Update existing ModuleNode literals to include config: Value::Null via helper or field.
pub fn self_regulating_synth(closed_loop: bool) -> ModularGraph {
    let mut nodes = vec![
        node(
            "seq",
            "sequencer",
            &[
                ("bpm", 72.0),
                ("steps", 8.0),
                ("slew_ms", 45.0),
                ("step_0", 0.0),
                ("step_1", 0.0),
                ("step_2", 0.25),
                ("step_3", 0.4167),
                ("step_4", 0.5833),
                ("step_5", 0.4167),
                ("step_6", -0.1667),
                ("step_7", -0.3333),
            ],
            Value::Null,
        ),
        node(
            "env",
            "envelope",
            &[
                ("attack_s", 0.035),
                ("decay_s", 0.35),
                ("sustain", 0.58),
                ("release_s", 0.42),
                ("hold_s", 0.18),
            ],
            Value::Null,
        ),
        node(
            "walk",
            "random_walk",
            &[
                ("step_hz", 1.4),
                ("step_size", 0.28),
                ("mean_revert", 0.16),
                ("center", 0.0),
                ("min", -1.0),
                ("max", 1.0),
            ],
            Value::Null,
        ),
        node(
            "osc_main",
            "oscillator",
            &[
                ("hz", 110.0),
                ("waveform", 1.0),
                ("detune_cents", -6.0),
                ("pitch_range_oct", 1.0),
                ("gain", 0.58),
            ],
            Value::Null,
        ),
        node(
            "osc_sub",
            "oscillator",
            &[
                ("hz", 55.0),
                ("waveform", 4.0),
                ("detune_cents", 5.0),
                ("pitch_range_oct", 1.0),
                ("gain", 0.42),
            ],
            Value::Null,
        ),
        node("mix", "mixer", &[("gain_1", 0.72), ("gain_2", 0.58), ("master", 0.85)], Value::Null),
        node(
            "lfo",
            "lfo",
            &[
                ("hz", 0.65),
                ("waveform", 0.0),
                ("center", 0.0),
                ("depth", 0.42),
                ("rate_mod_amount", 1.1),
                ("depth_mod_amount", 0.65),
            ],
            Value::Null,
        ),
        node(
            "filter",
            "filter",
            &[
                ("cutoff", 780.0),
                ("resonance", 0.46),
                ("mode", 0.0),
                ("cutoff_mod_oct", 2.2),
                ("res_mod_amount", 0.18),
            ],
            Value::Null,
        ),
        node(
            "sat",
            "saturation",
            &[
                ("drive", 2.1),
                ("asymmetry", 0.09),
                ("mix", 0.85),
                ("output_trim", 0.72),
                ("drive_mod_amount", 1.1),
            ],
            Value::Null,
        ),
        node("delay_l", "delay", &[("delay_ms", 275.0), ("feedback", 0.34), ("mix", 0.28), ("damp", 0.42)], Value::Null),
        node("delay_r", "delay", &[("delay_ms", 365.0), ("feedback", 0.31), ("mix", 0.28), ("damp", 0.48)], Value::Null),
    ];

    let mut connections = vec![
        conn("seq", "cv", "osc_main", "pitch_mod", 1.0),
        conn("seq", "cv", "osc_sub", "pitch_mod", 1.0),
        conn("seq", "trig", "env", "trig", 1.0),
        conn("env", "out", "osc_main", "amp_mod", 0.85),
        conn("env", "out", "osc_sub", "amp_mod", 0.75),
        conn("osc_main", "out", "mix", "in_1", 1.0),
        conn("osc_sub", "out", "mix", "in_2", 1.0),
        conn("mix", "out", "filter", "in", 1.0),
        conn("lfo", "out", "filter", "cutoff_mod", 0.75),
        conn("env", "out", "filter", "cutoff_mod", 0.55),
        conn("walk", "out", "filter", "res_mod", 0.45),
        conn("filter", "out", "sat", "in", 1.0),
        conn("sat", "out", "delay_l", "in", 1.0),
        conn("sat", "out", "delay_r", "in", 1.0),
    ];

    if closed_loop {
        nodes.extend([
            node("rms", "rms", &[("smooth_ms", 95.0), ("gain", 1.0)], Value::Null),
            node("fb_rms", "control_delay", &[("delay_blocks", 2.0), ("gain", 1.0)], Value::Null),
            node(
                "controller",
                "regulator",
                &[
                    ("target", 0.24),
                    ("kp", 1.6),
                    ("ki", 0.9),
                    ("explore_gain", 0.42),
                    ("out_min", -1.2),
                    ("out_max", 1.2),
                    ("leak", 0.15),
                ],
                Value::Null,
            ),
        ]);
        connections.extend([
            conn("sat", "out", "rms", "in", 1.0),
            conn("rms", "out", "fb_rms", "in", 1.0),
            conn("fb_rms", "out", "controller", "measure", 1.0),
            conn("walk", "out", "controller", "explore_in", 1.0),
            conn("controller", "out", "lfo", "depth_mod", 0.85),
            conn("controller", "out", "lfo", "rate_mod", 0.50),
            conn("controller", "out", "filter", "cutoff_mod", 0.65),
            conn("controller", "out", "sat", "drive_mod", 0.45),
        ]);
    }

    ModularGraph {
        schema: SCHEMA,
        name: if closed_loop {
            "self-regulating-evolving-synth".into()
        } else {
            "self-regulating-synth-open-loop-control".into()
        },
        nodes,
        connections,
        output: OutputBinding {
            node: "delay_l".into(),
            port: "out".into(),
        },
        right_output: Some(OutputBinding {
            node: "delay_r".into(),
            port: "out".into(),
        }),
        budgets: ResourceBudget::default(),
    }
}

/// Dual-feedback spectral + RMS ecosystem preset (Ember preview).
pub fn ember_pulse() -> ModularGraph {
    let mut g = self_regulating_synth(true);
    g.name = "ember-pulse-dual-regulator".into();
    g.nodes.extend([
        node("air_noise", "noise", &[("color", 1.0), ("gain", 0.12)], Value::Null),
        node("brightness", "spectral_energy", &[("split_hz", 1100.0), ("smooth_ms", 120.0)], Value::Null),
        node("fb_bright", "control_delay", &[("delay_blocks", 3.0), ("gain", 1.0)], Value::Null),
        node(
            "bright_reg",
            "regulator",
            &[
                ("target", 0.28),
                ("kp", 1.35),
                ("ki", 0.70),
                ("explore_gain", 0.25),
                ("out_min", -1.0),
                ("out_max", 1.0),
                ("leak", 0.18),
            ],
            Value::Null,
        ),
    ]);
    g.connections.extend([
        conn("env", "out", "air_noise", "amp_mod", 0.90),
        conn("air_noise", "out", "mix", "in_3", 0.55),
        conn("sat", "out", "brightness", "in", 1.0),
        conn("brightness", "out", "fb_bright", "in", 1.0),
        conn("fb_bright", "out", "bright_reg", "measure", 1.0),
        conn("walk", "out", "bright_reg", "explore_in", -0.6),
        conn("bright_reg", "out", "filter", "cutoff_mod", 0.55),
        conn("bright_reg", "out", "delay_l", "mix_mod", 0.35),
        conn("bright_reg", "out", "delay_r", "mix_mod", 0.35),
    ]);
    g
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SympatheticCondition {
    DryBaseline,
    StaticResonator,
    OpenLoopModulation,
    ClosedLoopSympathetic,
}

/// ADP-05 flagship musical demonstration: **Sympathetic Orbit**
/// Combines BangerLab's `voice.orbit`, `voice.concert_grand` (with shared PianoBoard),
/// `frontier.cascade`, and stereo `fx.chorus` -> `fx.pingpong` -> `fx.hall` -> `fx.master_glue`.
pub fn sympathetic_orbit(cond: SympatheticCondition) -> ModularGraph {
    let mut nodes = vec![
        // Lead Orbit melody sequencer (A minor / Dorian motif)
        node(
            "seq_orbit",
            "sequencer",
            &[
                ("bpm", 94.0),
                ("steps", 8.0),
                ("slew_ms", 0.0),
                ("step_0", 0.0),       // A3
                ("step_1", 0.25),      // C4
                ("step_2", 0.5833),    // E4
                ("step_3", 0.75),      // G4
                ("step_4", 0.5833),    // E4
                ("step_5", 0.4167),    // D4
                ("step_6", 0.25),      // C4
                ("step_7", -0.1667),   // G3
            ],
            Value::Null,
        ),
        // Slower Concert Grand harmonic anchor sequencer
        node(
            "seq_piano",
            "sequencer",
            &[
                ("bpm", 47.0),
                ("steps", 4.0),
                ("slew_ms", 0.0),
                ("step_0", 0.0),       // A2
                ("step_1", -0.3333),   // F2
                ("step_2", -0.1667),   // G2
                ("step_3", -0.4167),   // E2
            ],
            Value::Null,
        ),
        node(
            "orbit",
            "voice.orbit",
            &[
                ("base_hz", 220.0),
                ("gate_s", 0.34),
                ("tone", 0.58),
                ("motion", 0.62),
                ("velocity", 0.84),
                ("gain", 0.58),
                ("tone_mod_amt", 0.42),
                ("motion_mod_amt", 0.45),
            ],
            json!({ "max_voices": 4 }),
        ),
        node(
            "piano",
            "voice.concert_grand",
            &[
                ("base_hz", 110.0),
                ("gate_s", 0.92),
                ("tone", 0.52),
                ("motion", 0.46),
                ("velocity", 0.88),
                ("gain", 0.68),
                ("tone_mod_amt", 0.30),
                ("motion_mod_amt", 0.30),
            ],
            json!({ "max_voices": 4 }),
        ),
        node(
            "bus_mix",
            "stereo.mix",
            &[
                ("gain_1", 0.78),
                ("gain_2", 0.86),
                ("gain_3", if cond == SympatheticCondition::DryBaseline { 0.0 } else { 0.42 }),
                ("master", 0.78),
            ],
            Value::Null,
        ),
        node("hpf", "fx.hpf", &[("hz", 38.0)], Value::Null),
        node("chorus", "fx.chorus", &[("amount", 0.36), ("mod_amount", 0.40)], Value::Null),
        node("pingpong", "fx.pingpong", &[("amount", 0.34), ("mod_amount", 0.35)], json!({ "bpm": 94.0 })),
        node(
            "hall",
            "fx.hall",
            &[("mix", 0.30), ("mod_amount", 0.28)],
            json!({ "decay_s": 3.1, "damping_hz": 5400.0, "low_cut_hz": 160.0 }),
        ),
        node("glue", "fx.master_glue", &[("mix", 0.85)], Value::Null),
    ];

    let mut connections = vec![
        conn("seq_orbit", "cv", "orbit", "pitch_oct", 1.0),
        conn("seq_orbit", "trig", "orbit", "strike", 1.0),
        conn("seq_piano", "cv", "piano", "pitch_oct", 1.0),
        conn("seq_piano", "trig", "piano", "strike", 1.0),
        conn("orbit", "left", "bus_mix", "in1_l", 1.0),
        conn("orbit", "right", "bus_mix", "in1_r", 1.0),
        conn("piano", "left", "bus_mix", "in2_l", 1.0),
        conn("piano", "right", "bus_mix", "in2_r", 1.0),
        conn("bus_mix", "out_l", "hpf", "in_l", 1.0),
        conn("bus_mix", "out_r", "hpf", "in_r", 1.0),
        conn("hpf", "out_l", "chorus", "in_l", 1.0),
        conn("hpf", "out_r", "chorus", "in_r", 1.0),
        conn("chorus", "out_l", "pingpong", "in_l", 1.0),
        conn("chorus", "out_r", "pingpong", "in_r", 1.0),
        conn("pingpong", "out_l", "hall", "in_l", 1.0),
        conn("pingpong", "out_r", "hall", "in_r", 1.0),
        conn("hall", "out_l", "glue", "in_l", 1.0),
        conn("hall", "out_r", "glue", "in_r", 1.0),
    ];

    if cond != SympatheticCondition::DryBaseline {
        nodes.push(node(
            "cascade",
            "frontier.cascade",
            &[
                ("root_hz", 110.0),
                ("stretch", 1.03),
                ("coupling", 14.0),
                ("forcing", 1.35),
                ("gain", 0.55),
                ("coupling_mod_amt", 14.0),
            ],
            json!({ "shells": 16 }),
        ));
        connections.extend([
            conn("cascade", "left", "bus_mix", "in3_l", 1.0),
            conn("cascade", "right", "bus_mix", "in3_r", 1.0),
        ]);
    }

    match cond {
        SympatheticCondition::OpenLoopModulation => {
            nodes.extend([
                node("open_lfo", "lfo", &[("hz", 0.42), ("depth", 0.55), ("center", 0.0)], Value::Null),
                node("open_walk", "random_walk", &[("step_hz", 1.1), ("step_size", 0.30)], Value::Null),
            ]);
            connections.extend([
                conn("open_lfo", "out", "orbit", "tone_mod", 0.65),
                conn("open_walk", "out", "orbit", "motion_mod", 0.65),
                conn("open_lfo", "out", "cascade", "coupling_mod", 0.70),
                conn("open_walk", "out", "hall", "mix_mod", 0.45),
                conn("open_lfo", "out", "chorus", "amount_mod", 0.45),
            ]);
        }
        SympatheticCondition::ClosedLoopSympathetic => {
            nodes.extend([
                node("rms_bus", "rms", &[("smooth_ms", 85.0), ("gain", 1.2)], Value::Null),
                node("bright_bus", "spectral_energy", &[("split_hz", 1300.0), ("smooth_ms", 105.0)], Value::Null),
                node("fb_rms", "control_delay", &[("delay_blocks", 2.0), ("gain", 1.0)], Value::Null),
                node("fb_bright", "control_delay", &[("delay_blocks", 3.0), ("gain", 1.0)], Value::Null),
                node("symp_walk", "random_walk", &[("step_hz", 0.9), ("step_size", 0.24)], Value::Null),
                node(
                    "reg_energy",
                    "regulator",
                    &[
                        ("target", 0.26),
                        ("kp", 1.45),
                        ("ki", 0.75),
                        ("explore_gain", 0.30),
                        ("out_min", -1.0),
                        ("out_max", 1.0),
                        ("leak", 0.16),
                    ],
                    Value::Null,
                ),
                node(
                    "reg_bright",
                    "regulator",
                    &[
                        ("target", 0.32),
                        ("kp", 1.30),
                        ("ki", 0.65),
                        ("explore_gain", 0.22),
                        ("out_min", -1.0),
                        ("out_max", 1.0),
                        ("leak", 0.18),
                    ],
                    Value::Null,
                ),
            ]);
            connections.extend([
                // Observe post-mix stereo bus -> causal control delays -> sympathetic regulators
                conn("bus_mix", "out_l", "rms_bus", "in", 1.0),
                conn("bus_mix", "out_r", "bright_bus", "in", 1.0),
                conn("rms_bus", "out", "fb_rms", "in", 1.0),
                conn("bright_bus", "out", "fb_bright", "in", 1.0),
                conn("fb_rms", "out", "reg_energy", "measure", 1.0),
                conn("fb_bright", "out", "reg_bright", "measure", 1.0),
                conn("symp_walk", "out", "reg_energy", "explore_in", 1.0),
                conn("symp_walk", "out", "reg_bright", "explore_in", -0.7),
                // Sympathetic cross-coupling: piano+orbit energy drives cascade & orbit timbre/motion
                conn("reg_bright", "out", "orbit", "tone_mod", 0.75),
                conn("reg_energy", "out", "orbit", "motion_mod", 0.70),
                conn("reg_energy", "out", "cascade", "coupling_mod", 0.85),
                conn("fb_rms", "out", "cascade", "forcing_mod", 1.4),
                conn("reg_bright", "out", "hall", "mix_mod", 0.55),
                conn("reg_energy", "out", "chorus", "amount_mod", 0.50),
            ]);
        }
        _ => {}
    }

    let name = match cond {
        SympatheticCondition::DryBaseline => "sympathetic-orbit-dry-baseline",
        SympatheticCondition::StaticResonator => "sympathetic-orbit-static-resonator",
        SympatheticCondition::OpenLoopModulation => "sympathetic-orbit-open-loop",
        SympatheticCondition::ClosedLoopSympathetic => "sympathetic-orbit-closed-loop",
    };

    ModularGraph {
        schema: SCHEMA,
        name: name.into(),
        nodes,
        connections,
        output: OutputBinding {
            node: "glue".into(),
            port: "out_l".into(),
        },
        right_output: Some(OutputBinding {
            node: "glue".into(),
            port: "out_r".into(),
        }),
        budgets: ResourceBudget::default(),
    }
}

pub fn preset_by_name(name: &str) -> Result<ModularGraph> {
    match name {
        "self-reg-synth" | "self_reg_synth" => Ok(self_regulating_synth(true)),
        "self-reg-open" | "self_reg_open" => Ok(self_regulating_synth(false)),
        "ember-pulse" | "ember_pulse" => Ok(ember_pulse()),
        "sympathetic-orbit" | "sympathetic-orbit-closed" => {
            Ok(sympathetic_orbit(SympatheticCondition::ClosedLoopSympathetic))
        }
        "sympathetic-orbit-dry" => Ok(sympathetic_orbit(SympatheticCondition::DryBaseline)),
        "sympathetic-orbit-static" => Ok(sympathetic_orbit(SympatheticCondition::StaticResonator)),
        "sympathetic-orbit-open" => Ok(sympathetic_orbit(SympatheticCondition::OpenLoopModulation)),
        other => Err(format!(
            "unknown modular preset '{other}' (available: self-reg-synth, self-reg-open, ember-pulse, sympathetic-orbit, sympathetic-orbit-dry, sympathetic-orbit-static, sympathetic-orbit-open)"
        )
        .into()),
    }
}
