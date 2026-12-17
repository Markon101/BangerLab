# CORE-02 & ADP-01..ADP-05 — Universal Patch Bay Adapters & Runtime Hardening

## Objective

Complete **Phase 1 (Universal Patch Bay Adapters)** and **Core v1 Runtime Hardening (`CORE-02`)** so every existing BangerLab synthesis voice, Frontier mathematical generator, and stereo studio effect runs inside the modular graph and persistent controller harness with bit-identical pause/resume and zero changes to offline renderer arithmetic.

## Summary of Changes

### 1. Core Runtime Hardening (`CORE-02`)
- **Contract & Metadata (`crates/bangerlab/src/modular/contract.rs`)**: Bumped `RUNTIME_VERSION = 2`; added `PortRole` (`Generic`, `PitchHz`, `Gate`, `Velocity`, `Trigger`, `AudioLeft`, `AudioRight`, `Normalized`, `FrequencyHz`, `Energy`), `PortSpec::group`, `ObservationSpec` & `Module::observation_spec()`/`observe()`, `UpdateClock`, `SharedResources` (caches `Arc<WaveBank>`), `ModuleBuildContext`, pure side-effect-free `Module::validate_param()`, dynamic `Module::runtime_cost()`, `Module::state_version()`, strict integral checks on `ParamScale::Discrete`, and checked `u32::try_from` bit decoders.
- **Module Correctness (`crates/bangerlab/src/modular/library.rs`)**:
  - `SequencerModule` determines external clock presence from compile-time `ModuleBuildContext` (`connected_inputs[0]` + `clock_source` discrete parameter) and updates `prev_clk` sample-by-sample for block-partition invariance.
  - `CausalDelayModule::restore_state` enforces exact ring length (`delay_blocks * MODULAR_BLOCK`) and cursor bounds; `DelayModule::runtime_cost` reflects actual sample rate.
  - Added `ObservationSpec` readouts to `RmsModule`, `SpectralEnergyModule`, and `RegulatorModule`.
- **Compiled Graph & Persistent Harness (`graph.rs`, `harness.rs`)**:
  - Added per-node `config: Value`, `ResourceBudget::max_connections`, pre-allocated `in_scratch`/`out_scratch`, gathered-input finiteness checks, logical-OR `Trigger` fan-in, graph poisoning on runtime error, role-aware `auto_wire`, `collect_observations()`, and full `graph_digest`/`runtime_version`/`sample_rate`/`seed`/node-set verification on restore.
  - `schedule_event()` validates through pure `validate_param()` without mutating active DSP state; journal replay uses canonical `(frame, seq)` sorting, unique `seq` tracking (`applied_event_seqs`, `journal_watermark`), `state_digest` verification, atomic restore into a freshly compiled graph, and atomic `.wav.tmp` rename on output WAV.

### 2. Universal Patch Bay Adapters (`ADP-01`..`ADP-04`, +44 Modules → 67 Total)
- **Playable Voice Adapters (`crates/bangerlab/src/modular/adapters/voice.rs`, 31 modules)**: Exposes every `dsp::Kind` kernel as `voice.<kind>` with polyphonic voice pooling (`config.max_voices` in `1..=16`, deterministic stealing), shared `Arc<WaveBank>` for `voice.neural`, shared track-level `PianoBoard` bus for `voice.concert_grand`, and bit-exact mid-polyphony pause/resume via per-active-slot `VoiceRecipe` + slice history replay.
- **Frontier Mathematical Adapters (`adapters/frontier.rs`, 4 modules)**: `frontier.hopf`, `frontier.polygon`, `frontier.cascade`, `frontier.equation`.
- **Studio FX & Stereo Bus Adapters (`adapters/effects.rs`, 9 modules)**: `fx.hpf`, `fx.drive` (exact `render.rs` parity), `fx.chorus`, `fx.pingpong`, `fx.air`, `fx.hall`, `fx.master_glue`, `stereo.pan`, `stereo.mix`.
- **Additive Zero-Arithmetic-Change State Codecs**: Added `pub(crate)` `snapshot_json`/`restore_json` codecs to `PianoBoard`, `TrackHpf`, `Chorus`, `PingPongDelay`, `AirShelf`, `HallReverb`, `MasterGlue`, `Hopf`, `SpectralCascade`, and `Program` without altering offline render DSP math.

