# Verification record

Run locally on 2026-09-15 with Rust 1.98.1.

| Check | Result |
|---|---|
| `cargo fmt --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed |
| `cargo test --locked` | 14 tests passed |
| `cargo build --release --locked` | Passed |
| `cargo package --allow-dirty --locked` | Package built and verification compilation passed |
| Package allowlist | No local model weights, runtime, downloaded data, or raw run files |
| Python helper syntax | Passed |
| Local Markdown links | Resolved |
| Independent SciPy optimizer | Five fits matched within documented tolerances |
| Actual local model requests | 252 human-benchmark completions plus 12 retail completions executed |

The tests cover numerical stability and finite-difference gradients, coefficient
recovery, proper weighted scoring, respondent split isolation, deterministic replay,
option order invariance, malformed data, strict model output validation, remote URL
rejection, CLI error exits, and local HTTP failure propagation to suppressed reports.

The actual local AI tests include negative outcomes. Direct probability elicitation
failed normalization in 105/126 travel responses. Relative-score elicitation produced
126/126 structurally valid travel outputs but weak predictive performance. The final
retail run omitted alternatives in 3/6 completions, so both scenario aggregates were
suppressed. All of these results are retained; passing software tests does not mean
the model predicts markets accurately.

CI configuration is included, but GitHub-hosted CI has not run because the repository
has not been published. Cargo's missing public repository/homepage metadata warning
is expected for this local prototype. No hosted service or GUI was implemented.
The temporary local inference server was stopped after the experiments.

See [RESULTS.md](RESULTS.md) for measured metrics, limits, and reproduction commands.
