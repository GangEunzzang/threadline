fn main() {
    // `pnpm app:install` sets this so a source build knows which checkout it came from.
    println!("cargo:rerun-if-env-changed=THREADLINE_SOURCE_DIR");
    if let Ok(dir) = std::env::var("THREADLINE_SOURCE_DIR") {
        println!("cargo:rustc-env=THREADLINE_SOURCE_DIR={dir}");
    }
    tauri_build::build()
}
