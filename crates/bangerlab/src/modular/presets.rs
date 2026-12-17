//! Flagship BangerLab Core v1 modular presets (Self-Regulating Evolving Synthesizer & controls).

use crate::{
    modular::graph::{Connection, ModularGraph, ModuleNode, OutputBinding, ResourceBudget},
    Result, SCHEMA,
};
use std::collections::BTreeMap;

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
pub fn self_regulating_synth(closed_loop: bool) -> ModularGraph {
    let mut nodes = vec![
        ModuleNode {
            id: "seq".into(),
            kind: "sequencer".into(),
            params: params(&[
                ("bpm", 72.0),
                ("steps", 8.0),
                ("slew_ms", 45.0),
                ("step_0", 0.0),       // A2
                ("step_1", 0.0),       // hold
                ("step_2", 0.25),      // C3
                ("step_3", 0.4167),    // D3
                ("step_4", 0.5833),    // E3
                ("step_5", 0.4167),    // D3
                ("step_6", -0.1667),   // G2
                ("step_7", -0.3333),   // F2
            ]),
        },
        ModuleNode {
            id: "env".into(),
            kind: "envelope".into(),
            params: params(&[
                ("attack_s", 0.035),
                ("decay_s", 0.35),
                ("sustain", 0.58),
                ("release_s", 0.42),
                ("hold_s", 0.18),
            ]),
        },
        ModuleNode {
            id: "walk".into(),
            kind: "random_walk".into(),
            params: params(&[
                ("step_hz", 1.4),
                ("step_size", 0.28),
                ("mean_revert", 0.16),
                ("center", 0.0),
                ("min", -1.0),
                ("max", 1.0),
            ]),
        },
        ModuleNode {
            id: "osc_main".into(),
            kind: "oscillator".into(),
            params: params(&[
                ("hz", 110.0),
                ("waveform", 1.0), // polyBLEP saw
                ("detune_cents", -6.0),
                ("pitch_range_oct", 1.0),
                ("gain", 0.58),
            ]),
        },
        ModuleNode {
            id: "osc_sub".into(),
            kind: "oscillator".into(),
            params: params(&[
                ("hz", 55.0),
                ("waveform", 4.0), // warm fold
                ("detune_cents", 5.0),
                ("pitch_range_oct", 1.0),
                ("gain", 0.42),
            ]),
        },
        ModuleNode {
            id: "mix".into(),
            kind: "mixer".into(),
            params: params(&[("gain_1", 0.72), ("gain_2", 0.58), ("master", 0.85)]),
        },
        ModuleNode {
            id: "lfo".into(),
            kind: "lfo".into(),
            params: params(&[
                ("hz", 0.65),
                ("waveform", 0.0),
                ("center", 0.0),
                ("depth", 0.42),
                ("rate_mod_amount", 1.1),
                ("depth_mod_amount", 0.65),
            ]),
        },
        ModuleNode {
            id: "filter".into(),
            kind: "filter".into(),
            params: params(&[
                ("cutoff", 780.0),
                ("resonance", 0.46),
                ("mode", 0.0),
                ("cutoff_mod_oct", 2.2),
                ("res_mod_amount", 0.18),
            ]),
        },
        ModuleNode {
            id: "sat".into(),
            kind: "saturation".into(),
            params: params(&[
                ("drive", 2.1),
                ("asymmetry", 0.09),
                ("mix", 0.85),
                ("output_trim", 0.72),
                ("drive_mod_amount", 1.1),
            ]),
        },
        ModuleNode {
            id: "delay_l".into(),
            kind: "delay".into(),
            params: params(&[
                ("delay_ms", 275.0),
                ("feedback", 0.34),
                ("mix", 0.28),
                ("damp", 0.42),
            ]),
        },
        ModuleNode {
            id: "delay_r".into(),
            kind: "delay".into(),
            params: params(&[
                ("delay_ms", 365.0),
                ("feedback", 0.31),
                ("mix", 0.28),
                ("damp", 0.48),
            ]),
        },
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
            ModuleNode {
                id: "rms".into(),
                kind: "rms".into(),
                params: params(&[("smooth_ms", 95.0), ("gain", 1.0)]),
            },
            ModuleNode {
                id: "fb_rms".into(),
                kind: "control_delay".into(),
                params: params(&[("delay_blocks", 2.0), ("gain", 1.0)]),
            },
            ModuleNode {
                id: "controller".into(),
                kind: "regulator".into(),
                params: params(&[
                    ("target", 0.24),
                    ("kp", 1.6),
                    ("ki", 0.9),
                    ("explore_gain", 0.42),
                    ("out_min", -1.2),
                    ("out_max", 1.2),
                    ("leak", 0.15),
                ]),
            },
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
        ModuleNode {
            id: "air_noise".into(),
            kind: "noise".into(),
            params: params(&[("color", 1.0), ("gain", 0.12)]),
        },
        ModuleNode {
            id: "brightness".into(),
            kind: "spectral_energy".into(),
            params: params(&[("split_hz", 1100.0), ("smooth_ms", 120.0)]),
        },
        ModuleNode {
            id: "fb_bright".into(),
            kind: "control_delay".into(),
            params: params(&[("delay_blocks", 3.0), ("gain", 1.0)]),
        },
        ModuleNode {
            id: "bright_reg".into(),
            kind: "regulator".into(),
            params: params(&[
                ("target", 0.28),
                ("kp", 1.35),
                ("ki", 0.70),
                ("explore_gain", 0.25),
                ("out_min", -1.0),
                ("out_max", 1.0),
                ("leak", 0.18),
            ]),
        },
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

pub fn preset_by_name(name: &str) -> Result<ModularGraph> {
    match name {
        "self-reg-synth" | "self_reg_synth" => Ok(self_regulating_synth(true)),
        "self-reg-open" | "self_reg_open" => Ok(self_regulating_synth(false)),
        "ember-pulse" | "ember_pulse" => Ok(ember_pulse()),
        other => Err(format!(
            "unknown modular preset '{other}' (available: self-reg-synth, self-reg-open, ember-pulse)"
        )
        .into()),
    }
}
