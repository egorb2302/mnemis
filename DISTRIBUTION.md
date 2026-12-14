# Mnemis distribution, update, and signing architecture

## Artifacts

| Artifact | Purpose |
|---|---|
| `target/Mnemis-<version>-x64-<sha>.zip` | Portable run: `mnemis-recorder.exe`, `mnemis-ui.exe`, `WebView2Loader.dll`, `mnemis.exe`, `START.md` |
| `target/Mnemis-<version>-x64-setup.exe` | Per-user Windows x64 installer with embedded, hash-verified payload |
| `target/Mnemis-<version>-x64-setup.sha256` | SHA-256 of the installer for manual integrity checks |
| `viewer/dist/viewer.html` | Single-file standalone browser report viewer, works from `file://` and offline |
| `site/dist/` | Locally built product website with three synthetic demos and the viewer |

Portable archives are built by `portable.ps1`; installers are built by `installer/pack.ps1`. Both refuse a dirty tree and verify the produced artifact.

## Install layout

- Program files: `%LOCALAPPDATA%\Programs\Mnemis` (no administrator rights).
- User data: `%LOCALAPPDATA%\Mnemis` (`recorder.v1`, `history.sqlite3`, `startup.v1`). The installer never touches this folder on install or upgrade.
- Start Menu shortcut: `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Mnemis.lnk` pointing to `mnemis-recorder.exe`. The shortcut is not created on autostart; recording still requires consent.
- Uninstall entry: `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Mnemis`, including display name, version, publisher, install location, uninstall command, icon, and estimated size.
- Installed uninstaller: a payload-stripped copy of the setup executable is stored as `mnemis-setup.exe`; `manifest.json` records version, install time, and per-file SHA-256 digests.
- Version information: the root executables embed Windows file version resources from `build.rs` (product and file version 0.3.0), `mnemis --version` prints the CLI version, and the uninstall registry entry carries `DisplayVersion`.

## Install, upgrade, rollback

1. The installer verifies its embedded payload format, message limits, and every file digest before writing.
2. Files are written to a sibling staging folder (`Mnemis.new-*`) and hashed again after write.
3. An existing installation is renamed to `Mnemis.old-*`; staging is renamed into place. If the new rename fails, the previous folder is restored. If registry registration fails, the new folder is removed and the previous folder is restored.
4. After success, the old folder is removed. On any start of the installer or uninstaller, `recover` restores a leftover `.old-*` folder if the main install folder is missing and removes stale `.new-*`/`.old-*` folders when a valid install exists.
5. User data is preserved across upgrades. The recorder reads settings format version 1 from 0.2.0 with English defaults and writes version 2 with the saved language; snapshot schema version 1 is unchanged.

## WebView2

The installer checks the machine-wide and per-user WebView2 Runtime registry entries. When the runtime is absent it looks for `MicrosoftEdgeWebView2RuntimeInstallerX64.exe` next to the installer or at `--webview2 PATH`, runs it with `/silent /install`, and re-checks the registry. If no offline installer is present it explains that the recorder still works from the system tray, the window requires WebView2 Runtime, and gives the official download address (`https://developer.microsoft.com/microsoft-edge/webview2/`). `--require-webview2` makes silent installs fail when the runtime is still missing. No download or network request is made by the installer itself; the runtime binary is not bundled in this repository, so an offline package can ship it alongside the setup executable.

## Uninstall and user data

- Interactive uninstall asks with Yes/No/Cancel whether to delete all saved snapshots, labels, notes, and settings. No keeps `%LOCALAPPDATA%\Mnemis`; Yes removes only app-owned files (`history.sqlite3*`, `recorder.v1`, `startup.v1`, `recorder.v1.tmp`) and leaves unrelated files in place.
- Silent uninstall defaults to keeping data; pass `--remove-data` to delete it or `--keep-data` explicitly.
- Uninstall always removes the Windows startup value and the uninstall registry entry.
- The running uninstaller schedules its own deletion and folder cleanup after exit; it cannot delete the currently running executable directly.

## Update and signing architecture (prepared, not activated)

Mnemis makes no update network requests today. Updates are manual: download the next setup executable, verify its hash, and run it over the existing installation; user data stays in place.

A future update feed uses a signed JSON manifest:

```json
{
  "format": "mnemis-update",
  "version": "0.4.0",
  "minVersion": "0.3.0",
  "publishedAt": "2026-12-15T00:00:00Z",
  "notesUrl": "https://example.invalid/mnemis/releases/0.4.0",
  "artifacts": [
    {
      "target": "windows-x64",
      "url": "https://example.invalid/mnemis/Mnemis-0.4.0-x64-setup.exe",
      "sha256": "<lowercase hex>",
      "size": 0
    }
  ],
  "signature": {
    "scheme": "ed25519",
    "keyId": "mnemis-release-1",
    "value": "<base64 signature over the canonical manifest without signature>"
  }
}
```

Verification order before an update may be offered:

1. Validate format, version, `minVersion`, artifact target, SHA-256, and size against fixed limits.
2. Verify the detached Ed25519 signature with a release public key embedded in the app, or verify the Authenticode signature and timestamp of the downloaded installer. SHA-256 alone detects corruption, not authorship.
3. Download to a temporary file, stream-hash, and compare size and SHA-256; reject mismatches and delete the partial file.
4. Run the downloaded installer in silent mode with its own payload verification and rollback; on failure keep the previous installation and data.
5. Only offer published versions newer than the installed version and never downgrade below `minVersion`.

Signing plan:

- Authenticode SHA-256 with an RFC 3161 timestamp for the installer and binaries. A certificate is a purchase decision and is not acquired here.
- A separate release Ed25519 key pair for update manifests, stored outside the repository; only the public key ships in the application. No production signing key or certificate has been generated or committed.
- Builds are reproducible from a clean tree; `portable.ps1` and `installer/pack.ps1` refuse dirty trees, verify the archives, and write SHA-256 checksums. Release publishing and website deployment require Egor's separate approval.

## Release checklist

1. Run the full regression suite: `bun test`, Edge desktop scenario, viewer checks, site checks, `cargo fmt --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --release --locked --workspace -- --test-threads=1`.
2. Update version manifests (`Cargo.toml`, `Cargo.lock`, `desktop/Cargo.toml`, `desktop/Cargo.lock`, `desktop/tauri.conf.json`, `web/package.json`), `RELEASE-NOTES.md`, and acceptance docs.
3. Commit, then build `target/Mnemis-<version>-x64-<sha>.zip` with `portable.ps1`.
4. Build and test the installer with `installer/pack.ps1` and `installer/test-installer.ps1`.
5. Record artifact hashes, and keep the human pilot items marked open until a person performs them.
