# EMBER-06, EMBER-07 & ECO-01..03 — Multi-Horizon JEPA Stability, Perceptual Evolution Rewards & Persistent Musical Ecology

## Objective

Complete the **Phase 2→3 transition** of *BangerLab Genesis II* inside `crates/bangerlab/src/modular/ember/`, directly addressing the two open negative results from [EMBER-01..05](ember-01.md) and introducing a persistent, history-dependent musical ecology (`--locked --offline`, zero new Cargo dependencies):

1. **`EMBER-06` — Multi-Horizon Predictive Stability (`predictor.rs`, `controller.rs`, `study.rs`)**:
   - Unify `TinyJepaPredictor` (17,152 params) and matched control `DirectMlpPredictor` (13,984 params) on a single leaky-residual forward path (`leak = 0.025`, `alpha = 0.25`, emergency guard `±20.0`, atomic `boundary_hits` telemetry).
   - Sample contiguous trajectory windows (`WindowRef`) and train with exact full `K`-step backpropagation through time (`MultiHorizonCurriculum::k8_default()`: `32 @ K=1`, `48 @ K=4`, `80 @ K=8` = 160 updates), geometric+endpoint weights, bounded-growth penalty `L_growth` (`rms > 3.0`), VICReg `L_var + 0.08 L_cov` computed strictly on independent window starts `z_0`, and optional L2 parameter-anchor regularization (`lambda ||theta - theta_0||^2`) for bounded continual adaptation.
   - Apply `ObsNormalizer::overwrite_action_echo()` on every open-loop rollout step for all observation-space predictors (`LinearArx`, `FrozenFeatures`, `DirectMlp`).
   - Evaluate a common-start **7-arm predictor benchmark (`P0..P6`)** across horizons `H ∈ {1, 5, 8, 20, 50, 100}` on three untouched 48 kHz FinalTest splits: **in-distribution (`L_0` full musical)**, **free-decay (`L_0`, zero unknown future strikes)**, and **zero-shot unseen evolved topology (`L*`)**.
2. **`EMBER-07` — Perceptual Evolution Rewards (`perception.rs`, `evolution.rs`, `study.rs`)**:
   - Instrument pre-guard master peaks, guard hits, guard excess energy, and wet saturation (`HeadroomMetrics`) plus a deterministic streaming `f64` `PerceptualAccumulator` (40 ms window, 10 ms hop) computing five soft-band perceptual rewards: **headroom (`H`)**, **anti-drone breathing contrast (`B`)**, **melody-band preservation (`M`, 200–1200 Hz)**, **stereo structure (`S`)**, and **closed-loop controller smoothness (`C`)**, with silent-wet anti-gaming safeguards.
   - Introduce `RewardProfile::{LegacyV1, PerceptualV2}` (`R_v2 = 0.55 * R_legacy + 0.45 * R_perceptual`), 180-step scouting rollouts with isolated strikes (`0.04s`, `0.85s`) and clean recovery tails, default equal search budget `budget = 20`, and loudness-matched blinded listening copies (`blind_loudness_matched/blind_A..G.wav` + hidden manifest).
