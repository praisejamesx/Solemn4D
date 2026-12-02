# Solemn4D MCP Bridge

A tiny, dependency-free bridge between the Solemn4D canvas and any model provider.

## Run the stub

```powershell
node bridge/server.mjs
```

Then in Solemn4D:

1. Open **AI LINK**.
2. Set endpoint to `http://localhost:3000/mcp`.
3. Click **TEST LINK**.

## Connect a real provider

Edit `server.mjs` and replace the `result = { ... }` block with a call to your provider:

- **OpenCode / OpenAI-compatible HTTP:** use `fetch` to POST to the provider’s chat/completions endpoint.
- **Local model:** point at `http://localhost:11434/v1/chat/completions` (Ollama) or any compatible server.
- **Custom MCP server:** forward the same JSON envelope and return `{ ok, result, error }`.

The app only needs the response shape:

```json
{
  "ok": true,
  "result": {},
  "error": null
}
```

Keep the bridge stateless for now. Later versions will stream partial results and push canvas diffs.
