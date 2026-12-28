//! Universal Patch Bay adapters for all 33 BangerLab DSP voice kernels (`voice.<kind>`).
//!
//! Keeps `dsp::Voice`, `dsp::PianoBoard`, and `neural::WaveBank` completely authoritative:
//! - Programmatic registration for all 33 `dsp::Kind` presets.
//! - Deterministic polyphonic voice pool (`max_voices` config, default 4, up to 16) with
//!   explicit stealing policy (free -> oldest released -> quietest -> oldest active -> slot tie-break).
//! - Shared `Arc<WaveBank>` for `Kind::Neural` via `SharedResources`.
//! - Track-level shared `PianoBoard` bus for `Kind::ConcertGrand` (voices -> ordered sum -> board -> stereo).
//! - Bit-exact checkpointing via per-active-slot `VoiceRecipe` + slice control history replay
//!   and `PianoBoard::snapshot_json()`.

use crate::{
    dsp::{Instrument, Kind, PianoBoard, PianoModel, Stereo, Voice},
    modular::contract::{
        f32_bits, f32_from_bits_field, param_or_default, u64_field, usize_field, CostEstimate,
        ModulationRate, Module, ModuleBuildContext, ModuleCategory, ModuleDescriptor,
        ModuleRegistry, ObservationSpec, ParamScale, ParamSpec, PortRole, PortSpec, SignalDomain,
        MODULAR_BLOCK,
    },
    neural::WaveBank,
    require,
    rng::derive,
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

pub const ALL_VOICE_KINDS: [(Kind, &str); 33] = [
    (Kind::Neural, "neural"),
    (Kind::Additive, "additive"),
    (Kind::Bass, "bass"),
    (Kind::Waveguide, "waveguide"),
    (Kind::Modal, "modal"),
    (Kind::Kick, "kick"),
    (Kind::Snare, "snare"),
    (Kind::Hat, "hat"),
    (Kind::Swell, "swell"),
    (Kind::Orbit, "orbit"),
    (Kind::Formant, "formant"),
    (Kind::CrossPm, "cross_pm"),
    (Kind::Crash, "crash"),
    (Kind::Riser, "riser"),
    (Kind::Cascade, "cascade"),
    (Kind::Reese, "reese"),
    (Kind::PunchKick, "punch_kick"),
    (Kind::CrispSnare, "crisp_snare"),
    (Kind::SpectralPad, "spectral_pad"),
    (Kind::WavePacket, "wave_packet"),
    (Kind::AnalogBrass, "analog_brass"),
    (Kind::PulseBass, "pulse_bass"),
    (Kind::GatedSnare, "gated_snare"),
    (Kind::AirChoir, "air_choir"),
    (Kind::SubBoom, "sub_boom"),
    (Kind::TunedDrop, "tuned_drop"),
    (Kind::Rumble, "rumble"),
    (Kind::PipeOrgan, "pipe_organ"),
    (Kind::GrandPiano, "grand_piano"),
    (Kind::FlueOrgan, "flue_organ"),
    (Kind::ConcertGrand, "concert_grand"),
    (Kind::HyperGlass, "hyper_glass"),
    (Kind::PrismPluck, "prism_pluck"),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SliceControl {
    len: usize,
    tone_bits: u32,
    motion_bits: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct VoiceRecipe {
    note_id: u64,
    instrument: Instrument,
    hz: f32,
    start_frame: usize,
    gate_frame: usize,
    velocity: u8,
    seed: u64,
    glide_cents: i16,
    glide_ms: u16,
    history: Vec<SliceControl>,
}

struct VoiceSlot {
    recipe: VoiceRecipe,
    voice: Voice,
    last_rms: f32,
}

struct VoiceAdapterModule {
    desc: ModuleDescriptor,
    kind: Kind,
    rate: u32,
    seed: u64,
    max_voices: usize,
    pitch_hz_connected: bool,
    gate_connected: bool,
    piano_model: Option<PianoModel>,
    // params: base_hz, gate_s, attack_s, release_s, tone, motion, velocity, gain, tone_mod_amt, motion_mod_amt
    p: [f32; 10],
    frame: usize,
    note_counter: u64,
    prev_gate: f32,
    prev_strike: f32,
    slots: Vec<Option<VoiceSlot>>,
    bank: Option<Arc<WaveBank>>,
    board: Option<PianoBoard>,
    stereo_buf: [Stereo; MODULAR_BLOCK],
    tone_buf: [f32; MODULAR_BLOCK],
    motion_buf: [f32; MODULAR_BLOCK],
    last_active_norm: f32,
    last_peak: f32,
}

fn voice_descriptor(kind: Kind, name: &str) -> ModuleDescriptor {
    let preset = Instrument::preset(kind);
    let default_hz = if kind.percussion() { 110.0 } else { 220.0 };
    let default_gate = if kind.percussion() { 0.12 } else { 0.45 };
    ModuleDescriptor {
        kind: format!("voice.{name}"),
        category: ModuleCategory::Instrument,
        description: format!(
            "Polyphonic BangerLab DSP voice adapter wrapping authoritative Kind::{kind:?} kernel"
        ),
        inputs: vec![
            PortSpec::control_in_role("pitch_oct", PortRole::Normalized, false, 0.0, "Octave offset relative to base_hz"),
            PortSpec::control_in_role("pitch_hz", PortRole::PitchHz, false, default_hz, "Optional absolute frequency override (Hz)"),
            PortSpec::control_in_role("gate", PortRole::Gate, false, 0.0, "Held gate control (>0.5 triggers note)"),
            PortSpec::trigger_in("strike", false, "Explicit note strike / retrigger pulse"),
            PortSpec::control_in_role("velocity", PortRole::Velocity, false, 0.85, "Normalized note-on velocity [0..1]"),
            PortSpec::control_in_role("tone_mod", PortRole::Normalized, false, 0.0, "Additive tone modulation"),
            PortSpec::control_in_role("motion_mod", PortRole::Normalized, false, 0.0, "Additive motion modulation"),
            PortSpec::control_in_role("gain_mod", PortRole::Normalized, false, 1.0, "Output gain multiplier"),
        ],
        outputs: vec![
            PortSpec::out_role("left", SignalDomain::Audio, PortRole::AudioLeft, Some("stereo"), "Left audio output"),
            PortSpec::out_role("right", SignalDomain::Audio, PortRole::AudioRight, Some("stereo"), "Right audio output"),
            PortSpec::out_role("active", SignalDomain::Control, PortRole::Normalized, None, "Active voice fraction [0..1]"),
            PortSpec::out("finished", SignalDomain::Trigger, "Pulse emitted when a voice finishes release"),
        ],
        params: vec![
            ParamSpec::float("base_hz", "Hz", 24.0, 4000.0, default_hz, ParamScale::Logarithmic, true, true, 0.08, ModulationRate::Event, "Base fundamental frequency"),
            ParamSpec::float("gate_s", "s", 0.02, 8.0, default_gate, ParamScale::Logarithmic, false, true, 0.08, ModulationRate::Event, "Scheduled note gate length"),
            ParamSpec::float("attack_s", "s", 0.0005, 5.0, preset.attack_s, ParamScale::Logarithmic, false, true, 0.03, ModulationRate::Event, "Voice attack time"),
            ParamSpec::float("release_s", "s", 0.005, 5.0, preset.release_s, ParamScale::Logarithmic, false, true, 0.05, ModulationRate::Event, "Voice release time"),
            ParamSpec::float("tone", "norm", 0.0, 1.0, preset.tone, ParamScale::Linear, true, true, 0.06, ModulationRate::Block, "Voice timbre/tone control"),
            ParamSpec::float("motion", "norm", 0.0, 1.0, preset.motion, ParamScale::Linear, true, true, 0.06, ModulationRate::Block, "Voice motion/expression control"),
            ParamSpec::float("velocity", "norm", 0.05, 1.0, 0.85, ParamScale::Linear, true, true, 0.06, ModulationRate::Event, "Default strike velocity"),
            ParamSpec::float("gain", "ratio", 0.0, 2.0, 0.72, ParamScale::Linear, true, true, 0.08, ModulationRate::Block, "Instrument bus output gain"),
            ParamSpec::float("tone_mod_amt", "ratio", -1.0, 1.0, 0.45, ParamScale::Bipolar, false, true, 0.08, ModulationRate::Control, "Tone modulation scaling"),
            ParamSpec::float("motion_mod_amt", "ratio", -1.0, 1.0, 0.45, ParamScale::Bipolar, false, true, 0.08, ModulationRate::Control, "Motion modulation scaling"),
        ],
        cost: CostEstimate {
            cpu_units: match kind {
                Kind::ConcertGrand | Kind::Cascade | Kind::WavePacket | Kind::FlueOrgan => 24,
                Kind::Neural
                | Kind::Formant
                | Kind::SpectralPad
                | Kind::GrandPiano
                | Kind::HyperGlass => 16,
                Kind::PrismPluck => 12,
                _ => 10,
            },
            memory_bytes: 16_384,
        },
        is_causal_delay: false,
    }
}

impl VoiceAdapterModule {
    fn create_for_kind(kind: Kind, name: &str, ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
        let desc = voice_descriptor(kind, name);
        let mut p = [0.0; 10];
        for (i, spec) in desc.params.iter().enumerate() {
            p[i] = param_or_default(ctx.params, spec)?;
        }
        let max_voices = ctx
            .config
            .get("max_voices")
            .and_then(|v| v.as_u64())
            .map(|v| v as usize)
            .unwrap_or(4);
        require(
            (1..=16).contains(&max_voices),
            format!("voice max_voices must be 1..=16 (got {max_voices})"),
        )?;

        let piano_model = if kind == Kind::ConcertGrand {
            if let Some(pm_val) = ctx.config.get("piano_model") {
                Some(serde_json::from_value::<PianoModel>(pm_val.clone())?)
            } else {
                Some(PianoModel::default())
            }
        } else {
            None
        };

        let bank = if kind == Kind::Neural {
            Some(ctx.resources.neural_wave_bank(ctx.seed, ctx.rate)?)
        } else {
            None
        };
        let board = if let Some(pm) = piano_model {
            Some(PianoBoard::new(ctx.rate, pm.soundboard))
        } else {
            None
        };

        let pitch_hz_connected = ctx.connected_inputs.get(1).copied().unwrap_or(false);
        let gate_connected = ctx.connected_inputs.get(2).copied().unwrap_or(false);

        let mut slots = Vec::with_capacity(max_voices);
        for _ in 0..max_voices {
            slots.push(None);
        }

        Ok(Box::new(Self {
            desc,
            kind,
            rate: ctx.rate,
            seed: ctx.seed,
            max_voices,
            pitch_hz_connected,
            gate_connected,
            piano_model,
            p,
            frame: 0,
            note_counter: 0,
            prev_gate: 0.0,
            prev_strike: 0.0,
            slots,
            bank,
            board,
            stereo_buf: [[0.0; 2]; MODULAR_BLOCK],
            tone_buf: [0.0; MODULAR_BLOCK],
            motion_buf: [0.0; MODULAR_BLOCK],
            last_active_norm: 0.0,
            last_peak: 0.0,
        }))
    }

    fn current_instrument(&self) -> Instrument {
        Instrument {
            schema: crate::SCHEMA,
            kind: self.kind,
            attack_s: self.p[2],
            release_s: self.p[3],
            tone: self.p[4],
            motion: self.p[5],
            piano_model: self.piano_model,
        }
    }

    fn allocate_slot(&self, now_frame: usize) -> usize {
        // 1. Free slot (lowest index tie-break)
        if let Some(idx) = self.slots.iter().position(|s| s.is_none()) {
            return idx;
        }
        // 2. Oldest released voice
        if let Some((idx, _)) = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let slot = s.as_ref()?;
                (now_frame >= slot.recipe.gate_frame).then_some((i, slot.recipe.start_frame))
            })
            .min_by_key(|&(i, start)| (start, i))
        {
            return idx;
        }
        // 3. Quietest voice, breaking ties by oldest start_frame then slot index
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let slot = s.as_ref()?;
                Some((i, slot.last_rms.to_bits(), slot.recipe.start_frame))
            })
            .min_by_key(|&(i, rms, start)| (rms, start, i))
            .map(|(i, _, _)| i)
            .unwrap_or(0)
    }

    fn trigger_note(&mut self, onset_frame: usize, hz: f32, velocity_norm: f32) {
        self.note_counter += 1;
        let note_id = self.note_counter;
        let inst = self.current_instrument();
        let gate_frames = ((self.p[1] * self.rate as f32).round() as usize).max(1);
        let gate_frame = onset_frame + gate_frames;
        let vel_u8 = ((velocity_norm.clamp(0.01, 1.0) * 127.0).round() as u8).clamp(1, 127);
        let note_seed = derive(self.seed, &[0x564f_4943_4501, note_id]);
        let safe_hz = hz.clamp(20.0, self.rate as f32 * 0.44);
        let voice = Voice::new(inst, self.rate, safe_hz, onset_frame, gate_frame, vel_u8, note_seed);
        let recipe = VoiceRecipe {
            note_id,
            instrument: inst,
            hz: safe_hz,
            start_frame: onset_frame,
            gate_frame,
            velocity: vel_u8,
            seed: note_seed,
            glide_cents: 0,
            glide_ms: 0,
            history: Vec::new(),
        };
        let slot_idx = self.allocate_slot(onset_frame);
        self.slots[slot_idx] = Some(VoiceSlot {
            recipe,
            voice,
            last_rms: 1.0,
        });
    }
}

