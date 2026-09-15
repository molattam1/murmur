# Counterfactual

**A small, auditable workbench for choice simulation and synthetic-audience experiments.**

Written in Rust. MIT licensed. Offline by default. Two direct Rust dependencies.
An independent project inspired by the question behind synthetic market research;
not affiliated with Sapien and not a reproduction of its proprietary system.

## What it does

- Compare offers across weighted audience segments, including a “buy nothing” option.
- Compute exact modeled shares and replayable Monte Carlo samples.
- Fit a conditional choice model and evaluate it against simple baselines.
- Run optional local LLM comparisons, including persona and option-order ablations.
- Preserve model parameters, prompts, failures, provenance and measured results.

**Experimental:** simulated preference is not observed demand. This prototype does
not validate retail conversion or causal price effects. The included retail example
uses explicitly invented assumptions. The public human benchmark is travel choice.

[Research](docs/RESEARCH.md) · [Architecture](docs/ARCHITECTURE.md) ·
[Evaluation protocol](docs/PROTOCOL.md) · [Measured results](docs/RESULTS.md)

## Try it — no API key or model required

Install a current stable Rust toolchain, then:

```sh
cargo build --release --locked
target/release/counterfactual simulate examples/retail.json runs/retail.json 10000
```

Open `runs/retail.json`. It compares a baseline apparel assortment with a discount,
reports each segment's modeled preferences, and separates exact shares from sampled
shares. Change prices, delivery times, coefficients, or weights in the example and
rerun. Model assumptions are preserved in the result.

The binary can be copied to another compatible system without a Python or Node
runtime. Building requires Cargo to fetch the locked Rust dependencies once.

## Reproduce the benchmarks

The optional data preparation script uses Python's standard library. It downloads a
checksum-pinned public dataset and creates a separate synthetic control. Raw third-party
data are ignored by Git and retain their original terms.

```sh
python3 scripts/prepare_data.py
target/release/counterfactual evaluate data/travel.json runs/travel.json
target/release/counterfactual evaluate data/synthetic.json runs/synthetic.json
python3 scripts/performance.py
```

The evaluation uses fixed seeds 42–46, group-separated train/validation/test splits,
and validation-only tuning. It reports log loss, accuracy, Brier score, share error,
and calibration error. Repeated splits overlap; they are not independent studies.

Optional independent optimizer verification:

```sh
uv run --with scipy python scripts/reference_check.py
```

## Run an actual local AI study

Start a compatible local model server using [these pinned setup instructions](docs/LOCAL_MODEL.md).
The `curl` executable is required for LLM commands only.

```sh
target/release/counterfactual llm-study \
  examples/retail.json runs/llm-retail.json \
  http://127.0.0.1:8097/v1/chat/completions \
  Qwen2.5-0.5B-Instruct-Q4_K_M
```

This makes one relative-score request per segment per scenario and normalizes the
scores in Rust. It does not manufacture a human sample size. Failed outputs remain
visible; an invalid segment suppresses the scenario aggregate.

For human-benchmark ablations:

```sh
# Direct probability elicitation — retained as an intentionally simple baseline.
target/release/counterfactual llm-evaluate \
  data/travel.json runs/llm-travel.json \
  http://127.0.0.1:8097/v1/chat/completions MODEL_NAME 42 42

# Relative scores, normalized by the engine.
target/release/counterfactual llm-evaluate-scores \
  data/travel.json runs/llm-travel-scores.json \
  http://127.0.0.1:8097/v1/chat/completions MODEL_NAME 42 42
```

Numeric validity does not establish calibration. Small models may fail badly; the
workbench preserves negative results rather than dropping inconvenient responses.
Each benchmark command makes up to three requests per case, sequentially. It has
per-request timeouts but does not yet resume partial runs. Raw prompts are local
files; use only data you are entitled to process.

## Extend it

The core is a library as well as a CLI. Implement `ChoiceModel` for another numerical
model, or emit the versioned JSON inputs from another language. The HTTP adapter is
separate from statistical code. No agent framework or embedded inference runtime.

Source map: `src/data.rs`, `src/model.rs`, `src/evaluate.rs`, `src/simulate.rs`,
`src/llm.rs`. The schema rejects unknown fields rather than silently accepting typos.
`group` is the respondent/study identifier used to prevent split leakage.

Current omissions: hosted UI/API, merchant connectors, distributed jobs, human-calibrated
intervals, automatic population synthesis, and causal identification. See the
[architecture](docs/ARCHITECTURE.md) for the proposed path beyond the prototype.

## Verify and contribute

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

See [CONTRIBUTING.md](CONTRIBUTING.md). Source code is [MIT](LICENSE). External datasets,
model weights, and runtimes are not relicensed or bundled. No telemetry. No paid
service required for the included offline simulation.
