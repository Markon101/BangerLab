# 0003 — Unified Musical Event and Signal Graph

Status: proposed (with working vertical slice in `crates/bangerlab/src/unified_graph.rs`, `UNIFIED_GRAPH_SCHEMA = 1`).

## Context

[ADR 0001](0001-genesis.md) intentionally kept BangerLab's symbolic score renderer (`music.rs` + `render.rs`) separate from its minimal mono signal patch (`graph.rs`) so specialized voice kernels could establish clean musical and performance baselines. [ADR 0002](0002-frontier.md) kept the Frontier equation register VM (`frontier/equation.rs`) opt-in and explicitly deferred a shared intermediate representation until patch-to-voice adapters and control-rate execution could be evaluated.

Since those two records, BangerLab has grown to **10 distinct musical, signal, ecological, acoustic, evaluation, and export representations**. Each solved a concrete research milestone cleanly, yet their cumulative seams now create recurring architectural friction:

1. **Flat `f32` wire coercion loses physical/musical units and structured semantics.** `modular/graph.rs` carries typed `Audio` / `Control` / `Trigger` buffers, but `PortRole` is advisory (checked only by `auto_wire`, not enforced by `compile`). Connecting `Hz` directly to `Cents` or `Normalized` compiles silently; structured payloads (`NoteEvent`, `BeatEvent`, `SpectralObs`, `MathState`, `MemorySlot`, `AgentIntent`) must be flattened into raw sample arrays or wired through bespoke imperative loops (`crosstalk.rs`, `afterglow.rs`, `modular/ember/ecology.rs`).
2. **Fragmented clocks and implicit rate boundaries.** Symbolic ticks (`960 PPQ`), bar-aligned tempo maps (`TimingChange`), beat-clocked ecologies (`BandEcology`), 128-frame modular blocks (`MODULAR_BLOCK`), 1-sample register VMs (`Equation`), 2048/4096-sample STFT/FFT windows (`desk.rs`), and composition-boundary plasticity updates (`EmberEcology`) operate on disconnected clocks.
3. **All-or-nothing graph snapshots block incremental live mutation.** `modular/graph.rs` enforces exact `graph_digest` equality on `restore_state`, preventing incremental `hot_swap_node` edits that preserve untouched nodes' runtime state (e.g., swapping a math kernel without wiping active voices or persistent memory).
4. **Sequential graph scheduling vs. parallel track rendering.** `render.rs` executes tracks in parallel and reduces stems in canonical order, whereas `modular/graph.rs` compiles into a single flat topological sequence without dependency-layered parallel stages.
5. **String errors instead of structured diagnostics.** Validation failures return opaque `String` errors rather than machine-readable diagnostic records that autonomous composition/search agents can repair programmatically.

## Side-by-Side Matrix of BangerLab's 10 Existing Representations

