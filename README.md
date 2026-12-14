# Mnemis

Mnemis is a local performance recorder for Windows x64. If your PC slows down, press **Ctrl+Alt+F8** once it responds again. Mnemis saves up to the last two minutes so you can inspect CPU, memory, and I/O activity even after a process has exited.

Mnemis runs without administrator privileges. The desktop interface is in Russian. The English instructions below include the original control labels where useful.

**Guides in Russian** · [Quick start for 0.2.0](START.md) · [Personal build acceptance checklist](MVP-ACCEPTANCE.md) · [Measurements and load tests](MEASUREMENTS.md)

## Getting started

1. Run `mnemis-recorder.exe` from the extracted archive or `target\release\mnemis-recorder.exe` after building from source. Keep `mnemis-ui.exe` and `WebView2Loader.dll` in the same folder. The desktop window requires the Microsoft Edge WebView2 Runtime.
2. Choose **Explore the demo** (Разобрать пример) to inspect one minute of synthetic data without recording. Find the process that disappeared, or select **Show answer** (Показать ответ). The demo is read-only. You can also view an external report before enabling recording.
3. Choose **Start recording** (Начать запись) when ready. Closing the window before granting consent exits the app. **After recording starts, closing the window leaves the recorder running in the system tray.**
4. After a slowdown, press **Ctrl+Alt+F8**. Open **Saved** (Сохранённое) to inspect the snapshot. A short session or a gap in the history can leave less than two minutes of data.

The recorder samples once per second and keeps up to 20 minutes in memory, subject to an estimated 32 MiB buffer limit. When older samples are evicted, the start of the available range moves forward. Short-lived processes may fall between samples. A rate requires at least two observations.

The recorder starts the viewer as a separate process and passes data through two inherited pipes. The app requires no external server. If the viewer is missing or crashes before consent, Windows asks whether to start in tray mode. The default answer is **No**. If WebView2 fails during recording, the tray menu still provides pause, save, and exit controls.

## Recording in the background

| Action | Result |
| --- | --- |
| Right-click the tray icon | Save a snapshot, open the latest one, or change the quick capture duration to 30, 60, or 120 seconds. |
| Double-click the icon or launch Mnemis again | Open the viewer or bring it to the foreground. A short summary is available if `mnemis-ui.exe` is missing. |
| Pause (Пауза) | Stop sampling and disable quick capture. Rate calculations start fresh when recording resumes. |
| Clear live history (Очистить живую историю) | Discard the in-memory history. Saved snapshots and snapshots waiting for a retry remain available. |
| Exit Mnemis (Выйти из Mnemis) | Stop the recorder. During a normal shutdown, it waits for pending saves to finish. |

In **Settings** (Настройки), change the shortcut to **Ctrl+Alt+F9** or **Ctrl+Alt+F10**, or disable it. The tray and viewer share the shortcut and capture duration. If another application has claimed the shortcut, use the tray menu.

Quick captures and selected intervals share a queue of up to three snapshots with an estimated combined limit of 16 MiB. A queued snapshot still needs to be written to disk. If a write fails, the queue stops while sampling continues. Retry from the viewer or tray, or skip the failed snapshot from the tray.

Settings also shows the buffer duration and estimated size, the recorder's latest private memory reading, the save queue, evicted samples, gaps, and sampling errors. If the recorder stops responding, the displayed readings may be stale.

### Startup and automatic captures

After consent, subsequent launches restore the last settings, including the paused state. Launch at Windows sign-in is off by default. You can enable it separately in Settings to start in the tray without opening the viewer. Disable it before moving the application.

Automatic captures are experimental and off by default. When enabled, they use the sustained-load thresholds described below. A capture includes up to 60 seconds before the episode, starting no earlier than when you opted in, and continues through detection. Automatic captures are limited to one every five minutes and six per hour. Manual saves have a separate quota.

## Exploring a recording

The **History** tab (История) opens with four charts covering the last minute. Choose 1, 5, or 20 minutes, or select **All history** (Вся история) to see the available buffer. Zoom with **Ctrl+mouse wheel** or the **+/−** buttons, then pan with the arrows or slider. Hover to inspect a sample, drag to select a range, or choose **Jump to CPU peak** (К пику CPU).

