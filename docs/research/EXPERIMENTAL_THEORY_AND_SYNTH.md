# Experimental Music Theory, Tuning, Rhythm, and Synthesis: Open-Paper Survey & BangerLab Transfer Guide

Research survey, 2026-12-29. Extends [Prior Art](PRIOR_ART.md),
[Harmonic Tension](HARMONIC_TENSION.md),
[Emergent Composition](EMERGENT_COMPOSITION.md), and
[Frontier Mathematical Synthesis](mathematical_synthesis/README.md) without
repeating their derivations. Companion focus: sensory dissonance, microtonal
lattices, stochastic/sieve composition, rhythmic entrainment, and
energy-guaranteed or alias-free audio synthesis mapped onto BangerLab's native
Rust engine (`crates/bangerlab/src/`).

> **Verification & epistemic policy.** Every URL, arXiv identifier, DOI,
> title, author list, and publication year in Section 2 was checked against
> live search records on 2026-12-29. Access scope is marked explicitly:
> **17 arXiv preprints**, **5 full open PDFs** (MDPI OA, DAFx, HAL, author
> PDF, Stanford Digital Repository), **1 full open HTML/PDF** (*Music Theory
> Online*), **1 open HTML adaptation**, **1 institutional repository record /
> abstract**, and **4 paywalled foundational metadata records** (29 verified
> citations total). Throughout, **paper claims**, **BangerLab's existing
> implementation**, and **proposed falsifiable experiments** are kept
> strictly separate.

---

## 1. Executive Map

```mermaid
flowchart LR
    subgraph Theory["Theory & Physics Pillars"]
        SD["Sensory Dissonance & Adaptive Tuning (Plomp-Levelt, Sethares, DS, JI)"]
        ML["Microtonal Lattices & Orbifolds (19-TET, Golden Tonnetz, BP, PLRQ)"]
        SS["Stochastic & Sieve Systems (GENDYN, Xenakis Sieves, Agentic Lexicons)"]
        RG["Rhythmic Geometry (Euclidean, Bresenham, Palindromic Rests)"]
        CO["Coupled Oscillators (Kuramoto Ring, Human Networks, Reservoirs)"]
        PH["Passivity & Physicality (Port-Hamiltonian, WDFs)"]
        AS["Microsound, Alias-Free Sync & Morphing (Pulsars, HASY, VAE, NMF-OT)"]
    end

    subgraph Engine["BangerLab Rust Modules"]
        TENS["music/tension.rs (circle-of-fifths DP)"]
        BAND["band.rs (BandEcology, CHORDS, swing_ticks)"]
        XTALK["crosstalk.rs (closed-loop beat render)"]
        EVO["composer_evo.rs (euclid, microtonal_cents)"]
        NCA["music/nca.rs (16-cell rhythm ring)"]
        DSP["dsp.rs (poly_blep, SVF, FDNs, orbit)"]
        PHYS["dsp/flue.rs & dsp/concert.rs (reduced physical)"]
        FRON["frontier/ (Hopf, ADAA, equation VM)"]
        SAMP["sampler.rs (causal CloudRegion, HookSlice)"]
        DESK["desk.rs (BeatListener, ModalChamber)"]
    end

    SD --> TENS
    SD --> BAND
    SD --> DESK
    ML --> BAND
    ML --> EVO
    SS --> EVO
    SS --> FRON
    SS --> DSP
    RG --> EVO
    RG --> NCA
    CO --> BAND
    CO --> XTALK
    PH --> DSP
    PH --> PHYS
    AS --> DSP
    AS --> SAMP
```

### Existing implementation vs. open research gaps

