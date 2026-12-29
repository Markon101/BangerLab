# Living Mathematics Extended: Wave-2 Research Foundation & Verified Prototype Kernels

**Date:** 2026-12-29  
**Scope:** Extends BangerLab's verified mathematical synthesis foundation beyond [FRONTIER_MATH_SYNTHESIS_SURVEY.md](FRONTIER_MATH_SYNTHESIS_SURVEY.md) (32 sources) and [lab_math.rs](../../crates/bangerlab/src/frontier/lab_math.rs) (Sethares sensory dissonance, 1D Wasserstein optimal transport, Sabra helical turbulence cascade, Kuramoto groove entrainment) into six extended mathematical domains and four portable, zero-`unsafe`, `f64`-precision prototype kernels in [extended_math.rs](../../crates/bangerlab/src/frontier/extended_math.rs) with independent test verification in [tests/extended_math.rs](../../crates/bangerlab/tests/extended_math.rs).

---

## Epistemic Classification Key

Every derivation, claim, and musical coupling in this document carries an explicit epistemic tag:

| Tag | Meaning | Permitted Claim in BangerLab |
|---|---|---|
| `[direct-transfer]` | Exact finite mathematical object (Riemannian metric, geodesic, discrete gradient, Union-Find homology, or finite-difference operator) executed numerically in Rust within declared tolerances. | Verified axioms, conservation bounds, metric inequalities, stability theorems, and controlled A/B measurements on declared inputs. |
| `[reduced-order]` | Low-dimensional or discretized dynamical proxy preserving selected qualitative invariants (e.g., 1D spike autosolitons, 1-DOF nonlinear hardening, finite-shell intermittency). | Useful synthesis/modulation behavior and exact invariants of the *discrete proxy* — **never** equivalence to infinite-dimensional continuum PDEs or full multi-physics instruments. |
| `[speculative]` | Plausible mathematical-musical coupling whose perceptual or compositional benefit is currently unverified and must pass controlled ablations and multimodal stereo listening tests. | Testable research hypothesis with explicit falsification criteria and matched negative controls. |
| `[creative-metaphor]` | Structural analogy borrowed from deep mathematics (e.g., Riemann Hypothesis spectral intuition, Hilbert–Pólya operators) used strictly as generative inspiration. | Aesthetic/structural inspiration and reproducible seeded behavior — **never** mathematical evidence about the source conjecture. |

---

## Citation Verification & Disambiguation Guardrails

All **30 new primary sources** cataloged below were individually verified on 2026-12-29 against `arxiv.org`, `hal.science`, and publisher DOI records (confirming exact identifier, authors, title, and publication year). Companion citations already verified in [FRONTIER_MATH_SYNTHESIS_SURVEY.md](FRONTIER_MATH_SYNTHESIS_SURVEY.md) are cross-referenced explicitly rather than silently duplicated.

