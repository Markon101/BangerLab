# Experiment index

| ID | Study | Result and replay |
|---|---|---|
| EMBER-01..05 | [Project Ember: Reservoirs, 64-Partial Network, Tiny JEPA & Topology Evolution](ember-01.md) | 16-node Strang-split reservoirs (`<= 4.3e-14` ledger residual), 64-partial implicit-midpoint Laplacian network (`Cholesky64`, exact mechanical energy identity), `17,152`-param VICReg `TinyJepaPredictor` (`r_eff = 14.82` in-dist / `12.96` unseen `L*`, `+37.7%` zero-shot latent skill; honest open-loop probe negative result preserved vs `LinearArx`/`DirectMlp`), `51.2×` nonlinear piano→Orbit memory reactivation at `-200 dB` direct residual, 7-condition 48 kHz study (`1..5`, `4b`, `5b`), and bit-identical pause/resume (`0` mismatches). |
| ADP-01..05 | [Universal Patch Bay Adapters & Runtime Hardening (`CORE-02`)](adp-01-patch-bay.md) | Hardened modular runtime (`RUNTIME_VERSION = 2`, pure `schedule_event`, canonical `(frame, seq)` journal + `state_digest`, `PortRole`, `ObservationSpec`) and added 44 adapters (31 polyphonic `voice.*`, 4 `frontier.*`, 9 `fx.*`/`stereo.*` → 67 total) with bit-identical mid-polyphony pause/resume and 4-condition *Sympathetic Orbit* audition study. |
| CORE-01 | [BangerLab Core v1: Modular Runtime & Persistent Harness](core-v1-modular.md) | Extensible `Module` trait + 23 introspectable modules, JSON graphs, `auto-wire`, causal feedback delays, atomic pause/resume checkpoints + live `world control` journaling (bit-identical across 28,000 non-block-aligned frames), and Self-Regulating Evolving Synthesizer + `ember-pulse` audition study. |
| REF-01 | [Singularity Moment (Udio reference)](reference-01.md) | Read-only 4:21 listening map, recurrence/stereo/tempo/loop-drift measurements, and STO-01 control. Identifies six FERAL-free procedural paths (tail chopping, controlled loop drift, motif role reassignment, telescoped recalls, formant/noise bridging, micro-tempo breathing). |
| STO-01 | [Borrowed Light](story-01.md) | 128 bars, a 30-second piano waltz and a matched first-drop comparison. The two masters differ only in seconds 25–38. |
| ORC-01 | [Orchestrating a delayed resolution](orchestration-01.md) | Ten takes with separate expression and rhythm controls. Machine listening favored the rising bells at 0.75. |
| TEN-01 | [Harmonic tension](tension-01.md) | Two arrivals, six matched layers plus the original. Exhaustive checks of the selected paths. Rootless upper voicings prompted a scoring correction. |
| REP-01 | [Cross-instrument reprise](reprise-01.md) | The opening octave and 17-semitone drop return at three speeds. Machine listening favored formant with a half-speed bridge. |
| DIA-01 | [Two-player motif exchange](dialogue-01.md) | Prism Relay, 18 exchanges at default density and 38 at full density. Shorter figures and waiting for a return improved turn-taking. |
| ENS-01 | [Ensemble dynamics](ensemble-01.md) | Five Prism Relay mixes. Zero strength reproduced the control master exactly. Chord stabs yielded on 211 notes and came forward on 184. |
| ORB-01 | [Orbit replies](orbit-reply.md) | Prism Relay control, 64-note answer and 44-note section-aware answer. Machine listening favored preserving the stops. Human preference pending. |
| GEN-01 | Arrangement and export | Glass Meridian, 24 bars, seed 1729, 50.411 s. Iron Aurora, 16 bars, seed 6053, 47.802 s. Both 48 kHz stereo with zero clipped samples. Glass Meridian's 8-worker/8,192-slab render and 1-worker/517-slab replay produced byte-identical raw WAV, master WAV and MIDI. [Commands, digests and format checks](genesis-exports.json) |
| GEN-02 | Fitted neural waveshape | At seed 1729, validation MSE 0.00743 versus 0.05892 for the fundamental and 0.34732 for zero readout. The A2 bake-to-live probe MSE was 0.00001345 after removing live DC. These are synthetic targets and numerical results. [Neural controls](neural-1729.json) |
| GEN-03 | Oryon thread and slab sweep | A 64-bar release workload ran through 1, 2, 4, 6 and 8 workers. The larger slab sweep changed Android placement and does not isolate a slab effect. [Method and timings](../PERFORMANCE.md) |
| FMS-01 | Finite mathematical controls and equation search | Geometry, limit cycle, fractional DFT, finite resonators, contractive coupling, a digital difference product and stateless antialiasing. Matched ancestry and independent-mutation comparisons at eight seeds. [Interpretation](../research/mathematical_synthesis/README.md), [machine-readable evidence](frontier-01.json) |
| FMS-02 | Frontier v2 kernels, Cascade voice & held-out audits | Bounded 16-shell triad cascade (`6.58e-15` inviscid drift, `51.5%` high-shell transfer vs `0%` linear control), 24-packet binaural field (`2.18e-9` $L^2$ invariance, `3.10x` peak focusing), 20-mode `SpectralCurve` ($\Lambda \approx 9.1266$), `Kind::Cascade`, and held-out $2\times$-oversampled `audit-equation`. [Report](frontier-02.md), [machine-readable evidence](frontier-02.json) |
| FDY-01 | Counterfactual & primitive dataset + active curation | 11 matched counterfactual records across 3 causal families + 12 primitive families with zero-leakage splits, bit-identical recipe replay, and 4-item cold-start active curation. [Machine-readable evidence](foundry-01.json) |
| FDY-02 | Hybrid procedural-neural conditioning curriculum | 6 matched 16-bar conditions (`cond-kinetic-evolving`, `cond-stagnant-loop-control`, `cond-kinetic-cascade-lead`, `cond-phrase-motif`, `cond-nocturne-harmonic`, `cond-slingshot-metric`) isolating melodic stagnation (`0.0184` vs `0.6500`) and spectral-arc survival. [Protocol & baseline](../research/HYBRID_CONDITIONING.md), [machine-readable evidence](foundry-conditioning-02.json) |
| GEN-07 & ATL-01 | Monolith production, 5 new voices & ATLAS analysis | Darker `Obsidian-Drift` + 3 `Monolith` arrangements (`Nocturnal-Monolith`, `Velvet-Subsurface`, `Hyperglass-Afterhours` at `297–347 Hz` centroid and `16.3–17.3 dB` contrast), `Reese`/`SpectralPad`/`WavePacket`/`PunchKick`/`CrispSnare`, `drive`, `atlas invert-spectrum` (`+3.10 dB` on Fibonacci chain, `-0.79 dB` negative control on stretched cascade), and graph-Laplacian `topology`. [Report](monolith-and-atlas.md), [machine-readable evidence](atlas-01.json) |
| GEN-08 & EVO-01 | Studio auditions and composer evolution | Eight 112–128-bar auditions at 48 kHz passed ORACLE technical checks. Adaptive and exploratory searches recorded 48 and 30 evaluations with zero failures. [Replay and controls](studio-01.md), [machine-readable evidence](studio-01.json) |
| PERF-01 | Studio DSP replay and timing | Afterhours and Colossus in-memory median times fell by 26.7% and 30.5% on the tested phone. All 83 compared exports across five scores were byte-identical. [Procedure and limits](../PERFORMANCE.md#studio-dsp-pass), [timings and checksums](../benchmarks/oryon-studio-dsp.json) |
| GEN-09 | Independent room and master glue | Four level-matched versions of one Afterhours score. Dry stems and MIDI matched across the set. Raw mixes and reverb returns matched across the glue toggle within each room. [Replay and listening comparison](room-01.md), [measurements](room-01.json) |
| GEN-10 | Section recall and long bass | The listener liked the long bass and tentatively preferred it with musical memory. Afterhours now uses both edits by default. A Nocturne pair checks recall on a sparse melody across meter changes. [Replay and listening comparison](musical-memory-01.md), [measurements](musical-memory-01.json) |
| GEN-11 | Recurrent NCA melody | A matched 48-bar audition compares persistent cell state with section resets over the same backing. [Design and replay](nca-01.md), [measurements](nca-01.json) |
| GEN-12 | NCA warmup and step controls | A 24-update warmup, per-step readout, and six updates per bar were auditioned separately. Pre-generated and streamed states matched exactly. [Controls and replay](nca-steps-01.md), [measurements](nca-steps-01.json) |
| GEN-13 | Exploratory search on Prism Overdrive | An 18-trial score search yielded one full render. Key strength and lead glides were varied with the opening and note timing fixed. [Study](prism-overdrive-search.md) |
| GEN-14 | Grand piano and pipe organ | Two new kernels, dry preset searches with matched budgets, and three level-matched duet renders. [Grand Keys](grand-keys.md), [measurements](grand-keys.json) |
| GEN-15 | Wind-driven flue organ | A separate jet-and-bore voice, dry pitch probes, and a matched comparison with the original pipe organ. [Model and audition](flue-organ-01.md), [measurements](flue-organ-01.json) |
| GEN-16 | Concert Grand voicing and evolution | A sample-free grand with coupled unisons and shared soundboard, fitted and tested against Yamaha C5 strikes, with a separate novelty search. [Study and audition](concert-grand-01.md), [measurements](concert-grand-01.json) |

See also [GEN-04, Prism Relay](prism-relay.md), the first arrangement using the Orbit voice, [GEN-05, Atlas conductor](atlas-timing.md): Gravity Assist and The Long Parallax with tempo and meter changes, sustained common tones, and the formant and cross-PM voices ([ML-01](machine-listening-01.md) records a validated multimodal machine listening pass: form and timbre critique usable, tempo/meter perception not), and [GEN-06 & ML-02, Chromashift](kinetic-expression.md): shared stereo FDN reverb bus, `crash` and `riser` transitions, pitch glides, `tone`/`motion`/`gain` automation, and `Atlas::Kinetic`.

The default `phrase` composer now varies gate lengths. Add `--composer phrase-legacy` to the GEN-01 commands to replay Glass Meridian and Iron Aurora byte for byte.

## Listening files

The original float audio and score bundles are kept locally under
`runs/glass-meridian`, `runs/iron-aurora` and `runs/frontier-genesis`.
`<EXPORT_DIR>` holds 24-bit FLAC listening copies, two
matching MIDI files and scores, and a file guide. Glass Meridian has nine
original aligned float stems under `runs/glass-meridian/stems`. The Frontier
auditions prompted the listener to single out Impossible Orbit. No pairwise preference was recorded for the finite chains.

```sh
python scripts/verify-bundle.py runs/glass-meridian
bangerlab render runs/glass-meridian/score.json --threads 1 --slab 517 \
  --no-stems --out runs/glass-replay
cmp runs/glass-meridian/master.wav runs/glass-replay/master.wav
```
