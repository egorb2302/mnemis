use crate::show;
use mnemis::i18n::{current_language, tr};
use mnemis::{
    history::History,
    library::{Library, Result},
    snapshot::Snapshot,
};
use std::io::{self, Write};
pub fn help() -> &'static str {
    tr(current_language(), "cli.help")
}
pub fn save(s: &Snapshot, title: &str) -> Result<()> {
    let lang = current_language();
    let receipt = Library::local()?.save(s, title)?;
    println!(
        "{}",
        tr(lang, "cli.saved")
            .replace("{id}", &receipt.id)
            .replace("{kib}", &receipt.bytes.div_ceil(1024).to_string())
            .replace("{title}", title)
    );
    if receipt.warning {
        println!("{}", tr(lang, "cli.library80"))
    }
    Ok(())
}
pub fn dispatch(args: &[String]) -> Result<bool> {
    let lang = current_language();
    match args.first().map(String::as_str) {
        Some("-h" | "--help") => println!("{}", tr(lang, "cli.help")),
        Some("-V" | "--version") if args.len() == 1 => {
            println!("Mnemis {}", env!("CARGO_PKG_VERSION"))
        }
        Some("export") if matches!(args.len(), 3 | 5) => {
            let db = Library::local()?;
            let s = db.load(&args[1])?;
            let (a, b) = if args.len() == 5 {
                (args[3].parse()?, args[4].parse()?)
            } else {
                s.bounds()
            };
            let bits = db.auto_info(&args[1])?.map_or(0, |v| v.0);
            let report = mnemis::report::Report::project(&s, a, b, bits)?;
            if !args[2].to_lowercase().ends_with(".json") {
                return Err(tr(lang, "cli.report_missing").into());
            }
            report.save(std::path::Path::new(&args[2]))?;
            println!("{}", tr(lang, "cli.export_done"));
        }
        Some("report") if matches!(args.len(), 2 | 3) => {
            let report = mnemis::report::Report::read(std::path::Path::new(&args[1]))?;
            let index = args
                .get(2)
                .map(|s| s.parse::<usize>())
                .transpose()?
                .unwrap_or(1);
            println!("{}", report.preview(index.saturating_sub(1), 0));
        }
        Some("list") => {
            let filter = args[1..].join(" ").to_lowercase();
            let mut found = false;
            for e in Library::local()?
                .list()?
                .iter()
                .filter(|e| e.title.to_lowercase().contains(&filter))
            {
                found = true;
                println!(
                    "{}  {}  {}–{} s  {} KiB  gaps {}  {}",
                    e.id,
                    e.local_time,
                    e.from,
                    e.to,
                    e.bytes.div_ceil(1024),
                    e.gaps,
                    e.title
                );
            }
            if !found {
                println!("{}", tr(lang, "cli.no_matches"))
            }
        }
        Some("open") if args.len() == 2 || (args.len() == 3 && args[2] == "--inspect") => {
            let s = Library::local()?.load(&args[1])?;
            let (a, b) = s.bounds();
            println!(
                "{}",
                tr(lang, "cli.snapshot_open")
                    .replace("{id}", &args[1])
                    .replace("{a}", &a.to_string())
                    .replace("{b}", &b.to_string())
            );
            show(s.view(), a, b, "", false);
            if args.len() == 3 {
                inspect(s.view(), a, b, false)?
            }
        }
        Some("delete") if args.len() >= 3 => {
            Library::local()?.delete(&args[1], &args[2..].join(" "))?;
            println!("{}", tr(lang, "cli.deleted"))
        }
        _ => return Ok(false),
    }
    Ok(true)
}
fn command(h: &History, line: &str, first: u64, last: u64, can_save: bool) -> Result<()> {
    if can_save && let Some(title) = line.strip_prefix("recent ") {
        let marker = h.ticks.back().unwrap().frame.end;
        return save(&h.recent(marker)?, title);
    }
    let writing = can_save && line.starts_with("save ");
    let mut words = line.split_whitespace();
    if writing {
        words.next();
    }
    let mut number = || words.next().and_then(|x| x.parse::<u64>().ok());
    let lang = current_language();
    let (Some(a), Some(b)) = (number(), number()) else {
        return Err(tr(lang, "cli.interval_prompt").into());
    };
    if a < first || a > b || b > last {
        return Err(tr(lang, "cli.outside").into());
    }
    let text = words.collect::<Vec<_>>().join(" ");
    if writing {
        save(&h.freeze(a, b, None)?, &text)?
    } else {
        show(h, a, b, &text.to_lowercase(), false)
    }
    Ok(())
}
pub fn inspect(h: &History, first: u64, last: u64, can_save: bool) -> io::Result<()> {
    let lang = current_language();
    if can_save {
        println!(
            "{}",
            tr(lang, "cli.save_range")
                .replace("{first}", &first.to_string())
                .replace("{last}", &last.to_string())
        )
    }
    loop {
        print!(
            "{}",
            tr(lang, "cli.inspect_prompt")
                .replace("{first}", &first.to_string())
                .replace("{last}", &last.to_string())
        );
        io::stdout().flush()?;
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        if line.trim().is_empty() {
            break;
        }
        if let Err(e) = command(h, line.trim(), first, last, can_save) {
            eprintln!("Mnemis · {e}")
        }
    }
    Ok(())
}