**Recorded ID traps (do not re-introduce):**
- From Wave 1 ([FRONTIER_MATH_SYNTHESIS_SURVEY.md](FRONTIER_MATH_SYNTHESIS_SURVEY.md)):
  - `arXiv:1903.03370` is high-energy physics (Adam et al.), *not* Petersen et al.'s wave-optical prime sieve ([`arXiv:1812.04203`](https://arxiv.org/abs/1812.04203)).
  - `arXiv:1307.6188` is Perea & Harer's *Sliding Windows and Persistence*, *not* Budney & Sethares's *Topology of Musical Data* ([`arXiv:1307.1201`](https://arxiv.org/abs/1307.1201)).
  - `arXiv:2601.03211` is enterprise search labeling (Kang et al.), *not* Agustín-Aquino et al.'s categorical counterpoint ([`arXiv:1810.00312`](https://arxiv.org/abs/1810.00312)).
- Caught during Wave 2 verification (2026-12-29):
  - Falaize & Hélie (2016) in *Applied Sciences* 6(10), 273 has verified HAL record [`hal-01390501`](https://hal.science/hal-01390501) and DOI [`10.3390/app6100273`](https://doi.org/10.3390/app6100273) (do *not* use mismatched search-snippet IDs such as `hal-01385458` or *Electronics* ISSN `2079-9292`).
  - Bourgade & Keating (2013) *Quantum Chaos, Random Matrix Theory, and the Riemann $\zeta$-function* is a Birkhäuser Poincaré Seminar chapter with **no direct arXiv ID**; do not invent one.

---

## Verified Extended Primary Literature Catalog (30 New Primary Sources)

Access scope: **20 open-access arXiv preprints**, **2 open-access HAL / MDPI records**, and **8 explicitly flagged paywalled foundational records**.

| # | Domain | Verified Citation & Link | Year | Access Scope | Primary Epistemic Tag |
|---|---|---|---|---|---|
| 1 | 1. Hyperbolic | M. Nickel & D. Kiela, *Poincaré Embeddings for Learning Hierarchical Representations* ([`arXiv:1705.08039`](https://arxiv.org/abs/1705.08039)) | 2017 | Open access (arXiv) | `[direct-transfer]` |
| 2 | 1. Hyperbolic | O.-E. Ganea, G. Bécigneul, & T. Hofmann, *Hyperbolic Neural Networks* ([`arXiv:1805.09112`](https://arxiv.org/abs/1805.09112)) | 2018 | Open access (arXiv) | `[direct-transfer]` |
| 3 | 1. Hyperbolic | M. Nickel & D. Kiela, *Learning Continuous Hierarchies in the Lorentz Model of Hyperbolic Geometry* ([`arXiv:1806.03417`](https://arxiv.org/abs/1806.03417)) | 2018 | Open access (arXiv) | `[direct-transfer]` |
| 4 | 1. Hyperbolic | D. Tymoczko, *The Geometry of Musical Chords*, *Science* 313(5783), 72–74 ([`DOI:10.1126/science.1126287`](https://doi.org/10.1126/science.1126287)) | 2006 | Paywalled publisher record | `[direct-transfer]` (orbifold boundary check) |
| 5 | 2. Fisher–Rao | F. Nielsen, *An elementary introduction to information geometry* ([`arXiv:1808.08271`](https://arxiv.org/abs/1808.08271); *Entropy* 22(10), 1100, 2020) | 2018 | Open access (arXiv / MDPI) | `[direct-transfer]` |
| 6 | 2. Fisher–Rao | H. K. Miyamoto, F. C. C. Meneghetti, J. Pinele, & S. I. R. Costa, *On Closed-Form Expressions for the Fisher–Rao Distance* ([`arXiv:2304.14885`](https://arxiv.org/abs/2304.14885)) | 2023 | Open access (arXiv) | `[direct-transfer]` |
| 7 | 2. Fisher–Rao | F. Nielsen, *A numerical approximation method for the Fisher-Rao distance between multivariate normal distributions* ([`arXiv:2302.08175`](https://arxiv.org/abs/2302.08175)) | 2023 | Open access (arXiv) | `[direct-transfer]` |
| 8 | 2. Fisher–Rao | F. Nielsen, *Fisher-Rao distance and pullback SPD cone distances between multivariate normal distributions* ([`arXiv:2307.10644`](https://arxiv.org/abs/2307.10644)) | 2023 | Open access (arXiv) | `[direct-transfer]` |
| 9 | 3. Zeta / Primes | G. Sierra, *The Riemann zeros as spectrum and the Riemann hypothesis* ([`arXiv:1601.01797`](https://arxiv.org/abs/1601.01797)) | 2016 | Open access (arXiv) | `[creative-metaphor]` |
| 10 | 3. Zeta / Primes | G. A. Hiary & A. M. Odlyzko, *Numerical study of the derivative of the Riemann zeta function at zeros* ([`arXiv:1105.4312`](https://arxiv.org/abs/1105.4312)) | 2011 | Open access (arXiv) | `[direct-transfer]` (finite spectral stats) |
| 11 | 3. Zeta / Primes | J. P. Keating & N. C. Snaith, *Random Matrix Theory and $\zeta(1/2+it)$*, *Commun. Math. Phys.* 214, 57–89 | 2000 | Paywalled publisher record | `[direct-transfer]` (RMT repulsion) / `[creative-metaphor]` (RH) |
| 12 | 3. Zeta / Primes | P. Bourgade & J. P. Keating, *Quantum Chaos, Random Matrix Theory, and the Riemann $\zeta$-function*, in *Chaos: Poincaré Seminar 2010*, Prog. Math. Phys. 66, Birkhäuser, pp. 125–168 | 2013 | Paywalled book chapter (no arXiv ID) | `[creative-metaphor]` (RH) / `[direct-transfer]` (GUE kernel) |
| 13 | 4. Port-Hamiltonian | A. Falaize & T. Hélie, *Passive Guaranteed Simulation of Analog Audio Circuits: A Port-Hamiltonian Approach*, *Applied Sciences* 6(10), 273 ([`DOI:10.3390/app6100273`](https://doi.org/10.3390/app6100273) / [`hal-01390501`](https://hal.science/hal-01390501)) | 2016 | Open access (MDPI & HAL) | `[direct-transfer]` |
| 14 | 4. Port-Hamiltonian | A. Falaize & T. Hélie, *Passive simulation of the nonlinear port-Hamiltonian modeling of a Rhodes Piano*, *J. Sound Vib.* 390, 289–309 ([`DOI:10.1016/j.jsv.2016.11.008`](https://doi.org/10.1016/j.jsv.2016.11.008) / [`hal-01470949`](https://hal.science/hal-01470949)) | 2017 | Open access record (HAL; journal paywalled) | `[direct-transfer]` / `[reduced-order]` |
| 15 | 4. Port-Hamiltonian | E. Celledoni & E. H. Høiseth, *Energy-Preserving and Passivity-Consistent Numerical Discretization of Port-Hamiltonian Systems* ([`arXiv:1706.08621`](https://arxiv.org/abs/1706.08621)) | 2017 | Open access (arXiv) | `[direct-transfer]` |
| 16 | 4. Port-Hamiltonian | S. Bilbao, M. Ducceschi, & F. Zama, *Explicit Exactly Energy-conserving Methods for Hamiltonian Systems* ([`arXiv:2206.12391`](https://arxiv.org/abs/2206.12391); *J. Comput. Phys.* 472, 2023) | 2022 | Open access (arXiv) | `[direct-transfer]` |
| 17 | 4. Port-Hamiltonian | M. Ducceschi & S. Bilbao, *Simulation of the Geometrically Exact Nonlinear String via Energy Quadratisation* ([`arXiv:2112.15008`](https://arxiv.org/abs/2112.15008); *J. Sound Vib.* 534, 2022) | 2021 | Open access (arXiv) | `[direct-transfer]` / `[reduced-order]` |
| 18 | 4. Port-Hamiltonian | A. van der Schaft & D. Jeltsema, *Port-Hamiltonian Systems Theory: An Introductory Overview*, *Found. Trends Syst. Control* 1(2–3) ([`DOI:10.1561/2600000002`](https://doi.org/10.1561/2600000002)) | 2014 | Paywalled publisher record | `[direct-transfer]` |
| 19 | 4. Port-Hamiltonian | R. I. McLachlan, G. R. W. Quispel, & N. Robidoux, *Geometric integration using discrete gradients*, *Phil. Trans. R. Soc. Lond. A* 357, 1021–1045 ([`DOI:10.1098/rsta.1999.0363`](https://doi.org/10.1098/rsta.1999.0363)) | 1999 | Paywalled publisher record | `[direct-transfer]` |
| 20 | 5. Persistent Homology | G. Carlsson & F. Mémoli, *Persistent Clustering and a Theorem of J. Kleinberg* ([`arXiv:0808.2241`](https://arxiv.org/abs/0808.2241)) | 2008 | Open access (arXiv) | `[direct-transfer]` |
| 21 | 5. Persistent Homology | F. Chazal & B. Michel, *An introduction to Topological Data Analysis: fundamental and practical aspects for data scientists* ([`arXiv:1710.04019`](https://arxiv.org/abs/1710.04019); *Front. Artif. Intell.* 2021) | 2017 | Open access (arXiv) | `[direct-transfer]` |
| 22 | 5. Persistent Homology | U. Bauer, *Ripser: efficient computation of Vietoris-Rips persistence barcodes* ([`arXiv:1908.02518`](https://arxiv.org/abs/1908.02518); *J. Appl. Comput. Topol.* 2021) | 2019 | Open access (arXiv) | `[direct-transfer]` |
| 23 | 5. Persistent Homology | M. G. Bergomi & A. Portaluri, *Modes in modern music from a topological viewpoint* ([`arXiv:1309.0687`](https://arxiv.org/abs/1309.0687)) | 2013 | Open access (arXiv) | `[direct-transfer]` |
| 24 | 5. Persistent Homology | M. G. Bergomi, A. Baratè, & B. Di Fabio, *Towards a topological fingerprint of music* ([`arXiv:1602.00739`](https://arxiv.org/abs/1602.00739); LNCS 9667, pp. 88–100) | 2016 | Open access (arXiv) | `[direct-transfer]` |
| 25 | 5. Persistent Homology | D. Cohen-Steiner, H. Edelsbrunner, & J. Harer, *Stability of Persistence Diagrams*, *Discrete Comput. Geom.* 37, 103–120 ([`DOI:10.1007/s00454-006-1276-5`](https://doi.org/10.1007/s00454-006-1276-5)) | 2007 | Paywalled publisher record | `[direct-transfer]` |
| 26 | 6. Reaction–Diffusion | J. E. Pearson, *Complex Patterns in a Simple System* ([`arXiv:patt-sol/9304003`](https://arxiv.org/abs/patt-sol/9304003); *Science* 261(5118), 189–192) | 1993 | Open access (arXiv) | `[reduced-order]` |
| 27 | 6. Reaction–Diffusion | C. B. Muratov & V. V. Osipov, *Spike autosolitons in the Gray-Scott model* ([`arXiv:patt-sol/9804001`](https://arxiv.org/abs/patt-sol/9804001)) | 1998 | Open access (arXiv) | `[reduced-order]` |
| 28 | 6. Reaction–Diffusion | A. L. Krause, E. A. Gaffney, P. K. Maini, & V. Klika, *Modern Perspectives on Near-Equilibrium Analysis of Turing Systems* ([`arXiv:2106.08375`](https://arxiv.org/abs/2106.08375)) | 2021 | Open access (arXiv) | `[direct-transfer]` (linear stability) / `[reduced-order]` |
| 29 | 6. Reaction–Diffusion | A. M. Turing, *The Chemical Basis of Morphogenesis*, *Phil. Trans. R. Soc. Lond. B* 237(641), 37–72 ([`DOI:10.1098/rstb.1952.0012`](https://doi.org/10.1098/rstb.1952.0012)) | 1952 | Paywalled publisher record | `[reduced-order]` / `[creative-metaphor]` (musical morphogenesis) |
| 30 | 6. Reaction–Diffusion | P. Gray & S. K. Scott, *Autocatalytic reactions in the isothermal, continuous stirred tank reactor: Oscillations and instabilities in the system $A + 2B \to 3B$; $B \to C$*, *Chem. Eng. Sci.* 39(6), 1087–1097 ([`DOI:10.1016/0009-2509(84)87017-7`](https://doi.org/10.1016/0009-2509(84)87017-7)) | 1984 | Paywalled publisher record | `[reduced-order]` |

---

## 1. Riemannian & Hyperbolic Geometry: Poincaré Disk Geodesics for Hierarchical Tonal & Timbral Space

**Epistemic Tags:** `[direct-transfer]` for exact Poincaré metric, Möbius gyrovector isometries, and constant-speed geodesics (`extended_math.rs`); `[speculative]` for perceptual superiority of hyperbolic timbre/motif interpolation over Euclidean interpolation.

### Concrete Derivations & Assumptions

Equip the open unit disk $\mathbb{D} = \{z \in \mathbb{R}^2 : \|z\| < 1\}$ with the constant negative curvature ($K = -1$, $c = 1$) conformal Riemannian metric (Nickel & Kiela `arXiv:1705.08039`; Ganea, Bécigneul, & Hofmann `arXiv:1805.09112`):
$$ds^2 = \lambda_z^2 \|dz\|^2, \qquad \lambda_z = \frac{2}{1 - \|z\|^2}.$$
Because circumference and area grow exponentially with hyperbolic radius $\rho = 2\operatorname{atanh}(\|z\|)$ ($C(\rho) = 2\pi\sinh\rho$, $A(\rho) = 2\pi(\cosh\rho - 1)$), $\mathbb{D}$ embeds exponentially branching trees with arbitrarily low metric distortion, unlike Euclidean $\mathbb{R}^2$.

1. **Cancellation-free hyperbolic distance:** The textbook formula $d_{\mathbb{D}}(u, v) = \operatorname{arcosh}\!\bigl(1 + \frac{2\|u-v\|^2}{(1-\|u\|^2)(1-\|v\|^2)}\bigr)$ suffers catastrophic precision loss when $\|u - v\| \ll 1$ because $1 + \delta$ truncates mantissa bits. Using $\cosh(2\operatorname{asinh} s) = 1 + 2s^2$, we obtain the exact identity implemented in [`poincare_distance`](../../crates/bangerlab/src/frontier/extended_math.rs):
   $$d_{\mathbb{D}}(u, v) = 2\operatorname{asinh}\!\left(\frac{\|u - v\|}{\sqrt{(1 - \|u\|^2)(1 - \|v\|^2)}}\right).$$
2. **Möbius gyrovector addition & exact 2D isometry:** For $u, v \in \mathbb{D}$ (Ganea et al. `arXiv:1805.09112`, Eq. 1, $c = 1$),
   $$u \oplus v = \frac{(1 + 2\langle u, v\rangle + \|v\|^2)u + (1 - \|u\|^2)v}{1 + 2\langle u, v\rangle + \|u\|^2\|v\|^2}.$$
   Identifying $\mathbb{R}^2 \cong \mathbb{C}$, expanding $(u+v)(1 + u\bar{v})$ using $2\langle u, v\rangle = u\bar{v} + \bar{u}v$ proves that on $\mathbb{D}$, $u \oplus v \equiv \frac{u + v}{1 + \bar{u}v}$ identically! Consequently:
   - Left Möbius translation $L_a(z) = a \oplus z \in \mathrm{PSU}(1, 1)$ is an **exact orientation-preserving isometry**: $d_{\mathbb{D}}(a \oplus u, a \oplus v) = d_{\mathbb{D}}(u, v)$.
   - Left cancellation holds identically: $(-a) \oplus (a \oplus b) = b$.
   - Note: right translation $z \mapsto z \oplus a$ differs by a $z$-dependent Thomas gyration rotation and is *not* generally an isometry; geodesic transport must use **left** translation.
3. **Exact constant-speed geodesic:** Mapping $a$ to the origin via $L_{-a}$, moving radially at constant hyperbolic speed along $t \otimes w = \tanh(t\operatorname{atanh}\|w\|)\frac{w}{\|w\|}$, and mapping back via $L_a$ yields [`poincare_geodesic`](../../crates/bangerlab/src/frontier/extended_math.rs):
   $$\gamma_{a \to b}(t) = a \oplus \Bigl(t \otimes \bigl((-a) \oplus b\bigr)\Bigr), \qquad t \in [0, 1].$$
   By left-isometry invariance, $d_{\mathbb{D}}(a, \gamma_{a\to b}(t)) = t\,d_{\mathbb{D}}(a, b)$ and $d_{\mathbb{D}}(\gamma_{a\to b}(t), b) = (1 - t)\,d_{\mathbb{D}}(a, b)$ identically.
4. **Numerical boundary assumption:** Points must satisfy strict radial bound $\|z\| \le 1 - 10^{-9}$ (`POINCARE_MAX_NORM`), since $\lambda_z \to \infty$ as $\|z\| \to 1^-$. For ultra-deep hierarchies where floating-point proximity to $\|z\| = 1$ becomes limiting, Nickel & Kiela (`arXiv:1806.03417`) advocate the hyperboloid (Lorentz) model $\mathcal{H}^n \subset \mathbb{R}^{n,1}$.

### Musical Relevance & Geometric Boundaries

- **Where $\mathbb{D}$ genuinely fits (`[direct-transfer]` / `[speculative]`):**
  - **Hierarchical timbral / modulation patch trees**: Non-commutative audio effect chains (Wada et al. `arXiv:2507.20624`) and multi-level instrument families (root = neutral carrier near origin; leaves = specialized nonlinear variants near boundary). Moving between two sibling leaves along $\gamma_{a \to b}(t)$ naturally bends *inward* toward their shared parent ancestor (reducing distortion/complexity mid-transition before specializing into the target leaf!), whereas Euclidean linear interpolation cuts straight across unmeaningful hybrid space.
  - **Hierarchical tonal trees & geodesic melody coding**: Subtractive rhythmic subdivision trees, pitch-hierarchy trees (tonic $\to$ tonal regions $\to$ chromatic neighbors), and Battista & Souto's *Hyperbolic Marimba* (`arXiv:2604.27990`).
- **Where $\mathbb{D}$ must NOT be misapplied:** Tymoczko (2006, `DOI:10.1126/science.1126287`) proves that unordered $n$-note chord space under octave/permutation equivalence (OPTIC) is the flat **orbifold** $\mathbb{T}^n / S_n$ (e.g., a Möbius strip for dyads, twisted triangular prism for triads) — **not** negatively curved hyperbolic space! Do not force cyclic voice-leading equivalence classes into $\mathbb{D}$; use $\mathbb{D}$ specifically for *tree-like, branching, or non-commutative* musical hierarchies.

---

## 2. Fisher–Rao Information Geometry: Exact Simplex & Gaussian Geodesics for Smooth State Transitions

**Epistemic Tags:** `[direct-transfer]` for exact simplex metric, spherical-chord distance, and positive-orthant SLERP geodesics (`extended_math.rs`); `[speculative]` for perceptual smoothness gain over linear crossfading or balanced Wasserstein morphing on matched timbres.

### Concrete Derivations & Assumptions

Consider the open $(n-1)$-dimensional positive probability simplex $\Delta_{n-1}^+ = \{p \in \mathbb{R}^n : p_i > 0,\;\sum_{i=1}^n p_i = 1\}$ representing normalized spectral energy distributions, Markov pitch-class transition rows, or harmonic weight vectors.

1. **Exact Riemannian isometry to the sphere (Nielsen `arXiv:1808.08271`; Miyamoto et al. `arXiv:2304.14885`):**
   The Fisher information metric on $\Delta_{n-1}^+$ is the unique (up to positive scalar, by Chentsov's theorem) Riemannian metric invariant under sufficient statistics:
   $$g_p(u, v) = \sum_{i=1}^n \frac{u_i v_i}{p_i}, \qquad \sum_{i=1}^n u_i = \sum_{i=1}^n v_i = 0.$$
   Under the square-root diffeomorphism $\Phi: \Delta_{n-1}^+ \to S_+^{n-1}$, $\xi_i = \sqrt{p_i}$, we have $dp_i = 2\xi_i\,d\xi_i$, giving
   $$ds_{\mathrm{FR}}^2 = \sum_{i=1}^n \frac{(2\xi_i\,d\xi_i)^2}{\xi_i^2} = 4\sum_{i=1}^n (d\xi_i)^2.$$
   Thus $(\Delta_{n-1}^+, g_{\mathrm{FR}})$ is isometric to the open positive orthant of the sphere of radius $2$.
2. **Exact cancellation-free distance:** With Bhattacharyya coefficient $B(p, q) = \sum_i \sqrt{p_i q_i} = \langle \xi, \eta\rangle = \cos\theta$,
   $$d_{\mathrm{FR}}(p, q) = 2\arccos\!\left(\sum_{i=1}^n \sqrt{p_i q_i}\right) = 2\theta \in [0, \pi).$$
   Using $\|\xi - \eta\| = 2\sin(\theta/2)$ and $\|\xi + \eta\| = 2\cos(\theta/2)$, [`fisher_rao_distance`](../../crates/bangerlab/src/frontier/extended_math.rs) evaluates the algebraically identical formula
   $$d_{\mathrm{FR}}(p, q) = 4\operatorname{atan2}\!\bigl(\|\sqrt{p} - \sqrt{q}\|_2,\;\|\sqrt{p} + \sqrt{q}\|_2\bigr),$$
   which retains full 53-bit `f64` accuracy as $p \to q$ without `acos(1 - eps)` cancellation.
3. **Exact geodesic preserving strict positivity & unit sum:** Because $S_+^{n-1}$ is geodesically convex (any $\xi, \eta \in S_+^{n-1}$ satisfy $\theta < \pi/2$), great-circle SLERP followed by componentwise squaring yields [`fisher_rao_geodesic`](../../crates/bangerlab/src/frontier/extended_math.rs):
   $$\gamma_{p \to q}(t)_i = \left(\frac{\sin((1-t)\theta)}{\sin\theta}\sqrt{p_i} + \frac{\sin(t\theta)}{\sin\theta}\sqrt{q_i}\right)^2, \qquad t \in [0, 1].$$
   Every bin satisfies $\gamma(t)_i > 0$, $\sum_i \gamma(t)_i = 1$, and $d_{\mathrm{FR}}(p, \gamma(t)) = t\,d_{\mathrm{FR}}(p, q)$ identically.
4. **Extension to multivariate Gaussians (spectral envelopes & latent timbre clouds):** For univariate Gaussians $\mathcal{N}(\mu, \sigma^2)$, the Fisher–Rao metric is *hyperbolic* (Poincaré upper half-plane $ds^2 = \frac{d\mu^2 + 2d\sigma^2}{\sigma^2}$, linking Section 1 and Section 2 directly!). For general multivariate Gaussians $\mathcal{N}(\mu, \Sigma)$ ($d \ge 2$), no general elementary closed form is known when both $\mu$ and $\Sigma$ vary; Nielsen (`arXiv:2302.08175`, `arXiv:2307.10644`) derives tight computable bounds and SPD pullback approximations on the symmetric positive-definite cone $\mathcal{P}(d)$.

### Musical Relevance: Fisher–Rao vs 1D Wasserstein vs Linear Crossfade

| Morph Operator | Underlying Geometry | Fixed-Bin Energy / Spectral Behavior | Best Musical Use Case |
|---|---|---|---|
| Linear crossfade $(1-t)p + tq$ | Flat Euclidean $\mathbb{R}^n$ | Constant Euclidean velocity; steep perceptual drop on quiet partials | Simple gain fades; fails on sparse partials |
| **Fisher–Rao geodesic** (`extended_math.rs`) | Constant-curvature sphere $S_+^{n-1}(2)$ | **Constant statistical-distinguishability speed**; emphasizes emergence/decay of low-energy partials ($1/p_i$ metric weighting) without transporting frequency bins | Smooth fixed-bank harmonic weight morphs, Markov pitch-transition matrix interpolation, `EmberEcology` affinity blending |
| 1D Wasserstein $W_2$ (`lab_math.rs`) | Monotone quantile transport | Glides partial frequencies $(1-t)f_a + t f_b$ | Generalized pitch portamento across distinct harmonic series |
| WFR / Hellinger–Kantorovich (`arXiv:1506.06430`) | Coupled transport + Fisher–Rao reaction | Glides nearby partials ($<\pi\delta$) while birthing/killing distant partials | Cross-family timbral morphing (future Wave 3 bridge) |

**Assumption / caveat:** Fisher–Rao requires strictly positive support ($p_i > 0$). Exact zeros lie on the boundary $\partial S_+^{n-1}$, where the metric remains continuous via $\sqrt{p_i}$ (Hellinger extension) but log-likelihood gradients diverge; our implementation strictly enforces $p_i > 0$ so log-domain extensions remain well-posed.

---

## 3. Riemann Zeta, Primes & Fractal-String Spectral Constructions: Exact Tools vs Honest Metaphor Boundaries

**Epistemic Tags:** `[direct-transfer]` for finite GUE eigenvalue repulsion, finite explicit-formula cosine sums, and prime-lattice chord complexity; `[reduced-order]` for truncated Cantor/fractal-string log-periodic envelopes; `[creative-metaphor]` for any connection to the Riemann Hypothesis (RH) or Hilbert–Pólya quantum operators.

### Concrete Derivations & Exact Boundaries

Complementing Pillar 1A of [FRONTIER_MATH_SYNTHESIS_SURVEY.md](FRONTIER_MATH_SYNTHESIS_SURVEY.md) (Lapidus `arXiv:1505.01548`, Petersen et al. `arXiv:1812.04203`, He et al. `arXiv:2102.06936`, Ryan `arXiv:1603.08904`), four additional verified results sharpen the line between usable DSP mathematics and metaphor:

1. **Explicit-formula Fourier duality & finite truncation:**
   Let $\rho_n = \beta_n + i\gamma_n$ denote nontrivial zeros of $\zeta(s)$. The Riemann–von Mangoldt explicit formula relates the prime-power impulse train $\Lambda(n)$ (von Mangoldt function) to a spectral sum over zeros; in logarithmic variable $u = \ln x$, a smooth test function $h$ obeys Weil's explicit formula (`arXiv:1601.01797`, Sierra):
   $$\sum_{\rho} \hat{h}(\gamma_\rho) = \text{(archimedean terms)} - \sum_{p, m \ge 1} \frac{\ln p}{p^{m/2}} \bigl(h(m\ln p) + h(-m\ln p)\bigr).$$
   - **What is `[direct-transfer]`:** Any *finite* truncation $\sum_{n=1}^{M} a_n \cos(\gamma_n u)$ produces a deterministic quasiperiodic modulation signal whose constructive interference peaks cluster near $u = m\ln p$ (prime-power logarithms) with width $\Delta u \sim \pi / \gamma_M$.
   - **Where `[creative-metaphor]` begins:** Sierra (`arXiv:1601.01797`) surveys Hilbert–Pólya candidate Hamiltonians ($xp$, Dirac/Berry–Keating variants, Rindler/planar models) seeking a self-adjoint operator whose spectrum equals $\{\gamma_n\}$. In finite-precision, bandlimited audio ($f < 0.45 f_s$), finite truncations say **nothing** about whether $\operatorname{Re}(\rho_n) = \tfrac{1}{2}$ holds asymptotically.
2. **GUE level repulsion vs Poisson clumping (Keating & Snaith 2000; Hiary & Odlyzko `arXiv:1105.4312`; Bourgade & Keating 2013):**
   Keating & Snaith (2000) modeled characteristic polynomials of $N \times N$ Haar-random unitary matrices $\mathrm{CUE}(N)$ to predict zeta moments on the critical line, while Hiary & Odlyzko (`arXiv:1105.4312`) verified fine-scale $|\zeta'(\frac{1}{2} + i\gamma_n)|$ statistics at extreme heights ($T \sim 10^{22}$) against random-matrix predictions, and Bourgade & Keating (2013) synthesize the GUE sine-kernel pair correlation:
   $$R_2(s) = 1 - \left(\frac{\sin(\pi s)}{\pi s}\right)^2 \;\sim\; \frac{\pi^2}{3}s^2 \quad (s \to 0).$$
   **Concrete acoustic payoff (`[direct-transfer]` of finite RMT, NOT RH):** Generating $M$ modal frequency ratios via eigenvalues of a small finite $M \times M$ GUE Hermitian matrix (or unfolded tabulated $\gamma_1, \dots, \gamma_M$) enforces quadratic level repulsion ($P(\Delta f \to 0) \to 0$), eliminating the muddy slow beating of Poisson random partial banks while avoiding the rigid comb periodicity of arithmetic progressions.
3. **Fractal strings & complex dimensions (`arXiv:1505.01548`, Lapidus):**
   For a finite truncated self-similar string of $K$ generations with scaling ratio $r \in (0, 1)$ and multiplicity $m$ (e.g., Cantor string $r = 1/3, m = 2$), complex dimensions lie on $\omega_k = D + i k \mathbf{p}$ with $D = \ln m / \ln(1/r)$ and oscillatory period $\mathbf{p} = 2\pi / \ln(1/r)$, motivating **log-periodic decay modulation** $e^{-\alpha t}\bigl(1 + \beta\cos(\mathbf{p}\ln(t + t_0))\bigr)$ (`[reduced-order]`).

> **Strict scientific guardrail:** BangerLab treats GUE repulsion, finite cosine interference sieves, and log-periodic Cantor envelopes strictly as finite spectral design tools. No synthesis test, audio recording, or modal histogram is ever framed as empirical support for RH, GRH, or prime-counting conjectures.

---

## 4. Port-Hamiltonian Systems: Passive Energy-Conserving Nonlinear Audio Resonators

**Epistemic Tags:** `[direct-transfer]` for the exact Dirac/dissipation structure, discrete-gradient integrator, and `< 1e-11` discrete energy balance (`extended_math.rs`); `[reduced-order]` when a 1-DOF Duffing resonator models a multi-mode physical tine/string/plate.

### Concrete Derivations & Assumptions

Following van der Schaft & Jeltsema (`DOI:10.1561/2600000002`), Falaize & Hélie (`DOI:10.3390/app6100273` / `hal-01390501`; Rhodes piano `hal-01470949`), and Celledoni & Høiseth (`arXiv:1706.08621`), an input-state-output **Port-Hamiltonian System (PHS)** on state $x \in \mathbb{R}^n$ with smooth lower-bounded storage function (Hamiltonian) $H(x) \ge 0$ is:
$$\dot{x} = \bigl(J(x) - R(x)\bigr)\nabla H(x) + G(x)\,u(t), \qquad y(t) = G(x)^T \nabla H(x),$$
where:
- $J(x) = -J(x)^T$ is the **skew-symmetric interconnection (Dirac) structure** routing energy conservatively between storage elements;
- $R(x) = R(x)^T \succeq 0$ is the **positive-semidefinite dissipation matrix**;
- $(u, y)$ is the **power-conjugate external port** (generalized force & velocity, or voltage & current).

Taking the time derivative immediately proves **exact structural passivity**:
$$\frac{dH}{dt} = \underbrace{\nabla H^T J \nabla H}_{=\,0} - \underbrace{\nabla H^T R \nabla H}_{\ge\,0} + y^T u \;\le\; y^T u.$$

#### Why Standard Integrators Fail on Nonlinear Audio Resonators & Exact Discrete-Gradient Fix

For our 1-DOF nonlinear hardening Duffing audio resonator (mass $m > 0$, linear stiffness $k_1 \ge 0$, cubic hardening stiffness $k_3 \ge 0$ with $k_1 + k_3 > 0$, resistive damping $r \ge 0$):
$$H(q, p) = \frac{p^2}{2m} + \frac{1}{2}k_1 q^2 + \frac{1}{4}k_3 q^4, \qquad J = \begin{pmatrix}0 & 1 \\ -1 & 0\end{pmatrix}, \quad R = \begin{pmatrix}0 & 0 \\ 0 & r\end{pmatrix}, \quad G = \begin{pmatrix}0 \\ 1\end{pmatrix}.$$
Explicit Euler and RK4 violate energy conservation on stiff/strongly nonlinear oscillations (causing numerical blowup or spurious damping at audio rates $44.1/48\text{ kHz}$). Even the **implicit midpoint rule** preserves only *quadratic* Hamiltonians — for a quartic potential $\frac{1}{4}k_3 q^4$, $V'(\frac{q_n + q_{n+1}}{2})(q_{n+1} - q_n) \ne V(q_{n+1}) - V(q_n)$!

Instead, we apply the **exact discrete gradient** $\overline{\nabla} H(x_n, x_{n+1})$ (McLachlan, Quispel, & Robidoux 1999, `DOI:10.1098/rsta.1999.0363`; Celledoni & Høiseth `arXiv:1706.08621`), which by definition satisfies $\overline{\nabla} H(x_n, x_{n+1})^T (x_{n+1} - x_n) = H(x_{n+1}) - H(x_n)$ identically. Because $H(q, p) = T(p) + V(q)$ is separable, the exact Gonzalez / Average-Vector-Field discrete gradient has the singularity-free closed form:
$$\overline{\nabla} T(p_n, p_{n+1}) = \frac{p_n + p_{n+1}}{2m} \equiv \bar{y}, \qquad \overline{\nabla} V(q_n, q_{n+1}) = k_1 \frac{q_n + q_{n+1}}{2} + k_3 \frac{(q_n + q_{n+1})(q_n^2 + q_{n+1}^2)}{4}.$$
Discretizing over step $h = \Delta t > 0$ with external force $u$:
$$\frac{q_{n+1} - q_n}{h} = \bar{y}, \qquad \frac{p_{n+1} - p_n}{h} = -\overline{\nabla} V(q_n, q_{n+1}) - r\,\bar{y} + u.$$
Multiplying by $h\overline{\nabla} V$ and $h\bar{y}$ and adding cancels the Dirac interconnection identically and yields the **exact discrete power balance** for *every* $h > 0$:
$$H(q_{n+1}, p_{n+1}) - H(q_n, p_n) = \underbrace{h\,u\,\bar{y}}_{W_{\mathrm{input}}} - \underbrace{h\,r\,\bar{y}^2}_{W_{\mathrm{dissipated}}}.$$

**Global uniqueness & rapid convergence:** Eliminating $p_{n+1} = \frac{2m}{h}\Delta q - p_n$ (with $\Delta q = q_{n+1} - q_n$, $\bar{y} = \Delta q / h$) reduces each step to a 1D scalar root $F(\Delta q) = 0$:
$$F(\Delta q) = \left(\frac{2m}{h^2} + \frac{r}{h}\right)\Delta q + \overline{\nabla} V(q_n, q_n + \Delta q) - \frac{2p_n}{h} - u,$$
whose derivative satisfies
$$F'(\Delta q) = \frac{2m}{h^2} + \frac{r}{h} + \frac{k_1}{2} + \frac{k_3}{4}\Bigl((q_n + q_{n+1})^2 + 2 q_{n+1}^2\Bigr) \ge \frac{2m}{h^2} > 0 \qquad \forall\,\Delta q \in \mathbb{R}.$$
Hence $F$ is strictly monotonically increasing and coercive, guaranteeing a **unique real root** for every $(h, m, k_1, k_3, r, u)$ and quadratic convergence of safeguarded Newton–Raphson to machine precision ($\sim 10^{-15}$, well below our $10^{-11}$ acceptance threshold).

**Alternative explicit avenue for large PDEs:** For high-DOF nonlinear strings and plates where Newton solves per sample become expensive, Ducceschi & Bilbao (`arXiv:2112.15008`) and Bilbao, Ducceschi, & Zama (`arXiv:2206.12391`) introduce **Scalar Auxiliary Variable / Energy Quadratisation (SAV/EQ)** explicit energy-conserving schemes that replace nonlinear solves with linear updates while preserving a modified quadratic energy identically.

### Musical Relevance

- **Amplitude-dependent pitch & timbral bloom (pitch glide on hard strikes):** Cubic hardening ($k_3 > 0$) raises instantaneous oscillation frequency at high displacement — mimicking brassy Rhodes tines (`hal-01470949`), gong crash pitch-drop during ringdown, and nonlinear bass resonators without unstable clipping or artificial soft-limiters.
- **Guaranteed modular interconnection safety:** Because any power-preserving (skew-symmetric) interconnection of passive PHS modules remains passive, `PortHamiltonianResonator` can couple cleanly into feedback graphs without blowup.

---

## 5. Persistent Homology & Topological Data Analysis (TDA): 0D/1D Vietoris–Rips Descriptors for Motif & Rhythmic Topology

**Epistemic Tags:** `[direct-transfer]` for exact 0D Vietoris–Rips persistence via single-linkage Union-Find (`extended_math.rs`) and bottleneck stability bounds; `[speculative]` for perceptual correlation of $H_0/H_1$ descriptors with human-judged melodic fragmentation or groove salience.

### Concrete Derivations & Assumptions

Given a finite metric space $(X, d)$ of $n$ musical events (e.g., onset-pitch motif vectors, inter-onset interval windows, or pitch-class chords), the **Vietoris–Rips simplicial complex** at scale $\varepsilon \ge 0$ is (Chazal & Michel `arXiv:1710.04019`; Bauer `arXiv:1908.02518`):
$$\mathrm{VR}(X, \varepsilon) = \bigl\{\sigma \subseteq X : d(x, y) \le \varepsilon \;\forall\,x, y \in \sigma\bigr\}.$$
As $\varepsilon$ increases from $0$ to $\infty$, nested complexes $\mathrm{VR}(X, \varepsilon_1) \subseteq \mathrm{VR}(X, \varepsilon_2)$ induce maps on homology $H_k(\mathrm{VR}(X, \varepsilon_1)) \to H_k(\mathrm{VR}(X, \varepsilon_2))$, decomposing into a multiset of birth-death persistence bars $\mathrm{Dgm}_k(X) = \{[b_j, d_j)\}$:

1. **Exact 0D Persistence = Single-Linkage Dendrogram = Minimum Spanning Tree (Carlsson & Mémoli `arXiv:0808.2241`):**
   - Every point $x_i \in X$ creates a connected component at birth scale $b_i = 0$.
   - Adding edges $(i, j)$ in non-decreasing distance order merges distinct components; by the **Elder Rule**, one component persists and the younger dies at $\varepsilon = d(x_i, x_j)$.
   - Therefore, Kruskal's algorithm with path-compressed Union-Find produces the **exact** $n - 1$ finite 0D persistence bars $\{[0, w(e)) : e \in \mathrm{MST}(X)\}$ (plus one universal essential class $[0, \infty)$), implemented in [`persistence_h0_bars`](../../crates/bangerlab/src/frontier/extended_math.rs) and [`persistence_h0_from_distance_matrix`](../../crates/bangerlab/src/frontier/extended_math.rs).
   - Degree-1 total 0D persistence [`total_persistence_h0`](../../crates/bangerlab/src/frontier/extended_math.rs) equals the total MST length $\mathrm{Pers}_1(H_0) = \sum_{e \in \mathrm{MST}(X)} w(e)$, directly quantifying motif dispersion vs clustering: tight motif families yield short intra-cluster bars and a small number of long inter-cluster bridges, whereas scattered/atonal clouds yield uniformly long bars.
2. **Bottleneck stability theorem (Cohen-Steiner, Edelsbrunner, & Harer 2007, `DOI:10.1007/s00454-006-1276-5`; Chazal & Michel `arXiv:1710.04019`):**
   For finite metric spaces $(X, d_X), (Y, d_Y)$, Vietoris–Rips diagrams are Lipschitz-stable under Gromov–Hausdorff perturbation:
   $$d_B\bigl(\mathrm{Dgm}_k(\mathrm{VR}(X)),\;\mathrm{Dgm}_k(\mathrm{VR}(Y))\bigr) \le 2\,d_{\mathrm{GH}}(X, Y).$$
   In particular, perturbing every point of a motif cloud by $\le \varepsilon$ shifts every sorted 0D death scale by at most $2\varepsilon$ — guaranteeing robustness to micro-timing humanization and slight detuning!
3. **1D Persistence ($H_1$) for rhythmic & harmonic loops:**
   While $H_0$ requires only edges ($O(n^2 \log n)$ via Union-Find), $H_1$ tracks 1-cycles bounded by triangles (requiring $\partial_2$ boundary reduction, accelerated via cohomology & clearing in Bauer's *Ripser*, `arXiv:1908.02518`). In music, Bergomi & Portaluri (`arXiv:1309.0687`) and Bergomi, Baratè, & Di Fabio (`arXiv:1602.00739`) use persistence of tonal/chord complexes to fingerprint modal and structural recurrences, complementing Budney & Sethares (`arXiv:1307.1201`) and Perea & Harer (`arXiv:1307.6188`) from Wave 1.

**Assumptions & caveats:** 0D persistence is invariant under rigid Euclidean isometries and scaling up to homothety, so pitch-transposition invariance holds automatically in log-frequency/MIDI space, whereas **metric choice** (Euclidean vs cyclic octave/beat torus) drastically changes bars — hence our inclusion of `persistence_h0_from_distance_matrix` for circular pitch-class or phase-torus metrics!

---

## 6. Reaction–Diffusion & Symmetry Breaking: Gray–Scott / Turing Pattern Formation for Emergent Rhythmic & Spectral Textures

**Epistemic Tags:** `[direct-transfer]` for linear Turing instability thresholds and discrete positivity/CFL bounds (`extended_math.rs`); `[reduced-order]` for 1D periodic Gray–Scott autosoliton dynamics; `[creative-metaphor]` / `[speculative]` for biological morphogenesis framed as musical rhythm/timbre generation.

### Concrete Derivations & Assumptions

Turing (1952, `DOI:10.1098/rstb.1952.0012`) proved that adding **diffusion** — normally a smoothing, homogenizing operator — to a locally stable two-species chemical reaction can destabilize the uniform state when inhibitor diffuses strictly faster than activator ($D_u > D_v$ in substrate-depletion form; Krause et al. `arXiv:2106.08375`).

1. **Gray–Scott PDE (Gray & Scott 1984, `DOI:10.1016/0009-2509(84)87017-7`; Pearson `arXiv:patt-sol/9304003`):**
   Modeling irreversible autocatalysis $U + 2V \to 3V$ with inert decay $V \to P$ and constant reservoir feed $F$, kill $k$:
   $$\frac{\partial u}{\partial t} = D_u \frac{\partial^2 u}{\partial x^2} - u v^2 + F(1 - u), \qquad \frac{\partial v}{\partial t} = D_v \frac{\partial^2 v}{\partial x^2} + u v^2 - (F + k) v.$$
   - $(u, v) = (1, 0)$ is always a linearly stable trivial equilibrium; finite-amplitude localized seeds trigger **subcritical** pattern formation rather than tiny-noise linear Turing instability alone.
   - In 1D periodic domains (`GrayScottRing1D`), Muratov & Osipov (`arXiv:patt-sol/9804001`) analyze **spike autosolitons** and **self-replicating pulse splitting** (e.g., $D_u = 0.16$, $D_v = 0.08$, $F = 0.037$, $k = 0.060$): a single central $v$-pulse depletes local $u$, splits into two outward-propagating daughter pulses, and recursively fills the ring with quasi-periodic or chaotic spatial peaks!
2. **Exact discrete positivity & CFL stability theorem (`GrayScottRing1D`):**
   Discretizing on a periodic ring of $N$ cells with spacing $\Delta x > 0$ using a 3-point central Laplacian and explicit Euler step $\Delta t$:
   $$u_i^{n+1} = \left(1 - \frac{2 D_u \Delta t}{\Delta x^2} - \Delta t(v_i^2 + F)\right)u_i + \frac{D_u \Delta t}{\Delta x^2}(u_{i-1} + u_{i+1}) + \Delta t\,F,$$
   $$v_i^{n+1} = \left(1 - \frac{2 D_v \Delta t}{\Delta x^2} - \Delta t(F + k)\right)v_i + \frac{D_v \Delta t}{\Delta x^2}(v_{i-1} + v_{i+1}) + \Delta t\,u_i v_i^2.$$
   Enforcing the strict CFL step ceiling implemented in [`GrayScottRing1D::max_stable_dt`](../../crates/bangerlab/src/frontier/extended_math.rs):
   $$\Delta t \le \Delta t_{\max} = \frac{1}{\max\!\bigl(\frac{2 D_u}{\Delta x^2} + F + 1,\;\frac{2 D_v}{\Delta x^2} + F + k\bigr)}$$
   guarantees simultaneously:
   - Classic von Neumann diffusion stability ($\frac{\max(D_u, D_v)\Delta t}{\Delta x^2} < \frac{1}{2}$);
   - Convex-combination positivity of $u_i^{n+1} \in [0, 1]$ for all $u, v \in [0, 1]$;
   - Non-negativity $v_i^{n+1} \ge 0$ for all $u, v \in [0, 1]$.
   *(Note: Because the continuous Gray–Scott vector field points outward across $v = 1$ when $u + v > 1$, extreme non-physical initial states with $u + v > 1$ are clamped defensively to $[0, 1]$, while physical trajectories starting with $u + v \le 1$ stay naturally inside $[0, 1]$ without hitting the upper bound.)*

### Musical Relevance

- **Organic polyrhythmic step rings:** Interpreting the $N = 16, 32,$ or $64$ periodic cells of `GrayScottRing1D::pattern_envelope()` as circular metric steps turns pulse splitting into **self-evolving rhythmic Euclidean-like accent patterns** that bifurcate smoothly as `(feed, kill)` drifts — transitioning from sparse single hits $\to$ mitosis doublets $\to$ dense travelling waves $\to$ extinction.
- **Evolving filter-bank / spectral masks:** Mapping the $N$ ring cells onto logarithmic bark/critical-band filter gains creates organic moving formant bands without hand-scripted LFOs.

---

## 7. Mathematical Cross-Coupling Blueprints, `EmberEcology` Integration & Falsification Tests

Every cross-coupling below is **bounded**, **timescale-separated**, and explicitly tagged `[speculative]` until validated by controlled A/B ablations and multimodal stereo listening tests under `/sdcard/Download/BangerLab/`.

```mermaid
flowchart LR
    subgraph W1["Wave 1 Kernels (lab_math.rs)"]
        SE["Sethares Dissonance"]
        W1D["1D Wasserstein Morph"]
        SA["Sabra Shell Cascade"]
        KU["Kuramoto Ensemble"]
    end
    subgraph W2["Wave 2 Kernels (extended_math.rs)"]
        PO["Poincare Disk Geodesics"]
        FR["Fisher-Rao Simplex Geodesics"]
        PH["Port-Hamiltonian Resonator"]
        TDA["0D Persistence H0"]
        GS["1D Gray-Scott Ring"]
    end
    subgraph EC["Persistent Ecology (ecology.rs)"]
        EM["EmberEcology (founder_l2, affinities, thermal, plasticity)"]
    end

    SA -->|"bounded force u(t)"| PH
    GS -->|"step envelope [0,1]"| KU
    PO -->|"hierarchical patch coord"| FR
    FR -->|"positive harmonic weights"| W1D
    SE -->|"consonance anchor"| TDA
    TDA -->|"fragmentation guard"| EM
    FR -->|"simplex affinity distance"| EM
    PH -->|"dissipated work -> thermal"| EM
```

### Blueprint A: Sabra Turbulent Cascade $\to$ Port-Hamiltonian Nonlinear Resonator (`[reduced-order]` + `[direct-transfer]`, coupling `[speculative]`)

- **Equations:** Drive `PortHamiltonianResonator::step(dt, u_t)` with a bounded force synthesized from `SabraCascade::normalized_amplitudes()` ($\mathbf{a}(t) \in [0, 1]^{16}$, $\|\mathbf{a}\|_2 = 1$):
  $$u(t) = U_{\max}\sum_{n=0}^{3} w_n\, a_n(t)\,\cos(\phi_n(t)), \qquad \sum_{n=0}^3 |w_n| \le 1, \quad |u(t)| \le U_{\max}.$$
- **Boundedness & invariant:** Because $|u(t)| \le U_{\max}$ and `PortHamiltonianResonator` satisfies the exact discrete passivity balance $\Delta H = W_{\mathrm{in}} - W_{\mathrm{diss}}$ with $r > 0$, resonator energy remains strictly bounded for all $t$, turning Sabra's heavy-tailed intermittent bursts into amplitude-dependent cubic-stiffness pitch blooms without ever clipping or diverging!
- **Negative hypothesis ($H_0$):** Replacing Sabra's turbulent bursts with equal-RMS Gaussian noise or an uncoupled linear shell control (`a=b=c=0`) yields indistinguishable timbral dynamism and crest factor in blind stereo listening.

### Blueprint B: Fisher–Rao Simplex Geodesics + 1D Wasserstein Morph (`[direct-transfer]`, coupling `[speculative]`)

- **Equations:** Given two spectra $A = (f^{(A)}, p^{(A)})$ and $B = (f^{(B)}, p^{(B)})$ with strictly positive normalized amplitudes $p^{(A)}, p^{(B)} \in \Delta_{K-1}^+$:
  1. For matched-index harmonic banks, morph amplitude weights via `fisher_rao_geodesic(p_A, p_B, t)` (constant statistical distinguishability velocity, strict positivity) while gliding frequencies linearly/log-linearly.
  2. For mismatched-count spectra, blend a bounded hybrid parameter $\alpha \in [0, 1]$ between `wasserstein_morph_1d` (transporting nearby partials) and `fisher_rao_geodesic` on a common quantized spectral grid (birthing/killing distant partials) as a discrete computable prototype toward WFR (`arXiv:1506.06430`).
- **Negative hypothesis ($H_0$):** Fisher–Rao spectral weight interpolation produces no measurable reduction in perceived "dip/ghost" transition artifacts compared to naive linear crossfading $(1-t)p^{(A)} + t p^{(B)}$ at matched RMS.

### Blueprint C: Gray–Scott 1D Ring $\to$ Kuramoto Groove Entrainment (`[reduced-order]`, coupling `[speculative]`)

- **Equations:** Run `GrayScottRing1D` on a slow bar/beat timescale ($N = 16$ sixteenth-note slots per bar, stepped once per beat with $\Delta t \le 0.8\,\Delta t_{\max}$). Let $e_j = \text{pattern\_envelope}()[j] \in [0, 1]$. Couple slot $j$ to `KuramotoEnsemble` via bounded coupling modulation:
  $$K(t) = K_{\min} + (K_{\max} - K_{\min})\,\bar{e}(t), \qquad F_{\mathrm{ext}}(j) = F_{\max}\,e_j \in [0, F_{\max}],$$
  where $\bar{e}(t) = \frac{1}{N}\sum_j e_j \in [0, 1]$ and $0 \le K_{\min} \le K_{\max}$.
- **Boundedness:** Every parameter remains strictly inside `[K_min, K_max]` and `[0, F_max]`, and Kuramoto phases remain wrapped in $[0, 2\pi)$. When Gray–Scott pulses split, rhythmic accents multiply and selectively pull ensemble agents tighter on strong pattern peaks while letting unaccented subdivisions breathe with rubato!
- **Negative hypothesis ($H_0$):** A periodic Euclidean/static pulse control with matched mean density $\bar{e}$ produces equal listener engagement and micro-timing expressiveness; Gray–Scott spatial drift merely sounds unfocused.

### Blueprint D: Hyperbolic Hierarchy + 0D Persistence + Fisher–Rao Coupled to `EmberEcology` (`[speculative]`)

Connecting directly to real `EmberEcology` state in [crates/bangerlab/src/modular/ember/ecology.rs](../../crates/bangerlab/src/modular/ember/ecology.rs) (`founder_genome`, `active_genome`, `founder_l2_distance()`, `compute_signed_affinities()`, `plasticity`, `thermal`, `learner`):

1. **Lineage & specialization coordinate in $\mathbb{D}$:** Embed branched ecologies created via `EmberEcology::branch()` onto `PoincarePoint` coordinates where radial depth $\rho = 2\operatorname{atanh}\|z\| = \min\bigl(\rho_{\max},\;\kappa\cdot\text{founder\_l2\_distance}()\bigr)$ encodes bounded divergence from `founder_genome` and angular coordinate encodes signed affinity cluster direction. Geodesic interpolation `poincare_geodesic(eco_A, eco_B, t)` between two sibling branches automatically routes back toward their common founder neighborhood before re-specializing!
2. **Fisher–Rao affinity shift metric:** Normalize the nonnegative per-unit energy traces `active_u` already computed inside `compute_signed_affinities()` (`u_i(t) = sqrt(E_i / (sum E + eps))` — notice `ecology.rs` ALREADY lifts per-unit energies onto the square-root sphere $S_+^{n-1}$!!). Measuring drift between two performances' mean unit-energy distributions via `fisher_rao_distance(p_prev, p_curr)` is **exact on the very sphere geometry `ecology.rs` already constructs**, bounded strictly in $[0, \pi)$, and invariant to overall loudness scaling!
3. **0D Persistence motif-coherence gate for `LearnerState::try_bounded_adapt`:** Embed each performance's rendered phrase notes/motifs into a 2D/3D point cloud (e.g., normalized `[pitch_class_sin, pitch_class_cos, log_ioi]`) and compute `total_persistence_h0` + max/median bar ratio `r_cluster = d_{n-1} / median(d)`. Pair with `sethares_dissonance` as a bounded multi-objective guardrail rejecting degenerate adaptations that either collapse into a single point (`total_persistence_h0 < eps_collapse`, monotonic drone failure) or scatter into unclustered noise (`r_cluster < 1.2`, motif fragmentation failure).
4. **Port-Hamiltonian dissipation $\to$ `ThermalState` accounting:** Feed `PortHamiltonianResonator::total_work_dissipated()` (strictly nonnegative, bounded by initial energy + supplied input work) as an exact physical heat-accumulation proxy into `EmberEcology.thermal` carry-over budgeting, replacing arbitrary heuristic energy decay estimates.

### Explicit Failure Modes & Negative-Control Matrix

| Coupling / Kernel | Primary Failure Mode to Guard Against | Mandatory Negative Control |
|---|---|---|
| `PoincarePoint` / `poincare_geodesic` | Boundary saturation ($\|z\| \to 1^-$) causing exponential step blowup or forced distortion of flat/cyclic chord spaces | Euclidean linear interpolation on identical endpoints; flat torus $\mathbb{T}^n$ for cyclic pitch classes |
| `fisher_rao_geodesic` | Near-zero spectral bins creating overly abrupt early-step boosts vs perceptual loudness masking | Linear amplitude crossfade & balanced 1D `wasserstein_morph_1d` at matched RMS |
| `PortHamiltonianResonator` | Audio-rate aliasing from strong cubic hardening harmonics ($3f, 5f, \dots$ exceeding Nyquist $0.45 f_s$) despite exact energy conservation! | $2\times$-oversampled discrete-gradient reference (per `NUMERICAL_POLICY.md` alias audit) + linear $k_3 = 0$ harmonic control |
| `persistence_h0_bars` | Outlier sensitivity: a single stray extreme note inflates `total_persistence_h0` and longest MST edge disproportionately | Trimmed / median persistence bar comparison & shuffled pitch/rhythm null distribution |
| `GrayScottRing1D` | Parameter extinction ($v \to 0$ everywhere) or frozen static stripes with zero temporal evolution | Static Euclidean rhythm control + matched-density independent Bernoulli trigger control |

---

## Prototype Kernel Implementation & Verification Map

All four Wave-2 prototype kernels are implemented in pure portable Rust (`#![forbid(unsafe_code)]`, zero new dependencies, `f64` precision) in [crates/bangerlab/src/frontier/extended_math.rs](../../crates/bangerlab/src/frontier/extended_math.rs) and verified in [crates/bangerlab/tests/extended_math.rs](../../crates/bangerlab/tests/extended_math.rs):

| Kernel | Public API | Verified Mathematical Properties |
|---|---|---|
| **1. Hyperbolic Geometry** | `PoincarePoint`, `mobius_add`, `poincare_distance`, `poincare_geodesic` | Unit-disk validation & radial clamping (`POINCARE_MAX_NORM`); metric symmetry, triangle inequality, `d(0, z) = 2 atanh(|z|)`; Möbius gyrogroup identity, left-cancellation, and left-translation isometry invariance; constant-speed geodesic & midpoint exactness (`< 1e-12`); near-coincident precision check. |
| **2. Fisher–Rao Geometry** | `fisher_rao_distance`, `fisher_rao_geodesic` | Strict positive-simplex validation (`p_i > 0`, `|sum - 1| <= 1e-9`); exact match to `2 * acos(sum sqrt(p_i q_i))` via cancellation-free chord formula; symmetry & triangle inequality; strict positivity, unit sum (`< 1e-14`), constant geodesic speed (`< 1e-13`), and small-angle smoothness. |
| **3. Port-Hamiltonian Resonator** | `PortHamiltonianResonator`, `PortHamiltonianStep` | Exact Gonzalez/AVF discrete gradient solved via strictly monotone safeguarded Newton–Raphson; inviscid conservation & driven-dissipative balance `H(t+dt) - H(t) = W_in - W_dissipated` verified to `< 1e-11` relative error (per-step `< 1e-12`); strict passive monotonic ringdown for `u = 0, r > 0`. |
| **4A. 0D Persistent Homology** | `PersistenceBar`, `persistence_h0_bars`, `persistence_h0_from_distance_matrix`, `total_persistence_h0` | Exact Kruskal / Elder-rule single-linkage Union-Find over 1D/ND Euclidean clouds and general symmetric distance matrices; analytic 1D gaps, 2D cluster separation, bit-for-bit permutation invariance, rigid Euclidean isometry invariance, homothety scaling, and `<= 2 * eps` perturbation stability. |
| **4B. 1D Gray–Scott Ring** | `GrayScottRing1D` | Periodic 1D finite-difference reaction–diffusion ring with strict CFL/positivity validation (`dt <= max_stable_dt()`); uniform equilibrium invariance `(1, 0)`, pulse-splitting symmetry breaking strictly bounded in `[0, 1]`, periodic reflection symmetry preservation, and bit-for-bit determinism. |