3. **Phase 3 (`ECO-01..03`) — Persistent Musical Ecology (`ecology.rs`, `network.rs`, `main.rs`)**:
   - Extend `PartialNetworkCore` with exact per-partial mechanical energy (`local_partial_energies_64()`, halving edge potential so `sum == mechanical_energy()`), `effective_coupling_operator()`, and Frobenius stiffness distance `Delta K = ||K_new - K_old||_F`.
   - Build `EmberEcology` (`ECOLOGY_SCHEMA_VERSION = 1`) separating three explicit memory timescales:
     - **Fast audio/thermal state**: explicit `CarryPolicy::{Reset, ReservoirOnly, Continuous}` with virtual silence decay for `ReservoirOnly`.
     - **Slow relational edge plasticity (`PlasticityState`)**: time-shifted (`0.37s`, `0.73s`, `1.31s`) cosine co-activation of fast-vs-slow energy activity with homeostatic target energy (`beta = 0.20`), bounded step (`eta = 0.025`, `max_step = 0.02`), founder-decay pull (`mu = 0.05`), symmetric nonnegative canonicalization, and joint radial L2 projection strictly within `20%` of the founder topology (`max_founder_l2_rel = 0.20`).
     - **Long-term predictor adaptation (`ECO-03`, `LearnerState`)**: bounded anchor-regularized `TinyJepaPredictor` adaptation (8 updates, `lr = 2e-5`, mixed 50% current / 25% session / 25% founder replay) guarded by automatic rollback if `effective_rank < 8.0` or founder-split validation degrades by `> 10%`.
   - Crash-safe atomic `ecology.json` checkpointing with bit-exact `f64`/`f32` bit-pattern serialization (`snapshot_bits`, `active_*_edges_bits`, exact digest verification on `open`), append-only idempotent `history.jsonl` performance ledger keyed by `performance_id`, lineage `branch`, read-only `compare`, arbitrary BangerLab `Score` JSON ingestion, and the **7-arm controlled musical history study (`E0..E6`)** plus leave-one-out nearest-centroid identity retrieval (`bangerlab modular ember ecology {create, perform, branch, status, compare, study}`).

---

## Verification & Hard Acceptance Gates

Verified via `cargo test --lib --test core_v1_modular --test phase1_adapters --test phase2_ember --test phase3_ecology --locked --offline` (26/26 passing) and `cargo build --release --locked --offline`:

- **`EMBER-06` gradient verification (`tests/phase3_ecology.rs`)**: Analytical multi-step `K`-step BPTT gradients (including `L_pred`, `L_growth`, and `L_var + L_cov` on `z_0`) match central finite differences at both `K = 2` and `K = 5` across `TinyJepaPredictor` and `DirectMlpPredictor`.
- **`EMBER-07` adversarial reward checks (`tests/phase3_ecology.rs`)**: `PerceptualAccumulator` strictly penalizes over-hot/guard-hitting signals, droning constant beds, collapsed/anti-phase stereo, and silent-wet gaming relative to a clean dynamic musical mix.
- **`ECO-01` invariants (`tests/phase3_ecology.rs`)**: `sum(local_partial_energies_64()) == mechanical_energy()` within `< 1e-12`; `EmberEcology` atomic save/open reproduces exact digest bit-for-bit; duplicate `performance_id` calls are strictly idempotent; negative control `E5` (plasticity disabled + reset) matches clean slate `E0` bit-for-bit.
- **Full 48 kHz `EMBER-06/07` study (`/sdcard/Download/BangerLab/ember-06-07-study/`)**:
  - **All 9 hard gates passed** (`all_passed = true`), **zero master guard hits** across all 7 conditions, normalized reservoir energy ledger residual `<= 7.52e-16`, network mechanical energy residual `<= 1.30e-13`.
  - **Bit-identical pause/resume**: `4_jepa_mpc_l0` split at frame `19,333` across `96,000` stereo frames produced `0` sample mismatches (digest `313a6474a29e68b5`).
  - **Nonlinear resonant memory reactivation probe**: `86.8×` nonlinear piano→Orbit reactivation (`0.019108` vs `0.000220` RMS, `0.576 Hz` vs `0.0066 Hz` centroid shift) after direct piano audio decayed to `9.92e-11` (`-200 dB`).

---

## `EMBER-06`: 7-Arm Multi-Horizon Predictor Benchmark (48 kHz FinalTest Splits)

### Multi-Step `K=8` Tiny JEPA Collapse & Latent Diagnostics (`17,152` params, 160 updates)
- **In-distribution (`L_0`)**: `effective_rank = 12.94` (of 32, target `>= 10.0`), `latent_std (min/mean/max) = 0.687 / 0.937 / 1.252`, `latent_persistence_skill = +0.253`, `action_sensitivity = 0.035`, `reconstruction_nmse = 0.184`, **`boundary_hits = 0`**.
- **Unseen evolved topology (`L*`, zero-shot)**: `effective_rank = 11.13` (target `>= 10.0`), `latent_std = 0.639 / 0.859 / 1.244`, `latent_persistence_skill = +0.251`, `action_sensitivity = 0.032`, **`boundary_hits = 0`**.

