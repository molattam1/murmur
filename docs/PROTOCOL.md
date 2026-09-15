# Evaluation protocol

Defined for this prototype on 2026-09-15. This document describes the implemented
procedure; it is not a registered independent study.

## Primary human-choice benchmark

- AER TravelMode, 210 independent travelers, four alternatives each.
- Fixed features from its documented example: generalized cost, terminal wait,
  income × air, and air/train/bus constants (car is reference).
- No current price assumptions. Dataset units are retained.
- Seeded 60% train / 20% validation / 20% test split by group, seeds 42–46.
- Each seed: 126 training, 42 validation, and 42 test travelers.
- Training-only RMS scaling. Ridge grid: 0.0001, 0.001, 0.01, 0.1.
- Validation-only temperature grid: 0.5, 0.75, 1, 1.25, 1.5, 2.
- Select on validation log loss, then score untouched test.
- Compare uniform probabilities, Laplace-smoothed training shares, conditional logit.
- Retain every seed. Repeated splits overlap and are not independent experiments.
- No feature or hyperparameter grid changes in response to reported test scores.

Primary probability metric: weighted log loss (lower is better).
Secondary: top-choice accuracy, multiclass Brier (summed across classes, range 0–2),
mean absolute choice-share error, and top-confidence ECE using ten fixed bins.
ECE is descriptive with small test sets; no statistical significance claim.

## Synthetic control

3,000 generated retail choices, seed 1729, four alternatives including buying nothing.
Three observed segments, generated utility heterogeneity, and sampled logit choices.
The estimator can represent the generating model through observed interactions:
this is a favorable recovery check, not out-of-model or human validation.
Use the same split and tuning procedure as the human benchmark.

## Numerical verification

- Compare the analytical training gradient against finite differences.
- Recover a known binary logit effect from synthetic data.
- Check normalization, extreme utilities, malformed data, weighted scoring, grouping,
  option-order invariance, simulation replay, and failure exits.
- Independently optimize each human-benchmark fit using SciPy BFGS with a numerical
  gradient; compare coefficients and objective values with Rust output.

## Local LLM trial

Use the fixed seed-42 test set, 42 travelers, with three arms:

1. Alternative attributes, no individual context.
2. Same attributes plus the recorded income/party-size context.
3. Same as 2, with the displayed alternatives reversed.

Each arm makes one deterministic-temperature completion per traveler. No observed
choices or row/group identifiers are included in prompts. The model is Qwen2.5-0.5B
Instruct Q4_K_M, through a pinned llama.cpp runtime. Numeric probabilities are an
uncalibrated elicitation baseline. This does not implement semantic similarity rating.
The statistical model receives training choices; the LLM is zero-shot and receives
no fitted coefficients. Their training regimes differ intentionally.

All 42 cases remain in scoring. Malformed model responses are counted and replaced
with uniform probabilities for the explicitly named fallback metric. Retain raw
outputs locally. Transport failures abort instead of masquerading as predictions.
The benchmark is public and old, so LLM pretraining contamination cannot be excluded.
An option-order change measures instability, not a treatment effect.

### Exploratory follow-up after the first run

The direct-probability trial produced many non-normalized responses. A second trial
therefore asks for nonnegative relative scores (0–100) and normalizes them in Rust.
It preserves the original result and repeats all three arms on the same 42 cases.
This is an adaptive engineering follow-up, not a fresh confirmatory holdout. It was
motivated by output validity, and any predictive improvement needs a new prospective
test. The scores are not calibrated merely because they are normalized.

## Retail example

Three invented segments, two scenarios, four alternatives including buying nothing.
Exact weighted shares and seeded Monte Carlo draws test the engine. A separate
six-completion local LLM run tests the inference path on the same offers. The final
interface uses relative scores; the original probability run is retained locally. Invalid
LLM responses suppress that scenario aggregate. Neither run estimates real demand.

## Performance

Report hardware, compiler, release-binary size, and repeated wall-clock timings.
Separate numerical simulation from LLM inference. Scenario inference is precomputed
per segment, so large draw counts measure categorical sampling, not LLM-agent speed.
No cloud usage fees are incurred by a local run; hardware, power and setup costs remain.
