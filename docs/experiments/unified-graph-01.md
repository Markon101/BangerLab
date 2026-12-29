# UG-01 · Unified Musical Event and Signal Graph (Vertical Slice)

## Architectural question

BangerLab's earlier decision records ([ADR 0001](../decisions/0001-genesis.md)
and [ADR 0002](../decisions/0002-frontier.md)) deliberately separated the
symbolic score renderer (`music.rs` + `render.rs`), minimal mono signal patch
(`graph.rs`), and Frontier equation register VM (`frontier/equation.rs`) while
foundational baselines were established. By Wave 1, the codebase spanned **10
distinct musical, signal, ecological, acoustic, evaluation, and export
representations**.

Can BangerLab unify these subsystems under a single **strongly typed, multirate,
deterministic event-and-signal graph IR** (`UNIFIED_GRAPH_SCHEMA = 1`) built via
**compatibility adapters** over existing authoritative engines—enforcing
physical/musical units, explicit rate conversion, cycle-free causal feedback,
bit-exact JSON checkpoints, and atomic live `hot_swap_node`—without rewriting or
regressing any existing production or research pipeline?

`UG-01` documents [ADR 0003](../decisions/0003-unified-musical-graph.md) and its
working vertical slice in `crates/bangerlab/src/unified_graph.rs`
(`#![forbid(unsafe_code)]`, zero new Cargo dependencies, commit `af2ff36`),
verified by five integration test suites in
`crates/bangerlab/tests/unified_graph.rs`.

## Summary of ADR 0003 and the 10-representation audit

[ADR 0003](../decisions/0003-unified-musical-graph.md) audits all 10 existing
representations side by side—(1) Symbolic `Score` (`music.rs`, `render.rs`),
(2) Minimal `Patch` (`graph.rs`), (3) `ModularGraph` + `PersistentWorld`
(`modular/`), (4) `Equation` VM & `lab_math.rs` (`frontier/`), (5) `BandEcology`
(`band.rs`, `crosstalk.rs`), (6) `EmberEcology` (`modular/ember/ecology.rs`),
(7) `ModalChamber`, `BeatListener`, & `AutonomousDesk` (`desk.rs`), (8) `ORACLE`
evaluators & `PreferenceLedger` (`oracle.rs`), (9) `ComposerGenotype`
(`composer_evo.rs`), and (10) Aligned export bundles (`export.rs`)—and isolates
five recurring architectural seams:

1. **Silent flat-`f32` unit loss**: `modular/graph.rs` checks `SignalDomain`
   only; `PortRole` is advisory, so wiring `Hz` directly to `Cents` compiles
   silently, and structured payloads (`NoteEvent`, `SpectralObs`, `MathState`,
   `MemorySlot`) require bespoke imperative loops.
2. **Fragmented clocks and implicit rate boundaries**: `960 PPQ` symbolic ticks,
   beat-level ecologies, 128-frame modular blocks, 1-sample register VMs,
   2048/4096-sample FFT windows, and composition-boundary plasticity run on
   disconnected clocks.
3. **All-or-nothing graph snapshots**: `modular/graph.rs` enforces exact
   `graph_digest` equality on `restore_state`, preventing incremental live node
   swaps that keep untouched voices and persistent memory intact.
4. **Flat sequential graph execution**: `modular/graph.rs` compiles to one
   sequential list rather than dependency-layered stages capable of canonical
   parallel reduction.
5. **Opaque string errors**: validation errors return `String` rather than
   structured machine-readable diagnostics that automated search or composition
   agents can repair deterministically.

**Why compatibility adapters beat a big-bang rewrite**: Wrapping authoritative
engines (`music::Score`, `dsp::Voice`, `KuramotoEnsemble`, `SabraCascade`,
`Equation`, causal `rustfft`) preserves all verified listening baselines, zero
performance regression in existing inner loops, and ADR 0002's opt-in research
discipline while providing an incremental migration path.

## Typed multirate graph design