impl Module for VoiceAdapterModule {
    fn descriptor(&self) -> ModuleDescriptor {
        self.desc.clone()
    }

    fn set_param(&mut self, name: &str, value: f32) -> Result<()> {
        let idx = self
            .desc
            .params
            .iter()
            .position(|s| s.name == name)
            .ok_or_else(|| format!("unknown parameter '{name}' for '{}'", self.desc.kind))?;
        self.desc.params[idx].validate_value(value)?;
        self.p[idx] = value;
        Ok(())
    }

    fn params(&self) -> BTreeMap<String, f32> {
        self.desc
            .params
            .iter()
            .zip(self.p.iter())
            .map(|(s, &v)| (s.name.clone(), v))
            .collect()
    }

    fn runtime_cost(&self) -> CostEstimate {
        let per_voice = match self.kind {
            Kind::Waveguide => 12_288,
            Kind::Cascade => crate::dsp::cascade_voice_bytes() + 1024,
            Kind::HyperGlass => crate::dsp::hyper_glass_voice_bytes() + 1024,
            Kind::PrismPluck => crate::dsp::prism_pluck_voice_bytes() + 1024,
            Kind::ConcertGrand => 16_384,
            Kind::FlueOrgan => 16_384,
            _ => 2048,
        };
        let board_bytes = if self.board.is_some() { 1024 } else { 0 };
        CostEstimate {
            cpu_units: self.desc.cost.cpu_units * self.max_voices.min(4) as u32 / 2,
            memory_bytes: std::mem::size_of::<Self>() + self.max_voices * per_voice + board_bytes,
        }
    }

