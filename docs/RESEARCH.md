# Research: synthetic audiences and decision simulation

Research date: 2026-09-15. This is an engineering research note, not an independent
audit of Sapien or a systematic literature review. Sources below are the company,
original papers, dataset documentation, and upstream runtime/model documentation.
Reported paper results are not reproduced unless explicitly identified in RESULTS.md.

## Verdict

A useful open-source project is feasible: a reproducible workbench for comparing
choice models, synthetic audiences, and real observations. The difficult asset is
validated audience evidence. Scaling generated opinions alone does not create it.

Start with constrained offer comparisons. Build a reliable measurement layer before
claiming market forecasting. Treat human responses, observed transactions, and model
outputs as different evidence types throughout the system.

## 1. What is actually known about Sapien

YC lists Sapien in Summer 2025 and describes synthetic populations for decisions.
This establishes company positioning and accelerator membership, not model quality.
[YC company profile](https://www.ycombinator.com/companies/outrove).

Sapien's site says it combines purchase, behavioral, demographic, survey, and public
conversation data; builds an audience; runs interviews/surveys/comparisons; and
returns interactive reports. Its team helps construct and interpret studies. It
advertises 93.3% average accuracy across 19 benchmark tests. The accessible site
does not disclose a scoring equation, per-test results, training contamination
controls, or independent replication. Its approach/population/benchmark navigation
resolved to the same homepage during this research. No public implementation was
verified. [Company site](https://www.asksapien.ai/).

**Inference:** plausible implementations include retrieval-grounded language-model
respondents, learned response models, statistical weighting, and analyst curation.
We cannot identify Sapien's particular combination from these materials. Rebuilding
the visible interaction is distinct from reproducing any underlying proprietary data.

## 2. Evidence that synthetic respondents can be useful

### Grounding in real people

Park et al.'s original 2024 study used interviews with 1,052 people. Its widely cited
85% figure is normalized against participants' own survey retest consistency, not
85% purchase prediction. Rich individual grounding is the important architectural
lesson; random demographic backstories are not equivalent evidence. The arXiv entry
has been revised and retitled since the original version, so comparisons must pin
versions. [Original version](https://arxiv.org/abs/2411.10109v1).

### Population conditioning

Argyle et al. investigated conditioning a language model on real survey participants'
sociodemographic backgrounds. It supports testing whether a model captures subgroup
response distributions in a defined domain. It does not establish a general-purpose
simulator for new products or another country. Our implication: preserve empirical
joint distributions and explicitly test subgroup performance.
[Original paper](https://arxiv.org/abs/2209.06899).

### Elicitation matters

Maier et al. compared direct numeric ratings with textual responses mapped through
embedding similarity to rating anchors. Their study covers 57 personal-care concept
surveys and 9,300 human responses. Their roughly 90% result concerns relative
correlation attainment; it is not individual purchase accuracy. The paper explicitly
states that anchor statements were manually optimized for those surveys, limiting
claims about unseen domains. This supports a future semantic-elicitation adapter,
with anchors selected only on training studies. We did not reproduce this study.
[Paper, methods and limitations](https://arxiv.org/html/2510.08338v2).

## 3. Evidence against treating generated opinions as human data

### Matching averages can hide wrong relationships

Bisbee et al. found that approximate agreement on average opinions coexisted with
too little variation and mismatched regression relationships. Prompt wording and
model changes also affected results. The engineering consequence is to evaluate
distributions, conditional relationships, and version stability, not just a single
aggregate score. [Political Analysis paper](https://www.cambridge.org/core/journals/political-analysis/article/synthetic-replacements-for-human-survey-data-the-perils-of-large-language-models/B92267DC26195C7F36E63EA04A47D2FE).

### Visual preference is not reliably inferred from plausible explanations

Kuric et al. compared simulations with 29 real design-preference studies involving
2,073 participants and report systematic discrepancies across model and persona
manipulations. Their findings concern visual design preference, not all decision
domains. They are a reason to validate creative testing separately from text offers
or price choices. Generated explanations should be labeled hypotheses rather than
evidence of why humans acted. [Original study](https://arxiv.org/abs/2605.18311).

### More simulations can create false precision

Huang et al. study uncertainty caused by human–LLM misalignment. They propose
calibrating simulation sample size using real data, with average-case coverage
guarantees under their framework. Simply treating all synthetic draws as independent
human observations does not provide these guarantees. Our prototype reports only
Monte Carlo standard errors for the assumed model; it does not implement their
human-calibrated confidence-set method.
[Original methodology](https://arxiv.org/html/2502.17773v6).

## 4. Three different systems that are often called “market simulation”

| System | What it produces | Evidence needed | Prototype decision |
|---|---|---|---|
| Synthetic survey | Model-generated responses to a stimulus | Paired human studies; prompt and subgroup checks | Local LLM adapter, exploratory |
| Discrete choice model | Conditional probability of choosing among available offers | Choice sets, attributes, observed selections | Primary numerical engine |
| Dynamic agent-based world | Evolving interaction, diffusion, market feedback | Transition and interaction data, dynamics validation | Defer |

AgentSociety demonstrates large-scale interacting LLM agents and an environment
engine. Its paper describes more than 10,000 agents and five million interactions.
That is relevant to social dynamics but adds machinery our independent offer
comparison does not require. Adopting it would not by itself validate merchant
conversion predictions. [Original paper](https://arxiv.org/abs/2502.08691).

For independent choices, begin with random-utility models. Conditional logit provides
a compact baseline; mixed or nested logit can later address richer substitution and
taste patterns. A basic logit model imposes restrictive substitution structure,
often described as independence of irrelevant alternatives. The foundational
reference is [Kenneth Train's Discrete Choice Methods with Simulation](https://eml.berkeley.edu/books/choice2.html).

## 5. Proposed research design

### Define the estimand before running models

Choose what the result means:

- Preference share among exposed eligible people?
- Stated intent in a survey?
- Actual purchase during a specified time window?
- Delivered contribution margin after returns and delivery costs?

These outcomes require different data and cannot be substituted for one another.
An apparent increase in purchase preference does not establish incremental profit.

### Collect the counterfactual choice set

Orders record selected products. They often omit alternatives shown, people who
bought nothing, exposure, stock availability, discounts, acquisition channel, or
competing offers. Without these, a model can learn the seller's assortment or
targeting policy rather than consumer preferences. Log exposures and availability;
include a real outside option; use controlled experiments for intervention effects.

### Fit without evaluation leakage

Use group splits for repeated respondents, merchant splits for transfer claims,
and chronological splits for future prediction. Keep whole product concepts out of
training for novel-concept claims. Tune prompts, persona construction, anchors,
feature transformations, regularization, and calibration on training/validation
only. Freeze the test set. Public historical examples can appear in LLM training.

### Compare against cheap alternatives

The minimum comparison is historical shares, an ordinary LLM prompt with the same
evidence, and a fitted choice model. Then test whether personas, retrieval, richer
elicitation, or agent interaction provide incremental value. Count malformed outputs
and refusals. Report time, tokens, and cost alongside accuracy. Do not cherry-pick
the most favorable seed or metric.

### Evaluate the actual decision

Use log loss and Brier score for probabilities, share error for aggregates, and
ranking/decision regret for alternative selection. Check calibration, subgroup
errors, stability under reordered options, and drift. ECE is noisy on small samples
and should not be interpreted as a confidence guarantee. A controlled synthetic
dataset is useful for debugging recovery, not for proving human fidelity.

## 6. What makes sense for Egyptian commerce

**Proposed, not validated:** narrowly evaluate offers with real exposure and outcome
records. Candidate dimensions include total price, delivery promise, return terms,
and payment options. Validate Arabic and English separately, including dialect and
wording effects. Do not infer sensitive traits from names or locations to manufacture
personas. Customer histories should remain scoped to the merchant that supplied them.

The strongest loop would be: propose a comparison → record a prospective prediction
→ run a small real experiment → observe purchase/delivery/return outcomes → evaluate
the prediction → update the model. When evidence is sparse, show sensitivity to
assumptions and recommend a measurement rather than an invented precise forecast.

## 7. Why Rust and what stays outside the core

Rust is our engineering choice for a portable CLI/library with a small deployment
footprint, explicit types, and fast numerical loops. It is not a claim that Rust
makes model inference cheaper: inference latency is largely in the external runtime.
Go would also be a reasonable service language; Python is easier for experimental
statistics. This design keeps optional Python research scripts and a language-neutral
JSON boundary while the production candidate core is Rust.

The original research prototype used two direct Rust dependencies for serialization. Model inference ran
in an optional separate local process. [llama.cpp](https://github.com/ggml-org/llama.cpp)
supports local inference and a compatible chat HTTP interface. We selected an
official quantized [Qwen2.5 0.5B artifact](https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF)
for a resource-bounded trial, not as a recommendation that this small model is
capable of market forecasting. Versions and checksums are recorded in LOCAL_MODEL.md.

## 8. What this prototype can actually establish

The public human benchmark is TravelMode: four alternatives for 210 travelers.
The official example specifies generalized cost, waiting time, and an income–air
interaction, with alternative intercepts. We use that specification to avoid picking
features based on held-out results. This is an old transport dataset, not modern
Egyptian commerce. [Dataset documentation](https://vincentarelbundock.github.io/Rdatasets/doc/AER/TravelMode.html).

Together, numerical tests, a synthetic recovery control, held-out human choices,
and local LLM ablations can establish that the workbench runs and exposes differences
between methods. They cannot establish product-market fit, causal pricing effects,
retail forecasting accuracy, or a reproduction of Sapien's claims.

## 9. Next experiment and stop rule

Recruit a small consenting merchant cohort and define one repeatable offer decision.
Estimate sample requirements from the baseline rate and minimum useful effect,
rather than choosing an impressive synthetic population size. Pre-register the
prediction and evaluation rule. Use held-out merchants/time periods and prospective
randomization wherever practical.

Advance only if the method improves the business decision relative to the simple
baseline and remains useful after inference cost. If LLM enrichment adds no reliable
value, retain the choice engine and remove the extra layer. An honest negative
benchmark is a useful open-source contribution.
