# Held-out choice benchmark

On November 28, 2026, the Rust conditional-logit evaluator reproduced **70.0% top-choice accuracy on historical travel decisions**. A baseline that always picked the most common training choice achieved 30.5%. This experiment measures a model fitted to observed choices in one travel dataset. The studio's launch simulations require their own prospective customer evidence.

| Test data | Model | Top-choice accuracy | Log loss ↓ | Brier score ↓ | Share MAE ↓ |
| --- | --- | ---: | ---: | ---: | ---: |
| Human travel | Historical shares | 30.5% | 1.361 | 0.738 | 0.071 |
| Human travel | Conditional logit | 70.0% | 0.984 | 0.450 | 0.049 |
| Synthetic retail | Historical shares | 51.4% | 1.230 | 0.659 | 0.017 |
| Synthetic retail | Conditional logit | 72.3% | 0.672 | 0.380 | 0.011 |

Each row averages five test splits using seeds 42–46. The evaluator shuffled respondent groups, fitted on 60%, tuned regularization and temperature on 20%, and scored the remaining 20%. The human data contain 210 travelers choosing among four transport modes. Each test split contains 42 travelers, with 138 distinct travelers across all splits. Repeated observations limit what the variation across splits can establish. Share MAE measures the average absolute error in the aggregate choice share per alternative. [Evaluation protocol](PROTOCOL.md)

Travel accuracy ranged from 64.3% to 76.2% between splits. The fitted model had higher mean calibration error than the historical baseline (0.142 versus 0.094, ten confidence bins). Synthetic retail uses 3,000 generated choices with a known logit decision rule. Its score measures recovery under conditions favorable to the estimator.

## Reproduce

From the repository root, run the following commands. The preparation script fetches the public travel data, verifies the SHA-256 digest and generates the synthetic control locally using seed 1729.

```sh
python3 scripts/prepare_data.py
cargo build --release --locked --bin counterfactual
target/release/counterfactual evaluate data/travel.json runs/travel.json
target/release/counterfactual evaluate data/synthetic.json runs/synthetic.json
```

The JSON reports contain test IDs, selected models, predictions and metrics for each split. To compare the Rust fit with an independent optimizer, run the following against the generated travel report.

```sh
uv run --no-project --python 3.13 --with scipy==1.18.1 python scripts/reference_check.py
```

## Reproduction record

- **Source.** The downloaded TravelMode CSV matched the pinned SHA-256 digest `19eba878f6f0c7f2318f6724e83f6eb0de73a43aeecb586fab39d53963507657`. The original script retains its September preparation date in the dataset description. This download and evaluation took place on November 28. [Source CSV](https://vincentarelbundock.github.io/Rdatasets/csv/AER/TravelMode.csv)
- **Environment.** Apple M5 Pro, arm64 macOS 27.3, rustc 1.100.1, release profile, Python 3.15.2 for data preparation. The original evaluator at commit `56d025c2bb0b` reported 192 ms for the complete travel evaluation and 5.958 s for synthetic retail. Each timing covers all five splits, fits, validation and scoring, excluding data preparation, CLI JSON I/O and model inference.
- **Agreement.** The integrated release binary produced the same individual predictions, metrics and selected models as the original evaluator. All ten selected fits converged. Across the uniform, historical-share and conditional-logit models, the largest absolute difference from the archived means, minima and maxima for all five metrics was below 2 × 10⁻¹⁴. SciPy 1.18.1 independently fitted all five travel training splits. The largest coefficient discrepancy was 5.90 × 10⁻⁵ and the largest penalized-objective discrepancy was 4.09 × 10⁻¹¹. [Archived results](RESULTS.md)