### Common-Start Open-Loop Rollout Benchmark (`P0..P6`, NMSE and Persistence Skill)

#### 1. In-Distribution Full Musical Split (`L_0`)

| Predictor (Params) | Boundary Hits | TF 1-Step | H=1 NMSE (Skill) | H=5 NMSE (Skill) | H=8 NMSE (Skill) | H=20 NMSE (Skill) | H=50 NMSE (Skill) | H=100 NMSE (Skill) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `persistence` (0) | 0 | 0.1150 | 0.0860 (+0.00) | 0.2653 (+0.00) | 0.4762 (+0.00) | 0.7294 (+0.00) | 1.1522 (+0.00) | 2.1536 (+0.00) |
| `linear_arx` (5,184) | 0 | **0.0686** | **0.0504 (+0.41)** | **0.1438 (+0.46)** | 0.2326 (+0.51) | 0.2647 (+0.64) | 0.3215 (+0.72) | **0.3907 (+0.82)** |
| `frozen_features` (6,208) | 0 | 0.0874 | 0.0669 (+0.22) | 0.2265 (+0.15) | 0.3247 (+0.32) | 0.5051 (+0.31) | 1.4956 (-0.30) | 15.1596 (-6.04) |
| `direct_mlp_1step` (13,984) | 0 | 0.0937 | 0.0641 (+0.26) | 0.1790 (+0.33) | 0.2587 (+0.46) | 0.3035 (+0.58) | 0.3801 (+0.67) | 0.6319 (+0.71) |
| `direct_mlp_kstep` (13,984) | 0 | 0.1026 | 0.0787 (+0.09) | 0.2053 (+0.23) | **0.2192 (+0.54)** | **0.2511 (+0.66)** | **0.3047 (+0.74)** | 0.4325 (+0.80) |
| `tiny_jepa_1step` (17,152) | **1422** | 0.2227 | 0.1801 (-1.09) | 0.8393 (-2.16) | 2.5533 (-4.36) | 27.4812 (-36.68) | 109.4269 (-93.98) | 146.0599 (-66.82) |
| **`tiny_jepa_kstep`** (17,152) | **0** | 0.2292 | 0.2042 (-1.37) | 0.2630 (+0.01) | 0.3314 (+0.30) | 0.4036 (+0.45) | 0.5716 (+0.50) | 1.3261 (+0.38) |

#### 2. Free-Decay Split (`L_0`, Zero Unknown Future Strikes)

| Predictor | Boundary Hits | TF 1-Step | H=5 NMSE (Skill) | H=8 NMSE (Skill) | H=20 NMSE (Skill) | H=50 NMSE (Skill) | H=100 NMSE (Skill) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `persistence` | 0 | **0.0569** | **0.2533 (+0.00)** | 0.3860 (+0.00) | 0.6503 (+0.00) | 0.8263 (+0.00) | **0.9227 (+0.00)** |
| `linear_arx` | 0 | 0.1781 | 0.3831 (-0.51) | 0.4654 (-0.21) | 0.7887 (-0.21) | 1.2581 (-0.52) | 2.8621 (-2.10) |
| `frozen_features` | 0 | 0.1568 | 0.3823 (-0.51) | 0.4814 (-0.25) | 0.9974 (-0.53) | 2.7377 (-2.31) | 26.9731 (-28.23) |
| `direct_mlp_1step` | 0 | 0.0589 | 0.2561 (-0.01) | **0.3093 (+0.20)** | **0.5129 (+0.21)** | **0.8174 (+0.01)** | 1.6290 (-0.77) |
| `direct_mlp_kstep` | 0 | 0.0629 | 0.2839 (-0.12) | 0.3522 (+0.09) | 0.6137 (+0.06) | 0.9610 (-0.16) | 2.2242 (-1.41) |
| `tiny_jepa_1step` | **1451** | 0.2885 | 1.4597 (-4.76) | 3.9290 (-9.18) | 33.1307 (-49.94) | 109.1793 (-131.12) | 136.0680 (-146.47) |
| **`tiny_jepa_kstep`** | **0** | 0.2515 | 0.3435 (-0.36) | 0.3576 (+0.07) | 0.5888 (+0.09) | 1.1258 (-0.36) | 2.3622 (-1.56) |

