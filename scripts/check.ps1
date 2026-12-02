# SOLEMN4D // QUALITY GATE
# Format, lint, and test the workspace.

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# Use the local WinLibs MinGW-w64 toolchain as the Rust linker.
$mingwBin = Join-Path $root "..\tools\mingw64\bin" | Resolve-Path
$env:PATH = "$mingwBin;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "$mingwBin\gcc.exe"

Write-Host "SOLEMN4D // cargo fmt" -ForegroundColor Cyan
cargo fmt --all -- --check

Write-Host "SOLEMN4D // cargo clippy" -ForegroundColor Cyan
cargo clippy --workspace --all-targets -- -D warnings

Write-Host "SOLEMN4D // cargo test" -ForegroundColor Cyan
cargo test --workspace
