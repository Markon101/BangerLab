# EMBER-01..05 — Project Ember: Thermodynamic Reservoirs, 64-Partial Network, Tiny JEPA Predictor & Evolutionary Topology Study

## Objective

Implement **Phase 2 (Project Ember)** of *BangerLab Genesis II* inside `crates/bangerlab/src/modular/ember/`, keeping three independently testable, replaceable, and bit-exact checkpointable layers with zero new Cargo dependencies (`--locked --offline` clean on Termux):

1. **Physical sound-producing system (`reservoir.rs`, `network.rs`)**:
   - **EMBER-01 (`ember.reservoir`)**: 16 coupled thermodynamic energy reservoirs integrated in `f64` via exact 6-stage symmetric Strang splitting (`Injection(h/2) → Dissipation(h/2, exp_m1) → Exchange ascending(h/2) → Exchange descending(h/2) → Dissipation(h/2) → Injection(h/2)`), Kahan-compensated `EnergyLedger`, normalized activations `a_i = E_i / (E_i + E_ref)`, normalized Shannon entropy `H`, and an absolute-frame `100 Hz` control clock (`480` frames @ `48 kHz`, independent of `MODULAR_BLOCK = 128`). Keeps reservoir energy strictly distinct from acoustic energy.
   - **EMBER-02 (`ember.partial_network`)**: 64-partial graph-Laplacian coupled resonator network (`q'' + D q' + (Omega^2 + kappa L_bar) q = B u`) integrated via second-order unconditionally linearly stable **implicit midpoint** with a heap-stored skyline-accelerated exact `Cholesky64` factorization, prewarped natural frequencies (`(2/h) tan(h w / 2)`), Gershgorin frequency cap (`<= 0.30 * fs`), exact discrete mechanical energy identity `E_{n+1} - E_n = h v_m^T f_m - h v_m^T D v_m`, and energy-non-manufacturing cosine-crossfaded topology transitions (`W_topology = 0.5 q^T (K_new - K_old) q`).
2. **Predictive learning & decision control (`predictor.rs`, `controller.rs`)**:
   - **EMBER-03**: Calibration-fitted `f64` Welford `ObsNormalizer` (`ln_1p` on nonnegative energy channels, `1e-4` std floor, ±5 clamp, frozen before comparisons), `DynamicsPredictor` trait, four fair observation-space baselines (`Persistence`, `LinearArx` 5,184p, `FrozenFeatures` 6,208p, `DirectMlp` 13,984p), and `TinyJepaPredictor` (**17,152** trainable `f32` params: `64→96→32` online + EMA target encoder, `48→96→32` residual action-conditioned latent predictor, `L = L_pred + 1.0 L_var + 0.08 L_cov` VICReg anti-collapse loss, AdamW, detached calibration ridge readout probe, and exact 32×32 Jacobi eigensolver for effective rank).
   - **Controller (`controller.rs`)**: Independent bounded discrete MPC policy evaluating 13 candidate action perturbations over a 5-step horizon with smoothness penalty and physical safety slew limiter, driving both `TinyJepa` (Conditions 4, 5, 5b) and `DirectMlp` (diagnostic Control 4b) through the exact same interface and target arc.
3. **Evolutionary topology search & controlled musical study (`evolution.rs`, `study.rs`)**:
   - **EMBER-04**: `EmberGenome` with canonicalized symmetric nonnegative edges (`<= 48` reservoir edges / deg `<= 6`, `<= 192` partial edges / deg `<= 8`), normalized Laplacian `L_bar = L / max(d_max, eps)`, 8 musical founder families, `RewardVector` strictly outside hard physical gates, counterfactual learning progress `R_LP = (L_before - L_after) / (L_before + eps)` + action-shuffled `R_specific = R_LP_real - R_LP_shuffled`, 8×8×8 MAP-Elites discovery archive, and an equal-budget random-topology control scored against the same frozen reference novelty archive.
   - **EMBER-05 (`bangerlab modular ember study`)**: Shared deterministic `voice.concert_grand` + `voice.orbit` excitation bus (`16 s`, `48 kHz` stereo float32) and fixed studio room FX (`TrackHpf → HallReverb → MasterGlue`) across all 7 conditions (`1`, `2`, `3`, `4`, `4b`, `5`, `5b`), plus an isolated superposition-subtraction **Resonant Memory Reactivation Probe** testing whether an earlier piano strike alters a later identical Orbit note after direct piano sound has decayed away.