```mermaid
flowchart LR
  SS["ScoreSource\n(music::Score)"] -->|"NoteEvent / AudioBlock(128)"| DV["DspVoice\n(dsp::Voice + WaveBank/PianoBoard)"]
  SS -->|"BeatEvent / Beat"| MK["MathKernel\n(Kuramoto / Sabra / Equation)"]
  MK -->|"Control [Normalized] / ControlBlock(128)"| DV
  MK -->|"Control [Cents] / ControlBlock(128)"| DV
  DV -->|"Audio [Linear] / AudioBlock(128)"| SO["SpectralObserver\n(Causal 512-pt FFT)"]
  SO -->|"Control [Normalized] / ControlBlock(128)"| CD["CausalDelay\n(1+ block ring, gain=0.85 or 0.0)"]
  CD -.->|"Delayed Causal Feedback"| MK
  CD -->|"Control [Normalized]"| MS["MemorySlot\n(CrossBoundaryMemory)"]
  SO -->|"SpectralObs"| MS
  MK -->|"MathState"| MS
```

- **8 `PortDomain`s**: `Audio`, `Control`, `NoteEvent`, `BeatEvent`,
  `SpectralObs`, `MathState`, `MemorySlot`, `AgentIntent`.
- **8 `SignalUnit`s**: `Linear`, `Hz`, `Cents`, `Seconds`, `Db`, `Normalized`,
  `Radians`, `Dimensionless`.
- **6 `ExecRate`s**: `AudioSample`, `AudioBlock(u32)`, `ControlBlock(u32)`,
  `Beat`, `Bar`, `PerformanceBoundary`.
- **5 `StateOwnership` tiers**: `Stateless`, `NodeLocalFast`,
  `NodeLocalDelayed`, `CrossBoundaryMemory`, `SharedImmutable`.
- **Strict compile-time edge invariant & structured diagnostics**:
  An edge `(u.p_out -> v.p_in)` compiles **if and only if**
  `u.domain == v.domain && u.unit == v.unit && u.rate == v.rate`. Validation
  runs a full pass and returns structured `GraphDiagnostic` records
  (`DomainMismatch`, `UnitMismatch`, `InvalidRateConversion`,
  `MissingRequiredInput`, `InstantaneousCycle`, `BudgetExceeded`, etc.) with
  actionable repair suggestions (`UnitConvert`, `RateConvert`, `CausalDelay`).
- **Dual `TimeContext` & canonical event ordering**:
  Every block receives `TimeContext { sample_frame, sample_rate, tick, beat,
  bar, bpm, meter }` synchronized via exact `u128` rational arithmetic at
  `960 PPQ`. Structured fan-in events (`TimedNoteEvent`, `TimedBeatEvent`) sort
  deterministically by `(sample_offset, node_stable_id, seq)`; audio and control
  fan-ins reduce in canonical `(from_node, from_port, edge_index)` wire order
  across compact Kahn dependency layers (`ExecutionStage`).
- **Causal feedback safety & open-loop control**:
  Compilation excludes edges entering `CausalDelay` (`is_causal_delay == true`,
  `delay_blocks >= 1`, `MAX_DELAY_BLOCKS = 1024`) from the instantaneous DAG;
  any remaining cycle is rejected with `DiagnosticCode::InstantaneousCycle` and
  the exact deterministic `cycle_nodes` path. Execution runs two-phase
  (Stage-0 read of oldest ring entry → topological stage evaluation → canonical
  Phase-2 delay commit). Setting `CausalDelay.gain = 0.0` gives a zero-code-change
  open-loop counterfactual control.
- **Bit-exact checkpoints, atomic `hot_swap_node`, and agent introspection**:
  - `GraphCheckpoint` serializes all runtime state using pure integer bit
    patterns (plus exact `VoiceReplayRecipe` slice replay for mid-note
    `dsp::Voice` accuracy) guarded by FNV-1a `graph_digest` and `state_digest`.
  - `hot_swap_node` compiles the candidate topology first, rolls back atomically
    with zero live mutation on any diagnostic error, and transfers bit-exact
    runtime state for every untouched node while preserving `TimeContext` and
    `blocks_executed`.
  - Agent query/evolution APIs: `query_nodes_by_capability`,
    `trace_causal_paths` (feedforward and feedback loop enumeration with exact
    `total_delay_blocks`), and `mutate_graph_deterministic`.

## Implemented vertical slice vs. proposed future extensions

Keeping strict honesty about scope boundaries (matching
[ADR 0003](../decisions/0003-unified-musical-graph.md)):

