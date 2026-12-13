//! Gives the executable its icon, by compiling a resource file with the toolchain's own windres.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("app_icon.o");
    let windres = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") && cfg!(not(windows)) {
        "x86_64-w64-mingw32-windres"
    } else {
        "windres"
    };
    let status = Command::new(windres)
        .args(["-O", "coff", "-i", "assets/app.rc", "-o"])
        .arg(&out)
        .current_dir(std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .status()
        .unwrap_or_else(|e| panic!("{} is needed to embed the icon: {}", windres, e));
    assert!(status.success(), "{} failed", windres);
    println!("cargo:rustc-link-arg-bins={}", out.display());
}
