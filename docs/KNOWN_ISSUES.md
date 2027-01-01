# Known issues

- [Second Wind II](experiments/second-wind-02.md) schedules up to two
  refrain returns. A short performance, limited competition, competing
  recalls or a silence can prevent a complete pair. Only the opening four
  attacks of a longer saved motif are eligible for priority. Score fidelity
  did not guarantee recognition in Iron Choir.
- The adaptive reply holds its chosen gain for each note. Feedback can
  influence later notes, so isolate the voice on an open-loop score before
  comparing complete performances. The new Afterglow answer requires more
  than one coda epoch to change the score.

- [Second Wind](experiments/second-wind-01.md) records first-half phrases
  for a single performance. A later theft may never occur, and future
  silence can interrupt a quotation. Traces record the scheduled phrase
  before groove and tuning. Verify the emitted score separately.
  The 4× spectral reply was conspicuous in one open-loop test but
  competed with the piano. Human preference is open.
- Whole-song Scatter keeps audio in memory and caps the entire input at
  10 million frames. Prism and Relay reached +0.5 dBTP before attenuation.
  Use the gain-adjusted FLACs for listening.

- [Full-Band Controls, Casting & Recall (FB-01)](experiments/full-band-01.md):
  - *Extra Wasserstein reply masking*: on isolated `02-vox-touch` +
    `07-spark-orbit` stems (`Q1b`), the Wasserstein spectral reply voice and
    `--partial-motion` stereo movement are unmistakably audible, but at
    `gain = 0.085 * living_math * vel/127` both stems remain `17–20 dB` below
    dominant bass/pad/drum stems and were buried below reliable blind detection
    in the full mix (`Blind/03`, `Q1a`). Note also that `--living-math` couples
    Kuramoto micro-timing, Sethares tuning, Sabra turbulence, and Wasserstein
    replies under one dial in FB-01. SW-01 adds an independent reply multiplier and mute.
  - *Long-term motif recall salience*: `--recall-from` and
    `civilization perform --recall` transfer exact octave-rebased interval
    contours into later scores (`B5`, `B4`) and audibly alter same-lineage lead
    phrasing (`B5` vs. `B6`), yet under cavernous `iron-choir` cathedral pads
    the borrowed phrase did not surface as an unmistakable quoted hook in blind
    listening (`Blind/04` attribution miss, `Blind/05` abstention). Foreground
    unmasking, motif repetition, and recall tests in more transparent ensembles
    (e.g. `glass-quartet`) remain open.
  - *Section-boundary breaks under closed-loop feedback*: on Glass Quartet seed
    `7319`, closed-loop feedback (`A5_full_band`) improved whole-track poise,
    intro restraint, and outro smoothness relative to `A6_open_loop`, but
    smoothed over a dramatic ~1 s `Vacuum` drop at `30.5–31.5 s` that blind
    listening (`Blind/02`) preferred in `A6_open_loop`.
  - *Binary `listen_coupling` step in `live.rs`*: conductor and Sabra audio
    forcing currently gate on `listen_coupling > 0.0` rather than scaling
    linearly across intermediate values between `0.0` and `1.0`.
  - Independent **human listening preference** remains open across all `FB-01`
    arms (`2026-12-30_full-band-study`).

- [Star Crossing (LM-02)](experiments/star-crossing-01.md) found that
  `orchestra render` after `785db6f` can differ from earlier audio at frame
  zero. Record the revision with the seed. The masked return comparisons
  did not establish an audible improvement.
- With Glass Quartet seed 7319 (and Iron Choir seed 3141), stock motif
  transforms clipped intervals to the same bound (`[66×6]` at beat 64 on Glass
  Quartet; `[79×4]` at beats 54–58 on Iron Choir). Opt-in `--preserve-contour`
  ([FB-01](experiments/full-band-01.md)) now eliminates those collapses across
  `ChamberBend`, `OctaveLift`, and `Invert` while keeping the stock band
  unchanged for replay; register folding and repeated source notes can still
  produce repetition. For raw levels, `crosstalk` prints the desk mix peak
  while the bundle manifest describes the exported stem sum.

