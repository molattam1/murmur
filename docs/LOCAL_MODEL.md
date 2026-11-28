# Original Counterfactual local model trial

For the Murmur studio or the `murmur study --ai` command, see the [provider guide](PROVIDERS.md). The commands below reproduce the original research trial.

The Rust numerical engine needs no model, API key, GPU, or Python environment.
For a real local inference test we used:

- Model: `Qwen/Qwen2.5-0.5B-Instruct-GGUF`
- Revision: `9217f5db79a29953eb74d5343926648285ec7e67`
- File: `qwen2.5-0.5b-instruct-q4_k_m.gguf`
- SHA-256: `74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db`
- Runtime: llama.cpp `b10985`, official Ubuntu x64 CPU archive
- Archive SHA-256: `9813c959e82de406cddc562fcb48a42400df330a922326cf8b547859f609ee5e`
- Context: 2,048 tokens; four CPU threads; temperature 0; seed 42; output cap 128 tokens.

This is a small-model smoke test. It does not evaluate frontier models, fine-tuned
consumer models, or semantic similarity elicitation. Weight quantization and prompt
design may affect results. Outputs are retained under ignored `runs/` locally.

## Reproduce

Download the official model using the Hugging Face CLI:

```sh
hf download Qwen/Qwen2.5-0.5B-Instruct-GGUF \
  qwen2.5-0.5b-instruct-q4_k_m.gguf \
  --revision 9217f5db79a29953eb74d5343926648285ec7e67 \
  --local-dir .local/models
```

Get the matching runtime from [llama.cpp b10985](https://github.com/ggml-org/llama.cpp/releases/tag/b10985),
verify the archive hash, and extract the CPU binary locally. Other platforms can
use their matching upstream build; performance and exact outputs may differ.
The model and runtime retain their upstream licenses and are not vendored.

Start the server in its own terminal:

```sh
.local/runtime/llama-b10985/llama-server \
  -m .local/models/qwen2.5-0.5b-instruct-q4_k_m.gguf \
  --host 127.0.0.1 --port 8097 -c 2048 -t 4
```

Run the held-out comparison (126 requests):

```sh
target/release/counterfactual llm-evaluate \
  data/travel.json runs/llm-travel.json \
  http://127.0.0.1:8097/v1/chat/completions \
  Qwen2.5-0.5B-Instruct-Q4_K_M 42 42
```

Run the illustrative retail study (six requests):

```sh
target/release/counterfactual llm-study \
  examples/retail.json runs/llm-retail.json \
  http://127.0.0.1:8097/v1/chat/completions \
  Qwen2.5-0.5B-Instruct-Q4_K_M
```

The second command supplies segment descriptions and offer attributes. It does not
provide the assumed numerical utility coefficients. Its aggregate is suppressed
if any segment returns invalid scores. There are no human observations in
this illustrative retail example.

The final `llm-study` interface elicits relative scores and normalizes them in Rust.
Use `llm-evaluate-scores` in place of `llm-evaluate` to reproduce the separate
score-elicitation follow-up (`runs/llm-travel-scores.json`). The original direct
probability benchmark is preserved as a negative result, not silently repaired.

Stop the server with Ctrl-C when finished. It is not a production endpoint; no
authentication or internet-facing deployment is configured. The original research adapter deliberately
accepts only `http://127.0.0.1:PORT/v1/chat/completions` in this prototype.
