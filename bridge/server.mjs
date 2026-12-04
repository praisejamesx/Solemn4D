#!/usr/bin/env node
/**
 * SOLEMN4D // MCP STDIO BRIDGE
 *
 * Speaks MCP over stdio (newline-delimited JSON-RPC, the transport used by
 * Claude Desktop, OpenCode, Cursor and most agent hosts) and forwards every
 * message to the in-app Solemn4D server:
 *
 *     http://127.0.0.1:7331/mcp
 *
 * The app owns the document. This bridge is stateless: it never caches tools
 * or scene state, so the AI always sees the live canvas.
 *
 * Run:
 *   node bridge/server.mjs
 *
 * Configure an MCP host with the JSON printed by SOLEMN4D -> AI -> "Copy MCP
 * config". If the app picked another port (7331..7340), set SOLEMN_PORT or
 * SOLEMN_URL. The bridge auto-discovers the first healthy port.
 *
 * stdout is the MCP channel: only JSON-RPC responses are written there.
 * Diagnostics go to stderr.
 */

import readline from "node:readline";

const HOST = process.env.SOLEMN_HOST ?? "127.0.0.1";
const EXPLICIT_URL = (process.env.SOLEMN_URL ?? "").replace(/\/+$/, "");
const PORTS = process.env.SOLEMN_PORT
  ? [Number(process.env.SOLEMN_PORT)]
  : [7331, 7332, 7333, 7334, 7335, 7336, 7337, 7338, 7339, 7340];

let baseUrl = null;

async function discoverBase() {
  if (EXPLICIT_URL) return EXPLICIT_URL;

  for (const port of PORTS) {
    const url = `http://${HOST}:${port}`;
    try {
      const res = await fetch(`${url}/health`, {
        signal: AbortSignal.timeout(1200),
      });
      if (!res.ok) continue;
      const info = await res.json().catch(() => null);
      if (info && info.ok) return url;
    } catch {
      // Port is closed or not Solemn4D; try the next one.
    }
  }

  throw new Error(
    `Solemn4D is not responding on ${HOST}:7331..7340. Start the app, then retry.`,
  );
}

async function base() {
  if (!baseUrl) baseUrl = await discoverBase();
  return baseUrl;
}

function write(message) {
  process.stdout.write(`${JSON.stringify(message)}\n`);
}

function rpcError(id, code, message) {
  return {
    jsonrpc: "2.0",
    id: id ?? null,
    error: { code, message },
  };
}

async function forward(message, hasId) {
  const endpoint = await base();
  const res = await fetch(`${endpoint}/mcp`, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      accept: "application/json",
    },
    body: JSON.stringify(message),
  });

  const text = await res.text();

  // Notifications are fire-and-forget. The app answers 204, and we must not
  // emit a response because the client is not waiting for one.
  if (!hasId) return;

  if (!res.ok) {
    write(rpcError(message.id, -32603, `Solemn4D HTTP ${res.status}: ${text.slice(0, 240)}`));
    return;
  }

  if (!text.trim()) {
    write(rpcError(message.id, -32603, "Solemn4D returned an empty response"));
    return;
  }

  let response;
  try {
    response = JSON.parse(text);
  } catch {
    write(rpcError(message.id, -32700, `Invalid JSON from Solemn4D: ${text.slice(0, 240)}`));
    return;
  }

  // Be forgiving if a proxy or future server forgets to echo the id.
  if (response && typeof response === "object" && !("id" in response)) {
    response.id = message.id;
  }
  write(response);
}

let queue = Promise.resolve();

async function handleLine(line) {
  const text = line.trim();
  if (!text) return;

  let message;
  try {
    message = JSON.parse(text);
  } catch {
    write(rpcError(null, -32700, "Parse error"));
    return;
  }

  const hasId = Object.prototype.hasOwnProperty.call(message, "id");
  try {
    await forward(message, hasId);
  } catch (err) {
    if (hasId) {
      write(rpcError(message.id, -32603, err instanceof Error ? err.message : String(err)));
    } else {
      console.error("[solemn4d] notification failed:", err);
    }
  }
}

const rl = readline.createInterface({
  input: process.stdin,
  crlfDelay: Infinity,
});

rl.on("line", (line) => {
  // Serialize forwarding so stdin order is preserved and stdout lines never
  // interleave.
  queue = queue.then(() => handleLine(line)).catch((err) => {
    console.error("[solemn4d] bridge error:", err);
  });
});

rl.on("close", () => {
  queue.finally(() => process.exit(0));
});

console.error("[solemn4d] stdio MCP bridge ready");
