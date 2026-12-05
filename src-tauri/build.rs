fn main() {
    println!(
        "cargo:rustc-env=F2GH_TARGET={}",
        std::env::var("TARGET").unwrap_or_default()
    );
    tauri_build::build()
}