| # | Representation & Source | Core Semantics & Schema | Value Domains & Physical/Musical Units | Timing & Clock Model | State Ownership & Memory Lifetimes | Execution Rates & Scheduling | Feedback, Determinism & Replay | Primary Seam / Limitation |
|---|---|---|---|---|---|---|---|---|
| 1 | **Symbolic Score** (`music.rs`, `render.rs`) | Versioned multi-track composition (`Score`, Schema 1 & 2): `Track`, `Note`, `ControlPoint`, `Section`, `Phrase`, `Harmony`, `Room`, embedded `dsp::Instrument` | Pitch `{midi: u8, cents: i16}`, velocity `1..=127`, glides (`cents`, `ms`), unit `[0..1]` mix/FX scalars, `hpf_hz` (`20..2000 Hz`), room (`decay_s`, `damping_hz`, `pre_delay_ms`) | Integer ticks (`960 PPQ`), bar-aligned `TimingChange { bar, tempo_us, meter }`; single-origin `u128` rational `Score::frame(tick, rate)` | Immutable `Score` + shared immutable `WaveBank`; worker-local `TrackState` & `dsp::Voice` pools; track-local `PianoBoard` / FX; render-scoped `BusReverb` | Offline slab renderer (`SLAB = 8192` frames); parallel track worker threads; canonical score-order stem summation + fixed 6 s release tail | Purely feedforward (no audio-to-score feedback); deterministic across thread counts & slab sizes via named `rng::derive` streams | Cannot express live audio-to-composition feedback loops without bespoke runners (`crosstalk.rs`, `afterglow.rs`) |
| 2 | **Minimal Signal Patch** (`graph.rs`) | Validated mono signal DAG (`Patch`, Schema 1, `<= 256` nodes, 9 fixed `Op`s: `Sine`, `Noise`, `Lfo`, `Hold`, `Gain`, `Multiply`, `Sum`, `SoftClip`, `Delay`) | `Domain::{Audio, Control}` (`f32`); Hz / normalized / sample counts validated per op; explicit `Hold` required for `Control -> Audio` | Pure sample frame clock (`rate` Hz); effective quantum = `min(128, min_active_delay_samples)`; LFO anchored at frame 0 | Runner-local `Instruction` state (phase, SplitMix64 RNG, ring buffer, held scalar), <= 16 MiB total active delay | Single-threaded sequential topological `order` over `[f32; 128]` lanes; two-phase delay read then write commit | Explicit `Op::Delay` (`>= 1` sample) breaks feedback cycles; deterministic node-ID-keyed RNG; no checkpoint/restore format | Mono only; fixed op enum; no stereo, no musical time, no structured events, no hot-swap or persistent state |
| 3 | **Modular Patch Bay & World Harness** (`modular/{contract,graph,harness}.rs`) | Extensible JSON graph (`ModularGraph`, `SCHEMA = 1`, `RUNTIME_VERSION = 2`) over 71 self-describing `Module`s (`voice.*`, `frontier.*`, `fx.*`, `ember.*`) + `PersistentWorld` | `SignalDomain::{Audio, Control, Trigger}` carried on `f32` lanes; advisory `PortRole` (`PitchHz`, `Gate`, `Velocity`, `Normalized`, `Energy`, `AudioLeft/Right`) + string `ParamSpec::unit` | Absolute sample `frame: u64` (`MODULAR_BLOCK = 128`); scheduled `ControlEvent { seq, frame, node, param, value }` split at exact sample boundaries; `UpdateClock` enum (Phase 2 metadata hook) | Module-local state inside `Box<dyn Module>`; shared immutable `SharedResources` (`Arc<WaveBank>`); durable on-disk `world.json`, `checkpoint.json`, `events.jsonl` | Flat Kahn topological `order` (`BTreeSet` by `node_id`); sequential block execution + Phase 2 `commit_delay`; poisoned-on-error safety latch | `is_causal_delay` breaks cycles; bit-exact `GraphStateSnapshot` + `WorldCheckpoint` verified by FNV-1a `graph_digest` and `state_digest`; idempotent replay | All wire payloads are flattened `f32` arrays; `PortRole`/units not enforced by `compile`; no multirate edge checking, no layered parallel stages, no `hot_swap_node` |
| 4 | **Frontier Equation VM & Lab Math** (`frontier/equation.rs`, `frontier/lab_math.rs`) | Bounded register VM (`Equation`, Schema 1, `<= 96` ops, `<= 192` weighted ops/frame) + standalone `f64` kernels (`KuramotoEnsemble`, `SabraCascade`, `sethares_dissonance`, `wasserstein_morph_1d`) | Strict static physical units in VM: `Unit::{Ratio, Hertz, Turns, Audio}` (`f64` internal, `f32` out); `lab_math` uses `f64` Hz, radians, seconds, normalized amplitudes, `Complex64` shells | VM: 1-sample `frame: u64`, `Hold { frames }`; `lab_math`: caller-supplied continuous `dt` seconds via adaptive RK4 / Strang splitting | `Program` owns register `values`/`state` (`pub(crate)` bit-exact JSON snapshots); `lab_math` structs own pure value state (`phase`/`omega`/`shells`) | VM: sample-by-sample sequential register loop (`Program::process`); `lab_math`: library-callable synchronous kernels with no graph scheduler | Backward-only ordinary edges + explicit 1-sample `Lag { audio }` committed after frame; deterministic MAP-Elites search (`EquationArchive`) | Fixed single root pitch in VM; no native multirate graph wiring, polyphony, or score/observer ports |
| 5 | **Competing Band Ecology** (`band.rs`, `crosstalk.rs`) | Beat-level 5-musician + `Ghost` non-template emergent form engine (`BandEcology`, 14 typed `BandTrack`s, 6 `GrooveRegime`s, motif theft, off-grid harmony) | `BeatObservation` (band RMS, spectral flux, `space_openness`, `musician_rms[5]`, `chamber_peak_hz/midi/cents/prominence_db`) -> `BeatPlan` (`BeatNoteEvent`, `BeatAutoEvent`, `ChordSpec`, `MotifTheft`, `GhostTrigger`) | Dual beat + tick (`960 PPQ`) clock driven beat-by-beat by `crosstalk.rs` against live `LiveTrackEngine` sample frames | Imperative `BandEcology` struct holding performance-scoped fast+meso state (`tension`, `fatigue`, `novelty_debt`, `hunger`, `stamina`, motif memory rings) | Strictly beat-rate sequential state machine coupled to per-beat audio rendering, `ModalChamber`, `BeatListener`, and `Ghost` sampler | Strictly causal 1-beat feedback (`BeatListener` ring precedes next beat); deterministic `--listen-coupling 0` prior isolation; JSON `crosstalk-trace.json` | Hard-wired Rust orchestration loop in `crosstalk.rs`; cannot swap musicians, math kernels, or observers declaratively |
| 6 | **Persistent Ember Ecology** (`modular/ember/ecology.rs`) | Cross-composition persistent musical organism (`EmberEcology`, `ECOLOGY_SCHEMA_VERSION = 1`) with 3 strictly separated memory timescales & rollback guard | Normalized `f64` reservoir/partial energies, Laplacian edge weights (`WeightedEdge`), `f32` JEPA latent observations & bounded discrete actions, perceptual reward metrics | Multi-timescale: sample/block physics (`EmberEngine`), 100 Hz energy trace sampling, and discrete composition/performance boundaries (`virtual_gap_seconds`) | Explicitly tiered ownership: (1) fast physical state (`CarryPolicy`), (2) slow relational `PlasticityState` (founder L2 ball), (3) long-term `LearnerState` (frozen normalizer + founder/active JEPA + replay) | Imperative composition-boundary runner wrapping `EmberEngine` block rendering; atomic `ecology.json` + append-only `history.jsonl` | Bit-exact IEEE-754 snapshot serialization, founder-anchored plasticity bounds, automatic NMSE rollback guard, idempotent performance IDs | Runs outside `ModularGraph` / `Score` compilation; boundary plasticity and thermal carryover are not first-class graph rates or `MemorySlot` ports |
| 7 | **3D Acoustic World & Spectral Mixing Desk** (`desk.rs`) | 24-mode `f64` sympathetic `ModalChamber` + 4-line FDN, rolling 4096-pt FFT `BeatListener`, 8192-pt `TailObservation`, and 2048-pt STFT (512-hop) autonomous mixing desk | Stereo `f32` stems (`DeskTrackInput`), `f64` modal states, Parseval-calibrated band RMS, dB unmasking carve (`side_carve = 0`), azimuth radians/deg, distance meters, binaural ITD/ILD | Sample-rate (`ModalChamber`), rolling 4096-frame causal ring (`BeatListener`), 512-frame STFT hop (`Desk`), or full-bundle offline pass (`manifest.json`) | Self-contained `ModalChamber` / `BeatListener` / `SpatialTrackState` buffers; no cross-session checkpoint format | Sample loop for `ModalChamber`; hop-rate overlap-add STFT for `Desk`; offline stem pass or bespoke `crosstalk`/`afterglow` integration | Strictly causal `BeatListener` and `ModalChamber`; deterministic `rng::derive` modal spread; emits `DeskReport` telemetry | Audio-to-spectral-feature and spectral-mixing pipelines are hard-coded rather than typed `Audio -> SpectralObs -> Control` graph nodes |
| 8 | **ORACLE Evaluation & Preference Ledger** (`oracle.rs`) | Automated acoustic (`AudioEvaluation`), symbolic (`ScoreEvaluation`), 2x-oversampled equation (`EquationAudit`), conditioning (`ConditioningSurvival`), and active curation (`PreferenceLedger`, Bayesian Ridge) | Technical bool checks, 10D numeric audio features (`ln(centroid_hz)`, `dBFS`, band shares, flux, flatness, crest dB), entropy bits, categorical `FeedbackLabel`, pairwise preferences | Purely offline post-hoc evaluation over finalized WAV files, `Score` structs, or `Equation` programs (2048/4096/8192 FFT frames) | Stateless pure evaluators plus durable atomic JSON `PreferenceLedger` (`ratings`, `comparisons`) on disk | Offline CLI / library batch calls (`oracle eval-wav`, `audit-equation`, `curate`); zero real-time or in-graph execution | Deterministic metrics & Bayesian Ridge active selection; strict separation of measurements vs. human listening ratings | Cannot run inline as causal observer/critic nodes inside a closed-loop musical graph without file roundtrips |
| 9 | **Evolutionary Composer Genotype** (`composer_evo.rs`) | Hierarchical typed composition genome (`ComposerGenotype`, `GENOTYPE_SCHEMA = 1`): `GroundingProfile`, `TemporalProgram`, `HarmonicProgram`, `RoleNode`s (`PatternOp` + `Instrument` + `TrackMix`), `ProductionPolicy` | Grounding weights `[0..1]`, BPM bounds, meter `[u8; 2]`, transpose semitones, microtonal cents (`i16`), `PatternOp` discrete params, multi-objective fitness vectors | Generation-time compiler (`Genotype -> Score`); operates strictly at evolutionary generation timescale before audio exists | Value-type JSON genome + persistent multi-objective `EvolutionReport` / `ArchiveEntry` ancestry ledgers | Evolutionary loop: deterministic structural mutation/crossover -> compile to `Score` -> render -> ORACLE/ATLAS evaluation | Seeded `rng::derive` mutations & crossover; full parent lineage tracking; deterministic replay of any archive individual | Compiles one-way into static `Score`; cannot evolve live feedback topologies, math kernels, or signal-to-event couplings directly |
| 10 | **Aligned Export Bundle** (`export.rs`) | Terminal artifact container: 32-bit float stereo WAV (`raw.wav`, `master.wav`, `stems/*.wav`), SMF Type 1 MIDI (`score.mid`), `score.json`, `manifest.json` (`SCHEMA = 1`) | Stereo float32 linear PCM, MIDI 7-bit pitch/velocity (cents rounded & same-pitch overlaps trimmed with `MidiReport`), JSON `render::Report` provenance | File-level frame stream starting at frame 0 (+ 6 s tail) and delta-tick MIDI (`960 PPQ`) | Immutable on-disk artifacts created exclusively with `create_new(true)` (never overwrites existing paths) | Streaming `render::Sink` finalized once at end of render; independently verified by `scripts/verify-bundle.py` | Manifest written last as completion marker; captures `seed`, `engine` version, peaks, and stem ordering for exact `raw.wav` sum check | One-way terminal sink; carries no graph topology, multirate contract, or resumable runtime checkpoint |

