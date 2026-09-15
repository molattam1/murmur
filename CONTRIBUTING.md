# Contributing

Counterfactual is an experimental choice simulation library and CLI written in Rust.
Its name does not imply that observational predictions identify causal effects.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Only `serde` and `serde_json` are direct Rust dependencies. Prefer small modules
and explicit data formats over frameworks. Python scripts are optional benchmark
utilities, not runtime requirements. Keep network calls outside the modeling core.

## Research contributions

Specify the decision, population, data provenance, split unit, and baselines.
Evaluate on unseen studies or people. Fit scalers and tune parameters without test
labels. Report failed model responses, subgroup errors, and negative results.
Include exact model versions and run artifacts. Synthetic controls verify mechanics;
they cannot establish human validity. A small public historical benchmark can be
contaminated by language-model training data.

Do not submit private customer data, API keys, model binaries, or scraped personal
profiles. External datasets and model weights retain their own terms and are not
covered by this repository's MIT license. Add download instructions and checksums
instead of vendoring them. Contributions are under the project's MIT license.