#### 3. Zero-Shot Unseen Evolved Topology (`L*`)

| Predictor | Boundary Hits | TF 1-Step | H=5 NMSE (Skill) | H=8 NMSE (Skill) | H=20 NMSE (Skill) | H=50 NMSE (Skill) | H=100 NMSE (Skill) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `persistence` | 0 | 0.1083 | **0.2275 (+0.00)** | 0.5366 (+0.00) | 0.9918 (+0.00) | 1.6588 (+0.00) | 3.0258 (+0.00) |
| `linear_arx` | 0 | 0.2949 | 1.0159 (-3.47) | 1.4312 (-1.67) | 2.4048 (-1.42) | 2.8430 (-0.71) | 2.9192 (+0.04) |
| `frozen_features` | 0 | 0.1864 | 0.7413 (-2.26) | 0.9990 (-0.86) | 1.6588 (-0.67) | 4.4431 (-1.68) | 26.7875 (-7.85) |
| `direct_mlp_1step` | 0 | **0.0925** | 0.2632 (-0.16) | 0.4862 (+0.09) | **0.8543 (+0.14)** | **1.4277 (+0.14)** | 2.3207 (+0.23) |
| `direct_mlp_kstep` | 0 | 0.1021 | 0.3097 (-0.36) | **0.4792 (+0.11)** | 0.9727 (+0.02) | 1.6197 (+0.02) | 2.6094 (+0.14) |
| `tiny_jepa_1step` | **1441** | 0.9333 | 1.7986 (-6.91) | 3.9656 (-6.39) | 31.6698 (-30.93) | 111.9682 (-66.50) | 142.9914 (-46.26) |
| **`tiny_jepa_kstep`** | **0** | 0.9290 | 0.9555 (-3.20) | 1.0568 (-0.97) | 1.1951 (-0.20) | 1.5479 (+0.07) | **2.0435 (+0.32)** |

**Scientific takeaway (`EMBER-06`)**:
- Multi-step `K=8` BPTT + leaky-residual rollouts + `L_growth` completely eliminated the catastrophic open-loop explosion of 1-step JEPA: `boundary_hits` dropped from **`1422 / 1451 / 1441` → `0 / 0 / 0`**, in-distribution `H=20..100` open-loop NMSE fell **`68×–191×`** (`27.48 → 0.404`, `109.43 → 0.572`, `146.06 → 1.326`), flipping skill from `-66.8` to **`+0.38..+0.50`** while keeping `effective_rank = 12.94` (`11.13` unseen).
- On free-decay `L_0`, `tiny_jepa_kstep` outperforms `linear_arx` and `frozen_features` at `H=5..50` and matches `direct_mlp_kstep`.
- On **unseen evolved topology `L*`**, `tiny_jepa_kstep` achieves the **lowest `H=100` open-loop error of all 7 predictors (`2.044`, skill `+0.32`)**, outperforming `linear_arx` (`2.919`), `direct_mlp_1step` (`2.321`), and `direct_mlp_kstep` (`2.609`).
- **Preserved negative/nuanced result**: On in-distribution `L_0`, direct observation-space predictors (`linear_arx` and `direct_mlp_kstep`) still achieve lower raw decoded observation-space NMSE than `tiny_jepa_kstep`, and `tiny_jepa_kstep` still carries higher `H=1` reconstruction floor through its detached linear probe (`0.204` in-dist, `0.992` unseen `L*`).

---

## `EMBER-07`: Perceptual Evaluation & Equal-Budget Evolution (`budget = 20`)

