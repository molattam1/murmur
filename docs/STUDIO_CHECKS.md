# Studio performance and verification

## Offline timing

Measured November 28, 2026 on an Apple M5 Pro, arm64 macOS 27.3, rustc 1.100.1. The Murmur 0.2.0 executable was 3,318,384 bytes including the studio, both fonts and the HTTP client.

| Mode | Decision periods | Paths | Median end-to-end time |
| --- | ---: | ---: | ---: |
| Static | 1 | 1 | 2.44 ms |
| Dynamic | 12 | 1 | 2.49 ms |
| Hyperdynamic | 12 | 128 | 2.55 ms |

The table records the final release run. Across repeated checks during integration, mode medians ranged from about 2.4 to 3.1 ms.

The benchmark launches a fresh release process for each run, reads the Pocket Press file, prepares its profile, runs the selected mode at seed 42 and writes the JSON report to stdout. It warms each mode once, cycles through the three modes 31 times and reports the median wall time. The timer ends before Python parses the output. The file and executable are warm in the OS cache.

```sh
cargo build --release --locked
python3 scripts/bench_study.py
```

These timings cover one small local file on a single workstation. AI inference adds provider-dependent latency. Increasing simulation depth from one snapshot to 128 paths does not increase the number of model requests.

## Reproduce the release checks

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
python3 scripts/studio_smoke.py
cargo package --allow-dirty --locked
```

- **Numerical behavior.** Tests check static probabilities against an independent expression, dynamic reach against a closed form and hyperdynamic reproducibility across seeds. They cover input extremes, segment aggregation and the direction of changes to value and friction.
- **Input and replay.** Tests exercise UTF-8 text, mixed materials, file and response limits, explicit overrides, round trips, provenance checks and preservation of saved output after a failed run.
- **Provider calls.** A local HTTP fixture checks the outgoing content types, authentication, failure handling and a complete structured response. See the provider guide for live inference coverage. [Provider guide](PROVIDERS.md)
- **Studio and API.** The HTTP smoke test launches the release binary on an ephemeral loopback port. It checks embedded asset delivery, content-security headers, body-size errors, foreign origins, and equality between CLI and API results for the bundled example. Four concurrent requests occupy all worker slots against a loopback provider fixture. The test verifies that status stays responsive, a fifth request receives HTTP 429, and all slots are available again after upstream failures.
- **Historical comparison.** The original travel and synthetic evaluation was repeated separately. Its results describe the fitted research model, which answers a different question from the studio simulator. [Held-out benchmark](BENCHMARK.md)

For version 0.2, all 31 Rust tests passed, including the 14 retained research tests. The crate passed all-target checks with its declared minimum Rust version of 1.85.0. Formatting, Clippy with warnings denied, the release build and verification of the distributable Cargo package passed. A fresh Cargo installation in an isolated prefix also passed the HTTP smoke test.

## Buyer studies in version 0.3

All 37 Rust tests passed. The new cases cover frozen designs, invalid or duplicate returns, exact price comparisons, confounded attributes and keeping each person's choices together across training, tuning and testing. The release smoke test sends the same 15 generated returns through the CLI and API and checks that they produce identical reports.

A Chromium walkthrough at widths from 320 to 1440 pixels covered preparing a study, opening the downloaded questionnaire offline, changing an answer, downloading the response, importing it and exporting its report. A separate run with 20 generated returns exercised the held-out model and both baselines. These checks used browser-driven and generated answers. The project has yet to collect prospective buyer outcomes for this workflow. [Field study guide](FIELD_STUDIES.md)

## Browser walkthrough

The release was exercised in Chromium at desktop, tablet and mobile sizes, including 320-pixel and 360-pixel phone widths. The walkthrough covered starting a blank study, submitting a text attachment, changing modes and overrides, opening the method guide, navigating report tabs by keyboard, switching between chart and table, and downloading parseable JSON. A separate browser check used a local provider fixture to draft assumptions, corrected the alternative with Edit as offline brief, and verified a second run used the correction without contacting the provider again. The README image was captured from the running local service.

## Operational scope

The studio runs on a trusted local machine. Public deployment would require additional work on authenticated access, tenant quotas, monitoring, sustained throughput and recovery. Market validation would require prospective customer observations.
