# Mnemis release notes

## 0.5.0

Process Watch. Local release candidate; not yet published.

### Process Watch

- New **Watchlist** tab in the desktop window and tray shortcut **Watchlist…**. Global Process Watch opt-in is separate from machine-level Automatic captures, default off on fresh install and upgrade, requires recording consent, and continues in the tray with the window closed. Creating or enabling a rule never starts recording.
- Rules are validated in Rust on read and write (max 20 including disabled, title 1–64 trimmed chars, exact executable basename or current-session instance key, scope instance/aggregate/tree, condition CPU % of whole machine / private memory MiB / observed write MiB/s / observed disappearance, strict thresholds, duration 1–60 s, before 0–60 s default 30, after 0–30 s default 10, cooldown 5–1440 min default 5, explicit notification preference). Presets for browser group memory 6144 MiB/15 s, game instance CPU 85%/10 s, build root+descendants 4096 MiB/10 s, sustained writes 50 MiB/s/10 s, and observed disappearance are editable and disabled until explicitly enabled; thresholds are examples.
- Rule lifecycle supports create, edit with optimistic revision, enable/disable, duplicate as disabled, delete with confirmation, event history, and link to surviving snapshots. Session-bound instance rules become inactive after recorder restart and require explicit rebinding.
- Pure per-tick detector: activation fence from consent/resume/global enable/rule enable or edit/current uninterrupted segment; strict `>` thresholds with real monotonic duration (CPU/write require valid adjacent pairs, memory point starts timer at first qualifying observation); group memory sums at the same tick, nested tree matches counted once, complete contributor coverage required; disappearance requires a prior verified observation and two adjacent complete scans without the original key (unknown/incomplete/pause/sleep/gap reset evidence), last seen/first missing/detection recorded, reused PID is a separate instance, never observed never triggers.
- At threshold duration emit once per episode; re-arm only after five uninterrupted seconds at or below threshold; per-rule cooldown and shared automatic quotas (6/hour with 5-minute pause, 20 unkept, 128 MiB, 7 days) apply; machine automatic capture has priority on a same-tick conflict; codes LIMIT/QUEUE_FULL/STORE_FULL/WRITE_ERROR plus CANCELLED/CONFIG_CHANGED/MACHINE_PRIORITY/INCOMPATIBLE_WINDOW/HISTORY_EVICTED/STATE_LIMIT. One bounded pending capture coalesces rules at the same sample or open tail without extending the first deadline or gaining earlier context than a newer fence; shortened/coalesced/interrupted/truncated contexts are marked.
- Watch captures freeze with no legacy marker and a separate local event offset from the first visible frame; guard/out-of-window ticks and unreferenced cards are stripped. New additive SQLite tables `watch_config`, `watch_rule`, `watch_event` with cascade on incident deletion and additive `automatic.kind` column keep `user_version=1`; watch snapshot, automatic record and event rows commit in one transaction. `clear_snapshots`/reset clears rules, event rows and disables global watch; uninstall with data removal deletes the same database. Older readers ignore the additive tables/column and show a generic automatic snapshot.
- Watchlist shows state (paused, disabled, waiting for target, collecting, triggered, saving, saved, cooling down, insufficient data, suppressed, inactive), reason, last evaluation/next eligible/onset, and event history with flags. Process Watch tray/status is generic; optional local Windows notification is off by default, sent only after durable commit and never contains process or rule names.
- History and Saved show a distinct **Watch** marker with actual relative detection time; Jump to watch event selects a bounded region around detection with an explicit range for What Changed?. The first watch marker is used as the local comparison anchor for the existing two-snapshot Compare “From marker” option when available. Anonymous report v1 omits watch marks/rule details/names; Incident Cards remain anonymous by default. All three features from 0.3.1, 0.4.0 and 0.5.0 work in this tip.
- Review fixes: the watch worker revalidates global opt-in, configuration generation, rule existence, enabled state and revision inside the same immediate SQLite transaction before quota reservation or insertion, cancelling stale work as `CANCELLED` without notification; disappearance units retire after confirmed exit (including cooldown-suppressed exits) so sequential churn beyond 256 keys keeps working; persisted per-rule cooldowns restore their remaining time onto the new monotonic clock on recorder restart (edits/enables clear them, expiry releases them); opening a coalesced watch event carries its snapshot ID and ordinal so the banner, detection time and Jump/What Changed range bind to that event while ordinary Saved opens default to the first event.

### Still open

- Real controlled-load watch overhead run and human UI/installer checks on Windows 11/second PC remain open. Signing certificate not purchased. Human pilot remains 0 of 5.

