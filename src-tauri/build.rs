// Gemeinsamer Code mit der App (Fingerabdruck des Quellcodes), siehe src/source_hash.rs
include!("src/source_hash.rs");

fn main() {
    // Für die Update-Erkennung: Ort und Fingerabdruck des Quellcodes sowie Bauzeit in die App einbetten.
    let manifest = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest.parent().unwrap().to_path_buf();
    println!("cargo:rustc-env=AI_COCKPIT_SOURCE_DIR={}", root.display());
    println!("cargo:rustc-env=AI_COCKPIT_SOURCE_HASH={}", source_hash(&root));
    let built = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    println!("cargo:rustc-env=AI_COCKPIT_BUILT_AT={built}");
    // Neu berechnen, sobald sich eine Quelldatei ändert (Ordner werden rekursiv beobachtet).
    for d in SOURCE_DIRS {
        println!("cargo:rerun-if-changed={}", root.join(d).display());
    }
    for f in SOURCE_FILES {
        println!("cargo:rerun-if-changed={}", root.join(f).display());
    }

    link_clang_runtime();
    tauri_build::build()
}

/// Metal in whisper.cpp prüft die macOS-Version (`@available`) und braucht dafür `__isPlatformVersionAtLeast` aus
/// der Laufzeitbibliothek von Apples Compiler. Rust bindet sie nicht ein (`-nodefaultlibs`), der Release-Build
/// scheitert dann beim Linken. Der Debug-Build fällt nicht auf – deshalb nach Änderungen hier `app:build` testen.
fn link_clang_runtime() {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") != "macos" || var("CARGO_CFG_TARGET_ARCH") != "aarch64" || var("CARGO_FEATURE_VOICE").is_empty() {
        return;
    }
    let dir = std::process::Command::new("xcrun")
        .args(["clang", "--print-runtime-dir"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let lib = std::path::Path::new(&dir).join("libclang_rt.osx.a");
    if lib.is_file() {
        println!("cargo:rustc-link-arg={}", lib.display());
    } else {
        println!("cargo:warning=libclang_rt.osx.a nicht gefunden ({}) – das Linken mit Metal kann scheitern", lib.display());
    }
}
