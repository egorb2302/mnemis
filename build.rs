use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let parts: Vec<&str> = version.split('.').collect();
    let major = parts
        .first()
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(0);
    let minor = parts
        .get(1)
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(0);
    let patch = parts
        .get(2)
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(0);
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let candidates = [
        env::var("WINDRES").ok().map(PathBuf::from),
        Some(manifest.join(".tools/mingw64/bin/windres.exe")),
        Some(PathBuf::from("windres")),
    ];
    let windres = candidates
        .into_iter()
        .flatten()
        .find(|path| path.components().count() == 1 || path.is_file());
    let Some(windres) = windres else {
        return;
    };
    let out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default());
    let rc = out.join("version.rc");
    let res = out.join("version.res");
    let text = format!(
        "1 VERSIONINFO\nFILEVERSION {major},{minor},{patch},0\nPRODUCTVERSION {major},{minor},{patch},0\nFILEOS 0x40004L\nFILETYPE 0x1L\nBEGIN\n BLOCK \"StringFileInfo\"\n BEGIN\n  BLOCK \"040904b0\"\n  BEGIN\n   VALUE \"CompanyName\", \"Mnemis\"\n   VALUE \"FileDescription\", \"Mnemis local performance recorder\"\n   VALUE \"FileVersion\", \"{version}\"\n   VALUE \"InternalName\", \"Mnemis\"\n   VALUE \"OriginalFilename\", \"Mnemis.exe\"\n   VALUE \"ProductName\", \"Mnemis\"\n   VALUE \"ProductVersion\", \"{version}\"\n  END\n END\n BLOCK \"VarFileInfo\"\n BEGIN\n  VALUE \"Translation\", 0x409, 1200\n END\nEND\n"
    );
    if fs::write(&rc, text).is_err() {
        return;
    }
    let status = Command::new(&windres)
        .args(["-i"])
        .arg(&rc)
        .args(["-O", "coff", "-o"])
        .arg(&res)
        .status();
    if status.is_ok_and(|s| s.success()) {
        println!("cargo:rustc-link-arg={}", res.display());
    }
}
