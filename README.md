# Murmur

A local Rust workbench for testing a product idea. Explore a launch scenario, then put two offers in front of prospective buyers and see how their choices change with price.

![Murmur Studio showing the Pocket Press brief, its simulated choice trajectory, and audience segments](docs/studio.webp)

## Try it

From the repository root with stable Rust installed:

```sh
cargo install --path . --locked --bin murmur
murmur study "A portable espresso maker for rail commuters"
murmur serve
```

Open **http://127.0.0.1:7878**. The studio opens on a working example. Pick a mode, change the brief or assumptions, and export the report. All three modes run offline.

| Mode | Question |
| --- | --- |
| **Static** | At launch, how do three assumed audience segments choose? |
| **Dynamic** | How does choice change as awareness grows over 12 periods? |
| **Hyperdynamic** | Across 128 seeded paths, how sensitive is choice to referrals, competitor response and shocks? |

## Test two offers with buyers

Open **Buyer studies** in the studio to compare two offers at different prices. Download a questionnaire, collect the answer files, and see how well Murmur predicts the choices of held-out participants. The field workflow runs locally without an AI provider. [Field study guide](docs/FIELD_STUDIES.md) · [Open research roadmap](docs/OPEN_RESEARCH.md)

## Run a simulation

```sh
murmur study --file examples/pocket-press.md --mode hyperdynamic --out runs/coffee.json
murmur replay runs/coffee.json --friction 0.7
```

With plain text, the offline engine starts relative value and switching friction at 0.5. Supply your own values in the brief or with `--value` and `--friction`. Add `--json` for machine-readable output.

For AI-assisted studies, configure a local or hosted model and add `--ai`. Combine text, photos, voice or video with repeated `--file` options or upload them in the studio. One model request drafts the assumptions for the entire simulation. In the studio, choose **Edit as offline brief** to correct the draft and rerun it locally. Media support depends on the model. [Provider setup and supported formats](docs/PROVIDERS.md)

**What the numbers mean.** A share is the fraction of an assumed audience choosing the offer in a simulated period. The shaded band shows variation across hypothetical paths. Actual demand needs a test with customers.

[Performance and verification](docs/STUDIO_CHECKS.md) · [Held-out research benchmark](docs/BENCHMARK.md) · [Architecture and API](docs/ARCHITECTURE.md) · [Implementation plan](docs/BUILD_PLAN.md) · [MIT license](LICENSE)
