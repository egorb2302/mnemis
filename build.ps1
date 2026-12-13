$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    if (Test-Path .tools\rustup) {
        . .\dev.ps1
        $env:Path = "$PSScriptRoot\tools\gnu;$env:Path"
    }
    Push-Location web
    try {
        bun install --frozen-lockfile
        if ($LASTEXITCODE) { throw 'Frontend install failed' }
        bun run build
        if ($LASTEXITCODE) { throw 'Frontend build failed' }
    } finally { Pop-Location }
    cargo build --locked --release
    if ($LASTEXITCODE) { throw 'Recorder build failed' }
    cargo build --manifest-path desktop/Cargo.toml --release --locked -j 2
    if ($LASTEXITCODE) { throw 'Desktop build failed' }
    if ((rustc -vV) -match 'host: x86_64-pc-windows-gnu') {
        $loader = Get-ChildItem desktop\target\release\build -Recurse -Filter WebView2Loader.dll |
          Where-Object { $_.Directory.Name -eq 'x64' } | Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if (!$loader) { throw 'WebView2 loader missing' }
        Copy-Item -LiteralPath $loader.FullName -Destination target\release\WebView2Loader.dll
    }
    Copy-Item desktop\target\release\mnemis-ui.exe target\release\mnemis-ui.exe
} finally { Pop-Location }
