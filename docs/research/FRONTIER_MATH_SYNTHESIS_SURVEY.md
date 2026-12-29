# Frontier Mathematical Synthesis Survey: Riemann, Navier–Stokes, Optimal Transport, TDA, and Scattering

Living open-paper survey (2026-12-29) answering: *what frontier mathematics — including Riemann, Navier–Stokes, and adjacent modern structures — genuinely transfers to experimental music, acoustics, and native Rust synthesis, and where does real math end and metaphor begin?*

Companion baseline documents in this repo:
- [Frontier Mathematical Synthesis Ledger](frontier_math/LEDGER.md) (`FM-2026-01` through `FM-2026-07`)
- [Frontier Mathematical Synthesis README](mathematical_synthesis/README.md) & [Source Audit](mathematical_synthesis/SOURCES.md)
- [Autonomous Research Backlog](frontier_math/BACKLOG.md)
- [Prior Art](PRIOR_ART.md)
- Native implementations referenced below: [primitives.rs](../../crates/bangerlab/src/frontier/primitives.rs), [flue.rs](../../crates/bangerlab/src/dsp/flue.rs), [atlas.rs](../../crates/bangerlab/src/atlas.rs), and [oracle.rs](../../crates/bangerlab/src/oracle.rs)

*(Note: parallel companion surveys `docs/research/WAVE_FIELD_AND_SPATIAL.md` and `docs/research/EXPERIMENTAL_THEORY_AND_SYNTH.md` cover spatial acoustics/WFS/HOA/FDNs and experimental tuning/sieves/entrainment/physical synthesis respectively.)*

---

## Epistemic Classification Key

Every frontier-math transfer in this survey is tagged honestly into exactly one of three tiers:

| Tier | Definition | What BangerLab May Claim |
|---|---|---|
| **Direct Mathematical Transfer** | The exact finite mathematical structure (metric, operator, quotient, invariant, or ODE) executes numerically in Rust within declared floating-point tolerances. | Verified numerical identities, conservation bounds, distance axioms, and controlled A/B differences on declared inputs. |
| **Reduced-Order / Toy Model** | Preserves selected qualitative dynamics (e.g., skew-symmetric cascades, intermittency, convective edge feedback, local focusing) via a finite low-dimensional proxy. | Useful modulation/excitation behavior and discrete invariants of the *finite proxy* — **never** equivalence to the full PDE, continuum limit, or Millennium conjecture. |
| **Pure Structural Metaphor / Creative Seed** | Borrows conceptual geometry, phrasing, or algebraic intuition to invent generative rules, masks, or score transformations. | Aesthetic/structural inspiration and reproducible seed behavior — **never** mathematical evidence about the source theorem. |

**Access-scope legend** (audited 2026-12-29 via live lookup of arXiv abstracts and publisher records):
- `arXiv preprint`: openly readable abstract and PDF on `arxiv.org` (peer-reviewed venue noted when verified).
- `publisher record`: DOI / journal citation verified; open PDF not confirmed during this audit.
- `bibliographic/abstract only`: classic paywalled foundational paper cited for canonical equations only — no unverified secondary derivations claimed.

---

## Executive Architecture Map

```mermaid
flowchart LR
    subgraph P1["Pillar 1: Riemann (3 Faces)"]
        R1A["1A. Zeta Zeros, Primes, Fractal Strings"]
        R1B["1B. Riemannian & Hyperbolic Geometry"]
        R1C["1C. Fisher-Rao & WFR Information Geometry"]
    end
    subgraph P2["Pillar 2: Fluids & Acoustics"]
        NS["GOY / Sabra Helical Shell Models"]
        AA["Lighthill / Howe / Edge-Tone Aeroacoustics"]
    end
    subgraph P3["Pillar 3: Transport, Topology & Structure"]
        OT["1D & 2D Unbalanced Optimal Transport"]
        TDA["TDA, Persistent Laplacians & Topos"]
        SC["Pitch-Spiral Scattering, Quasicrystals, RC/Koopman"]
    end
    subgraph BL["BangerLab Rust Modules"]
        FR["frontier/primitives.rs (+ SpectralCascade)"]
        FL["dsp/flue.rs (3-rank jet-drive pipe)"]
        AT["atlas.rs (Laplacian & Inverse Spectrum)"]
        OR["oracle.rs (Evaluation & Audits)"]
        GE["band.rs / crosstalk.rs (Symbolic Generators)"]
    end

    R1A -.->|"spectral repulsion / masks / log envelopes"| FR
    R1A -->|"JI complexity & finite theta-sums"| GE
    R1B -->|"geodesic marimba / curved modal limits"| GE
    R1B -->|"hyperbolic DAG / effect-chain space"| OR
    R1C -->|"SNR metric & WFR birth-death morph"| AT
    NS -->|"helical cascade driver (FM-2026-01)"| FR
    AA -->|"Stage I/II edge-tone Strouhal map"| FL
    OT -->|"glide vs crossfade portamento"| FR
    TDA -->|"graph barcodes & SW1PerS periodicity"| AT
    SC -->|"shift-stable harmonic descriptor"| OR
    SC -->|"2D quasicrystal & time-crystal modulation"| FR
```

---

## Verified Citation Disambiguation Guardrails

During verification on 2026-12-29, three commonly conflated arXiv IDs were checked directly against `arxiv.org/abs/<id>`. Future agents should **not** swap these:

