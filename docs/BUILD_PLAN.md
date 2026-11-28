# Murmur delivery plan

## Starting point and intended outcome

The original Counterfactual crate takes structured datasets or study JSON. It has a conditional-logit implementation, split-based evaluation, a seeded scenario simulator and a local model benchmark. An idea in plain English needs a friendlier entry point. The first release targets a founder or researcher working on one machine, from idea intake through a report they can inspect, export and reproduce.

A successful first session takes one CLI command, or opening the studio and submitting a brief. A user can see which assumptions produced the result, vary them and identify a claim worth testing with customers. The time axis represents decision periods. The probabilities represent choices within an assumed population. Neither has a conversion into units sold.

## Implementation sequence and acceptance criteria

| Stage | Changes and dependencies | How to accept it |
| --- | --- | --- |
| 1 · Inventory | Inspect the schema, binary, benchmark reports, tests, CI and toolchain. Preserve the original executable, commands, examples and datasets. | Build the legacy binary, run its tests and reproduce its retail example. Keep historical measurements labeled with their own workload. |
| 2 · Contract | Define a normalized product profile, three modes, a seed, input limits and a versioned JSON report. Share the study function across the CLI and HTTP service. | Equivalent inputs produce equivalent reports through both entry points. The report contains model assumptions, alternative, audience, segment weights and shares, trajectory and method. |
| 3 · Modeling | Implement a static choice snapshot, a multi-period deterministic trajectory and a seeded ensemble with feedback and market shocks. Reuse stable choice mathematics. Define how to aggregate paths and summarize their spread. | Check probability bounds, weights, weighted segment totals, seed replay, path variation and direction of sensitivity to value and switching friction. Distinguish path percentiles from human confidence intervals. |
| 4 · Intake | Combine a brief with bounded attachments. Handle UTF-8 text offline. Route supported media to an explicitly selected multimodal API, using operator-configured endpoint, model and optional credentials. Normalize once before simulating in Rust. | Cover empty and mixed briefs, oversized or unsupported files, invalid base64 and malformed provider responses. Exercise a real HTTP mock and confirm errors are actionable without disclosing credentials. |
| 5 · Command line | Add a default Murmur binary with a study command, repeatable file option, seed, mode, input from stdin, numeric assumption overrides, human-readable summary, JSON and file output. Add report replay so paid model calls are avoidable. | Run a first study from a quote, a pipe and a file. Export parseable JSON. Replay assumptions with altered mode or inputs. Invalid input exits nonzero. Verify installed help. |
| 6 · Studio | Embed the app inside the Rust binary. Open on a computed example. Make the brief, attachment names, three modes and assumptions editable. Render the result with an accessible trajectory, cohort details, interpretation and export. | Run an offline study, change mode, change a numeric input, test error feedback and download the result. Inspect the app at desktop, tablet and phone widths and check keyboard access. |
| 7 · Service | Serve the studio and same-origin JSON API on loopback. Bound accepted request size, slow uploads and concurrent work, keep blocking inference off the async event loop and avoid logging briefs or secrets. | Check health/status, validation failure, body-size failure, rejected foreign origins and successful requests. Exit cleanly on interruption. Package every web asset needed by the installed executable. |
| 8 · Release evidence | Measure end-to-end release CLI timings for all three modes with the same brief, machine and seed. Update the quick start, architecture and model/provider notes. Run CI locally and exercise both binaries. | Report the hardware, workload, sample count and median timing. Separate startup and model-provider latency where appropriate. Cargo formatting, lint, tests, release builds and packaging checks pass. |

The model, media adapter and studio can proceed in parallel after stage 2. The integration owner connects their contracts, checks errors through both entry points, reviews exported data and verifies the packaged result.

## Design decisions