Catalog expanded from 67 to **69** self-describing modules (`ember.reservoir`, `ember.partial_network`).

## Verification & Hard Acceptance Gates

Verified via `cargo test --lib --test core_v1_modular --test phase1_adapters --test phase2_ember --locked --offline` (23/23 passing) and full 48 kHz study run into `/sdcard/Download/BangerLab/ember-01-study-v2/`:

- **Physical & numerical invariants**:
  - Undriven/undamped reservoir conservation residual `< 1e-12` over 2,000 steps; all 7 study conditions closed reservoir energy ledger within `<= 4.3e-14` with zero negative energy.
  - Undamped implicit midpoint mechanical energy drift `< 1e-11` over 1,000 samples; driven/damped discrete energy residual `< 1e-10`; topology transition never manufactures energy.
  - Analytical JEPA + VICReg (`L_pred + L_var + L_cov`) gradients verified against central finite differences across all 4 weight matrices and biases (`< 3e-3` in `f32`).
- **Bit-exact pause/resume**:
  - `PersistentWorld` pause/resume of `ember.reservoir` + `ember.partial_network` at non-block-aligned frame `1,337` matches uninterrupted run bit-for-bit (`0` mismatches, exact `state_digest`).
  - Full `EmberEngine` + `TinyJepaPredictor` + `ObsNormalizer` + `EmberMpcController` pause/resume on Condition `4_jepa_mpc_l0` across `96,000` stereo frames split at frame `19,333` matched bit-for-bit (`0` sample mismatches, digest `30aabb7d2516269d`).
- **All 9 hard study acceptance gates passed**: finite samples, zero negative energy, zero unaccounted energy, zero clipping in all 7 masters, exact shared excitation identity (`03d252cb205d241b`), bit-identical pause/resume, identical search budgets (`14 == 14`), valid `Cholesky64` factorizations.

## Resonant Memory Reactivation Probe (48 kHz)

Isolated counterfactual triple (`Y_both = render(piano + orbit)`, `Y_piano = render(piano)`, `Y_orbit = render(orbit)`), evaluating `R = Y_both - Y_piano - Y_orbit` during the Orbit note window (`3.20s–4.40s`) so linear piano/reverb tails cancel completely:

| Metric | Independent Control (`kappa = 0`, no feedback) | Coupled + Thermodynamic (`L*`) | Ratio |
|---|---:|---:|---:|
| Direct piano residual RMS before Orbit (`2.95–3.18s`) | `9.92e-11` (`-200 dB`) | `9.92e-11` (`-200 dB`) | — |
| Nonlinear memory reactivation RMS (`3.20–4.40s`) | `0.000220` | **`0.011262`** | **`51.2×`** |
| Reactivated Orbit centroid shift (Hz) | `0.0066` | **`0.7302`** | **`111.1×`** |

Even after direct piano audio has decayed to `-200 dB`, the stored multi-second reservoir memory measurably alters the identical later Orbit note.

## Predictor Benchmark (Untouched Final-Test 48 kHz Splits)

### Tiny JEPA Representation & Latent Diagnostics (`17,152` trainable params, 160 updates)
- **In-distribution (`L_0`)**: `effective_rank = 14.82` (of 32), `latent_std (min/mean/max) = 0.770 / 1.029 / 1.500`, `action_sensitivity = 0.258`, `reconstruction_nmse = 0.1579`, **`latent_persistence_skill = +0.430`**.
- **Unseen evolved topology (`L*`, zero-shot)**: `effective_rank = 12.96`, `latent_std = 0.654 / 1.002 / 1.330`, `action_sensitivity = 0.238`, **`latent_persistence_skill = +0.377`**.

