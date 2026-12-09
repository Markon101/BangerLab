# Performance

## Host and scope

Tested on Samsung SM-S938U with Snapdragon SM8750 using native
`aarch64-linux-android`, Rust 1.100.1 and LLVM 21.1.8. The compiler reported
`oryon-1` for `target-cpu=native`. Portable Android build configuration
advertised NEON. The Linux frequency policies exposed six cores with maximum
3.5328 GHz and two at 4.4736 GHz. These are policy limits. Power and reliable
thermal measurements were unavailable.

The bounded renderer runs independent tracks in persistent threads and reuses
stereo slabs. Neural fit/bake and worker startup are within the timed scope.
Composition and file IO are outside it. The 64-bar run includes 124.154 seconds
of output at 48 kHz, including the release tail. Each row includes a warmup
and median of five timed renders, in ascending worker order.

| Workers | 8,192-frame slabs, median s | 32,768-frame slabs, median s |
|---:|---:|---:|
| 1 | 2.244 | 4.364 |
| 2 | 2.281 | 1.299 |
| 4 | 2.134 | 3.188 |
| 6 | 1.449 | 2.597 |
| 8 | 1.379 | 2.261 |

The first sweep had operator-reported foreground at launch and no per-run
placement trace. The second had 70 of 77 samples in the background CPU cgroup,
and access to CPUs 0–1 and 4–5 during those samples. The process had all eight
CPUs in the other seven samples. Peak observed process RSS in the instrumented
sweep was 11,504 KiB. The engine estimates for the small and large slabs were
5,518,268 and 7,680,956 bytes. This estimate covers major engine allocations.
RSS includes other live process memory.

**No slab or thread tuning decision was made from mixed placement.** The
8-worker 1.379 s row was about 90× audio real time within its timed scope.
The fastest trial configuration depended on the experimental run. Rendering
larger arrangements with aligned file output requires separate timing.

## Reproduce

```sh
scripts/bench-device.sh target/release/bangerlab runs/bench-small \
  --bars 64 --threads 1,2,4,6,8 --repeats 5 --slab 8192
scripts/bench-device.sh target/release/bangerlab runs/bench-large \
  --bars 64 --threads 1,2,4,6,8 --repeats 5 --slab 32768
```

Use alternating sweeps at the same measured placement for a causal comparison.
Trace actual worker CPU residence and per-track time next. Current hotspots to
check are the polyphonic pad, per-sample lead, per-track effects, and mixer
handoff. Those are code-based hypotheses. The sampled profile includes CPU
frequency limited to the readable policy interfaces. [Timings and placement](benchmarks/oryon-genesis-scout.json)

## Studio DSP pass

The portable build prepares fixed oscillator detune ratios and SpectralPad
roll-off values before the sample loop. The pad reuses partial frequency powers
while its float32 stretch exponent is identical. Chorus and hall fractional
delay taps wrap without integer division. The renderer keeps the existing
voice, track, and mix order.

| Composer | Bars | Workers / allowed CPUs | Reference median | Candidate median | Render time reduction |
|---|---:|---|---:|---:|---:|
| Afterhours | 8 | 1 / 4 | 12.900 s | 9.460 s | 26.7% |
| Colossus | 8 | 4 / 2–5 | 13.983 s | 9.712 s | 30.5% |
| Phrase Legacy | 32 | 4 / 2–5 | 0.951 s | 0.926 s | 2.6% |

All 12 invocations stayed in `/top-app` with the requested CPU mask in each
readable placement sample. The Phrase Legacy difference was small relative
to the spread of its samples. The two larger gains are for the measured
studio scores and worker counts.

A standalone 24-bar Afterhours scout measured 34.81 s before the delay-tap
change and 34.70 s after it. That scout lacked a placement trace, so it does
not establish an isolated speed gain. Early builds of the pad optimization
also failed byte parity. Compiler constant folding and substitution of
`exp2f` changed rounding at some powers. The evaluated build retains runtime
`powf` for the cached values.

### Procedure

The studio trials used the same SM-S938U and portable Rust release command
as the historical sweep. Each workload ran the baseline, candidate, candidate,
then baseline. Each invocation performed one warmup and two timed renders.
`bench` times the render to a null sink, including preflight and voice setup.
Score generation, WAV export, and shell sampler overhead are outside the
reported timer. Each invocation's process cgroups, allowed CPUs, high-water
RSS, and readable CPU-frequency policies were sampled about once per second.
Worker residence, thermal state, and power were unavailable.

Build the reference at `fccc2c9` and save its executable as
`runs/perf-reference`. Build the candidate separately and save it as
`runs/perf-candidate`. The Afterhours repeat uses fresh output directories.
For the other workloads, use the seeds, bar counts, and affinity recorded in
the evidence file.

The command below uses the names at the benchmark revision. With a current
build, use `--composer afterhours-legacy` to select the same workload.

```sh
trial=0
for variant in reference candidate candidate reference; do
  trial=$((trial + 1))
  taskset -c 4 scripts/bench-device.sh "runs/perf-$variant" "runs/perf-ah-$trial" \
    --composer afterhours --bars 8 --seed 12101 --rate 48000 \
    --threads 1 --slab 8192 --repeats 2
done
```

For the audio check, the reference generated each score once using eight
bars and seed 1729. Both executables rendered that score with four workers
at the same rate. The reference used 8,192-frame slabs and the candidate
used 517. Across Afterhours, Colossus, Monolith, Kinetic, and Phrase Legacy,
all 83 files matched byte for byte, including the exported scores and MIDI,
raw mixes, masters, and stems. Kinetic used 16 kHz and the other four used
48 kHz. The candidate bundles also passed the independent export checker.
[Raw timing samples, placement and replay digests](benchmarks/oryon-studio-dsp.json)
