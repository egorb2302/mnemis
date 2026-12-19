# Mnemis

Mnemis is a local performance recorder for Windows x64. If your PC slows down, press **Ctrl+Alt+F8** once it responds again. Mnemis saves up to the last two minutes so you can inspect CPU, memory, and I/O activity even after a process has exited.

Mnemis runs without administrator privileges. English is the default language; English and Russian can be selected in **Settings** and are applied to the window, tray, dialogs, CLI, and launcher. Dates, numbers, and units follow the selected locale.

**Guides in Russian** · [Quick start for 0.3.0](START.md) · [Personal build acceptance checklist](MVP-ACCEPTANCE.md) · [Measurements and load tests](MEASUREMENTS.md) · [Release notes](RELEASE-NOTES.md) · [Distribution and update architecture](DISTRIBUTION.md) · [Pilot and human acceptance procedures](PILOT.md)

## Download (alpha)

The 0.5.0 alpha is published in [GitHub Releases](https://github.com/egorb2302/mnemis/releases/tag/v0.5.0-alpha):

- [Windows installer](https://github.com/egorb2302/mnemis/releases/download/v0.5.0-alpha/Mnemis-0.5.0-x64-setup.exe) (47,481,843 bytes, SHA-256 `48B99191837D8C71966441C4B3D0B6219D2DACDB08EAA16AE7467851AF08E0B0`)
- [Portable ZIP](https://github.com/egorb2302/mnemis/releases/download/v0.5.0-alpha/Mnemis-0.5.0-x64-portable.zip) (11,218,197 bytes, SHA-256 `E9ABFE86AA5EFCB26C3091DCDD7749EC9C6DDAC4B868C94B753E6155170FAFF2`)
- [Installer checksum](https://github.com/egorb2302/mnemis/releases/download/v0.5.0-alpha/Mnemis-0.5.0-x64-setup.sha256)

The installer is unsigned, so Windows SmartScreen may show an unknown publisher warning: choose **More info** and **Run anyway**. It installs for the current user without administrator rights; recording stays off until you grant consent. Windows 10 x64 is verified; Windows 11 is untested. The WebView2 Runtime is required for the window and is already present on most Windows 10 and 11 systems; the installer explains how to install it when missing.

## Getting started

1. Run `mnemis-recorder.exe` from the extracted archive or `target\release\mnemis-recorder.exe` after building from source. Keep `mnemis-ui.exe` and `WebView2Loader.dll` in the same folder. The desktop window requires the Microsoft Edge WebView2 Runtime.
2. Choose **Explore the demo** to inspect one minute of synthetic data without recording. Find the process that disappeared, or select **Show answer**. The demo is read-only. You can also view an external report before enabling recording.
3. Choose **Start recording** when ready. Closing the window before granting consent exits the app. **After recording starts, closing the window leaves the recorder running in the system tray.**
4. After a slowdown, press **Ctrl+Alt+F8**. Open **Saved** to inspect the snapshot. A short session or a gap in the history can leave less than two minutes of data.

The recorder samples once per second and keeps up to 20 minutes in memory, subject to an estimated 32 MiB buffer limit. When older samples are evicted, the start of the available range moves forward. Short-lived processes may fall between samples. A rate requires at least two observations.

The recorder starts the viewer as a separate process and passes data through two inherited pipes. The app requires no external server. If the viewer is missing or crashes before consent, Windows asks whether to start in tray mode. The default answer is **No**. If WebView2 fails during recording, the tray menu still provides pause, save, and exit controls.

## Recording in the background

| Action | Result |
| --- | --- |
| Right-click the tray icon | Save a snapshot, open the latest one, or change the quick capture duration to 30, 60, or 120 seconds. |
| Double-click the icon or launch Mnemis again | Open the viewer or bring it to the foreground. A short summary is available if `mnemis-ui.exe` is missing. |
| Pause | Stop sampling and disable quick capture. Rate calculations start fresh when recording resumes. |
| Clear live history | Discard the in-memory history. Saved snapshots and snapshots waiting for a retry remain available. |
| Exit Mnemis | Stop the recorder. During a normal shutdown, it waits for pending saves to finish. |

Pulse Iris uses a light theme by default. Choose **Settings → Appearance → Light, Dark or System**. System follows Windows automatically. The theme is stored locally in the window profile. The standalone viewer and the website also offer a theme selector.

In **Settings**, change the shortcut to **Ctrl+Alt+F9** or **Ctrl+Alt+F10**, or disable it. The tray and viewer share the shortcut and capture duration. If another application has claimed the shortcut, use the tray menu. **Language** switches between English and Russian immediately and is saved in `recorder.v1`; older 0.2.0 settings files are read with English defaults.

Quick captures and selected intervals share a queue of up to three snapshots with an estimated combined limit of 16 MiB. A queued snapshot still needs to be written to disk. If a write fails, the queue stops while sampling continues. Retry from the viewer or tray, or skip the failed snapshot from the tray.

Settings also shows the buffer duration and estimated size, the recorder's latest private memory reading, the save queue, evicted samples, gaps, and sampling errors. If the recorder stops responding, the displayed readings may be stale.

### Startup and automatic captures

After consent, subsequent launches restore the last settings, including the paused state. Launch at Windows sign-in is off by default. You can enable it separately in Settings to start in the tray without opening the viewer. Disable it before moving the application.

Automatic captures are experimental and off by default. When enabled, they use the sustained-load thresholds described below. A capture includes up to 60 seconds before the episode, starting no earlier than when you opted in, and continues through detection. Automatic captures are limited to one every five minutes and six per hour. Manual saves have a separate quota.

## Exploring a recording

The **History** tab opens with four charts covering the last minute. Choose 1, 5, or 20 minutes, or select **All history** to see the available buffer. Zoom with **Ctrl+mouse wheel** or the **+/−** buttons, then pan with the arrows or slider. Hover to inspect a sample, drag to select a range, or choose **Jump to CPU peak**.

Selecting a range, process, filter, or tree view freezes the displayed data while the recorder continues sampling. **Back to recording** restores live updates. The pause button in the header stops sampling itself. Opening the demo leaves the current recording state unchanged.

### Keyboard controls

Press **Tab** to focus the chart. Text fields keep their usual editing shortcuts.

| Key | Action |
| --- | --- |
| **← / →** | Move one sample at a time |
| **Home / End** | Jump to the first or last visible sample |
| **Shift+← / →** | Extend the selection |
| **Enter** | Select the interval immediately before the cursor |
| **Esc** | Clear the selection or close the process panel |
| **Ctrl+S** | Save the selected live interval, including all processes |

The **Sample table** lists readings, extrema, and metric availability. Select a timestamp to highlight the corresponding interval.

### Processes and coverage

- **At a point** lists only processes observed in the last sample of the selection. Memory comes from that sample. CPU and rates use two adjacent samples and remain blank across gaps. The process panel and summaries still cover the whole selection. Choose **Over the interval** to restore the usual table.
- Select a process to chart its CPU, private memory, working set, and read and write rates. The slider picks a sample, and the strip below the chart shows when the process was visible. **Show observation period** narrows the selection to its first and last observations within the current interval. The panel lists up to 50 direct children.
- **Tree** shows relationships observed by the end of the selection. Collapse a branch using the arrow next to its parent. Searching by name or PID expands the path to matches. The count includes matches hidden in collapsed branches. Ancestors outside the interval have no readings. CPU contribution is shown per process.
- Sort processes or branches by CPU contribution over the whole interval, average CPU while observed, peak private memory, peak working set, or read or write rate. Sorting happens before pagination. A branch ranks by the largest matching value in that branch.
- **Data coverage** shows the observed duration for CPU, sample counts for RAM and commit, and the number of adjacent sample pairs with available or incomplete I/O rates. I/O includes only processes in the current Windows session with accessible counters. An asterisk indicates partial coverage. Each process panel also shows peak working set, memory sample count, and separate observation times for CPU, reads, and writes.

### Interpreting observations

**What happened during the selection** presents up to three observations. Select one to highlight it on the chart. Gaps and coverage limits take priority. The current thresholds are experimental.

| Metric | Sustained condition |
| --- | --- |
| System CPU | At least 95% for 10 seconds |
| Commit | At least 95% of the commit limit for 15 seconds |
| Available RAM | Below both 5% of physical RAM and 1 GiB for 15 seconds |

A gap resets the timer. Mnemis skips comparisons of labeled runs when CPU coverage falls below 80%. Viewing these observations does not enable automatic captures.

### What changed?

Select a range of at least 3 seconds in live History, a saved snapshot, or the synthetic demo and choose **What changed?**. Mnemis compares the selected interval During with the equal-length Before interval immediately before it, on the actual elapsed recorder axis. If the history before the selection is shorter, the panel shows how much exists and offers a shorter During window beginning at the same start; it does not silently compare unequal windows. A single point or a range under 3 seconds explains how to select a usable range.

The panel shows a CPU timeline with labelled Before (muted dashed outline), During (solid Iris) and optional After (hatched) windows, coverage warnings first, and a table of Before, During and signed change for weighted mean system CPU, minimum available RAM, peak commit, peak observed process count, and observed read/write rates. The 80% coverage rule applies independently to each metric (exactly 80% passes). Suppressed differences keep measured values and state why; a measured zero I/O difference is not missing data. Up to three ranked process observations use stable PID+creation-time identity: CPU contribution change (≥5 percentage points), private memory peak change (≥256 MiB), read or write rate change (≥10 MiB/s), appeared/disappeared instances with consecutive complete scans, then machine context if no reliable process finding exists. Additional findings for an instance stay in its details. New instances show their measured During contribution and a new-instance badge, never a zero Before baseline.

Choose **Show evidence** to jump to that process row (with a temporary PID filter and, for a disappeared process, the historical Before–During range). **Back** or Escape closes the panel and restores the original selection, zoom, filters, page and scroll. Opening the panel freezes the displayed live source while the recorder keeps sampling; opening the analysis never modifies the snapshot. Optional After recovery is shown only when that whole range is recorded in the same frozen source and coverage is sufficient; “returned within 5 percentage points of baseline” requires a rise of at least 10 points in During and an After mean within 5 points of Before. The panel never asserts a cause.

### Labeling runs

Open a process row and choose **Label run**. Check the start time, PID, and descendant count for the selected period, then enter up to 64 characters. On a child process, expand **Process tree** to inspect the PID chain. Search also matches labels.

**Run contribution** groups processes under the nearest manually labeled ancestor, including the process itself. Labeling a nested run gives its branch a separate group. Removing the label restores the closest parent label. Distinct runs with identical names remain separate.

CPU contribution in percentage points is the time integral of observed CPU usage divided by the full selection duration. Gaps leave only the measured contribution. Peak group private memory is the largest sum observed in a single sample.

Live labels stay in recorder memory. Each snapshot receives its own copy when saved. You can edit or remove labels in a saved snapshot without changing the measurements. Each live history or snapshot supports up to 500 manual labels. The local library stores them in plain text.

## Snapshots and local data

**Save** captures every process in the selected interval, regardless of the current filter. The desktop app and CLI share the **Saved** library. Search by title, note, or run label. Choose **Largest first** to find large snapshots. In **Properties**, rename a snapshot, add a local note of up to 2,000 characters, or enter its exact title to delete it.

Select two saved snapshots to compare them from their starts or capture markers. Mnemis aligns the timelines without stretching them. Choose process instances manually when comparing individual runs. The viewer hides differences if either side has less than 80% coverage for that metric.

| Location | Contents |
| --- | --- |
| `%LOCALAPPDATA%\Mnemis\recorder.v1` | Recording preferences and consent |
| `%LOCALAPPDATA%\Mnemis\history.sqlite3` | Process names, PIDs, start times, relationships, measurements, labels, and notes |

If settings cannot be read, recording will not start automatically. If a pause cannot be saved to disk, it lasts until exit. An unexpected shutdown loses unsaved history.

**The database is unencrypted. Keep it private.** It may contain counters from adjacent samples used for calculations at interval boundaries. These counters cannot be viewed as a separate interval. SHA-256 checksums help detect accidental corruption.

The manual library allows 512 MiB of snapshot data and warns at 80% usage. The storage indicator uses the total before filtering. The estimated in-memory limit per snapshot is 16 MiB. Choose a shorter interval if a snapshot is too large. Manual snapshots stay until you delete them.

Automatic snapshots have separate limits of 20 snapshots, 128 MiB, and seven days. Older automatic snapshots are removed as limits are reached. Choose **Keep** to move a snapshot into the manual quota if space permits.

To remove all snapshots and settings, let the save queue finish and choose **Reset Mnemis** in Settings or the tray menu. The confirmation shows the snapshot count. If the list changes while you confirm, the reset is canceled. A successful reset closes the app and restores the consent prompt for the next launch. Deletion is logical. An empty database may remain, and physical erasure is not guaranteed.

## Command-line recording

The CLI records a separate session. Run `target\release\mnemis.exe`, reproduce the workload within 15 seconds, and wait for the table. For a longer session, run this from PowerShell in the repository root.

```powershell
.\target\release\mnemis.exe 60 --inspect
```

After recording, enter `5 15` to examine seconds 5 through 15. Use `5 15 chrome` to filter by name or `5 15 1234` to find a PID. Press **Enter** on an empty line to exit. By default, the recording stays in memory and disappears on exit.

### Labeling a command launch

When the recorder is running, start a command through the launcher to label its root process automatically:

```powershell
.\target\release\mnemis.exe run --label "Project build" -- dotnet build
```

- The command runs exactly once with inherited stdin, stdout, stderr, and exit code.
- If the recorder is not running, the launcher reports this before the command starts and exits with code 2. Run the command directly without `mnemis run` to continue.
- Only the label, PID, and process creation time go to the recorder over a local named pipe. The pipe allows only the current Windows user SID, rejects remote clients, checks the session, and limits messages to 4 KiB. Command arguments are never sent to the recorder.
- If the connection is lost after the command starts, the command keeps running and the launcher reports that the label was not accepted.
- The launcher assigns the label to the matching process instance; a process that exits before the recorder samples it will not receive the label. Build servers that already run outside the launched process tree are not attributed.

### Saving and reopening snapshots

At the interactive prompt, enter `save 5 15 Project build` to save a range or `recent Slowdown` to save up to the last 120 seconds. Use `--save` to save an entire recording without the interactive prompt.

```powershell
.\target\release\mnemis.exe 30 --save "Project build"
.\target\release\mnemis.exe list
.\target\release\mnemis.exe list "build"
.\target\release\mnemis.exe open ID --inspect
.\target\release\mnemis.exe delete ID "Project build"
```

Replace `ID` with the identifier from `list`. Opening a snapshot reads existing measurements without starting a recording. Times are in seconds from the start of the original recording. Deletion requires the exact title.

### Sharing a report

Open a saved snapshot and preview an export of the full snapshot or a selection. The JSON file excludes original process names, PIDs, absolute timestamps, paths, titles, notes, and personal labels. **Relative timing, process relationships, and resource usage can still reveal details about your work.** Review the preview before sharing.

Choose **View report** to open an external file in read-only mode without adding it to the local library. The CLI can also export or inspect a report. Use a new filename for each export.

### Incident card PNG

Open a saved snapshot or the synthetic built-in demo and choose **Image card**. Pick the selected range or whole snapshot, Landscape 1200×630 or Square 1080×1080, and light or dark. The preview is decoded from the exact PNG that will be saved. **Save PNG** opens a native Save As dialog for a new `.png` file; cancel, an existing file name and write errors leave the preview open for a retry. The desktop process accepts only a bounded PNG for the two card sizes, checks the signature, chunk CRC and allowed chunks (header, image data, end only), validates decoding, and writes it without replacing an existing file.

Executable names are hidden by default and omitted by the recorder in anonymous mode. Rows use local aliases Process 1 to Process 3. **Show executable names** affects this preview only, asks for confirmation before saving an identified PNG, and resets when the card closes or the source changes. Paths, control characters and bidi overrides are removed from names. PIDs, creation times, original dates, titles, notes, labels, paths, arguments and window titles never enter the card; only relative times and resource values do. Timing and resource patterns can still disclose activity. The built-in demo card is marked as a synthetic example; user snapshots are never used as demos.

```powershell
.\target\release\mnemis.exe export ID "mnemis-report.json"
.\target\release\mnemis.exe report "mnemis-report.json"
```

### Standalone report viewer

`viewer/dist/viewer.html` (built by `bun viewer/build.mjs`) is a single offline HTML file. It opens an anonymous report v1 file through a picker or drag and drop, validates it in a Web Worker against the same strict contract as the desktop viewer, and renders an interactive timeline, process inspection, gaps, marks, and coverage. It has no network requests, analytics, external scripts, or external fonts, and it never modifies the source file. Unknown versions, unknown or duplicate fields, cycles, overlapping intervals, data inside gaps, and oversized inputs are rejected with `REPORT_INVALID`, `REPORT_NEWER`, or `REPORT_TOO_LARGE`.

### Process Watch

Open **Watchlist** in the window or choose **Watchlist…** from the tray icon. Process Watch is a separate opt-in from machine-level Automatic captures, default off on fresh install and upgrade, requires recording consent, and keeps running in the tray with the window closed. Creating or enabling a rule does not start recording. Up to 20 rules are validated in Rust: title 1–64 characters; target is an exact executable basename (case-insensitive, no paths, wildcards or expressions and no publisher claim) or a current-session process instance keyed by PID and creation time; scope is each matching instance, aggregate matching instances, or matching roots plus verified descendants; condition is CPU percentage of the whole machine, private memory MiB, observed write MiB/s, or observed disappearance; numeric predicates are strictly greater than the threshold with duration 1–60 s, before 0–60 s (default 30), after 0–30 s (default 10), cooldown 5–1440 min (default 5) and an explicit notification option. The five presets (browser group 6144 MiB/15 s, game instance 85% CPU/10 s, build tree 4096 MiB/10 s, sustained writes 50 MiB/s/10 s, observed disappearance) are editable examples, disabled until you review and explicitly enable them.

Each rule shows its state and reason: paused, disabled, waiting for target, collecting, triggered, saving, saved, cooling down, insufficient data, suppressed, or inactive (session-bound instance rules need explicit rebinding after a recorder restart). Evaluation starts at the latest activation fence (consent, resume, global enable, rule enable/edit, or current uninterrupted segment). CPU and write streaks require valid adjacent pairs; private memory is a point reading starting the timer at the first high sample; group memory sums matching members at the same tick and interrupts on verified membership changes; nested tree matches are counted once. Disappearance requires a prior verified observation plus two adjacent complete scans without the original PID+creation-time key; unknown identities, incomplete scans, pauses, sleeps and gaps reset evidence; a reused PID is a separate instance; a target never observed never triggers. A rule emits once per episode and re-arms only after five uninterrupted seconds at or below the threshold; per-rule cooldown and shared automatic quotas then apply (6/hour with a 5-minute pause, 20 unkept captures, 128 MiB, 7 days). Machine-level automatic captures take priority on a same-tick conflict.

A triggered capture keeps one bounded pending context window (`before` and `after` seconds around detection, bounded by the fence and available history). Rules triggered at the same sample or during the open tail coalesce into one incident without extending the first deadline or gaining earlier context than a newer fence; shortened, coalesced, interrupted and truncated flags are shown. Watch snapshots have no legacy capture marker: local events store onset, last seen, first missing and detection offsets from the first visible frame in `watch_event` rows keyed by snapshot ID, committed in one transaction with the snapshot and automatic retention record. Reset and uninstall-with-data-removal clear this local state; `Keep` moves a watch capture to the manual quota. Older recordings and report v1 stay compatible; anonymous report export omits watch marks, rule details and names, and Incident Cards remain anonymous by default.

History and Saved show a distinct **Watch** marker with its relative detection time. **Jump to watch event** selects a bounded region near detection and exposes an explicit range for **What Changed?**. When comparing two snapshots, **From marker** uses the first watch marker as the local anchor if one exists. Optional local Windows notifications are off by default, use generic text (no process or rule names), and are sent only after the snapshot is durably saved; the Watchlist and tray remain the fallback status.

### Product website and demos

`site/dist/` (built by `bun site/build.mjs`) contains the offline product website with three interactive synthetic demos: a completed build with a temporary CPU spike, gradual private-memory growth with low available RAM, and missing data that prevents a reliable conclusion. The website has no analytics or external requests. Deployment is a separate decision and is not performed by the build.

## Installing on Windows x64

`Mnemis-<version>-x64-setup.exe` installs into `%LOCALAPPDATA%\Programs\Mnemis` without administrator rights, adds a Start Menu shortcut and an uninstall entry, and keeps user data in `%LOCALAPPDATA%\Mnemis` across upgrades. If the WebView2 Runtime is missing, the installer can run an offline `MicrosoftEdgeWebView2RuntimeInstallerX64.exe` placed next to it (or passed with `--webview2 PATH`), and otherwise explains that the tray recorder still works and gives the official download address. Payload files are verified with SHA-256 before and after extraction; a failed swap restores the previous installation. The uninstaller asks whether to keep or delete local user data. See [DISTRIBUTION.md](DISTRIBUTION.md) for the update and signing architecture and the release checklist.

### Reading the console table

- The header shows machine-wide CPU usage. The table covers the current Windows session and shows up to 15 rows ranked by CPU contribution. Use a filter to find other processes.
- CPU is a percentage of total machine capacity averaged over the observed time. The seconds column shows that duration. An asterisk means coverage below 80%. A dash means no data.
- **Δ MiB** measures the change in private memory over the last continuous segment. Read and write rates in MiB/s describe process I/O. These readings alone cannot establish a memory leak or disk latency.
- An arrow points to a parent observed alongside the child. **Disappeared** means the process was absent from a complete process list by the end of the interval. Its exact exit time is unknown.

## Building from source

Install stable x64 Rust with edition 2024 support, Windows build tools, and Bun. From the repository root, run `.\build.ps1`. The script checks TypeScript and builds the React frontend, Rust recorder, CLI, setup executable, and Tauri 2 viewer into `target\release`.

Frontend and extra artifacts:

```powershell
bun viewer/build.mjs
bun site/build.mjs
```

To package a portable build from a clean Git checkout on Windows x64 with the GNU toolchain, run `.\portable.ps1`. It bundles the executables, `WebView2Loader.dll`, and the quick start guide in a ZIP under `target`. It checks each file against its SHA-256 hash and prints the archive hash. An existing archive with the same name is left unchanged. To build and verify the Windows installer, run `.\installer\pack.ps1`, then exercise it with `.\installer\test-installer.ps1`.

Automated checks:

```powershell
. .\dev.ps1
.\build.ps1
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --manifest-path desktop/Cargo.toml --locked --all-targets -- -D warnings
cargo test --release --workspace --locked -- --test-threads=1
Push-Location web
bun test
$env:MNEMIS_DEMO_TEST = '1'
node tests/desktop.mjs
node tests/screens.mjs
Pop-Location
Push-Location viewer
bun test tests/strict.test.ts
node tests/viewer.mjs
Pop-Location
node site/tests/site.mjs
```

### Building without the viewer

The local GNU setup uses MinGW and Zig 0.17.1 to build bundled SQLite. It expects Zig at `.tools\zig\ziglang\zig.exe`. The local tools are excluded from the repository. For Rust MSVC, use a Developer PowerShell with the Windows linker and SDK resource compiler (rc.exe) available and skip the first line. To regenerate the checked-in Windows icons from brand/pulse-iris.svg, run node brand/icons.mjs with Edge and the web dependencies installed.

```powershell..\dev.ps1
cargo test --locked
cargo clippy --all-targets -- -D warnings
cargo build --release --locked
```

The optional desktop tests require an interactive Windows session, a full build, and WebView2. The tray test briefly registers an available shortcut, sends a test `WM_HOTKEY` message to its own window, and uses a temporary library.

```powershell
cargo test --release --locked --bin mnemis-recorder -- --include-ignored
```

## Reproducing the measurement experiment

```powershell.\experiment.ps1.\experiment.ps1 -Unlabelled
```

Each run takes about 151 seconds. Start with no unrelated `load.exe` processes running. The experiment launches several `load.exe` processes with different parents, uses up to two logical CPUs, allocates up to 32 MiB of test blocks, and writes a small temporary file. Wait for the run to finish.

Each run creates a directory under `runs`. Keep these files private because they contain PIDs and UTC timestamps in Windows FILETIME format.

| File | Contents |
| --- | --- |
| `truth.txt` | Reference events |
| `observed.txt` | Measurements for processes named `load.exe` |
| `bench.txt` | Recorder counters |
| `results.txt` | Comparison results |

The verifier builds the history before reading the reference events. The default run assigns test labels to root processes. The `-Unlabelled` run checks direct parent relationships without passing labels to the algorithm. Both modes use predefined intervals and process instances. They test measurement and relationship accuracy. Measuring how quickly a person can identify a slowdown requires a separate study.

[Measurements and load tests](MEASUREMENTS.md) · [Acceptance checklist and pilot log](MVP-ACCEPTANCE.md) · [Release notes](RELEASE-NOTES.md) · [Distribution and update architecture](DISTRIBUTION.md)
