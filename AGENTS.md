# BangerLab agents

BangerLab is a native Rust laboratory for composition, computational graphs, sound synthesis and musical search. Evolution has a sound.

Start with [current state](docs/CURRENT_STATE.md), [architecture](docs/ARCHITECTURE.md), and the [experiment index](docs/experiments/README.md). Read the relevant specification before changing a versioned format.

- Use `cargo test --locked --offline` and `cargo build --release --locked --offline` after dependencies are available. Run `bangerlab --help` for entry points.
- Keep composition, rendering, and evaluation independently callable. Use named seed streams and a stable reduction order. Keep audio and control ports distinct and require an explicit causal delay for feedback.
- Use finite checks, exact frame boundaries and declared numerical tolerances. Record independent controls and failed experiments. Keep listening judgments distinct from signal metrics.
- Put new listening tests, controls, scores, reports and test logs under a fresh study directory in `$BANGERLAB_STUDY_DIR` (or an OS-appropriate directory outside Git on desktop; default to `/sdcard/Download/BangerLab/` on Termux). Keep source, tests and research documentation in Git. Leave existing listener references in place.
- Review each new musical generation through multimodal audio input. Record which audio you heard, specific listening observations, and any resulting changes separately from measurements. If audio input is unavailable, state the gap. Stereo MP3 excerpts worked in the Orbit reply study.
- Document the build, device, workload, repeats, affinity, and telemetry actually observed for performance claims. Preserve a portable baseline when evaluating target-specific flags.
- Update current state, known issues, and the experiment index when evidence changes. Keep audio, build output, local logs, and credentials out of Git. Commit coherent changes without disturbing unrelated work.

Extension guides and format guarantees are linked from the architecture document.

The research entry points are [prior art](docs/research/PRIOR_ART.md) and
[Frontier Mathematical Synthesis](docs/research/mathematical_synthesis/README.md).
Use `math evaluate` for agent-authored equation candidates. Use
`scripts/bench-device.sh` for device placement evidence and
`scripts/verify-bundle.py` for independent export checks.
