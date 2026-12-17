# CORE-01 — BangerLab Core v1: Universal Modular Runtime & Persistent Controller Harness

## Objective

Implement the **BangerLab Core v1** foundation toward *Genesis II — Universal Modular Evolution*:

1. **Universal module contract** (`crates/bangerlab/src/modular/contract.rs`): typed `Audio`/`Control`/`Trigger` ports, introspectable parameters (`type`, `unit`, `min`, `max`, `default`, `scale`, `modulatable`, `mutable`, `mutation_step`, `allowed_rate`), resource cost estimates, deterministic node-keyed seeding, and bit-exact state snapshotting (`f32::to_bits`/`f64::to_bits`).
2. **Foundational 23-module library** (`crates/bangerlab/src/modular/library.rs`):
   - **Mathematics**: `add`, `multiply`, `sine_shaper`, `exp_curve`, `clamp`
   - **Generators**: `oscillator`, `noise`, `pulse`
   - **Controllers**: `lfo`, `envelope`, `random_walk`, `sequencer`
   - **Processing**: `filter` (Cytomic TPT SVF), `delay`, `saturation`
   - **Analysis**: `rms`, `peak`, `spectral_energy`
   - **Routing & Closed-Loop Control**: `mixer`, `feedback_delay` (causal audio), `control_delay` (causal control), `regulator` (homeostatic PI controller), `control_to_audio`
3. **JSON graph, auto-wiring, and compiled block scheduler** (`crates/bangerlab/src/modular/graph.rs`): deterministic Kahn topological ordering, explicit causal feedback requirement, domain enforcement, resource budgeting, and per-block finite checks.
4. **Persistent controller harness** (`crates/bangerlab/src/modular/harness.rs`): durable atomic checkpoints (`world.json`, `checkpoint.json` via temp+`sync_all`+`rename`), append-only `events.jsonl` journal, exact frame-boundary live control updates, and bit-identical pause/resume without adding external Cargo dependencies (`--locked --offline` clean on Termux).

## Acceptance Criteria Verification

All 10 acceptance criteria are verified by `crates/bangerlab/tests/core_v1_modular.rs` (`cargo test --test core_v1_modular --locked --offline`):

- [x] Modules can be added without modifying the core scheduler (`custom_module_works_without_modifying_scheduler`).
- [x] Graphs are described entirely in JSON (`persistent_world_pause_resume_and_live_control_are_bit_identical_to_uninterrupted_run`).
- [x] Compatible modules can be connected automatically (`auto_wire_connects_compatible_typed_modules_cleanly`).
- [x] Parameters change live during execution at exact frame boundaries.
- [x] Feedback is explicitly causal and bounded (`feedback_delay`/`control_delay`; instantaneous cycles rejected).
- [x] Interrupted execution resumes bit-for-bit deterministically across disk checkpoints (`a.to_bits() == b.to_bits()` across all 28,000 non-block-aligned stereo frames + identical `state_digest`).
- [x] Identical seeds and event histories reproduce identical output.
- [x] Invalid graphs, domain mismatches, budget overflows, and non-finite outputs fail safely (`rejects_instantaneous_cycles_domain_mismatches_budget_overflow_and_nans`).
- [x] Existing BangerLab functionality remains intact (`cargo test --locked --offline`).
- [x] Playable Self-Regulating Evolving Synthesizer audition rendered and reviewed.

## Audition Study (`/sdcard/Download/BangerLab/core-v1-self-reg-synth/`)

Four matched 16-second stereo 48 kHz float32 renders at `seed = 1729`:

| Take | Preset / Condition | Peak | RMS (L / R) | Centroid (Hz) | Bandwidth (Hz) | Stereo Corr | Clipped |
|---|---|---:|---:|---:|---:|---:|---:|
| **A** | `self-reg-open` (matched open-loop control) | 0.5963 | 0.1660 / 0.1674 | 203.4 | 280.2 | 0.873 | 0 |
| **B** | `self-reg-synth` (closed-loop RMS regulator, continuous 16s) | 0.6248 | 0.1746 / 0.1761 | 215.3 | 343.2 | 0.873 | 0 |
| **C** | `self-reg-synth` (paused at 8s, live `world control` lift, resumed 8s) | 0.6350 | 0.1838 / 0.1853 | 235.6 | 494.6 | 0.873 | 0 |
| **D** | `ember-pulse` (dual RMS + spectral brightness regulators, stereo) | 0.6054 | 0.1683 / 0.1700 | 239.2 | 481.9 | 0.746 | 0 |

## Multimodal Listening Observations (Separate from Measurements)

Reviewed via multimodal audio input on `B_self_reg_continuous.mp3`, `C_resumed_live_control_16s.mp3`, and `D_ember_pulse_16s.mp3` (both before and after refinement):

- **Take B (`B_self_reg_continuous.mp3`)**: Clean, warm analog-style bass line with smooth portamento glides and organic filter breathing driven by the closed-loop RMS regulator and LFO; zero clicks or harsh artifacts.
- **Take C (`C_resumed_live_control_16s.mp3`)**: Matches Take B through `0:08`, then blooms cleanly right at the `0:08` resume boundary where the queued `world control` updates (`controller.target=0.38`, `controller.explore_gain=0.85`, `filter.cutoff=1350`) open the filter and enrich upper harmonics without any seam or discontinuity.
- **Take D (`D_ember_pulse_16s.mp3`)**: Initial audition had a noticeable static pink-noise floor sitting behind the dual-regulator stereo movement. Connecting `env.out -> air_noise.amp_mod` (gain `0.90`, mix `0.55`) made the airy shimmer breathe dynamically with each articulated phrase while preserving the wider stereo field (`0.746` correlation).

## Replay Commands

```bash
target/release/bangerlab modular catalog
target/release/bangerlab modular preset self-reg-synth --out self_reg_synth.json
target/release/bangerlab modular world create /tmp/world_live --graph self_reg_synth.json --seed 1729 --rate 48000
target/release/bangerlab modular world run /tmp/world_live --seconds 8 --out-wav part1.wav
target/release/bangerlab modular world control /tmp/world_live --node controller --param target --value 0.38
target/release/bangerlab modular world control /tmp/world_live --node controller --param explore_gain --value 0.85
target/release/bangerlab modular world control /tmp/world_live --node filter --param cutoff --value 1350
target/release/bangerlab modular world run /tmp/world_live --seconds 8 --out-wav part2.wav
target/release/bangerlab modular world status /tmp/world_live
```
