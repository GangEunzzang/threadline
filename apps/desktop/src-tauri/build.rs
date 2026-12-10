use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    // `pnpm app:install` sets this so a source build knows which checkout it came from.
    println!("cargo:rerun-if-env-changed=THREADLINE_SOURCE_DIR");
    if let Ok(dir) = std::env::var("THREADLINE_SOURCE_DIR") {
        println!("cargo:rustc-env=THREADLINE_SOURCE_DIR={dir}");
    }
    build_voice_helper();
    tauri_build::build()
}

/// Compiles the dictation helper next to the app binary (`target/<profile>/threadline-voice`), where the shell looks for it.
fn build_voice_helper() {
    println!("cargo:rerun-if-changed=voice/main.swift");
    println!("cargo:rerun-if-changed=voice/Info.plist");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let out = std::env::var_os("OUT_DIR").map(PathBuf::from);
    let Some(dir) = out.as_deref().and_then(|o| o.ancestors().find(|a| a.file_name().is_some_and(|n| n == "build"))).and_then(Path::parent) else { return };
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x86_64",
        _ => "arm64",
    };
    let status = Command::new("xcrun")
        .args(["swiftc", "-O", "-target", &format!("{arch}-apple-macosx12.0"), "voice/main.swift", "-o"])
        .arg(dir.join("threadline-voice"))
        .args(["-Xlinker", "-sectcreate", "-Xlinker", "__TEXT", "-Xlinker", "__info_plist", "-Xlinker", "voice/Info.plist"])
        .status();
    match status {
        Ok(s) if s.success() => {}
        Ok(s) => println!("cargo:warning=threadline-voice did not build ({s}); dictation will be unavailable"),
        Err(e) => println!("cargo:warning=threadline-voice did not build ({e}); dictation will be unavailable"),
    }
}
