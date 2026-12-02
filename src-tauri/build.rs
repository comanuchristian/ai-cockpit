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

    tauri_build::build()
}
