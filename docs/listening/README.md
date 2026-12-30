# BangerLab Listening Catalogs

This directory holds BangerLab's dedicated **multimodal listening catalogs**—structured,
ear-first audition records that pair reproducible CLI recipes and verified export
manifests with detailed, timestamped musical descriptions, multi-critic score
breakdowns, inter-rater agreement statistics, and creative next steps.

For controlled feature ablations, regression studies, and technical verification
reports, see the [experiment index](../experiments/README.md),
[current state](../CURRENT_STATE.md), and the
[experiment protocol](../EXPERIMENT_PROTOCOL.md).

---

## Methodological Separation & Epistemic Rules

1. **Listening judgments are strictly separate from signal metrics.** Every catalog
   reports subjective multimodal listening scores and musical observations in
   sections kept strictly distinct from objective signal telemetry
   (`bangerlab oracle evaluate`, `scripts/verify-bundle.py`, loudness/peak/centroid
   readouts, and SHA-256 digests). Passing technical checks never inflates a
   listening score, and subjective praise never substitutes for finite/zero-clip
   verification.
2. **Ear-first, blind critic independence.** Critics audition loudness-matched
   stereo exports directly via multimodal audio input **without** reading batch
   metadata, `oracle` metrics, MIDI, score JSON, or other critics' ratings. When
   two or more independent critics grade the same set, listening orders are
   counterbalanced (e.g. reversed vs. forward) and full inter-rater agreement
   metrics (Pearson `r`, Spearman `rho`, mean absolute difference `MAD`, signed
   drift, and largest disagreements) are reported openly rather than hidden behind
   a single aggregate.
3. **Human listening preference remains open.** Multimodal model critics are
   repeatable audition instruments useful for surfacing mix congestion, upper-mid
   fatigue, pacing habits, and comparative creative direction—they are **not** a
   substitute for independent human listeners.
4. **Audio stays outside Git.** Lossless 24-bit FLAC masters (`Listening/`),
   160 kb/s stereo review MP3s (`Review_MP3/`), raw stems, critic JSON logs, and
   score-compiler scripts live under `$BANGERLAB_STUDY_DIR` (default
   `/sdcard/Download/BangerLab/` on Termux) with SHA-256 verification manifests
   (`checksums.sha256`). Only reproducible documentation and curated catalogs live
   in Git.

---

## 5-Dimension Multimodal Listening Rubric

Every cataloged track is scored independently on five musical dimensions from
`0.0` to `10.0`. The **composite score** is the exact unweighted arithmetic mean
of the five dimensions (rounded to 2 decimal places).

| Dimension | Key | What the critic evaluates by ear |
|---|---|---|
| **Timbre & Sound Design** | `timbre` | Tone quality, harmonic richness, physical/electronic believability, absence of harsh digital buzz or ear fatigue |
| **Melody, Harmony & Contour** | `melody_harmony` | Memorable motifs, voice-leading, harmonic progression, registral contrast, contour articulation |
| **Rhythm, Groove & Pacing** | `groove_pacing` | Pocket, rhythmic elasticity, sectional arcs, tension/release timing, transitions, intro/climax/outro balance |
| **Space, Mix & Balance** | `space_mix` | Stereo staging, front-to-back depth, frequency separation, low-end anchor, dynamic headroom, clarity at peaks |
| **Originality & Musical Surprise** | `originality` | Sonic distinctiveness, audacious synthesis or structural turns, freedom from generic template clichés |

### Calibration & Letter-Grade Scale

Critics calibrate across the full scale rather than clustering every take in the
`9s`: **`6s`** for flawed or awkward experiments, **`7s`** for solid takes with
clear caveats, **`8s`** for genuinely strong musical pieces, and **`9.0+`** only
for true standouts.

| Grade | Composite Range | Interpretation |
|---|---|---|
| **S** | `>= 9.00` | Reference-grade standout across craft, mix, and musical impact |
| **A+** | `8.60 – 8.99` | Exceptional musical payoff with only minor polish or length caveats |
| **A** | `8.20 – 8.59` | Strong, cohesive musical piece with clear identity and minor trade-offs |
| **A-** | `7.80 – 8.19` | Compelling take with noticeable mix, pacing, or originality constraints |
| **B+** | `7.40 – 7.79` | Solid musical concept held back by specific structural or timbral seams |
| **B** | `7.00 – 7.39` | Interesting prototype or study with clear craft/mix limitations |
| **B-** | `6.50 – 6.99` | Uneven realization; promising moments offset by pacing or tonal flaws |
| **C+** | `6.00 – 6.49` | Rough experimental sketch with significant timbral or structural friction |
| **C** | `5.50 – 5.99` | Raw technical demonstration; harsh or rigid listening experience |
| **D** | `< 5.50` | Fatiguing or broken musical presentation despite technical validity |

---

## Catalog Index

| Date | Catalog | Tracks | Protocol | Highlights (Consensus) | Study Archive |
|---|---|---|---|---|---|
| 2026-12-30 | [Wild Musical Combos](2026-12-30-wild-combos.md) | 12 | Dual independent ear-first multimodal critics (counterbalanced order; MP3 + lossless FLAC spot-checks), strictly separated from `12/12` `oracle` PASS telemetry | `#1` `02_velvet-subzero-nocturne` (`8.85 A+`), `#2` `05_afterglow-prism-scatter` (`8.73 A+`), `#3` `09_kinetic-glides-scatter-voltage` (`8.69 A+`) … `#12` `12_living-math-orchestra-wild` (`5.83 C`); `r = 0.7328`, `rho = 0.5245`, `MAD = 0.66`. Human preference open. | `/sdcard/Download/BangerLab/2026-12-30_wild-combos/` (`31/31` SHA-256 verified) |