    fn observation_spec(&self) -> &[ObservationSpec] {
        static SPEC: OnceLock<Vec<ObservationSpec>> = OnceLock::new();
        SPEC.get_or_init(|| {
            vec![
                ObservationSpec { name: "active_voices".into(), unit: "ratio".into(), min: 0.0, max: 1.0 },
                ObservationSpec { name: "output_peak".into(), unit: "norm".into(), min: 0.0, max: 2.0 },
            ]
        })
    }

    fn observe(&self, destination: &mut [f32]) {
        if let Some(s) = destination.get_mut(0) {
            *s = self.last_active_norm;
        }
        if let Some(s) = destination.get_mut(1) {
            *s = self.last_peak;
        }
    }

    fn process(&mut self, inputs: &[&[f32]], outputs: &mut [&mut [f32]], len: usize) -> Result<()> {
        let pitch_oct = inputs[0];
        let pitch_hz_in = inputs[1];
        let gate_in = inputs[2];
        let strike_in = inputs[3];
        let vel_in = inputs[4];
        let tone_mod = inputs[5];
        let motion_mod = inputs[6];
        let gain_mod = inputs[7];

        // Clear stereo accumulation buffer
        for s in &mut self.stereo_buf[..len] {
            *s = [0.0, 0.0];
        }

        // Evaluate block-level tone & motion controls (stable across split blocks)
        let block_tone = (self.p[4] + tone_mod[0] * self.p[8]).clamp(0.0, 1.0);
        let block_motion = (self.p[5] + motion_mod[0] * self.p[9]).clamp(0.0, 1.0);
        self.tone_buf[..len].fill(block_tone);
        self.motion_buf[..len].fill(block_motion);
        let tone_bits = block_tone.to_bits();
        let motion_bits = block_motion.to_bits();

        // Detect note onsets sample-by-sample (rising gate or rising strike; simultaneous = 1 note)
        for i in 0..len {
            let g = gate_in[i];
            let st = strike_in[i];
            let gate_rise = self.gate_connected && g > 0.5 && self.prev_gate <= 0.5;
            let strike_rise = st > 0.5 && self.prev_strike <= 0.5;
            self.prev_gate = g;
            self.prev_strike = st;
            if gate_rise || strike_rise {
                let hz = if self.pitch_hz_connected && pitch_hz_in[i] > 16.0 {
                    pitch_hz_in[i]
                } else {
                    self.p[0] * 2.0f32.powf(pitch_oct[i].clamp(-4.0, 4.0))
                };
                let vel = if vel_in[i] > 0.0 { vel_in[i] } else { self.p[6] };
                self.trigger_note(self.frame + i, hz, vel);
            }
        }

        let start = self.frame;
        let stop = start + len;
        let bank_ref = self.bank.as_deref();
        let mut any_finished = false;
        let mut active_count = 0usize;

        // Render active voices in canonical slot order
        for slot_opt in &mut self.slots {
            let mut finished_slot = false;
            if let Some(slot) = slot_opt.as_mut() {
                let mut voice_out = [[0.0f32; 2]; MODULAR_BLOCK];
                let slice_out = &mut voice_out[..len];
                let ctrl = (&self.tone_buf[..len], &self.motion_buf[..len]);
                slot.voice
                    .render_controlled(start, slice_out, [1.0, 1.0], bank_ref, Some(ctrl));
                let mut sq = 0.0f32;
                for i in 0..len {
                    self.stereo_buf[i][0] += slice_out[i][0];
                    self.stereo_buf[i][1] += slice_out[i][1];
                    sq += slice_out[i][0] * slice_out[i][0] + slice_out[i][1] * slice_out[i][1];
                }
                slot.last_rms = (sq / (2.0 * len as f32)).sqrt();
                slot.recipe.history.push(SliceControl {
                    len,
                    tone_bits,
                    motion_bits,
                });
                if slot.voice.end <= stop {
                    finished_slot = true;
                    any_finished = true;
                } else {
                    active_count += 1;
                }
            }
            if finished_slot {
                *slot_opt = None;
            }
        }

        // Shared ConcertGrand soundboard runs after ordered voice summation
        if let Some(board) = &mut self.board {
            for s in &mut self.stereo_buf[..len] {
                board.process(s);
            }
        }

        let (o0, rest1) = outputs.split_at_mut(1);
        let (o1, rest2) = rest1.split_at_mut(1);
        let (o2, o3) = rest2.split_at_mut(1);
        let out_l = &mut o0[0][..len];
        let out_r = &mut o1[0][..len];
        let out_active = &mut o2[0][..len];
        let out_fin = &mut o3[0][..len];

        let active_norm = active_count as f32 / self.max_voices as f32;
        let mut peak = 0.0f32;
        for i in 0..len {
            let g = self.p[7] * gain_mod[i].clamp(0.0, 2.0);
            let l = (self.stereo_buf[i][0] * g).clamp(-4.0, 4.0);
            let r = (self.stereo_buf[i][1] * g).clamp(-4.0, 4.0);
            out_l[i] = l;
            out_r[i] = r;
            out_active[i] = active_norm;
            out_fin[i] = 0.0;
            peak = peak.max(l.abs()).max(r.abs());
        }
        if any_finished && len > 0 {
            out_fin[len - 1] = 1.0;
        }
        self.last_active_norm = active_norm;
        self.last_peak = peak;
        self.frame = stop;
        Ok(())
    }

