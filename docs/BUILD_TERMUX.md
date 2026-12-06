# Build and run on Termux

Keep the repository on Termux private storage. Use shared storage for
listening files and exports.

```sh
pkg install rust git
cd <repo-root>
cargo build --release --locked
cargo test --release --locked
cargo fmt --check
target/release/bangerlab --help
```

Use `--offline` with a populated Cargo cache. No proot, Python library, model,
or audio device is needed. Linux uses the same commands after installing Rust
and a native linker. Genesis uses stable method APIs including
`is_multiple_of` and declares Rust 1.87 as its source baseline
subject to the resolved dependencies' MSRVs. Rust 1.100.1 was used on the phone.

For a target-specific comparison, use a separate build directory and the same
inputs, release flags and CPU placement across runs.

```sh
rustc --print target-cpus
CARGO_TARGET_DIR=target/oryon RUSTFLAGS='-C target-cpu=native' \
  cargo build --release --locked
mkdir -p runs
scripts/bench-device.sh target/oryon/release/bangerlab runs/native-scout \
  --bars 64 --threads 1,2,4,6,8 --repeats 5
```

Use the default portable build for general deployment. Target-specific flags do
not establish a speedup on their own. Ask for a foreground window before a
controlled mobile benchmark and verify that it held using the placement trace.
