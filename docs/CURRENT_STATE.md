# Current state

Genesis is a runnable native Termux workspace. The supported offline flow is
`compose → render` or `generate`. There are five data-driven genre presets,
nine differentiated voice kernels, a bounded independent signal patch runner,
two evolutionary searches, and opt-in Frontier mathematical experiments.

The 24-bar **Glass Meridian** and 16-bar **Iron Aurora** were rendered at 48 kHz
as stereo float32. Glass Meridian has nine aligned stems, including a
transition stem. The replay seeds, exact render commands, analysis and output
locations are in the [experiment index](experiments/README.md). Human listening
feedback is pending. The public GitHub remote is `Markon101/BangerLab`.

The checked-in paths target portable Rust with no custom unsafe DSP, host
plugins, external samples or model-server dependency. The build and tests were
run on `aarch64-linux-android`. Desktop Linux remains a portability target
awaiting live verification. See [known issues](KNOWN_ISSUES.md), [performance
evidence](PERFORMANCE.md), and [roadmap](ROADMAP.md).
