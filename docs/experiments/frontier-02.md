# FMS-02 · Frontier v2 Mathematical Synthesis, Cascade Voice & Held-Out Audits

Machine-readable measurements: [frontier-02.json](frontier-02.json).

## Replay

```sh
bangerlab math frontier2 --seed 1729 --rate 48000 --out runs/frontier-02
bangerlab synth --instrument cascade --note A2 --duration 6.0 --seed 1729 --out runs/frontier-02/cascade-voice-A2.wav
bangerlab oracle evaluate runs/frontier-02/cascade-voice-A2.wav
bangerlab oracle audit-equation presets/experiments/difference-product.json
bangerlab oracle audit-equation presets/experiments/equation-elite-0-0.json
bangerlab oracle audit-equation presets/experiments/equation-elite-4-3.json
```

## Controlled Results (`seed = 1729`, `rate = 48000 Hz`)

1. **`SpectralCascade` (16-shell skew-symmetric triad model)**
   - **Inviscid conservation (1 s unforced RK4)**: start energy `0.1729`, end energy `0.17290000000000047`, max relative drift `6.58e-15`.
   - **Driven vs. linear control (4 s probe, 110 Hz, `stretch = 1.04`)**: driven (`coupling = 18.0`) transferred `51.52%` mean energy into shells `n >= 2` (`spectral_centroid_hz = 315.29 Hz`, `spectral_bandwidth_hz = 209.40 Hz`), compared with `0.0%` (`spectral_centroid_hz = 126.72 Hz`, `spectral_bandwidth_hz = 43.03 Hz`) for the matched linear control (`coupling = 0.0`).
   - **Playable `Kind::Cascade` voice (`A2`, 6.0 s)**: passed all technical checks (`peak = 0.2535`, `loudness_proxy_dbfs = -18.44 dBFS`, `spectral_centroid_hz = 318.89 Hz`, `spectral_flux_mean = 0.0845`).

2. **`WavePacketField` (24-packet directional binaural field)**
   - **Energy invariance (3 s)**: focused $L^2$ energy `0.0797604234` vs. dispersed control `0.0797604232` (`relative_l2_diff = 2.18e-9`).
   - **Space-time concentration**: peak focusing ratio `3.095x` (`crest_factor_db` `28.61 dB` vs. `18.80 dB`), $L^4 / (L^2)^2$ concentration ratio `11.353x` (`78.327` vs. `6.899`).

3. **`SpectralCurve` (20-mode quantile resonator with $\Lambda = 9.126634$)**
   - Spacing entropy `2.8200` (mean step ratio `1.0898`, max ratio `6.974`) vs. matched linear harmonic control `2.9444` (step ratio `1.0`), shifting rendered centroid from `268.84 Hz` to `215.99 Hz` and crest factor from `23.05 dB` to `17.07 dB`.

4. **Held-Out Multi-Register & $2\times$-Oversampled `oracle audit-equation` Findings**
   - `difference-product.json`: `all_stable = true`, `max_alias_excess_db = 1.76e-8 dB`, `max_dc = 0.000656`.
   - `equation-elite-0-0.json`: `all_stable = true`, `max_dc = 0.00553`, but `alias_excess_db` climbs monotonically across `[55, 146.83, 440, 1318.5] Hz`: `0.013 -> 0.137 -> 1.132 -> 4.052 dB`.
   - `equation-elite-4-3.json`: `all_stable = false` due to `0.3317` DC offset across every register, with `inharmonic_share` rising from `0.490` at `55 Hz` to `0.916` at `1318.5 Hz`.
