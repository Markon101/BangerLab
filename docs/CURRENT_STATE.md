# Current state

[Second Wind II](experiments/second-wind-02.md) adds an optional Afterglow
coda answer, a repeated four-note refrain shared across three players and
adaptive spectral reply gain. Six arrangements are available in
`/sdcard/Download/BangerLab/2026-12-31_second-wind-02/Listening/`.
The source of the Iron Choir quote was misidentified in a listening trial.
One machine listener preferred gentler replies in the fixed-score and
combined Glass excerpts and the original mix in the FB-01 feedback test. All preset defaults are unchanged.
Human listening remains open.

[Second Wind, part one](experiments/second-wind-01.md) presents five
arrangements of 48–64 bars. `scatter --whole-song` includes the release
tail. Crosstalk and civilization performances can quote four-note phrases
with `--signature-return` and adjust the spectral voice with `--reply-gain`.
Existing presets retain their defaults. All five songs and four controls
passed bundle and listening-file checks. One machine listener heard the
boost clearly and preferred unity in the reply comparison. Identifying
the recalled phrases remains harder. The [part two plan](experiments/second-wind-01.md#part-two-plan)
covers arrangement edits, phrase selection and selective reply emphasis.
Human feedback is open. Listen in
`/sdcard/Download/BangerLab/2026-12-31_second-wind/Listening/`.

[Full-Band Controls, Casting & Recall (FB-01)](experiments/full-band-01.md) wires
opt-in seeded voice casting (`--ensemble random`, `--random-voices`,
`--voice-seed`, `synth --instrument random`), generalized contour preservation
(`--preserve-contour` across `ChamberBend`, `OctaveLift`, and `Invert`), all
four [LM-01](experiments/living-math-01.md) living-math engines + `--partial-motion`
(`--living-math`, `--partial-motion`, with `ControlTarget::Gain` / `Vacuum`
silencing on replies), a multi-timescale causal controller (`--conductor`, plus
matched preference ledger `scripts/conductor_preferences.py`), and read-only
pre-performance civilization motif recall (`--recall-from`,
`civilization perform --recall`) into [Crosstalk](experiments/crosstalk-01.md) while
keeping established paths bit-for-bit replayable (`176/176` Rust release tests,
`13/13` Python tests, `0` warnings, `0` `unsafe`, `0` new deps on `aarch64`
Android, `rustc 1.100.1`). A fresh 15-arm 48 kHz controlled study
(`/sdcard/Download/BangerLab/2026-12-30_full-band-study/`, `15/15` ORACLE +
`verify-bundle.py` pass, `A5_replay` byte-exact, `A6_open_loop` feedback-off
and `A4_fixed` controller-off controls, `B4` 4-file SHA-256 read-only
immutability, `91/91` archive checksums) paired with strictly blinded multimodal
listening (`Blind/01..05`) and full-master review confirmed clear wins for
contour restoration (eliminating repeated-pitch collapses on both `glass-quartet`
and `iron-choir`), controller mix breathing (exact blind hit on identity-control
`Blind/01`), and seeded voice recasting (`A7`), while honestly establishing two
open perceptual gaps: the extra Wasserstein reply line and `--partial-motion`
swirl are unmistakable on isolated stems (`Q1b`) but masked in the full mix
(`Blind/03`, `Q1a`), and long-term recalls transfer exact score contours yet do
not yet stand out recognizably over cavernous `iron-choir` cathedral pads
(`Blind/04`, `Blind/05`). Independent human listening preference remains open.

**[Listening Catalogs](listening/README.md) · [Wild Musical Combos (2026-12-30)](listening/2026-12-30-wild-combos.md)** adds a dedicated `docs/listening/` catalog track starting with a 12-track cross-engine showcase at `HEAD 83f205a` (`/sdcard/Download/BangerLab/2026-12-30_wild-combos/`, `12/12` `oracle` PASS, `0` clips, `12/12` linear `-18.0 LUFS` FLAC + MP3, `31/31` verified SHA-256 checksums) spanning full-band `Crosstalk`, `Civilization` branching + recall, `Afterglow` → `scatter`/`desk`, multi-stage symbolic chains (`nca`, `undertow`, `kinetic`, `colossus` + wildcard `--voice-seed`), frontier genotype evolution, and extreme cross-coupled `orchestra`. Two independent ear-first multimodal critics in counterbalanced order (`r = 0.7328`, `rho = 0.5245`, `MAD = 0.66`, kept strictly separate from signal telemetry) ranked `02_velvet-subzero-nocturne` (`8.85 A+`), `05_afterglow-prism-scatter` (`8.73 A+`), and `09_kinetic-glides-scatter-voltage` (`8.69 A+`) at the top and standalone `12_living-math-orchestra-wild` (`5.83 C`) last; human listening preference remains open.

[Star Crossing (LM-02)](experiments/star-crossing-01.md) compares the
desktop update at `3a99e70` with `5507477` on Termux. Dusk and Polyrhythm
Surge replayed exactly within each build. A forced control refresh at
startup changed both waveforms from frame zero. The reviewer could not
reliably hear a difference in the masked returns. A separate Glass Quartet
experiment restored movement to a six-note piano reply while preserving
all onset and duration pairs. The experiment is confined to a replay
patch. Human listening and a second band seed remain open.

**The Living Mathematical Orchestra (Waves 1 & 2 Landed, `main` commits `f3ce080`..`c171133`)** delivers three integrated architectural frontiers, dedicated CLI subcommands (`bangerlab civilization`, `bangerlab orchestra`, `bangerlab unified-graph`), four Wave-2 extended mathematical kernels (`#![forbid(unsafe_code)]`, zero new Cargo dependencies, all 10 new `.rs` files `rustfmt --check` clean), and a loudness-matched 48 kHz FLAC-only controlled listening study (`/sdcard/Download/BangerLab/2026-12-29_living-orchestra/`, 14 verified 24-bit FLACs reviewed directly via multimodal FLAC audio input):

- **[CIV-01 · Persistent Musical Civilizations](experiments/civilization-01.md)** (`crates/bangerlab/src/civilization.rs`, `bangerlab civilization {create, perform, branch, transmit, compare, status, study}`, `CIVILIZATION_SCHEMA_VERSION = 1`): couples [Crosstalk](experiments/crosstalk-01.md)'s competing five-musician band (`band.rs`, `crosstalk.rs`) with persistent `EmberEcology` (`modular/ember/ecology.rs`) across three explicitly separated timescales—fast `CarryPolicy` state, meso `MusicianIdentity` records with bounded personal `MotifLexicon`s (`<= 16` entries) + learned 5×5×3 signed `AffinityMatrix` projected strictly within `<= 0.25` founder L2 radius + `TraditionFingerprint`, and long-term `LineageIdentity` + 4 `EnvironmentProfile`s (`Cathedral`, `NeonClub`, `GlassChamber`, `Wilderness`) + linked `EmberEcology` driven by a deterministic 3.5 s active stereo window from `master.wav`. Verified at 48 kHz (`118 s` Oryon wall clock) with crash-safe atomic IEEE-754 + RFC 6234 SHA-256 checkpoints, idempotent hash-chained `chronicle.jsonl`, matched `ZeroMemoryControl` divergence (`master_rms_diff = 0.130`), immediately audible `Cathedral` vs. `NeonClub` environmental branching (`motif_jaccard = 0.717`, `relational_frobenius = 0.394`, `centroid_diff = 69.9 Hz`), and provenance-tagged `transmit_culture` (`30` motifs transferred; `5/5` tests in `tests/civilization.rs`).
- **[LM-01 · Living Mathematics Integration & Cross-Coupling](experiments/living-math-01.md)** (`crates/bangerlab/src/living_math.rs`, `bangerlab orchestra {render, ablation}`): integrates all four `frontier/lab_math.rs` kernels into playable `f64`-precision 48 kHz stereo musical engines—`AdaptiveTuningEngine` (Sethares/Plomp–Levelt + `ModalChamber` resonances with `anchor_strength` and monotonic `target_roughness`), `WassersteinMorphVoice` (1D optimal-transport spectral portamento with continuous phase accumulators, exact L2 balance, and `LinearCrossfadeControl`), reduced-order 16-shell `SabraTurbulenceEngine` (with explicit non-Navier–Stokes disclaimer `SABRA_REDUCED_ORDER_CAVEAT`), and `KuramotoGrooveEngine` (5-musician polymetric entrainment and fragmentation → drop reunification)—united inside `CrossCoupledOrchestra` with four bounded, individually verified cross-coupling pathways and a 6-condition matched-seed ablation suite (`9 s` for all 6 arms at 48 kHz; `7/7` tests in `tests/living_math.rs`). Direct multimodal FLAC listening confirmed clear audible mechanism separation across all four engines while honestly flagging that the standalone demo synth remains reedy/dense compared to `Crosstalk` (next target: route these engines into `Crosstalk`). Paired with [Living Mathematics Extended](research/LIVING_MATHEMATICS_EXTENDED.md) (30 newly verified primary citations) and four **library-only** Wave-2 `f64` kernels in `crates/bangerlab/src/frontier/extended_math.rs` (Poincaré disk geodesics, Fisher–Rao simplex geodesics, discrete-gradient `PortHamiltonianResonator` with `< 1e-11` energy balance, Kruskal 0D persistent homology, and CFL-validated 1D `GrayScottRing1D`; `8/8` tests in `tests/extended_math.rs`, not yet wired into audio synthesizers).
- **[UG-01 · Unified Musical Event & Signal Graph Vertical Slice](experiments/unified-graph-01.md)** ([ADR 0003](decisions/0003-unified-musical-graph.md), `crates/bangerlab/src/unified_graph.rs`, `bangerlab unified-graph {demo, validate, inspect}`, `UNIFIED_GRAPH_SCHEMA = 1`): audits BangerLab's 10 existing representations and delivers an opt-in, strongly typed multirate graph IR (8 `PortDomain`s, 8 `SignalUnit`s, 6 `ExecRate`s, 5 `StateOwnership` tiers, `u128` rational `TimeContext`, structured `GraphDiagnostic`s, instantaneous cycle rejection + two-phase `CausalDelay`) wrapping real crate engines via compatibility adapters (`ScoreSource`, `MathKernel` for Kuramoto/Sabra/Equation, `DspVoice`, `SpectralObserver`, `MemorySlot`, `AgentIntent`, `UnitConvert`, `RateConvert`), with bit-exact integer-bit `GraphCheckpoint`/`restore`, atomic `hot_swap_node`, capability queries, causal path tracing, deterministic mutation, and audited 48 kHz closed-loop vs. open-loop demo (`6/6` tests in `tests/unified_graph.rs` + `4/4` CLI integration tests in `tests/cli_living_orchestra.rs`). For a second model listening pass on the two graph clips, see [LM-02](experiments/star-crossing-01.md). Human preference remains open.

Three verified open-access research surveys and four foundational mathematical prototype kernels established the Wave 1 research program: [Wave Field Synthesis, Ambisonics & Spatial Acoustics](research/WAVE_FIELD_AND_SPATIAL.md), [Experimental Music Theory, Tuning, Rhythm & Synthesis](research/EXPERIMENTAL_THEORY_AND_SYNTH.md), and [Frontier Math Synthesis Survey](research/FRONTIER_MATH_SYNTHESIS_SURVEY.md) (covering Riemann zeta/fractal strings, Riemannian/hyperbolic spectral geometry, Fisher–Rao info geometry, Navier–Stokes Sabra/GOY cascades & aeroacoustic vortex sound, optimal transport, TDA/persistent homology, categorical counterpoint, and wavelet scattering — with explicit epistemic tags and verified open links). The four kernels in `crates/bangerlab/src/frontier/lab_math.rs` (Sethares/Plomp–Levelt sensory dissonance, exact 1D Wasserstein spectral portamento, 16-shell helical `SabraCascade`, and `KuramotoEnsemble`; 0 `unsafe`, 0 new deps, 7/7 release unit tests passing) are now integrated into playable 48 kHz engines in `crates/bangerlab/src/living_math.rs` ([LM-01](experiments/living-math-01.md)), while Wave-2 `crates/bangerlab/src/frontier/extended_math.rs` remains library-only.

[Crosstalk](experiments/crosstalk-01.md) (`AFG-02`) shrinks closed-loop sound-to-score feedback from two-bar epochs down to **causal beat-level listening** in native Rust (`bangerlab crosstalk`)—running a 4,096-sample streaming `BeatListener` (spectral flux, midrange `space_openness`, real per-musician stem RMS, and 24-mode `ModalChamber` overtone peaks) to drive five competing stateful musicians (`Vox`, `Glass`, `Spark`, `Floor`, `Pulse` + causal `Ghost` self-sampler across 16 aligned stems and 15 MIDI tracks) with spotlighted cross-instrument motif theft, lead handoffs, off-grid chord pivots, 2-beat silent vacuum drops, and non-template emergent song forms across four ensemble worlds (`velvet-band`, `neon-bounce`, `iron-choir`, `glass-quartet`). Across a two-round multimodal listening study, the five live takes rose from `7.16` to `8.37 / 10` (`IronChoir` `8.55`, `GlassQuartet` `8.48`, `VelvetBand Seed B` `8.42`, `VelvetBand Live` `8.25`, `NeonBounce` `8.15`; Motif Theft `+2.12`, Groove/Pacing `+1.56`), with divergent multi-seed forms, verified beat-listening (`--listen-coupling 0.0`) and competition (`--competition 0.05`) controls, 5/5 `verify-bundle.py` passes, 4/4 bit-exact replay, and 131/131 Rust+Python tests passing (`0` warnings, `0` `unsafe`); human listening preference remains open.

[Afterglow](experiments/afterglow-01.md) (`AFG-01`) closes a causal two-bar acoustic sound-to-score loop in native Rust (`bangerlab afterglow`)—feeding FFT-discovered resonant tails from a 24-mode `ModalChamber` into later harmony, replies, and a strictly causal self-sampled Act IV vocal-ghost hook—paired with an autonomous 3D spectral mixing desk (`bangerlab desk`) and two new modern electronic voices (`hyper_glass`, `prism_pluck`, expanding BangerLab to **33** built-in voices and **71** self-describing modular catalog entries). Across a three-round multimodal listening study, the four flagship styles rose from `6.55` to `8.27 / 10` (`Obsidian` `8.46`, `Velvet` `8.30`, `Drift` `8.26`, `Prism` `8.04`, vs `7.68` matched zero-coupling control), with 5/5 `verify-bundle.py` passes, bit-exact replay, and 111/111 Rust+Python tests passing; human listening preference remains open.

[Undertow](experiments/undertow-01.md) lets held notes and rests affect later harmony and rhythm. The opt-in composer, bar trace and two stereo returns are procedural. Slow Glass was the preferred listening take for both model reviewers.

[Sugar Circuit](experiments/parallax-03.md) adds the native `scatter` command, independent overtone movement, optional Voltage synthesis and seven replayable arrangements across five composers.

[Homecoming](experiments/parallax-02.md) develops four repetitions of Prism Relay with separate variation, harmonic freedom and focused speaker array controls.

[Parallax](experiments/parallax-01.md) separates melodic variation and stereo motion on Prism Relay in a five-take offline study.

[EMBER-06, EMBER-07 & ECO-01..03](experiments/ember-06-ecology.md) completes the **Phase 2→3 transition (Multi-Horizon JEPA Stability, Perceptual Evolution & Persistent Musical Ecology)** (`modular/ember/{predictor,perception,evolution,ecology,study}.rs`, `bangerlab modular ember {study, ecology}`): exact `K=8` BPTT + leaky-residual rollouts + `L_growth` eliminate 1-step JEPA open-loop blowup (`boundary_hits: 1422 → 0`, `68×–191×` lower `H=20..100` NMSE in-dist, best `H=100` open-loop error across all 7 predictors on zero-shot unseen `L*` at `2.044` / `+0.32` skill, `r_eff = 12.94` / `11.13`, while honestly preserving `LinearArx`/`DirectMlp` in-dist lead); `RewardProfile::PerceptualV2` eliminates master guard hits across all 7 48 kHz conditions (`0` hits, `86.8×` piano→Orbit memory reactivation, JEPA vs DirectMLP smoothness `C = 0.768` vs `0.243`, plus loudness-matched blinded listening copies); and `EmberEcology` introduces three separated memory timescales (fast audio/thermal `CarryPolicy`, slow time-shifted cosine co-activation relational edge plasticity bounded within 20% founder L2 radius, and anchor-regularized `ECO-03` JEPA adaptation with automatic rollback), atomic bit-exact checkpoints + idempotent `history.jsonl`, and a 7-arm 48 kHz musical history study (`E5 == E0` bit-for-bit negative control, `Delta K = 1,838.1` and `0.00520` RMS divergence between Nocturne/Afterhours and Kinetic/Slingshot histories after total fast-state reset, `66.7%` vs `16.7%` held-out identity retrieval, and `ECO-03` accepted at `r_eff = 13.16`).

[EMBER-01..05](experiments/ember-01.md) completes **Phase 2 (Project Ember)** (`modular/ember/`, `bangerlab modular ember study`), expanding the modular catalog to **69 self-describing modules** (`ember.reservoir`, `ember.partial_network`) with exact 6-stage Strang-split 16-node thermodynamic energy reservoirs (`<= 4.3e-14` ledger residual), an unconditionally linearly stable 64-partial graph-Laplacian resonator network (implicit midpoint + heap skyline `Cholesky64` + exact mechanical energy identity + energy-non-manufacturing topology crossfade), a `17,152`-param action-conditioned `TinyJepaPredictor` with VICReg anti-collapse (`effective_rank = 14.82` in-dist / `12.96` unseen `L*`, `+37.7%` zero-shot latent persistence skill) benchmarked fairly against 4 baselines via a detached calibration probe, bounded discrete 5-step MPC, counterfactual learning progress + 8×8×8 MAP-Elites discovery archive + equal-budget random-topology control, a `51.2×` nonlinear resonant memory reactivation probe (`-200 dB` direct piano residual), and a 7-condition 48 kHz controlled musical study with bit-identical pause/resume (`0` mismatches).

[CORE-02 & ADP-01..ADP-05](experiments/adp-01-patch-bay.md) completes **Phase 1 (Universal Patch Bay Adapters)** and **Core v1 Runtime Hardening** (`modular/adapters/`, `RUNTIME_VERSION = 2`), expanding the modular catalog from 23 to **67 self-describing modules** by wrapping all 31 `dsp::Kind` voices (polyphonic pool + shared `WaveBank` and `PianoBoard`), 4 Frontier math generators (`hopf`, `polygon`, `cascade`, `equation`), and 9 studio FX/stereo bus modules with zero offline-render DSP changes and bit-identical mid-polyphony pause/resume. Verified with the 4-condition *Sympathetic Orbit* controlled audition study (`sympathetic-orbit-{dry,static,open,closed}`).

[CORE-01](experiments/core-v1-modular.md) implements **BangerLab Core v1** (`modular/` + `bangerlab modular`), adding a universal `Module` trait and introspectable 23-module library across mathematics, generators, controllers, processing, analysis, and causal routing/regulation, JSON graph validation and `auto-wire`, and a durable persistent controller harness (`world create|run|control|status`) with atomic checkpoints, append-only `events.jsonl` live control journaling, and bit-identical pause/resume. Demonstrated with the Self-Regulating Evolving Synthesizer, matched open-loop control, and dual-regulator `ember-pulse` preset.

[REF-01](experiments/reference-01.md) is a read-only listening and recurrence study of the local Udio reference *Singularity Moment* against [Borrowed Light](experiments/story-01.md) (`STO-01 D`), identifying six FERAL-free procedural paths (tail-to-percussion/counterpoint delay chopping, controlled local loop drift under crisp distant anchors, motif role reassignment, telescoped recalls, formant/noise boundary morphing, and micro-tempo breathing).

[Borrowed Light](experiments/story-01.md) combines dynamics, dialogue, reprise, tension and orchestration in one 128-bar score with a matched first-drop control. Use `story` to write it before rendering.

[Orchestration](experiments/orchestration-01.md) is an optional follow-up to tension. The ensemble shapes the buildup together and releases its automation at the written resolution.

The optional [tension pass](experiments/tension-01.md) adds six-note approaches to peaks and returns with adjustable harmonic distance and resolution delay. The [research log](research/HARMONIC_TENSION.md) explains the objective and independent verification.

Use [reprise](experiments/reprise-01.md) to transfer a remembered motif to a new instrument across peaks, optional breaks and returns. The source tracks stay intact.

Use [dialogue](experiments/dialogue-01.md) to add chord-aware three-note exchanges, pickups and overlapping responses between two pitched tracks. It is independent of the ensemble dynamics pass.

The optional [ensemble](experiments/ensemble-01.md) command edits note velocities on a saved score. It follows a lead and a partner and preserves pitches, gates, tracks and event order.

Use `vary SCORE --reply-to TRACK --out NEW_SCORE` for optional [Orbit replies](experiments/orbit-reply.md). The default reserves the final two quarter notes of each section. Automation now searches each active lane once per slab and advances a cursor through its points.

Genesis is a runnable native Termux workspace. The supported offline flow is
`compose → render` or `generate`. There are five data-driven genre presets,
thirty-three voice kernels (including `hyper_glass`, `prism_pluck`, `flue_organ`,
`grand_piano`, and `concert_grand`),
per-track `drive`/`chorus`/`delay`/`hpf_hz`/`air`
processing, modulated `HallReverb` and `MasterGlue` (`master_glue`),
a bounded independent signal patch runner, evolutionary patch & structural composer search (`bangerlab genome`), Frontier v1/v2
mathematical synthesis studies, `ORACLE` automated evaluation and active audition
curation, `FOUNDRY` provenance-tracked synthetic & counterfactual datasets, and
`ATLAS` inverse spectral synthesis and graph-Laplacian topology.
Eleven choices are available under `--composer`, including `phrase` (the default),
`phrase-legacy` for Genesis replay, the Atlas forms `slingshot`, `nocturne`,
`kinetic`, `monolith`, `afterhours`, and `colossus`, `afterhours-legacy`
for studio replay, `undertow`, and the recurrent `nca` melody composer.

The 24-bar **Glass Meridian** and 16-bar **Iron Aurora** were rendered at 48 kHz
as stereo float32. Glass Meridian has nine aligned stems, including a
transition stem. The replay seeds, exact render commands, analysis and output
locations are in the [experiment index](experiments/README.md). The listener found all the Genesis tracks listenable and singled out Impossible Orbit as particularly cool. The public GitHub remote is `Markon101/BangerLab`.

**Prism Relay** is a subsequent original 152 BPM arrangement. Its edited score uses the new playable Orbit instrument for the lead and chord stabs. See [GEN-04](experiments/prism-relay.md) for audio, score and replay.

**Gravity Assist** and **The Long Parallax** are the first schema 2 scores. They change tempo and meter at bar boundaries and hold common tones across barlines. They also use the new `formant` and `cross_pm` voices. Gate lengths vary by default. `--gate-quantum` and `--fixed-gate` are explicit alternatives. See [GEN-05](experiments/atlas-timing.md). The listener called both “amazing,” coherent, nicely varied and full-sounding.

**Chromashift** (`--composer kinetic`) exercises schema 2's shared stereo FDN reverb bus, per-note pitch glides (`glide_cents`/`glide_ms`), track-level `tone`/`motion`/`gain` automation, and the `crash` and `riser` transition voices. The listener called it “an absolutely beautiful improvement.” Four follow-up Kinetic auditions (**Crystal Strobe**, **Neon Fracture**, **Velvet Horizon**, and **Shatterglass Drift**) are rendered and awaiting human listening. See [GEN-06 & ML-02](experiments/kinetic-expression.md).

**Autonomous Laboratory Expansion (`FMS-02`, `FDY-01`, `FDY-02`, `ORACLE`, `GEN-07`, `ATL-01`)**: Added Frontier v2 mathematical synthesis primitives (`SpectralCascade`, `WavePacketField`, `SpectralCurve`) via `math frontier2`, six playable voices (`cascade`, `reese`, `punch_kick`, `crisp_snare`, `spectral_pad`, `wave_packet`), per-track `drive` saturation, the modern electronic `Atlas::Monolith` composer (`Nocturnal-Monolith`, `Velvet-Subsurface`, `Hyperglass-Afterhours`) plus tuned `Obsidian-Drift`, `oracle` evaluation/audit/curation, `foundry` datasets, and `atlas` inverse synthesis & topology. See [FMS-02](experiments/frontier-02.md), [GEN-07 & ATL-01](experiments/monolith-and-atlas.md), the [Frontier Math Ledger](research/frontier_math/LEDGER.md), and the [Hybrid Conditioning Program](research/HYBRID_CONDITIONING.md).

**Studio Architecture & Emergent Evolutionary Composition (`Afterhours`, `Colossus`, `composer_evo`)**: Added five studio/cinematic voice kernels (`analog_brass`, `pulse_bass`, `gated_snare`, `air_choir`, `sub_boom`), per-track `chorus`, `delay`, `hpf_hz`, and `air` FX, modulated 8-line FDN `HallReverb` + VCA-style `MasterGlue` (`score.master_glue`), `--composer afterhours` and `--composer colossus`, and the `ComposerGenotype` evolutionary subsystem (`bangerlab genome founders|compose|render|evolve`) with configurable grounding (`grounded`/`adaptive`/`exploratory`/`frontier`), structural mutation/crossover, and four independent objective archives (`grounded_quality`, `cinematic_scale`, `experimental_novelty`, `unusual_math`). See [Emergent Composition](research/EMERGENT_COMPOSITION.md).

The eight long studio and evolved auditions and the two proxy-fitness campaigns
are indexed in [GEN-08 & EVO-01](experiments/studio-01.md). Human listening
feedback for the eight-track suite remains pending.

The portable studio DSP pass reduced median in-memory render time by 26.7%
for the tested Afterhours score and 30.5% for Colossus on the SM-S938U.
Five composer replays matched the reference build byte for byte.
[Workloads, device placement, and parity evidence](PERFORMANCE.md#studio-dsp-pass)

Schema 2 scores can select and shape the shared room independently of master
glue. Four level-matched Afterhours variants exercise both controls.
[Replay and listening comparison](experiments/room-01.md)

Afterhours now applies musical memory and long bass by default. The listener
liked the long bass and tentatively preferred the combined version in the
48-bar comparison. The edits are available in `compose`, `generate`, and
`vary`. [Musical memory experiment and listening notes](experiments/musical-memory-01.md)

The `nca` composer uses a 16-cell recurrent network to shape lead pitches and
accents over an Afterhours backing. An optional section reset enables a
matched comparison of persistent and reset state. The listener favored
keeping the composer. It now supports silent warmup, bounded pre-generation,
a configurable update count per bar, and a readout that changes within the bar.
`nca-trace` exports the cell states for inspecting those controls.
[NCA audition](experiments/nca-01.md) · [Step controls](experiments/nca-steps-01.md)

`--key-strength` controls how many melody targets are pulled toward the
tonic scale and active chord. A three-generation search on the revised
Prism Overdrive score produced one evolved candidate.
[Prism Overdrive search](experiments/prism-overdrive-search.md)

The keyboard study added sample-free organ and piano voices, and an
optional preset search with an equal-budget random control. Its two-track
Kite Circuit audition holds the score and mix fixed across presets.
[Keyboard audition and checks](experiments/grand-keys.md)

`flue_organ` adds a separate wind-driven organ voice. Delayed jet flow
excites three ranks of resonant pipes. The audition compares the original
organ, the new preset, and a stronger wind setting in the same duet.
[Flue organ experiment](experiments/flue-organ-01.md)

The optional `concert_grand` voice adds a velocity-shaped strike, coupled
unisons, and a shared per-track modal soundboard. The reference-note
search exposes acoustic and wider experimental voicings as presets.
[Concert Grand](experiments/concert-grand-01.md)

The checked-in paths target portable Rust with no custom unsafe DSP, host
plugins, external samples or model-server dependency. Primary mobile builds
and tests run on `aarch64-linux-android` (Termux). Desktop Linux (`x86_64`)
was verified live on 2026-12-29:

- **Host & toolchain**: Arch Linux `7.3.11-zen1-2-zen` `x86_64`, Intel Core i7-6700K (8 CPUs), `rustc 1.101.0 (4fe83d837 2026-12-22)`, `cargo 1.101.0`, `rustfmt 1.12.0`.
- **Release build & tests**: `RUSTFLAGS="-D warnings" cargo build --release --locked --offline` (`1m 09s`, 0 warnings) and `RUSTFLAGS="-D warnings" cargo test --release --locked --offline` (`4m 29s` incl. compile; `161/161` Rust tests passed, `0` failed, `0` ignored, including new regression tests in `tests/living_math.rs` `7/7` and `tests/unified_graph.rs` `6/6`). All 4 modified `.rs` files pass `rustfmt --edition 2021 --check`; `cargo fmt` remains deferred on the 33 untouched legacy `.rs` files.
- **Smoke checks (48 kHz, temp dir outside Git, cleaned after check)**:
  - `generate --composer monolith --bars 8 --seed 1729 --threads 4 --no-stems`: `raw_peak = 1.162169`, `master_peak = 0.921049`, `verify-bundle.py` passed (`1060693` frames, 11 MIDI tracks, 7 conductor points), `oracle evaluate` passed (`finite: true`, `zero_clip: true`, `clip_samples: 0`).
  - `orchestra ablation --seed 20261229 --bars 8 --rate 48000`: `06-cross-coupled-full/master.wav` `oracle evaluate` passed (`peak = 0.929104`, `clip_samples: 0`, `finite: true`, `zero_clip: true`).
  - `unified-graph demo --seed 1729 --rate 48000`: `master.wav` `oracle evaluate` passed (`peak = 0.716368`, `clip_samples: 0`, `finite: true`, `zero_clip: true`).
- Cross-platform byte-exact parity between `x86_64` Linux and `aarch64` Termux is **not** claimed.

See the [User Guide](../USER_GUIDE.md) for full CLI
usage, [known issues](KNOWN_ISSUES.md), [performance evidence](PERFORMANCE.md),
and [roadmap](ROADMAP.md).
