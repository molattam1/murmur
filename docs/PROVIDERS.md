# Bring your own model

Murmur can turn a brief and its attachments into a proposed audience, competing offer, and assumptions about value and switching effort. It makes **one Chat Completions request per AI-assisted run**, whichever simulation mode you choose. Rust computes the scenario paths from the returned profile.

## Connect a provider

Set these variables in the shell that starts the CLI or studio server.

```sh
# Example for a server listening locally. Use its actual port and model ID.
export MURMUR_API_BASE=http://127.0.0.1:8080/v1
export MURMUR_MODEL=your-loaded-model
```

For a hosted provider, set `MURMUR_API_BASE` to its HTTPS API base, such as `https://openrouter.ai/api/v1`. Set `MURMUR_MODEL` to an available model ID and supply `MURMUR_API_KEY` through your shell or secrets manager if required. Murmur appends `/chat/completions` and sends the key in the Authorization header. Loopback servers can use HTTP. Credentials, query parameters, and fragments in the base URL are rejected.

Loopback models receive a JSON Schema and a temperature of zero. Hosted models receive JSON instructions in the prompt. Set `MURMUR_RESPONSE_FORMAT=schema` for a hosted model with structured output support, or `prompt` for a local server that lacks schema support. Both paths validate the returned structure and ranges.

Turn on AI in the studio or pass `--ai` to the CLI study command. This sends the brief and selected file contents to your configured provider, whose retention and billing terms apply. The studio reads its settings on the server. The browser receives only the configured model name.

## Reproduce the text demo

Install the model and matching upstream llama.cpp runtime using the pinned download instructions. The optional weights and inference runtime are installed separately from the Cargo package. From the repository root, start the model in a terminal. [Model revision, file, and checksums](LOCAL_MODEL.md)

```sh
.local/runtime/llama-b10985/llama-server --offline --host 127.0.0.1 --port 8097 \
  -m .local/models/qwen2.5-0.5b-instruct-q4_k_m.gguf \
  -a qwen-local -c 4096 -t 4 -np 1 --no-warmup
```

In another terminal, configure the same alias and run the CLI or studio.

```sh
export MURMUR_API_BASE=http://127.0.0.1:8097/v1
export MURMUR_MODEL=qwen-local
murmur study "A repairable desk lamp for students who currently use plug-in lamps" --ai
murmur serve
```

Open the printed studio URL and enable AI when submitting a study. Use a vision-capable model for image uploads. Qwen2.5-0.5B-Instruct accepts text.

## Inputs

| Material | Accepted files | Model requirement |
| --- | --- | --- |
| Brief, transcript, research notes | UTF-8 TXT or Markdown | Works offline or with a chat model |
| Photograph or design mockup | JPEG, PNG, WebP | Vision via an inline `image_url` |
| Voice memo or interview excerpt | WAV, MP3 | Audio understanding via `input_audio` |
| Demo recording | MP4, WebM | Video understanding via an inline `video_url` |

Mix up to four attachments with an optional written brief. The files have an **8 MiB combined limit**. The typed brief and extracted text together can use **32 KiB**. Media travels inline as base64. For voice or video, select a provider and model that accept that input type. Chat Completions compatibility alone covers only text. OpenRouter documents its specific media extensions. [Audio inputs](https://openrouter.ai/docs/guides/overview/multimodal/audio) · [Video inputs](https://openrouter.ai/docs/guides/overview/multimodal/videos)

## Interpreting a run

A model proposes the relative-value and switching-friction inputs on a 0–1 scale and records its rationale as assumptions. Check them against the original materials. Repeating the provider request may produce different assumptions. Keeping a report preserves the exact profile and seed used for its simulation.

Requests have a 90-second timeout and a 128 KiB response ceiling. A refusal, unsupported format, malformed profile, or provider outage surfaces an error. A 401 or 403 usually points to credentials or model access. A 400 or 422 can indicate that the model rejects a media type or the input exceeds its context limit. Use a model that supports the input or supply a transcript or description.

## Verified locally

On an Apple M5 Pro with 48 GiB of memory and macOS 27.3, the release CLI completed a dynamic desk-lamp study in **0.56 seconds** wall time. The single timed run included one request to an already-loaded llama.cpp b10985 server running Qwen2.5-0.5B-Instruct Q4_K_M, local simulation, and report export. With structured output enabled the model returned “Students” as the audience and “Basic plug-in lamp” as the alternative. Rust accepted the profile and exported 12 decision periods. After stopping the model, replay reproduced every period and all three cohort shares. The initial prompt-only trial returned an invalid profile. This check covers the integration and leaves model quality for a separate evaluation. [Pinned model details](LOCAL_MODEL.md)

A separate static study sent a 256 × 256 PNG of a blue bottle and a written brief to SmolVLM-500M-Instruct Q8_0 with its matching Q8_0 projector. One release CLI run took **0.63 seconds** once the model was loaded. The model recognized “Blue Bottle” and returned a profile, but it copied field descriptions into its audience and alternative. In a helmet text study, Qwen captured that the offer fit in a work bag but shortened the stated “full-size helmet” alternative to “Bicycle helmet.” Review inferred fields before using them in customer research. [Vision model and projector revision](https://huggingface.co/ggml-org/SmolVLM-500M-Instruct-GGUF/tree/72e986006ef53e37cdd3f6d4241c90b0f01df376)

The loopback HTTP fixture verifies audio and video payloads along with mixed attachments. Live checks here covered text and image models. Hosted inference, speech understanding, and video understanding depend on the selected provider and were not exercised with live models.
