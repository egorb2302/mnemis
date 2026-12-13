$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $sha = git rev-parse --short HEAD
    if ($LASTEXITCODE) { throw 'Cannot identify commit' }
    $dirty = git status --porcelain --untracked-files=normal
    if ($LASTEXITCODE -or $dirty) { throw 'Commit changes before packaging' }
    $version = (Get-Content desktop/tauri.conf.json -Raw -Encoding UTF8 | ConvertFrom-Json).version
    foreach ($manifest in 'Cargo.toml', 'desktop/Cargo.toml') {
        if ((Get-Content $manifest) -notcontains ('version = "' + $version + '"')) {
            throw "Version mismatch in $manifest"
        }
    }
    $name = "Mnemis-$version-x64-$sha.zip"
    $archive = Join-Path $PSScriptRoot "target\$name"
    if (Test-Path -LiteralPath $archive) { throw "Already packaged $name" }
    .\build.ps1
    if ($LASTEXITCODE) { throw 'Build failed' }
    $head = git rev-parse --short HEAD
    if ($LASTEXITCODE -or $head -ne $sha) { throw 'Commit changed during build' }
    $dirty = git status --porcelain --untracked-files=normal
    if ($LASTEXITCODE -or $dirty) { throw 'Working tree changed during build' }
    $files = Get-Item -LiteralPath target\release\mnemis-recorder.exe,target\release\mnemis-ui.exe,target\release\WebView2Loader.dll,target\release\mnemis.exe,START.md
    $temporary = Join-Path $PSScriptRoot ("target\portable-" + [guid]::NewGuid().ToString("N") + ".zip")
    Compress-Archive -LiteralPath $files.FullName -DestinationPath $temporary
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($temporary)
    try {
        if ($zip.Entries.Count -ne $files.Count) { throw 'Unexpected archive contents' }
        foreach ($file in $files) {
            $entry = $zip.GetEntry($file.Name)
            $stream = $entry.Open()
            try {
                if ((Get-FileHash -InputStream $stream).Hash -ne (Get-FileHash -LiteralPath $file.FullName).Hash) {
                    throw "Archive mismatch for $($file.Name)"
                }
            } finally { $stream.Dispose() }
        }
    } finally { $zip.Dispose() }
    [IO.File]::Move($temporary, $archive)
    Get-FileHash -LiteralPath $archive
} finally { Pop-Location }
