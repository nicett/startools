# Explicit Ollama Provider Design

## Goal

AI chat settings expose Ollama as a first-class provider. Ollama-specific request behavior must only run when the user explicitly selects Ollama.

## Scope

- Add `ollama` as a supported chat provider.
- Show `Ollama` in the AI settings provider selector.
- Use Ollama native `/api/chat` for chat tests and repository analysis when `chat_provider = "ollama"`.
- Keep `openai-compatible` as the generic `/v1/chat/completions` path.
- Remove hidden detection that routes `openai-compatible` Ollama-looking URLs to native Ollama.

## User Configuration

- Provider: `Ollama`
- Base URL: root Ollama URL, for example `http://192.168.1.167:11434`
- Model: for example `qwen3.6:27b`
- API key: still accepted by the existing settings form. Ollama ignores it unless a proxy requires authorization.

## Error Handling

- If Ollama base URL is missing, use `http://localhost:11434`.
- If Ollama base URL ends with `/v1`, normalize it to the root before calling `/api/chat`.
- If native Ollama returns no content, surface a clear AI error with the Ollama `done_reason` when available.

## Tests

- Backend config validation accepts `ollama`.
- Backend config validation no longer treats `openai-compatible + :11434/v1` as Ollama.
- Backend maps `ollama` base URLs to `/api/chat`.
- Frontend settings show `Ollama` and label it correctly.
