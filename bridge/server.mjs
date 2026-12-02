/**
 * SOLEMN4D // MCP BRIDGE (STUB)
 *
 * Zero-dependency Node 20+ bridge between the Solemn4D app and any
 * MCP-compatible or HTTP model provider.
 *
 * Run:
 *   node bridge/server.mjs
 *
 * Then in the app:
 *   AI LINK -> endpoint: http://localhost:3000/mcp -> TEST LINK
 */

import http from "node:http";

const PORT = Number(process.env.PORT ?? 3000);

const TOOL_NOTES = {
  pose_guide: "Return keypoints or a pose overlay for the current canvas.",
  style_transfer: "Return a styled image or a style descriptor for the current strokes.",
  bubble_layout: "Return bubble and caption rectangles for the current panel.",
  consistency_check: "Compare characters/palette against the asset library.",
};

function json(res, status, payload) {
  res.writeHead(status, {
    "content-type": "application/json; charset=utf-8",
    "access-control-allow-origin": "*",
  });
  res.end(JSON.stringify(payload));
}

const server = http.createServer(async (req, res) => {
  if (req.method === "GET") {
    json(res, 200, {
      ok: true,
      service: "solemn4d-mcp-bridge",
      status: "SYBIL BRIDGE ONLINE",
      endpoint: "/mcp",
    });
    return;
  }

  if (req.method === "POST" && req.url === "/mcp") {
    let body = "";
    for await (const chunk of req) body += chunk;

    let payload;
    try {
      payload = JSON.parse(body || "{}");
    } catch {
      json(res, 400, { ok: false, result: null, error: "invalid json" });
      return;
    }

    const tool = payload.tool ?? "unknown";
    const params = payload.params ?? {};

    // --- Replace this block with a real model/provider call. ---
    const result = {
      tool,
      received: params,
      note: TOOL_NOTES[tool] ?? "Unknown tool; returning stub payload.",
      stub: true,
    };

    json(res, 200, { ok: true, result, error: null });
    return;
  }

  json(res, 404, { ok: false, result: null, error: "not found" });
});

server.listen(PORT, () => {
  console.log(`SOLEMN4D MCP BRIDGE // http://localhost:${PORT}/mcp`);
});
