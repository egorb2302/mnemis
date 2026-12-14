use mnemis::{history::*, win::*};
use std::{
    fs::File,
    io::{self, IsTerminal, Write},
    process::Command,
    time::Duration,
};
mod commands;
fn main() {
    if let Err(e) = run() {
        eprintln!("Mnemis · {e}");
        std::process::exit(1)
    }
}
fn run() -> mnemis::library::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|s| s == "run") {
        match mnemis::launcher::run_cli(&args[1..]) {
            Ok(code) => std::process::exit(code),
            Err(message) => {
                eprintln!("Mnemis · {message}");
                std::process::exit(2)
            }
        }
    }
    let suite = args.first().is_some_and(|s| s == "suite");
    if commands::dispatch(&args)? {
        return Ok(());
    }
    let auto = match args.get(1).map(String::as_str) {
        None => None,
        Some("--inspect") if !suite && args.len() == 2 => None,
        Some("--save")
            if !suite
                && args.len() == 3
                && !args[2].trim().is_empty()
                && args[2].chars().count() <= 120 =>
        {
            Some(&args[2])
        }
        _ => return Err(commands::help().into()),
    };
    let seconds = if suite {
        151
    } else {
        args.first()
            .map_or(Ok(15), |s| s.parse::<u64>())
            .map_err(|_| io::Error::other(commands::help()))?
    };
    if !(1..=86400).contains(&seconds) {
        return Err("Duration must be 1 to 86400 seconds".into());
    }
    if auto.is_some() && seconds >= 1200 {
        return Err("Choose at most 1199 seconds for --save".into());
    }
    let mut h = History::new()?;
    let mut child = None;
    let mut log = None;
    if suite {
        let dir = format!("runs/{:032x}", h.id);
        std::fs::create_dir_all(&dir)?;
        println!("{dir}");
        log = Some(io::BufWriter::new(File::create(format!(
            "{dir}/observed.txt"
        ))?));
        child = Some(
            Command::new(std::env::current_exe()?.with_file_name("load.exe"))
                .arg("suite")
                .stdout(File::create(format!("{dir}/truth.txt"))?)
                .spawn()?,
        );
    }
    let source = Source::new()?;
    let mut seq = 0;
    if suite {
        println!(
            "tick start_us scan_us open_us rows unknown memory_missing io_missing session_errors incomplete handles private_bytes cpu100ns cores utc"
        )
    } else {
        let lang = mnemis::i18n::current_language();
        println!(
            "{}",
            mnemis::i18n::tr(lang, "cli.record_header")
                .replace("{seconds}", &seconds.to_string())
                .replace(
                    "{mode}",
                    mnemis::i18n::tr(
                        lang,
                        if auto.is_some() {
                            "cli.mode_saving"
                        } else {
                            "cli.mode_in_memory"
                        }
                    )
                )
        )
    }
    while seq <= seconds {
        std::thread::sleep(Duration::from_secs(seq).saturating_sub(source.clock.elapsed()));
        seq = seq.max(source.clock.elapsed().as_secs());
        let f = source.read(seq);
        let mut errors = [0; 3];
        let mut private = None;
        for r in &f.rows {
            if let Some((b, v)) = r.sample {
                errors[1] += v.mem.is_none() as u32;
                errors[2] += v.io.is_none() as u32;
                if r.pid == std::process::id() {
                    private = v.mem.map(|m| m[0])
                }
                if let Some(w) = &mut log
                    && r.name.eq_ignore_ascii_case("load.exe")
                {
                    writeln!(
                        w,
                        "{} {} {} {} {} {} {} {} {} {} {}",
                        seq,
                        f.start,
                        f.utc,
                        r.pid,
                        b,
                        r.parent,
                        v.at,
                        v.cpu,
                        v.mem.map_or(u64::MAX, |m| m[0]),
                        v.io.map_or(u64::MAX, |i| i[0]),
                        v.io.map_or(u64::MAX, |i| i[1])
                    )?;
                }
            } else {
                errors[0] += 1
            }
        }
        if suite {
            println!(
                "{} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
                seq,
                f.start,
                f.end - f.start,
                f.open_us,
                f.rows.len(),
                errors[0],
                errors[1],
                errors[2],
                f.session_errors,
                f.incomplete as u8,
                handles().unwrap_or_default(),
                private.unwrap_or_default(),
                own().1,
                f.cores,
                f.utc
            )
        } else {
            print!(
                "\r{seq:>4} s  ·  Processes {}  ·  Unidentified {}  ·  Sample {:.1} ms    ",
                f.rows.len(),
                errors[0],
                (f.end - f.start) as f64 / 1000.
            );
            io::stdout().flush()?
        }
        h.push(f, false);
        seq += 1;
    }
    if let Some(mut c) = child
        && !c.wait()?.success()
    {
        return Err("load failed".into());
    }
    let first = h.ticks.front().unwrap().frame.seq;
    let last = h.ticks.back().unwrap().frame.seq;
    show(&h, first, last, "", suite);
    if let Some(title) = auto {
        if first != 0 {
            return Err("Start of the recording was evicted, incomplete snapshot not saved".into());
        }
        commands::save(&h.freeze(first, last, None)?, title)?;
    }
    if !suite
        && ((args.is_empty() && io::stdin().is_terminal())
            || args.get(1).is_some_and(|a| a == "--inspect"))
    {
        commands::inspect(&h, first, last, true)?
    }
    Ok(())
}
fn show(h: &History, from: u64, to: u64, filter: &str, suite: bool) {
    let lang = mnemis::i18n::current_language();
    let Ok((left, right)) = h.interval(from, to) else {
        println!("{}", mnemis::i18n::tr(lang, "cli.show_missing"));
        return;
    };
    let lo = left.frame.start;
    let hi = right.frame.end;
    let (sys, stats) = h.range(lo, hi);
    let fmt = |x: Option<f64>| x.map_or_else(|| "—".into(), |v| format!("{v:.2}"));
    println!(
        "{}",
        mnemis::i18n::tr(lang, "cli.show_summary")
            .replace("{cpu}", &fmt(sys.avg()))
            .replace("{coverage}", &fmt(sys.coverage(hi - lo)))
            .replace("{gaps}", &h.gaps.to_string())
            .replace("{jumps}", &h.jumps.to_string())
            .replace("{evicted}", &h.evicted.to_string())
    );
    if !suite {
        let mut rows: Vec<_> = stats
            .iter()
            .filter(|(k, _)| {
                filter.is_empty()
                    || k.0.to_string() == filter
                    || h.cards[k].name.to_lowercase().contains(filter)
            })
            .collect();
        rows.sort_by(|a, b| {
            b.1.cpu
                .integral
                .total_cmp(&a.1.cpu.integral)
                .then(a.0.cmp(b.0))
        });
        println!(
            "{}",
            mnemis::i18n::tr(lang, "cli.show_interval")
                .replace("{left}", &left.frame.seq.to_string())
                .replace("{right}", &right.frame.seq.to_string())
                .replace("{shown}", &rows.len().min(15).to_string())
                .replace("{total}", &rows.len().to_string())
        );
        println!("{}", mnemis::i18n::tr(lang, "cli.show_columns"));
        for (k, r) in rows.into_iter().take(15) {
            let c = &h.cards[k];
            let delta = r
                .first
                .zip(r.last)
                .filter(|_| r.continuous_mem > 1)
                .map(|(a, b)| (b as f64 - a as f64) / 1048576.);
            println!(
                "{:>7} {:>7}{} {:>8.2} {:>7} {:>11} {:>12}  {:<9} {} ← {}",
                k.0,
                fmt(r.cpu.avg()),
                if r.cpu.comparable(hi - lo) { " " } else { "*" },
                r.cpu.us as f64 / 1e6,
                fmt(delta),
                fmt(rate(r.bytes[0], r.io_us[0])),
                fmt(rate(r.bytes[1], r.io_us[1])),
                mnemis::i18n::tr(lang, c.state(r.last_seen, right.frame.start, hi)),
                c.name,
                c.parent_at(hi)
                    .and_then(|p| h.cards.get(&p).map(|a| format!("{} ({})", a.name, p.0)))
                    .unwrap_or_else(|| "—".into())
            );
        }
    }
}
