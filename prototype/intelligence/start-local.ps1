$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { Write-Host 'Rust is not installed. Contact VISION.'; exit 1 }
Write-Host 'Local synthetic-data workspace: http://127.0.0.1:8787'
cargo run
if ($LASTEXITCODE -ne 0) { Write-Host 'Workspace could not start. Keep your files and contact VISION.'; exit $LASTEXITCODE }