| Area | Implemented in Vertical Slice (`unified_graph.rs`, Schema 1) | Proposed Future Extensions (Out of Slice Scope) |
|---|---|---|
| **Type, Unit & Rate System** | All 8 `PortDomain`s, 8 `SignalUnit`s, 6 `ExecRate`s, full-pass structured `GraphDiagnostic`s, explicit `UnitConvert` & `RateConvert` nodes, hard budgets (`<= 256` nodes, `<= 1024` edges) | Compound units (`Semitones`, `BPM`, `AzimuthRad`), dimensional inference, dynamic user-registered descriptors |
| **Time & Scheduling** | Dual `TimeContext` (`u128` rational `960 PPQ`), canonical `(sample_offset, node_stable_id, seq)` sorting, dependency-layered `ExecutionStage`s, two-phase `CausalDelay` | Dynamic mid-graph tempo/meter ramp injection; opt-in `std::thread::scope` parallel stage worker pool with affinity telemetry; fused `AudioSample` subgraph compiler |
| **Real Adapters** | `ScoreSource` (`music::Score`), `MathKernel` (`KuramotoEnsemble`, `SabraCascade`, `Equation`), `DspVoice` (`dsp::Instrument`/`Voice` + `WaveBank`/`PianoBoard`, `< 0.45 * rate` Nyquist guard), `SpectralObserver` (`rustfft`), `CausalDelay`, `MemorySlot`, `UnitConvert`, `RateConvert`, `AgentIntent` | Adapters for `BandEcology` (`band.rs`), `ModalChamber` & `AutonomousDesk` (`desk.rs`), `EmberEcology` (`modular/ember/ecology.rs`), `ORACLE` inline critic (`oracle.rs`), `ComposerGenotype` (`composer_evo.rs`), and `export.rs` bundle sink |
| **Lifecycle & Tooling** | Versioned JSON (`#[serde(deny_unknown_fields)]`), bit-exact `GraphCheckpoint`/`restore`, atomic `hot_swap_node`, capability queries, causal path tracer, deterministic mutation, `run_vertical_slice_demo` | Disk-backed durable `UnifiedWorld` journal harness, structural crossover & MAP-Elites graph search, `bangerlab unified-graph` CLI entry points (Wave 2) |

## Verification and invariants

Independently verified on `main` (`ea5d15a`) via `RUSTFLAGS="-D warnings" cargo test --release --locked --offline --test unified_graph` (**5/5 passed, 0 warnings, 0 `unsafe`, 0 new Cargo dependencies**; part of the verified **162/162** workspace suite = 155 Rust release + 7 Python tests). Observed release test timing on `aarch64-linux-android` (8-core Qualcomm `Oryon`, `384.0–4473.6 MHz`, `rustc 1.100.1`, default 8 libtest threads, unpinned, 2 repeats): `0.10 s` (Run 1 inside full workspace suite) and `0.12 s` harness / `0.19 s` wall (Run 2 standalone):