    fn snapshot_state(&self) -> Value {
        let slots_json: Vec<Value> = self
            .slots
            .iter()
            .map(|opt| match opt {
                Some(s) => json!({
                    "recipe": s.recipe,
                    "last_rms_bits": f32_bits(s.last_rms),
                }),
                None => Value::Null,
            })
            .collect();
        json!({
            "frame": self.frame,
            "note_counter": self.note_counter,
            "prev_gate_bits": f32_bits(self.prev_gate),
            "prev_strike_bits": f32_bits(self.prev_strike),
            "slots": slots_json,
            "board": self.board.as_ref().map(PianoBoard::snapshot_json),
        })
    }

    fn restore_state(&mut self, state: &Value) -> Result<()> {
        self.frame = usize_field(state, "frame")?;
        self.note_counter = u64_field(state, "note_counter")?;
        self.prev_gate = f32_from_bits_field(state, "prev_gate_bits")?;
        self.prev_strike = f32_from_bits_field(state, "prev_strike_bits")?;

        let arr = state
            .get("slots")
            .and_then(|v| v.as_array())
            .ok_or("missing voice slots array in snapshot")?;
        require(
            arr.len() == self.max_voices,
            format!(
                "voice slot count mismatch: expected {}, got {}",
                self.max_voices,
                arr.len()
            ),
        )?;

        let bank_ref = self.bank.as_deref();
        let mut scratch = [[0.0f32; 2]; MODULAR_BLOCK];
        let mut t_buf = [0.0f32; MODULAR_BLOCK];
        let mut m_buf = [0.0f32; MODULAR_BLOCK];

        for (slot_dst, item) in self.slots.iter_mut().zip(arr.iter()) {
            if item.is_null() {
                *slot_dst = None;
                continue;
            }
            let recipe: VoiceRecipe = serde_json::from_value(
                item.get("recipe")
                    .cloned()
                    .ok_or("missing voice recipe")?,
            )?;
            let last_rms = f32_from_bits_field(item, "last_rms_bits")?;
            let mut voice = Voice::new(
                recipe.instrument,
                self.rate,
                recipe.hz,
                recipe.start_frame,
                recipe.gate_frame,
                recipe.velocity,
                recipe.seed,
            )
            .with_glide(recipe.glide_cents, recipe.glide_ms);

            // Replay exact block control trajectory so internal oscillators, rings, waveguides,
            // and RNGs land on the exact bit state at `self.frame`!
            let total_hist: usize = recipe.history.iter().map(|h| h.len).sum();
            let mut cursor = self.frame.saturating_sub(total_hist);
            for h in &recipe.history {
                let tone = f32::from_bits(h.tone_bits);
                let motion = f32::from_bits(h.motion_bits);
                require(tone.is_finite() && motion.is_finite(), "non-finite voice history")?;
                let mut rem = h.len;
                while rem > 0 {
                    let step = rem.min(MODULAR_BLOCK);
                    t_buf[..step].fill(tone);
                    m_buf[..step].fill(motion);
                    scratch[..step].fill([0.0, 0.0]);
                    voice.render_controlled(
                        cursor,
                        &mut scratch[..step],
                        [1.0, 1.0],
                        bank_ref,
                        Some((&t_buf[..step], &m_buf[..step])),
                    );
                    cursor += step;
                    rem -= step;
                }
            }
            *slot_dst = Some(VoiceSlot {
                recipe,
                voice,
                last_rms,
            });
        }

        if let Some(board) = &mut self.board {
            if let Some(bv) = state.get("board").filter(|v| !v.is_null()) {
                board.restore_json(bv)?;
            }
        }
        Ok(())
    }
}

