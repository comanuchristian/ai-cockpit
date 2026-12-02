// Fingerabdruck des Quellcodes. Wird zweimal benutzt:
// - build.rs (per include!) berechnet ihn beim Bauen und bettet ihn in die App ein,
// - update.rs berechnet ihn zur Laufzeit neu. Weichen beide ab, gibt es ein Update.
// Deshalb nur std, keine Abhängigkeiten.

/// Ordner und Dateien (relativ zum Projektordner), aus denen die App gebaut wird.
pub const SOURCE_DIRS: &[&str] = &["src", "src-tauri/src", "src-tauri/capabilities", "src-tauri/icons"];
pub const SOURCE_FILES: &[&str] = &[
    "index.html",
    "package.json",
    "package-lock.json",
    "vite.config.ts",
    "tsconfig.json",
    "tsconfig.node.json",
    "src-tauri/build.rs",
    "src-tauri/Cargo.toml",
    "src-tauri/Cargo.lock",
    "src-tauri/tauri.conf.json",
];

/// Alle Quelldateien, sortiert (versteckte Dateien wie .DS_Store ausgenommen).
pub fn source_files(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.')) {
                continue;
            }
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push(p);
            }
        }
    }
    let mut out = vec![];
    for d in SOURCE_DIRS {
        walk(&root.join(d), &mut out);
    }
    for f in SOURCE_FILES {
        let p = root.join(f);
        if p.is_file() {
            out.push(p);
        }
    }
    out.sort();
    out
}

/// FNV-1a (64 Bit) über Pfade und Inhalte. Einfach, stabil, schnell genug.
pub fn source_hash(root: &std::path::Path) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    for p in source_files(root) {
        let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().to_string();
        eat(rel.as_bytes());
        eat(&[0]);
        eat(&std::fs::read(&p).unwrap_or_default());
        eat(&[0]);
    }
    format!("{h:016x}")
}
