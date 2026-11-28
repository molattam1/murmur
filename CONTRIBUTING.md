# Contributing

Murmur is a Rust market simulation studio. The original Counterfactual research
binary and choice-modeling library live in the same crate.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Run `python3 scripts/studio_smoke.py` after the release build to check CLI and HTTP
parity. Use `cargo run -- serve` for the studio and `cargo run --bin counterfactual -- help`
for the research commands. Keep the embedded client free of build-time JavaScript dependencies. Python scripts are optional benchmark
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

The studio bundles DM Sans and Instrument Serif under the SIL Open Font License.
Font attribution and license text ship with both the source and the embedded client.
[DM Sans](web/fonts/DM-Sans-LICENSE.txt) · [Instrument Serif](web/fonts/Instrument-Serif-LICENSE.txt)
