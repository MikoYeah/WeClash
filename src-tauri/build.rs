use sha2::{Digest, Sha256};

fn sha256_file(path: &str) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    let digest = Sha256::digest(&data);
    Some(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let ext = if target_os == "windows" { ".exe" } else { "" };
    let path = format!("binaries/mihomo-{target}{ext}");
    println!("cargo:rerun-if-changed={path}");

    let hash = match sha256_file(&path) {
        Some(h) => h,
        None if target_os == "macos" => panic!("missing bundled mihomo at {path}"),
        None => String::new(),
    };
    println!("cargo:rustc-env=WECLASH_CORE_HASH={hash}");
    tauri_build::build()
}