## Architectural Decision

We propose a **Strongly Typed Multirate Unified Musical Event and Signal Graph** (`UNIFIED_GRAPH_SCHEMA = 1`) implemented as an additive, opt-in layer (`crates/bangerlab/src/unified_graph.rs`) that **wraps** BangerLab's existing authoritative engines via compatibility adapters rather than rewriting them.

```mermaid
flowchart LR
  SS["ScoreSource (music::Score)"] -->|"NoteEvent / AudioBlock(128)"| DV["DspVoice (dsp::Voice)"]
  SS -->|"BeatEvent / Beat"| MK["MathKernel (Kuramoto / Sabra / Equation)"]
  MK -->|"Control [Normalized] / ControlBlock(128)"| DV
  MK -->|"Control [Cents] / ControlBlock(128)"| DV
  DV -->|"Audio [Linear] / AudioBlock(128)"| SO["SpectralObserver (Causal FFT)"]
  SO -->|"Control [Normalized] / ControlBlock(128)"| CD["CausalDelay (1+ block ring)"]
  CD -.->|"Delayed Causal Feedback"| MK
  CD -->|"Control [Normalized]"| MS["MemorySlot (CrossBoundaryMemory)"]
  SO -->|"SpectralObs"| MS
  MK -->|"MathState"| MS
```

