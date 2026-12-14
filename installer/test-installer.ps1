param([string]$Setup = '')
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot\..
try {
    if (!$Setup) {
        $version = (Get-Content desktop/tauri.conf.json -Raw -Encoding UTF8 | ConvertFrom-Json).version
        $Setup = Join-Path $PSScriptRoot "..\target\Mnemis-$version-x64-setup.exe"
    }
    if (!(Test-Path $Setup)) { throw "Installer not found: $Setup" }
    $Setup = (Resolve-Path $Setup).Path
    $id = [guid]::NewGuid().ToString('N')
    $root = Join-Path $env:TEMP "mnemis-installer-test-$id"
    $programs = Join-Path $root 'Programs'
    $install = Join-Path $programs 'Mnemis'
    $data = Join-Path $root 'Mnemis'
    $key = "Software\MnemisSetupTests\pack-$id"
    New-Item -ItemType Directory -Force -Path $data | Out-Null
    'sentinel-data' | Out-File -FilePath (Join-Path $data 'history.sqlite3') -Encoding ascii
    function Run-Setup {
        param([string[]]$Arguments)
        $process = Start-Process -FilePath $Setup -ArgumentList $Arguments -Wait -PassThru -WindowStyle Hidden
        if ($process.ExitCode -ne 0) { throw "Installer failed with code $($process.ExitCode): $($Arguments -join ' ')" }
    }
    # Verify that a corrupted copy fails the embedded payload integrity check.
    $tampered = Join-Path $root 'tampered-setup.exe'
    Copy-Item -LiteralPath $Setup -Destination $tampered
    $bytes = [IO.File]::ReadAllBytes($tampered)
    $bytes[$bytes.Length - 25] = $bytes[$bytes.Length - 25] -bxor 0x01
    [IO.File]::WriteAllBytes($tampered, $bytes)
    $bad = Start-Process -FilePath $tampered -ArgumentList '--verify' -Wait -PassThru -WindowStyle Hidden
    if ($bad.ExitCode -eq 0) { throw 'Tampered installer payload passed verification' }
    Start-Sleep -Milliseconds 300
    Remove-Item -Force $tampered -ErrorAction SilentlyContinue
    $common = @('--silent', '--no-shortcut', '--allow-running', '--install-dir', $install, '--data-dir', $data, '--registry-key', $key)
    Run-Setup ($common + '--keep-data')
    foreach ($name in 'mnemis-recorder.exe','mnemis-ui.exe','WebView2Loader.dll','mnemis.exe','mnemis-setup.exe','START.md','RELEASE-NOTES.md','README.md','manifest.json') {
        if (!(Test-Path (Join-Path $install $name))) { throw "Missing installed file $name" }
    }
    if ((Get-Content (Join-Path $data 'history.sqlite3') -Raw) -notmatch 'sentinel-data') { throw 'User data changed during install' }
    $manifest = Get-Content (Join-Path $install 'manifest.json') -Raw | ConvertFrom-Json
    if ($manifest.product -ne 'Mnemis' -or $manifest.files.Count -lt 5) { throw 'Manifest is incomplete' }
    reg query "HKCU\$key" /v DisplayVersion | Out-Null
    if ($LASTEXITCODE) { throw 'Uninstall registry entry missing' }
    Run-Setup ($common + '--keep-data')
    if (!(Test-Path (Join-Path $data 'history.sqlite3'))) { throw 'Upgrade removed user data' }
    Run-Setup ($common + '--keep-data' + '--uninstall')
    if (Test-Path $install) { throw 'Install folder remained after uninstall' }
    if (!(Test-Path (Join-Path $data 'history.sqlite3'))) { throw 'Keep-data uninstall removed user data' }
    $quiet = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    reg query "HKCU\$key" 2>&1 | Out-Null
    $code = $LASTEXITCODE
    $ErrorActionPreference = $quiet
    if (!$code) { throw 'Uninstall registry entry remained' }
    # Reinstall and remove data explicitly through the installed uninstaller copy
    Run-Setup ($common + '--keep-data')
    $installedSetup = Join-Path $install 'mnemis-setup.exe'
    $uninstallArgs = @('--silent', '--allow-running', '--no-shortcut', '--install-dir', $install, '--data-dir', $data, '--registry-key', $key, '--remove-data', '--uninstall')
    $process = Start-Process -FilePath $installedSetup -ArgumentList $uninstallArgs -Wait -PassThru -WindowStyle Hidden
    if ($process.ExitCode -ne 0) { throw "Installed uninstaller failed with code $($process.ExitCode)" }
    Start-Sleep -Seconds 4
    if (Test-Path $install) { throw 'Install folder remained after self-delete uninstall' }
    if (Test-Path (Join-Path $data 'history.sqlite3')) { throw 'Remove-data uninstall kept user data' }
    Remove-Item -Recurse -Force $root
    'Installer checks passed'
} finally { Pop-Location }
