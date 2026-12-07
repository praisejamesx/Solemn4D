#!/usr/bin/env node
// Minimal stdio <-> HTTP bridge for the Solemn4D MCP server.
//
// opencode's remote MCP transport expects an SSE/streamable-HTTP handshake
// that the small in-process Rust server does not implement. A local stdio
// server is simpler and works with every MCP client: each newline-delimited
// JSON-RPC message is POSTed to the app's /mcp endpoint and the JSON reply is
// written back on stdout.

import { appendFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const url = process.env.SOLEMN4D_MCP_URL || "http://127.0.0.1:7331/mcp";
const debug = process.env.SOLEMN4D_MCP_DEBUG === "1";
const logPath = process.env.SOLEMN4D_MCP_LOG || join(tmpdir(), "solemn4d-mcp.log");

function log(message) {
  try {
    appendFileSync(logPath, `${new Date().toISOString()} ${message}\n`);
  } catch {
    // Logging must never take down the bridge.
  }
}

log(
  `start url=${url} cwd=${process.cwd()} node=${process.version} ` +
    `proxy=${process.env.HTTP_PROXY || process.env.http_proxy || ""}`,
);

let buffer = "";
// Serialize requests. The Rust server closes each HTTP connection after one
// response; firing initialize/initialized/tools-list concurrently can make a
// pooled client reuse a socket the server has already closed (ECONNRESET).
let pending = Promise.resolve();

process.stdin.setEncoding("utf8");
process.stdin.on("data", (chunk) => {
  buffer += chunk;
  let newline;
  while ((newline = buffer.indexOf("\n")) >= 0) {
    const line = buffer.slice(0, newline).trim();
    buffer = buffer.slice(newline + 1);
    if (line) pending = pending.then(() => forward(line));
  }
});

process.stdin.on("end", () => {
  pending.finally(() => process.exit(0));
});

async function forward(line) {
  let request;
  try {
    request = JSON.parse(line);
  } catch {
    return;
  }

  if (debug) {
    process.stderr.write(`solemn4d-mcp -> ${request.method || "response"}\n`);
    log(`request ${request.method || "response"}`);
  }

  try {
    const response = await fetch(url, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        accept: "application/json, text/event-stream",
      },
      body: line,
    });

    const text = (await response.text()).trim();
    if (!text) return;

    // The server replies with one JSON-RPC object. Forward it as one stdio
    // line so the client can parse it without knowing about HTTP.
    process.stdout.write(`${text}\n`);
  } catch (error) {
    const cause = error?.cause?.message || error?.cause;
    const detail = cause ? `${error?.message || error}: ${cause}` : `${error?.message || error}`;
    log(`error ${url} ${detail}`);
    const reply = {
      jsonrpc: "2.0",
      id: request.id ?? null,
      error: {
        code: -32000,
        message: `Solemn4D MCP bridge: ${detail}`,
      },
    };
    process.stdout.write(`${JSON.stringify(reply)}\n`);
  }
}
