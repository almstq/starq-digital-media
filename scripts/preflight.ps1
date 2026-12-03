# Read-only preparation inventory. No build/test, service, agent, network or install.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    if (-not (Get-Command git -ErrorAction SilentlyContinue)) { throw 'Git is not discoverable.' }
    Write-Host 'STARQ | PREPARATION ONLY | local information; redact before sharing'
    git rev-parse --show-toplevel
    if ($LASTEXITCODE -ne 0) { throw 'Repository not detected.' }
    git branch --show-current
    git rev-parse HEAD
    git rev-parse --verify refs/remotes/origin/main
    git status --short --branch
    Write-Host 'Executable discovery only (does not start agents):'
    foreach ($name in @('git','rustc','cargo','node','gh','hermes','codex','claude','agy','copilot')) {
        $cmd = Get-Command $name -ErrorAction SilentlyContinue
        if ($cmd) { Write-Host "$name : found" } else { Write-Host "$name : not found on PATH (may exist elsewhere)" }
    }
    Write-Host 'Static inventory complete. Remote state, versions, capacity and permissions require separate verification.'
    Write-Host 'No engineering start authorization. No tests or services started.'
} finally { Pop-Location }
