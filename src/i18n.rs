use std::{fs, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    En,
    Ru,
}
impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ru => "ru",
        }
    }
    pub fn locale(self) -> &'static str {
        match self {
            Self::En => "en-US",
            Self::Ru => "ru-RU",
        }
    }
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "en" => Some(Self::En),
            "ru" => Some(Self::Ru),
            _ => None,
        }
    }
    pub fn from_byte(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::En),
            1 => Some(Self::Ru),
            _ => None,
        }
    }
    pub fn byte(self) -> u8 {
        match self {
            Self::En => 0,
            Self::Ru => 1,
        }
    }
}
pub fn settings_language_in(dir: &Path) -> Language {
    let Ok(bytes) = fs::read(dir.join("recorder.v1")) else {
        return Language::En;
    };
    match bytes.as_slice() {
        [b'M', 2, _, _, _, _, _, lang] => Language::from_byte(*lang).unwrap_or_default(),
        _ => Language::En,
    }
}
pub fn current_language() -> Language {
    if let Ok(code) = std::env::var("MNEMIS_LANG")
        && let Some(language) = Language::from_code(&code)
    {
        return language;
    }
    let Some(root) = std::env::var_os("LOCALAPPDATA") else {
        return Language::En;
    };
    settings_language_in(Path::new(&root).join("Mnemis").as_path())
}
pub fn tr(lang: Language, key: &'static str) -> &'static str {
    match key {
        "tray.save_failed" => match lang {
            Language::En => "Save failed",
            Language::Ru => "Сохранение не удалось",
        },
        "tray.paused" => match lang {
            Language::En => "Paused",
            Language::Ru => "Пауза",
        },
        "tray.recording" => match lang {
            Language::En => "Recording",
            Language::Ru => "Запись",
        },
        "tray.via_menu" => match lang {
            Language::En => "via menu",
            Language::Ru => "через меню",
        },
        "tray.tip" => match lang {
            Language::En => "Mnemis · {state}\nLast {duration} s · {key}",
            Language::Ru => "Mnemis · {state}\nПоследние {duration} с · {key}",
        },
        "menu.open" => match lang {
            Language::En => "Open Mnemis",
            Language::Ru => "Открыть Mnemis",
        },
        "menu.watchlist" => match lang {
            Language::En => "Watchlist…",
            Language::Ru => "Наблюдение…",
        },
        "menu.save" => match lang {
            Language::En => "Save last {duration} s",
            Language::Ru => "Сохранить последние {duration} с",
        },
        "menu.retry" => match lang {
            Language::En => "Retry save",
            Language::Ru => "Повторить сохранение",
        },
        "menu.skip_retry" => match lang {
            Language::En => "Skip retry…",
            Language::Ru => "Пропустить повтор…",
        },
        "menu.last" => match lang {
            Language::En => "Open last snapshot",
            Language::Ru => "Открыть последний снимок",
        },
        "menu.resume" => match lang {
            Language::En => "Resume recording",
            Language::Ru => "Продолжить запись",
        },
        "menu.pause" => match lang {
            Language::En => "Pause recording",
            Language::Ru => "Приостановить запись",
        },
        "menu.clear" => match lang {
            Language::En => "Clear live history…",
            Language::Ru => "Очистить живую историю…",
        },
        "menu.reset" => match lang {
            Language::En => "Reset Mnemis…",
            Language::Ru => "Сбросить Mnemis…",
        },
        "menu.capture" => match lang {
            Language::En => "Capture {seconds} s",
            Language::Ru => "Захват {seconds} с",
        },
        "menu.no_shortcut" => match lang {
            Language::En => "No shortcut",
            Language::Ru => "Без сочетания",
        },
        "menu.exit" => match lang {
            Language::En => "Exit Mnemis",
            Language::Ru => "Выйти из Mnemis",
        },
        "shortcut.busy" => match lang {
            Language::En => {
                "Shortcut is in use. Choose another one in the menu or save from the tray."
            }
            Language::Ru => "Сочетание занято. Выберите другое в меню или сохраните из трея.",
        },
        "notify.saved_lag" => match lang {
            Language::En => {
                "Saved {duration:.1} s. From the last sample to the mark {lag:.1} s.{warning}"
            }
            Language::Ru => {
                "Сохранено {duration:.1} с. От последнего замера до метки {lag:.1} с.{warning}"
            }
        },
        "notify.watch_saved" => match lang {
            Language::En => "Watch capture saved",
            Language::Ru => "Снимок наблюдения сохранён",
        },
        "notify.library80" => match lang {
            Language::En => " The library is 80% full or more.",
            Language::Ru => " Библиотека заполнена на 80% или больше.",
        },
        "notify.save_failed" => match lang {
            Language::En => "Snapshot not saved. Retry from the menu. {error}",
            Language::Ru => "Снимок не сохранён. Повторите из меню. {error}",
        },
        "notify.saved_queue" => match lang {
            Language::En => "Saved {duration:.1} s. From the last sample to the mark {lag:.1} s.",
            Language::Ru => "Сохранено {duration:.1} с. От последнего замера до метки {lag:.1} с.",
        },
        "notify.duplicate" => match lang {
            Language::En => "Duplicate mark skipped.",
            Language::Ru => "Повторная метка пропущена.",
        },
        "notify.queued" => match lang {
            Language::En => "Snapshot queued for saving.",
            Language::Ru => "Снимок поставлен в очередь на сохранение.",
        },
        "notify.resume_first" => match lang {
            Language::En => "Resume recording first.",
            Language::Ru => "Сначала продолжите запись.",
        },
        "notify.retry_previous" => match lang {
            Language::En => "Retry the previous snapshot save from the menu.",
            Language::Ru => "Повторите сохранение предыдущего снимка из меню.",
        },
        "notify.cleared" => match lang {
            Language::En => "Live history cleared.",
            Language::Ru => "Живая история очищена.",
        },
        "notify.unexpected" => match lang {
            Language::En => {
                "The previous session ended unexpectedly. Live history is lost; saved snapshots are available."
            }
            Language::Ru => {
                "Предыдущий сеанс завершился аварийно. Живая история потеряна; сохранённые снимки доступны."
            }
        },
        "notify.started" => match lang {
            Language::En => "Recording started. Right-click the icon to open the menu.",
            Language::Ru => {
                "Запись началась. Нажмите правой кнопкой на значок, чтобы открыть меню."
            }
        },
        "notify.paused" => match lang {
            Language::En => "Recording is paused. Resume from the menu.",
            Language::Ru => "Запись на паузе. Продолжите из меню.",
        },
        "dialog.status" => match lang {
            Language::En => "{paused}   ·   {frames} samples in history\n\n{summary}",
            Language::Ru => "{paused}   ·   {frames} замеров в истории\n\n{summary}",
        },
        "dialog.no_snapshots" => match lang {
            Language::En => "No saved snapshots yet",
            Language::Ru => "Сохранённых снимков пока нет",
        },
        "dialog.last" => match lang {
            Language::En => "{title}   ·   {time}\n\n{summary}",
            Language::Ru => "{title}   ·   {time}\n\n{summary}",
        },
        "dialog.summary_head" => match lang {
            Language::En => {
                "Interval {a}–{b} s   ·   Gaps {gaps}\nSystem CPU {cpu}   ·   Data for {seconds:.1} s\n\nProcesses by CPU contribution"
            }
            Language::Ru => {
                "Интервал {a}–{b} с   ·   Пробелы {gaps}\nCPU системы {cpu}   ·   Данных на {seconds:.1} с\n\nПроцессы по вкладу CPU"
            }
        },
        "dialog.no_pairs" => match lang {
            Language::En => "\nNo two consecutive samples yet.",
            Language::Ru => "\nПока нет двух соседних замеров.",
        },
        "dialog.summary_footer" => match lang {
            Language::En => "\n\nPercentages are averaged over the observed time.",
            Language::Ru => "\n\nПроценты усреднены по наблюдаемому времени.",
        },
        "dialog.disappeared" => match lang {
            Language::En => "   ·   disappeared",
            Language::Ru => "   ·   завершился",
        },
        "dialog.clear" => match lang {
            Language::En => "Clear live history? Saved snapshots stay in the library.",
            Language::Ru => "Очистить живую историю? Сохранённые снимки останутся в библиотеке.",
        },
        "dialog.discard" => match lang {
            Language::En => "Skip the first failed snapshot and continue saving the rest?",
            Language::Ru => "Пропустить первый неудачный снимок и продолжить сохранение остальных?",
        },
        "dialog.quit_failed" => match lang {
            Language::En => "Saving stopped. Exit and lose all unsaved snapshots in the queue?",
            Language::Ru => {
                "Сохранение остановлено. Выйти и потерять все несохранённые снимки в очереди?"
            }
        },
        "dialog.quit_saving" => match lang {
            Language::En => "Saving is in progress. Exit after it finishes?",
            Language::Ru => "Идёт сохранение. Выйти после его завершения?",
        },
        "dialog.reset" => match lang {
            Language::En => {
                "Delete ALL snapshots ({count}), labels, notes, and Mnemis settings? Live history will be lost and the app will close. This cannot be undone. The next launch will ask for recording consent."
            }
            Language::Ru => {
                "Удалить ВСЕ снимки ({count}), метки, заметки и настройки Mnemis? Живая история будет потеряна, приложение закроется. Это нельзя отменить. При следующем запуске снова спросим согласие на запись."
            }
        },
        "dialog.reset_changed" => match lang {
            Language::En => "The library changed. Check the new snapshots and retry the reset.",
            Language::Ru => "Библиотека изменилась. Проверьте новые снимки и повторите сброс.",
        },
        "dialog.reset_read_error" => match lang {
            Language::En => "Could not read the snapshot list. Reset canceled.",
            Language::Ru => "Не удалось прочитать список снимков. Сброс отменён.",
        },
        "dialog.corrupt_settings" => match lang {
            Language::En => {
                "Mnemis could not read its settings. Recording stays off for this launch. Check the settings before enabling it again."
            }
            Language::Ru => {
                "Mnemis не смог прочитать настройки. Запись в этом запуске остаётся выключенной. Проверьте настройки, прежде чем включать её снова."
            }
        },
        "dialog.startup_foreign" => match lang {
            Language::En => {
                "Reset complete. A foreign or inaccessible Windows startup entry was left unchanged. Check the startup apps."
            }
            Language::Ru => {
                "Сброс завершён. Чужую или недоступную запись автозапуска Windows не трогали. Проверьте приложения автозапуска."
            }
        },
        "dialog.window_unavailable" => match lang {
            Language::En => {
                "The Mnemis window is unavailable. Check the build files and the WebView2 Runtime. You can work from the tray icon without the window. Close this prompt or choose «No» to exit without recording.\n\nMnemis records process names, PIDs, connections, CPU, memory, and I/O once a second. Up to 20 minutes of history stays in memory. Snapshots stay on this computer in %LOCALAPPDATA%\\Mnemis.\n\nCtrl+Alt+F8 saves the last 2 minutes. Right-click the tray icon to open the menu. Startup is off.\n\nStart recording on every manual launch?"
            }
            Language::Ru => {
                "Окно Mnemis недоступно. Проверьте файлы сборки и среду WebView2. Без окна можно работать через значок в трее. Закройте это окно или выберите «Нет», чтобы выйти без записи.\n\nMnemis раз в секунду записывает имена процессов, PID, связи, CPU, память и ввод-вывод. До 20 минут истории хранятся в памяти. Снимки остаются на этом компьютере в %LOCALAPPDATA%\\Mnemis.\n\nCtrl+Alt+F8 сохраняет последние 2 минуты. Правая кнопка на значке открывает меню. Автозапуск выключен.\n\nНачинать запись при каждом ручном запуске?"
            }
        },
        "window.failure" => match lang {
            Language::En => {
                "The Mnemis window is unavailable. Check the build files and the WebView2 Runtime. Pause, save, and exit are available from the tray."
            }
            Language::Ru => {
                "Окно Mnemis недоступно. Проверьте файлы сборки и среду WebView2. Пауза, сохранение и выход доступны из трея."
            }
        },
        "launcher.not_running" => match lang {
            Language::En => {
                "Recorder is not running. Start Mnemis or run the command directly without the launcher."
            }
            Language::Ru => {
                "Регистратор не запущен. Запустите Mnemis или выполните команду напрямую без лаунчера."
            }
        },
        "launcher.usage" => match lang {
            Language::En => "Usage: mnemis run --label \"Name\" -- command [arguments...]",
            Language::Ru => "Использование: mnemis run --label \"Имя\" -- команда [аргументы...]",
        },
        "launcher.label_invalid" => match lang {
            Language::En => "Label must contain 1 to 64 characters without control characters",
            Language::Ru => "Метка должна содержать от 1 до 64 символов без управляющих символов",
        },
        "launcher.accepted" => match lang {
            Language::En => "Mnemis · Label accepted: {label}{session}",
            Language::Ru => "Mnemis · Метка принята: {label}{session}",
        },
        "launcher.denied" => match lang {
            Language::En => "Mnemis · Label was not accepted: {reason}",
            Language::Ru => "Mnemis · Метка не принята: {reason}",
        },
        "launcher.lost" => match lang {
            Language::En => {
                "Mnemis · Lost connection to the recorder before the label was accepted. The command keeps running. {error}"
            }
            Language::Ru => {
                "Mnemis · Связь с регистратором потеряна до принятия метки. Команда продолжает работу. {error}"
            }
        },
        "launcher.no_creation" => match lang {
            Language::En => {
                "Mnemis · Label was not accepted: the process ended before its start time could be read. The command keeps running."
            }
            Language::Ru => {
                "Mnemis · Метка не принята: процесс завершился раньше, чем удалось прочитать время запуска. Команда продолжает работу."
            }
        },
        "cli.help" => match lang {
            Language::En => {
                "mnemis [seconds] [--inspect | --save TITLE]\nmnemis run --label \"Name\" -- command [arguments...]\nmnemis list [search]\nmnemis open ID [--inspect]\nmnemis delete ID TITLE\nmnemis export ID FILE.json [FROM TO]\nmnemis report FILE.json [INTERVAL_NUMBER]"
            }
            Language::Ru => {
                "mnemis [секунды] [--inspect | --save НАЗВАНИЕ]\nmnemis run --label \"Имя\" -- команда [аргументы...]\nmnemis list [поиск]\nmnemis open ID [--inspect]\nmnemis delete ID НАЗВАНИЕ\nmnemis export ID FILE.json [ОТ ДО]\nmnemis report FILE.json [НОМЕР_ИНТЕРВАЛА]"
            }
        },
        "cli.saved" => match lang {
            Language::En => "Saved  {id}  ·  {kib} KiB  ·  {title}",
            Language::Ru => "Сохранено  {id}  ·  {kib} КиБ  ·  {title}",
        },
        "cli.library80" => match lang {
            Language::En => "Library is at least 80% full. Limit 512 MiB.",
            Language::Ru => "Библиотека заполнена на 80% или больше. Лимит 512 МиБ.",
        },
        "cli.export_done" => match lang {
            Language::En => {
                "Local copy created without original names. Relative time, tree, and load are preserved."
            }
            Language::Ru => {
                "Локальная копия создана без исходных имён. Относительное время, дерево и нагрузка сохранены."
            }
        },
        "cli.no_matches" => match lang {
            Language::En => "No matching snapshots. To record, run mnemis 15 --save Measurement",
            Language::Ru => {
                "Подходящих снимков нет. Чтобы записать, выполните mnemis 15 --save Измерение"
            }
        },
        "cli.deleted" => match lang {
            Language::En => "Snapshot deleted",
            Language::Ru => "Снимок удалён",
        },
        "cli.list_label" => match lang {
            Language::En => "Snapshot",
            Language::Ru => "Снимок",
        },
        "cli.list_interval" => match lang {
            Language::En => "Interval",
            Language::Ru => "Интервал",
        },
        "cli.interval_prompt" => match lang {
            Language::En => "Enter the start and end in seconds",
            Language::Ru => "Введите начало и конец в секундах",
        },
        "cli.outside" => match lang {
            Language::En => "Interval outside the recording",
            Language::Ru => "Интервал вне записи",
        },
        "cli.save_range" => match lang {
            Language::En => {
                "Save a range  ·  save {first} {last} Title\nLast 120 s  ·  recent Title"
            }
            Language::Ru => {
                "Сохранить диапазон  ·  save {first} {last} Название\nПоследние 120 с  ·  recent Название"
            }
        },
        "cli.inspect_prompt" => match lang {
            Language::En => {
                "Start and end in seconds ({first}–{last}), optionally a name or PID. Enter to exit\n> "
            }
            Language::Ru => {
                "Начало и конец в секундах ({first}–{last}), можно имя или PID. Enter — выход\n> "
            }
        },
        "cli.report_missing" => match lang {
            Language::En => "Choose a .json file",
            Language::Ru => "Выберите файл .json",
        },
        "cli.record_header" => match lang {
            Language::En => {
                "Mnemis  /  Recording the current session for {seconds} s  /  1 sample per second  /  {mode}"
            }
            Language::Ru => {
                "Mnemis  /  Запись текущего сеанса {seconds} с  /  1 замер в секунду  /  {mode}"
            }
        },
        "cli.mode_in_memory" => match lang {
            Language::En => "In memory",
            Language::Ru => "В памяти",
        },
        "cli.mode_saving" => match lang {
            Language::En => "With saving",
            Language::Ru => "С сохранением",
        },
        "cli.show_missing" => match lang {
            Language::En => "Boundary missing from the history",
            Language::Ru => "Граница отсутствует в истории",
        },
        "cli.show_summary" => match lang {
            Language::En => {
                "\nSystem CPU {cpu}%  ·  Coverage {coverage}%  ·  Gaps over the recording {gaps}  ·  Clock jumps {jumps}  ·  Frames evicted {evicted}"
            }
            Language::Ru => {
                "\nCPU системы {cpu}%  ·  Покрытие {coverage}%  ·  Пробелы за запись {gaps}  ·  Скачки часов {jumps}  ·  Вытеснено кадров {evicted}"
            }
        },
        "cli.show_interval" => match lang {
            Language::En => {
                "{left}–{right} s  ·  Showing {shown} of {total} by CPU contribution  ·  * CPU coverage below 80%"
            }
            Language::Ru => {
                "{left}–{right} с  ·  Показано {shown} из {total} по вкладу CPU  ·  * покрытие CPU ниже 80%"
            }
        },
        "cli.show_columns" => match lang {
            Language::En => {
                "    PID   CPU %   sec CPU    Δ MiB    read/s   write/s   status     process ← parent"
            }
            Language::Ru => {
                "    PID   CPU %   сек CPU    Δ МиБ    чтение/с  запись/с   статус     процесс ← родитель"
            }
        },
        "cli.snapshot_open" => match lang {
            Language::En => "Snapshot {id}  ·  {a}–{b} s",
            Language::Ru => "Снимок {id}  ·  {a}–{b} с",
        },
        "visible" => match lang {
            Language::En => "visible",
            Language::Ru => "виден",
        },
        "disappeared" => match lang {
            Language::En => "disappeared",
            Language::Ru => "завершился",
        },
        "unknown" => match lang {
            Language::En => "unknown",
            Language::Ru => "неизвестно",
        },
        _ => key,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_language_reads_both_versions() {
        let dir =
            std::env::temp_dir().join(format!("mnemis-lang-{:x}", crate::win::uuid().unwrap()));
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(settings_language_in(&dir), Language::En);
        fs::write(dir.join("recorder.v1"), b"M\x01\0\x78\x08\x01").unwrap();
        assert_eq!(settings_language_in(&dir), Language::En);
        fs::write(dir.join("recorder.v1"), b"M\x02\0\x78\x08\x01\x00\x01").unwrap();
        assert_eq!(settings_language_in(&dir), Language::Ru);
        fs::write(dir.join("recorder.v1"), b"M\x02\0\x78\x08\x01\x00\x09").unwrap();
        assert_eq!(settings_language_in(&dir), Language::En);
        fs::remove_dir_all(dir).unwrap();
        assert_eq!(Language::from_code("ru"), Some(Language::Ru));
        assert_eq!(tr(Language::Ru, "menu.open"), "Открыть Mnemis");
        assert_eq!(tr(Language::En, "menu.open"), "Open Mnemis");
    }
}
