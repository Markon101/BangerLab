# Prior art

2026-12-29 addendum — [Frontier math survey: Riemann, Navier–Stokes, OT, TDA, and scattering](FRONTIER_MATH_SYNTHESIS_SURVEY.md) (plus parallel companion surveys `WAVE_FIELD_AND_SPATIAL.md` and `EXPERIMENTAL_THEORY_AND_SYNTH.md`).
2026-12-14 addendum — [Harmonic tension, recent symbolic generation, synthesis and evaluation](HARMONIC_TENSION.md).

Living source survey, 2026-12-06. Performance, audio quality, and implementation
descriptions below are source-reported unless a BangerLab experiment is linked.
Repository licenses cover the identified source trees or components. Datasets,
weights, samples, plug-ins, and papers can carry separate terms.

## Evolutionary synthesis and modular execution

| System | Technical evidence and limitations | Licensing and relevance |
|---|---|---|
| Kromosynth | Evolves compositional pattern-producing networks through neuroevolution and searches sound-feature space for diverse discoveries. Its public engine separates browser/worker/worklet paths and includes batch-versus-streaming parity utilities. The research program treats choice of sonic descriptors, quality and lineage as experimental questions. Descriptor-space coverage depends on the embedding and does not establish listening preference. | Engine AGPL-3.0. Use lineage, candidate and renderer parity as comparable ideas. A direct comparison needs the same audio duration, descriptors, archive budget and listener selection protocol. [Engine](https://github.com/synth-is/kromosynth), [publications and datasets](https://research.synth.is/publications/) |
| Pertylizer | Rust workstation with distinct patch, note and modulation graphs, pooled graph assets, a per-voice YAMS control language and headless export. Source docs describe PolyBLEP, FFT processing, an immutable sequencer snapshot and lock-free command rings for audio-thread safety. Desktop real-time requirements differ from deterministic offline evaluation. | MIT source. Stable parameter addresses, portable graph assets and tested lock-free snapshot boundaries are reference designs for a future live host. [Repository and architecture](https://github.com/pertyjons/pertylizer) |
| thinksynth | C++ DSP and composer chains share a graph language. Supports MIDI/MPE, pieces as linked stages, and browser patch search. WebAssembly executes through an AudioWorklet and jam participants render scores locally. The graph-language unification is direct precedent for BangerLab's patch-to-composition direction. | GPL-2.0 reported by repository. Compare replay of shared scores and stage boundaries before considering graph-language interoperability. [Repository](https://github.com/mishan/thinksynth) |
| sonus | C++ Max/MSP externals package chaotic oscillators, cellular automata, L-systems, neural operators, genetic algorithms, and bandlimited oscillators as reusable blocks. Max handles host scheduling and patch semantics. A direct speed comparison would conflate host and kernel overhead. | MIT package. A Rössler source and substitution operators are reasonable independent reference cases with matched time step, reconstruction and initial conditions. [Repository and external catalog](https://github.com/valeriorlandini/sonus) |
| FunDSP | Rust's types encode composable static networks. Its graph algebra distinguishes sample types and channel arities, and dynamic audio graphs complement typed composition. This gives a strong reference for testing inlining and block-versus-sample paths. Default FFT/file features add optional dependencies. | MIT or Apache-2.0. Compare identical sine, summing and delay kernels first. Evaluate feature-minimal builds independently of the CLI. [Repository](https://github.com/SamiPerttu/fundsp) |
| Faust | Compiles functional sample-level DSP to multiple targets. Block diagram algebra and compiler rate/loop lowering are strong theoretical and performance references. Its emerging Rust port advertises explicit rate domains and differentiation experiments. Compiler support and generated code, libraries and target architectures must be distinguished. | Current main compiler COPYING identifies LGPL-2.1-or-later. Check the files and library terms for a specific generated program. Run an equivalent sample-delay or oscillator compilation as a reference when a local toolchain is available. [Faust](https://faust.grame.fr/), [compiler terms](https://github.com/grame-cncm/faust/blob/master-dev/COPYING.txt) |
| SuperCollider | Language, synthesis server, and IDE are separate. Unit-generator graphs run on scsynth or parallel supernova. Runtime scheduling, buses, plugins and node lifetimes are useful architectural references. Real-time server costs should be separated from non-real-time file rendering costs. | GPL-3.0 reported by repository. Use a server-side offline sine, feedback-delay or modal graph as a cross-check. [Repository](https://github.com/supercollider/supercollider) |
| Automatic Pure Data Patch Generation | Mixed-typed Cartesian genetic programming coevolves architecture and parameters, with resulting Pure Data patches as interactive phenotypes. Sound matching to specific targets is a distinct objective from open niche discovery. This is direct prior art for mutation of typed graph topology. | Project and proceedings reviewed. Implementation reuse license unverified. The appropriate control is typed topology search versus parameter-only search at matched target and evaluation count. [Project and paper](https://www.metacreation.net/projects/automatic-puredata-patch-generation) |
| Sounds Unheard Of | Dahlstedt's 2004 thesis uses interactive evolution, artificial life, recursively represented scores and nonlinear networks of modulating oscillators. It presents resulting compositions, so candidate usefulness extends to a working composer. | Thesis record inspected. Software reuse terms unverified. Interactive aesthetic selection and recursive score evolution are established precedents. [Chalmers thesis record](https://research.chalmers.se/en/publication/59126) |

## Agents, composition and editable programs

| System | Technical evidence and limitations | Licensing and relevance |
|---|---|---|
| Impulse Instruct | Roles control bass, drums and FX while a conductor coordinates the live engine. Its repository reports nondeterminism and mismatches between model intent and synthesis vocabulary. It relies on local model inference for this mode and lists Linux as its verified platform. | MIT source. Gemma and optional TTS have separate terms. Narrow role authority, engine-side validation and a deterministic trace are measurable ideas. [Repository](https://github.com/Tok/impulse-instruct) |
| YouAndOrchestra | Agent orchestration with YAML sections, inheritance and overrides, per-note provenance and bounded critique/retry before MIDI and stem production. Provenance is useful for diagnosing which agent or rule changed a phrase. Rules and authored logs give distinct forms of evidence. | MIT source, with separate model/tool access. Reuse the concept of machine-inspectable musical lineage and compare critique against unedited same-seed responses. [Repository](https://github.com/shibuiwilliam/YouAndOrchestra) |
| MusicSwarm | Published comparison of global critic and decentralized frozen-model agents sharing rhythmic, harmonic and structural traces. Evaluates symbolic and similarity-graph structure and analyzes convergence. Behavioral stability is different from a payoff-based equilibrium, and transfer to new tasks or listeners requires tests. | Open-access journal article. The linked code URL returned 404 for this review, so its implementation license and reproducibility remain unverified. Try equivalent local symbolic agents with one central controller and a fixed message budget. [Paper and supplement](https://advanced.onlinelibrary.wiley.com/doi/10.1002/aisy.202501253) |
| WeaveMuse | Manager and specialist tools route among symbolic composition, analysis and audio generation. Authors discuss quantized local and hosted inference and the limitations of tool-dependent validation. This is a useful precedent for a common request/response schema spanning modalities. | Workshop-accepted arXiv paper, CC BY 4.0. Repository README claims MIT, but the current license endpoint did not resolve. Verify the source terms and individual model terms before reuse. [Paper](https://arxiv.org/html/2509.11183), [code](https://github.com/manoskary/weavemuse) |
| AutoSynth | October 2026 preprint. An autoregressive program represents MIDI events, fixed synth parameters and variable modulation routes. Uses generated sound/program pairs followed by group-relative policy optimization with semantic/pitch/acoustic/usability rewards. An editable output is useful even when multiple programs explain the same audio. | Apache-2.0 reported for research code. Target synthesizer, models, and presets have separate terms. Compare editable program replay, matched acoustic landmarks and parameter perturbation on held-out targets. [Paper](https://arxiv.org/abs/2610.10774), [code](https://github.com/Auto-Synth/AutoSynth) |

## Differentiable and high-throughput synthesis

| System | Technical evidence and limitations | Licensing and relevance |
|---|---|---|
| NAS-FM | A differentiable FM supernet learns envelopes across ratios, then an adaptive oscillator-count evolutionary search finds interpretable configurations. Published audio page includes manually designed FM references. This search space is FM-specific and the comparison is about matching instruments. | Paper and examples verified. Source reuse license unverified. A compact Rust subset could test topology versus fixed ratios and reversible controls. [Paper](https://arxiv.org/abs/2305.12868), [demos](https://nas-fm.github.io/) |
| DiffMoog | Differentiable subtractive blocks, a user-defined modular signal chain, and an encoder conditioned on the architecture. Signal-chain loss supports learning with intermediate signals. Matching an input spectrum can admit multiple parameter solutions. | MIT repository, CC BY 4.0 preprint. Reproduce a small inverse problem with explicit intermediate traces before attempting general differentiable graphs. [Paper](https://arxiv.org/html/2401.12570), [code](https://github.com/aisynth/diffmoog) |
| SynthAX | JAX modular synth renders large batches with JIT, vectorization and parallel mapping. Explicit PRNG keys and YAML configurations support replay. Accelerated batch throughput depends on batch size, hardware, block shape and treatment of compilation. | MIT implementation, separate paper terms. Its strongest comparison here is many independent candidate renders with equal batch size and warmup, with compilation and output transfer measured separately. [Paper record](https://www.media.mit.edu/publications/synthax/), [code](https://github.com/PapayaResearch/synthax) |

## Reproducible comparisons and contribution boundaries

- Run `scripts/compare-equations.sh target/release/bangerlab runs/equation-comparison` for the local controlled comparison of quality-diversity ancestry with independent mutations. Both sides use the same grammar, budgets and evaluator. [Observed Frontier comparison](mathematical_synthesis/README.md)
- The separately executable analytical comparisons cover geometry against naive polygon traversal, ADAA against memoryless cubic distortion, and aperiodic chain ordering against a periodic prefix with the same symbol counts and coupling. They establish bounded signals and algorithm behavior under named inputs. [Frontier controls](mathematical_synthesis/README.md)
- A fair external engine comparison needs pinned revisions, legally redistributable targets, matched numeric precision, identical sample counts and controls, and explicit initialization, IO and sustained placement accounting. No external engine was timed in Genesis.
- Established concepts include typed synthesis graphs, typed graph evolution, descriptor-space search, explicit state, differentiable graph modules, learned patch inference, stage-wise composition, many-agent specialization and high-throughput audio batching.
- BangerLab's current extension combines native mobile offline score replay with separate independently testable DSP, typed sound search, and editable mathematical candidates. A research novelty claim would require showing that agent-authored equations, long-horizon composition and instrument search improve a specified musical use case together under matched resource budgets. Genesis demonstrates the component interfaces and selected mechanisms.

## First cross-project comparison design

Kromosynth is the closest evolutionary-synthesis comparison. Its published
engine lineage starts with a browser and a CLI backed by Web Audio, alongside
later experiments coevolving CPPNs and signal-processing graph structure. Its
more recent descriptor work compares a hand-designed spectral grid against
PCA and autoencoder projections, including archive re-embedding, and varies
quality scoring independently. The public research data include genomes and
elite maps. [JAES engine paper](https://aes.org/publications/elibrary/elibrary-page/?id=22395),
[co-evolution manuscript](https://arxiv.org/abs/2606.09780),
[descriptor methods](https://research.synth.is/publications/exploring-definitions-of-quality-and-diversity/),
[public data record](https://dataverse.no/dataset.xhtml?persistentId=doi%3A10.18710%2FGS4RT0)

For a replayable first comparison, select a small published Kromosynth sample
at a pinned revision with explicit reuse terms. Render synthetic candidates
of comparable duration from both search spaces and evaluate both gathered
audio sets with the same fixed spectral slope/rolloff archive and the same
blind listening protocol. Score each phenotype by one deterministic cell to
make coverage comparable. The Kromosynth study also uses archive settings
where one candidate can fill several cells, so its published coverage
figures cannot be compared directly with BangerLab's one-cell counts.
Report unique candidates, performance by duration, score by register, and
descriptor-only and listener-selected subsets separately.