All 7 conditions rendered at 48 kHz (`16 s`, `seed = 1729`, shared excitation digest `03d252cb205d241b`, `reward_profile = perceptual-v2`) into `/sdcard/Download/BangerLab/ember-06-07-study/` plus loudness-matched blinded copies in `blind_loudness_matched/`:

| Condition | Pre-Guard Peak | Guard Hits | Wet Sat % | Centroid (Hz) | Side/Mid | `H` | `B` | `M` | `S` | `C` | Perceptual Agg | Mean ΔAction |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `1_independent` | 0.7060 | **0** | 0.000% | 265.7 | 0.235 | 1.000 | 0.606 | 0.220 | 1.000 | — | 0.655 | 0.0000 |
| `2_coupled_l0` | 0.5415 | **0** | 0.000% | 298.5 | 0.163 | 1.000 | 0.761 | 0.954 | 0.996 | — | **0.915** | 0.0000 |
| `3_thermodynamic_l0` | 0.5485 | **0** | 0.000% | 335.0 | 0.209 | 1.000 | 0.781 | 0.121 | 1.000 | — | 0.677 | 0.0000 |
| `4_jepa_mpc_l0` | 0.7639 | **0** | 0.000% | 385.8 | 0.144 | 1.000 | 0.811 | 0.000 | 0.990 | **0.768** | 0.667 | 0.0309 |
| `4b_direct_mlp_l0` | 0.8873 | **0** | 0.006% | 395.3 | 0.381 | 0.999 | 0.792 | 0.000 | 1.000 | 0.243 | 0.584 | 0.1379 |
| `5_evolved_lstar` (`evo-cand-015`) | 0.8978 | **0** | 0.139% | 256.2 | 0.093 | 0.992 | 0.636 | 0.000 | 0.856 | **0.791** | 0.604 | 0.0267 |
| `5b_random_lrand` (`rnd-cand-001`) | 0.7416 | **0** | 0.000% | 314.6 | 0.138 | 1.000 | 0.563 | 0.000 | 0.982 | 0.755 | 0.601 | 0.0319 |

**Key findings & honest caveats (`EMBER-07`)**:
- **Over-hot droning eliminated**: In [EMBER-01..05](ember-01.md), `5b_random_lrand` slammed into the `0.960` ceiling with a heavy mono-like drone. Under `perceptual-v2`, **every condition (`1..5b`) has `0` guard hits** and clean headroom (`H = 0.992..1.000`).
- **Closed-loop controller smoothness (`C`) cleanly separates JEPA from DirectMLP**: `4_jepa_mpc_l0` achieves `C = 0.768` (`mpcDelta = 0.0309`, `AGG = 0.667`) vs `4b_direct_mlp_l0` `C = 0.243` (`mpcDelta = 0.1379`, `AGG = 0.584`).
- **Equal-budget evolution vs random (`budget = 20`, nuance preserved)**: Both searches occupied `10` MAP-Elites cells. On the 12 kHz scouting scalar, random winner `rnd-cand-001` (`score = 0.6403`, `perc = 0.977`, `LP = 0.652`, 57 partial edges) still slightly edged evolved winner `evo-cand-015` (`score = 0.6196`, `perc = 0.966`, `LP = 0.527`, 97 partial edges); on the full 48 kHz MPC render, `5_evolved_lstar` slightly edged `5b_random_lrand` (`AGG = 0.604` vs `0.601`, `B = 0.636` vs `0.563`, `C = 0.791` vs `0.755`).
- **Melody-band calibration note**: During scouting (`12 kHz`, unboosted wet mix), `M = 1.000` (`melody_wet_dry_ratio = -6.4` to `-7.0 dB`), whereas on the full 48 kHz MPC renders (`4..5b`), the higher MPC wet send pushed `melody_wet_dry_ratio` to `+8.4..+11.7 dB` (`M ≈ 0.000`). Aligning the scouting wet gain with the full MPC render gain is an immediate follow-up calibration improvement.

---

## `ECO-01..03`: Persistent Musical Ecology — 7-Arm Controlled History Study