- [Persistent Musical Civilizations](experiments/civilization-01.md) (`CIV-01`, `crates/bangerlab/src/civilization.rs`, `bangerlab civilization`): `EmberEcology` coupling currently extracts a post-performance `3.5 s` active stereo window from Crosstalk's rendered `master.wav` (`excitation_bus_from_wav`) rather than running live beat-by-beat physical resonator feedback inside `crosstalk.rs`. Pre-performance personal `MotifLexicon` recall is now wired opt-in via `--recall` / `--recall-from` ([FB-01](experiments/full-band-01.md)), though perceptual motif salience under dense pads remains open. A 48 kHz FLAC listening study (`2026-12-29_living-orchestra`) has been auditioned via multimodal audio input; a [second model pass](experiments/star-crossing-01.md) covered excerpts of the two environment branches. The learned/reset pair and human preference remain open for independent review.

- [Living Mathematics Integration & Cross-Coupling](experiments/living-math-01.md) (`LM-01`, `crates/bangerlab/src/living_math.rs`, `bangerlab orchestra`) & `frontier/extended_math.rs`: `SabraTurbulenceEngine` is a reduced-order 16-shell ODE proxy (explicitly **not** a 3D Navier–Stokes PDE). Direct multimodal FLAC audition (`2026-12-29_living-orchestra`) confirmed audible separation across all four mathematical mechanisms while showing that the standalone `CrossCoupledOrchestra` synthesizer remains reedy, bright, and narrowly correlated (`~0.975`) compared to `Crosstalk`; routing the four engines into `Crosstalk`'s 16-stem ensemble and 3D `AutonomousDesk` is open for Wave 3. The two earlier code-review nits in `WassersteinMorphVoice` are resolved: `last_mass_sum` is now cached in `rebuild_plan` instead of recomputing `wasserstein_morph_1d` every 32 samples, and retired partial slots ramp smoothly to zero over the 32-sample block when `set_endpoints` lowers `active_count`. The four Wave-2 kernels in `frontier/extended_math.rs` ([LIVING_MATHEMATICS_EXTENDED.md](research/LIVING_MATHEMATICS_EXTENDED.md)) are library-only (not yet wired into audio synthesizers or audited at $2\times$ oversampling for cubic-hardening aliasing in `PortHamiltonianResonator`), and `PortHamiltonianResonator`/`GrayScottRing1D` lack post-deserialize validation helpers for untrusted JSON.

- [Unified Musical Event & Signal Graph](experiments/unified-graph-01.md) (`UG-01`, [ADR 0003](decisions/0003-unified-musical-graph.md), `crates/bangerlab/src/unified_graph.rs`, `bangerlab unified-graph`): the earlier `RateConvertRuntime::execute` latching nit is resolved (downsampling to `Beat`/`Bar` now latches strictly on `time.beat`/`time.bar` transitions and persists `last_latched_index` across checkpoints). Compiled dependency layers (`ExecutionStage`) currently execute sequentially rather than on a worker pool, and `unified_graph.rs` (`5,522` lines) should be decomposed into a `unified_graph/` submodule directory before adding adapters for `BandEcology`, `ModalChamber`/`AutonomousDesk`, `EmberEcology`, `ORACLE`, `ComposerGenotype`, and `export.rs`. Durable disk-backed `UnifiedWorld` journaling remains open.

- Formatting hygiene (`cargo fmt --check`): all Wave 1 & Wave 2, `FB-01`, and recently modified Rust files (`main.rs`, `lib.rs`, `music.rs`, `music/voices.rs`, `crosstalk/live.rs`, `frontier/mod.rs`, `{civilization,living_math,unified_graph,frontier/extended_math}.rs`, and `tests/{civilization,living_math,unified_graph,extended_math,cli_living_orchestra,full_band}.rs`) are `rustfmt --edition 2021 --check` clean (with `0` overlapping diff hunks on `afterglow.rs`, `band.rs`, `crosstalk.rs`); pre-existing untouched legacy `.rs` files still report legacy formatting diffs. All `176` Rust release tests and `13` Python tests pass with `RUSTFLAGS="-D warnings"` (`0` warnings, `0` `unsafe`).