| Often-Swapped ID | What That ID Actually Is | Correct ID for Intended Paper |
|---|---|---|
| `arXiv:1903.03370` | *A New Left-Right Symmetry Model* (A. S. Adam, A. Ferdiyan, M. Satriawan, `hep-ph`, *Adv. High Energy Phys.* 2020) | [`arXiv:1812.04203`](https://arxiv.org/abs/1812.04203) — Petersen et al., *Simple wave-optical superpositions as prime number sieves* (PRL 2019) |
| `arXiv:1307.6188` | *Sliding Windows and Persistence* (J. A. Perea & J. Harer, `math.AT`, *Found. Comput. Math.* 2015 — genuinely useful for audio time-delay topology; cited separately below!) | [`arXiv:1307.1201`](https://arxiv.org/abs/1307.1201) — Budney & Sethares, *Topology of Musical Data* (*J. Math. Music* 2014) |
| `arXiv:2601.03211` | *Fine-tuning Small Language Models as Efficient Enterprise Search Relevance Labelers* (Y. Kang et al., `cs.IR`, 2026) | [`arXiv:1810.00312`](https://arxiv.org/abs/1810.00312) — Agustín-Aquino, Arias-Valero, & Ruiz Hernández, *A Categorical Generalization of Counterpoint* (`math.CT`, 2018) |

---

## Annotated Open-Paper Catalog (32 Verified Primary Sources)

| # | Pillar | Citation & Verified Link | Year | Access Scope | Transfer Tier | Core Structure |
|---|---|---|---|---|---|---|
| 1 | 1A | M. V. Berry, *Hearing the music of the primes: auditory complementarity and the siren song of zeta*, *J. Phys. A* 45(38), 382001 ([DOI](https://doi.org/10.1088/1751-8113/45/38/382001)) | 2012 | publisher record | Pure Structural Metaphor / Creative Seed (Fourier duality itself is direct) | Explicit-formula duality between primes and zeta-zero frequencies $\gamma_n$; GUE spacing |
| 2 | 1A | T. C. Petersen, M. Ceko, I. D. Svalbe, M. J. Morgan, A. I. Bishop, & D. M. Paganin, *Simple wave-optical superpositions as prime number sieves*, *PRL* 122, 090201 ([arXiv:1812.04203](https://arxiv.org/abs/1812.04203)) | 2019 | arXiv preprint | Direct Mathematical Transfer (finite interference sieve) | Primes as zeros / phase singularities in wave superpositions; resonator harmonics & divisor amplitudes |
| 3 | 1A | M. L. Lapidus, *The Sound of Fractal Strings and the Riemann Hypothesis* ([arXiv:1505.01548](https://arxiv.org/abs/1505.01548)) | 2015 | arXiv preprint | Pure Structural Metaphor (RH tie); Reduced-Order / Toy (complex-dim envelopes) | Geometric & spectral zeta functions of fractal strings; complex dimensions $\omega$ driving log-periodic oscillations |
| 4 | 1A | R. He, M.-Z. Ai, J.-M. Cui, Y.-F. Huang, Y.-J. Han, C.-F. Li, G.-C. Guo, G. Sierra, & C. E. Creffield, *Riemann zeros from a periodically-driven trapped ion* (journal: *Riemann zeros from Floquet engineering a trapped-ion qubit*, *npj Quantum Inf.*) ([arXiv:2102.06936](https://arxiv.org/abs/2102.06936)) | 2021 | arXiv preprint | Pure Structural Metaphor / Creative Seed | Floquet driving freezes qubit dynamics at zeros of $\operatorname{Re}\zeta(s)$ |
| 5 | 1A | D. Ryan, *Mathematical Harmony Analysis* ([arXiv:1603.08904](https://arxiv.org/abs/1603.08904)) | 2016 | arXiv preprint | Direct Mathematical Transfer | Transposition-invariant JI chord complexity $\mathrm{lcm}/\gcd$ on $p$-limit prime lattices |
| 6 | 1B | A. Iosevich, A. Mayeli, & E. Wyman, *Spectral synthesis on Riemannian manifolds* ([arXiv:2603.21451](https://arxiv.org/abs/2603.21451)) | 2026 | arXiv preprint | Direct Mathematical Transfer (caution / stability theory) | Quantitative spectral synthesis for thin-supported measures; torus stability vs sphere rigidity/failure |
| 7 | 1B | L. Battista & J. Souto, *Can You Hear the Shape of a Hyperbolic Surface? Now for Real* ([arXiv:2604.27990](https://arxiv.org/abs/2604.27990)) | 2026 | arXiv preprint | Direct Mathematical Transfer (geodesic coding) | "Hyperbolic Marimba" $(X, \Gamma)$: geodesics crossing a labeled multicurve trigger notes |
| 8 | 1B | T. Schmeier, S. Garrett, J. Chisari, & B. Vintch, *Music Recommendations in Hyperbolic Space: An Application of Empirical Bayes and Hierarchical Poincaré Embeddings*, RecSys '19 ([arXiv:1907.12378](https://arxiv.org/abs/1907.12378)) | 2019 | arXiv preprint | Direct Mathematical Transfer (hierarchy embedding only) | Poincaré ball embeddings for hierarchical music catalogs/taxonomies (not chord harmony) |
| 9 | 1B | A. Wada, T. Nakamura, & H. Saruwatari, *Hyperbolic Embeddings for Order-Aware Classification of Audio Effect Chains*, DAFx25 ([arXiv:2507.20624](https://arxiv.org/abs/2507.20624)) | 2025 | arXiv preprint | Direct Mathematical Transfer | Non-commutative, exponentially branching audio-FX chains embedded in hyperbolic space |
| 10 | 1C | F. Florin, *Fisher-Rao distances between finite-energy signals in Gaussian noise* ([arXiv:2505.14611](https://arxiv.org/abs/2505.14611)) | 2025 | arXiv preprint | Direct Mathematical Transfer | Exact Fisher–Rao distance on bandlimited finite-energy signals embedded in Gaussian noise |
| 11 | 1C | L. Chizat, B. Schmitzer, G. Peyré, & F.-X. Vialard, *An Interpolating Distance between Optimal Transport and Fisher-Rao*, *Found. Comput. Math.* 2018 ([arXiv:1506.06430](https://arxiv.org/abs/1506.06430)) | 2015 | arXiv preprint | Direct Mathematical Transfer | Dynamic WFR / Hellinger–Kantorovich metric combining mass transport with birth/death reaction |
| 12 | 2 | V. S. L'vov, E. Podivilov, & I. Procaccia, *Hamiltonian structure of the Sabra shell model of turbulence: exact calculation of an anomalous scaling exponent* ([arXiv:chao-dyn/9804036](https://arxiv.org/abs/chao-dyn/9804036)) | 1998 | arXiv preprint | Reduced-Order / Toy Model | Sabra phase-conjugate triad ODE eliminating GOY period-3 artifacts; Hamiltonian & anomalous scaling |
| 13 | 2 | L. Biferale & R. Kerr, *On the role of inviscid invariants in shell models of turbulence* ([arXiv:chao-dyn/9508007](https://arxiv.org/abs/chao-dyn/9508007)) | 1995 | arXiv preprint | Reduced-Order / Toy Model | Non-positive-definite helicity-like invariants triggering intermittent cascade pulses |
| 14 | 2 | M. De Pietro, A. A. Mailybaev, & L. Biferale, *Chaotic and regular instantons in helical shell models of turbulence*, *Phys. Rev. Fluids* 2, 034606 (2017) ([arXiv:1608.00742](https://arxiv.org/abs/1608.00742)) | 2016 | arXiv preprint | Reduced-Order / Toy Model | Self-similar instantons & finite-time inviscid enstrophy blowup in helical shell decompositions |
| 15 | 2 | X. M. de Wit, G. Ortali, A. Corbetta, A. A. Mailybaev, L. Biferale, & F. Toschi, *Extreme statistics and extreme events in dynamical models of turbulence*, *Phys. Rev. E* 109, 055106 ([arXiv:2402.02994](https://arxiv.org/abs/2402.02994)) | 2024 | arXiv preprint | Reduced-Order / Toy Model | Up to 24th-order intermittency statistics showing extreme events tend toward linear exponent scaling |
| 16 | 2 | M. J. Lighthill, *On sound generated aerodynamically. I. General theory*, *Proc. R. Soc. Lond. A* 211(1107), 564–587 | 1952 | bibliographic/abstract only | Direct Physical Framework (continuum); Toy in real-time audio | Exact rearrangement of Navier–Stokes into inhomogeneous wave eq. with quadrupole stress $T_{ij}$ |
| 17 | 2 | M. S. Howe, *Contributions to the theory of aerodynamic sound, with application to excess jet noise and the theory of the flute*, *J. Fluid Mech.* 71(4), 625–673 | 1975 | bibliographic/abstract only | Direct Physical Framework (continuum); Toy in `flue.rs` | Vortex-sound formulation linking unsteady vorticity $\boldsymbol{\omega}\times\mathbf{u}$ to flute/jet acoustics |
| 18 | 2 | W. Möhring, *A well posed acoustic analogy based on a moving acoustic medium* ([arXiv:1009.3766](https://arxiv.org/abs/1009.3766)) | 2010 | arXiv preprint | Direct Physical Framework | Self-adjoint convected wave eq. for stagnation enthalpy; quadratic stability & vortex-cylinder sound |
| 19 | 2 | A. Tassawar, R. Velasco-Segura, P. Rendon, M. Fosas de Pando, & R. Ostilla-Mónico, *Hydrodynamic regimes of the edge-tone in a simplified recorder mouthpiece* ([arXiv:2610.41467](https://arxiv.org/abs/2610.41467)) | 2026 | arXiv preprint | Direct Numerical Reference (2D DNS) | 200+ immersed-boundary DNS runs: Stage I $\mathrm{St}\approx 0.07$, $\mathrm{Re}\ge 330$, mouth-distance Stage II switch |
| 20 | 3 | T. Henderson & J. Solomon, *Audio Transport: A Generalized Portamento via Optimal Transport*, DAFx-19 ([arXiv:1906.06763](https://arxiv.org/abs/1906.06763)) | 2019 | arXiv preprint | Direct Mathematical Transfer | Exact 1D optimal transport along frequency axis yielding smooth pitch-gliding portamento |
| 21 | 3 | D. Valdivia, M. Renaud, E. Cazelles, & C. Févotte, *Audio signal interpolation using optimal transportation of spectrograms* ([arXiv:2502.15430](https://arxiv.org/abs/2502.15430)) | 2025 | arXiv preprint | Direct Mathematical Transfer | Global 2D spectrogram Wasserstein barycenters with unbalanced OT + time-penalty cost |
| 22 | 3 | R. Budney & W. A. Sethares, *Topology of Musical Data*, *J. Math. Music* 8(1), 73–92 (2014) ([arXiv:1307.1201](https://arxiv.org/abs/1307.1201)) | 2013 | arXiv preprint | Direct Mathematical Transfer | Persistent homology of musical metric spaces recovering circle of fifths & cyclic rhythms |
| 23 | 3 | J. A. Perea & J. Harer, *Sliding Windows and Persistence: An Application of Topological Methods to Signal Analysis*, *Found. Comput. Math.* 15, 799–838 (2015) ([arXiv:1307.6188](https://arxiv.org/abs/1307.6188)) | 2013 | arXiv preprint | Direct Mathematical Transfer | SW1PerS: time-delay sliding-window embeddings + $H_1$ persistence quantifying periodicity |
| 24 | 3 | A. Alcalá-Alvarez & P. Padilla-Longoria, *A Framework for Topological Music Analysis (TMA)* ([arXiv:2204.09744](https://arxiv.org/abs/2204.09744)) | 2022 | arXiv preprint | Direct Mathematical Transfer | Score point-cloud persistent homology & chord simplicial complexes (Bach vs Armando Luna) |
| 25 | 3 | E. Heo, B. Choi, M. ock Kim, M. L. Tran, & J.-H. Jung, *Persistent Homology of Music Network with Three Different Distances*, *J. Math. Music* ([arXiv:2506.13595](https://arxiv.org/abs/2506.13595)) | 2025 | arXiv preprint | Direct Mathematical Transfer | Three weighted-graph path distances yielding provably nested persistence barcodes |
| 26 | 3 | G.-W. Wei, *Topological data analysis "hearing" the shapes of drums and bells* ([arXiv:2301.05025](https://arxiv.org/abs/2301.05025)) | 2023 | arXiv preprint | Direct Mathematical Transfer (Laplacians); Metaphor (Kac inversion of arbitrary music) | Persistent de Rham–Hodge theory & persistent topological Laplacians linked to Zenghouyi bells |
| 27 | 3 | O. A. Agustín-Aquino, J. S. Arias-Valero, & E. Ruiz Hernández, *A Categorical Generalization of Counterpoint* ([arXiv:1810.00312](https://arxiv.org/abs/1810.00312)) | 2018 | arXiv preprint | Pure Structural Metaphor (audio); Direct (symbolic topos rules) | Generalizes Guerino/Mazzola counterpoint dichotomies & quasipolarities to arbitrary toposes |
| 28 | 3 | V. Lostanlen & S. Mallat, *Wavelet Scattering on the Pitch Spiral*, DAFx-15 ([arXiv:1601.00287](https://arxiv.org/abs/1601.00287)) | 2016 | arXiv preprint | Direct Mathematical Transfer | Wavelet modulus cascade over time, log-frequency & octave index; shift-stable timbre features |
| 29 | 3+ | K. Li, H. Cho, R. Norte, & D. Shin, *Quasicrystal Architected Nanomechanical Resonators via Data-Driven Design* ([arXiv:2604.07379](https://arxiv.org/abs/2604.07379)) | 2026 | arXiv preprint | Reduced-Order / Toy Model (when scaled to audio modal matrix) | 12-fold dodecagonal quasicrystal soft-clamping stopbands ($Q_m\sim 10^7$ numerically at MHz) |
| 30 | 3+ | Z. Liu, X. Zhu, Z. G. Zhang, W. M. Zhang, X. Chen, Y. Q. Yang, R. W. Peng, M. Wang, J. Li, & H.-W. Wu, *Direct Observation of k-Gaps in Dynamically Modulated Phononic Time Crystal* ([arXiv:2505.07160](https://arxiv.org/abs/2505.07160)) | 2025 | arXiv preprint | Pure Structural Metaphor / Creative Seed (audio wave-filter analog) | Quasiperiodic temporal modulation creates momentum bandgaps ($k$-gaps) and parametric amplification |
| 31 | 3+ | R. Sebastian, S. O'Keefe, & M. A. Trefzer, *Direct Raw Audio Signal Processing via Reservoir Computing: An Investigation into "Feature-Free" Architectures* ([arXiv:2606.21335](https://arxiv.org/abs/2606.21335)) | 2026 | arXiv preprint | Direct Mathematical Transfer (classification / nonlinear filter) | Parallel deep Echo State Networks directly on raw waveforms beating sequential/shallow ESNs |
| 32 | 3+ | N. Chazaridis, M. Belal, R. Mestre, T. J. Norman, & C. Evers, *Koopman Regularized Deep Speech Disentanglement for Speaker Verification* ([arXiv:2603.05577](https://arxiv.org/abs/2603.05577)) | 2026 | arXiv preprint | Reduced-Order / Architectural Transfer | Multi-step Koopman operator module separating slow identity traits from fast content dynamics |

*Count*: **32 verified primary sources** (29 open arXiv preprints, 1 publisher DOI record, 2 bibliographic/abstract-only classic papers). Plus 3 cross-references to existing `LEDGER.md` entries (`FM-2026-01`, `FM-2026-03`, `FM-2026-05`).

---

## Pillar 1: Riemann — All Three Faces in Music & Sound

"Riemann" actually names **three distinct branches of mathematics** with completely different acoustic payoffs. Conflating them muddies research claims, so we separate them strictly.

### 1A. Riemann Zeta, Primes, Fractal Strings & Quantum Zeros

- **Explicit-formula duality (Berry 2012)**: Under the Riemann Hypothesis ($\rho_n = \frac{1}{2} + i\gamma_n$), the Chebyshev prime-counting function obeys the Riemann–von Mangoldt explicit formula, whose oscillatory heart in log-time $u = \ln x$ is a cosine superposition over imaginary parts $\gamma_n$:
  $$\psi(x) = x - \sum_{\rho}\frac{x^{\rho}}{\rho} - \ln(2\pi) - \tfrac{1}{2}\ln(1 - x^{-2}) \;\Longrightarrow\; \text{oscillations} \sim \sum_{n}\frac{\cos(\gamma_n u)}{\sqrt{\tfrac{1}{4}+\gamma_n^2}}.$$
  Berry's *auditory complementarity* emphasizes that sharp prime-power "clicks" in $x$ and harmonic tones at frequencies $\gamma_n$ in $\ln x$ are Fourier duals — turning primes into tones yields a sparse impulse train, while turning zeros into partials produces a spectrum whose *envelope* beats at prime logarithms.
- **Spectral repulsion (Montgomery–Odlyzko / GUE) — genuine sonic payoff!** Normalized consecutive zeta-zero spacings follow the Gaussian Unitary Ensemble pair correlation:
  $$R_2(s) = 1 - \left(\frac{\sin(\pi s)}{\pi s}\right)^2, \qquad R_2(0) = 0.$$
  Why does this matter acoustically? Compare three modal-ratio generators at equal mean spacing:
  1. **Poisson (independent random)** ($R_2(s)=1$): modes clump near $\Delta f \to 0$, producing slow muddy beating and accidental unisons.
  2. **Rigid uniform (harmonic / linear)**: constant spacing creates metallic comb-like ringing.
  3. **GUE-repelled (or Dyson-log-gas finite approximation / first $M$ tabulated $\gamma_n$)**: **no clumping** ($R_2 \propto s^2$ near 0), yet non-repeating inharmonic sheen — an ideal bell/plate/pad modal distribution! *Honest tag*: using tabulated $\gamma_n$ (or a finite $M\times M$ GUE random Hermitian matrix) for modal ratios is a **Direct Mathematical Transfer of random-matrix eigenvalue repulsion**, NOT a statement about RH!
- **Fractal strings & complex dimensions (Lapidus, `arXiv:1505.01548`)**: For a 1D fractal string $\mathcal{L} = (\ell_j)_{j=1}^\infty$ of open intervals, the geometric zeta function $\zeta_{\mathcal{L}}(s) = \sum_{j=1}^\infty \ell_j^s$ combines with the Riemann zeta function in the spectral zeta function $\zeta_\nu(s) = \zeta_{\mathcal{L}}(s)\zeta(s)$ (under standard Dirichlet normalization). Poles $\omega \in \mathcal{D}_{\mathcal{L}}$ ("complex dimensions") enter explicit counting formulas as $\varepsilon^{1-\omega}$, so complex conjugate pairs $D \pm i\mathbf{p}$ produce **log-periodic oscillations** $\varepsilon^{1-D}\cos(\mathbf{p}\ln\varepsilon + \phi)$. *Audio transfer*: finite truncated Cantor-string lengths supply self-similar modal banks, while complex-dimension phases supply **log-periodic decay envelopes** (shimmering "echoes of scale" rather than plain exponential $e^{-\alpha t}$). *Non-claim*: finite truncated strings cannot probe the critical line $\operatorname{Re}(s)=\tfrac{1}{2}$ or verify Lapidus's RH spectral-operator equivalence.
- **Wave-optical prime sieves (Petersen et al., `arXiv:1812.04203`)**: Shows simple superpositions of identical waves produce amplitude zeros and phase singularities at prime integer momenta, acting as a physical Sieve of Eratosthenes (and encoding divisor-function amplitudes and Gaussian/twin primes). *Audio transfer*: **wave-interference harmonic masking** — summing low-order sub-harmonic comb waves to carve prime-selective (or divisor-weighted) spectral notches directly inside an additive synth without branching integer-math logic. *Honest note*: in software, classical trial division is vastly cheaper for enumerating primes; the wave sieve's value is *smooth, continuous morphing* as phase/aperture width sweeps across integer ratios!
- **Floquet-driven trapped ion (He et al., `arXiv:2102.06936`)**: Demonstrates coherent freezing of a periodically driven qubit at zeros of $\operatorname{Re}\zeta(s)$ via tailored microwave waveforms — a striking Hilbert–Pólya-inspired analog simulator, **Pure Structural Metaphor / Creative Seed** for audio (e.g., periodic Floquet modulation gates that "freeze" an oscillator's detuning when a control ratio crosses a zero of a finite truncated Dirichlet sum $\sum_{n=1}^N (-1)^{n-1} n^{-s}$).
- **Just-Intonation Complexity (Ryan, `arXiv:1603.08904`)**: Concrete, immediately implementable number theory! Every rational chord scaled to coprime integers $(a_1,\dots,a_k)$ has transposition-invariant **Complexity** $C = \operatorname{lcm}(a_1,\dots,a_k) / \gcd(a_1,\dots,a_k)$ whose divisors form a poset inside a $p$-limit prime lattice. This pairs cleanly with existing `oracle.rs` symbolic harmonic audits and `band.rs` chord scoring.
- **Link to `FM-2026-05` ([LEDGER.md](frontier_math/LEDGER.md))**: Alpöge & Claude's Nov 2026 Lean RH/GRH formal proof relies on automorphic forms and chains of theta lifts. BangerLab's queued `GENESIS-THETA-01` extracts *only* finite truncated theta-series $\vartheta(\tau) = \sum_{n=-N}^N q^{n^2}$ and lattice-sum rhythmic/pitch weights — zero claim of reproducing the proof machinery.

> **Brutal honesty check on 1A**: Does RH *improve* audio synthesis? No. Audio operates on finite durations, finite Nyquist bands, and `f32`/`f64` precision where the difference between $\operatorname{Re}(\rho)=0.5$ and $0.5001$ is irrelevant. What *does* genuinely help synthesis are **specific finite tools neighboring RH**: GUE/log-gas **spectral repulsion**, **log-periodic Cantor envelopes**, **continuous interference masks**, **integer $p$-limit chord complexity**, and **finite theta sums**.

### 1B. Riemannian Geometry, Hyperbolic Surfaces & Hyperbolic Embeddings

- **Spectral synthesis on Riemannian manifolds (Iosevich, Mayeli, & Wyman, `arXiv:2603.21451`)**: Studies quantitative spectral synthesis — reconstructing or bounding measures supported on thin subsets using Laplace–Beltrami eigenfunctions ($\Delta_g \phi_k = -\lambda_k \phi_k$). Crucially, success depends *sharply* on curvature and geometry: broad quantitative synthesis holds on the flat **torus** $\mathbb{T}^d$, whereas rigidity and failure appear on the positively curved **sphere** $\mathbb{S}^d$. *Musical lesson*: modal support rules that behave gracefully in flat periodic pitch-class space ($\mathbb{T}^1$ / $\mathbb{T}^2$) can suffer localization/non-uniqueness pathology on curved spherical/binaural parameterizations — a sharp theoretical warning for inverse synthesis (`atlas.rs`).
- **The Hyperbolic Marimba (Battista & Souto, `arXiv:2604.27990`)**: Turns Kac's classic spectral-geometry question (*"Can you hear the shape of a drum?"*) into a concrete **symbolic melody instrument**: equip a hyperbolic surface $X$ with a simple multicurve $\Gamma$ whose arcs are labeled with pitches; fire a geodesic across $X$ and trigger a note at each transverse crossing of $\Gamma$. Because hyperbolic geodesic flow is chaotic (Anosov, exponentially diverging trajectories yet globally deterministic), slightly perturbed initial angles generate organically related then diverging non-repeating melodies — *exact* finite arithmetic on the Poincaré disk $\mathbb{D}$ (geodesics = Euclidean circles orthogonal to $|z|=1$)! A rare **Direct Mathematical Transfer** that is genuinely playable.
- **Hyperbolic embeddings (Schmeier et al. `arXiv:1907.12378`; Wada et al. `arXiv:2507.20624`)**: In the Poincaré ball $\mathbb{B}^n$ with metric
  $$ds^2 = \frac{4\|dx\|^2}{(1-\|x\|^2)^2}, \qquad d_{\mathbb{B}}(u,v) = \operatorname{arcosh}\!\left(1 + \frac{2\|u-v\|^2}{(1-\|u\|^2)(1-\|v\|^2)}\right),$$
  volume grows exponentially with radius — ideal for **trees and non-commutative operator sequences**.
  - `1907.12378` embeds music *catalog hierarchies* (genres/artists/playlists) — **do not mis-cite this as a harmonic/Tonnetz chord embedding**! Standard Western voice-leading spaces are toroidal/orbifold (Tymoczko), not negatively curved.
  - `2507.20624` embeds **ordered audio effect chains** (distortion → chorus ≠ chorus → distortion) into hyperbolic space, capturing non-commutativity and exponential branching — *directly applicable* to organizing BangerLab's `graph.rs` / `modular/` patch evolution trees!

### 1C. Information Geometry: Fisher–Rao & Wasserstein–Fisher–Rao

- **Fisher–Rao distance in Gaussian noise (Florin, `arXiv:2505.14611`)**: Maps finite-energy bandlimited waveforms $s_\theta(t)$ observed in additive Gaussian noise onto a statistical manifold equipped with the Fisher information metric $g_{ij}(\theta) = \mathbb{E}[\partial_i \ln p_\theta \cdot \partial_j \ln p_\theta]$. Unlike raw $L^2$ waveform distance or naive log-spectral distance (LSD), Fisher–Rao is **reparameterization-invariant** and directly ties parameter-space step sizes to **statistical distinguishability at the noise floor**. *Payoff*: calibrating step sizes when mutating `(gap, cutoff, curvature)` of `SpectralCurve` or testing whether two evolved `Equation` candidates are genuinely distinguishable under quantization/air noise.
- **Wasserstein–Fisher–Rao (WFR) / Hellinger–Kantorovich metric (Chizat et al., `arXiv:1506.06430`)**: Bridges pure optimal transport (mass conservation, frequency gliding) and Fisher–Rao (local birth/death, crossfading) via a Benamou–Brenier continuity equation with a source rate $\zeta_t$:
  $$\partial_t \rho_t + \nabla \cdot (\rho_t v_t) = \zeta_t \rho_t, \qquad \mathrm{WFR}^2_\delta(\mu_0,\mu_1) = \inf \int_0^1 \int \left(\|v_t\|^2 + \frac{1}{\delta^2}\zeta_t^2\right) d\rho_t\,dt.$$
  *Why this beats pure 1D Wasserstein for audio*: pure $W_2$ forces equal total mass and smears energy across huge frequency gaps (e.g., dragging a 4 kHz hi-hat transient down into a 110 Hz bass fundamental). With scale parameter $\delta$ (e.g., $\delta \approx 0.5\text{–}1.5\text{ octaves}$), partials **closer than $\sim\pi\delta$ glide smoothly** (portamento), while distant unmatched partials **fade out / birth smoothly** (Fisher–Rao) — unifying crossfading and audio transport into one exact geodesic!

---

## Pillar 2: Navier–Stokes, Turbulence Shell Models & Aeroacoustic Vortex Sound

### 2A. Audit of Existing `SpectralCascade` (`FM-2026-01`) vs Sabra & Helical Shell Models

Inspecting [primitives.rs](../../crates/bangerlab/src/frontier/primitives.rs) directly:
- `triad_rhs` computes a skew-symmetric triad coupling with linear gain `g = coupling * (1.0 + 0.15 * n as f64)`:
  $$\dot u_n = -g_n u_{n+1}^* u_{n+2} + g_{n-1}\varepsilon\, u_{n-1}^* u_{n+1} + g_{n-2}(1-\varepsilon)\, u_{n-2} u_{n-1}$$
  (shifted index notation per loop iteration in `primitives.rs`), conserving total energy $E = \frac{1}{2}\sum_n |u_n|^2$ under inviscid RK4.
- **Exact gaps relative to canonical turbulence shell models**:
  1. Frequencies/wavenumbers scale algebraically (`root_hz * (n+1)^stretch`) with linear gain `1 + 0.15*n`, rather than geometric octaves $k_n = k_0 \lambda^n$ ($\lambda = 2$).
  2. The GOY-like conjugation pattern lacks **phase-shift invariance**, producing spurious **period-3 oscillations** across adjacent shell triples.
  3. It tracks only **one** inviscid quadratic invariant (energy $E$), lacking a second helicity-like invariant $H$.

The **Sabra shell model** (L'vov, Podivilov, & Procaccia, `arXiv:chao-dyn/9804036`) fixes (1)–(3) cleanly:
$$\left(\frac{d}{dt} + \nu k_n^2\right) u_n = i\bigl(a k_{n+1} u_{n+2} u_{n+1}^* + b k_n u_{n+1} u_{n-1}^* - c k_{n-1} u_{n-1} u_{n-2}\bigr) + f_n,$$
with $a + b + c = 0$ guaranteeing exact inviscid energy conservation $E = \sum_n |u_n|^2$. Setting $a = 1,\, b = -0.5,\, c = -0.5$ with $k_n = k_0 2^n$ simultaneously conserves the 3D-like sign-indefinite **helicity** $H = \sum_n (-1)^n k_n |u_n|^2$.

| Property | 2D Navier–Stokes | 3D Navier–Stokes | Sabra Shell Model (`a=1,b=-½,c=-½`) | BangerLab `SpectralCascade` |
|---|---|---|---|---|
| 1st inviscid invariant | Energy $E = \sum \|u\|^2$ | Energy $E = \sum \|u\|^2$ | Energy $E = \sum \|u_n\|^2$ | Energy $\tfrac{1}{2}\sum \|u_n\|^2$ |
| 2nd inviscid invariant | Positive **enstrophy** $Z = \sum k^2\|u\|^2$ | Sign-indefinite **helicity** $H = \sum (-1)^n k\|u\|^2$ | Helicity $H = \sum (-1)^n k_n\|u_n\|^2$ | None enforced |
| Cascade direction | Inverse energy (to large scales) + forward enstrophy | Forward energy (to small scales) | Forward energy + intermittent bursts | Forward energy (bounded by `energy_cap = 4.0`) |
| Period-3 artifact | N/A | N/A | Eliminated via phase-conjugate form | Present (GOY-like conjugation) |
| Epistemic tier | Full PDE (global regularity proved) | Full PDE (Clay problem / `FM-2026-01` under review) | **Reduced-Order / Toy Model** | **Reduced-Order / Toy Model** |

### 2B. Kolmogorov $k^{-5/3}$ Spectrum vs Noise Colors & Intermittency

In the inertial range of homogeneous isotropic 3D turbulence, the energy spectrum obeys Kolmogorov's 1941 (K41) law:
$$E(k) \propto \varepsilon^{2/3} k^{-5/3} \quad (\approx -5.02\text{ dB/octave}).$$
Compare directly against standard synthesis noise colors:
- **White noise**: $k^{0}$ ($0\text{ dB/oct}$)
- **Pink ($1/f$) noise**: $k^{-1}$ ($-3.01\text{ dB/oct}$)
- **Kolmogorov turbulence**: $k^{-5/3}$ ($-5.02\text{ dB/oct}$) — sits between pink and brown!
- **Brown(ian) noise**: $k^{-2}$ ($-6.02\text{ dB/oct}$)

*Why spectral slope alone is NOT turbulence*: Gaussian filtered noise at $-5\text{ dB/oct}$ lacks **phase coherence and intermittency**. As Biferale & Kerr (`arXiv:chao-dyn/9508007`), De Pietro, Mailybaev, & Biferale (`arXiv:1608.00742`), and de Wit et al. (`arXiv:2402.02994`) establish, the second inviscid invariant and self-similar **instantons** traveling across shells generate **heavy-tailed, bursty energy pulses** that steepen/flatten structure-function exponents anomalously (with de Wit et al. probing up to 24th-order moments and finding asymptotic linear exponent scaling). Musically, **shell models are killer modulation and excitation drivers** (organic swells, crackling sweeps, unpredictable hi-hat/air bursts) precisely because their *temporal kurtosis* bursts non-Gaussianly — *not* because their average slope hits $-5\text{ dB/oct}$!

**Explicit non-claim**: Shell models exhibit finite-time *enstrophy* blowup in the inviscid limit (`arXiv:1608.00742`), and contain zero spatial geometry, vorticity stretching, or pressure projection. Neither `SpectralCascade` nor a future `SabraCascade` models physical fluid turbulence or provides evidence regarding 3D Navier–Stokes regularity (`FM-2026-01`).

### 2C. Aeroacoustic Analogies & Direct Bridge to `dsp/flue.rs`

1. **Lighthill (1952)** rearranges the exact compressible Navier–Stokes equations into an inhomogeneous wave equation with Lighthill's stress tensor $T_{ij}$:
   $$\frac{\partial^2 \rho'}{\partial t^2} - c_0^2 \nabla^2 \rho' = \frac{\partial^2 T_{ij}}{\partial x_i \partial x_j}.$$
   Free-jet turbulent mixing behaves acoustically like **quadrupoles**, scaling radiated power steeply with jet velocity ($\propto U^8$).
2. **Howe (1975) & Möhring (`arXiv:1009.3766`)**: At low Mach number (all wind instruments and whistles!), sound comes primarily from **unsteady vorticity $\boldsymbol{\omega}$ crossing streamlines near sharp edges** (the *vortex-sound* source $\nabla \cdot (\boldsymbol{\omega}\times \mathbf{u})$ driving stagnation enthalpy $B$). Möhring puts this on a self-adjoint convected wave equation with quadratic stability for subsonic flow and exact reciprocity — giving clean **dipolar** Aeolian tones ($\propto U^6$, shedding frequency $f \approx \mathrm{St}\,U / d$ with $\mathrm{St} \approx 0.2$ for cylinders).
3. **Tassawar et al. (`arXiv:2610.41467`) → exact comparison with [flue.rs](../../crates/bangerlab/src/dsp/flue.rs)**:
   - *What `flue.rs` already implements*: 3 wind-fed ranks (`RANKS = [0.5, 1.0, 2.0]`), 4-partial modal `Resonator` bank per pipe (odd harmonics for stopped sub-rank), convective jet delay `(0.25 / cycles - 0.5)`, nonlinear splitter `edge = ((2.65 + 0.55 * tone) * deflection + 0.35 * tone).tanh()`, and differentiated edge drive `wind * (edge - self.previous_edge) * self.scale`.
   - *What `arXiv:2610.41467` measures via 200+ 2D immersed-boundary DNS runs (no acoustic resonator)*: Stage I edge-tone locks at geometry-dominated **$\mathrm{St} \approx 0.07$** (nearly flat for $\mathrm{Re} \ge 330$ and across labium angles), while **mouth distance** is the *sole* parameter inducing a **Stage II** oscillation switch and inversely scaling Stage I frequency.
   - *Actionable gap*: `flue.rs` locks jet delay rigidly to `0.25 / cycles`, guaranteeing fundamental tracking without hydrodynamic Stage I → Stage II hysteresis or mouth-distance-driven chiff bifurcation. Adding an optional mouth-distance parameter `jet_strouhal_ratio` yields physically grounded recorder/flute overblowing transitions without any CFD!

---

## Pillar 3: Optimal Transport, TDA, Category Theory, Wavelet Scattering & Bonus Frontiers

### 3A. Optimal Transport for Audio Morphing

- **1D Audio Transport (Henderson & Solomon, `arXiv:1906.06763`)**: Treats instantaneous magnitude spectra as 1D nonnegative measures over frequency. Linear crossfading `(1-t) A + t B` produces a *bimodal ghost* (two separate pitches audible simultaneously). Exact 1D $W_2$ displacement interpolation via inverse CDFs $F_A^{-1}(q), F_B^{-1}(q)$ transports mass at quantile $q$ to frequency $(1-t)F_A^{-1}(q) + t F_B^{-1}(q)$ — producing a **generalized polyphonic portamento** in $O(K\log K)$ time with exact mass conservation.
- **2D Unbalanced Spectrogram Barycenters (Valdivia et al., `arXiv:2502.15430`)**: Moves from frame-by-frame to *global* time-frequency spectrograms using **unbalanced optimal transport (UOT)** barycenters with a structured cost suppressing absurd long-range time jumps, plus phase reconstruction. Directly complements Chizat et al.'s WFR metric (`arXiv:1506.06430`): BangerLab should keep exact 1D $W_2$/$W_1$ for real-time oscillator/modal-bank morphing, and explore 2D/1D **WFR** when morphing sounds with mismatched harmonic counts or differing loudnesses (e.g., snare burst → choir pad).

### 3B. Topological Data Analysis (TDA) & Category Theory

- **Metric topology of chords & rhythms (Budney & Sethares, `arXiv:1307.1201`)**: Applies persistent homology to chord and rhythmic point clouds under musical distance metrics, recovering the circle of notes, circle of fifths, and cyclic rhythmic repetition directly as persistent $H_1$ loops.
- **Signal time-delay topology (Perea & Harer, `arXiv:1307.6188`)**: *Sliding Windows and Persistence (SW1PerS)* embeds a 1D time series $x(t)$ into $\mathbb{R}^{d+1}$ via $(x(t), x(t+\tau), \dots, x(t+d\tau))$ and scores periodicity from maximum $H_1$ persistence — invariant to phase shift and smooth waveform distortion! Directly applicable as an **independent periodicity / quasiperiodicity detector** in `oracle.rs` (distinguishing crisp limit cycles, torus quasiperiodicity, and chaotic `RotatingNetwork` states without assuming harmonic FFT peaks!).
- **Symbolic score & weighted-graph barcodes (Alcalá-Alvarez & Padilla-Longoria, `arXiv:2204.09744`; Heo et al., `arXiv:2506.13595`)**: `2204.09744` builds pitch-time point clouds and chord simplicial complexes across Bach and Armando Luna; `2506.13595` computes persistent homology of weighted **music transition graphs** under three distinct path-based distances and proves strict barcode inclusion relations. *Direct upgrade path for [atlas.rs](../../crates/bangerlab/src/atlas.rs)*: `ScoreTopologyReport` already computes pitch-class transition graph eigenvalues (`fiedler_connectivity`, `spectral_gap`, `directed_asymmetry`, `transition_entropy_bits`). Adding $H_0/H_1$ barcodes under Heo et al.'s distances turns `atlas.rs` into a multi-scale loop/cadence analyzer!
- **Persistent topological Laplacians & bells (Wei, `arXiv:2301.05025`)**: Connects Mark Kac's *"shape of a drum"* question and ancient Chinese Zenghouyi chime bells to filtration sequences of **persistent Laplacians** and persistent de Rham–Hodge operators — where harmonic spectra detect topological Betti numbers while *non-harmonic* eigenvalues track geometric shape/metric change! Directly generalizes `atlas.rs`'s single-scale graph Laplacian.
- **Topos counterpoint (Agustín-Aquino, Arias-Valero, & Ruiz Hernández, `arXiv:1810.00312`)**: Lifts Mazzola/Guerino's mathematical counterpoint (dichotomies of consonances/dissonances, quasipolarities, closure operators) from $\mathbf{Set}$ into an arbitrary topos. *Honest tag*: **Pure Structural Metaphor / Creative Seed** for audio synthesis itself; **Direct Mathematical Transfer** *only* if implemented as a finite discrete counterpoint-checking rule engine parameterized by a microtonal consonance dichotomy (e.g., parameterized by Sethares dissonance minima). Note: there is no known perceptual benefit of general topos theory over explicit finite symmetry groups $\mathbb{Z}_N$ until a concrete musical task requires variable/presheaf consonance!

### 3C. Wavelet Scattering on the Pitch Spiral

- **Lostanlen & Mallat (`arXiv:1601.00287`)**: Extends the scattering transform (cascade of complex wavelet convolutions + modulus nonlinearity + low-pass averaging) onto the **3D pitch spiral**: time $t$, log-frequency $\log_2 f$ (chroma), and octave index. This linearizes pitch transpositions and spectral-envelope warps while remaining Lipschitz-stable to small time-frequency deformations — **zero learned weights, fully deterministic, offline-callable**. Directly suited to `oracle.rs` as a shift-invariant timbre descriptor replacing fragile raw spectral centroid / flatness metrics!

### 3D. Bonus 2025–2026 Frontiers: Quasicrystals, Time Crystals, Reservoir Computing & Koopman

- **2D Quasicrystal Resonators (Li et al., `arXiv:2604.07379`)**: Extends BangerLab's existing 1D `fibonacci_word` / `chain_modes` ([primitives.rs](../../crates/bangerlab/src/frontier/primitives.rs)) into 2D! Demonstrates soft-clamping phononic stopbands in a 12-fold dodecagonal quasicrystal ($Q_m \sim 10^7$ numerically at MHz). Transferable as a finite 2D aperiodic spring-mass graph Laplacian whose sparse high-$Q$ localized modes yield exotic bell/gong resonances (compare matched periodic square lattice at equal node count!).
- **Phononic Time Crystals & $k$-Gaps (Liu et al., `arXiv:2505.07160`)**: Quasiperiodic temporal modulation of medium stiffness opens **momentum gaps ($k$-gaps)** where acoustic energy amplifies parametrically instead of decaying. *Creative seed*: quasiperiodically modulating waveguide/FDN coupling coefficients at audio-adjacent sub-rates to create controlled breathing resonant blooms (hard-capped for stability!).
- **Parallel Deep Reservoir Computing on Raw Audio (Sebastian et al., `arXiv:2606.21335`)**: Demonstrates untrained parallel deep Echo State Networks classifying raw time-domain audio directly without MFCCs, beating shallow/sequential ESNs. Connects directly to `RotatingNetwork` in `primitives.rs`: a fixed orthogonal/contractive reservoir fed raw audio provides an ultra-cheap nonlinear transient/timbre feature extractor or resonant coloring bank.
- **Koopman Operator Disentanglement (Chazaridis et al., `arXiv:2603.05577`)**: Embeds speech dynamics into a lifted space where a linear multi-step Koopman operator governs temporal evolution, cleanly separating **slow speaker identity** from **fast linguistic content**. *Architectural blueprint* for `atlas.rs` inverse synthesis: separating slow *instrument body invariants* (modal ratios / `SpectralCurve`) from fast *excitation / phrase dynamics*.

---

## Epistemic Matrix & Non-Claims Summary

| Frontier Domain | What Transfers Cleanly | Tier | Explicit Non-Claim |
|---|---|---|---|
| **Zeta / Primes / GUE** (`1812.04203`, `1505.01548`, `2102.06936`, Berry 2012) | Tabulated $\gamma_n$ / GUE level repulsion; log-periodic Cantor envelopes; wave-interference masks | Metaphor (RH) / Direct (finite RMT & interference) | Audio experiments say nothing about RH, GRH, or Hilbert–Pólya; `FM-2026-05` Lean proof is not executed in DSP. |
| **JI Prime-Lattice Complexity** (`1603.08904`) | Exact `lcm/gcd` transposition-invariant chord complexity | Direct Mathematical Transfer | Does not capture roughness, critical bands, or listener preference alone. |
| **Hyperbolic Geometry** (`2604.27990`, `2507.20624`, `1907.12378`, `2603.21451`) | Exact Poincaré-disk geodesic melodies; hyperbolic effect-chain DAGs; manifold stability caveats | Direct Mathematical Transfer | Do not force toroidal/orbifold chord voice-leading into $\mathbb{H}^2$; catalog recs (`1907.12378`) ≠ harmony. |
| **Information Geometry & WFR** (`2505.14611`, `1506.06430`) | Fisher–Rao SNR distance; WFR glide+birth-death spectral geodesics | Direct Mathematical Transfer | Gaussian-noise assumption may misweight perceptual masking/loudness curves. |
| **Navier–Stokes Shell Models** (`chao-dyn/9804036`, `chao-dyn/9508007`, `1608.00742`, `2402.02994`) | Finite Sabra/helical energy+helicity ODE generating intermittent modulation bursts | Reduced-Order / Toy Model | Not 3D Navier–Stokes, no spatial vorticity, no Clay blowup claim (`FM-2026-01`). |
| **Aeroacoustics** (Lighthill 1952, Howe 1975, `1009.3766`, `2610.41467`) | Strouhal edge-tone scaling $\mathrm{St}\approx 0.07$ & Stage I→II mouth-distance transition | Direct Physical Ref → Toy in `flue.rs` | Real-time 1D pipe resonator does not simulate 2D/3D viscous vortex shedding or turbulence. |
| **Optimal Transport** (`1906.06763`, `2502.15430`) | Exact 1D $W_2$ portamento & 2D unbalanced barycenter morphing | Direct Mathematical Transfer | Phase reconstruction remains non-unique; percussive transients blur under excessive transport. |
| **TDA & Topos** (`1307.1201`, `1307.6188`, `2204.09744`, `2506.13595`, `2301.05025`, `1810.00312`) | Graph barcodes, SW1PerS periodicity, persistent Laplacians, finite dichotomy checks | Direct (discrete invariants) / Metaphor (topos audio) | Persistent homology of a finite score does not prove listener-perceived form or universal style laws. |
| **Scattering, Quasicrystals, RC/Koopman** (`1601.00287`, `2604.07379`, `2505.07160`, `2606.21335`, `2603.05577`) | Pitch-spiral features; 2D dodecagonal modal bank; raw-audio ESN; slow/fast Koopman split | Direct / Reduced-Order / Creative Seed (`k`-gap) | Finite 2D patch modes do not certify infinite Cantor spectra; `k`-gap modulation requires strict energy caps. |

---

## Ranked Top-6 Next Experiments for BangerLab

Ranked by **(musical & diagnostic payoff) / (implementation effort + risk)** using existing repo interfaces:

| Rank | Experiment | Target Module(s) | Mathematical Invariant | Matched Negative Control | Musical / Research Payoff | Effort |
|---|---|---|---|---|---|---|
| **1** | **Sabra Helical Cascade Driver & GUE-Repelled Modal Bank** | `frontier/primitives.rs` (complementing `SpectralCascade`), `frontier/lab_math.rs` (parallel prototype) | Inviscid RK4 drift $< 10^{-11}$ for $E$ and $< 10^{-10}$ for $H$ (`a=1,b=-0.5,c=-0.5`); GUE spacing $R_2(0)\to 0$ | Linear uncoupled shell bank (0% cascade transfer); Poisson & uniform modal spacing at matched mean frequency/energy | Burstier, non-period-3 turbulent modulation sweeps + clumping-free metallic/glass bell spectra (zero muddy unisons) | Small (1–2 days) |
| **2** | **1D Wasserstein–Fisher–Rao (WFR) Spectral Morph** | `frontier/` + `sampler.rs` / `dsp.rs` | Nonnegativity, exact mass/energy bound, $\delta\to\infty$ recovers pure 1D $W_2$ glide, $\delta\to 0$ recovers Hellinger/crossfade | Linear amplitude crossfade AND pure balanced 1D $W_2$ portamento at equal RMS | Seamless morph between mismatched instruments (e.g., plucked bell → bowed pad) without bimodal ghosts *or* absurd pitch sweeps | Small–Med (2–3 days) |
| **3** | **Hyperbolic Marimba Geodesic Sequencer** | `band.rs` / `crosstalk.rs` (new geodesic driver) | Exact Poincaré-disk isometry preservation; geodesic endpoints on $\partial\mathbb{D}$ to $<10^{-12}$; deterministic replay by seed angle | Markov chain matched to pitch-class transition entropy & note density; flat-torus linear geodesic | Deterministically evolving, non-repeating, butterfly-sensitive melodies with geometric harmonic phrasing (`2604.27990`) | Small (1–2 days) |
| **4** | **Edge-Tone Stage I/II Extension for `Flue`** | `dsp/flue.rs` | Finite bounded output $\le 1.2$, energy decay after valve close ($<3\%$), Stage I $\mathrm{St}\approx 0.07$ shift vs mouth distance | Existing fixed `0.25/cycles` `Flue` at matched wind pressure and chiff noise | Expressive recorder/flute overblowing hysteresis, mouth-distance breathiness, and wind-driven harmonic jumps (`2610.41467`) | Small (1 day) |
| **5** | **SW1PerS Periodicity + Persistent Graph-Laplacian Barcodes** | `atlas.rs` & `oracle.rs` | Barcode inclusion theorems of `2506.13595`; phase-shift invariance of SW1PerS $H_1$ persistence (`1307.6188`) | FFT peak-ratio baseline + single-scale `ScoreTopologyReport` on `Kinetic` vs `ExpressivePhrase` vs `cond-stagnant-loop-control` | Catches quasiperiodic/chaotic audio loops & multi-scale harmonic cycles invisible to FFT or entropy alone | Medium (3–4 days) |
| **6** | **2D Dodecagonal Quasicrystal Resonator + Pitch-Spiral Scattering Audit** | `frontier/primitives.rs` + `oracle.rs` | Symmetric graph-Laplacian residual $<10^{-10}$, modal orthogonality, scattering transposition Lipschitz bound | Equal-node periodic 2D square lattice at matched mean eigenfrequency; current 10D `AudioEvaluation` vector | Exotic soft-clamped aperiodic gong/plate timbre (`2604.07379`) + shift-stable zero-training timbre descriptor (`1601.00287`) | Medium (4–5 days) |

*Listening guardrail (per `AGENTS.md`)*: Every implemented audio experiment above must be evaluated through multimodal stereo listening separately from signal metrics, with a fresh `/sdcard/Download/BangerLab/` study folder and level-matched randomized A/B controls.