Rendered at 48 kHz into `/sdcard/Download/BangerLab/eco-01-history-study/`:
- **Conditioning**: Three 10 s RMS-matched sessions of **History A** (sparse/sustained Nocturne + Afterhours phrases) vs **History C** (dense/percussive Kinetic + Slingshot phrases), with identical total excitation energy.
- **Unseen Probe B**: 16 s 48 kHz unseen piano + Orbit probe (`probe_digest = 9b170ae5dd874246`).

| Arm | Description | Founder L2 | `Delta K` vs `E0` | Audio Diff vs `E0` (RMS) | Wet Diff vs `E0` (RMS) | Centroid (Hz) | Peak | Clip | Sample Mismatches vs `E0` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`E0`** | Clean slate (no history, fast state reset) | 0.0000 | 0.0 | 0.00000 | 0.00000 | 319.2 | 0.5402 | 0 | 0 |
| **`E1`** | History A (Nocturne/Afterhours) + plasticity, **fast state RESET** | 0.0180 | 1,415.8 | 0.00487 | 0.00487 | 320.5 | 0.5402 | 0 | 765,514 |
| **`E2`** | History C (Kinetic/Slingshot) + plasticity, **fast state RESET** | 0.0129 | 1,521.7 | 0.00362 | 0.00362 | 320.7 | 0.5402 | 0 | 765,515 |
| **`E3`** | Matched-norm shuffled deltas of `E1` (reset, 3-perm mean) | 0.0180 | 1,444.9 | 0.00458 | 0.00458 | 320.4 | 0.5402 | 0 | 765,543 |
| **`E4`** | Matched-norm shuffled deltas of `E2` (reset, 3-perm mean) | 0.0129 | 1,309.6 | 0.00475 | 0.00475 | 320.6 | 0.5402 | 0 | 765,510 |
| **`E5`** | **Negative control**: History A, plasticity **DISABLED** + reset | 0.0000 | **0.0** | **0.00000** | **0.00000** | **319.2** | **0.5402** | 0 | **0 (bit-identical)** |
| **`E6`** | **Thermal carryover control**: History A, plasticity OFF, 1.5 s gap | 0.0000 | 0.0 | 0.00857 | 0.00857 | 322.2 | 0.5555 | 0 | 765,599 |

### Key Ecology Study Metrics (`eco_report.json`)
- **Negative control (`E5 == E0`)**: **`bit_for_bit = true`** (`0` mismatches out of `768,000` stereo frames) — proving zero leaked mutable state when plasticity is off and fast state is reset.
- **History A vs History C divergence after total fast-state reset (`E1` vs `E2`)**:
  - Effective coupling operator distance: **`Delta K = 1,838.1`**.
  - Unseen Probe B waveform difference: **`0.00520` RMS** (`100%` localized to the wet coupled operator: `wet_diff = 0.00520` RMS).
  - Shuffled equal-displacement controls differ from learned structures: `E3 vs E1 = 0.00462` RMS, `E4 vs E2 = 0.00458` RMS.
- **Leave-one-out nearest-centroid identity retrieval** (3 independent A-ecologies vs 3 independent C-ecologies across 2 unseen probe phrases):
  - **Held-out accuracy**: **`66.7%`** vs **`16.7%`** shuffled-label baseline (`a_vs_c_centroid_distance = 2.35`).
- **`ECO-03` bounded anchor-regularized JEPA adaptation**:
  - **`ACCEPTED`** (`r_eff = 13.16 >= 8.0`, `founder_tf1 = 0.1820 <= limit 0.2002`).

