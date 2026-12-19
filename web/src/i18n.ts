export type Lang = "en" | "ru";
export const localeOf = (lang: Lang) => (lang === "ru" ? "ru-RU" : "en-US");
export const unit = (lang: Lang, value: string) =>
  lang === "ru"
    ? ({ s: "с", MiB: "МиБ", GiB: "ГиБ", KiB: "КиБ", pp: "п.п." }[value] ?? value)
    : value;
export function formatNumber(
  lang: Lang,
  v: number | null,
  digits = 1,
  fallback = "—",
) {
  return v == null
    ? fallback
    : v.toLocaleString(localeOf(lang), { maximumFractionDigits: digits });
}
export function memory(lang: Lang, n: number | null) {
  if (n == null) return "—";
  return n >= 2 ** 30
    ? formatNumber(lang, n / 2 ** 30, 2) + " " + unit(lang, "GiB")
    : formatNumber(lang, n / 2 ** 20, 1) + " " + unit(lang, "MiB");
}

const ru: Record<string, string> = {
  "CPU contribution": "Вклад CPU",
  "Average CPU": "Средний CPU",
  "Peak private memory": "Пик частной памяти",
  "Peak working set": "Пик рабочего набора",
  Read: "Чтение",
  Write: "Запись",
  "System CPU": "CPU системы",
  "Available memory": "Доступная память",
  "Committed memory": "Выделенная память",
  "I/O": "В/В",
  "Sample table · {n}": "Таблица замеров · {n}",
  "Minimum and maximum in the selection": "Минимум и максимум в выделении",
  Metric: "Метрика",
  "Min.": "Мин.",
  "Max.": "Макс.",
  Samples: "Замеры",
  "Values over time · rates refer to the previous pair of samples":
    "Значения по времени · скорости относятся к предыдущей паре замеров",
  Time: "Время",
  Gap: "Пробел",
  Earlier: "Раньше",
  Later: "Позже",
  "Start of the visible range": "Начало видимого диапазона",
  "Zoom out": "Уменьшить",
  "Zoom in": "Приблизить",
  "All history": "Вся история",
  "Which processes were running during the slowdown?":
    "Какие процессы работали во время замедления?",
  "Look at the last 20 minutes of computer activity. After a slowdown, press Ctrl + Alt + F8 once the computer responds again. Up to two minutes before the press are saved.":
    "Смотрите последние 20 минут работы компьютера. После замедления нажмите Ctrl + Alt + F8, когда компьютер снова начнёт отвечать. Сохраняются до двух минут до нажатия.",
  "What stays on the computer": "Что остаётся на компьютере",
  "Every second, Mnemis collects process names, PIDs, start times, parent relationships, CPU load, memory, and I/O counters. Live history is kept in memory for up to 20 minutes. It is cleared on exit.":
    "Раз в секунду Mnemis собирает имена процессов, PID, время запуска, связи с родителями, загрузку CPU, память и счётчики ввода-вывода. Живая история хранится в памяти до 20 минут. При выходе она очищается.",
  "Snapshots with titles, labels, and notes are stored locally in %LOCALAPPDATA%\\Mnemis until deleted. File contents and command arguments are not collected.":
    "Снимки с названиями, метками и заметками хранятся локально в %LOCALAPPDATA%\\Mnemis до удаления. Содержимое файлов и аргументы команд не собираются.",
  "Recording starts after consent and turns on at each manual launch, honoring the paused state. Autostart is off. Closing the window leaves the recorder in the tray.":
    "Запись начинается после согласия и включается при каждом ручном запуске с учётом паузы. Автозапуск выключен. Закрытие окна оставляет регистратор в трее.",
  "Start recording": "Начать запись",
  "Explore the demo": "Разобрать пример",
  "View report…": "Просмотреть отчёт…",
  "The demo runs without recording. To exit, close the window.":
    "Пример работает без записи. Чтобы выйти, закройте окно.",
  History: "История",
  Saved: "Сохранённое",
  Settings: "Настройки",
  "No connection": "Нет связи",
  Connecting: "Подключение",
  "No new samples": "Нет новых замеров",
  Paused: "Пауза",
  Recording: "Запись",
  "Demo · recording off": "Пример · запись выключена",
  "Resume recording": "Продолжить запись",
  Pause: "Пауза",
  "Resume recording to get data": "Продолжите запись, чтобы получить данные",
  "Waiting for the first samples…": "Ждём первые замеры…",
  "The shortcut is unavailable. Save from the tray or choose another combination.":
    "Сочетание недоступно. Сохраните из трея или выберите другое.",
  "No new samples for more than 3 seconds. ": "Нет новых замеров больше 3 секунд. ",
  "No CPU readings for three polls. ": "Нет показаний CPU три опроса подряд. ",
  "No memory readings for three polls. ": "Нет показаний памяти три опроса подряд. ",
  "The memory limit shortened the history to {n} s.":
    "Лимит памяти сократил историю до {n} с.",
  "The queue stopped ({n}). {failure}": "Очередь остановлена ({n}). {failure}",
  "Retry recording": "Повторить запись",
  "Saving · snapshots left in the queue {n}": "Сохранение · снимков в очереди {n}",
  "Live history": "Живая история",
  "History view": "Просмотр истории",
  "Recording paused": "Запись на паузе",
  "Latest data": "Последние данные",
  "Collecting data": "Сбор данных",
  "Export selection": "Экспорт выделения",
  "Whole snapshot": "Весь снимок",
  "Back to start": "К началу",
  "Back to recording": "К записи",
  Save: "Сохранить",
  "Which of the two runner.exe runs disappeared before the end of the recording?":
    "Какой из двух запусков runner.exe завершился до конца записи?",
  "«Build» disappeared between seconds 32 and 33. Its child worker.exe was running during the CPU peak. «Preview» remained visible.":
    "«Build» завершился между секундами 32 и 33. Его дочерний worker.exe работал во время пика CPU. «Preview» оставался видимым.",
  "Show answer": "Показать ответ",
  "System CPU peak": "Пик CPU системы",
  "busiest: {name} at {n}% average": "самый активный: {name}, в среднем {n}%",
  "No process readings in the selection": "В выделении нет показаний процессов",
  Average: "Среднее",
  Duration: "Длительность",
  Gaps: "Пробелы",
  Coverage: "Покрытие",
  no: "нет",
  Processes: "Процессы",
  "CPU average": "Средний CPU",
  "Gaps · {n}": "Пробелы · {n}",
  "Jump to CPU peak": "К пику CPU",
  "Whole interval": "Весь интервал",
  "Data coverage · {n} samples": "Покрытие данных · {n} замеров",
  " · Some limits apply": " · Есть ограничения",
  "Available RAM": "Доступная RAM",
  commit: "фиксация",
  "I/O · sample pairs": "В/В · пары замеров",
  "With incomplete data": "С неполными данными",
  "Incomplete process lists": "Неполные списки процессов",
  "Run could not be distinguished": "Запуск не удалось различить",
  "Session detection errors": "Ошибки определения сеанса",
  "History gaps": "Пробелы истории",
  "Memory is measured in individual frames. A rate requires two adjacent samples without a gap. CPU counts only the time that overlaps the selection. Errors are counted at every poll, so one process can be counted several times. A dash means no data.":
    "Память измеряется в отдельных кадрах. Для скорости нужны два соседних замера без пробела. CPU учитывает только время, пересекающееся с выделением. Ошибки считаются при каждом опросе, поэтому один процесс может учитываться несколько раз. Прочерк означает отсутствие данных.",
  "What happened during the selection": "Что произошло за выделение",
  "Show on the chart": "Показать на графике",
  "Run contribution over the whole interval · {n}":
    "Вклад запусков за весь интервал · {n}",
  Run: "Запуск",
  "CPU, pp": "CPU, п.п.",
  "Coverage from": "Покрытие от",
  "Peak private": "Пик частной",
  Unlabeled: "Без метки",
  "CPU contribution is calculated from the available samples over the whole interval. Coverage is shown for the member with the least observed time. Below 80% coverage the comparison is unreliable. * The membership changed. † Only part of the data is available. The search below affects only process rows.":
    "Вклад CPU считается по доступным замерам за весь интервал. Покрытие показано для участника с наименьшим наблюдаемым временем. При покрытии ниже 80% сравнение ненадёжно. * Состав группы менялся. † Доступна только часть данных. Поиск ниже влияет только на строки процессов.",
  "Processes found": "Найдено процессов",
  "Over the interval": "За период",
  "At a point": "В точке",
  List: "Список",
  Tree: "Дерево",
  "Sort processes by descending value": "Сортировать процессы по убыванию значения",
  "Name, PID, or label": "Имя, PID или метка",
  "At a point · {time}. The table shows the last sample of the selection. The panel and summaries cover the whole interval.":
    "В точке · {time}. Таблица показывает последний замер выделения. Панель и сводки относятся ко всему интервалу.",
  Process: "Процесс",
  "CPU avg.": "CPU ср.",
  "Peak WS": "Пик WS",
  "Working set": "Рабочий набор",
  Private: "Частная",
  "Start UTC": "Запуск UTC",
  "Visible, s": "Видно, с",
  State: "Состояние",
  "No matching processes": "Подходящих процессов нет",
  "Only instances observed at the selected point are shown.":
    "Показаны только экземпляры, наблюдавшиеся в выбранной точке.",
  "Branches are ordered by the largest value inside the branch. Parents outside the selection are shown in gray.":
    "Ветви упорядочены по наибольшему значению внутри ветви. Родители вне выделения показаны серым.",
  "Descending · {order}. Rows without a value are shown last.":
    "По убыванию · {order}. Строки без значения показаны в конце.",
  "* I/O is calculated from the available processes.":
    "* В/В считается по доступным процессам.",
  "Compare · {n}/2": "Сравнить · {n}/2",
  "{count} snapshots · {used} of 512 MiB": "{count} снимков · {used} из 512 МиБ",
  "Library sort": "Сортировка библиотеки",
  "Newest first": "Сначала новые",
  "Largest first": "Сначала крупные",
  "Title, label, note": "Название, метка, заметка",
  "Nothing found": "Ничего не найдено",
  "Save an interval in History or from the tray menu":
    "Сохраните интервал в истории или из меню трея",
  Keep: "Оставить",
  Properties: "Свойства",
  "Comparison A and B": "Сравнение A и B",
  Alignment: "Привязка",
  "From start": "От начала",
  "From marker": "От метки",
  "Common interval": "Общий интервал",
  Close: "Закрыть",
  "The logical CPU count or RAM size changed. Account for the difference in resources.":
    "Изменилось число логических CPU или объём RAM. Учтите разницу ресурсов.",
  "No common part. Change the alignment or choose other snapshots.":
    "Общей части нет. Измените привязку или выберите другие снимки.",
  "Common interval on the full scale": "Общий интервал на полной шкале",
  "System CPU, 0 to 100 percent": "CPU системы, от 0 до 100 процентов",
  "Choose a process manually": "Выберите процесс вручную",
  "Cursor · {t} s": "Курсор · {t} с",
  "Start · {t} s": "Начало · {t} с",
  "End · {t} s": "Конец · {t} с",
  "Coverage below 80%": "Покрытие ниже 80%",
  "The common interval is shown without stretching. I/O counts only known counters. To compare processes, choose both runs manually.":
    "Общий интервал показан без растяжения. В/В учитывает только известные счётчики. Чтобы сравнить процессы, выберите оба запуска вручную.",
  Observed: "Наблюдаемое время",
  "Lowest available RAM": "Минимум доступной RAM",
  "Peak commit": "Пик commit",
  "Known I/O": "Известное В/В",
  "CPU of the selected process": "CPU выбранного процесса",
  "Launch at Windows sign-in": "Запуск при входе в Windows",
  "In the tray without a window": "В трее без окна",
  "Autostart is unavailable. Check whether another copy of Mnemis has it enabled.":
    "Автозапуск недоступен. Проверьте, не включён ли он у другой копии Mnemis.",
  "Keeps the paused state. Disable autostart before moving the application. Windows can also disable it separately in Task Manager.":
    "Сохраняет состояние паузы. Отключите автозапуск перед переносом приложения. Windows также может отключить его отдельно в диспетчере задач.",
  "Automatic captures · experiment": "Автоматические снимки · эксперимент",
  Enable: "Включить",
  "Captures up to 60 seconds before the episode, starting no earlier than when you enabled it, plus the episode itself. CPU ≥ 95% for 10 s, available RAM below 5% and 1 GiB for 15 s, or commit ≥ 95% for 15 s. Up to 6 snapshots per hour with a five-minute pause. Older automatic snapshots are removed when 20 records, 128 MiB, or seven days are reached. Choose «Keep» in the library to move one to the manual quota.":
    "Сохраняет до 60 секунд до эпизода, но не раньше момента включения, и сам эпизод. CPU ≥ 95% в течение 10 с, доступная RAM ниже 5% и 1 ГиБ в течение 15 с или commit ≥ 95% в течение 15 с. До 6 снимков в час с пятиминутной паузой. Старые автоматические снимки удаляются при достижении 20 записей, 128 МиБ или семи суток. Нажмите «Оставить» в библиотеке, чтобы перевести снимок в ручную квоту.",
  "This session · saved {saved} · queued {pending} · skipped {suppressed}":
    "Этот сеанс · сохранено {saved} · в очереди {pending} · пропущено {suppressed}",
  "Active · {active} · ": "Активно · {active} · ",
  "Quick capture duration": "Длительность быстрого захвата",
  "{n} seconds": "{n} секунд",
  Shortcut: "Сочетание клавиш",
  Disabled: "Выключено",
  "Sampling rate": "Частота замеров",
  "Once per second": "Раз в секунду",
  "History in memory": "История в памяти",
  "Up to 20 minutes": "До 20 минут",
  "Snapshot storage location": "Расположение снимков",
  "Delete history, snapshots, labels, notes, and settings":
    "Удалить историю, снимки, метки, заметки и настройки",
  "Reset Mnemis…": "Сбросить Mnemis…",
  "Mnemis diagnostics · {version}": "Диагностика Mnemis · {version}",
  "History depth": "Глубина истории",
  "Buffer, estimate": "Буфер, оценка",
  "Recorder private memory": "Частная память регистратора",
  "Snapshot queue": "Очередь снимков",
  "Evicted frames": "Вытеснено кадров",
  "Gaps since the start of history": "Пробелы с начала истории",
  "Clock jumps": "Скачки часов",
  "Unidentified rows in the buffer": "Неопознанные строки в буфере",
  "Incomplete polls in the buffer": "Неполные опросы в буфере",
  "Memory readings refer to the last sample. The window and WebView2 are not included. To clear the buffer, choose «Clear live history» in the tray.":
    "Показания памяти относятся к последнему замеру. Окно и WebView2 не учитываются. Чтобы очистить буфер, выберите «Очистить живую историю» в трее.",
  "Closing the window leaves the recorder in the tray. To stop it, choose «Exit Mnemis» from the icon menu.":
    "Закрытие окна оставляет регистратор в трее. Чтобы остановить его, выберите «Выйти из Mnemis» в меню значка.",
  Appearance: "Оформление",
  Theme: "Тема",
  Light: "Светлая",
  Dark: "Тёмная",
  System: "Системная",
  Language: "Язык",
  English: "Английский",
  Русский: "Русский язык",
  Back: "Назад",
  Next: "Далее",
  "Snapshot properties": "Свойства снимка",
  "Delete snapshot?": "Удалить снимок?",
  "Measurements, labels, and the note will be deleted from the library. Enter the exact snapshot title to confirm.":
    "Замеры, метки и заметка будут удалены из библиотеки. Введите точное название снимка для подтверждения.",
  "Delete confirmation": "Подтверждение удаления",
  Title: "Название",
  "Local note": "Локальная заметка",
  Cancel: "Отмена",
  "Delete…": "Удалить…",
  "Delete snapshot": "Удалить снимок",
  "External report": "Внешний отчёт",
  "Export preview": "Предпросмотр экспорта",
  "Save JSON…": "Сохранить JSON…",
  "Open another…": "Открыть другой…",
  "The file was saved on this computer.": "Файл сохранён на этом компьютере.",
  "Names, PIDs, paths, absolute times, titles, notes, and personal labels are excluded. Relative timing, the process tree, and resource values can still reveal details about the computer.":
    "Имена, PID, пути, абсолютное время, названия, заметки и личные метки исключены. Относительное время, дерево процессов и значения ресурсов всё ещё могут раскрывать особенности компьютера.",
  "Read-only. Nothing was added to the library. Process numbers apply only inside the file.":
    "Только чтение. В библиотеку ничего не добавлено. Номера процессов действуют только внутри файла.",
  "{duration} · processes {processes} · intervals {intervals} · gaps {gaps}":
    "{duration} · процессов {processes} · интервалов {intervals} · пробелов {gaps}",
  "CPU over time, 0 to 100 percent": "CPU по времени, от 0 до 100 процентов",
  "Interval {n}": "Интервал {n}",
  "Markers and gaps": "Метки и пробелы",
  "Private, MiB": "Частная, МиБ",
  "WS, MiB": "WS, МиБ",
  "Read, KiB": "Чтение, КиБ",
  "Write, KiB": "Запись, КиБ",
  Parent: "Родитель",
  Root: "Корень",
  Unknown: "Неизвестно",
  "{rows} rows · page {page}": "{rows} строк · страница {page}",
  "Process {id}": "Процесс {id}",
  "Close panel": "Закрыть панель",
  "Loading chart…": "Загрузка графика…",
  "Named manually": "Названо вручную",
  "Process tree": "Дерево процессов",
  "Demo · read-only": "Пример · только чтение",
  "Run label": "Метка запуска",
  "For example, project build": "Например, сборка проекта",
  "Descendants over the interval: {n}. A shared terminal or IDE can merge different tasks. Nested labels are kept.":
    "Потомков за период: {n}. Общий терминал или IDE может объединять разные задачи. Вложенные метки сохраняются.",
  "Changes stay in this snapshot.": "Изменения остаются в этом снимке.",
  "The label applies to the live history and is copied into new snapshots.":
    "Метка применяется к живой истории и копируется в новые снимки.",
  "Save label": "Сохранить метку",
  "Change label": "Изменить метку",
  "Label run": "Назвать запуск",
  "Remove label": "Снять метку",
  "Started (UTC)": "Запуск (UTC)",
  "Samples from the interval start": "Замеры от начала интервала",
  "Memory samples": "Замеры памяти",
  "Read coverage": "Покрытие чтения",
  "Write coverage": "Покрытие записи",
  "CPU coverage": "Покрытие CPU",
  "Recorded rate": "Записанная скорость",
  "Process details": "Детали процесса",
  "Private memory, MiB": "Частная память, МиБ",
  "Working set, MiB": "Рабочий набор, МиБ",
  "Read, MiB/s": "Чтение, МиБ/с",
  "Write, MiB/s": "Запись, МиБ/с",
  "CPU, percent": "CPU, проценты",
  "Select a metric": "Выберите метрику",
  "Metadata list": "Метка, заметка",
  "By process tree": "По дереву процессов",
  "Open the label form": "Открыть форму метки",
  "Close process panel": "Закрыть панель процесса",
  "Unsaved history may be lost.": "Несохранённая история может быть потеряна.",
  "Last reply at {time}.": "Последний ответ в {time}.",
  "Recorder is not responding. Data may be stale. Wait for a reply or reopen the window from the tray.":
    "Регистратор не отвечает. Данные могут устареть. Дождитесь ответа или откройте окно заново из трея.",
  "Recorder connection unavailable": "Связь с регистратором недоступна",
  "The session changed. Open the window again.":
    "Сеанс изменился. Откройте окно заново.",
  "Lost connection to the recorder. Start it again.":
    "Связь с регистратором потеряна. Запустите его заново.",
  "Recorder is not responding": "Регистратор не отвечает",
  "Recorder window is closed": "Окно регистратора закрыто",
  "The window is closed. Reopen it from the tray.":
    "Окно закрыто. Откройте его заново из трея.",
  "The interval changed. Refresh the history.":
    "Интервал изменился. Обновите историю.",
  "Refresh the history": "Обновить историю",
  "Refresh": "Обновить",
  "The shortcut is unavailable. Save from the tray or choose another combination.Settings":
    "Сочетание недоступно. Сохраните из трея или выберите другое.Настройки",
  "Expand one of the branches before collapsing the next":
    "Сначала разверните одну из ветвей, прежде чем свернуть следующую",
  "Snapshot queued": "Снимок в очереди",
  "Open Mnemis": "Открыть Mnemis",
  "The app is shutting down": "Приложение завершает работу",
  "Finish the save queue first": "Сначала дождитесь очереди сохранения",
  "Retry the failed snapshot save first": "Сначала повторите сохранение неудачного снимка",
  "A save is already in progress": "Сохранение уже идёт",
  "No snapshot to retry": "Нет снимка для повтора",
  CPU: "CPU",
  "Recording gaps · {n}": "Пробелы записи · {n}",
  "Between adjacent samples {s} s. What happened inside is unknown.":
    "Между соседними замерами {s} с. Что было внутри — неизвестно.",
  "Not enough CPU data to compare": "Недостаточно данных CPU для сравнения",
  "CPU coverage · {n}%": "Покрытие CPU · {n}%",
  "CPU coverage · {n}%. Choose a range without gaps.": "Покрытие CPU · {n}%. Выберите диапазон без пробелов.",
  "CPU coverage · {n}. Choose a range without gaps.":
    "Покрытие CPU · {n}%. Выберите диапазон без пробелов.",
  "{title} · {n} s": "{title} · {n} с",
  "CPU contribution among labeled runs · {n} pp":
    "Вклад CPU среди названных запусков · {n} п.п.",
  "{who}. The measured contribution does not prove the cause of the slowdown.":
    "{who}. Измеренный вклад не доказывает причину замедления.",
  "The same CPU contribution in {n} runs":
    "Одинаковый вклад CPU в {n} запусках",
  "By {n} pp each. See the contribution table for details.":
    "По {n} п.п. у каждого. Подробности — в таблице вклада.",
  "Peak CPU load · {n}%": "Пик CPU · {n}%",
  "The peak covers the whole machine. Network, driver, and GPU latency are not measured here.":
    "Пик относится ко всей машине. Задержки сети, драйверов и GPU здесь не измеряются.",
  "Lowest available RAM · {n} MiB": "Минимум доступной RAM · {n} МиБ",
  "A single sample cannot establish the cause of the memory change.":
    "Один замер не позволяет установить причину изменения памяти.",
  interrupted: "прерван",
  kept: "оставлен",
  samples: "замеров",
  "Private memory": "Частная память",
  "Process was not observed": "Процесс не наблюдался",
  "Memory unavailable": "Память недоступна",
  "No comparable counter pair": "Нет сравнимой пары счётчиков",
  "Process is visible": "Процесс виден",
  "the strip below shows visibility": "полоса ниже показывает видимость",
  "Show observation period": "Показать период наблюдения",
  "Direct children · {n}": "Прямые потомки · {n}",
  "The first 50. The rest are available in the tree.":
    "Первые 50. Остальные доступны в дереве.",
  available: "доступно",
  "CPU at or above 95%": "CPU не ниже 95%",
  "Available RAM below 5% and 1 GiB": "Доступная RAM ниже 5% и 1 ГиБ",
  "Committed at least 95% of the commit limit":
    "Commit не ниже 95% лимита",
  "Whole-machine load. The tree covers only the processes available in the session.":
    "Нагрузка всей машины. Дерево охватывает только процессы, доступные в сеансе.",
  "Process private memory and used physical memory are measured differently.":
    "Частная память процесса и занятая физическая память измеряются по-разному.",
  "The limit includes physical memory and the page file.":
    "Лимит включает физическую память и файл подкачки.",
  "Nearest processes": "Ближайшие процессы",
  "not observed at the selected time": "не наблюдался в выбранное время",
  "Label must contain 1 to 64 characters without control characters":
    "Метка должна содержать от 1 до 64 символов без управляющих символов",
  "Title must contain 1 to 120 characters without control characters":
    "Название должно содержать от 1 до 120 символов без управляющих символов",
  "Note must contain up to 2,000 characters without control characters":
    "Заметка должна быть до 2000 символов без управляющих символов",
  "Automatic snapshot limit": "Лимит автоматических снимков",
  "Library limit reached. Saved snapshots left in place":
    "Достигнут лимит библиотеки. Сохранённые снимки не тронуты",
  "Not enough space for the snapshot and journal":
    "Недостаточно места для снимка и журнала",
  "No room in the manual library": "Нет места в ручной библиотеке",
  "Snapshot changed or deleted. Refresh the list":
    "Снимок изменён или удалён. Обновите список",
  "Snapshot not found or unavailable": "Снимок не найден или недоступен",
  "Snapshot integrity check failed": "Проверка целостности снимка не прошла",
  "Unsupported library version. Data unchanged":
    "Неподдерживаемая версия библиотеки. Данные не изменены",
  "Choose a .json file": "Выберите файл .json",
  "Failed to open the report": "Не удалось открыть отчёт",
  "Failed to create the report. Choose a new file name":
    "Не удалось создать отчёт. Выберите новое имя файла",
  "Failed to write the report": "Не удалось записать отчёт",
  "An external report is read-only": "Внешний отчёт доступен только для чтения",
  "Create a new preview for the next export":
    "Создайте новый предпросмотр для следующего экспорта",
  "Open a report first": "Сначала откройте отчёт",
  "Open a saved snapshot": "Откройте сохранённый снимок",
  "Refresh the snapshot": "Обновите снимок",
  "The demo is view-only": "Пример доступен только для просмотра",
  "This snapshot is already saved": "Этот снимок уже сохранён",
  "Invalid bounds": "Неверные границы",
  "Invalid interval": "Неверный интервал",
  "Invalid key": "Неверное сочетание",
  "Invalid language": "Неверный язык",
  "Unknown command": "Неизвестная команда",
  "Recorder is busy": "Регистратор занят",
  "Enter the snapshot title": "Введите название снимка",
  "Start recording first for this operation":
    "Сначала начните запись для этой операции",
  "Saved · {reason}": "Сохранено · {reason}",
  "Suppressed by limit": "Подавлено лимитом",
  "Automatic snapshot write error": "Ошибка записи автоматического снимка",
  "Not enough room in the automatic snapshot buffer":
    "Недостаточно места в буфере автоматических снимков",
  "UPDATED": "Обновлено",
  "Sample on the chart. Arrows move the cursor, Shift extends the selection, Enter selects the interval":
    "Замер на графике. Стрелки двигают курсор, Shift расширяет выделение, Enter выбирает интервал",
  "Process metric": "Метрика процесса",
  "Process sample": "Замер процесса",
  "The snapshot changed. Reopen the card to refresh.":
    "Снимок изменился. Откройте карточку заново.",
  "Save the selection first to export an image card.":
    "Сначала сохраните выделение в библиотеку, чтобы экспортировать карточку.",
  "Choose a range with at least two samples.":
    "Выберите диапазон как минимум из двух выборок.",
  "No samples fall inside this range.": "В этот диапазон не попали выборки.",
  "Incident card": "Карточка инцидента",
  "Selected range": "Выделенный диапазон",
  "Peak sampled CPU: {cpu}. Lowest available RAM: {ram}. Peak observed read + write I/O: {io}.":
    "Пик CPU: {cpu}. Минимум доступной RAM: {ram}. Пик наблюдаемого чтения и записи: {io}.",
  partial: "частично",
  "Executable names are hidden": "Имена исполняемых файлов скрыты",
  "Executable names are shown in this preview only":
    "Имена исполняемых файлов видны только в этом предпросмотре",
  "Coverage warning: some readings are incomplete.":
    "Предупреждение о покрытии: часть данных неполная.",
  "The PNG could not be validated. Try again.":
    "Не удалось проверить PNG. Попробуйте еще раз.",
  "Could not write the PNG file. Choose a new file name or free space.":
    "Не удалось записать PNG. Выберите новое имя или освободите место.",
  "Could not open the file dialog. Try again.":
    "Не удалось открыть диалог файла. Попробуйте еще раз.",
  "Could not save the PNG.": "Не удалось сохранить PNG.",
  "Preview the exact PNG before saving it locally.":
    "Проверьте точный PNG перед локальным сохранением.",
  Range: "Диапазон",
  Selection: "Выделение",
  Format: "Формат",
  Landscape: "Альбом",
  Square: "Квадрат",
  Palette: "Палитра",
  "Show executable names": "Показать имена исполняемых файлов",
  "Names may reveal private activity and apply to this preview only. They are hidden again when the card closes.":
    "Имена могут раскрыть частную активность. Они действуют только для этого предпросмотра и снова скрываются при закрытии карточки.",
  "Incident card preview": "Предпросмотр карточки инцидента",
  "Rendering preview…": "Рендеринг предпросмотра…",
  "What the card shows": "Что показывает карточка",
  "Loading card…": "Загрузка карточки…",
  "Timing and resource patterns can still disclose activity even without names.":
    "Даже без имен время работы и характер нагрузки могут раскрыть активность.",
  "Save identified PNG": "Сохранить PNG с именами",
  "Executable names will be visible in the saved image. This may reveal private activity. Continue?":
    "В сохраненном изображении будут видны имена исполняемых файлов. Это может раскрыть частную активность. Продолжить?",
  "The PNG was saved on this computer.": "PNG сохранен на этом компьютере.",
  "Identified preview · names visible": "Предпросмотр с именами · имена видны",
  "Anonymous preview · names hidden": "Анонимный предпросмотр · имена скрыты",
  "Saving…": "Сохранение…",
  "Save PNG": "Сохранить PNG",
  "Peak CPU": "Пик CPU",
  "Single sample": "Одна выборка",
  "System CPU · 0 to 100%": "CPU системы · от 0 до 100%",
  "Peak CPU interval": "Интервал пика CPU",
  "Peak sampled CPU": "Пик CPU по выборкам",
  "Peak observed I/O · read + write": "Пик наблюдаемого ввода-вывода · чтение и запись",
  "the selected range": "выделенном диапазоне",
  "the whole snapshot": "снимке целиком",
  "Single sample in {scope}: available RAM {ram}; CPU and I/O need two samples.":
    "Одна выборка в {scope}: доступно RAM {ram}; для CPU и ввода-вывода нужно две выборки.",
  "Observed in {scope}: system CPU peaked at {cpu}, available RAM reached {ram}, and observed process read + write I/O peaked at {io}.":
    "Наблюдение в {scope}: CPU системы достиг {cpu}, доступная RAM опустилась до {ram}, суммарный наблюдаемый ввод-вывод процессов достиг {io}.",
  "Top processes by observed CPU contribution":
    "Главные процессы по наблюдаемому вкладу CPU",
  "Observed processes · ranking incomplete":
    "Наблюдаемые процессы · неполное ранжирование",
  "No process CPU pairs in this range": "В диапазоне нет пар CPU процессов",
  "Process ranking omitted: incomplete process enumeration":
    "Ранжирование процессов не показано: неполный перечень процессов",
  "Process ranking omitted: low CPU coverage":
    "Ранжирование процессов не показано: низкое покрытие CPU",
  "No process readings in this range": "В диапазоне нет данных процессов",
  "coverage is incomplete": "покрытие неполное",
  "gaps are shown": "показаны пропуски",
  "some process rows are partial": "часть строк процессов неполная",
  "Coverage warning: {parts}.": "Предупреждение о покрытии: {parts}.",
  "Image card": "Карточка инцидента",
  "Saving the selection. Open it from Saved to export an image card.":
    "Сохранение выделения. Откройте его в «Сохраненном», чтобы экспортировать карточку.",
  "Synthetic example": "Синтетический пример",
  "Weighted mean system CPU": "Средневзвешенный CPU системы",
  "Minimum available RAM": "Минимум доступной RAM",
  "Peak observed process count": "Пик наблюдаемого числа процессов",
  "Observed read rate": "Наблюдаемая скорость чтения",
  "Observed write rate": "Наблюдаемая скорость записи",
  "What changed?": "Что изменилось?",
  "CPU contribution changed by {delta} pp": "Вклад CPU изменился на {delta} п.п.",
  "Private memory peak changed by {delta} MiB":
    "Пик частной памяти изменился на {delta} МиБ",
  "Observed read rate changed by {delta} MiB/s":
    "Наблюдаемая скорость чтения изменилась на {delta} МиБ/с",
  "Observed write rate changed by {delta} MiB/s":
    "Наблюдаемая скорость записи изменилась на {delta} МиБ/с",
  "{n} instances first seen during the interval":
    "{n} экземпляров впервые замечены за интервал",
  "{n} instances no longer observed during the interval":
    "{n} экземпляров больше не наблюдаются за интервал",
  "Before {a} {unit} · During {b} {unit} · Coverage {ca}% / {cb}%":
    "До {a} {unit} · Во время {b} {unit} · Покрытие {ca}% / {cb}%",
  "Observed between consecutive complete scans in the During window. No cause is implied.":
    "Наблюдение между соседними полными сканами в окне «Во время». Причина не утверждается.",
  "System CPU changed by {delta} pp between Before and During":
    "CPU системы изменился на {delta} п.п. между «До» и «Во время»",
  "Available RAM decreased by {n} MiB between Before and During":
    "Доступная RAM снизилась на {n} МиБ между «До» и «Во время»",
  "No large measured changes": "Крупных измеренных изменений нет",
  "Insufficient data": "Недостаточно данных",
  "CPU returned within 5 percentage points of baseline: {c}% averaged from {start} to {end} ({a}% before)":
    "CPU вернулся в пределах 5 п.п. от базового уровня: {c}% в среднем с {start} до {end} (до — {a}%)",
  "After the interval, observed CPU averaged {c}% from {start} to {end}":
    "После интервала наблюдаемый CPU в среднем составил {c}% с {start} до {end}",
  "Coverage below 80% · comparison suppressed":
    "Покрытие ниже 80% · сравнение скрыто",
  "No comparable data": "Нет сопоставимых данных",
  "The snapshot changed. Reopen the comparison to refresh.":
    "Снимок изменился. Откройте сравнение заново.",
  "Save the selection first to compare what changed.":
    "Сначала сохраните выделение, чтобы сравнить изменения.",
  "new instance": "новый экземпляр",
  "Synthetic demo": "Синтетическое демо",
  "Comparing windows…": "Сравнение окон…",
  "A single point has no duration. Drag across a range of at least 3 seconds, or use Shift with the arrow keys on the chart, then choose What changed? again.":
    "У одной точки нет длительности. Выделите диапазон не короче 3 секунд мышью или Shift со стрелками на графике и снова выберите «Что изменилось?».",
  "Only {available} of history exists before this range, but the comparison needs {required}. Choose a shorter During window beginning at the same start:":
    "До этого диапазона есть только {available} истории, а для сравнения нужно {required}. Выберите более короткое окно «Во время» с тем же началом:",
  "Use shorter window · {duration}": "Взять окно короче · {duration}",
  "View current interval observations": "Показать наблюдения текущего интервала",
  "Choose a range of at least {minimum} and try again.":
    "Выберите диапазон не короче {minimum} и попробуйте снова.",
  "The current interval observations remain available behind this panel.":
    "Наблюдения текущего интервала остаются доступны под этой панелью.",
  "Coverage Before {ca}% · During {cb}%":
    "Покрытие «До» {ca}% · «Во время» {cb}%",
  "Gaps interrupt measurements; lines are not drawn across gaps.":
    "Пропуски прерывают измерения; линии через пропуски не проводятся.",
  "CPU over elapsed recorder time. Before precedes During; the optional After window follows.":
    "CPU по прошедшему времени записи. «До» идёт перед «Во время»; далее следует дополнительное окно «После».",
  "Before A": "До A",
  "During B": "Во время B",
  "After C": "После C",
  "Before · muted outline, dashed line": "До · приглушенный контур, пунктир",
  "During · solid Iris line": "Во время · сплошная линия Iris",
  "After · hatched pattern": "После · штриховка",
  "Actual boundaries and coverage": "Фактические границы и покрытие",
  "Before A: {start}–{end} · duration {duration}":
    "До A: {start}–{end} · длительность {duration}",
  "During B: {start}–{end} · duration {duration}":
    "Во время B: {start}–{end} · длительность {duration}",
  "After C: {start}–{end} · duration {duration}":
    "После C: {start}–{end} · длительность {duration}",
  "Coverage Before": "Покрытие «До»",
  "Coverage During": "Покрытие «Во время»",
  "Comparison of Before and During": "Сравнение «До» и «Во время»",
  Before: "До",
  During: "Во время",
  "Signed change": "Изменение со знаком",
  "Coverage {ca}% / {cb}%": "Покрытие {ca}% / {cb}%",
  "measured zero": "измеренный ноль",
  "Before is the equal-length interval immediately before the selection. Counts are peak observed values, not unique instances. Process changes use the unfiltered source. The 80% coverage rule applies independently to each metric.":
    "«До» — равный по длине интервал непосредственно перед выделением. Числа процессов — пик наблюдаемых, а не уникальные экземпляры. Изменения процессов считаются по нефильтрованному источнику. Правило 80% применяется к каждой метрике отдельно.",
  "Observed process changes": "Наблюдаемые изменения процессов",
  "Additional findings for this instance":
    "Дополнительные находки для этого экземпляра",
  "Show evidence": "Показать свидетельство",
  "Machine context": "Контекст машины",
  "Weighted mean system CPU change: {delta} pp":
    "Изменение средневзвешенного CPU системы: {delta} п.п.",
  "Minimum available RAM change: {delta} MiB":
    "Изменение минимума доступной RAM: {delta} МиБ",
  "Only observed in one window": "Наблюдался только в одном окне",
  "No transition evidence from consecutive complete scans; this is not a launch or exit claim.":
    "Нет свидетельства перехода между соседними полными сканами; это не утверждение о запуске или завершении.",
  "Only observed during": "Наблюдался только «Во время»",
  "Only observed before": "Наблюдался только «До»",
  "Show {key}": "Показать {key}",
  "After the interval": "После интервала",
  "Watch · {time}": "Наблюдение · {time}",
  Watch: "Наблюдение",
  "marker at {time}": "метка на {time}",
  "short context": "короткий контекст",
  coalesced: "объединено",
  truncated: "обрезано",
  "Jump to watch event": "К событию наблюдения",
  "What changed? · {range}": "Что изменилось? · {range}",
  "Watch executable…": "Наблюдать .exe…",
  "Watch instance…": "Наблюдать экземпляр…",
  "Observed: {value}": "Наблюдаемое значение: {value}",
  "Evaluated {n} s ago": "Проверено {n} с назад",
  "Next eligible in {n} s": "Следующее срабатывание через {n} с",
  "Onset {n} s ago": "Начало {n} с назад",
  "{n} s": "{n} с",
  "Open snapshot": "Открыть снимок",
  Watchlist: "Наблюдение",
  "New rule": "Новое правило",
  "Loading…": "Загрузка…",
  "Process Watch chooses what to capture automatically, then saves a local snapshot around the detected event. It is off by default on fresh install and upgrade, requires recording consent, and continues in the tray with the window closed. It is separate from machine-level Automatic captures.":
    "Process Watch сам выбирает, что сохранить автоматически, и создаёт локальный снимок вокруг события. При установке и обновлении выключен по умолчанию, требует согласия на запись и работает в трее при закрытом окне. Настройка отдельная от автоматических снимков машины.",
  "Recording is paused. Watch rules only evaluate while recording.":
    "Запись на паузе. Правила наблюдения работают только во время записи.",
  "Watch evaluation is disabled because the watch state could not be loaded. Manual recording continues.":
    "Наблюдение отключено: не удалось загрузить его настройки. Ручная запись продолжается.",
  "Enable Process Watch": "Включить Process Watch",
  "Creating or enabling rules never starts recording. Rules only count measurements after consent, resume, enable or edit, and the current uninterrupted segment.":
    "Создание или включение правил не запускает запись. Правила учитывают изменения только после согласия, возобновления, включения или правки и в текущем непрерывном сегменте.",
  "Limits shared with Automatic captures: 6 saves per hour with a 5-minute pause, 20 unkept captures, 128 MiB and 7 days. Keep moves one snapshot to the manual quota.":
    "Общие лимиты с автоматическими снимками: 6 сохранений в час с паузой 5 минут, 20 незакреплённых снимков, 128 МиБ и 7 дней. «Хранить» переносит снимок в ручную квоту.",
  "Presets · editable and disabled until enabled":
    "Пресеты · редактируются и выключены до включения",
  "Thresholds are examples and do not fit every machine. Choose one, review the target and limits, then enable explicitly.":
    "Пороги — примеры, они подходят не любой машине. Выберите пресет, проверьте цель и лимиты и включите явно.",
  "Edit rule": "Изменить правило",
  "Edit rule · {title}": "Изменить правило · {title}",
  "Review preset": "Проверка пресета",
  "For example, Build tree memory": "Например, Память сборки",
  Target: "Цель",
  "Exact executable basename": "Точное имя .exe",
  "Current process instance": "Текущий экземпляр процесса",
  "Executable basename": "Имя исполняемого файла",
  "Observed instance": "Наблюдаемый экземпляр",
  "Choose an observed process": "Выберите наблюдаемый процесс",
  Scope: "Область",
  Condition: "Условие",
  "Threshold above": "Порог выше",
  "Duration, s": "Длительность, с",
  "Before, s": "До, с",
  "After, s": "После, с",
  "Cooldown, min": "Пауза, мин",
  "Local Windows notification (generic, off by default)":
    "Локальное уведомление Windows (общее, по умолчанию выключено)",
  "Enable this rule (explicit activation)": "Включить правило (явная активация)",
  Preview: "Предпросмотр",
  "A basename match cannot establish publisher or provenance. Nothing is enabled until you confirm.":
    "Совпадение по имени файла не доказывает издателя или происхождение. Ничего не включится до подтверждения.",
  "Save changes": "Сохранить изменения",
  "Save rule": "Сохранить правило",
  "Rules · {n} of 20": "Правила · {n} из 20",
  "No watch rules yet. Create one or start from a disabled preset.":
    "Правил наблюдения пока нет. Создайте правило или возьмите выключенный пресет.",
  "Context: {before} s before · {after} s after · cooldown {cooldown} min":
    "Контекст: {before} с до · {after} с после · пауза {cooldown} мин",
  "Notification on · generic text": "Уведомление вкл · общий текст",
  "Notification off": "Уведомление выкл",
  "Group coverage may be incomplete.": "Покрытие группы может быть неполным.",
  Disable: "Выключить",
  "Rebind…": "Привязать заново…",
  Edit: "Изменить",
  "Duplicate as disabled": "Копия выключенной",
  Delete: "Удалить",
  "Delete rule?": "Удалить правило?",
  "Delete rule “{title}”? Saved snapshots and their event records stay in the library.":
    "Удалить правило «{title}»? Сохранённые снимки и записи событий останутся в библиотеке.",
  "Delete rule": "Удалить правило",
  "Event history · {n}": "История событий · {n}",
  "No saved events yet.": "Сохранённых событий пока нет.",
  "Recent watch events": "Недавние события наблюдения",
  "No saved watch events yet.": "Сохранённых событий наблюдения пока нет.",
  "Choose a target to preview this rule.": "Выберите цель для предпросмотра правила.",
  "Watch {target} ({scope}). Trigger once when the instance is no longer observed in two consecutive complete scans, keeping {before} s before and {after} s after detection. Then wait {cooldown} min before another capture.":
    "Наблюдать {target} ({scope}). Сработать один раз, когда экземпляр не виден в двух полных сканах подряд, сохранив {before} с до и {after} с после обнаружения. Затем пауза {cooldown} мин до следующего захвата.",
  "CPU above {threshold}": "CPU выше {threshold}",
  "private memory above {threshold}": "частная память выше {threshold}",
  "observed write rate above {threshold}": "наблюдаемая запись выше {threshold}",
  "Watch {target} ({scope}). Trigger once when {condition} for {duration}, keeping {before} s before and {after} s after detection. Then wait {cooldown} min before another capture.":
    "Наблюдать {target} ({scope}). Сработать один раз, когда {condition} в течение {duration}, сохранив {before} с до и {after} с после обнаружения. Затем пауза {cooldown} мин до следующего захвата.",
  "Waiting for target": "Ожидание цели",
  "Inactive · rebind required": "Неактивно · нужна повторная привязка",
  Collecting: "Накопление",
  Triggered: "Сработало",
  Saving: "Сохранение",
  "Cooling down": "Пауза после срабатывания",
  Suppressed: "Подавлено",
  Waiting: "Ожидание",
  "no longer observed in two complete scans":
    "не наблюдается в двух полных сканах подряд",
  "{condition} above {threshold} for {duration} s":
    "{condition} выше {threshold} в течение {duration} с",
  "{target} · {scope} · {condition}": "{target} · {scope} · {condition}",
  "CPU percentage of the whole machine": "CPU в процентах всей машины",
  "Observed disappearance": "Исчезновение из наблюдения",
  "Each matching instance independently": "Каждый подходящий экземпляр отдельно",
  "Aggregate matching instances": "Сумма подходящих экземпляров",
  "Matching roots and verified descendants": "Подходящие корни и подтверждённые потомки",
  "Instance {key}": "Экземпляр {key}",
  "Exact executable basename: {name}": "Точное имя .exe: {name}",
  "The instance needs the current recorder session":
    "Экземпляру нужна текущая сессия регистратора",
  "A specific instance cannot use the aggregate scope":
    "Конкретный экземпляр не может использовать общую область",
  "Disappearance requires instance semantics": "Исчезновение требует области экземпляра",
  "Disappearance has no numeric threshold": "У исчезновения нет числового порога",
  "CPU threshold must be 1 to 99 percent": "Порог CPU должен быть от 1 до 99%",
  "Memory threshold must be 1 to 1048576 MiB":
    "Порог памяти должен быть от 1 до 1048576 МиБ",
  "Write threshold must be 1 to 1048576 MiB/s":
    "Порог записи должен быть от 1 до 1048576 МиБ/с",
  "Duration must be 1 to 60 seconds": "Длительность должна быть от 1 до 60 секунд",
  "Before must be 0 to 60 seconds": "До должно быть от 0 до 60 секунд",
  "After must be 0 to 30 seconds": "После должно быть от 0 до 30 секунд",
  "Cooldown must be 5 to 1440 minutes": "Пауза должна быть от 5 до 1440 минут",
  "Title must contain 1 to 64 trimmed characters without controls":
    "Заголовок: от 1 до 64 символов без лишних пробелов и управляющих символов",
  "Target must be an exact executable basename without paths, wildcards or expressions":
    "Цель — точное имя .exe без путей, шаблонов и выражений",
  "Choose a currently observed process instance":
    "Выберите наблюдаемый сейчас экземпляр процесса",
  "Process Watch is off globally": "Process Watch выключен глобально",
  "Rule is disabled": "Правило выключено",
  "Recorder restarted; choose a current instance to rebind":
    "Регистратор перезапущен; выберите текущий экземпляр для новой привязки",
  "Target has not been observed yet": "Цель ещё не наблюдалась",
  "Observed value is at or below the threshold":
    "Наблюдаемое значение на пороге или ниже",
  "Waiting for five uninterrupted seconds below the threshold":
    "Ожидание пяти непрерывных секунд ниже порога",
  "Cooldown is active": "Действует пауза",
  "Threshold duration was reached": "Достигнута длительность выше порога",
  "Saving the captured context": "Сохранение захваченного контекста",
  "Instance is currently observed": "Экземпляр сейчас наблюдается",
  "One complete scan without the instance":
    "Один полный скан без экземпляра",
  "Not observed in the latest complete scan":
    "Не наблюдается в последнем полном скане",
  "Waiting for the activation fence": "Ожидание границы активации",
  "Enumeration was incomplete; absence is unproven":
    "Перечень неполный; отсутствие не доказано",
  "Process enumeration is incomplete": "Перечень процессов неполный",
  "Matched membership changed; streak reset":
    "Состав совпадений изменился; серия сброшена",
  "Required counters are unavailable": "Нужные счётчики недоступны",
  "Counter reset; pairing is invalid": "Счётчик сброшен; пара недействительна",
  "Logical CPU count changed; pairing is invalid":
    "Изменилось число логических CPU; пара недействительна",
  "No valid adjacent sample pair": "Нет допустимой пары соседних выборок",
  "Instance state limit reached; tracking suppressed":
    "Достигнут лимит состояний экземпляров; наблюдение подавлено",
  "Shared automatic capture limit reached":
    "Достигнут общий лимит автоматических захватов",
  "Watch capture queue is full": "Очередь захватов наблюдения заполнена",
  "Automatic storage budget is full": "Бюджет автоматического хранилища заполнен",
  "Watch snapshot could not be written": "Не удалось записать снимок наблюдения",
  "An automatic machine capture took priority":
    "Приоритет получил автоматический снимок машины",
  "Context window was incompatible with the pending capture":
    "Окно контекста несовместимо с ожидающим захватом",
  "History was evicted before the capture could be frozen":
    "История была вытеснена до заморозки захвата",
  "Uncommitted capture was cancelled": "Несохранённый захват отменён",
  "Rule changed while a capture was pending":
    "Правило изменилось, пока захват ожидал",
  "Browser group memory": "Память группы браузера",
  "Chosen game instance CPU": "CPU выбранной игры",
  "Build root and descendants memory": "Память сборки и потомков",
  "Sustained writes": "Длительная запись",
};
const automaticRu = (text: string) => {
  if (text.startsWith("Saved · ")) return "Сохранено · " + text.slice(8);
  if (text.startsWith("Suppressed · ")) return "Подавлено · " + text.slice(13);
  return ru[text] ?? text;
};

export function translate(
  lang: Lang,
  text: string,
  vars?: Record<string, string | number>,
) {
  let out = lang === "ru" ? automaticRu(text) : text;
  if (vars) {
    for (const [key, value] of Object.entries(vars)) {
      out = out.replaceAll("{" + key + "}", String(value));
    }
  }
  return out;
}
export function hasTranslation(key: string) {
  return Object.prototype.hasOwnProperty.call(ru, key);
}