- Keep simulation and analysis in Rust. A small browser client handles input, charts and local report downloads. A release binary includes the UI and runs without a JavaScript build system.
- Use explicit numeric assumptions for offline text. The same assumptions yield the same underlying scenario across similarly configured products. With AI enabled, one synthesis request proposes the profile. Every numeric assumption remains inspectable and can be changed.
- Limit the scenario ensemble independently of the volume of source material. This bounds CPU work and makes stress testing independent of API request count.
- Keep uploaded data in memory for the current request. Provide an explicit export so the researcher decides where a report lives. Include sufficient model inputs for a local replay without re-uploading media.
- Keep observed benchmark accuracy, elapsed runtime, and synthetic market-share estimates in separate reports. Each answers a different question.

## Release boundaries

The intended deployment is an operator-run loopback application. An internet-facing service needs a separate deployment review covering user identity, quotas and provider spend, storage policies, transport termination, observability and load testing. Multiple operators, a job queue and a hosted gallery are outside this release.

Predictive validation requires new evidence. Choose a decision and audience, record the assumptions and predicted shares before collecting outcomes, recruit or observe that audience with permission, compare against status quo and historical-share baselines, and publish error and calibration by segment. The travel benchmark documents an existing model on a separate task. Preparation of this product does not establish its predictive validity for a new audience.

## Acceptance scenarios

1. **First-time founder.** Install the binary into a clean prefix and launch the studio. The startup address must resolve, the bundled example must compute successfully, and every visible asset must load with external network access unnecessary. New study clears the example. An empty submission must explain what to supply.
2. **Researcher with existing notes.** Submit the same Unicode brief through stdin, a text attachment and the HTTP API. With identical assumptions, mode and seed, compare the entire numerical result. Filenames belong in source metadata. A failed run must preserve any previously saved report.
3. **Designer with a prototype.** Add a written brief and product photo. Choosing AI sends both in one explicit request. The operator chooses the model. Show an actionable error if the provider rejects an input type or returns an invalid profile. Keep the original materials out of exports.
4. **Founder comparing two launches.** Save a hyperdynamic report, rerun it offline and check every output point. Vary only friction while holding the seed constant and compare cohort results. Display both the original and effective assumption so another reader can reconstruct the change.
5. **Busy workstation.** Hold four provider calls open, check status, then submit one additional study. Return a clear busy response. Complete both successful and failed upstream requests and verify that all four slots are reusable. Never retry a paid call implicitly.
6. **Reviewer assessing evidence.** From the README, reach the numerical method, the performance workload, the historical benchmark, and the actual local model trial. Each result identifies what was measured, on what inputs and with which limits.

## Path to a public service

| Decision | Work before release | Evidence to retain |
| --- | --- | --- |
| Who may submit work? | Implement authentication, tenant isolation and per-user upload and inference budgets. Choose whether users bring provider credentials or share a service account. | Integration tests across two tenants and a quota exhaustion test using a fake provider |
| What survives a restart? | Establish retention and deletion rules with the operator. If asynchronous jobs are required, persist specifications, cancellation state and idempotency keys. | Restart and cancellation drills, including a paid request whose result arrives after cancellation |
| What capacity can be promised? | Define target concurrency, test with representative files and model times, then set queue size and request limits from measurements. | Sustained throughput, p95 latency, peak memory, upstream error rate and cost per completed study |
| Can a buyer trust a prediction? | Fix the offer, alternative, audience, prediction and scoring rule in advance. Collect independent outcomes, separate respondents across splits and compare against simple baselines. | Held-out choice shares, calibration, failure cases, and coverage of the audience studied |
| How will a new version roll out? | Keep old report fixtures, pin model and engine versions, and run migration, replay and rollback checks. | A versioned release, change record, operator runbook and tested rollback procedure |

## Delivery record

The release includes both binaries, a shared study API, embedded studio, report export and replay, and a short README with a screenshot of the running application. The checked-in verification notes record the work completed and distinguish what still needs live provider or prospective customer evidence. [Studio checks](STUDIO_CHECKS.md) · [Provider trials](PROVIDERS.md) · [Research reproduction](BENCHMARK.md)
