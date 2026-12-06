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