### Common Observation-Space Multi-Horizon Comparison (Negative Result Preserved)

| Predictor (Params) | Split | TF 1-Step NMSE | H=1 NMSE (Skill) | H=5 NMSE (Skill) | H=20 NMSE (Skill) | H=100 NMSE (Skill) |
|---|---|---:|---:|---:|---:|---:|
| `persistence` (0) | `L_0` | 0.1150 | 0.1164 (+0.000) | 0.2239 (+0.000) | 0.7776 (+0.000) | 2.2279 (+0.000) |
| `linear_arx` (5,184) | `L_0` | **0.0686** | 0.0650 (+0.441) | **0.1404 (+0.373)** | **0.3553 (+0.543)** | **0.4797 (+0.785)** |
| `frozen_features` (6,208) | `L_0` | 0.0874 | 0.0816 (+0.299) | 0.2088 (+0.068) | 0.6197 (+0.203) | 4.4284 (-0.988) |
| `direct_mlp` (13,984) | `L_0` | 0.0765 | **0.0647 (+0.444)** | 0.1613 (+0.279) | 0.5362 (+0.310) | 6.5741 (-1.951) |
| `tiny_jepa` (17,152) | `L_0` | 0.2189 | 0.2223 (-0.910) | 0.7262 (-2.243) | 11.5737 (-13.884) | 31.2389 (-13.022) |
| `persistence` (0) | `L*` (unseen) | 0.1208 | 0.1184 (+0.000) | **0.2721 (+0.000)** | **0.9286 (+0.000)** | **2.7464 (+0.000)** |
| `direct_mlp` (13,984) | `L*` (unseen) | **0.1138** | **0.0802 (+0.322)** | 0.3664 (-0.347) | 1.8713 (-1.015) | 13.0472 (-3.751) |
| `tiny_jepa` (17,152) | `L*` (unseen) | 0.7798 | 0.7396 (-5.248) | 1.3268 (-3.876) | 13.4451 (-13.479) | 27.8396 (-9.137) |

**Scientific takeaway**: While 1-step VICReg JEPA builds a genuinely non-collapsed, action-sensitive latent representation that transfers zero-shot in latent space (`+37.7%` latent persistence skill on unseen `L*`, `r_eff = 12.96`) and yields calmer MPC control steps (`dAct = 0.082` vs `DirectMlp` `0.216`), decoding 1-step-trained open-loop latent rollouts back into raw observation space via a detached linear probe accumulates drift at horizons 5–100 and trails `LinearArx` in-distribution and `DirectMlp` at 1-step. Multi-step rollout loss (`k`-step latent unrolling) is a clear next-phase research priority.

## Seven-Condition Audition Study (`/sdcard/Download/BangerLab/ember-01-study-v2/`)

All 7 conditions share the identical 16-second 48 kHz float32 excitation bus (`seed = 1729`, `digest = 03d252cb205d241b`) and fixed stereo FX chain (`TrackHpf → HallReverb → MasterGlue`):

| Condition | Topology / Controller | Edges | Peak | RMS (L / R) | Centroid (Hz) | BW (Hz) | Stereo Corr | Side/Mid | Max Res E | Ledger Res | Mean ΔAction |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **1** | `1_independent` (`kappa=0`, off, off) | 0 | 0.7060 | 0.1176 / 0.0929 | 265.7 | 130.2 | 0.920 | 0.235 | 4.046 | `4.3e-14` | 0.000 |
| **2** | `2_coupled_l0` (`L_0`, off, off) | 100 | 0.5415 | 0.0843 / 0.0769 | 298.5 | 161.5 | 0.952 | 0.163 | 2.733 | `-7.1e-15` | 0.000 |
| **3** | `3_thermodynamic_l0` (`L_0`, feedback, off) | 100 | 0.5485 | 0.0984 / 0.0975 | 335.0 | 178.6 | 0.916 | 0.209 | 2.603 | `-3.6e-14` | 0.000 |
| **4** | `4_jepa_mpc_l0` (`L_0`, feedback, Tiny JEPA MPC) | 100 | 0.7692 | 0.1585 / 0.1581 | 386.5 | 186.5 | 0.959 | 0.145 | 3.133 | `-7.1e-15` | 0.082 |
| **4b** | `4b_direct_mlp_l0` (`L_0`, feedback, Direct MLP MPC) | 100 | 0.7921 | 0.1368 / 0.1547 | 348.9 | 178.2 | 0.755 | 0.378 | 1.991 | `7.1e-15` | 0.216 |
| **5** | `5_evolved_lstar` (`L*`, feedback, Tiny JEPA MPC) | 84 | 0.8449 | 0.1623 / 0.1432 | 304.3 | 162.8 | 0.958 | 0.160 | 2.787 | `-1.4e-14` | 0.086 |
| **5b** | `5b_random_lrand` (`L_rand`, feedback, Tiny JEPA MPC) | 60 | 0.9600 | 0.2763 / 0.2698 | 332.0 | 131.8 | 0.983 | 0.093 | 4.101 | `-1.4e-14` | 0.076 |

