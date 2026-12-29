# LM-01 · Living Mathematics Integration and Cross-Coupling

## Musical and architectural question

Can all four mathematical prototype kernels in
`crates/bangerlab/src/frontier/lab_math.rs`—Sethares/Plomp–Levelt sensory
dissonance, exact 1D Wasserstein spectral transport, the 16-shell helical Sabra
turbulence cascade, and the 5-musician Kuramoto entrainment model—be integrated
into deterministic, `f64`-precision, 48 kHz stereo playable musical engines with
**explicit, bounded, toggleable cross-coupling** that measurably differs from
isolated single-kernel and rigid baseline controls, while preserving strict
numerical invariants and epistemic honesty?

`LM-01` (`crates/bangerlab/src/living_math.rs`, `#![forbid(unsafe_code)]`,
zero new Cargo dependencies, commit `ea5d15a`) integrates all four `lab_math.rs`
kernels with `desk::ModalChamber` and `dsp::MasterGlue` inside
`CrossCoupledOrchestra`, verified by six integration suites in
`crates/bangerlab/tests/living_math.rs`. In parallel, Wave 2 extended BangerLab's
mathematical library with four additional verified `f64` prototype kernels in
`crates/bangerlab/src/frontier/extended_math.rs`
([LIVING_MATHEMATICS_EXTENDED.md](../research/LIVING_MATHEMATICS_EXTENDED.md),
commit `f3ce080`), which remain library-only and are clearly distinguished below.

## Four integrated `lab_math.rs` musical engines

1. **`AdaptiveTuningEngine` (Sethares / Plomp–Levelt + `ModalChamber`)**:
   - Consumes active instrument partial spectra and optional live
     `ModalChamber::mode_frequencies()` via `lab_math::{dissonance_curve,
     find_local_consonance_minima, sethares_dissonance}` to compute chromatic
     microtonal pitch offsets (`offsets_cents[12]`) and an effective
     `octave_ratio` (`ratio_max` up to `4.0`, default `2.6` to capture stretched
     pseudo-octaves of inharmonic timbres).
   - **`anchor_strength` (`0..=1`)**: `0.0` allows full timbre-driven scale and
     pseudo-octave adaptation (e.g., shifting toward `2.4` on a stretched
     inharmonic timbre); `1.0` locks unison (`deg 0`), perfect fifth (`deg 7`),
     and octave (`2.0`) exactly while still allowing interior degrees to adapt.
   - **`target_roughness` (`0..=1`)**: moves monotonically from local sensory
     consonance minima (`0.0`) up the roughness slope for deliberate harmonic
     tension (`1.0`).
2. **`WassersteinMorphVoice` (1D Optimal Transport Spectral Portamento)**:
   - Real 48 kHz stereo additive-transport synthesizer calling
     `lab_math::{wasserstein_morph_1d, wasserstein_distance_1d}` across six
     built-in spectral presets (`SpectralPreset::{Saw, Choir, Organ, Bell,
     Glass, Chamber}`) and live `ModalChamber` mode spectra (`MAX_MORPH_PATHS = 64`).
   - Maintains persistent continuous phase accumulators across morph sweeps and
     endpoint changes (zero phase-reset clicks), inductive quadrature L2 cluster
     phase alignment (`|sum_k a_k e^{i phi_k}|^2 == sum_k a_k^2` to `< 1e-14`),
     strict unit spectral L2 power balance (`< 1e-11` drift), smooth Nyquist
     taper (`0.41..0.45 * rate`), and exact chunk-size bit-identity across
     arbitrary block splits.
   - Includes **`MorphMode::LinearCrossfadeControl`** as a matched-energy
     ablation control; verified to diverge cleanly in spectral centroid
     trajectory (`> 40 Hz` geometric log centroid and `> 30 Hz` magnitude
     centroid difference between `Saw` and `Glass`).
3. **`SabraTurbulenceEngine` (Reduced-Order 16-Shell Helical Cascade)**:
   - Wraps `lab_math::SabraCascade` causally coupled to prior-hop stereo audio
     RMS and spectral flux, maintaining explicit cumulative energy injection and
     dissipation ledgers, low/mid/high shell band envelopes, smooth
     helicity-driven stereo azimuth modulation (`|azimuth| <= max_azimuth`),
     cooldown-gated intermittency burst detection, and an order-to-chaos
     `reynolds_drive` (`0..=1`) control.
   - Provides `inviscid_conservation_audit` verifying `< 1e-11` relative energy
     drift and `< 1e-10` relative helicity drift when viscosity and forcing are
     zero, while staying strictly finite and `<= energy_cap` under extreme
     forcing.
   - **Explicit epistemic disclaimer (`SABRA_REDUCED_ORDER_CAVEAT`, embedded in
     all manifests and ablation reports)**:
     > `SabraTurbulenceEngine` uses a reduced-order 16-shell helical Sabra triad
     > cascade (Lvov, Podivilov & Procaccia 1998) as a deterministic turbulent
     > modulation and intermittency proxy; it is **NOT** a 3D Navier–Stokes PDE
     > simulation.
