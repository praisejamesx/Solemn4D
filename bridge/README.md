# Solemn4D MCP bridge

Solemn4D runs an MCP server **inside the app** at:

```
http://127.0.0.1:7331/mcp
```

The app binds the first free port in `7331..=7340`, so the actual port can
change. This bridge lets **stdio-only** MCP hosts (Claude Desktop, OpenCode,
Cursor, and most CLI agents) talk to that live document.

It is a zero-dependency Node 20+ script. It is stateless: every message is
forwarded to the app, so the agent always sees the current canvas.

## Start the app first

```powershell
cargo run -p solemn-app
```

Open **AI / MCP** in the right inspector. The server starts automatically and
shows the port. The app can draw through MCP while it is open; closing the app
stops the server.

## Configure an MCP host

Click **Copy MCP config** in the app and paste it into the host's MCP config:

```json
{
  "mcpServers": {
    "solemn4d": {
      "command": "node",
      "args": ["C:\\path\\to\\solemn4d\\bridge\\server.mjs"]
    }
  }
}
```

Restart the host after changing the config.

## Run the bridge by hand

Useful for debugging. stdin/stdout carry newline-delimited JSON-RPC; logs go to
stderr.

```powershell
'{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' | node bridge/server.mjs
```

## Port selection

The bridge tries each port in `7331..7340` and uses the first one whose
`/health` responds. To pin a port:

```powershell
$env:SOLEMN_PORT = 7332
node bridge/server.mjs
```

Or give it a full URL:

```powershell
$env:SOLEMN_URL = "http://127.0.0.1:7332"
node bridge/server.mjs
```

## What the agent can do

The server exposes native drawing tools. Call `tools/list` for the live registry and exact schemas. Highlights:

- `layout_panels` / `add_panel` — page structure.
- `draw_stroke`, `draw_line`, `draw_rect`, `draw_ellipse` — vector art.
- `add_bubble`, `add_sfx`, `add_text` — lettering.
- `add_layer`, `set_layer`, `move_element`, `set_element`, `delete_element` —
  layer and element editing.
- `get_scene`, `describe_scene`, `export_svg`, `save_project`, `load_project` — inspect and ship.
- `undo`, `redo`, `clear_layer`, `select_layer` — editing control.

Call `tools/list` for the exact schemas. Coordinates are page pixels on a
1080×720 page by default; the page can be portrait or landscape.

## HTTP clients

If your host speaks MCP over HTTP, you do not need this bridge. Point it
directly at `http://127.0.0.1:<port>/mcp` (or use **Copy HTTP URL** in the
app). The server answers JSON-RPC `initialize`, `tools/list`, `tools/call`,
`ping`, and the standard notifications.

## Debugging

- `Connection refused` → the app is closed or the server was stopped in the
  AI / MCP tab.
- `Solemn4D is not responding on 127.0.0.1:7331..7340` → the app crashed or
  never started. Check the terminal that launched it.
- Empty tool result → look at **Recent agent calls** in the AI / MCP tab; every
  command is logged there with its outcome.
- The bridge writes only JSON-RPC to stdout. If you add logging, write it to
  stderr or you will corrupt the MCP stream.