## Verification

Verified via `cargo test --lib --test core_v1_modular --test phase1_adapters --locked --offline` and `cargo build --release --locked --offline`:

- `core_v1_modular.rs` (6 tests): All 67 catalog modules self-describe cleanly; custom modules, `auto_wire`, invalid-graph rejection, persistent bit-exact pause/resume, and self-regulating synth controls pass.
- `phase1_adapters.rs` (8 tests):
  - **CORE-02 regressions**: pure `schedule_event` preserves active delay ring; out-of-order journal + duplicate `seq` + `state_digest` tamper rejection; `SequencerModule` block-partition invariance; exact `CausalDelayModule` restore validation & `Trigger` OR fan-in.
  - **ADP tests**: all 31 `voice.<kind>` kernels compile and render finite non-silent audio (`voice.neural` shares `Arc<WaveBank>`, `voice.concert_grand` shares `PianoBoard`); Frontier & FX adapters round-trip checkpoints cleanly; **mid-polyphony pause/resume on `sympathetic-orbit-closed` at non-block-aligned frame `19_333` matches uninterrupted run bit-for-bit across all stereo samples and `state_digest`**.

## ADP-05 Audition Study — Sympathetic Orbit (`/sdcard/Download/BangerLab/adp-05-sympathetic-orbit/`)

Four matched 16-second stereo 48 kHz float32 renders at `seed = 1729` holding the `voice.orbit` arpeggio, `voice.concert_grand` bass duet, and stereo studio FX chain (`hpf → chorus → pingpong → hall → glue`) fixed across conditions:

| Take | Preset / Condition | Nodes / Conns | Peak | RMS (L / R) | Centroid (Hz) | Bandwidth (Hz) | Strongest Bin (Hz) | Stereo Corr | Clipped |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **A** | `sympathetic-orbit-dry` (duet + studio chain) | 10 / 18 | 0.5596 | 0.1167 / 0.0984 | 233.0 | 120.6 | 93.75 | 0.930 | 0 |
| **B** | `sympathetic-orbit-static` (+ unmodulated `frontier.cascade`) | 11 / 20 | 0.5747 | 0.1176 / 0.0997 | 233.8 | 124.0 | 93.75 | 0.929 | 0 |
| **C** | `sympathetic-orbit-open` (+ open-loop LFO/walk modulation) | 13 / 25 | 0.5136 | 0.1102 / 0.0934 | 236.9 | 125.9 | 93.75 | 0.910 | 0 |
| **D** | `sympathetic-orbit-closed` (+ causal RMS & brightness feedback) | 18 / 34 | 0.4784 | 0.0964 / 0.0860 | 244.1 | 125.6 | 257.81 | 0.881 | 0 |

## Multimodal Listening Observations (Separate from Measurements)

Reviewed via multimodal audio input on `A_dry_baseline.mp3`, `C_open_loop_mod.mp3`, and `D_closed_loop_sympathetic.mp3`:

- **Take A (`A_dry_baseline.mp3`)**: Clean, resonant duet of the Orbit melodic arpeggio over warm Concert Grand bass notes with gentle stereo delay and hall tail; steady and slightly mechanical across repeats.
- **Take C (`C_open_loop_mod.mp3`)**: Slightly fuller and wider timbre with subtle background Cascade shimmer and periodic chorus/hall swell moving independently of note emphasis.
- **Take D (`D_closed_loop_sympathetic.mp3`)**: Noticeably more cohesive and spacious—the stereo image opens (`0.881` correlation), the melodic Orbit figure sits clearer and brighter in front of the sympathetic Cascade bed, and the hall/chorus bloom responds organically to phrase energy with zero clicks, mud, or clipping.

## Replay Commands

```bash
target/release/bangerlab modular catalog
for cond in sympathetic-orbit-dry sympathetic-orbit-static sympathetic-orbit-open sympathetic-orbit-closed; do
  target/release/bangerlab modular preset "$cond" --out "/tmp/${cond}.json"
  target/release/bangerlab modular validate "/tmp/${cond}.json"
  target/release/bangerlab modular world create "/tmp/world_${cond}" --graph "/tmp/${cond}.json" --seed 1729 --rate 48000
  target/release/bangerlab modular world run "/tmp/world_${cond}" --seconds 16 --out-wav "/tmp/${cond}.wav"
done
```
