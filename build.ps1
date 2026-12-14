$ErrorActionPreference = 'Stop'

# PowerShell 5.1 turns native stderr into terminating errors, so run tools with Continue and check exit codes.
function Invoke-Native {
    param([string]$Label, [scriptblock]$Action)
    $ErrorActionPreference = 'Continue'
    try { & $Action 2>&1 | ForEach-Object { Write-Host $_ } } finally { $ErrorActionPreference = 'Stop' }
    if ($LASTEXITCODE) { throw "$Label failed" }
}

Push-Location $PSScriptRoot
try {
    if (Test-Path .tools\rustup) {
        . .\dev.ps1
        $env:Path = "$PSScriptRoot\tools\gnu;$env:Path"
    }
    Push-Location web
    try {
        Invoke-Native 'Frontend install' { bun install --frozen-lockfile }
        Invoke-Native 'Frontend build' { bun run build }
    } finally { Pop-Location }
    Invoke-Native 'Recorder build' { cargo build --locked --release }
    Invoke-Native 'Desktop build' { cargo build --manifest-path desktop/Cargo.toml --release --locked -j 2 }
    if ((rustc -vV) -match 'host: x86_64-pc-windows-gnu') {
        $loader = Get-ChildItem desktop\target\release\build -Recurse -Filter WebView2Loader.dll |
          Where-Object { $_.Directory.Name -eq 'x64' } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if (!$loader) { throw 'WebView2 loader missing' }
        Copy-Item -LiteralPath $loader.FullName -Destination target\release\WebView2Loader.dll
    }
    Copy-Item desktop\target\release\mnemis-ui.exe target\release\mnemis-ui.exe
} finally { Pop-Location }
