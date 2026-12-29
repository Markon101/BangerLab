# Wave Field Synthesis, Ambisonics, Diffuse Fields & FDN Spatial Acoustics

Open-access research survey and BangerLab transfer guide · 2026-12-29

> **Evidence & verification discipline.** Every citation, arXiv identifier, DOI, author list, year, and URL in this document was verified directly via web search on 2026-12-29. Each entry tags its **access scope** (`Full OA book`, `OA preprint`, `Full OA PDF`, `OA docs`, `Repository record`, or `Abstract-only / paywalled`). Paywalled full texts are **excluded from derivations**; we never claim BangerLab replicates a paper unless implemented and tested here. Sections strictly separate **paper-reported results**, **BangerLab's existing code**, and **proposed experiments with matched controls and falsification metrics**.

---

## 1. Executive Map

```mermaid
flowchart LR
    subgraph Theory["Open-Access Spatial & Reverberation Theory"]
        KH["Kirchhoff-Helmholtz & 2.5D WFS\n(Smith 2019; Verheijen 1998; SFS docs)"]
        FOC["Focused Sources & Pre-Echoes\n(Spors et al. 2009; SFS docs)"]
        HOA["HOA / NFC-HOA & Spherical Harmonics\n(Zotter & Frank 2019)"]
        DIFF["Diffuse Source Layers\n(Zotter et al. 2024, arXiv:2402.11330)"]
        GRN["Spatial Granular Envelopment\n(Riedel et al. 2023, arXiv:2301.10210)"]
        FDN["Lossless, Allpass & Scattering FDNs\n(Schlecht & Habets 2016/2017/2019/2020)"]
        MLFDN["Tiny Colorless, Directional & Grouped FDNs\n(Alary 2019; Dal Santo 2024; Das 2025)"]
        DVN["Dark Velvet Noise & Non-Exp Tails\n(Fagerstrom et al. 2022/2024)"]
    end

    subgraph Code["BangerLab Existing Modules (Verified on main)"]
        HOM["scripts/homecoming.py\n9-source linear rail (dx = 0.09 m)\ncausal delay steering -> Side only"]
        DESK["crates/bangerlab/src/desk.rs\nWoodworth ITD/ILD + 4 shoebox ERs\n24-mode ModalChamber + 4-line FDN\nSTFT carve + 32-band Side scatter"]
        SCAT["crates/bangerlab/src/scatter.rs\n24-partial STFT Side orbit\n+ additive Voltage layer"]
        DSP["crates/bangerlab/src/dsp.rs\nReverb (4-line Hadamard FDN)\nHallReverb (8-line mod. Hadamard FDN)"]
        SAMP["crates/bangerlab/src/sampler.rs\nCausal granular clouds\n3-4 voices, sync 40 ms hop"]
    end

    subgraph Exps["Proposed Controlled Experiments"]
        SP1["SP-1: 2.5D WFS pre-filter,\ntaper & aliasing LPF"]
        SP2["SP-2: Delay-proportional damping\n& colorless 4x4/8x8 FDN"]
        SP3["SP-3: Velvet FFM scattering &\nDVN non-exponential tail"]
        SP4["SP-4: Granular onset-interval\nsweep (8/12/20/40 ms)"]
        SP5["SP-5: Binaural diffuse ring +\n2-group coupled chamber FDN"]
    end

    KH --> HOM
    FOC --> HOM
    KH --> DESK
    HOA --> DESK
    DIFF --> DESK
    GRN --> SAMP
    FDN --> DSP
    FDN --> DESK
    MLFDN --> DSP
    MLFDN --> DESK
    DVN --> DSP
    SCAT --> SP5

    HOM --> SP1
    DSP --> SP2
    DESK --> SP2
    DSP --> SP3
    SAMP --> SP4
    DESK --> SP5
```

**Current BangerLab spatial baseline (no WFS/HOA/DVN implemented yet).**

- `crates/bangerlab/src/desk.rs` implements a causal 3D headphone mixing world: spherical-head Woodworth ITD (`HEAD_RADIUS_M = 0.0875`, `SPEED_OF_SOUND_MPS = 343.0`) with cubic ring interpolation, far-ear 1-pole head-shadow LPF (`18_500 -> 4_200 Hz`) and energy-preserving ILD (`g_near^2 + g_far^2 = 2`), subtle distance air absorption, 4 first-order shoebox early reflections (`10 m x 11 m x 5.2 m`, clamped `11..36 ms`, HPF `260/320 Hz`), a causal 1-hop-lag centroid anti-collision repulsion pass, a 24-mode `f64` `ModalChamber` paired with a modulated **4-line Walsh-Hadamard FDN** (`[29.3, 37.1, 43.7, 53.3] ms`), a 2048-pt / 512-hop STFT Mid-only spectral carver (`140..6500 Hz`), a built-in 32-band harmonic overtone Side scatter (`> 480 Hz`), and the causal 4096-frame `BeatListener`. `TrackRole::Lead` bypasses Woodworth ITD and air absorption to remain direct and comb-free.
- `crates/bangerlab/src/scatter.rs` performs offline score-guided harmonic partial separation (`PARTIALS = 24`, window `(rate/32).next_power_of_two()`, 75% overlap periodic Hann), leaving the fundamental centered (`pan = 0`) and routing upper partials strictly into Side (`+s, -s`) for exact mono-sum invariance, alongside an additive `voltage` pulse/saw voice.
- `crates/bangerlab/src/dsp.rs` contains `Reverb` (unmodulated **4-line Hadamard FDN**, `[1499, 1907, 2381, 2953]` samples at 48 kHz, 2 series Schroeder `Allpass` diffusers per channel with `g = 0.52`, uniform 1-pole damping at `4200 Hz`) and `HallReverb` (sinusoidally modulated **8-line fast Walsh-Hadamard FDN**, `[1399, 1733, 2111, 2549, 3037, 3557, 4129, 4723]` samples at 48 kHz, `LFO_HZ = [0.29..0.67]`, `mod_depth = 4.5` samples, uniform 1-pole damping at `5200 Hz`).
- `crates/bangerlab/src/sampler.rs` renders strictly causal granular shimmer clouds (`source_end <= dest_start`, `MIN_GRAIN_S = 0.095 s`, `MAX_GRAIN_S = 0.230 s`, 3–4 stereo pitch-shifted voices), currently starting every voice at `origin = 0` with `hop = rate / 25` (**40 ms** synchronous trigger grid).
- `scripts/homecoming.py` implements an offline 9-source linear rail (`RAIL = np.linspace(-0.36, 0.36, 9)`, spacing `dx = 0.09 m`, `0.45 m` ahead of ears at `±0.09 m`) using pure true-time focus delays (`0.70 - path(x, focus)`) and `0.45/r` attenuation, routed strictly into Side (`mix + [send, -send]`). It omits the 2.5D WFS `sqrt(jk)` pre-filter, array tapering, and aliasing guard.

