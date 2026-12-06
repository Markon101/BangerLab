# Known issues

- Composition has a phrase engine and three hand-structured Atlas forms (`slingshot`, `nocturne`, `kinetic`). Harmonic palettes, fixed track roles, and the current section shapes give it a recognizable bias. Performed taste and genre fidelity require listening.
- The stable signal patch renders independently of musical voice allocation. Patch nesting, event and tensor ports, arbitrary signal adaptation, and implicit solvers remain open.
- Frontier search samples two brief bin-centered pitches. It can favor a bright or inharmonic register and miss longer instability, transposition behavior and signal-dependent aliasing. An expression's peak and finite checks are guardrails against runaway evaluation.
- The present fractional DFT is a finite discrete transform, and its demo is repeated windowed readout. Real-time overlap-add and the continuous/real FRFT variants need an independent numerical design.
- Fixed track partitioning can leave cores idle on uneven scores. Eight workers can run on fewer available CPUs when Android changes Termux placement. Explicit SIMD kernels, sustained thermal/power measurements, and portable/native speed claims require controlled evidence.
- Existing schema has no frequency-aware mastering, loudness target, general resampling, persistence merges, explicit archive import, or cross-platform byte guarantee. Current FFT analysis measures selected windows and elementary acoustic properties.
- V6 self-sampling, spectral autoencoder, trained reservoir, full patch catalog and direct sound parity remain migration research.
- Conductor changes are bar-aligned tempo steps. Continuous ramps inside a bar, tempo-relative swing and non-power-of-two meter denominators are not representable. MIDI time signatures use fixed clocks-per-click and 32nds-per-quarter values.
- `--gate-quantum` and `--fixed-gate` apply uniformly to every pitched track. There is no per-track or per-section duration policy. The `formant` voice uses fixed bandpass ratios initialized at note start; `tone` automation sweeps its dark-to-bright vowel blend rather than moving the filter centers themselves.
- Changing the default composer to expressive gates changes `generate` output for Genesis-era commands unless `--composer phrase-legacy` is passed.
- The shared `Reverb` bus uses a fixed 2.1 s RT60 and 4,200 Hz damping rather than score-configurable room parameters. Track `automation` uses piecewise-linear interpolation only, and MIDI exports do not yet write pitch-bend or CC lanes for glides and automation.
