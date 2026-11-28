# Inside Murmur

One Rust crate builds two executables. `murmur` runs concept studies and serves an embedded studio. `counterfactual` runs the original structured simulations, held-out evaluations and local model benchmarks. Both use the choice-modeling library in `src/`.

```mermaid
flowchart LR
  A[CLI or local studio] --> B[Bounded brief and attachments]
  B --> C[Offline assumptions]
  B --> D[Configured model API]
  C --> P[Validated product profile]
  D --> P
  P --> E[Rust scenario engine]
  E --> F[Report with inputs and path summaries]
  F --> R[Local replay]
  R --> E
```

## From a brief to a study

1. The CLI reads a quoted idea, UTF-8 stdin or up to four files. The browser sends the same study contract as JSON. The adapter validates names, extensions, byte limits and UTF-8 text. Binary media goes inline to the explicitly enabled provider.
2. The offline parser copies text and reads optional labeled lines. Unknown value and friction take the neutral defaults of 0.5. Plain prose alone therefore gives different product descriptions the same baseline curve. Optional AI uses one request to propose a profile from the combined materials. The validated result supplies the same inputs to the numerical engine.
3. Study orchestration records the profile source, initial numeric inputs, filenames and any user overrides. The engine sees effective values. Provider credentials, raw media and HTTP responses stay out of the report.
4. The CLI can save JSON with an atomic replacement in the output directory. The studio creates a local browser download. Replay loads the profile, seed and mode, validates the report version, and recomputes all derived results. Replay applies the implementation in the running binary. Retain the binary or source revision for a long-lived archive.

## What the modes calculate

Three assumed segments choose among the proposed offer, the incumbent alternative and deferring. Each segment has its own sensitivity to perceived relative value and switching friction. For someone aware of the offer, its initial utility is `value sensitivity × relative value − friction sensitivity × friction`. A softmax maps the three utilities into choice probabilities. Multiplying by awareness gives the share choosing the offer in the whole segment. Segment weights are 25%, 50% and 25%. The profile describes the audience. The segment names and coefficients come from the scenario engine.

| Mode | Calculation | Reported outcome |
| --- | --- | --- |
| Static | One decision at 25% launch awareness | Weighted choice share and cohort contributions |
| Dynamic | Twelve decisions. Each additional period reaches 13% of the still-unaware audience. | A deterministic time series and final-period segment shares |
| Hyperdynamic | 128 seeded, twelve-period scenarios. The prior period's share affects referrals and competitive response. Persistent shocks change utility. | Period means, pointwise 10th–90th percentiles and final segment means across paths |

A period is an abstract decision occasion. Shares across periods can include the same people. The path band describes the dispersion of modeled scenarios. Estimates of demand or forecast uncertainty require observed customer choices and independent validation.

`parameters` and the segment records expose the constants. `method`, `interpretation` and `next_steps` travel with each export. Static and dynamic calculations ignore the seed. Hyperdynamic runs reuse the seed so a changed input can be compared under the same sequence of shocks.

## Local HTTP contract

Run `murmur serve` and open the address printed to stderr. Use `--port 0` for an available port. The service binds IPv4 loopback, validates Host and Origin, and serves bundled assets under an explicit content security policy. Four workers can handle studies concurrently. Reads have a 12 MiB body cap and a 30-second upload deadline. Each model request has its own timeout. The service retains no run history. Browser downloads and CLI export paths are user-managed.

| Route | Purpose |
| --- | --- |
| `GET /api/status` | Configured model ID or null. Model availability is checked when a study runs. |
| `GET /api/example` | A computed Pocket Press study with its editable source brief |
| `POST /api/studies` | Run a JSON request and return the report |
| `GET /` | Embedded HTML client, served with local scripts, styles and fonts |

```sh
curl -s http://127.0.0.1:7878/api/studies \
  -H 'Content-Type: application/json' \
  -d '{"brief":"A repair kit for bike commuters","mode":"dynamic","seed":42,"value":0.7}'
```

Required study fields are `mode` and `seed`. Supply a nonempty `brief` or `attachments`. Each attachment has a plain `name` and standard base64 `data`. Optional fields are `ai` (default false), `value` and `friction` (both 0–1). Validation errors return 4xx with an `error` string. An unavailable worker slot returns 429. Provider failures return 502 and omit upstream response bodies.

## Research tools

| Module | Responsibility |
| --- | --- |
| `data` | Validate alternatives and cases, separate train/validation/test by respondent |
| `model` | Stable softmax, weighted ridge conditional logit with train-only RMS scaling |
| `evaluate` | Baselines, validation-only model selection, test-set scoring |
| `simulate` | Specified segment mixtures, exact probabilities and repeatable draws |
| `llm` | Local-only model comparison using prompts, ablations, strict output validation |
| `intake`, `market`, `study` | Concept preparation, simulation and report orchestration |
| `src/bin/murmur`, `web/` | CLI, loopback API and embedded browser client |

Research coefficients fitted on travel choices stay in research reports. A new domain needs its own choice data, baselines and calibration checks. The research benchmark includes a reproducible download, dataset split and comparison with an independent optimizer. [Results and reproduction](BENCHMARK.md)

## Deployment scope

This release is a single-user tool on a trusted workstation. Public hosting would require authenticated users, tenant isolation, provider quotas and cost limits, request and job lifecycle management, operational monitoring and load tests. The local service intentionally listens on loopback. [Delivery plan](BUILD_PLAN.md)

## Reuse a profile from the terminal

```sh
murmur study 'A repair kit for bike commuters' --value 0.65 --friction 0.3
printf '%s\n' 'An espresso subscription for night-shift staff' | murmur study - --mode dynamic
murmur study --file examples/pocket-press.md --mode hyperdynamic --out runs/coffee.json
murmur replay runs/coffee.json --friction 0.7 --json
```

Use `Title:`, `Audience:`, `Benefit:`, `Alternative:`, `Relative value:` and `Friction:` on separate lines for a structured offline brief. Other lines provide the free-form idea. `--out` saves a report, while `--json` writes it to standard output for pipelines.

The original research CLI remains available from a checkout:

```sh
cargo run --release --locked --bin counterfactual -- simulate examples/retail.json runs/retail.json 10000
cargo run --release --locked --bin counterfactual -- help
```

For versioned archives, keep the report's `engine_version` with its `schema_version`. Source metadata distinguishes the model's initial value and friction from the values actually used after user overrides.

## Buyer choice studies

The studio serves the organizer workspace at `GET /field`. The CLI exposes the same Rust functions through `murmur field design`, `ballot` and `analyze`. Both entry points operate on a versioned, frozen study specification.

| Route | Input | Output |
| --- | --- | --- |
| `GET /api/field/example` | None | An editable two-offer price brief |
| `POST /api/field/design` | Price brief | A crossed-price study specification with four tasks |
| `POST /api/field/ballot` | Study specification | Downloadable, self-contained participant HTML |
| `POST /api/field/analyze` | JSON object with `design` and `responses` | Sample counts, per-task shares, observed price differences for the starter design and eligible respondent-holdout results |

The worker limit, loopback binding, same-origin checks, body cap and upload deadline apply to the field endpoints. The web service processes responses in memory. The organizer manages the files and their retention. The released questionnaire is independent of the private organizer service. Each answer file references the SHA-256 fingerprint of its design. [Workflow and interpretation](FIELD_STUDIES.md)
