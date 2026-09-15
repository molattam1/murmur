# Architecture

Status: working research prototype. No hosted service, database, browser application,
merchant connector, or distributed worker system is implemented.

## Boundary

```mermaid
flowchart LR
  A[Versioned JSON evidence] --> B[Dataset validation]
  B --> C[Group split]
  C --> D[Fit on train]
  D --> E[Select on validation]
  E --> F[Evaluate once on test]
  G[Assumed audience and offers] --> H[Exact mixture plus sampled choices]
  G --> I[Optional local LLM]
  F --> J[Auditable JSON reports]
  H --> J
  I --> J
```

## Implemented modules

| Module | Responsibility |
|---|---|
| `data` | Dataset contracts, validation, group split |
| `model` | ChoiceModel trait, stable softmax, weighted ridge conditional logit |
| `evaluate` | Baselines, train/validation/test protocol, proper scoring |
| `simulate` | Weighted segment mixture, exact shares, deterministic draws |
| `llm` | Explicit local-only HTTP calls, prompt ablations, strict response validation |
| CLI | File I/O and command dispatch |

All model calls and file access stay outside the statistical calculations. The library
has no implicit network behavior or telemetry. The optional inference command uses
`curl` directly without a shell, with a timeout, response size bound, and loopback-only
URL contract. Input text is never evaluated as code. Prompt isolation is helpful
but does not guarantee immunity to prompt injection; model text remains untrusted.

## Numerical model

For person i and available alternative j:

`utility(i,j) = sum_k coefficient[k] * feature(i,j,k) / train_scale[k]`

`probability(i,j) = softmax(utility(i,j) / temperature)`

Fit minimizes weighted mean negative log likelihood plus an L2 penalty. Training
uses RMS feature scaling and backtracking gradient descent; convergence is exposed.
Ridge strength and a small temperature grid are selected on validation log loss.
The model is not refit on test data. Alternative constants and person-feature
interactions are explicit input features, not hidden global state.

The scenario simulator combines per-segment logit probabilities using normalized
segment weights. Exact aggregation is available without simulated draws. Sampling
is optional and seeded; common random numbers reduce comparison noise across
scenarios. A million draws do not represent a million independent humans.

The simulator's segment coefficients are supplied assumptions. Fitted evaluation
models are emitted in reports and implement the same `ChoiceModel` trait. A future
product can store them with their schema and provenance; the prototype does not
automatically transfer transport coefficients to retail scenarios.

## Extensibility

Add a Rust model by implementing `ChoiceModel::probabilities`. Variable choice-set
sizes are supported. Features can encode observed segments and interactions. A new
dataset adapter only needs to emit the JSON schema; it can be written in any language.

Future inference adapters should operate over a request/response boundary rather
than link heavyweight inference libraries into the numerical core. Candidate models:
nested logit, mixed logit, calibrated LLM feature enrichment, and semantic rating
elicitation. Each needs separate benchmark evidence before becoming a default.

Do not train a model on synthetic labels and call its agreement with those labels
human accuracy. Do not let an LLM set both the hypothesis and its “ground truth.”

## Production evolution, only if the pilot succeeds

1. A thin API authenticates the tenant and creates an immutable study specification.
2. PostgreSQL holds study/job metadata; object storage holds evidence snapshots.
3. Workers process bounded chunks with idempotent job keys, retry limits, cancellation,
   timeouts, quotas, and inference budgets. Failed chunks remain visible.
4. Reports include source hashes, feature/prompt/model versions, uncertainty type,
   calibration domain, and applicable validation evidence.
5. A separate evaluator ingests prospective observed outcomes. Recommendations never
   become observed outcomes merely because a merchant accepted them.

Start with a single deployable service and worker. Add queue infrastructure only
when measured throughput requires it. The independent-choice workload scales with
number of cases × alternatives × features, not all-to-all agent conversations.

## Vlundr integration proposal

Keep this repository standalone and domain-neutral. A future Vlundr adapter exports
authorized, minimized evidence from Commerce into an isolated simulation workspace.
Commerce retains order, catalog, stock, payment, and fulfillment authority. The
simulator returns recommendations and never directly mutates commercial truth.

No identifiable cross-merchant pooling. Treat raw research, model prompts, retained
responses, embeddings, and fitted artifacts as potentially sensitive derived data.
Exports/deletions must cover these artifacts too. Aggregated network learning would
need its own documented permission and disclosure policy.

## Current limitations

- Conditional-logit substitution assumptions; no estimated mixed-logit distribution.
- No causal identification, supply constraints, competition dynamics, or demand forecasting.
- Scenario weights and coefficients are user-supplied, not automatically learned.
- No human-calibrated confidence intervals or automatic out-of-domain rejection.
- Small local LLM trial; no claim about frontier models or SSR performance.
- File-based CLI, not a production multi-tenant service.