Selecting a range, process, filter, or tree view freezes the displayed data while the recorder continues sampling. **Back to recording** (К записи) restores live updates. The pause button in the header stops sampling itself. Opening the demo leaves the current recording state unchanged.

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

The **Sample table** (Таблица замеров) lists readings, extrema, and metric availability. Select a timestamp to highlight the corresponding interval.

### Processes and coverage

- **At a point** (В точке) lists only processes observed in the last sample of the selection. Memory comes from that sample. CPU and rates use two adjacent samples and remain blank across gaps. The process panel and summaries still cover the whole selection. Choose **Over the interval** (За период) to restore the usual table.
- Select a process to chart its CPU, private memory, working set, and read and write rates. The slider picks a sample, and the strip below the chart shows when the process was visible. **Show observation period** (Показать период наблюдения) narrows the selection to its first and last observations within the current interval. The panel lists up to 50 direct children.
- **Tree** (Дерево) shows relationships observed by the end of the selection. Collapse a branch using the arrow next to its parent. Searching by name or PID expands the path to matches. The count includes matches hidden in collapsed branches. Ancestors outside the interval have no readings. CPU contribution is shown per process.
- Sort processes or branches by CPU contribution over the whole interval, average CPU while observed, peak private memory, peak working set, or read or write rate. Sorting happens before pagination. A branch ranks by the largest matching value in that branch.
- **Data coverage** (Покрытие данных) shows the observed duration for CPU, sample counts for RAM and commit, and the number of adjacent sample pairs with available or incomplete I/O rates. I/O includes only processes in the current Windows session with accessible counters. An asterisk indicates partial coverage. Each process panel also shows peak working set, memory sample count, and separate observation times for CPU, reads, and writes.

### Interpreting observations

**What happened during the selection** (Что видно за выбранный период) presents up to three observations. Select one to highlight it on the chart. Gaps and coverage limits take priority. The current thresholds are experimental.

| Metric | Sustained condition |
| --- | --- |
| System CPU | At least 95% for 10 seconds |
| Commit | At least 95% of the commit limit for 15 seconds |
| Available RAM | Below both 5% of physical RAM and 1 GiB for 15 seconds |

A gap resets the timer. Mnemis skips comparisons of labeled runs when CPU coverage falls below 80%. Viewing these observations does not enable automatic captures.

### Labeling runs

Open a process row and choose **Label run** (Назвать запуск). Check the start time, PID, and descendant count for the selected period, then enter up to 64 characters. On a child process, expand **Process tree** (По дереву процессов) to inspect the PID chain. Search also matches labels.

**Run contribution** (Вклад запусков) groups processes under the nearest manually labeled ancestor, including the process itself. Labeling a nested run gives its branch a separate group. Removing the label restores the closest parent label. Distinct runs with identical names remain separate.

CPU contribution in percentage points is the time integral of observed CPU usage divided by the full selection duration. Gaps leave only the measured contribution. Peak group private memory is the largest sum observed in a single sample.

Live labels stay in recorder memory. Each snapshot receives its own copy when saved. You can edit or remove labels in a saved snapshot without changing the measurements. Each live history or snapshot supports up to 500 manual labels. The local library stores them in plain text.

## Snapshots and local data

**Save** (Сохранить) captures every process in the selected interval, regardless of the current filter. The desktop app and CLI share the **Saved** library. Search by title, note, or run label. Choose **Largest first** (Сначала крупные) to find large snapshots. In **Properties** (Свойства), rename a snapshot, add a local note of up to 2,000 characters, or enter its exact title to delete it.

Select two saved snapshots to compare them from their starts or capture markers. Mnemis aligns the timelines without stretching them. Choose process instances manually when comparing individual runs. The viewer hides differences if either side has less than 80% coverage for that metric.

| Location | Contents |
| --- | --- |
| `%LOCALAPPDATA%\Mnemis\recorder.v1` | Recording preferences and consent |
| `%LOCALAPPDATA%\Mnemis\history.sqlite3` | Process names, PIDs, start times, relationships, measurements, labels, and notes |

