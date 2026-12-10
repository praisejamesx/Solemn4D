# SOLEMN4D // Dev Workflow

Fast iteration is three separate loops. Pick the lightest one that can answer
your question.

| Loop | What changed | Tool | Time |
|------|--------------|------|------|
| **Art** | strokes, shapes, composition JSON | live MCP server **or** `draw_probe` | ~1 s |
| **Engine** | `command.rs`, `kernel.rs`, renderer | `cargo check -p solemn-engine` → probe | ~45 s |
| **UI / App** | `app.rs`, egui layout | `cargo build -p solemn-app` → relaunch | ~38 s (measured) |

The rule: **do not relink the GUI to iterate on art.** The heavy
`solemn-app.exe` link was the entire bottleneck (a 234 MB debug binary taking
~6 min). Art and engine work can bypass it completely.

---

## 1. Art loop — zero rebuilds

The drawing language is a command stream (`{tool, params}`). The running app
already exposes it over HTTP:

```
POST http://127.0.0.1:7331/command   {"tool":"draw_composition","params":{...}}
GET  http://127.0.0.1:7331/scene
GET  http://127.0.0.1:7331/health
POST http://127.0.0.1:7331/command   {"tool":"export_png","params":{"path":"...","scale":1.5}}
```

So the live loop is: send commands → `export_png` → inspect the PNG → correct.
**No recompilation at all.** This is the "hot reload" that matters for a drawing
studio: the document is data, so you edit data.

For offline/reproducible renders, use the headless probe, which runs the *same*
command layer without linking egui:

```
./scripts/dev.ps1 probe scripts/probe.json export/probe.png 1.5
```

### Watch mode (art hot-reload)

```
./scripts/dev.ps1 watch scripts/probe.json export/probe.png
```

Saves to the JSON re-render automatically (~1 s once the probe binary is
built). Edit the script, watch the PNG update — no GUI, no relink.

---

## 2. Engine loop

When the Rust behind the language changes (`command.rs`, `kernel.rs`,
`render_png.rs`):

```
./scripts/dev.ps1 check                     # type-check, no link
./scripts/dev.ps1 probe scripts/probe.json  # rebuild engine + light probe
```

The engine library links in ~45 s; the probe binary links in ~1 s on top. This
is the loop for compiler/geometry work. Only fall back to the GUI build when
touching `app.rs` or egui rendering.

---

## 3. UI loop

```
./scripts/dev.ps1 app     # build + launch
./scripts/dev.ps1 run     # cargo run
```

Rust has no stable true hot-reload for egui apps. `hot-lib-reloader` (dylib
reloading) exists but is fragile with eframe's state and not worth the
complexity here. The practical answer is:

- **`cargo watch -x run`** — rebuild + relaunch on save (state resets). Good
  enough for layout work; install with `cargo install cargo-watch`.
- **State preservation** — not attempted yet. If it becomes necessary, the
  minimal version is to serialize `Document` to disk before relaunch and reload
  it at startup (the document is already plain data).

---

## Build-speed changes (what was done)

These live in the repo so plain `cargo build` benefits — no env juggling.

**`.cargo/config.toml`**
- `linker` = WinLibs `gcc.exe` (unchanged).
- `rustflags = ["-C", "link-arg=-fuse-ld=lld"]` — links through LLVM `lld`
  (bundled in `tools/mingw64/bin/ld.lld.exe`), much faster than GNU `ld`.

**`Cargo.toml` profiles**
```toml
[profile.dev]
debug = 1            # line-tables only for our crates
incremental = true

[profile.dev.package."*"]
debug = false        # dependencies carry no debug info

[profile.dev-fast]
inherits = "dev"
debug = false        # fastest possible loop
```
The old default gave every dependency full debug info, which is why the binary
ballooned to 234 MB and the linker crawled. Removing dependency debug info and
switching to `lld` is the large win for the *link*; the incremental relink is
now measured in seconds rather than minutes.

**Do not add `opt-level = 1` to dependencies for speed.** It makes cold builds
much slower (the whole dependency tree recompiles optimized) and does nothing
for link time. If runtime jank ever becomes a problem, optimize the specific
engine hot path or use `--profile dev-fast`, not a blanket dependency opt-level.

**Why not `sccache`?** It helps clean/CI rebuilds but not the incremental loop,
and it is not installed here. Add `RUSTC_WRAPPER=sccache` in `dev.ps1` if you
later install it (`cargo install sccache` or `scoop install sccache`).

**One-time cost:** changing the profile invalidates existing artifacts, so the
first build after these changes recompiles dependencies once. Every build after
that is incremental.

### Measured on this machine

| Scenario | Before | After |
|----------|--------|-------|
| Debug binary size | 234 MB | **77.8 MB** |
| Cold full build (deps recompile) | — | 15m49s (one-time) |
| Incremental `solemn-app` rebuild + link | ~5m52s | **38s** |
| Headless probe render (warm) | n/a | **0.6–1.5s** |
| `cargo check` (no link) | — | seconds |

The first probe build after an engine change recompiles the engine library;
after that, editing only the JSON re-renders in ~1 s with **no compiler
involved**.

---

## Env (what `dev.ps1` sets for you)

```powershell
$env:PATH = "C:\Users\PRAISE\Documents\Code\Solemn4D\tools\mingw64\bin;" + $env:PATH
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "...\tools\mingw64\bin\gcc.exe"
$env:CARGO_NET_OFFLINE = "true"
cargo +stable-x86_64-pc-windows-gnu ...
```

PowerShell has no `&&`; cargo on this toolchain often exits non-zero even on
success — trust the `Finished` line, not the exit code. Stop the app
(`Stop-Process -Name solemn-app`) before rebuilding, or the link fails with
"Access is denied".