---

## 2. Annotated Open-Paper Table

Total: **20 verified entries** (14 directly linked open-access books/preprints/proceedings PDFs/records + 1 open-access theory/software docs entry + 5 explicitly tagged repository/proceedings/abstract-only entries kept separate from derivations).

| ID | Title & Authors | Year | Verified Link | Access Scope | Core Math / Finding (Paper-Reported) | BangerLab Status |
|---|---|---|---|---|---|---|
| `WFS-1` | *A Spatial Sampling Approach to Wave Field Synthesis: PBAP and Huygens Arrays* — Julius O. Smith III | 2019 | [arXiv:1911.07575](https://arxiv.org/abs/1911.07575) | OA preprint (submitted Nov 2019) | Frames mic/speaker arrays as spatial samplers/DACs; introduces Planewave-Based Angle Panning (PBAP) and Huygens Arrays; relates VBAP to undersampled PBAP; warns HF components above spatial Nyquist alias in angle. | Not implemented. Direct conceptual guide for `homecoming.py` (`SP-1`). |
| `WFS-2` | *Sound Reproduction by Wave Field Synthesis* — Edwin N. G. Verheijen (Ph.D. thesis, TU Delft) | 1998 | [TU Delft resolver](https://resolver.tudelft.nl/uuid:38b3a79d-0c62-42b3-a3d8-1dccf960bc9c) | Repository record (author-reissued PDF mirrors circulate separately) | Foundational thesis covering WFS wave-field theory, secondary loudspeaker arrays, spatial perception, room acoustics, and comparison with stereophony/surround. | Not implemented; historical anchor only (unverified equations taken from open SFS docs). |
| `WFS-3` | *The Theory of Wave Field Synthesis Revisited* — Sascha Spors, Rudolf Rabenstein, & Jens Ahrens (124th AES Conv., Paper 7358) | 2008 | [AES 14488](https://aes.org/publications/elibrary-page/?id=14488) · [ResearchGate](https://www.researchgate.net/publication/228355734_The_theory_of_wave_field_synthesis_revisited) | Paywalled AES record (mirror preview exists; excluded from unverified claims) | Continuous boundary formulation and modern WFS secondary-source selection framework underlying the open SFS Toolbox. | Not implemented. |
| `WFS-4` | *Physical and Perceptual Properties of Focused Sources in Wave Field Synthesis* — Sascha Spors, Hagen Wierstorf, Matthias Geier, & Jens Ahrens (127th AES Conv., Paper 7914) | 2009 | [AES 15104](https://www.aes.org/publications/elibrary-page/?id=15104) · [ResearchGate](https://www.researchgate.net/publication/230702241_Physical_and_perceptual_properties_of_focused_sources_in_Wave_Field_Synthesis) | Paywalled AES record (author PDF mirrored on RG; qualitative framing only) | Analyzes focused virtual sources between array and listener via time-reversal property; characterizes spatial-sampling pre-echoes and artifacts. | `homecoming.py` uses causal time-reversal focusing without taper/pre-filter (`SP-1`). |
| `WFS-5` | *Sound Field Synthesis with Acoustic Waves* — Mohamed F. Mansour | 2024 | [arXiv:2406.17111](https://arxiv.org/abs/2406.17111) | OA preprint (submitted Jun 2024) | Synthesizes broadband sound fields on a small rigid surface by decoupling room and device components using acoustic plane waves to lower modeling complexity. | Not implemented; conceptual analogy for separating `desk.rs` room ERs vs. head shadow. |
| `SFS-DOC` | *Sound Field Synthesis Toolbox* — Hagen Wierstorf & Sascha Spors (132nd AES EBrief 50 + Theory Docs) | 2012 / live | [SFS WFS Theory](https://sfs.readthedocs.io/en/latest/wfs.html) · [sfs-python](https://github.com/sfstoolbox/sfs-python) · [AES 16605](https://aes.org/publications/elibrary-page/?id=16605) | OA docs & open-source toolbox (AES brief separate) | Open reference equations for 2D/2.5D/3D WFS and NFC-HOA driving functions (plane, point, line, focused sources) and numerical sound-field simulation. | Not integrated; used to cross-check `SP-1` equations and reference offline tests. |
| `HOA-1` | *Ambisonics: A Practical 3D Audio Theory for Recording, Studio Production, Sound Reinforcement, and Virtual Reality* — Franz Zotter & Matthias Frank (Springer, Vol. 19) | 2019 | [OAPEN 20.500.12657/23095](https://library.oapen.org/handle/20.500.12657/23095) · [DOI](https://doi.org/10.1007/978-3-030-17207-7) | Full OA book (Springer Open / OAPEN) | Comprehensive open-access theory, psychoacoustics, spherical harmonics, higher-order decoding, 3D audio effects, and headphone/binaural playback. | Not implemented; reference for optional binaural HOA decoder (`SP-5`). |
| `HOA-2` | *Diffuse Sound Field Synthesis* (*Acta Acustica* 8, Art. 34: *Ideal source layers*) — Franz Zotter, Stefan Riedel, Lukas Gölles, & Matthias Frank | 2024 | [arXiv:2402.11330](https://arxiv.org/abs/2402.11330) · [DOI](https://doi.org/10.1051/aacus/2024023) | Full OA journal + OA preprint (submitted Feb 2024) | Uses Gauss' divergence theorem and Newton's shell theorem: uncorrelated sources with decay exponent `beta = 1/2` (2D circle) or `beta = 1` (3D sphere) yield vanishing mean active intensity and near-flat energy density; discrete spherical `t`-designs approximate this. | Not implemented. Transfer candidate for virtual binaural diffuse ring (`SP-5`). |
| `GRN-1` | *Perceptual evaluation of listener envelopment using spatial granular synthesis* (*JAES* 71(7/8):455–467: *The Effect of Temporal and Directional Density on Listener Envelopment*) — Stefan Riedel, Matthias Frank, & Franz Zotter | 2023 | [arXiv:2301.10210](https://arxiv.org/abs/2301.10210) · [JAES DOI](https://doi.org/10.17743/jaes.2022.0088) | OA preprint (JAES version separate) | On a hemispherical loudspeaker array, uniform directional events at onset intervals `dt < 20 ms` yield diffuse envelopment; `dt >= 20 ms` collapses into localized events; elevated layers drive engulfment; low-pass filtering boosts envelopment while reducing engulfment control. | Direct diagnostic on `sampler.rs` synchronous `40 ms` hop (`SP-4`). |
| `FDN-1` | *On Lossless Feedback Delay Networks* — Sebastian J. Schlecht & Emanuël A. P. Habets (*IEEE TSP* 65(6):1554–1564) | 2016 / 2017 | [arXiv:1606.07729](https://arxiv.org/abs/1606.07729) · [IEEE DOI](https://doi.org/10.1109/TSP.2016.2637323) | OA preprint (IEEE version paywalled) | Proves an FDN is lossless for *all* delay lengths iff every irreducible component of feedback matrix `A` is **diagonally similar to a unitary matrix** (`A = Delta U Delta^{-1}`), strictly generalizing unitary and triangular prototypes. | `dsp.rs` & `desk.rs` use unitary Walsh-Hadamard (special subset). |
| `FDN-2` | *Accurate Reverberation Time Control in Feedback Delay Networks* — Sebastian J. Schlecht & Emanuël A. P. Habets (*Proc. DAFx-17*, Edinburgh, pp. 337–344) | 2017 | DAFx-17 proceedings (verified bibliographic/abstract record; see note below) | OA conference proceedings (direct unredirected PDF URL not pasted) | Shows attenuation-filter magnitude errors propagate nonlinearly into `T60(w)` (potentially causing severe overshoot); proposes nonlinear least-squares proportional graphic EQ per delay line. | Gap identified: `Reverb`/`HallReverb` use uniform 1-pole damping across unequal delay lengths (`SP-2`). |
| `FDN-3` | *Scattering in Feedback Delay Networks* — Sebastian J. Schlecht & Emanuël A. P. Habets (*IEEE/ACM TASLP* 28:1915–1924) | 2019 / 2020 | [arXiv:1912.08888](https://arxiv.org/abs/1912.08888) · [IEEE DOI](https://doi.org/10.1109/TASLP.2020.3001395) | OA preprint (v2 Jun 2020; IEEE paywalled) | Generalizes scalar FDN matrices to lossless **filter feedback matrices (FFMs)** and introduces the sparse **velvet feedback matrix** to build echo density rapidly and emulate non-specular boundary scattering. | Not implemented; target for `SP-3`. |
| `FDN-4` | *Allpass Feedback Delay Networks* — Sebastian J. Schlecht (*IEEE TSP* 69:1009–1021) | 2020 / 2021 | [arXiv:2007.07337](https://arxiv.org/abs/2007.07337) · [IEEE DOI](https://doi.org/10.1109/TSP.2021.3053507) | OA preprint (v2 Jan 2021; IEEE paywalled) | Defines *uniallpass* FDNs (allpass for any delay lengths), solves the completion problem given a feedback matrix (homogeneous decay is favored), and unifies Schroeder, Gardner, and Poletti allpass structures. | `dsp.rs` uses fixed series Schroeder `Allpass` diffusers only (outside the FDN loop). |
| `FDN-5` | *Directional Feedback Delay Network* — Benoit Alary, Archontis Politis, Sebastian J. Schlecht, & Vesa Välimäki (*JAES*, Oct 2019) | 2019 | [Aaltodoc URN](https://urn.fi/URN:NBN:fi:aalto-202001021324) · [JAES DOI](https://doi.org/10.17743/jaes.2019.0026) | Institutional OA record (Aaltodoc) | Combines multichannel delay lines with spherical-harmonic directional transforms to synthesize **anisotropic** energy decay (direction-dependent `T60`) rather than isotropic tails. | Not implemented; conceptual extension for `SP-5`. |
| `FDN-6` | *Optimizing tiny colorless feedback delay networks* — Gloria Dal Santo, Karolina Prawda, Sebastian J. Schlecht, & Vesa Välimäki (*EURASIP JASMP*, 2025) | 2024 / 2025 | [arXiv:2402.11216](https://arxiv.org/abs/2402.11216) | Full OA journal + OA preprint (submitted Feb 2024, rev. Dec 2025) | Differentiable optimization of tiny FDNs (as few as `N = 4` lines): tunes feedback matrix and input/output gains for spectral flatness + temporal density, reducing metallic ringing. | Directly targets `N = 4` `dsp.rs::Reverb` and `desk.rs::ModalChamber` FDN (`SP-2`). |
| `FDN-7` | *Similarity Metrics For Late Reverberation* — Gloria Dal Santo, Karolina Prawda, Sebastian J. Schlecht, & Vesa Välimäki (*58th Asilomar Conf.*, 2024) | 2024 | [arXiv:2408.14836](https://arxiv.org/abs/2408.14836) | OA preprint (submitted Aug 2024, rev. Dec 2025) | Introduces differentiable late-reverb metrics: **LPC** (averaged power convergence) and **LEDC** (frequency-band energy decay convergence); outperforms generic baselines for RIR/FDN optimization. | Not implemented; evaluation metric candidate for `SP-2` & `SP-3`. |
| `FDN-8` | *Differentiable Grouped Feedback Delay Networks for Learning Coupled Volume Acoustics* — Orchisama Das, Gloria Dal Santo, Sebastian J. Schlecht, Vesa Välimäki, & Zoran Cvetković (*IEEE TASLP* Vol. 34, 2026) | 2025 / 2026 | [arXiv:2508.06686](https://arxiv.org/abs/2508.06686) | OA preprint (submitted Aug 2025; IEEE paywalled) | Parallel octave-band Differentiable Grouped FDNs (DiffGFDNs) learn multi-slope **coupled-volume** decays from sparse room measurements and interpolate smoothly for moving sources/listeners. | Not implemented; inspires manual 2-group coupled chamber test (`SP-5`). |
| `DVN-1` | *Dark Velvet Noise* — Jon Fagerström, Nils Meyer-Kahlen, Sebastian J. Schlecht, & Vesa Välimäki (*Proc. DAFx20in22*, Vienna, Paper 31) | 2022 | [DAFx20in22 Paper 31 PDF](https://dafx2020.mdw.ac.at/proceedings/papers/DAFx20in22_paper_31.pdf) · [Aaltodoc URN](https://urn.fi/URN:NBN:fi:aalto-202209125499) | Full OA proceedings PDF | Extends sparse velvet noise by randomizing pulse widths, imparting a controllable low-pass ("dark") spectrum directly in the sparse pulse sequence. | Not implemented (`SP-3`). |
| `DVN-2` | *Non-Exponential Reverberation Modeling Using Dark Velvet Noise* — Jon Fagerström, Sebastian J. Schlecht, & Vesa Välimäki (*JAES* 72(6):370–382) | 2024 | [arXiv:2403.20090](https://arxiv.org/abs/2403.20090) · [JAES DOI](https://doi.org/10.17743/jaes.2022.0138) | OA preprint (JAES version separate) | Routes DVN pulses to a small filter dictionary via NNLS-optimized probabilities to model arbitrary non-exponential/gated decays; reports ~4% mean / ~8% max `T60` error with ~50% fewer coloration filters than prior filtered velvet noise, decoupling spectral evolution from broadband decay. | Not implemented (`SP-3`). |
| `ROOM-1` | *Passive volumetric time domain simulation for room acoustics applications* — Stefan Bilbao & Brian Hamilton (*JASA* 145(4):2613–2624) | 2019 | [DOI](https://doi.org/10.1121/1.5095876) | Abstract-only / paywalled journal (PMID 31046344; excluded from derivations) | Passive finite-volume time-domain (FVTD/FDTD) coupling between a lossless interior wave domain and lossy frequency-dependent wall impedances for irregular 3D rooms. | Not implemented; out of scope for current mobile offline render budget. |

*Note on `FDN-2` and excluded historical classics:* Direct unredirected PDF URLs for `DAFx-17` (`Schlecht & Habets 2017`) were not captured verbatim during search, so no speculative filename is printed above; the paper is cited via the verified `DAFx-17` bibliographic record (`Edinburgh, Sept 5–9, 2017, pp. 337–344`). Classic paywalled milestones—Berkhout, de Vries, & Vogel (1993, WFS), Jot & Chaigne (1991, FDN), Daniel (2003, NFC-HOA distance coding), and Ahrens (2012, *Analytic Methods of Sound Field Synthesis*)—are intentionally **omitted** from derivations here rather than quoted unverified.

---

## 3. Deep Technical Derivations & Artifact Guardrails

Sign convention throughout: harmonic time dependence $e^{+j\omega t}$, wavenumber $k = \omega / c$ with $c = 343\,\text{m/s}$ (matching `desk.rs` and `homecoming.py`).

### 3.1 Kirchhoff–Helmholtz Integral & 2.5D WFS Stationary-Phase Approximation

Inside a source-free volume $V$ bounded by $\partial V$ with inward normal $\mathbf{n}_0$, pressure satisfies the Helmholtz equation $(\nabla^2 + k^2) P(\mathbf{x}, \omega) = 0$ and the free-field 3D Green's function is

$$G_{3\mathrm{D}}(\mathbf{x} - \mathbf{x}_0, \omega) = \frac{e^{-jk|\mathbf{x} - \mathbf{x}_0|}}{4\pi |\mathbf{x} - \mathbf{x}_0|}.$$

The Kirchhoff–Helmholtz (KH) boundary integral reproduces the interior field exactly from boundary pressure and normal velocity:

$$P(\mathbf{x}, \omega) = \oint_{\partial V} \Big[ G_{3\mathrm{D}}(\mathbf{x}-\mathbf{x}_0,\omega)\,\nabla_0 P(\mathbf{x}_0,\omega) - P(\mathbf{x}_0,\omega)\,\nabla_0 G_{3\mathrm{D}}(\mathbf{x}-\mathbf{x}_0,\omega) \Big] \cdot \mathbf{n}_0 \, dS_0.$$

Using a single-layer monopole array on an infinite plane $y_0 = 0$ (Rayleigh I reduction) eliminates the dipole term for sources strictly in the exterior half-space $y_s < 0$, and truncating to a **horizontal loudspeaker line** ($y_0 = 0, z_0 = 0$) driving 3D point-source transducers gives **2.5D WFS**:

$$P(\mathbf{x}, \omega) = \int_{-\infty}^{\infty} D_{2.5\mathrm{D}}(\mathbf{x}_0, \omega)\, G_{3\mathrm{D}}(\mathbf{x} - \mathbf{x}_0, \omega)\, dx_0.$$

Let $r_s = |\mathbf{x}_0 - \mathbf{x}_s|$ (virtual source to secondary source), $r_0 = |\mathbf{x}_{\text{ref}} - \mathbf{x}_0|$ (secondary source to listener reference line $y = y_{\text{ref}} > 0$), and $\phi_0$ be the angle from the inward array normal to $\mathbf{x}_0 - \mathbf{x}_s$. Near the stationary-phase point $x_0^*$, the phase curvature is $\frac{\partial^2}{\partial x_0^2}\big[-k(r_s + r_0)\big] = -k\cos^2\phi_0 \left(\frac{1}{r_s} + \frac{1}{r_0}\right)$. Evaluating the Gaussian stationary-phase integral and equating to the desired 3D point-source pressure $\frac{e^{-jk(r_0 + r_s)}}{4\pi(r_0 + r_s)}$ yields the 2.5D driving function:

$$D_{2.5\mathrm{D}}(\mathbf{x}_0, \omega) = \underbrace{\sqrt{\frac{jk}{2\pi}}}_{\text{+3 dB/oct pre-filter}} \, \cos\phi_0 \, \sqrt{\frac{y_{\text{ref}}}{y_{\text{ref}} - y_s}} \, \frac{e^{-jkr_s}}{\sqrt{r_s}}.$$

(Dimension check: with $[G_{3\mathrm{D}}] = L^{-1}$ and $[dx_0] = L$, $[P] = [D]$; on the RHS, $[k^{1/2} r_s^{-1/2}] = L^{-1}$ matches a unit-source pressure field $\frac{e^{-jkr}}{4\pi r}$. By similar triangles on the line $y_0 = 0$, $\frac{r_0}{r_0 + r_s} = \frac{y_{\text{ref}}}{y_{\text{ref}} - y_s}$ for $y_s < 0$.)

For a unit-amplitude virtual plane wave at incidence angle $\theta_s$ ($P = e^{-jk(x\sin\theta_s + y\cos\theta_s)}$), the stationary-phase match gives:

$$D_{\text{pw},2.5\mathrm{D}}(\mathbf{x}_0, \omega) = \sqrt{8\pi j k y_{\text{ref}} \cos\theta_s}\, e^{-jk x_0 \sin\theta_s}.$$

**Concrete gap in `scripts/homecoming.py`:** `homecoming.py` drives its 9-source rail with pure delay and `0.45 / r` scaling—it omits the **$\sqrt{jk}$ (+3 dB/octave)** half-differentiator pre-filter (leaving low frequencies ~3 dB/oct too loud relative to HF), omits the **$\cos\phi_0$ obliquity weight**, and applies a **rectangular window** across `[-0.36, 0.36] m`, producing finite-array truncation diffraction ripples.

### 3.2 Focused Sources & Pre-Echo Causality Limits

A **focused source** places the virtual source at $\mathbf{x}_s$ *between* the loudspeaker array and the listener ($0 < y_s < y_{\text{ref}}$). Physically, it requires a time-reversed converging wavefront that collapses at $\mathbf{x}_s$ and diverges beyond it toward $y > y_s$:

$$e^{-jkr_s} \longrightarrow e^{+jkr_s}, \qquad D_{\text{foc}}(\mathbf{x}_0, \omega) \propto a(\mathbf{x}_0) \sqrt{\frac{-jk}{2\pi}} \cos\phi_0 \sqrt{\frac{y_{\text{ref}}}{y_{\text{ref}} - y_s}}\, \frac{e^{+jkr_s}}{\sqrt{r_s}}.$$

**Three mandatory guardrails (`WFS-4`, `SFS-DOC`):**

1. **Causality bulk delay.** Because $e^{+jkr_s}$ corresponds to negative delay $-r_s/c$, real-time or causal rendering requires a constant shift $T_0 \ge \max_{\mathbf{x}_0 \in \mathcal{A}} \frac{|\mathbf{x}_0 - \mathbf{x}_s|}{c}$.
   - *Check on `homecoming.py`:* `x in [-0.36, 0.36]`, `focus in [-0.09, 0.09]`, `y = 0.45 m` gives $\max r_s = \sqrt{0.45^2 + 0.45^2} = 0.6364\,\text{m} < 0.70\,\text{m}$. Thus `delay(x, focus) = 0.70 - path(x, focus)` stays strictly positive ($\ge 0.0636\,\text{m} \approx 0.185\,\text{ms}$): **causal**.
2. **Secondary-source selection $a(\mathbf{x}_0)$.** Only loudspeakers emitting *toward* the target listening axis $\mathbf{n}_s$ satisfy $a(\mathbf{x}_0) = 1$ when $(\mathbf{x}_s - \mathbf{x}_0)\cdot \mathbf{n}_s > 0$; otherwise speakers behind the listener create competing backwards energy.
3. **Pre-echoes & singularity.** Two artifacts arrive *before* the focused wavefront: (i) **truncation waves** from abrupt edges of a finite array (mitigated by Hann/Tukey tapering at array ends), and (ii) **time-reversed spatial aliasing**, where individual discrete speakers fire audibly ahead of the coherent focal peak above $f_{\text{alias}}$. Furthermore, $y_s \to y_{\text{ref}}$ creates an amplitude-correction singularity; keep virtual foci well inside the array–listener gap. Note that `scripts/homecoming.py` sweeps its focus directly *along* the ear line (`y_s = y_ref = 0.45 m`), which is why it uses bounded `0.45 / r` scaling rather than the singular 2.5D factor $\sqrt{y_{\text{ref}} / (y_{\text{ref}} - y_s)}$.

### 3.3 Spatial Aliasing Frequency & Spatial Nyquist Limit

Discretizing a linear array at transducer spacing $\Delta x$ samples the wave field with spatial Nyquist wavenumber $k_{x,\max} = \pi / \Delta x$. For a virtual plane wave at angle $\theta_s$ observed at angle $\theta_r$, grating lobes appear when $k \Delta x |\sin\theta_r - \sin\theta_s| \ge 2\pi$:

$$f_{\text{alias}}(\theta_s, \theta_r) = \frac{c}{\Delta x \, |\sin\theta_r - \sin\theta_s|}, \qquad f_{\text{alias}}^{\text{worst}} = \frac{c}{2 \Delta x}.$$

| Array geometry ($c = 343\,\text{m/s}$) | Spacing $\Delta x$ | $f_{\text{alias}}^{\text{worst}}$ | Implication |
|---|---:|---:|---|
| Full-band 20 kHz WFS (ideal) | $8.58\,\text{mm}$ | $20{,}000\,\text{Hz}$ | Physically impractical with full-range drivers; motivates multiband crossovers (`WFS-1`). |
| **`homecoming.py` 9-source rail (`[-0.36, 0.36] m`)** | **$0.090\,\text{m}$** | **$1{,}905.6\,\text{Hz}$** | Illustrative oblique angle pair ($\theta_s = +45^\circ$, listener direction $\theta_r = -11.3^\circ$): $|\sin\theta_r - \sin\theta_s| = 0.903 \implies f_{\text{alias}} \approx 4{,}220\,\text{Hz}$. Content above `1.9–4.2 kHz` risks spatial aliasing depending on ray angle. |
| Typical studio WFS array | $0.12\text{–}0.17\,\text{m}$ | $1{,}009\text{–}1{,}429\,\text{Hz}$ | Speech/vocal timbre sits right across the aliasing transition; bandlimiting or amplitude-panning fallback is needed (`WFS-1`). |

Smith (`arXiv:1911.07575`) emphasizes that above the spatial Nyquist limit in PBAP, high-frequency components can appear to arrive from a **different direction** than low-frequency components unless spatially bandlimited or faded toward VBAP-like amplitude panning.

### 3.4 NFC-HOA Spherical Harmonics vs. WFS vs. Binaural ITD/ILD

In real-valued spherical harmonics $Y_n^m(\Omega)$ (`HOA-1`, Zotter & Frank 2019), an interior sound field inside a source-free sphere of radius $r < R$ expands as:

$$P(r, \Omega, \omega) = \sum_{n=0}^{N} \sum_{m=-n}^{n} \mathring{P}_{nm}(\omega)\, j_n(kr)\, Y_n^m(\Omega),$$

where $j_n$ is the spherical Bessel function of order $n$. For a virtual point source at $(r_s, \Omega_s)$ synthesized by a continuous sphere of radius $R$ (under $e^{+j\omega t}$, outgoing waves follow $h_n^{(2)}(kr)$), mode matching gives the **NFC-HOA** driving function:

$$D_{\text{NFC-HOA}}(\Omega_0, \omega) = \frac{1}{2\pi R^2} \sum_{n=0}^{N} \frac{h_n^{(2)}(kr_s)}{h_n^{(2)}(kR)} \sum_{m=-n}^{n} Y_n^m(\Omega_s)\, Y_n^m(\Omega_0).$$

The order-truncation sweet spot scales as $k r_{\text{sweet}} \lesssim N$, i.e., $f_{\max} \approx \frac{N c}{2\pi r_{\text{sweet}}}$, requiring at least $(N+1)^2$ loudspeakers in 3D ($2N+1$ in 2D). The radial NFC filter $\frac{h_n^{(2)}(kr_s)}{h_n^{(2)}(kR)}$ acts as a high-order bass boost for $r_s < R$ and $kR \ll n$, which blows up at DC if unregularized!

| Property | 2.5D WFS | NFC-HOA (order $N$) | BangerLab `desk.rs` (Woodworth ITD/ILD) |
|---|---|---|---|
| Valid listening area | Extended area across array interior | Central sphere $r \lesssim N/k$ | Single headphone listener (0 head-radius mismatch) |
| Artifact above spatial limit | Directional grating lobes & HF comb coloration above $f_{\text{alias}}$ | Order-dependent high-frequency blur / timbral coloration outside sweet spot (no discrete grating lobes if $L \ge (N+1)^2$) | Mild far-ear shadow & ITD/stereo comb risk if mixed dry+wet (avoided via single-tap cubic delay + `Lead` bypass) |
| LF stability | Smooth (+3 dB/oct pre-filter shelves low below lower cutoff) | NFC filter requires regularization / HPF for finite $r_s$ | Unconditionally stable 1-pole filters + exact mono `< 120 Hz` |
| Mobile Rust CPU (`aarch64`) | High (many virtual channels) | Moderate at $N = 1\text{–}3$ (4–16 channels binaurally) | Very low (1 stereo pair + 4 first-order ER taps per track) |

### 3.5 Diffuse Sound Fields & Spatial Granular Envelopment

- **Ideal diffuse source layers (`HOA-2`, `arXiv:2402.11330`):** Applying Gauss' divergence theorem and Newton's shell theorem, surrounding uncorrelated point sources with radial decay exponent $\beta = 1/2$ ($p \propto r^{-1/2}$) on a 2D circle or $\beta = 1$ ($p \propto r^{-1}$) on a 3D sphere produce **zero mean active sound intensity** ($\bar{\mathbf{I}} = \mathbf{0}$) and a nearly flat energy density across the interior. Discrete spherical $t$-designs approximate this cleanly for binaural virtual loudspeaker arrays.
- **Temporal & directional density (`GRN-1`, `arXiv:2301.10210`):** On a hemispherical speaker array, continuous diffuse listener envelopment requires directionally uniform sound events with inter-onset interval **$\Delta t < 20\,\text{ms}$**; at **$\Delta t \ge 20\,\text{ms}$**, perception splits into discrete localized grains. Elevation layers specifically drive *engulfment* rather than horizontal envelopment.
- **BangerLab diagnostic (`crates/bangerlab/src/sampler.rs:215, 284–330`):** `render_causal_clouds` sets `hop = (rate / 25).max(1)` (**40 ms** at 48 kHz) and initializes **every** shimmer voice (3–4 voices) at `origin = 0`. Although grain lengths are `95..230 ms` (so Hann envelopes overlap smoothly), all voice *onsets* fire synchronously every `40 ms`—above the `20 ms` threshold reported in `GRN-1` (caveat: headphone stereo differs from hemispherical speaker playback; test directly in `SP-4`).

### 3.6 Lossless, Diagonal-Similarity, Allpass & Scattering FDNs

An $N$-line Feedback Delay Network with integer delays $\mathbf{m} = (m_1, \dots, m_N)$, delay matrix $\mathbf{D}_{\mathbf{m}}(z) = \mathrm{diag}(z^{-m_1}, \dots, z^{-m_N})$, feedback matrix $\mathbf{A}$, input/output gains $\mathbf{B}, \mathbf{C}$, and direct path $\mathbf{D}$ obeys:

$$\mathbf{y}(z) = \big[\mathbf{C}\,(\mathbf{D}_{\mathbf{m}}(z)^{-1} - \mathbf{A})^{-1}\,\mathbf{B} + \mathbf{D}\big]\,\mathbf{x}(z).$$

1. **General losslessness (`FDN-1`, `arXiv:1606.07729`).** The FDN is lossless (all poles on $|z| = 1$) for *all* delay lengths $\mathbf{m}$ iff every irreducible component of $\mathbf{A}$ is **diagonally similar to a unitary matrix**: $\mathbf{A} = \mathbf{\Delta}\,\mathbf{U}\,\mathbf{\Delta}^{-1}$ with $\mathbf{U}^H \mathbf{U} = \mathbf{I}$ and invertible diagonal $\mathbf{\Delta}$.
   - *BangerLab audit:* `dsp.rs::Reverb`, `dsp.rs::HallReverb`, and `desk.rs::ModalChamber`'s FDN all use **Walsh-Hadamard** matrices ($\mathbf{A}^T \mathbf{A} = \mathbf{I}$), which are valid lossless prototypes—specifically the $\mathbf{\Delta} = \mathbf{I}$ subset.
2. **Frequency-dependent $T_{60}(\omega)$ (`FDN-2`, DAFx-17).** Exact uniform decay across unequal delay lengths requires each line's absorption filter $g_i(z)$ to satisfy $|g_i(e^{j\omega})| = 10^{-3 m_i / (f_s T_{60}(\omega))}$.
   - *BangerLab audit:* `dsp.rs::HallReverb` computes length-proportional broadband scalar gains `decay[i] = 10^(-3 * base_delays[i] / (sr * decay_s))`, **but** inserts an **identical** 1-pole lowpass filter `damp_coeff = pole(5200.0, sr)` on every line regardless of length (`1399` vs. `4723` samples — a **3.38× length ratio**!). High frequencies therefore decay noticeably faster per second on short lines than on long lines, tilting modal decay uniformity.
3. **Scattering / Filter Feedback Matrices (`FDN-3`, `arXiv:1912.08888`).** Replacing scalar $\mathbf{A}$ with a paraunitary polynomial matrix $\mathbf{A}(z)$ ($\mathbf{A}(e^{j\omega})^H \mathbf{A}(e^{j\omega}) = \mathbf{I}$) creates an FFDN. A sparse **velvet feedback matrix** distributes energy rapidly in time, increasing echo density while emulating non-specular rough-wall scattering with low arithmetic cost.
4. **Uniallpass FDNs (`FDN-4`, `arXiv:2007.07337`).** Generalizes Schroeder/Gardner series/nested allpass filters and Poletti's unitary MIMO reverberator; homogeneous-decay matrices simplify the completion problem to produce flat-magnitude multichannel decorrelators.
5. **Tiny Colorless, Directional & Grouped FDNs (`FDN-5..8`).** `arXiv:2402.11216` attacks metallic comb coloration in tiny `N = 4` FDNs (exact size of `dsp.rs::Reverb` and `ModalChamber`'s FDN!) by optimizing $\mathbf{A}, \mathbf{B}, \mathbf{C}$ for spectral flatness + temporal density. `Alary et al. (2019)` couples multichannel FDNs with spherical harmonics for anisotropic `T60`. `arXiv:2508.06686` couples parallel octave-band FDNs for **multi-slope coupled-volume** decays. `arXiv:2408.14836` supplies differentiable evaluation losses (**LPC** averaged power convergence, **LEDC** band energy decay convergence).

### 3.7 Dark Velvet Noise & Non-Exponential Reverberation Tails

Classical velvet noise places sparse unit pulses $\pm 1$ randomly inside uniform slots of average grid spacing $T_d = f_s / \rho$, approximating flat-spectrum Gaussian noise at drastically lower convolution cost.

- **Dark Velvet Noise (`DVN-1`, DAFx20in22):** Replaces single-sample impulses with **randomized-width pulses**, introducing a smooth low-pass spectral rolloff directly in the sparse sequence so fewer coloration filters are required.
- **Non-Exponential Modeling (`DVN-2`, `arXiv:2403.20090`):** Assigns each DVN pulse to a filter drawn from a compact coloration dictionary with **time-varying probabilities** fitted by **non-negative least squares (NNLS)** to a target energy-decay envelope. This decouples **spectral evolution** from **broadband decay**, allowing arbitrary double-slope, gated, or swelling tails (paper reports ~4% mean / ~8% max `T60` error with ~50% fewer coloration filters than prior filtered velvet noise).
- **Guardrail:** Sparse pulse densities that sound smooth on sustained pads can reveal **micro-flutter / crackle** on sharp transients (kick/snare clicks, piano attacks); always test impulse, transient, and sustained-chord probes separately.

---

## 4. Five Concrete BangerLab Experiments

All experiments preserve BangerLab's invariants: named seed streams, deterministic reduction order, exact finite checks, offline replayability, and strict separation of signal metrics from multimodal listening judgments under a fresh `/sdcard/Download/BangerLab/<Study>/` folder.

| ID | Target Module(s) | Paper Basis | Change vs. Matched Control | Acceptance / Falsification Metrics | Listening Check | Effort |
|---|---|---|---|---|---|---|
| **`SP-1`** | `scripts/homecoming.py` (new variant flag, keep legacy path intact) | `WFS-1`, `WFS-4`, `SFS-DOC` | Add (a) causal FIR/IIR $\sqrt{jk}$ (+3 dB/oct) pre-filter up to `f_alias`, (b) Hann/Tukey taper across the 9-source rail (`[-0.36, 0.36] m`), and (c) configurable aliasing LPF (`1.9 kHz` worst-case vs `4.2 kHz` broadside). **Control:** current un-filtered/un-tapered `homecoming.py` rail + equal-delay null (`< 1e-7`) + RMS-matched dry bypass. | **Accept:** pre-echo energy (`t < t_main - 0.5 ms`) drops $\ge 6\,\text{dB}$ on unit impulse; HF comb variance (`2–8 kHz`) drops; mono-sum error `< 1e-7`. **Falsify:** pre-echo reduction `< 3 dB`, or HF timbre dulls unacceptably with no spatial focus gain. | Blinded stereo A/B MP3s (lead transient + sustained tone) testing sharpness of focus motion and HF naturalness. | **Low** (~0.5 day Python) |
| **`SP-2`** | `crates/bangerlab/src/dsp.rs` (`Reverb`, `HallReverb`) & `desk.rs` (`ModalChamber` FDN) | `FDN-1`, `FDN-2`, `FDN-6`, `FDN-7` | Replace uniform 1-pole `damp_coeff` with **delay-proportional damping** ($g_i(\omega) \approx 10^{-3 m_i / (f_s T_{60}(\omega))}$) and test an offline-optimized tiny-colorless `4x4` / `8x8` orthogonal (or diagonal-similarity) matrix + I/O gains. **Control:** current `Reverb`/`HallReverb` with identical delay lengths, 1 kHz `T60`, seed, and output RMS. | **Accept:** `max| |lambda(A)| - 1 | < 1e-12` (lossless check); HF `T60` deviation across isolated line responses shrinks $\ge 50\%$; spectral flatness / `LPC` + `LEDC` improves vs. Hadamard baseline. **Falsify:** metallic ring metric fails to improve or transient tail density worsens. | Blinded stereo reverb tails on dry snare, `ConcertGrand` note, and full `VelvetBand` mix; listen specifically for metallic ping on 4-line `Reverb`. | **Medium** (1–2 days Rust + offline Python optimizer) |
| **`SP-3`** | `crates/bangerlab/src/dsp.rs` (opt-in tail engine) & `desk.rs` | `FDN-3`, `DVN-1`, `DVN-2` | Add (a) a sparse **velvet feedback matrix** FFM diffusion prototype inside an 8-line FDN, and (b) an opt-in **DVN non-exponential tail** (gated, double-slope, and reverse-bloom envelopes) using NNLS-weighted filter bank probabilities. **Control:** current 2-stage Schroeder `Allpass` + exponential `HallReverb` matched in broadband `T60` and RMS. | **Accept:** normalized echo density at `50..150 ms` rises faster than baseline; non-exponential target envelope `T60`/EDC error $\le 8\%$; portable CPU benchmarked via `scripts/bench-device.sh`. **Falsify:** audible crackle/flutter on impulse probes, NaN/boundedness failure, or $> 2.5\times$ tail CPU overhead. | Blinded A/B on impulsive clicks, `CrispSnare`, and `HyperGlass` pads; specifically score smoothness vs. graininess and musical bloom before drops. | **Med-High** (2–3 days Rust + bench) |
| **`SP-4`** | `crates/bangerlab/src/sampler.rs` (`render_causal_clouds`) | `GRN-1` | Expose causal cloud onset-hop and voice-phase stagger; sweep `dt in {8, 12, 20, 40} ms` with deterministic staggered offsets across the 3–4 shimmer voices (normalized so RMS and grain duration `95..230 ms` stay fixed). **Control:** current synchronous `origin = 0`, `hop = rate/25` (`40 ms`) clouds on identical source audio and seed. | **Accept:** envelope modulation ripple (AM depth at `25 Hz`) drops measurably for `dt <= 12 ms` vs `40 ms`; strict causality check (`source_end <= dest_start`) stays 100% PASS; finite + bit-exact replay. **Falsify:** blinded stereo listeners hear no envelopment gain at `dt < 20 ms` or clouds smear into featureless hiss. | Blinded headphone MP3 comparison of `VelvetBand`/`GlassQuartet` cloud swells: rate diffuse smoothness vs. audible pulsing/shimmer character. | **Low** (0.5–1 day Rust flag + study) |
| **`SP-5`** | `crates/bangerlab/src/desk.rs` (`SpatialTrackState` + `ModalChamber`) | `HOA-1`, `HOA-2`, `FDN-5`, `FDN-8` | Prototype (a) an 8–12 tap binaural virtual **diffuse ring** scaled per `HOA-2` (`beta = 1/2` circle or spherical `t`-design) with optional order `N = 1..3` HOA binaural decoding, feeding (b) a manual **2-group coupled FDN** (short intimate chamber weakly coupled to long hall, inspired by `FDN-8` without ML training). **Control:** current `desk.rs` 4-tap shoebox ERs + `ModalChamber` matched on DRR, loudness, and `mono_sub_corr`. | **Accept:** broadband IACC (`0.5–4 kHz`) decreases measurably on diffuse bus while `Lead` azimuth stability stays locked and `mono_sub_corr >= 0.99`; two-slope EDT vs. `T60` ratio clearly separated. **Falsify:** mono fold-down loses level/clarity (`> 1.5 dB` mid comb loss), `Lead` smears, or mobile CPU exceeds offline budget. | Blinded stereo headphone audition across `IronChoir` and `GlassQuartet`: judge perceived envelopment, front-back clarity, and room-size contrast. | **High** (3–4 days Rust + multi-seed study) |

---

## 5. What Not to Overclaim / Open Gaps

- **Paper results are not BangerLab capabilities.** Today, BangerLab has **zero** full WFS loudspeaker renderer, **zero** Ambisonic/NFC-HOA encoder or decoder, **zero** velvet-noise/DVN engine, **zero** paraunitary FFM scattering matrix, **zero** DiffGFDN / coupled-volume solver, and **zero** FDTD/FVTD room wave simulator (`ROOM-1`).
- **Headphone stereo ≠ physical loudspeaker arrays.** WFS spatial aliasing, focused-source pre-echoes, and `GRN-1`'s `20 ms` envelopment boundary were derived or measured on **multi-loudspeaker arrays in rooms** (`WFS-1`, `WFS-4`, `HOA-2`, `GRN-1`). Transferring them to stereo headphone rendering removes inter-channel acoustic crosstalk in air and changes localization cues; thresholds must be re-verified in blinded headphone listening tests.
- **Mono-invariance vs. physical wave-field accuracy.** Both `scatter.rs` and `homecoming.py` force spatial motion strictly onto the Side signal (`+s, -s`) to guarantee exact mono-sum invariance. True WFS and binaural time-delay fields also modify phase and comb structure in the Mid sum; mixing Side-only WFS energy cancels the array's direct Mid wavefront rather than synthesizing it physically.
- **Device & performance evidence pending.** No Rust DSP changes or timings were run for this survey. Any claim about mobile speed or memory for `SP-2`, `SP-3`, or `SP-5` must be measured on `aarch64-linux-android` via `scripts/bench-device.sh` against a portable baseline build.
- **Human listening preference remains open.** Objective metrics (`LPC`, `LEDC`, IACC, echo density, spectral flatness, `mono_sub_corr`) cannot establish musical preference by themselves; every proposed change requires blinded multimodal and human listening review.
- **Scope boundary on `WFS-5` (Mansour 2024).** `arXiv:2406.17111` addresses broadband synthesis on a small rigid device surface via decoupled room/device plane waves; it offers a useful architectural analogy for separating `desk.rs` early reflections from head-shadow filtering, **not** a drop-in spatial panner.
- **Excluded paywalled sources.** Historical texts without directly verified open full texts (Jot & Chaigne 1991, Berkhout et al. 1993, Daniel 2003, Ahrens 2012, Bilbao & Hamilton 2019 full text, and AES-paywalled Spors/Ahrens papers) were **not** mined for unverified equations or listening numbers.
