$ErrorActionPreference = 'Stop'
function Invoke-Native {
    param([string]$Label, [scriptblock]$Action)
    $ErrorActionPreference = 'Continue'
    try { & $Action 2>&1 | ForEach-Object { "$_" } } finally { $ErrorActionPreference = 'Stop' }
    if ($LASTEXITCODE) { throw "$Label failed with exit code $LASTEXITCODE" }
}
Push-Location $PSScriptRoot\..
try {
    $sha = git rev-parse --short HEAD
    if ($LASTEXITCODE) { throw 'Cannot identify commit' }
    $dirty = git status --porcelain --untracked-files=normal
    if ($LASTEXITCODE -or $dirty) { throw 'Commit changes before packaging' }
    $version = (Get-Content desktop/tauri.conf.json -Raw -Encoding UTF8 | ConvertFrom-Json).version
    foreach ($manifest in 'Cargo.toml', 'desktop/Cargo.toml', 'web/package.json') {
        if ((Get-Content $manifest -Raw -Encoding UTF8) -notmatch ('"' + $version + '"')) {
            throw "Version mismatch in $manifest"
        }
    }
    if (!(Test-Path RELEASE-NOTES.md)) { throw 'RELEASE-NOTES.md is missing' }
    .\build.ps1
    if ($LASTEXITCODE) { throw 'Build failed' }
    $head = git rev-parse --short HEAD
    if ($LASTEXITCODE -or $head -ne $sha) { throw 'Commit changed during build' }
    $dirty = git status --porcelain --untracked-files=normal
    if ($LASTEXITCODE -or $dirty) { throw 'Working tree changed during build' }
    $setup = Join-Path $PSScriptRoot '..\target\release\mnemis-setup.exe'
    if (!(Test-Path $setup)) { throw 'mnemis-setup.exe was not built' }
    $staging = Join-Path $PSScriptRoot '..\target\setup-payload'
    if (Test-Path $staging) { Remove-Item -Recurse -Force $staging }
    New-Item -ItemType Directory -Path $staging | Out-Null
    $files = @(
        'target\release\mnemis-recorder.exe',
        'target\release\mnemis-ui.exe',
        'target\release\WebView2Loader.dll',
        'target\release\mnemis.exe',
        'START.md',
        'RELEASE-NOTES.md',
        'README.md'
    )
    foreach ($file in $files) {
        if (!(Test-Path $file)) { throw "Missing build output $file" }
        Copy-Item -LiteralPath $file -Destination $staging
    }
    $name = "Mnemis-$version-x64-setup.exe"
    $output = Join-Path $PSScriptRoot "..\target\$name"
    if (Test-Path $output) { Remove-Item -Force $output }
    function Invoke-Setup {
        param([string]$Path, [string[]]$Arguments)
        $out = Join-Path $PSScriptRoot '..\target\setup-out.txt'
        $err = Join-Path $PSScriptRoot '..\target\setup-err.txt'
        $process = Start-Process -FilePath $Path -ArgumentList $Arguments -Wait -PassThru -NoNewWindow -RedirectStandardOutput $out -RedirectStandardError $err
        $text = (Get-Content $out -Raw -Encoding UTF8) + (Get-Content $err -Raw -Encoding UTF8)
        Remove-Item -Force $out, $err -ErrorAction SilentlyContinue
        if ($process.ExitCode -ne 0) { throw "Setup command failed with exit code $($process.ExitCode): $text" }
        return $text
    }
    $packed = Invoke-Setup $setup @('--pack', (Resolve-Path $staging).Path, $output)
    $packed.Trim() | ForEach-Object { $_ }
    $verified = Invoke-Setup $output @('--verify')
    if ($verified -notmatch 'Payload verified') { throw 'Installer payload verification did not confirm the files' }
    $verified.Trim() | ForEach-Object { $_ }
    $hash = (Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash
    $sums = Join-Path $PSScriptRoot "..\target\Mnemis-$version-x64-setup.sha256"
    "$hash *$name" | Out-File -FilePath $sums -Encoding ascii
    Remove-Item -Recurse -Force $staging
    "Artifact $output"
    "SHA256   $hash"
} finally { Pop-Location }