4. **`KuramotoGrooveEngine` (5-Musician Entrainment & Drop Reunification)**:
   - Wraps a 5-musician `lab_math::KuramotoEnsemble` with adaptive coupling
     `K(t)`, polymetric subdivision multipliers `[1.0, 1.0, 2.0, 1.5, 0.5]`,
     external pulse grounding (`groove_grounding`, preserving base tempo within
     `< 3 BPM`), zero-mean collective rubato, and controlled
     `GrooveRegime::{Grounded, Fragmenting, Reunifying}` trajectories that dip
     order parameter `R` (`< 0.72`) before snapping back together on coordinated
     drops (`R > 0.94`, `drop_reunification_delta_r > 0.12`), paired with a
     `KuramotoGrooveConfig::rigid_control` metronomic baseline (`R == 1.0`).

## Bounded cross-coupling architecture (`CrossCoupledOrchestra`)

`CrossCoupledOrchestra` unites all four engines with `ModalChamber`,
`MasterGlue`, a canonical soft-knee headroom stage above `0.80`, and internal
playable voices (`WassersteinMorphVoice` lead, `HarmonicPadBank`, `KickVoice`,
`BassVoice`, `HatVoice`, `SabraShimmerVoice`) across four proportional musical
sections (`theme`: Choir→Glass, `bloom`: Saw→Bell, `turbulence_fragmentation`:
Bell→Chamber, `drop_reunification`: Organ→Choir).

```mermaid
flowchart LR
  SA["SabraTurbulenceEngine\n(16-shell reduced-order cascade)"] -->|"sabra_to_kuramoto (0.78)\nloosens K(t) on bursts"| KU["KuramotoGrooveEngine\n(5-musician entrainment)"]
  KU -->|"kuramoto_to_sethares (0.85)\ndesync -> target_roughness"| SE["AdaptiveTuningEngine\n(Sethares + ModalChamber)"]
  MC["ModalChamber\n(24 resonant modes)"] -->|"chamber_to_sethares (0.42)\nmodes reshape scale"| SE
  KU -->|"desync + phrase arc"| TM["Bounded tension_memory EMA"]
  SA -->|"burst_intensity"| TM
  TM -->|"tension_to_wasserstein (0.80)\ndrives spectral portamento"| WM["WassersteinMorphVoice\n(1D OT lead)"]
  WM -->|"audio + chamber return"| MC
  MC -->|"prior-hop RMS & flux (causal)"| SA
```

Every cross-coupling gain in `CouplingConfig` is explicitly bounded in `[0, 1]`
and independently toggleable (default `CouplingConfig::full()` vs.
`CouplingConfig::none()`):

| Pathway | Default Weight | Mechanism & Boundedness |
|---|---:|---|
| `sabra_to_kuramoto` | `0.78` | Intermittency bursts and high-shell energy share scale a bounded loosening factor in `[0, 0.95]` on Kuramoto coupling before coordinated drops. |
| `kuramoto_to_sethares` | `0.85` | Ensemble desynchronization (`1 - R`) lifts `AdaptiveTuningEngine::target_roughness` in `[0, 1]`; drop reunification resolves back toward consonance minima. |
| `chamber_to_sethares` | `0.42` | Live `ModalChamber` mode frequencies enter `AdaptiveTuningEngine` with relative weight `chamber_weight`, reshaping interior chromatic cents. |
| `tension_to_wasserstein` | `0.80` | Exponentially smoothed `tension_memory` (combining desync, Sabra burst intensity, and 4-bar phrase arc) steers continuous Wasserstein morph position `t in [0, 1]`. |

## Six-condition matched-seed ablation design

`run_living_math_ablation` (default `16` bars) and
`run_living_math_ablation_with_bars` (`4..=64` bars) render six matched-seed
conditions into fresh subdirectories (each containing `master.wav`,
`living-math-trace.json`, and `manifest.json`) plus an aggregate
`ablation-report.json` recording `waveform_l2_diff_vs_baseline`,
`centroid_delta_hz_vs_baseline`, pairwise `cross_coupled_vs_controls`, and
`SABRA_REDUCED_ORDER_CAVEAT`:

