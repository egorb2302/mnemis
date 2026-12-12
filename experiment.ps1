param([switch]$Unlabelled)
$ErrorActionPreference = 'Stop'
Set-Location -LiteralPath $PSScriptRoot
if (Test-Path .tools\rustup) { . .\dev.ps1 }
cargo build --release --locked
if ($LASTEXITCODE) { throw 'Build failed' }
$run = $null
.\target\release\mnemis.exe suite | ForEach-Object {
    if ($_ -match '^runs/[a-f0-9]{32}$') { $run = $_; Write-Host $run }
    if ($run) { Add-Content -LiteralPath "$run/bench.txt" -Value $_ -Encoding utf8 }
    if ($_ -match '^\d+ ' -and [int]($_.Split(' ')[0]) % 10 -eq 0) { Write-Host "Tick $($_.Split(' ')[0]) / 151" }
}
if ($LASTEXITCODE -or !$run) { throw 'Recording failed' }
$mode = if ($Unlabelled) { '--unlabelled' } else { '--labelled' }
.\target\release\score.exe $run $mode | Tee-Object -FilePath "$run/results.txt"
if ($LASTEXITCODE) { throw 'Scoring failed' }