## 0.4.0

[What Changed? for Windows x64](https://github.com/egorb2302/mnemis/releases/tag/v0.4.0-alpha)

### What Changed?

- In History, a saved snapshot, or the synthetic demo, select a range of at least 3 seconds and choose **What changed?**. The panel compares equal-length windows on elapsed recorder time: Before `A = [S − D, S)` and During `B = [S, E)`, keeping the requested B fixed even with uneven sampling. A click on one sample explains how to select a range.
- If history before S is shorter than D, the panel shows how much exists and offers an explicit shorter window beginning at S; it never compares unequal windows silently. Shorter than 3 seconds returns a clear explanation.
- One elapsed-time CPU timeline marks Before with a muted dashed outline, During with solid Iris, and optional After C with a hatch pattern and text labels. Metrics table shows weighted mean system CPU (pp), minimum available RAM (MiB), peak commit (pp), peak observed process count, and observed read/write rates (MiB/s) with signed changes. Coverage is applied per metric with the 80% rule; exactly 80% passes. Coverage warnings appear first; suppressed differences keep values with a reason. Known zero paired I/O is distinct from missing counters.
- Process evidence uses unfiltered immutable history and stable `(PID, creation time)` keys: CPU contribution change ≥5 pp, private memory peak change ≥256 MiB, read/write rate change ≥10 MiB/s, appeared/disappeared only with consecutive complete same-segment scans (including the A/B boundary), and machine context fallback (CPU ≥10 pp or RAM decrease ≥512 MiB; otherwise “No large measured changes” or “Insufficient data”). Up to three ranked observations with one primary finding per instance and additional findings in details. New instances show measured During contribution with a new-instance badge, never a zero baseline.
- Optional recovery C = `[E, E + D)` appears only when fully recorded in the frozen source with enough coverage and no intervening gap; “returned within 5 percentage points of baseline” appears only when CPU rose at least 10 points in B and `|C − A| ≤ 5`.
- Selecting an observation jumps to its process row with a temporary filter override, opening historical range for disappeared processes. **Back** or Escape restores the original selection, zoom, filters, page and scroll. Opening analysis freezes the displayed live source while recorder sampling continues and never writes to the snapshot. Stale replies and range changes cancel/ignore older results; RU/EN, keyboard, reduced motion and disconnected states are covered by tests.
- No storage, snapshot codec, settings, report v1 or legacy two-snapshot Compare contract changes.
- Review fixes: appeared/disappeared transition evidence is limited to the During window B (right-endpoint enumeration in `(B.start, B.end]`, previous tick allowed exactly at the boundary) so baseline-only changes are not reported; read and write counter-delta validity is tracked per direction while structural completeness remains shared, so a read reset does not suppress a valid write comparison and vice versa. Cards still require a common valid I/O interval.

### Still open

- Human checks for the What Changed panel at 100/150/200% scaling, minimum window, mouse-only walkthrough and another PC remain open. Signing certificate still not purchased.

## 0.3.1

[Incident Cards for Windows x64](https://github.com/egorb2302/mnemis/releases/tag/v0.3.1-alpha)

### Incident Cards

- A saved snapshot or the built-in synthetic demo can be exported as a PNG Incident Card from **Image card**. Live selections still use the existing save flow first; external JSON reports remain read-only.
- The export sheet offers the selected interval or the whole snapshot, Landscape 1200×630 or Square 1080×1080, light or dark Pulse Iris palette, a pixel-accurate preview decoded from the exact PNG bytes, and **Save PNG** through a native owner-bound Save As dialog. Only new `.png` files are created; cancel, collisions and write failures keep the preview for a retry.
- Cards show relative duration, one CPU timeline, the selected range or peak CPU interval, gap legend, up to three process rows, peak sampled system CPU, lowest available RAM, peak observed read + write I/O on a common valid interval, one evidence-based summary and a coverage warning when needed.
- Executable names are hidden by default and omitted on the recorder side in anonymous mode. Process rows use card-local aliases `Process 1` to `Process 3`; **Show executable names** affects this preview only, requires confirmation before saving, and resets when the card closes or the source changes. Paths, control characters and bidi overrides are stripped.
- PNG bytes travel from the window to the desktop process as a bounded binary command, are validated for signature, allowed geometry (1200×630 or 1080×1080), chunk CRC and whitelist (IHDR, IDAT, IEND only), bounded decompression and scanline filters, then written with `create_new`. No metadata chunks are accepted. No snapshot or JSON export format changed.

### Still open

- Human checks for the card sheet and installer on Windows 11 and a second PC remain open; the signing certificate is still not purchased.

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