| Condition | Sethares Tuning | Lead Morph Mode | Sabra Cascade | Kuramoto Groove | Cross-Coupling |
|---|---|---|---|---|---|
| `01-baseline` | Off (12-TET) | `LinearCrossfadeControl` | Off | Off (rigid clock, `R = 1`) | None |
| `02-sethares-tuning` | **On** | `LinearCrossfadeControl` | Off | Off | None |
| `03-wasserstein-morph` | Off | **`WassersteinTransport`** | Off | Off | None |
| `04-sabra-turbulence` | Off | `LinearCrossfadeControl` | **On** | Off | None |
| `05-kuramoto-groove` | Off | `LinearCrossfadeControl` | Off | **On** | None |
| `06-cross-coupled-full` | **On** | **`WassersteinTransport`** | **On** | **On** | **All 4 (`full()`)** |

## Wave-2 extended mathematical kernels (`extended_math.rs`, library-only)

Alongside `living_math.rs`, Wave 2 expanded BangerLab's verified mathematical
foundation in
[LIVING_MATHEMATICS_EXTENDED.md](../research/LIVING_MATHEMATICS_EXTENDED.md)
(30 newly verified primary sources: 20 open-access arXiv, 2 open-access
HAL/MDPI, and 8 explicitly flagged paywalled foundational records, with explicit
epistemic tags `[direct-transfer]`, `[reduced-order]`, `[speculative]`, and
`[creative-metaphor]`) and implemented four pure `f64` kernels in
`crates/bangerlab/src/frontier/extended_math.rs` (`#![forbid(unsafe_code)]`,
zero new deps, commit `f3ce080`):

1. **Hyperbolic geometry on the Poincaré unit disk** (`PoincarePoint`,
   `mobius_add`, `poincare_distance`, `poincare_geodesic`): cancellation-free
   `2 * asinh` distance, exact left-Möbius isometries, and constant-speed
   geodesics (`< 1e-12`).
2. **Fisher–Rao simplex information geometry** (`fisher_rao_distance`,
   `fisher_rao_geodesic`): cancellation-free spherical-chord distance
   `4 * atan2(||sqrt(p) - sqrt(q)||, ||sqrt(p) + sqrt(q)||)` and strictly
   positive, unit-sum (`< 1e-14`) great-circle geodesics.
3. **Passive nonlinear Port-Hamiltonian Duffing resonator**
   (`PortHamiltonianResonator`): exact Gonzalez/AVF discrete gradient solved via
   strictly monotone safeguarded Newton–Raphson, achieving `< 1e-12` per-step
   and `< 1e-11` cumulative power-balance error (`H(t+dt) - H(t) = W_in - W_diss`)
   and monotonic passive ringdown.
4. **0D Vietoris–Rips persistent homology & 1D Gray–Scott ring**
   (`persistence_h0_bars`, `persistence_h0_from_distance_matrix`,
   `total_persistence_h0`, `GrayScottRing1D`): exact Kruskal/Union-Find MST
   persistence with `<= 2 * eps` perturbation stability and circular pitch-class
   metric support, plus a CFL-validated (`dt <= max_stable_dt()`) periodic 1D
   reaction–diffusion pulse-splitting ring strictly bounded in `[0, 1]`.

> **Integration boundary**: All four `extended_math.rs` kernels are strictly
> **library-only** research primitives verified by 8 integration suites in
> `crates/bangerlab/tests/extended_math.rs`. They are **not** yet wired into
> `living_math.rs`, `dsp.rs`, or CLI audio synthesizers.

## Verification and invariants

Independently verified on `main` (`ea5d15a`) via `RUSTFLAGS="-D warnings" cargo test --release --locked --offline` (**6/6 passed** in `tests/living_math.rs` and **8/8 passed** in `tests/extended_math.rs`; `0` warnings, `0` `unsafe`, `0` new Cargo dependencies; part of the verified **162/162** workspace suite = 155 Rust release + 7 Python tests). Observed release test timings on `aarch64-linux-android` (8-core Qualcomm `Oryon`, `384.0–4473.6 MHz`, `rustc 1.100.1`, default 8 libtest threads, unpinned, 2 repeats): `living_math` `11.75 s` (Run 1 in full suite) / `20.51 s` harness (`20.58 s` wall, Run 2 standalone under concurrent mobile DVFS load); `extended_math` `0.01 s` (Run 1) / `0.01 s` harness (`0.09 s` wall, Run 2):