### Evolution vs Matched-Budget Random-Topology Control (`budget = 14`, Negative Proxy Result Preserved)
- **Evolutionary search**: 14 evaluated / 14 accepted / 0 rejected, 9 archive cells occupied, winner `evo-cand-007` (`score = 0.3463`, `LP = +0.666`, `ctrl = 0.082`, `rec = 0.286`).
- **Random-topology control**: 14 evaluated / 14 accepted / 0 rejected, 10 archive cells occupied, winner `rnd-cand-004` (`score = 0.3650`, `LP = +0.765`, `ctrl = 0.062`, `rec = 0.235`).
- At small budget `14`, the random control slightly edged out evolution on the scalar proxy (`+0.0187`), whereas multimodal listening below revealed that `L_rand` ran excessively hot and over-resonant compared to `L_0` and `L*`.

## Multimodal Listening Observations (Separate from Measurements)

Reviewed via multimodal audio input across all seven 192 kbps stereo MP3 masters in `/sdcard/Download/BangerLab/ember-01-study-v2/` (following an initial `ember-01-study` pass that diagnosed under-scaled partial forcing and led to the dimensionally matched `B_i ~ omega_i` v2 render):

- **`1_independent.mp3`**: Warm, clean Concert Grand chords over an uncoupled low-focused sympathetic drone; the Orbit arpeggio sits dry and self-contained with narrow upper shimmer.
- **`2_coupled_l0.mp3`**: Noticeably cleaner and more luminous—graph-Laplacian coupling distributes struck energy into a smooth, crystalline modal halo, especially audible on the brighter second-section piano chords (`0:08–0:10`).
- **`3_thermodynamic_l0.mp3`**: Organic breathing and stereo opening around the Orbit phrases (`0:03.5` and `0:11.5`) as the reservoir memory from the earlier piano strikes blooms subtly behind the melody.
- **`4_jepa_mpc_l0.mp3`**: Most musically cohesive and spacious take of the set—vivid, glowing upper harmonic halo around both piano and Orbit with smooth, unhurried transitions and clean headroom (`peak = 0.769`).
- **`4b_direct_mlp_l0.mp3`**: Distinctly wider and jumpier stereo behavior (`corr = 0.755`, `S/M = 0.378`) with audible restless panning/timbre shifts matching its larger MPC action jumps (`dAct = 0.216`).
- **`5_evolved_lstar.mp3`**: Warmer, woody/bell-like resonant voice with a rich lingering tail between phrases and well-controlled dynamics (`peak = 0.845`).
- **`5b_random_lrand.mp3`**: Despite its higher scalar proxy score, sounds noticeably over-hot and overly resonant (`peak = 0.960`, narrow mono-like `corr = 0.983`), with a heavy organ-like sympathetic drone crowding the Orbit melody.

## Replay Command

```bash
target/release/bangerlab modular ember study \
  --out /sdcard/Download/BangerLab/ember-01-study-v2 \
  --rate 48000 --seconds 16 --seed 1729 --budget 14
```
