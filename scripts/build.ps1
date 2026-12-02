# SOLEMN4D // WINDOWS GNU BUILD
# Uses the local WinLibs MinGW-w64 toolchain as the Rust linker.

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$mingwBin = Join-Path $root "tools\mingw64\bin"
$gcc = Join-Path $mingwBin "gcc.exe"

if (-not (Test-Path $gcc)) {
    throw "WinLibs gcc not found at $gcc. Extract the toolchain into tools\mingw64 first."
}

$env:PATH = "$mingwBin;$env:PATH"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = $gcc

Write-Host "SOLEMN4D // building with $gcc" -ForegroundColor Cyan
cargo +stable-x86_64-pc-windows-gnu run -p solemn-app @args