- [Crosstalk](experiments/crosstalk-01.md) (`bangerlab crosstalk`) advances its causal listening loop on a constant 4/4 beat clock rather than sample-level, continuous-tempo, or polymetric timing, and its `raw.wav` peaks can briefly exceed unity on dense low-end ensembles (`iron-choir`, `velvet-band`) before the autonomous desk limiter holds `master.wav` below `0.90`. Follow-up stress-test fixes resolved `neon-bounce` `Formant` nasality (now `AirChoir` + `CrossPm`), late-stillness beatless tails (`min_room=10` wake-up + pre-coda stillness penalty), quiet-tail pitch-bend quirks, and poetic track-name bass anchoring in `bangerlab desk` (`TrackRole::from_track_meta`). Human listening preference remains pending.

- [Afterglow](experiments/afterglow-01.md) and `bangerlab desk` operate on a two-bar causal epoch cadence rather than sample-level composer feedback, and draw from a fixed four-style vocabulary (`velvet`, `prism`, `obsidian`, `drift`). On already cleanly unmasked arrangements (Round 3), the autonomous desk's Mid-only carving averages `0.46 dB` and settled into a subtle blind A/B near-tie against the static 15-stem sum (whereas Round 2's denser mix showed a clear autonomous desk win). Independent Codex/Astra second-ear review was blocked by external quota/output limits, and human listening preference remains open.

- [Undertow](experiments/undertow-01.md) still has a recognizable family sound. The last two bars can truncate a late entrance. Its optional granular and sampled returns are offline additions outside the MIDI and native renderer.

- [Scatter](experiments/parallax-03.md) estimates harmonics on mixed track stems. Chord overlaps and effects can share bins. Use the gain-scaled listening files because internal float mixes can exceed unity.

- [Homecoming](experiments/parallax-02.md) models a free-field horizontal array. The side signal alone was subtle in the full mix. Take E adds direct panning.

- [Parallax](experiments/parallax-01.md) assumes the bundled Prism Relay score. Its stereo lead can sound doubled. Localization and human preference remain unverified.

- Story is a specific composition based on the bundled Prism Relay. Its seed varies exchanges and seeded timbres within a fixed form. MIDI omits the gain automation that withholds the first drop. Compare WAVs or render the saved scores.

- Orchestration expects the six-note layout from `tension`. Tone has different effects across instruments. Existing lanes are preserved and long gates keep their duration, but automation can color held notes. Added percussion stops two quarters before the entrance. Release tails may continue. The pass can change the mix peak.

- Tension needs written harmony, eligible sections, an available track slot and an unused `tension` name. The metric uses chord symbols at onsets and can miss competing voices, pitch bends or chord changes under a held note. The target need not be reached or rise monotonically. The long-delay trials D and F exceeded unity in the raw float mix. Check headroom before integer conversion.

- Reprise requires written harmony, a free track slot and an unused `reprise` name, and enough space at a later Peak or Return. It preserves intervals, so some notes may fall outside a target chord. It scores MIDI pitches at onsets and ignores bends, cents, release tails and competing voices. Check headroom when adding a new part.

- Dialogue needs a harmonic timeline and melodic source notes with distinct onsets. Its interval checks use MIDI targets and written gates of two players. They ignore cents, glides, release tails and other voices. Inserting notes shifts later event indices on those tracks, which can change seeded timbres. The two-quarter section reserve can exclude short sections.

- Ensemble dynamics use target pitches and written gates at each onset. They ignore glide trajectories, gain automation, sustain after release and acoustic masking. A long rest can promote the partner for the entire passage. Strength differences can be subtle in dense mixes.

- Orbit replies use the selected track’s gates. They can compete with other countermelodies and leave effect tails in rests. Without harmony they use root octaves. Dense passages may have no eligible gaps. The automation cursor has correctness coverage but no measured speedup.