### 1. Strongly Typed Value Domains & Explicit Physical/Musical Units

Every port declares a mandatory `(PortDomain, SignalUnit, ExecRate)` triple:

- **`PortDomain` (8 domains):** `Audio`, `Control`, `NoteEvent`, `BeatEvent`, `SpectralObs`, `MathState`, `MemorySlot`, `AgentIntent`.
- **`SignalUnit` (8 explicit units):** `Linear`, `Hz`, `Cents`, `Seconds`, `Db`, `Normalized`, `Radians`, `Dimensionless`.

**Compile-time edge invariant:** An edge `(u.p_out -> v.p_in)` is valid **if and only if**:
`u.domain == v.domain && u.unit == v.unit && u.rate == v.rate`.

Implicit unit coercions (such as wiring `Hz` directly into `Cents`, or `Linear` directly into `Db`) are strictly rejected with structured `GraphDiagnostic { code: DiagnosticCode::UnitMismatch, ... }` suggesting an explicit **`UnitConvert`** node (`Hz <-> Cents`, `Linear <-> Db`, `Hz <-> Normalized`, `Radians <-> Normalized`, `Seconds <-> Normalized`, etc.). Validation runs a full pass and collects all diagnostics (`DomainMismatch`, `UnitMismatch`, `InvalidRateConversion`, `MissingRequiredInput`, `InstantaneousCycle`, `BudgetExceeded`, etc.) into a machine-readable `GraphCompileError` so automated agents can diagnose and patch graphs deterministically.