### Three-Tier Scientific Claim Assessment
1. **Physical memory** (*does musical history persistently alter the resonator coupling operator after total fast-state reset?*): **Confirmed.** `E5 == E0` bit-for-bit, while `E1` and `E2` diverge by `Delta K = 1,838.1` within `<= 1.8%` founder L2 radius.
2. **Functional memory** (*does that structural change produce distinguishable responses on unseen Probe B beyond equal-norm random shuffles?*): **Confirmed.** `E1` vs `E2` differs by `0.00520` RMS on unseen Probe B, diverges from matched-norm shuffles (`0.00462` / `0.00458` RMS), and achieves `66.7%` vs `16.7%` held-out identity retrieval.
3. **Human-audible musical identity** (*can a human listener immediately identify an ecology's history on a single A/B pass?*): **Subtle / not yet strongly audible over 3 short sessions.** Because plasticity is conservatively bounded (`max_step = 0.02`, reaching `1.3%–1.8%` founder L2 after three 10 s sessions), `E1` and `E2` sound very close on a single A/B listen. Reaching unmistakable human-audible timbral personality will require longer multi-track ecologies (accumulating toward the `20%` founder cap) and/or stronger selective edge specialization.

---

## Multimodal Listening Observations (Separate from Measurements)

Reviewed via multimodal audio input across stereo 192 kbps MP3 masters in `/sdcard/Download/BangerLab/ember-06-07-study/` and `/sdcard/Download/BangerLab/eco-01-history-study/`:

### `EMBER-06 / EMBER-07` (`ember-06-07-study/`)
- **`4_jepa_mpc_l0.mp3`**: Clean, shimmering cathedral-like modal halo around both piano chords and Orbit phrases, unhurried transitions, zero clipping or harshness.
- **`5_evolved_lstar.mp3`**: Deeper, warmer bell-like sympathetic resonance with clear phrase breathing and slightly fuller lower-mid warmth than `4_jepa_mpc_l0.mp3`.
- **`5b_random_lrand.mp3`**: Dramatically cleaner than the over-hot, droning v2 random winner (`EMBER-01..05`)—now bright, crystalline, and glass-bell-like with a sharper upper-harmonic sparkle on the `0:08–0:10` piano chords and zero clipping.

### `ECO-01` (`eco-01-history-study/`)
- **`E0_clean_slate.mp3`**: Balanced Concert Grand chords and crisp Orbit arpeggios with a clear breathing gap around `0:07–0:08` and smooth modal decay to silence (`0:15–0:16`).
- **`E1_history_A_reset.mp3` & `E2_history_C_reset.mp3`**: Both render cleanly with zero artifacts and lush sympathetic resonance; on a single A/B pass, the `~0.0052` RMS structural difference after three 10 s conditioning sessions is subtle to human ears.
- **`E6_carryover_A.mp3`**: Faintly warmer onset right at `0:00–0:01` from carried-over reservoir energy after the 1.5 s virtual silence gap, then tracks closely with clean dynamics through the rest of the 16 s probe.

---

## Replay Commands

```bash
# EMBER-06 & EMBER-07 full 48 kHz controlled study (K=8 JEPA, perceptual-v2, budget=20)
target/release/bangerlab modular ember study \
  --out /sdcard/Download/BangerLab/ember-06-07-study \
  --rate 48000 --seconds 16 --seed 1729 \
  --predictor-horizon 8 --reward-profile perceptual-v2 --budget 20

# ECO-01..03 full 48 kHz 7-arm controlled musical history study
target/release/bangerlab modular ember ecology study \
  --out /sdcard/Download/BangerLab/eco-01-history-study \
  --rate 48000 --seconds 16 --conditioning-seconds 10 --seed 1729

# Interactive persistent ecology workflow
target/release/bangerlab modular ember ecology create --dir /sdcard/Download/BangerLab/my-eco --name "Nocturne-01" --seed 1729
target/release/bangerlab modular ember ecology perform --dir /sdcard/Download/BangerLab/my-eco --score score.json --carry reset --adapt-learner
target/release/bangerlab modular ember ecology branch --src /sdcard/Download/BangerLab/my-eco --dst /sdcard/Download/BangerLab/my-eco-b --name "Branch-B"
target/release/bangerlab modular ember ecology compare --a /sdcard/Download/BangerLab/my-eco --b /sdcard/Download/BangerLab/my-eco-b --score probe.json --out /sdcard/Download/BangerLab/eco-cmp
```