- Composition has a phrase engine and six hand-structured Atlas forms. Their harmonic palettes, track roles, and section shapes give them recognizable biases. Production quality and genre fidelity require listening.
- Composer evolution uses a fixed pattern operator catalog and fitness proxies measured at 16 bars and 16 kHz. Founder parity with hand-written composers, listener calibration, and cross-run reuse of learned compositional structure remain open.
- Musical memory recalls figures within one named melody track and one piece. Cross-instrument handoffs and coordinated spectral motion across tracks remain open.
- Key strength adjusts selected note targets. Glides, synthesis overtones, and notes held over chord changes can still create audible tension.
- The original `grand_piano` was heard as a sharp string-and-mallet pluck. Concert Grand adds coupled unisons and a track-level soundboard. Pedal-dependent sympathetic strings and cabinet radiation remain open. The flue organ models wind pressure per voice. Shared wind supply and pipe-to-pipe coupling remain open.
- The NCA uses fixed weights and an Afterhours rhythmic scaffold. The listener favored keeping the composer. Training, NCA-authored rhythm, and preferences among the warmup and readout variants remain open.
- The stable signal patch renders independently of musical voice allocation. Patch nesting, event and tensor ports, arbitrary signal adaptation, and implicit solvers remain open.
- Frontier search (`math evolve`) still scores candidates on two brief bin-centered pitches (`11` and `17` bins), so evolved elites can exhibit DC offset or register-dependent aliasing away from those pitches (as confirmed by `oracle audit-equation` on `equation-elite-4-3.json` and `equation-elite-0-0.json`). Integrating `audit_equation` into the evolution loop remains open.
- `WavePacketField` (`math frontier2`) uses 24 packets; `Kind::WavePacket` uses a 16-mode `SpectralCurve` burst kernel, and `SpectralCurve` standalone resonator (`math frontier2`) does not yet have its own dedicated `Kind` voice variant (partially exposed via `WavePacket`).
- `atlas invert-spectrum` recovers 4-parameter static `SpectralCurve` models better than harmonic series on aperiodic/branch-cut spectra (`+3.1` to `+4.9 dB` LSD improvement), but does not yet fit time-varying nonlinear cascades (`-0.79 dB` on `cascade-turbulent.wav`) or full multi-instrument mixes.
- `oracle rate` / `curate` Bayesian Ridge models have been verified on synthetic preference tests and cold-start curation; empirical calibration against a larger human-rated corpus remains pending.
- `foundry` `Conditioning` survival comparisons establish procedural baselines; live downstream Treblo neural inference runs remain to be executed against `runs/foundry-conditioning-01`.
- The present fractional DFT is a finite discrete transform, and its demo is repeated windowed readout. Real-time overlap-add and the continuous/real FRFT variants need an independent numerical design.
- Fixed track partitioning can leave cores idle on uneven scores. Eight workers can run on fewer available CPUs when Android changes Termux placement. Explicit SIMD kernels, sustained thermal/power measurements, and portable/native speed claims require controlled evidence.
- Existing schema has no frequency-aware mastering, loudness target, general resampling, persistence merges, explicit archive import, or cross-platform byte guarantee. Current FFT analysis measures selected windows and elementary acoustic properties.
- V6 self-sampling, spectral autoencoder, trained reservoir, full patch catalog and direct sound parity remain migration research.
- Conductor changes are bar-aligned tempo steps. Continuous ramps inside a bar, tempo-relative swing and non-power-of-two meter denominators are not representable. MIDI time signatures use fixed clocks-per-click and 32nds-per-quarter values.
- `--gate-quantum` and `--fixed-gate` apply uniformly to every pitched track. There is no per-track or per-section duration policy. The `formant` voice uses fixed bandpass ratios initialized at note start; `tone` automation sweeps its dark-to-bright vowel blend rather than moving the filter centers themselves.
- Changing the default composer to expressive gates changes `generate` output for Genesis-era commands unless `--composer phrase-legacy` is passed.
- Room controls apply to one shared reverb and the export tail remains fixed at six seconds. Track `automation` uses piecewise-linear interpolation. MIDI exports have no pitch-bend or CC lanes for glides and automation.
