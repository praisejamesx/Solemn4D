# SOLEMN4D // dev.ps1 - fast iteration helper
# Usage:
#   ./scripts/dev.ps1                       # MCP bridge + app (original behaviour)
#   ./scripts/dev.ps1 start                 # same: bridge + app
#   ./scripts/dev.ps1 check                 # fast type-check (no link)
#   ./scripts/dev.ps1 probe [json] [png] [scale]
#   ./scripts/dev.ps1 watch [json] [png]    # art hot-reload: re-render on save
#   ./scripts/dev.ps1 app                   # build + launch the GUI only
#   ./scripts/dev.ps1 run                   # cargo run the GUI only
#   ./scripts/dev.ps1 help                  # show this
#
# Why this exists: the GUI binary links egui/eframe and is heavy. For art and
# engine work we render "command scripts" through the light headless probe,
# which re-renders in ~1 s once built.

param(
    [Parameter(Position = 0)][string]$Cmd = "start",
    [Parameter(Position = 1)][string]$Arg1 = "",
    [Parameter(Position = 2)][string]$Arg2 = "",
    [Parameter(Position = 3)][string]$Arg3 = ""
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
# Toolchain lives one level above the crate root; fall back to the known absolute
# path if the repo layout ever changes.
$Mingw = Join-Path $Root "..\tools\mingw64\bin"
if (-not (Test-Path (Join-Path $Mingw "gcc.exe"))) {
    $Mingw = "C:\Users\PRAISE\Documents\Code\Solemn4D\tools\mingw64\bin"
}
$Mingw = (Resolve-Path $Mingw).Path
$env:PATH = "$Mingw;" + $env:PATH
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = Join-Path $Mingw "gcc.exe"
$env:CARGO_NET_OFFLINE = "true"
Set-Location $Root

$Toolchain = "+stable-x86_64-pc-windows-gnu"
function Invoke-Cargo([string[]]$a) {
    $all = @($Toolchain) + $a
    $previousErrorActionPreference = $ErrorActionPreference
    try {
        $ErrorActionPreference = "Continue"
        & cargo @all
        $cargoExitCode = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previousErrorActionPreference
    }
    if ($cargoExitCode -ne 0) { exit $cargoExitCode }
}

function ShowHelp {
    Write-Host "Solemn4D dev"
    Write-Host "  ./scripts/dev.ps1 start                          # MCP bridge + app (default)"
    Write-Host "  ./scripts/dev.ps1 check                          # type-check both crates"
    Write-Host "  ./scripts/dev.ps1 probe [json] [png] [scale]     # one headless render"
    Write-Host "  ./scripts/dev.ps1 watch [json] [png]             # art hot-reload loop"
    Write-Host "  ./scripts/dev.ps1 app                            # build + launch GUI only"
    Write-Host "  ./scripts/dev.ps1 run                            # cargo run GUI only"
}

switch ($Cmd) {
    "check" {
        Invoke-Cargo @("check", "-p", "solemn-engine", "-p", "solemn-app")
    }
    "probe" {
        $script = if ($Arg1) { $Arg1 } else { "scripts/probe.json" }
        $out = if ($Arg2) { $Arg2 } else { "export/probe.png" }
        $scale = if ($Arg3) { $Arg3 } else { "1.5" }
        Invoke-Cargo @("run", "-q", "-p", "solemn-engine", "--example", "draw_probe", "--", $script, $out, $scale)
        Write-Host "PROBE -> $out"
    }
    "watch" {
        $script = if ($Arg1) { $Arg1 } else { "scripts/probe.json" }
        $out = if ($Arg2) { $Arg2 } else { "export/probe.png" }
        Invoke-Cargo @("build", "-q", "-p", "solemn-engine", "--example", "draw_probe")
        $exe = Join-Path $Root "target\debug\examples\draw_probe.exe"
        Write-Host "Watching '$script' (Ctrl+C to stop) -> $out"
        $last = [datetime]::MinValue
        while ($true) {
            if (Test-Path $script) {
                $t = (Get-Item $script).LastWriteTime
                if ($t -ne $last) {
                    $last = $t
                    $sw = [System.Diagnostics.Stopwatch]::StartNew()
                    & $exe $script $out "1.5"
                    Write-Host ("  re-rendered in {0} ms" -f $sw.ElapsedMilliseconds)
                }
            }
            Start-Sleep -Milliseconds 350
        }
    }
    # Original behaviour: start the MCP bridge in its own window, then the studio.
    "start" {
        $bridge = Join-Path $Root "bridge\server.mjs"
        if (Test-Path $bridge) {
            Write-Host "starting MCP bridge..." -ForegroundColor Cyan
            Start-Process node -ArgumentList "bridge/server.mjs" -WorkingDirectory $Root
        }
        Invoke-Cargo @("run", "-p", "solemn-app")
    }
    "app" {
        Invoke-Cargo @("build", "-p", "solemn-app")
        $exe = Join-Path $Root "target\debug\solemn-app.exe"
        Start-Process -FilePath $exe -WorkingDirectory $Root
        Write-Host "app launched -> $exe"
    }
    "run" {
        Invoke-Cargo @("run", "-p", "solemn-app")
    }
    "help" {
        ShowHelp
    }
    default {
        ShowHelp
    }
}
