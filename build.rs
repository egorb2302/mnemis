use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=desktop/icons/icon.ico");
    println!("cargo:rerun-if-changed=desktop/icons/paused.ico");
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
    println!("cargo:rerun-if-env-changed=RC");
    println!("cargo:rerun-if-env-changed=WINDRES");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default());
    let rc = out.join("version.rc");
    let res = out.join("version.res");
    let text = format!(
        "101 ICON \"desktop/icons/icon.ico\"\n102 ICON \"desktop/icons/paused.ico\"\n1 VERSIONINFO\nFILEVERSION {major},{minor},{patch},0\nPRODUCTVERSION {major},{minor},{patch},0\nFILEOS 0x40004L\nFILETYPE 0x1L\nBEGIN\n BLOCK \"StringFileInfo\"\n BEGIN\n  BLOCK \"040904b0\"\n  BEGIN\n   VALUE \"CompanyName\", \"Mnemis\"\n   VALUE \"FileDescription\", \"Mnemis local performance recorder\"\n   VALUE \"FileVersion\", \"{version}\"\n   VALUE \"InternalName\", \"Mnemis\"\n   VALUE \"OriginalFilename\", \"Mnemis.exe\"\n   VALUE \"ProductName\", \"Mnemis\"\n   VALUE \"ProductVersion\", \"{version}\"\n  END\n END\n BLOCK \"VarFileInfo\"\n BEGIN\n  VALUE \"Translation\", 0x409, 1200\n END\nEND\n"
    );
    fs::write(&rc, text).expect("write Windows resources");
    let status = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        Command::new(env::var_os("RC").unwrap_or_else(|| "rc.exe".into()))
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg(&rc)
            .status()
    } else {
        let local = manifest.join(".tools/mingw64/bin/windres.exe");
        let windres = env::var_os("WINDRES")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                if local.is_file() {
                    local
                } else {
                    "windres".into()
                }
            });
        Command::new(windres)
            .args(["-i"])
            .arg(&rc)
            .args(["-O", "coff", "-o"])
            .arg(&res)
            .status()
    };
    assert!(
        status.is_ok_and(|s| s.success()),
        "compile Windows resources"
    );
    println!("cargo:rustc-link-arg={}", res.display());
}