| Domain | Existing BangerLab state (verified in source) | Primary gap exposed by this survey |
|---|---|---|
| Dissonance & tuning | [tension.rs](../../crates/bangerlab/src/music/tension.rs) computes pitch-class circle-of-fifths distance via a 7-entry `sin²(5π(p−c)/12)` table plus a binary semitone-neighbor flag; [band.rs](../../crates/bangerlab/src/band.rs) adopts `chamber_peak_cents` clamped to `±50` c scaled by `weirdness` (0 c for `< 0.35`). | Neither module models **actual partial frequencies**, critical-bandwidth beating, or dynamically balanced just intonation across instruments with different spectra. |
| Harmonic geometry | [band.rs](../../crates/bangerlab/src/band.rs) chooses from a fixed 16-entry 3-tier 12-TET `CHORDS` array (`i9` through `tritone-glass`). [composer_evo.rs](../../crates/bangerlab/src/composer_evo.rs) holds an optional 12-entry `microtonal_cents` vector. | No graph-constrained Neo-Riemannian, 19-TET ($19_3$), golden-ratio, orbifold voice-leading distance, or non-octave (Bohlen–Pierce) scale lattice. |
| Sieves & stochastic waveforms | [frontier/equation.rs](../../crates/bangerlab/src/frontier/equation.rs) evaluates deterministic typed sample-graph equations; [frontier/primitives.rs](../../crates/bangerlab/src/frontier/primitives.rs) uses a Fibonacci substitution word for aperiodic rhythm/stiffness. | No modular Boolean **Xenakis sieve** engine for unified pitch/rhythm generation and no reflecting-barrier **GENDYN** stochastic breakpoint waveform kernel. |
| Rhythm & entrainment | [composer_evo.rs](../../crates/bangerlab/src/composer_evo.rs#L898) generates Euclidean masks via `((i * pulses) % steps) < pulses`; [band.rs](../../crates/bangerlab/src/band.rs#L558) applies static per-style `swing_ticks` (`14`–`28`); [music/nca.rs](../../crates/bangerlab/src/music/nca.rs) evolves a 16-cell tanh contour ring. | No palindromic-rest Euclidean family, no non-recursive Bresenham matrix rotation tools, and no **coupled phase-oscillator** ensemble groove/rubato driven by `BeatObservation`. |
| Passivity, sync & morphing | [dsp.rs](../../crates/bangerlab/src/dsp.rs) uses `poly_blep` (`:2064`) for saws/PWM, explicit-Euler SVFs with `.tanh()` saturation (e.g., `AnalogBrassState`), 4-ch/8-ch Hadamard FDNs (`Reverb`, `HallReverb`), and `orbit_tables` (`:254`). [sampler.rs](../../crates/bangerlab/src/sampler.rs) runs strictly causal Hann-grain `CloudRegion` and `HookSlice` resynthesis. | No discrete-gradient **port-Hamiltonian** energy balance or WDF multiport nonlinearity solver; no additive **spectral-resampling hard/soft sync**; no **pulsar** train oscillator or **NMF + optimal-transport** spectral morphing. |

---

## 2. Annotated Open-Paper Table

### 2A. Open-access papers, preprints, and institutional records (25 entries)

| # | Authors & Year | Title | Verified Link / ID | Access Scope | Core Idea / Equation | BangerLab Relevance |
|---:|---|---|---|---|---|---|
| 1 | P. M. C. Harrison & M. T. Pearce (2018) | *An energy-based generative sequence model for testing sensory theories of Western harmony* (ISMIR 2018) | [arXiv:1807.00790](https://arxiv.org/abs/1807.00790) | `arXiv preprint` | Exponential-family energy model predicting chord sequences from continuous features (harmonicity, spectral distance, voice-leading distance). | Benchmark model for comparing sensory vs. sequential costs in `band.rs` chord selection (beyond hand-set weights in `music/tension.rs`). |
| 2 | T. Wang, X. Tong, L. Zhao, J. Chen, S. Zhang, H. Zhang, X. Jin, D. Xu, X. Li, & S.-C. Zhu (2026) | *Dissonance Spectrum explicitly models perceptual frequency interactions for better music understanding* (also *Beyond Frequency…*) | [arXiv:2608.25621](https://arxiv.org/abs/2608.25621) ([PDF](https://arxiv.org/pdf/2608.25621)) | `arXiv preprint` | Nonnegative CQT-derived map applying a tolerance-based rational pitch-relation kernel to pairwise frequency components; see also [HARMONIC_TENSION.md](HARMONIC_TENSION.md). | Candidate audio-side sensory descriptor for `desk.rs` `BeatListener` and timbre-matched voicing tests (not yet implemented). |
| 3 | W. A. Sethares (1993) | *Local consonance and the relationship between timbre and scale* (*JASA* 94(3):1218–1228) | [UW HTML](https://sethares.engr.wisc.edu/consonance.html) ([index](https://sethares.engr.wisc.edu/ttss/cdcontents.html)) | `open HTML adaptation` (*JASA* paywalled) | Parameterizes Plomp–Levelt roughness across all partial pairs to compute timbre-specific dissonance curves whose local minima predict consonant intervals/scales. | Directly informs EXP-T1: tuning `Modal`, `HyperGlass`, and `PrismPluck` voices to spectrum-adapted scales rather than fixed 12-TET. |
| 4 | W. A. Sethares, A. J. Milne, S. Tiedje, A. Prechtl, & J. Plamondon (2009) | *Spectral Tools for Dynamic Tonality and Audio Morphing* (*CMJ* 33(2):71–84) | [ORO 21505](https://oro.open.ac.uk/21505/) | `repository record / abstract only` (*CMJ* paywalled) | Spectral mapping/morphing tools (`TransFormSynth`) coupling continuous tuning systems to dynamically matched spectra. | Conceptual blueprint for co-evolving voice partial ratios with `microtonal_cents` in `composer_evo.rs`. |
| 5 | K. Stange, C. Wick, & H. Hinrichsen (2017) | *Playing Music in Just Intonation – A Dynamically Adapting Tuning Scheme* | [arXiv:1706.04338](https://arxiv.org/abs/1706.04338) | `arXiv preprint` | Real-time linear system computing tempered compromises when exact just-intonation ratios cannot hold simultaneously across keys. | Drop-in pitch-offset solver idea for live `crosstalk.rs` ensembles without requiring symbolic key analysis. |
| 6 | A. B. Nassar (2011) | *A New Keyboard for the Bohlen-Pierce Scale* | [arXiv:1111.0542](https://arxiv.org/abs/1111.0542) | `arXiv preprint` | Physics/interface study of the non-octave 13-step-per-tritave ($3:1$) Bohlen–Pierce scale with an ergonomic keyboard geometry. | Concrete non-octave control tuning for EXP-T1, testing whether odd-harmonic timbres cohere better under tritave periodicity. |
| 7 | Y. Imai (2025) | *Golden Tonnetz* | [arXiv:2509.21428](https://arxiv.org/abs/2509.21428) | `arXiv preprint` | 7-tone arrangement on golden triangles/gnomons modeling major/minor scales, triads, and Neo-Riemannian `P`, `L`, `R` operations as geometric transforms. | Compact alternative lattice coordinate system for deterministic triad/scale walks in `band.rs`. |
| 8 | P. Nurowski (2026) | *Nineteen to the Dozen: Embedding the Neo-Riemannian Tonnetz into a Cyclic $19_3$ Symmetric Configuration* | [arXiv:2606.11246](https://arxiv.org/abs/2606.11246) | `arXiv preprint` | MILP proof that embedding the classical $12_3$ Tonnetz into cyclic $19_3$ (19-TET) preserves at most 32/36 edges (5-fold degeneracy); 4 broken edges correspond to the enharmonic *diesis* / wolves. | Exact combinatorial basis for EXP-T2: microtonal 19-TET harmony walks with explicit wolf-edge tracking. |
| 9 | O. A. Agustín-Aquino (2026) | *Blues for Alice: The Interplay of Neo-Riemannian and Cadential Viewpoints* | [arXiv:2601.07161](https://arxiv.org/abs/2601.07161) | `arXiv preprint` | Extends Neo-Riemannian `PLRQ` tetradic transformations to analyze bebop jazz harmony and cadential voice leading. | Relevant to BangerLab's extended 9th/#11/quartal `CHORDS` (`band.rs:421`) where triadic `PLR` alone does not apply. |
| 10 | T. Mangliers, B. Mössner, & B. Himpel (2026) | *Spectral Convolution on Orbifolds for Geometric Deep Learning* | [arXiv:2602.14997](https://arxiv.org/abs/2602.14997) | `arXiv preprint` | Defines spectral convolution on quotient spaces with singularities (orbifolds), demonstrated using a music-theory symmetry example. | Long-term mathematical reference if BangerLab replaces flat chord tables with symmetry-aware voice-leading embeddings. |
| 11 | J. L. Besada (2022) | *Xenakis's Sieve Theory: A Remnant of Serial Music?* (*Music Theory Online* 28(2)) | [MTO HTML](https://www.mtosmt.org/issues/mto.22.28.2/mto.22.28.2.besada.html) ([PDF](https://www.mtosmt.org/issues/mto.22.28.2/mto.22.28.2.besada.pdf)) | `full open HTML/PDF` | Historical-analytical study situating Xenakis's deterministic modular sieve theory (*Nomos Alpha*, etc.) relative to earlier serial/Messiaen techniques. | Context and primary open reference for sieve-based non-octaviating pitch/rhythm generation (EXP-T3). |
| 12 | P. Hoffmann (1996) | *Implementing the Dynamic Stochastic Synthesis* (JIM 1996) | [HAL hal-02986346](https://hal.science/hal-02986346) ([PDF](https://hal.science/hal-02986346/document)) | `full open PDF` | Technical reconstruction of Xenakis's GENDYN algorithm: stochastic random walks with reflecting barriers directly modulating waveform breakpoints. | Blueprint for EXP-T5's bounded stochastic waveform voice using named deterministic `Rng` streams. |
| 13 | Z. Hu, Y. Liu, G. Chen, & B. X. B. Yu (2025) | *CompLex: Music Theory Lexicon Constructed by Autonomous Agents for Automatic Music Generation* (IJCAI 2025) | [arXiv:2508.19603](https://arxiv.org/abs/2508.19603) | `arXiv preprint` | Multi-agent `LexConstructor` builds a 37,432-item music-theory lexicon from 9 seed keywords and 5 templates with cross-verification to prune hallucinations. | Useful precedent for separating declarative theory constraints from generative proposers, complementing Rust-side `validate()`. |
| 14 | P. Xing, A. Plaat, & N. van Stein (2025) | *CoComposer: LLM Multi-agent Collaborative Music Composition* | [arXiv:2509.00132](https://arxiv.org/abs/2509.00132) | `arXiv preprint` | Five specialized agents (Leader, Melody, Accompaniment, Revision, Review) composing editable ABC notation with theory review loops. | Direct architectural contrast to BangerLab's native deterministic 5-musician `BandEcology` (`band.rs`); see Section 3.2. |
| 15 | T. Morrill (2022) | *On The Euclidean Algorithm: Rhythm Without Recursion* | [arXiv:2206.12421](https://arxiv.org/abs/2206.12421) | `arXiv preprint` | Non-recursive modular matrix construction computing Euclidean rhythms as a modification of Bresenham's line-drawing algorithm. | Generalizes `composer_evo.rs:898` `euclid()` with matrix/combinatorial structure and hand-auditable step arithmetic. |
| 16 | P. Mukherjee (2023) | *Euclidean rhythm with palindromic rests* | [arXiv:2307.13120](https://arxiv.org/abs/2307.13120) | `arXiv preprint` | Characterizes Euclidean rhythms whose inter-onset rest sequences are palindromic; defines splitting/insertion ops and *tehai* applications. | New symmetric rhythmic mutation family for `composer_evo.rs` `PatternOp::EuclideanPulse` and `band.rs` turnarounds (EXP-T3). |
| 17 | T. K. Roy & A. Lahiri (2011) | *Synchronized oscillations on a Kuramoto ring and their entrainment under periodic driving* | [arXiv:1103.4966](https://arxiv.org/abs/1103.4966) | `arXiv preprint` | Nearest-neighbor Kuramoto ring exhibiting winding-number $(m, l=0)$ traveling phase waves, tangent-bifurcation onset / intermittent chaos ($N=3$), and perturbative driving/entrainment windows. | Mathematical core of EXP-T4: 5-musician ring groove with controlled locking, slip, and periodic downbeat entrainment. |
| 18 | S. Shahal, A. Wurzberg, I. Sibony, H. Duadi, E. Shniderman, D. Weymouth, N. Davidson, & M. Fridman (2019) | *Synchronization of complex human networks* (*Nat. Commun.* 2020) | [arXiv:1906.03262](https://arxiv.org/abs/1906.03262) | `arXiv preprint` | Controlled violin-ensemble network experiments showing pure Kuramoto fails on humans: players rescale period (up to 3×) or drop frustrating edges to reach stable synchrony. | Critical guardrail for EXP-T4: motivates dynamic edge attenuation / period-doubling rather than naive fixed-$K$ Kuramoto. |
| 19 | Z. Yuan, G. Wiggins, & D. Botteldooren (2025) | *Oscillatory Hierarchical Reservoirs for Human-like Rhythm Perception and Anticipation* | [arXiv:2503.12509](https://arxiv.org/abs/2503.12509) | `arXiv preprint` | Four-layer coupled oscillatory reservoir (Tatum, Tactus, Motor, Higher Cognition) reproducing human-like entrainment, anticipation, and beta-band modulation. | Future replacement path for `desk.rs` `BeatListener`'s simple flux/RMS readout when tracking syncopated non-4/4 grooves. |
| 20 | A. Falaize & T. Hélie (2016) | *Passive Guaranteed Simulation of Analog Audio Circuits: A Port-Hamiltonian Approach* (*Applied Sciences* 6(10):273) | [MDPI OA 2076-3417/6/10/273](https://www.mdpi.com/2076-3417/6/10/273) (DOI `10.3390/app6100273`) | `full open PDF` | Casts analog circuits (diode clipper, BJT amp, wah-wah) as port-Hamiltonian systems with structure-preserving discrete-time schemes guaranteeing passivity. | Direct template for EXP-T5: replacing ad-hoc explicit-Euler SVF + `.tanh()` in `dsp.rs` with energy-audited nonlinear blocks. |
| 21 | K. J. Werner (2016) | *Virtual Analog Modeling of Audio Circuitry Using Wave Digital Filters* (Ph.D. diss., Stanford Univ.) | [PURL jy057cz8322](https://purl.stanford.edu/jy057cz8322) ([PDF](https://stacks.stanford.edu/file/druid:yg823qg1809/WernerDissertation-2016-12-07-print.pdf)) | `full open PDF` | Comprehensive WDF framework covering MNA-derived adaptors for arbitrary topologies and resolving multiple/multiport nonlinearities (synthesizing the 2015 DAFx-15 papers with Smith, Abel, and Nangia). | Reference for future passive multiport audio circuits and coupled physical resonators beyond `dsp/flue.rs` / `dsp/concert.rs`. |
| 22 | C. Roads (2001) | *Sound Composition with Pulsars* (*JAES* 49(3)) | [Author PDF](https://www.curtisroads.net/s/SoundCompwithPulsars.pdf) ([index](https://www.curtisroads.net/articles)) | `full open author PDF` | Pulsar synthesis unifying rhythm and pitch via streams of windowed pulsarets separated by silent duty intervals, with formant/masking controls. | Native lightweight microsound voice candidate for `dsp.rs` and rhythmic-granular bridges in `sampler.rs` (EXP-T6). |
| 23 | J. Roth, D. Keller, O. Castañeda, & C. Studer (2026) | *Alias-Free Oscillator Synchronization via Additive Synthesis* | [arXiv:2608.27648](https://arxiv.org/abs/2608.27648) | `arXiv preprint` | Linear spectral-resampling transforms mapping bandlimited Fourier-series coefficients to hard-synced (plus two soft-sync) waveforms; implemented in HASY 65 nm CMOS ASIC (96 kHz, 24-bit, up to 512 harmonics). | Algorithmic benchmark for EXP-T6 comparing exact additive sync against `dsp.rs:2064` `poly_blep` at high sweep ratios (note hardware cost gap in Section 5). |
| 24 | A. Bitton, P. Esling, & T. Harada (2020) | *Neural Granular Sound Synthesis* (ICMC) | [arXiv:2008.01393](https://arxiv.org/abs/2008.01393) | `arXiv preprint` | Replaces fixed descriptor grain spaces with an invertible VAE latent grain space and higher-level temporal trajectory embeddings for morphing and conditional sampling. | Contrasts with BangerLab's descriptor-free, zero-weights causal `sampler.rs`; informs future invertible grain interpolation without committing to neural weights yet. |
| 25 | G. Roma, O. Green, & P. A. Tremblay (2020) | *Audio morphing using matrix decomposition and optimal transport* (DAFx-20) | [DAFx-20 PDF](https://dafx2020.mdw.ac.at/proceedings/papers/DAFx20_in_proceedings_Roma.pdf) | `full open PDF` | Combines HPSS + Non-negative Matrix Factorization (NMF) with 1D optimal-transport displacement interpolation for continuous timbre morphing preserving temporal activations. | Zero-neural-weights spectral morphing upgrade path for `sampler.rs` `CloudRegion` and `HookSlice` (EXP-T6). |

### 2B. Foundational paywalled / metadata-only references (4 entries)

Cited solely for historical definitions and standard notation; **not** treated
as verified full-text open reads.

| # | Authors & Year | Title & Venue | Verified Identifier / Link | Access Scope | Note |
|---:|---|---|---|---|---|
| F1 | R. Plomp & W. J. M. Levelt (1965) | *Tonal consonance and critical bandwidth* (*JASA* 38(4):548–560) | [DOI 10.1121/1.1909741](https://doi.org/10.1121/1.1909741) | `abstract / metadata only (paywalled)` | Empirical basis for critical-bandwidth sensory roughness curves parameterized in Sethares (1993). |
| F2 | D. Tymoczko (2006) | *The Geometry of Musical Chords* (*Science* 313(5783):72–74) | [DOI 10.1126/science.1126287](https://doi.org/10.1126/science.1126287) ([author page](https://dmitri.mycpanel.princeton.edu/)) | `abstract / metadata only (Science paywalled; summary/supplement linked by author)` | Orbifold geometry ($\mathbb{T}^n / S_n$) connecting chord space and efficient voice leading. |
| F3 | C. Callender, I. Quinn, & D. Tymoczko (2008) | *Generalized Voice-Leading Spaces* (*Science* 320(5874):346–348) | [DOI 10.1126/science.1153021](https://doi.org/10.1126/science.1153021) ([author page](https://dmitri.mycpanel.princeton.edu/)) | `abstract / metadata only (Science paywalled; summary/supplement linked by author)` | Formal quotient spaces under OPTIC equivalences (octave, permutation, transposition, inversion, cardinality). |
| F4 | C. Ariza (2005) | *The Xenakis Sieve as Object: A New Model and a Complete Implementation* (*CMJ* 29(2):40–60) | *Computer Music Journal* 29(2):40–60 | `abstract / metadata only (paywalled)` | Object-oriented sieve representation and `athenaCL` implementation addressing bugs in Xenakis's published BASIC code. |

---

## 3. Deep Dive Sections

### 3.1 Sensory Dissonance, Spectrum-Adapted Tuning & Microtonal Lattices

**Sensory roughness curves (Plomp–Levelt / Sethares).** Given two sinusoidal
partials with frequencies $f_1 \le f_2$ and amplitudes $a_1, a_2$, the widely
used Sethares (1993) parameterization of Plomp–Levelt (1965) roughness is:

$$d(f_1, f_2, a_1, a_2) = w(a_1, a_2)\,\Bigl(e^{-b_1 s (f_2 - f_1)} - e^{-b_2 s (f_2 - f_1)}\Bigr), \qquad s = \frac{d^*}{s_1 f_1 + s_2}$$

with standard empirical constants $d^* = 0.24$, $s_1 = 0.0207$, $s_2 = 18.96$,
$b_1 = 3.5$ (some codebases use `3.51`), and $b_2 = 5.75$. Implementations
differ in weighting $w(a_1, a_2)$ (product $a_1 a_2$ vs. $\min(a_1, a_2)$);
both choices should be declared explicitly and held fixed across controls.
Summing $d$ across all unordered partial pairs of two complex timbres yields a
**dissonance curve** $D(\alpha) = \sum_{i,j} d(f_i, \alpha f_j, a_i, a_j)$ over
frequency ratio $\alpha$.

- **Paper claim (Sethares 1993):** local minima of $D(\alpha)$ align with
  harmonic ratios for harmonic spectra, and shift to non-12-TET intervals when
  partials are stretched or inharmonic (e.g., FM sidebands, bars, bells).
- **Dynamic Just Intonation (Stange, Wick, & Hinrichsen 2017, `arXiv:1706.04338`):**
  rather than relying on symbolic chord-label heuristics, a real-time linear
  system solves for cents deviations minimizing joint interval error, producing
  smooth tempered compromises when pure ratios conflict (e.g., syntonic comma
  pumps).
- **Perceptual frequency maps & sequential harmony:** Wang et al. (2026,
  `arXiv:2608.25621`) extend pairwise frequency interaction to time-frequency
  **Dissonance Spectra** using a rational pitch-relation kernel on CQT bins
  (reviewed in [HARMONIC_TENSION.md](HARMONIC_TENSION.md)); Harrison & Pearce
  (2018, `arXiv:1807.00790`) model Western chord sequences via an
  exponential-family energy model balancing continuous harmonicity, spectral
  distance, and voice-leading distance. Crucially, sensory roughness alone is
  **not** equivalent to perceived musical tension or preference.
- **Non-octave scale counterpoint (Nassar 2011, `arXiv:1111.0542`):** the
  **Bohlen–Pierce (BP)** scale divides the $3:1$ tritave (rather than the $2:1$
  octave) into 13 equal steps of $1200 \cdot \log_2(3)/13 \approx 146.30\text{ c}$,
  aligning closely with odd-only harmonic spectra (ratios $3:5:7:9$).

**Microtonal and Neo-Riemannian lattices.** Moving from flat chord lists to
incidence geometries turns harmony into auditable graph walks:

- **19-TET cyclic $19_3$ Tonnetz (Nurowski 2026, `arXiv:2606.11246`):**
  19-TET ($1200/19 \approx 63.16\text{ c}$ per step) approximates meantone major
  thirds cleanly ($6/19 \approx 378.9\text{ c}$ vs. just $5/4 \approx 386.3\text{ c}$,
  far closer than 12-TET's $400\text{ c}$). Nurowski proves via MILP that
  embedding the 12-tone Euler–Riemann Tonnetz ($12_3$) into the cyclic $19_3$
  configuration preserves **32 of 36** Neo-Riemannian edges (with 5-fold
  degeneracy); the 4 broken edges correspond to the enharmonic *diesis* and
  "wolf" sonorities.
- **Golden Tonnetz (Imai 2025, `arXiv:2509.21428`):** places 7-tone scale sets
  on golden triangles/gnomons so major/minor triads and Neo-Riemannian
  `P`, `L`, `R` flips become geometric reflections/transformations.
- **Extended-chord and orbifold geometry:** Tymoczko (2006) and Callender,
  Quinn, & Tymoczko (2008) model $n$-note chords as points in quotient
  **orbifolds** ($\mathbb{T}^n / S_n$ under OPTIC equivalences), where short
  geodesics correspond to parsimonious voice leading. Agustín-Aquino (2026,
  `arXiv:2601.07161`) extends transformational `PLRQ` operations to tetradic
  jazz progressions, while Mangliers, Mössner, & Himpel (2026,
  `arXiv:2602.14997`) formalize spectral convolution directly on orbifolds.

**BangerLab gap vs. existing code:** [music/tension.rs](../../crates/bangerlab/src/music/tension.rs)
operates strictly on integer pitch classes mod 12 (`d` ignores octave and
partial content). [band.rs](../../crates/bangerlab/src/band.rs#L421) draws
from 16 fixed 12-TET `CHORDS`, and adopts `chamber_peak_cents` clamped to
`±50` c only when `weirdness >= 0.35`. Note that `band.rs` already tracks
`chamber_peak_hz`, making it a natural hook for dynamic JI or partial-aware
roughness checks without breaking deterministic score validation.

---

### 3.2 Stochastic Waveform Synthesis & Modular Sieve Theory

**Dynamic Stochastic Synthesis (GENDYN).** As documented in Hoffmann's (1996,
`hal-02986346`) open reconstruction, Xenakis's GENDYN abandons Fourier spectra
and oscillator tables entirely. A single cycle of a piecewise-linear waveform
is defined by $M$ breakpoints $(t_k, y_k)$ representing segment durations and
amplitudes. At each cycle boundary, each breakpoint undergoes a bounded
stochastic random walk:

$$y_k^{(n+1)} = \operatorname{reflect}_{[-Y_{\max},\, Y_{\max}]}\!\left(y_k^{(n)} + \Delta y_k^{(n)}\right), \qquad t_k^{(n+1)} = \operatorname{reflect}_{[T_{\min},\, T_{\max}]}\!\left(t_k^{(n)} + \Delta t_k^{(n)}\right)$$

where $\Delta y_k^{(n)}, \Delta t_k^{(n)}$ are drawn from a chosen probability
distribution (e.g., Cauchy, logistic, uniform, or triangular) and reflecting
barriers prevent runaway amplitude or DC collapse. Small $\Delta t$ steps yield
pitched timbres with slow organic drift and sideband shimmer; wide barriers
cross smoothly into pitched noise, vocal-like rasp, and subharmonic tearing.
- **Warning:** naive piecewise-linear breakpoints alias heavily above a few
  hundred Hz; BangerLab evaluations must check 2×/4× oversampled references
  and preserve deterministic named `Rng` streams (`rng::derive`).

**Xenakis modular sieve theory.** Discussed historically in Besada (2022,
*MTO* 28(2)) and computationally in Ariza (2005, *CMJ* metadata), a **sieve**
is a Boolean combination of residue classes over $\mathbb{Z}$:

$$m_r = \{n \in \mathbb{Z} : n \equiv r \pmod{m}\}, \qquad S = \bigcup_{a} \bigcap_{b} (\pm m_{a,b,\,r_{a,b}})$$

where complement (`¬`), union (`∪`), and intersection (`∩`) yield periodic
(period $\operatorname{lcm}(m_i)$) yet locally asymmetric integer subsets.
Because $n$ carries no intrinsic unit, **the exact same sieve algebra** can
drive:
1. **Pitch scales** (including **non-octaviating** scales when period $\ne 12$,
   or microtonal grids such as 19-TET / 31-TET steps), and
2. **Rhythmic onset timelines** (where successive differences of $S$ form the
   inter-onset intervals, generalizing static meters without fixed bars).

**Relationship to BangerLab & agentic music theory.**
[frontier/equation.rs](../../crates/bangerlab/src/frontier/equation.rs) is
deterministic and unit-typed (`Audio`, `Hertz`, `Turns`, `Ratio`), so a GENDYN
kernel would either live as a dedicated `dsp.rs` voice with explicit `Rng`
seeding or as a bounded stochastic-walk primitive — never an unseeded global
RNG. Likewise, [composer_evo.rs](../../crates/bangerlab/src/composer_evo.rs)
already supports multi-meter sections and `microtonal_cents`, but lacks a sieve
`PatternOp` or scale generator. For higher-level symbolic constraint checking,
`CompLex` (Hu et al. 2025, `arXiv:2508.19603`) and `CoComposer` (Xing et al.
2025, `arXiv:2509.00132`) highlight a core lesson already embodied by
BangerLab's `Score::validate()` and `BandEcology`: **separate creative
proposers from deterministic structural validators** rather than trusting
single-pass generation. Unlike LLM multi-agent pipelines, BangerLab's native
Rust ensemble executes deterministically with zero external inference latency.

---

### 3.3 Rhythmic Geometry & Coupled Oscillator Entrainment

**Euclidean rhythms, Bresenham matrices, and palindromic rests.** Distributing
$k$ onsets as evenly as possible over $n$ steps yields the classic Euclidean
rhythm $E(k, n)$. Examining BangerLab's existing implementation in
[composer_evo.rs](../../crates/bangerlab/src/composer_evo.rs#L898):

```rust
fn euclid(pulses: usize, steps: usize) -> Vec<bool> {
    let steps = steps.max(1);
    let pulses = pulses.min(steps);
    (0..steps)
        .map(|i| ((i * pulses) % steps) < pulses)
        .collect()
}
```

Exact equivalence check: for $0 < k \le n$ and $i \ge 1$, writing
$ik = qn + r$ ($0 \le r < n$) gives
$\lfloor ik/n \rfloor - \lfloor (i-1)k/n \rfloor = q - \lfloor q + (r-k)/n \rfloor = 1 \iff r < k$,
so `((i * k) % n) < k` is algebraically identical to the Bresenham floor-jump
definition (starting with an onset at step `0`; returning all `false` for
$k = 0$ and all `true` for $k = n$). Note two subtle limits: it always emits
one canonical rotation (no phase offset parameter), and it ignores
inter-onset rest symmetry.

- **Morrill (2022, `arXiv:2206.12421`):** casts Euclidean rhythm construction
  as a non-recursive modular matrix modification of Bresenham's line-drawing
  algorithm (useful for combinatorial analysis and step-table inspection, though
  explicitly not faster than standard divide-with-remainder).
- **Mukherjee (2023, `arXiv:2307.13120`):** characterizes the subclass of
  Euclidean rhythms with **palindromic rests** and introduces rhythm-splitting
  and onset-insertion operations, demonstrating applications to Indian classical
  *tehais*. Those operations map cleanly onto musical fill/turnaround mutations
  in `composer_evo.rs` and `band.rs` without adding recursion.

**Coupled Kuramoto oscillators for emergent groove & rubato.** Today,
[band.rs](../../crates/bangerlab/src/band.rs#L558) applies a constant per-style
`swing_ticks` (`22` VelvetBand, `28` NeonBounce, `14` IronChoir, `18`
GlassQuartet). A ring of $N = 5$ phase oscillators (`Vox`, `Glass`, `Spark`,
`Floor`, `Pulse`) following Roy & Lahiri (2011, `arXiv:1103.4966`) evolves
under nearest-neighbor coupling plus optional periodic driving (metronomic
bar/beat anchor $A \sin(\Omega t - \theta_i)$):

$$\dot{\theta}_i = \omega_i + \frac{K}{2}\Bigl[\sin(\theta_{i+1} - \theta_i) + \sin(\theta_{i-1} - \theta_i)\Bigr] + A_i \sin(\Omega t - \theta_i), \qquad i \in \mathbb{Z}_5$$

with instantaneous order parameter
$R(t) e^{i\psi(t)} = \frac{1}{N}\sum_{j=1}^N e^{i\theta_j(t)}$.
- **Paper claims (Roy & Lahiri 2011):** synchronized ring solutions classify
  by winding number $(m, l)$ where $(m, l=0)$ traveling waves are stable at
  high $K$; just below critical coupling, $N=3$ exhibits tangent-bifurcation
  onset and intermittent chaos; periodic driving creates finite detuning
  entrainment windows (Arnold-like locking regions).
- **Crucial empirical limit (Shahal et al. 2019, `arXiv:1906.03262`):** real
  violinists in controlled network topologies **break pure Kuramoto
  assumptions** — players dynamically rescale their period (by up to $3\times$,
  e.g., halving/doubling feel) and effectively *delete* frustrating incoming
  edges to escape desynchronized traps. That matches how `band.rs` already
  handles `HalftimeCavern` vs. `PolyrhythmicDrive`! Adding a thresholded
  frustration-edge attenuator (reducing coupling $K_{ij}$ when
  $|\sin(\theta_j - \theta_i)|$ stays near 1 across multiple beats) models
  musical recovery far more faithfully than a static global $K$.
- **Listening-side upgrade (Yuan, Wiggins, & Botteldooren 2025,
  `arXiv:2503.12509`):** hierarchical oscillatory reservoirs split across
  Tatum, Tactus, Motor, and Higher Cognition layers capture anticipation on
  syncopated rhythms — a long-term option for `desk.rs` `BeatListener`, whose
  current streaming ring tracks energy bands and flux rather than multi-level
  beat phase.

---

### 3.4 Energy-Guaranteed & Alias-Free Synthesis

**Port-Hamiltonian passive circuits & WDFs.** In continuous time, a
port-Hamiltonian (pH) audio system with state $\mathbf{x}$ and nonnegative
stored energy (Hamiltonian) $H(\mathbf{x}) \ge 0$ satisfies:

$$\dot{\mathbf{x}} = \bigl(\mathbf{J}(\mathbf{x}) - \mathbf{R}(\mathbf{x})\bigr)\nabla H(\mathbf{x}) + \mathbf{G}(\mathbf{x})\mathbf{u}, \qquad \mathbf{y} = \mathbf{G}(\mathbf{x})^\top \nabla H(\mathbf{x})$$

with skew-symmetric interconnection $\mathbf{J} = -\mathbf{J}^\top$ and positive
semi-definite dissipation $\mathbf{R} = \mathbf{R}^\top \succeq 0$. This gives
the exact power balance
$\dot{H} = -(\nabla H)^\top \mathbf{R}\,\nabla H + \mathbf{u}^\top \mathbf{y} \le \mathbf{u}^\top \mathbf{y}$.
Falaize & Hélie (2016, MDPI OA `10.3390/app6100273`) discretize both state and
energy using a **structure-preserving discrete-gradient** scheme so the
discrete energy satisfies:

$$\frac{H(\mathbf{x}^{n+1}) - H(\mathbf{x}^n)}{\Delta t} = -\mathbf{g}^\top \mathbf{R}\,\mathbf{g} + \mathbf{u}^\top \mathbf{y} \le \mathbf{u}^\top \mathbf{y}$$

guaranteeing passivity (no spurious energy explosion) even for stiff
nonlinearities like diode clippers, BJT amplifiers, and wah-wah circuits — at
the cost of an implicit nonlinear solve (e.g., bounded Newton iterations) per
sample. Werner (2016, Stanford Ph.D. dissertation) provides the complementary
**Wave Digital Filter (WDF)** formulation using port-wave variables
$(a, b)$ and Modified Nodal Analysis adaptors for arbitrary topologies and
multiple/multiport nonlinearities.

- **Direct BangerLab contrast:** in [dsp.rs](../../crates/bangerlab/src/dsp.rs#L597),
  `AnalogBrassState` advances a Chamberlin-style explicit-Euler SVF followed by
  a memoryless `.tanh()`. That is cheap and empirically bounded only within its
  clamped cutoff (`min(max_hz * 0.42)` and `f <= 0.85`), **not** provably
  passive across arbitrary resonance, audio-rate modulation, or feedback
  routing. Similarly, `dsp/flue.rs` and `dsp/concert.rs` are reduced physical
  models without discrete-gradient energy certificates.

**Pulsar synthesis (Roads 2001).** A pulsar train emits a sequence of
**pulsarets** (a windowed waveform $w(t) \cdot s(t)$ of duration $d$) separated
by silence within fundamental period $p = 1/f_0$ (duty cycle $d/p \in (0, 1]$).
Sweeping $f_0$ smoothly traverses the **rhythm-to-pitch continuum** (sub-20 Hz
rhythmic bursts → pitched formant-shaped tones at $f_{\text{formant}} = 1/d$),
while stochastic or deterministic masking patterns thin individual pulsarets
for shimmering microsound textures. Unlike `sampler.rs`'s delayed self-sample
clouds, a pulsar oscillator requires zero audio memory buffers.

**Alias-free oscillator synchronization (Roth et al. 2026, `arXiv:2608.27648`).**
Hard-sync resets a slave oscillator of frequency $f_s$ whenever a master clock of
frequency $f_m$ wraps — creating phase/amplitude discontinuities that alias
severely under naive digital resets. Roth et al. derive **linear
spectral-resampling transforms** acting directly on a finite bandlimited
Fourier-series vector of $K$ harmonics to produce exact bandlimited hard-sync
(and two soft-sync) spectra. Compared to BangerLab's `poly_blep`
([dsp.rs:2064](../../crates/bangerlab/src/dsp.rs#L2064)), which corrects only
first-order discontinuities of saws/pulses and leaves residual aliasing near
Nyquist or during rapid sync sweeps, spectral resampling applies to *arbitrary*
periodic waveforms — though its matrix/transform cost motivated the authors'
dedicated **HASY** ASIC (`96 kHz`, 512 harmonics in 5 sample periods). On mobile
ARM CPUs, software deployment should test much smaller harmonic counts (e.g.,
$K \le 32$–$64$) or block-rate updates.

**Latent granular synthesis vs. NMF + Optimal Transport morphing.**
- **Neural granular (Bitton, Esling, & Harada 2020, `arXiv:2008.01393`):**
  learns a continuously invertible VAE latent grain space plus temporal
  trajectory embeddings, supporting morphing without storing raw grain
  corpora. However, it requires offline training data, model weights, and
  separate licensing checks — outside BangerLab's current zero-dependency
  offline core.
- **NMF + 1D Optimal Transport (Roma, Green, & Tremblay 2020, DAFx-20):**
  decomposes source sounds via HPSS + Non-negative Matrix Factorization into
  spectral bases $\mathbf{W}$ and temporal activations $\mathbf{H}$, then
  interpolates normalized spectral columns via 1D optimal transport (CDF
  quantile / displacement interpolation), preserving temporal envelope structure
  with **zero trained weights**. This pairs naturally with BangerLab's strictly
  causal [sampler.rs](../../crates/bangerlab/src/sampler.rs) (`source_end <= dest_start`)
  for timbre-bridging ghost blooms and transitions.

---

## 4. Six Concrete BangerLab Experiments

Each experiment follows BangerLab's protocol: deterministic named `Rng`
streams, independent controls, finite/exact-frame checks, portable release
baseline, and multimodal stereo-MP3 listening review in a fresh
`/sdcard/Download/BangerLab/<Study>/` directory with **measurements kept
separate from listening scores**. None of the experiments below have been run
yet.

### EXP-T1 — Spectrum-Adapted Tuning & Roughness-Aware Voicing
- **Modules:** `music/tension.rs`, `band.rs` (`Glass` chord voicings + `chamber_peak_cents`).
- **Hypothesis:** Replacing pitch-class-only scoring with a finite partial-list Sethares roughness evaluator (plus an optional Stange–Wick–Hinrichsen dynamic-JI linear solver and a 13-step Bohlen–Pierce probe mode) reduces sensory roughness for inharmonic voices (`Modal`, `HyperGlass`, `PrismPluck`) without degrading perceived harmonic direction on harmonic voices (`PipeOrgan`, `GrandPiano`).
- **Controls:** (a) Baseline 12-TET using `music/tension.rs::distance` unchanged; (b) matched microtonal RMS/pitch-range control applying random `±15` c jitter with equal variance; (c) fixed declared weighting $w(a_i,a_j) = a_i a_j$ vs. $\min(a_i,a_j)$ sensitivity check.
- **Acceptance metrics:** Exact finite/deterministic cents offsets across repeated seeds; zero NaN/Inf; closed-form regression check on pure sine pairs (`d(f, f) == 0`, peak roughness near $0.24$ critical bandwidth); computed roughness change reported separately for harmonic vs. inharmonic stems; dynamic-JI solver condition number logged.
- **Listening protocol:** Blind randomized A/B/C stereo MP3 excerpts (8–12 s chord cadences) across `PipeOrgan`, `Modal`, and `HyperGlass`, scoring *beating/clarity*, *resolution pull*, and *timbral fusion* separately.

### EXP-T2 — $19_3$ Microtonal Tonnetz & Golden-Triangle Chord Walks
- **Modules:** `band.rs` (`CHORDS` transition planner, `weirdness >= 0.50`).
- **Hypothesis:** Constraining chord transitions to Nurowski's optimal 32/36-edge $19_3$ Tonnetz embedding (with explicit logging of the 4 broken *diesis*/wolf edges) or Imai's golden-triangle `PLR` graph improves voice-leading smoothness and motivic coherence in microtonal regimes relative to unconstrained tier-matched jumps.
- **Controls:** (a) Existing `band.rs` 3-tier `CHORDS` selector at matched `seed`, `density`, and `weirdness`; (b) degree-matched random walk on the same 19-TET pitch pool without `32/36` edge structure; (c) 12-TET `PLR` triad walk isolating temperament from graph topology.
- **Acceptance metrics:** Graph invariant unit tests (exact 32 preserved edges, 5-fold optimum degeneracy check or pinned canonical realization, wolf-edge counter logged per bar); mean semitone/step voice-leading displacement; zero silent or clipped stems; `verify-bundle.py` PASS.
- **Listening protocol:** Blind 32-bar stereo MP3 pairs comparing *weirdness = 0.78* `VelvetBand` / `GlassQuartet` renders on *harmonic surprise vs. drift*, *wolf-edge legibility*, and *cadential landing*.

### EXP-T3 — Xenakis Modular Sieves & Palindromic-Rest Euclidean Rhythms
- **Modules:** `composer_evo.rs` (`euclid()`, `PatternOp`, `HarmonicProgram`), `band.rs` (turnaround fills).
- **Hypothesis:** Adding a modular Boolean sieve generator (`union`/`intersect`/`complement` over residue classes, usable for both non-octaviating pitch pools and onset timelines) plus Mukherjee's palindromic-rest Euclidean family yields higher rhythmic/harmonic novelty without collapsing groove intelligibility or triggering stagnation.
- **Controls:** (a) Existing `composer_evo.rs` `euclid(pulses, steps)` (exact Bresenham mask) matched on exact onset count $k$ and cycle length $n$; (b) periodic meter control with identical pitch-count and symbol-count distributions (mirroring `frontier` Fibonacci-vs-periodic control); (c) random permutation of the same inter-onset intervals.
- **Acceptance metrics:** Exact algebraic unit tests verifying sieve Boolean identities, period $\le \operatorname{lcm}(m_i)$, palindromic rest equality (`rests == rests.rev()`), and `euclid()` equivalence against floor-jump formula; IOI entropy and stagnation score logged per archive cell.
- **Listening protocol:** Matched-loudness stereo MP3 comparisons (16 bars @ 48 kHz) judging *pulse anchorability*, *turnaround anticipation*, and *perceived repetitiveness*.

### EXP-T4 — Kuramoto Phase-Ring Ensemble Groove & Adaptive Edge Pruning
- **Modules:** `band.rs` (`BandEcology` beat scheduler), `crosstalk.rs` (continuous beat-boundary scheduling, replacing static `swing_ticks` when enabled).
- **Hypothesis:** Driving per-musician microtiming offsets (bounded `±35 ms`) from a 5-node Kuramoto ring coupled to causal `BeatObservation` spectral flux — plus a Shahal-inspired frustration-edge attenuator — produces audible ensemble push/pull rubato and cleaner recovery after `Vacuum` drops than static `swing_ticks`.
- **Controls:** (a) Existing static `swing_ticks` baseline with identical note events/velocities; (b) uncoupled ring ($K = 0$) isolating intrinsic frequency spread from true phase locking; (c) naive fixed-$K$ Kuramoto without edge pruning or period-doubling, testing whether Shahal's safeguard prevents stuck/drifting bars.
- **Acceptance metrics:** Exact deterministic RK4/midpoint phase integration in `f64` (zero drift on identical seeds, exact beat-frame boundaries, no negative/overlapping durations); time series of order parameter $R(t)$, winding number, and attenuated-edge events exported in trace JSON; `listen_coupling = 0` strict-isolation test unchanged.
- **Listening protocol:** Blind stereo MP3 renders of `VelvetBand` and `NeonBounce` focused on *pocket tightness*, *human rubato feel*, and *post-`Vacuum` lock-in*, checking explicitly for seasick drift artifacts.

### EXP-T5 — Passivity-Guaranteed Nonlinear Resonator & Bounded GENDYN Voice
- **Modules:** `dsp.rs` (new opt-in voice/filter kernels), `frontier/` (benchmark harness).
- **Hypothesis:** (1) A discrete-gradient port-Hamiltonian nonlinear resonator/clipper maintains exact discrete power balance ($|(\Delta H/\Delta t) + P_{\text{diss}} - P_{\text{in}}| < 10^{-6}$ in `f64` probe mode) under extreme modulation where explicit-Euler SVF + `.tanh()` drifts or pumps energy; (2) a reflecting-barrier GENDYN voice seeded from `rng::derive` adds organic timbral instability distinct from deterministic `poly_blep` oscillators.
- **Controls:** (a) `AnalogBrassState` explicit-Euler SVF + `.tanh()` at matched cutoff, resonance, and input drive (plus an extreme stress test with audio-rate cutoff FM); (b) deterministic `poly_blep` sawtooth + slow triangle vibrato matched in RMS, pitch, and spectral centroid against GENDYN; (c) 2×/4× oversampled alias reference for GENDYN and clipper harmonic folding.
- **Acceptance metrics:** Discrete power-balance residual over 1 s impulse/sweep/stress probes; Newton iteration cap & finite-output check (zero non-convergence fallback spikes); wall-clock cost per rendered second reported on the target ARM device with portable baseline preserved; out-of-harmonic folded energy measured against 4× reference.
- **Listening protocol:** Short blind stereo MP3 auditions across bass, mid, and high registers (plus slow parameter sweeps), judging *analog weight/grit*, *aliasing harshness*, and *organic drift* separately from power-balance plots.

### EXP-T6 — Alias-Free Additive Hard-Sync, Pulsar Voice & NMF-OT Causal Morphing
- **Modules:** `dsp.rs` (`poly_blep` comparison + pulsar kernel), `sampler.rs` (causal `CloudRegion` morph mode).
- **Hypothesis:** (1) Low-order additive spectral-resampling hard-sync ($K \le 32$) lowers folded energy well below `poly_blep` on sweeping master/slave ratios; (2) a buffer-free pulsar voice spans rhythmic clicks to formant tones cleanly; (3) NMF + 1D optimal-transport interpolation between causal source frames (`source_end <= dest_start`) yields smoother harmonic morphs than raw Hann-grain crossfades in `sampler.rs`.
- **Controls:** (a) Naive hard-reset sawtooth and existing `poly_blep` oscillator against an **8× oversampled** anti-aliased reference; (b) `sampler.rs` existing `CloudRegion` crossfade using identical `source_start..source_end` and `dest_start..dest_end` windows; (c) linear magnitude-spectrum crossfade control (no optimal transport) to prove quantile shifting specifically drives the perceptual effect.
- **Acceptance metrics:** Aliasing residual in dBc relative to 8× reference across stationary and swept slave/master ratios ($1.0\text{–}6.5\times$); strict causality assertion `source_end <= dest_start` unchanged; pulsar duty-cycle edge checks (zero DC runaway / click spikes); CPU budget measured per voice on-device; exact byte-identical replay SHA-256.
- **Listening protocol:** Blind stereo MP3 excerpts of (i) 2-bar high-register sync sweeps, (ii) rhythm-to-pitch pulsar ramp (`4 Hz → 220 Hz`), and (iii) vocal/glass `Ghost` causal morphs, evaluating *metallic aliasing*, *formant clarity*, and *morph continuity*.

---

## 5. Caveats & Non-Claims

1. **No replication claims.** BangerLab has **not** implemented or reproduced
   any paper in Section 2 beyond its existing independent modules (`euclid()`,
   `poly_blep`, `music/tension.rs`, `BandEcology`, `sampler.rs`, `HallReverb`,
   `Reverb`, `dsp/flue.rs`, `dsp/concert.rs`). Quantitative claims quoted from
   abstracts/records (e.g., 32/36 edges, 512 harmonics in 5 periods, 37,432
   lexicon items) are **source-reported**, not independently re-derived here.
2. **Sensory metrics $\ne$ musical quality.** Plomp–Levelt roughness, Dissonance
   Spectrum maps, Kuramoto order parameter $R(t)$, and passivity residuals are
   **diagnostic proxies**, not measures of beauty, groove, or emotional tension
   (echoing the circularity critique cited in
   [HARMONIC_TENSION.md](HARMONIC_TENSION.md)). Human/multimodal listening
   remains mandatory before promoting any candidate.
3. **Cultural & repertoire bias.** Harrison–Pearce (2018), Tymoczko (2006),
   `PLRQ`, and classical $12_3$ Tonnetz models reflect Western triadic/tertian
   practices. Non-octave scales (Bohlen–Pierce), Indian *talas*/*tehais*
   (Mukherjee 2023), and world tunings should not be collapsed into 12-TET
   consonance priors.
4. **Static vs. dynamic aliasing and numerical limits.** Checking harmonic
   residuals on stationary tones cannot certify swept hard-sync, GENDYN
   breakpoint jumps, or nonlinear feedback paths; 2×/4×/8× oversampled dynamic
   references are required. Likewise, `f32` phase accumulation drifts over long
   renders unless oscillators/Kuramoto states use `f64` or wrapped exact
   increments, and discrete-gradient port-Hamiltonian schemes require care with
   implicit Newton tolerances so rounding errors do not break strict passivity.
5. **Compute & hardware mismatch.** Roth et al.'s (2026) 512-harmonic HASY
   numbers reflect custom 65 nm CMOS silicon, **not** mobile ARM software DSP.
   Software spectral-resampling sync, NMF factorization, and implicit pH solvers
   must be benchmarked via `scripts/bench-device.sh` against BangerLab's
   portable baseline before replacing lightweight `poly_blep` or `CloudRegion`
   defaults.
6. **Neural weights, licensing, and agentic nondeterminism.** Bitton et al.
   (2020) relies on trained VAEs and audio corpora with separate licensing and
   storage costs; `CompLex` (2025) and `CoComposer` (2025) rely on external LLM
   inference with hallucination and nondeterminism risks. Neither justifies
   introducing external weights or runtime API calls into BangerLab's core
   deterministic offline engine.
7. **Paywalled originals & abstract-only scope.** Four foundational entries
   (Plomp & Levelt 1965; Tymoczko 2006; Callender, Quinn, & Tymoczko 2008;
   Ariza 2005) and the CMJ publication of Sethares et al. (2009) were verified
   at the metadata/abstract/repository level only; any exact implementation
   constants (including Sethares's `b_1 = 3.5` vs. `3.51` convention) must be
   checked against primary sources and pinned in unit tests when coding.
