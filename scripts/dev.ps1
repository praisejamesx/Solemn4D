# SOLEMN4D // DEV LOOP
# Starts the MCP stub bridge in a separate window, then launches the studio.

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# Use the local WinLibs MinGW-w64 toolchain as the Rust linker.
$mingwBin = Join-Path $root "..\tools\mingw64\bin" | Resolve-Path
$env:PATH = "$mingwBin;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "$mingwBin\gcc.exe"

Write-Host "SOLEMN4D // starting MCP bridge..." -ForegroundColor Cyan
Start-Process node -ArgumentList "bridge/server.mjs" -WorkingDirectory $root

Write-Host "SOLEMN4D // starting app..." -ForegroundColor Cyan
cargo run -p solemn-app
