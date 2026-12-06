# BangerLab agents

BangerLab is a native Rust laboratory for composition, computational graphs, sound synthesis and musical search. Evolution has a sound.

Start with [current state](docs/CURRENT_STATE.md), [architecture](docs/ARCHITECTURE.md), and the [experiment index](docs/experiments/README.md). Read the relevant specification before changing a versioned format.

- Use `cargo test --locked --offline` and `cargo build --release --locked --offline` after dependencies are available. Run `bangerlab --help` for entry points.
- Keep composition, rendering, and evaluation independently callable. Use named seed streams and a stable reduction order. Keep audio and control ports distinct and require an explicit causal delay for feedback.
- Use finite checks, exact frame boundaries and declared numerical tolerances. Record independent controls and failed experiments. Keep listening judgments distinct from signal metrics.
- Document the build, device, workload, repeats, affinity, and telemetry actually observed for performance claims. Preserve a portable baseline when evaluating target-specific flags.
- Update current state, known issues, and the experiment index when evidence changes. Keep audio, build output, local logs, and credentials out of Git. Commit coherent changes without disturbing unrelated work.

Extension guides and format guarantees are linked from the architecture document.