| Test Suite | Verified Invariants |
|---|---|
| `sethares_adaptive_tuning_shifts_stretched_intervals_and_preserves_anchors` | Unanchored stretched spectrum adapts pseudo-octave to `2.4 ± 0.05` and shifts interior degrees `> 10c`; `anchor_strength = 1.0` locks unison, fifth, and octave (`< 1e-12`) while adapting non-anchor degrees (`> 8c`); `target_roughness` (`0.0 -> 0.5 -> 0.95`) raises dissonance monotonically; `ModalChamber` coupling shifts scale `> 5c` L1. |
| `wasserstein_morph_phase_continuity_l2_balance_and_centroid_trajectory_vs_linear` | Continuous `0 -> 1` morph sweep stays click-free (`max_sample_derivative < 0.35`); 137-sample split-block render is bit-identical to uninterrupted render; spectral L2 norm and transported mass hold `1.0 ± 1e-11` across all stations (`RMS max/min < 1.25`); diverges from `LinearCrossfadeControl` by `> 40 Hz` log centroid and `> 30 Hz` magnitude centroid; `6,000 Hz` fundamental cleanly prunes above-Nyquist partials. |
| `sabra_turbulence_bounded_inviscid_reference_and_reynolds_separation` | Explicit `SABRA_REDUCED_ORDER_CAVEAT` text verified; inviscid audit `< 1e-11` energy and `< 1e-10` helicity relative error; extreme forcing (`rms = 1000`, `flux = 200`) remains finite and `<= energy_cap` (`25.0`); high `reynolds_drive` (`0.94`) vs low (`0.04`) produces `> 2×` high-shell cascade share and active helicity azimuth travel (`> 0.25`). |
| `kuramoto_groove_coupling_increases_r_preserves_tempo_and_reunifies_on_drop` | Strong coupling (`7.5`) lifts `R` by `> 0.20` over weak (`0.15`, `R > 0.92`); grounded 118 BPM trajectory holds tempo within `< 3 BPM`, dips below `R < 0.72` during `Fragmenting`, reunifies above `R > 0.94` post-drop, and preserves polymetric trigger hierarchy (`hat > kick > shimmer`). |
| `cross_coupled_orchestra_bit_identity_zero_clips_and_ablation_divergence` | Full 48 kHz 8-bar render is bit-identical across runs with `0` clips and all finite samples; `06-cross-coupled-full` diverges from uncoupled 4-engine control (`L2 > 0.008`), and **each of the 4 individual coupling pathways** independently diverges (`L2 > 0.001`); 6-condition ablation confirms baseline invariants (`shift = 0`, `R = 1`, `sabra = 0`) and measurable divergence of every isolated and coupled condition (`L2 > 0.004` vs baseline, `> 0.01` coupled vs every isolated control). |
| `living_math_input_validation_rejects_invalid_configs` | Rejects `NaN`, out-of-range `anchor_strength`, empty/negative spectra, invalid `reynolds_drive`, out-of-range BPM, and out-of-range coupling weights. |
| `tests/extended_math.rs` (8 suites) | Verifies Poincaré axioms/isometry/geodesics, Fisher–Rao axioms/geodesics, Port-Hamiltonian `< 1e-11` conservation/power balance/passivity/cubic hardening, 0D persistence MST/isometry/`<= 2 * eps` stability/pitch-class torus, and Gray–Scott CFL/symmetry-breaking/determinism. |

## Replay commands

Library verification (landed on `main` commits `f3ce080` and `ea5d15a`):

```sh
RUSTFLAGS="-D warnings" cargo test --release --locked --offline --test living_math
RUSTFLAGS="-D warnings" cargo test --release --locked --offline --test extended_math
```

*(Note: Dedicated `bangerlab orchestra` CLI entry points and a full 48 kHz
16–32 bar listening pack + multimodal stereo audition under
`/sdcard/Download/BangerLab/` are scheduled in Wave 2; exact CLI replay recipes
and listening notes will be recorded once the studio audition lands.)*

## Known limitations and architectural review notes

- **Non-blocking code-review notes (`arch-critic`)**:
  1. `WassersteinMorphVoice::refresh_control_block` currently re-invokes
     `wasserstein_morph_1d` every 32-sample control block solely to update
     `last_mass_sum`, even though unit mass conservation is already established
     in `rebuild_plan` when endpoints change (a straightforward CPU optimization
     candidate with zero acoustic change).
  2. When `WassersteinMorphVoice::set_endpoints` reduces `active_count` at a
     section boundary (`theme` → `bloom` → `turbulence_fragmentation` →
     `drop_reunification`), `render_block` iterates only over `0..active_count`,
     so retired partial slots drop immediately at the section change rather than
     ramping smoothly to zero over the 32-sample control block.
- **Listening audition pending**: All 6 ablation conditions and individual
  coupling pathways are verified numerically at 48 kHz (8 bars in tests), but
  the full-length 48 kHz listening pack, multimodal audio review, and human
  A/B preference ratings remain pending the Wave 2 studio audition.
- **Scope boundary**: `CrossCoupledOrchestra` uses compact internal synthesis
  voices rather than driving the 33-voice `render.rs` symbolic-score pipeline,
  and the four Wave-2 `extended_math.rs` kernels remain library-only pending
  Wave 3 audio-engine wiring and $2\times$-oversampled alias audits (especially
  for cubic hardening in `PortHamiltonianResonator`).