If settings cannot be read, recording will not start automatically. If a pause cannot be saved to disk, it lasts until exit. An unexpected shutdown loses unsaved history.

**The database is unencrypted. Keep it private.** It may contain counters from adjacent samples used for calculations at interval boundaries. These counters cannot be viewed as a separate interval. SHA-256 checksums help detect accidental corruption.

The manual library allows 512 MiB of snapshot data and warns at 80% usage. The storage indicator uses the total before filtering. The estimated in-memory limit per snapshot is 16 MiB. Choose a shorter interval if a snapshot is too large. Manual snapshots stay until you delete them.

Automatic snapshots have separate limits of 20 snapshots, 128 MiB, and seven days. Older automatic snapshots are removed as limits are reached. Choose **Keep** (Оставить) to move a snapshot into the manual quota if space permits.

To remove all snapshots and settings, let the save queue finish and choose **Reset Mnemis** (Сбросить Mnemis…) in Settings or the tray menu. The confirmation shows the snapshot count. If the list changes while you confirm, the reset is canceled. A successful reset closes the app and restores the consent prompt for the next launch. Deletion is logical. An empty database may remain, and physical erasure is not guaranteed.

## Command-line recording

The CLI records a separate session. Run `target\release\mnemis.exe`, reproduce the workload within 15 seconds, and wait for the table. For a longer session, run this from PowerShell in the repository root.

```powershell
.\target\release\mnemis.exe 60 --inspect
```

After recording, enter `5 15` to examine seconds 5 through 15. Use `5 15 chrome` to filter by name or `5 15 1234` to find a PID. Press **Enter** on an empty line to exit. By default, the recording stays in memory and disappears on exit.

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

Choose **View report** (Просмотреть отчёт…) to open an external file in read-only mode without adding it to the local library. The CLI can also export or inspect a report. Use a new filename for each export.

```powershell
.\target\release\mnemis.exe export ID "mnemis-report.json"
.\target\release\mnemis.exe report "mnemis-report.json"
```

### Reading the console table

- The header shows machine-wide CPU usage. The table covers the current Windows session and shows up to 15 rows ranked by CPU contribution. Use a filter to find other processes.
- CPU is a percentage of total machine capacity averaged over the observed time. The seconds column shows that duration. An asterisk means coverage below 80%. A dash means no data.
- **Δ MiB** measures the change in private memory over the last continuous segment. Read and write rates in MiB/s describe process I/O. These readings alone cannot establish a memory leak or disk latency.
- An arrow points to a parent observed alongside the child. **Disappeared** (Исчез) means the process was absent from a complete process list by the end of the interval. Its exact exit time is unknown.

## Building from source

Install stable x64 Rust with edition 2024 support, Windows build tools, and Bun. From the repository root, run `.\build.ps1`. The script checks TypeScript and builds the React frontend, Rust recorder, CLI, and Tauri 2 viewer into `target\release`.

To package a portable build from a clean Git checkout on Windows x64 with the GNU toolchain, run `.\portable.ps1`. It bundles the executables, `WebView2Loader.dll`, and the quick start guide in a ZIP under `target`. It checks each file against its SHA-256 hash and prints the archive hash. An existing archive with the same name is left unchanged.

### Building without the viewer

The local GNU setup uses MinGW and Zig 0.17.1 to build bundled SQLite. It expects Zig at `.tools\zig\ziglang\zig.exe`. The local tools are excluded from the repository. On a machine with Rust MSVC and the Windows linker configured, skip the first line.

```powershell
. .\dev.ps1
cargo test --locked
cargo clippy --all-targets -- -D warnings
cargo build --release --locked
```

The optional desktop tests require an interactive Windows session, a full build, and WebView2. The tray test briefly registers an available shortcut, sends a test `WM_HOTKEY` message to its own window, and uses a temporary library.

```powershell
cargo test --release --locked --bin mnemis-recorder -- --include-ignored
```

## Reproducing the measurement experiment

```powershell
.\experiment.ps1
.\experiment.ps1 -Unlabelled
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

[Measurements and load tests](MEASUREMENTS.md) · [M01–M12 acceptance checklist and pilot log](MVP-ACCEPTANCE.md)