### 2. Sample-Accurate + Musical Time Duality & Canonical Event Ordering

Every execution step receives an explicit **`TimeContext`**:
`{ sample_frame, sample_rate, tick, beat, bar, bpm, meter }`.

Musical time `(tick, beat, bar)` advances in exact lockstep with `sample_frame` using `u128` rational arithmetic (`960 PPQ`, matching [Numerical Policy](../NUMERICAL_POLICY.md)), eliminating accumulated floating-point drift across long renders.

Structured event payloads (`TimedNoteEvent`, `TimedBeatEvent`) carry sample-accurate intra-block `sample_offset` plus canonical tie-breaking keys `(sample_offset, node_stable_id, seq)`. Every fan-in merge sorts events by this key, guaranteeing identical note and beat ordering regardless of edge insertion order or parallel producer completion order.

### 3. Multirate Execution & Causal Feedback via Explicit Delay Edges

Ports and nodes operate across six explicit execution rates (`ExecRate`):
`AudioSample`, `AudioBlock(u32)`, `ControlBlock(u32)`, `Beat`, `Bar`, and `PerformanceBoundary`.

- Implicit cross-rate edges (e.g., `ControlBlock(128) -> Beat` or `AudioBlock(256) -> AudioBlock(128)`) are rejected with `DiagnosticCode::InvalidRateConversion`.
- Cross-rate bridges must be explicit: either an explicit `RateConvert` node (which rejects lossy illegal coercions such as raw `Audio -> Bar`) or a multirate adapter node whose descriptor explicitly declares per-port rates (e.g., `ScoreSource` emitting `AudioBlock(N)` notes and `Beat`/`Bar` pulses; `DspVoice` consuming `AudioBlock(N)` notes and `ControlBlock(N)` modulation; `SpectralObserver` consuming `AudioBlock(N)` audio and emitting `ControlBlock(N)` spectral observations).
- **Feedback safety:** Compilation builds the instantaneous dependency graph by excluding edges entering nodes with `is_causal_delay == true` (`CausalDelay`, requiring `delay_blocks >= 1`). Any remaining directed cycle is an **instantaneous algebraic loop**, rejected at compile time with `DiagnosticCode::InstantaneousCycle` and the exact deterministic `cycle_nodes` path.
- **Two-phase causal step:** Phase 1 reads `CausalDelay` outputs (oldest ring entries, scaled by `gain`) at Stage 0 and evaluates all DAG stages in topological layer order; Phase 2 commits new delay inputs in canonical `node_id` order after all stages complete. Setting `CausalDelay.gain = 0.0` provides an exact, zero-code-change **open-loop counterfactual control** matching BangerLab's experimental discipline (`--listen-coupling 0`).

### 4. Explicit State Ownership & Memory Lifetimes

Every `NodeDescriptor` declares its `StateOwnership`:

- `Stateless`: pure transforms (`UnitConvert`).
- `NodeLocalFast`: per-node block/voice/kernel state (`ScoreSource`, `MathKernel`, `DspVoice`, `SpectralObserver`, `RateConvert`, `AgentIntent`).
- `NodeLocalDelayed`: causal feedback history rings (`CausalDelay`).
- `CrossBoundaryMemory`: persistent bounded musical state surviving checkpoints, render boundaries, and hot-swaps (`MemorySlot`, generalizing `EmberEcology`'s slow/long-term tiers).
- `SharedImmutable`: read-only cached assets (`Arc<WaveBank>`, `PolygonTable`).

Active-node reachability roots include `audio_output` **plus** all `CrossBoundaryMemory` and `SpectralObserver` nodes so persistent memory and causal observers are first-class citizens rather than pruned as dead code.

### 5. Deterministic Parallel Stage Execution & Canonical Reduction

During compilation, Kahn's algorithm computes compact **dependency layers** (`stages: Vec<ExecutionStage>`), sorting each layer's `node_ids` lexicographically:

- All nodes in `Stage L` depend exclusively on outputs from `Stages < L` (or pre-block delay history) and write to disjoint output slots.
- Fan-in edges on every input port are pre-sorted canonically by `(from_node, from_port, edge_index)`.
- Audio and control sums reduce in this fixed canonical wire order; event fan-ins reduce via `(sample_offset, node_stable_id, seq)` sorting.
- Because within-stage nodes share no mutable state and reductions are canonical, a future worker-pool stage executor (`std::thread::scope`) is guaranteed bit-identical to sequential stage execution.

### 6. Incremental Hot-Swap, Provenance, Checkpointing & Agent Introspection

- **Stable IDs & Digest:** `UnifiedGraphSpec` serializes with `#[serde(deny_unknown_fields)]` and produces a deterministic FNV-1a structural `digest()`.
- **Bit-Exact Checkpoint/Restore (`GraphCheckpoint`):** Captures `schema`, `graph_digest`, `sample_rate`, `seed`, `TimeContext`, `blocks_executed`, `state_digest`, and IEEE-754 bit-encoded per-node state (using exact `VoiceReplayRecipe` slice replay for opaque `dsp::Voice` kernels so mid-note checkpoints remain bit-identical). Restore builds a fresh graph atomically before swapping, rejecting any tampered digest without mutating live state.
- **Atomic Incremental Hot-Swap (`hot_swap_node`):** Replaces a single node by ID, validates & compiles the updated graph first (atomically rolling back with `GraphCompileError` on any type/unit/rate/cycle incompatibility), transfers bit-exact runtime state for every untouched node whose `kind_tag` matches, preserves `TimeContext` and `blocks_executed`, and returns a structured `HotSwapReport`.
- **Agent-Friendly Queries & Deterministic Mutation:**
  - `query_nodes_by_capability(spec, cap)` locates nodes by semantic capability (`FeedbackBreaker`, `PersistentState`, `AudioProducer`, `MathKernel`, etc.).
  - `trace_causal_paths(spec, from, to)` enumerates simple directed causal paths and feedback loops, reporting exact per-hop domains/units/rates and cumulative `total_delay_blocks`.
  - `mutate_graph_deterministic(spec, seed, step)` applies seeded, validity-checked parameter/topology mutations returning before/after digests and a human-readable mutation summary.

### 7. Why Compatibility Adapters Beat a Big-Bang Rewrite

Rewriting BangerLab's 10 existing subsystems onto a new graph IR in one sweep would be high-risk and counterproductive:

1. **Preserves verified baselines and listening references.** All 33 `dsp::Voice` kernels, `render.rs`, `modular/`'s 71 modules + Ember studies, `band.rs` / `crosstalk.rs`, `desk.rs`, and `frontier/equation.rs` already pass strict numerical, determinism, and perceptual tests. Wrapping them via adapters keeps zero behavioral drift and zero performance regression in existing hot paths.
2. **Respects domain-specialized inner loops.** `dsp::Voice` sample loops, `ModalChamber`'s 24-mode `f64` coupled-form resonators, `frontier/equation.rs`'s 1-sample register VM, and `KuramotoEnsemble` / `SabraCascade`'s adaptive RK4 integrators are far faster and clearer as cohesive kernels than exploded into per-sample graph nodes. The unified graph coordinates *between* kernels at clean multirate boundaries.
3. **Honors ADR 0002's opt-in research discipline.** Experimental graph topologies can be benchmarked and A/B tested directly against existing renderers and matched open-loop controls without destabilizing production CLI entry points.
4. **Incremental migration path.** Subsystems can adopt adapters one at a time (`ScoreSource`, `MathKernel`, `DspVoice`, `SpectralObserver`, `CausalDelay`, `MemorySlot` today; `BandEcology`, `ModalChamber`, `AutonomousDesk`, `OracleEvaluator`, `EmberEcology` next) while existing formats remain 100% backward-compatible.

### 8. Explicit Non-Goals & Complexity Guardrails

- **Non-goals:**
  - No removal or big-bang rewrite of `graph.rs`, `modular/`, `render.rs`, `band.rs`, `desk.rs`, or `frontier/equation.rs`.
  - No JIT/LLVM codegen, dynamic plugin ABI, GUI node editor, DAW host, or external crate dependencies.
  - No implicit unit conversions (`Hz` <-> `Cents`), no implicit rate coercions, and no zero-delay algebraic feedback solvers.
  - No `unsafe` code and no lock-based shared mutable state across graph nodes.
- **Complexity guardrails:**
  - Explicit compile-time budgets (`MAX_GRAPH_NODES = 256`, `MAX_GRAPH_EDGES = 1024`, `MAX_DELAY_BLOCKS = 1024`, `block_frames` in `1..=4096`).
  - Strict `#[serde(deny_unknown_fields)]` and versioned `UNIFIED_GRAPH_SCHEMA = 1`.
  - Mandatory finite-value checks on every output port and Nyquist guard (`< 0.45 * sample_rate`) on pitched voices.
  - Keep `unified_graph.rs` compact and dependency-free (`std`, `serde`, `serde_json`, `rustfft`, existing crate modules only).

## Vertical Slice vs. Proposed Future Extensions

| Capability Area | Implemented in Vertical Slice (`unified_graph.rs`, Schema 1) | Proposed Future Extensions (Out of Slice Scope) |
|---|---|---|
| **Type & Unit System** | All 8 `PortDomain`s, all 8 `SignalUnit`s, all 6 `ExecRate`s, strict compile-time edge checks, `UnitConvert` & `RateConvert` nodes, full structured `GraphDiagnostic` list | Richer compound units (e.g., `Semitones`, `BPM`, `AzimuthRad`), dimensional-analysis inference for composite expressions, custom user-registered `NodeDescriptor` registry |
| **Time & Event Ordering** | Dual `TimeContext` (`sample_frame`, `sample_rate`, `tick`, `beat`, `bar`, `bpm`, `meter`), `u128` rational sync, canonical `(sample_offset, node_stable_id, seq)` sorting on fan-in | Dynamic mid-graph tempo/meter ramp injection from `AgentIntent` / `BandEcology` nodes back into transport clock |
| **Feedback & Scheduling** | Instantaneous cycle rejection with exact `cycle_nodes`, generic typed N-block `CausalDelay`, dependency-layered `ExecutionStage`s, canonical wire & commit reduction | Opt-in multi-threaded `std::thread::scope` stage executor for large graphs (`> 16` active nodes/stage) with measured affinity telemetry; fused `AudioSample` subgraph compiler for 1-sample feedback loops |
| **Compatibility Adapters** | `ScoreSource` (`music::Score`), `MathKernel` (`KuramotoEnsemble`, `SabraCascade`, `Equation`), `DspVoice` (`dsp::Instrument`/`Voice` + `PianoBoard`/`WaveBank`), `SpectralObserver` (causal FFT), `CausalDelay`, `MemorySlot`, `UnitConvert`, `RateConvert`, `AgentIntent` | Adapters for `BandEcology` (`band.rs`), `ModalChamber` & `AutonomousDesk` (`desk.rs`), `EmberEcology` boundary plasticity (`modular/ember/ecology.rs`), `ORACLE` inline critic (`oracle.rs`), `ComposerGenotype` emitter (`composer_evo.rs`), and `export.rs` bundle sink |
| **Lifecycle, Replay & Evolution** | Versioned JSON + FNV-1a digest, bit-exact `GraphCheckpoint`/`restore`, atomic `hot_swap_node` with untouched-state transfer, `query_nodes_by_capability`, `trace_causal_paths`, `mutate_graph_deterministic`, `run_vertical_slice_demo` | Disk-backed durable `UnifiedWorld` journal harness (unifying `modular/harness.rs` + `ember/ecology.rs`), structural edge/node crossover & MAP-Elites graph search, CLI `bangerlab unified` entry points |

## Consequences

- BangerLab gains a single, mathematically explicit, agent-introspectable graph architecture that resolves the unit, rate, feedback, state-lifetime, and hot-swap gaps documented across its 10 existing representations.
- Existing tests, benchmarks, listening baselines, and CLI workflows remain completely untouched.
- Future Frontier research (e.g., closed-loop `BandEcology` + `SabraCascade` + `ModalChamber` + `EmberEcology` hybrids) can compose existing engines declaratively with guaranteed causal controls, bit-exact checkpoints, and atomic live mutations.
