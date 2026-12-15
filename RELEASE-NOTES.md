# Mnemis release notes

## 0.3.0

Engineering alpha release. Windows 10 x64 is the verified platform; Windows 11 and other machines remain open pilot checks.

### Recorder and viewer

- The window bridge returns structured error codes for disconnects, timeouts, closed windows, changed recorder sessions, and stale views. The viewer leaves the live state on a disconnect, keeps the last reply time, and recovers on the next successful reply. Legacy text matching is kept only as a fallback.
- The content security policy explicitly allows bundled `data:` fonts while keeping the local-only script and network policy. WebView2 renders the bundled Schibsted Grotesk and Martian Mono faces.
- English remains the default. English and Russian resources are centralized in the viewer, tray, dialogs, CLI, and launcher. The language preference is saved in `recorder.v1` (format version 2, version 1 files are read with English defaults). Dates, numbers, and units follow the selected locale. Process decisions never depend on translated strings.
- Three built-in demo scenarios remain in the viewer; the standalone public demos are prepared with the website.

### CLI launcher

- `mnemis run --label "Project build" -- dotnet build` starts the command exactly once with inherited stdin, stdout, stderr, and exit code.
- The launcher checks that the recorder is available before starting the command. If the recorder is missing it reports the error and exits without running the command.
- Root process identity (PID and creation time) and the label are sent over a local named pipe. The pipe security descriptor grants access only to the current user SID, rejects remote clients, checks the calling and target process sessions, enforces a 4 KiB message limit, rejects unknown fields, and validates the label and process identity before accepting. Command arguments are never sent to the recorder.
- A connection loss after the command starts never restarts the command; the launcher reports that the label was not accepted and still returns the command exit code.
- Labels from the launcher apply to the live run and are copied into snapshots like manual labels.

### Automatic captures

- Opt-in remains the default. The detector keeps independent CPU, available RAM, and commit rules, resets on gaps, keeps combined reasons during an episode, and records the last suppression code (`LIMIT`, `QUEUE_FULL`, `STORE_FULL`, `WRITE_ERROR`) in diagnostics.
- Verified limits: five-minute cooldown, six automatic snapshots per hour, 20 automatic snapshots, 128 MiB automatic budget, seven-day retention, `Keep` moving a snapshot to the manual budget, and manual snapshots still accepted during automatic limits.

### Storage and reliability

- SQLite connections use a 3 second busy timeout; concurrent writers serialize without losing snapshots.
- Unreadable settings start the recorder with recording off instead of exiting. Settings files from 0.2.0 (format version 1) upgrade in place; unknown or future versions are left untouched.
- Added regression tests for concurrent writers, automatic limits, settings recovery, and structured bridge failures.

### Performance tooling

- The synthetic profile and live recorder profile are repeatable. See `MEASUREMENTS.md` for actual numbers measured on the available machine, separated into real-time and accelerated synthetic results.

### Distribution

- `Mnemis-0.3.0-x64-setup.exe` is a per-user Windows x64 installer with an integrity-checked embedded payload, WebView2 Runtime detection with offline installer pickup (`MicrosoftEdgeWebView2RuntimeInstallerX64.exe` beside the setup or `--webview2 PATH`) and guidance when missing, upgrade that preserves `%LOCALAPPDATA%\Mnemis`, rollback to the previous installation if an update fails, and recovery from an interrupted swap. Windows file version information is embedded in the executables (0.3.0).
- The uninstaller removes the program files and uninstall entry and explicitly asks whether to keep or delete local user data. Silent mode defaults to keeping data unless `--remove-data` is passed.
- The portable ZIP remains available for a no-install run.
- Standalone report viewer: `viewer/dist/viewer.html` is a single offline HTML file with strict report v1 validation in a Web Worker, drag and drop, file picker, interactive timeline, process inspection, coverage and gaps, and no network access.

### Still open

- Five personal pilot sessions (0 of 5) and the manual checks in `MVP-ACCEPTANCE.md`.
- Five-user usability comparison, volunteer pilot, multi-machine runs, and Windows 11 verification.
- Public 1.0 release decisions and purchasing a code signing certificate remain open. The 0.3.0 alpha installer, portable ZIP, and checksum are published as the GitHub pre-release `v0.3.0-alpha` without code signing; the product website is published from `gh-pages`.
