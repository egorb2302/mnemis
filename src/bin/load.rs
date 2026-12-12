use mnemis::win::{own, utc};
use std::{
    io::Write,
    process::Command,
    thread::sleep,
    time::{Duration, Instant},
};
fn wait(ms: u64) {
    sleep(Duration::from_millis(ms))
}
fn spawn(args: &[&str]) -> std::process::Child {
    Command::new(std::env::current_exe().unwrap())
        .args(args)
        .spawn()
        .unwrap()
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (born, _) = own();
    let pid = std::process::id();
    println!("{} {} {} {}", utc(), pid, born, args.join(" "));
    match args[0].as_str() {
        "suite" => {
            for (case, a, b, ms) in [
                ("1", "cpu", "idle", 15000),
                ("2", "idle", "cpu", 20000),
                ("3", "cpu", "idle", 5500),
                ("4", "orphan", "idle", 8500),
                ("5", "first", "second", 12000),
                ("6", "cpu", "first", 10000),
                ("7", "memory", "cpu", 6500),
                ("8", "idle", "write", 6000),
                ("9", "nested", "idle", 6000),
                ("10", "cpu", "idle", 5000),
                ("10b", "idle", "cpu", 5000),
            ] {
                let mut x = spawn(&["root", case, "A", a, &ms.to_string()]);
                let mut y = spawn(&["root", case, "B", b, &ms.to_string()]);
                assert!(x.wait().unwrap().success() && y.wait().unwrap().success());
                wait(400);
            }
            for ms in ["50", "250", "750", "1500"] {
                for _ in 0..4 {
                    let mut p = spawn(&["leaf", "short", "X", "idle", ms]);
                    assert!(p.wait().unwrap().success());
                    wait(1250 - ms.parse::<u64>().unwrap() % 1000);
                }
            }
        }
        "root" => {
            wait(80);
            let mut p = if args[3] == "nested" {
                spawn(&["root", "9", "C", "cpu", &args[4]])
            } else {
                spawn(&["leaf", &args[1], &args[2], &args[3], &args[4]])
            };
            if args[3] == "orphan" {
                wait(4100);
                return;
            }
            assert!(p.wait().unwrap().success())
        }
        "leaf" => {
            let ms = args[4].parse::<u64>().unwrap();
            let start = Instant::now();
            let mut data = Vec::new();
            let path = std::env::temp_dir().join(format!("mnemis-{born}-{pid}.tmp"));
            let mut file = (args[3] == "write").then(|| std::fs::File::create_new(&path).unwrap());
            while start.elapsed().as_millis() < ms as u128 {
                let t = start.elapsed().as_millis() as u64;
                match args[3].as_str() {
                    "idle" => wait(ms - t.min(ms)),
                    "memory" => {
                        if data.len() < 32 {
                            data.push(vec![1u8; 1048576]);
                        }
                        wait(180)
                    }
                    "write" => {
                        file.as_mut().unwrap().write_all(&[1; 65536]).unwrap();
                        wait(100)
                    }
                    "first" if t >= ms / 2 => wait(5),
                    "second" if t < ms / 2 => wait(5),
                    _ => std::hint::spin_loop(),
                }
            }
            std::hint::black_box(data);
            if file.is_some() {
                drop(file);
                std::fs::remove_file(path).unwrap()
            }
        }
        _ => panic!(),
    }
    println!("{} {} {} end", utc(), pid, born)
}