macro_rules! register_voice {
    ($reg:expr, $kind:expr, $name:expr) => {{
        fn factory(ctx: &ModuleBuildContext<'_>) -> Result<Box<dyn Module>> {
            VoiceAdapterModule::create_for_kind($kind, $name, ctx)
        }
        $reg.register_with_context(voice_descriptor($kind, $name), factory)?;
    }};
}

pub fn register_voice_adapters(reg: &mut ModuleRegistry) -> Result<()> {
    register_voice!(reg, Kind::Neural, "neural");
    register_voice!(reg, Kind::Additive, "additive");
    register_voice!(reg, Kind::Bass, "bass");
    register_voice!(reg, Kind::Waveguide, "waveguide");
    register_voice!(reg, Kind::Modal, "modal");
    register_voice!(reg, Kind::Kick, "kick");
    register_voice!(reg, Kind::Snare, "snare");
    register_voice!(reg, Kind::Hat, "hat");
    register_voice!(reg, Kind::Swell, "swell");
    register_voice!(reg, Kind::Orbit, "orbit");
    register_voice!(reg, Kind::Formant, "formant");
    register_voice!(reg, Kind::CrossPm, "cross_pm");
    register_voice!(reg, Kind::Crash, "crash");
    register_voice!(reg, Kind::Riser, "riser");
    register_voice!(reg, Kind::Cascade, "cascade");
    register_voice!(reg, Kind::Reese, "reese");
    register_voice!(reg, Kind::PunchKick, "punch_kick");
    register_voice!(reg, Kind::CrispSnare, "crisp_snare");
    register_voice!(reg, Kind::SpectralPad, "spectral_pad");
    register_voice!(reg, Kind::WavePacket, "wave_packet");
    register_voice!(reg, Kind::AnalogBrass, "analog_brass");
    register_voice!(reg, Kind::PulseBass, "pulse_bass");
    register_voice!(reg, Kind::GatedSnare, "gated_snare");
    register_voice!(reg, Kind::AirChoir, "air_choir");
    register_voice!(reg, Kind::SubBoom, "sub_boom");
    register_voice!(reg, Kind::TunedDrop, "tuned_drop");
    register_voice!(reg, Kind::Rumble, "rumble");
    register_voice!(reg, Kind::PipeOrgan, "pipe_organ");
    register_voice!(reg, Kind::GrandPiano, "grand_piano");
    register_voice!(reg, Kind::FlueOrgan, "flue_organ");
    register_voice!(reg, Kind::ConcertGrand, "concert_grand");
    register_voice!(reg, Kind::HyperGlass, "hyper_glass");
    register_voice!(reg, Kind::PrismPluck, "prism_pluck");
    Ok(())
}
