use crate::show;
use mnemis::{
    history::History,
    library::{Library, Result},
    snapshot::Snapshot,
};
use std::io::{self, Write};
pub const HELP: &str = "mnemis [seconds] [--inspect | --save TITLE]\nmnemis list [search]\nmnemis open ID [--inspect]\nmnemis delete ID TITLE\nmnemis export ID FILE.json [FROM TO]\nmnemis report FILE.json [INTERVAL_NUMBER]";
pub fn save(s: &Snapshot, title: &str) -> Result<()> {
    let receipt = Library::local()?.save(s, title)?;
    println!(
        "Saved  {}  ·  {} KiB  ·  {}",
        receipt.id,
        receipt.bytes.div_ceil(1024),
        title
    );
    if receipt.warning {
        println!("Library is at least 80% full. Limit 512 MiB.")
    }
    Ok(())
}
pub fn dispatch(args: &[String]) -> Result<bool> {
    match args.first().map(String::as_str) {
        Some("-h" | "--help") => println!("{HELP}"),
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
                return Err("Choose a .json file".into());
            }
            report.save(std::path::Path::new(&args[2]))?;
            println!(
                "Local copy created without original names. Relative time, tree, and load are preserved."
            );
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
                println!("No matching snapshots. To record, run mnemis 15 --save Measurement")
            }
        }
        Some("open") if args.len() == 2 || (args.len() == 3 && args[2] == "--inspect") => {
            let s = Library::local()?.load(&args[1])?;
            let (a, b) = s.bounds();
            println!("Snapshot {}  ·  {}–{} s", args[1], a, b);
            show(s.view(), a, b, "", false);
            if args.len() == 3 {
                inspect(s.view(), a, b, false)?
            }
        }
        Some("delete") if args.len() >= 3 => {
            Library::local()?.delete(&args[1], &args[2..].join(" "))?;
            println!("Snapshot deleted")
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
    let (Some(a), Some(b)) = (number(), number()) else {
        return Err("Enter the start and end in seconds".into());
    };
    if a < first || a > b || b > last {
        return Err("Interval outside the recording".into());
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
    if can_save {
        println!("Save a range  ·  save {first} {last} Title\nLast 120 s  ·  recent Title")
    }
    loop {
        print!(
            "\nStart and end in seconds ({first}–{last}), optionally a name or PID. Enter to exit\n> "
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
