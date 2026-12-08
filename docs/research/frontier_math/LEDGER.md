# Frontier Mathematics Research Ledger

Structured index of post-2025 mathematical developments evaluated for transferable computational machinery in BangerLab.

## Epistemic Status Legend

- **Lean-verified**: Machine-checked in Lean against a documented formal statement (does not by itself verify informal paper prose beyond the formalized slice, nor continuous-to-discrete DSP transfer).
- **Preprint / Under Review**: Released preprint or research note undergoing external academic verification.
- **BangerLab Scope**: Finite, bounded, offline-executable Rust construction implemented and tested against matched controls.

---

## Transfer Index

| ID | Date | Source & Topic | Verification Status | Extracted Machinery | BangerLab Transfer & Non-Claims |
|---|---|---|---|---|---|
| FM-2026-01 | 2026-09-08 | OpenAI, [*On the Navier–Stokes Millennium Prize Problem*](https://openai.com/index/navier-stokes-solution/) | Preprint + Lean formalization for forced 3D incompressible Navier–Stokes (Clay Statements C/D); community priority/review discussions active | Tailored smooth ($C^\infty$) forcing driving self-similar / cascading energy concentration across scales while keeping kinetic energy bounded | **Implemented (`FMS-02`, `Kind::Cascade`)**: `SpectralCascade` finite 16-shell skew-symmetric triad ODE (`triad_rhs`) with exact inviscid RK4 energy conservation, hyper-viscosity, smooth low-shell forcing, and hard energy cap. **Non-claim**: Does not model PDE blow-up or fluid singularities; strictly bounded finite ODE. |
| FM-2026-02 | 2026-09-25, 2026-11-24 | OpenAI (`openai/math` Family 379), *Finite Tensor Savings and Exact Fourier Circuits* & *The Logarithmic Exponent of Finite Fourier Transforms* | Preprints + partial Lean formalization; exact algebraic linear-circuit $N(\log N)^{1/2+o(1)}$ bounds | Finite tensor savings via invertible monomial maps interleaving matrix calls; asymptotic tensor-spectrum geometry | **Backlog (`FRONTIER-BENCH-01`)**: Audit small fixed-$N$ factorizations against `rustfft` and direct transforms on ARM64/NEON. **Non-claim**: Asymptotic arithmetic circuit bounds carry massive constants and do not predict floating-point DSP wall-clock speedups. |
| FM-2026-03 | 2026-10-26 | OpenAI (`openai/math`), *Local smoothing for the Euclidean wave equation* | 59-page preprint + Lean formalization addressing Sogge's local smoothing conjecture ($n \ge 2$), Fourier restriction, and Kakeya; under academic review | Auxiliary PDE energy method tracking space-time wave-packet density and constructive phase interference without discarding phase geometry | **Implemented (`FMS-02`)**: `WavePacketField` 2D discrete directional Gaussian wave-packet interference at binaural receivers, comparing focused vs dispersed fields at conserved $L^2$ energy. **Non-claim**: Finite discrete focusing ratio does not establish continuous $L^p$ local smoothing bounds. |
| FM-2026-04 | 2026-11-17 | Anthropic (Claude 5.2), [*Black-hole physics and the modular bootstrap*](https://www.anthropic.com/research/claude-black-hole-physics) | Research notes + physics checks + Lean elements; exact optimal ceiling slope $\Lambda = \frac{12\pi^2}{\pi^2 + 4\operatorname{arcsinh}^2(1)} \approx 9.1266$ | Cross-domain transfer of spectral curves (and sphere-packing LP bounds) to solve constrained asymptotic spectral distributions | **Implemented (`FMS-02`)**: `SpectralCurve` 3-parameter branch-cut spectral density (`gap`, `cutoff = modular_bootstrap_lambda()`, `curvature`) inverted via deterministic 4096-step CDF quantiles into modal ratios, compared against matched linear spacing. |
| FM-2026-05 | 2026-11-20, 2026-11-25 | Levent Alpöge & Claude, [*RH and GRH Formal Proof*](https://math.uwaterloo.ca/~mrubinst/alpoge_claude_grh/) | Lean proof (~17M lines Nov 20; compressed ~300k lines Nov 25); Nov 21 joint Lean FRO / Mathlib confirmation of compilation & RH statement match | Transport of Stepanov curve methods to integers via higher-rank automorphic machinery and chains of theta lifts | **Backlog (`GENESIS-THETA-01`)**: Extract finite theta-series / lattice-sum rhythmic and harmonic generators and compare against standard harmonic and quasiperiodic controls. |
| FM-2026-06 | 2026-12-04 | OpenAI (`openai/math`), *Exotic four-spheres detected by Khovanov homology* | 6-paper drop (~177-page lead) + Lean 4 check of exotic 4-sphere existence (narrower than full manuscript claims); early peer review | Framed Khovanov homology, skein lasagna modules, gluing constructions, and sweep operators | **Backlog (`ATLAS-TOPO-01`)**: Investigate topological modulation networks and persistent-homology descriptors of symbolic score structure. |
| FM-2026-07 | 2025–2026 | Google DeepMind, [*AlphaEvolve*](https://deepmind.google/blog/alphaevolve-impact/) & [*Gemini Deep Think*](https://deepmind.google/blog/accelerating-mathematical-and-scientific-discovery-with-gemini-deep-think/) | Published technical summaries & evolutionary search benchmarks | LLM/agent candidate proposal coupled to evaluator-driven MAP-Elites and held-out verification | **Implemented (`FMS-01` + `ORACLE`)**: Typed `Equation` JSON submission (`math evaluate`), MAP-Elites archive, now extended with `oracle audit-equation` held-out multi-register stability and $2\times$-oversampled alias diagnostics. |

---

## Negative Results, Caveats, and Guardrails

1. Continuous-time or infinite-dimensional proofs (e.g., Sogge local smoothing, Navier–Stokes $C^\infty$ forcing) cannot be assumed to preserve properties under finite-rate discrete float32/float64 execution; every BangerLab kernel must verify discrete invariants (`< 1e-10` inviscid energy drift, $< 10^{-3}$ $L^2$ conservation, $2\times$-oversampled alias separation) numerically.
2. Asymptotic circuit exponents ($N(\log N)^{1/2+o(1)}$) in exact algebraic models do not imply runtime gains over `rustfft` on `aarch64` Oryon hardware without matched wall-clock benchmarks.
3. No AI-generated mathematical manuscript is treated as settled solely from a preprint; verification scope is tracked explicitly per entry.