| Test Suite (`tests/unified_graph.rs`) | Verified Invariants |
|---|---|
| `rejects_algebraic_feedback_loop_without_causal_delay_and_accepts_with_delay` | Closed-loop vertical slice with `CausalDelay` compiles into `>= 4` layered `ExecutionStage`s; stripping `CausalDelay` fails with `DiagnosticCode::InstantaneousCycle`, explicit `cycle_nodes` (`math_kernel`, `dsp_voice`, `spectral_observer`), and a `CausalDelay` repair suggestion. |
| `rejects_unit_domain_rate_and_required_input_errors_with_structured_diagnostics` | Direct `Hz -> Cents` wire rejected with `UnitMismatch` (passes with explicit `UnitConvert`); `Audio -> NoteEvent` rejected with `DomainMismatch`; implicit `ControlBlock(128) -> Beat` rejected with `InvalidRateConversion` (passes with explicit `RateConvert`); missing `dsp_voice.notes_in` rejected with `MissingRequiredInput`. |
| `vertical_slice_audio_open_loop_divergence_and_checkpoint_bit_exactness` | `run_vertical_slice_demo` (`seed = 42`, `48 kHz`, `2.0 s`) renders finite non-silent stereo audio with active notes, beats, spectral centroid (`> 20 Hz`), and `MemorySlot` updates; closed-loop (`delay_gain = 0.85`) diverges measurably from open-loop control (`delay_gain = 0.0`) across 400 blocks (`max_diff > 1e-3`, `l2_rms > 1e-4`, distinct Kuramoto state); pause at block 175 → JSON checkpoint → fresh compile → restore matches uninterrupted audio **bit-for-bit** (`to_bits()`) and rejects tampered `state_digest` with zero mutation. |
| `hot_swap_node_preserves_untouched_state_and_rolls_back_on_error` | At block 180, an incompatible swap (`math_kernel` → `AgentIntent`) fails with port diagnostics and leaves live graph digest, block count, and `MemorySlot` state untouched; swapping `math_kernel` from `Kuramoto` to `SabraCascade` preserves bit-exact state for all 5 untouched nodes (`score_source`, `dsp_voice`, `spectral_observer`, `causal_delay`, `memory_slot`) plus `TimeContext` and continues rendering cleanly. |
| `semantic_queries_causal_paths_deterministic_mutation_and_equation_backend` | JSON round-trip preserves structural digest; `query_nodes_by_capability` identifies `FeedbackBreaker`, `PersistentState`, and `AudioProducer`; `trace_causal_paths` recovers feedforward and 1-block feedback loop paths; `mutate_graph_deterministic` yields valid reproducible graphs; canonical `(sample_offset, node_stable_id, seq)` sorting verified; `Equation::difference_product` + `Kind::Bass` + `AgentIntent` graph renders and checkpoints bit-identically across block 35 split. |

## Replay commands & 48 kHz verification demo

CLI commands (landed on `main` commit `c171133`):

```sh
./target/release/bangerlab unified-graph demo --out runs/ug-closed --seed 1729 --rate 48000
./target/release/bangerlab unified-graph demo --out runs/ug-open --seed 1729 --rate 48000 --open-loop
./target/release/bangerlab unified-graph validate runs/ug-closed/graph.json
./target/release/bangerlab unified-graph inspect runs/ug-closed/graph.json --capability feedback_breaker --from score_source --to memory_slot
```

Library + CLI verification:

```sh
RUSTFLAGS="-D warnings" cargo test --release --locked --offline --test unified_graph --test cli_living_orchestra
```

- **48 kHz vertical-slice audition (`2026-12-29_living-orchestra`, `1 s` wall clock for closed + open pair)**:
  - Quantitative metrics (`750` blocks, `18` notes, `7` beats, finite): closed-loop (`delay_gain = 0.85`, `13a`) finished at `Kuramoto R = 0.995` and spectral centroid `419.5 Hz` vs. open-loop control (`delay_gain = 0.0`, `13b`) at `R = 0.836` and centroid `353.4 Hz`.
  - Multimodal listening observation (directly heard full 2.0 s 24-bit FLACs `13a` and `13b` via native FLAC audio input): clean, click-free warm organ/synth verification chord; `13a` closed-loop carries an audibly brighter, more energized upper-mid sheen than `13b` open-loop.

## Known limitations and architectural review notes

- **Non-blocking `arch-critic` review notes**:
  1. `RateConvertRuntime::execute` currently updates its latched `held` value on
     every block (whenever non-empty input arrives) rather than strictly
     latching only on `time.beat` or `time.bar` clock transitions when
     downsampling from `ControlBlock` to `ExecRate::Beat` or `ExecRate::Bar`.
  2. `crates/bangerlab/src/unified_graph.rs` (`5,413` lines) is cohesive for the
     vertical slice, but should be split into a `unified_graph/` submodule
     directory before adding further engine adapters (`BandEcology`, `Desk`,
     `EmberEcology`).
- **Execution model**: Dependency layers (`ExecutionStage`) are compiled and
  ordered for deterministic parallel execution, but currently execute
  sequentially inside `step_block`; adding a `std::thread::scope` stage worker
  pool requires controlled device-placement benchmarks on larger graphs.
- **Scope of audio demo**: `run_vertical_slice_demo` renders a 2-second
  progressive `Additive` + Kuramoto closed-loop verification signal to prove
  typing, feedback, and bit-exact checkpointing; it is an architectural test
  harness rather than a full mastered musical arrangement.
