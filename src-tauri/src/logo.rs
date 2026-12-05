//! Projektlogo: sucht in den verknüpften Ordnern eines Projekts ein Logo (logo.svg, favicon …)
//! oder liest ein selbst gewähltes Bild. Ergebnis ist eine Data-URL (Bild als Text), die die
//! Oberfläche direkt in `<img src=…>` anzeigen kann – ohne Dateizugriff aus dem Webview.
//! Ohne Logo zeigt die Oberfläche ein Monogramm (Anfangsbuchstaben auf Farbfläche).

use base64::Engine;
use std::fs;
use std::path::{Path, PathBuf};

/// Größere Bilder werden nicht verwendet (Speicher begrenzt halten; Logos sind klein).
const MAX_BYTES: u64 = 512 * 1024;

/// Bekannte Ablageorte, in dieser Reihenfolge (echte Logos vor Favicons und App-Symbolen).
const CANDIDATES: &[&str] = &[
    "logo", "Logo", "icon", "assets/logo", "public/logo", "src/assets/logo", "static/logo",
    "images/logo", "img/logo", "docs/logo", ".github/logo", "assets/images/logo",
    "src/assets/images/logo", "wwwroot/logo", "wwwroot/images/logo", "website/logo",
    "public/favicon", "public/apple-touch-icon", "static/favicon", "wwwroot/favicon", "favicon",
    "app/favicon", "src/app/favicon", "src/app/icon", "app/icon", "assets/icon",
    "src-tauri/icons/icon", "build/icon", "resources/icon",
];
const EXTENSIONS: &[&str] = &["svg", "png", "webp", "jpg", "jpeg", "ico"];

/// Höchstens so viele Einträge sieht die freie Suche an. Schutz, falls ein Projekt auf einen
/// riesigen Ordner zeigt (z. B. den Benutzerordner): die Suche läuft jede Minute erneut.
const SCAN_BUDGET: usize = 3000;

/// Ordner, die bei der freien Suche übersprungen werden (groß oder fremder Code).
const SKIP_DIRS: &[&str] = &[
    "node_modules", "target", "dist", "build", "out", "bin", "obj", "vendor", "Pods", "coverage",
];

fn mime(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "webp" => "image/webp",
        "jpg" | "jpeg" => "image/jpeg",
        "ico" => "image/x-icon",
        _ => return None,
    })
}

fn usable(path: &Path) -> bool {
    mime(path).is_some()
        && fs::metadata(path).map(|m| m.is_file() && m.len() > 0 && m.len() <= MAX_BYTES).unwrap_or(false)
}

/// Freie Suche bis Tiefe 3 nach Dateien, deren Name mit „logo“ beginnt (z. B. logo-dark.svg).
/// Verknüpfte Ordner (Symlinks) werden nicht betreten, damit keine Schleifen entstehen.
fn scan(dir: &Path, depth: u32, budget: &mut usize) -> Option<PathBuf> {
    if *budget == 0 {
        return None;
    }
    let mut entries: Vec<_> = fs::read_dir(dir).ok()?.flatten().take(*budget).collect();
    *budget -= entries.len();
    entries.sort_by_key(|e| e.file_name()); // feste Reihenfolge, damit das Logo nicht springt
    let mut subdirs = Vec::new();
    for e in entries {
        let name = e.file_name().to_string_lossy().to_string();
        let path = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if !name.starts_with('.') && !SKIP_DIRS.contains(&name.as_str()) {
                subdirs.push(path);
            }
        } else if ft.is_file() && name.to_ascii_lowercase().starts_with("logo") && usable(&path) {
            return Some(path);
        }
    }
    if depth == 0 {
        return None;
    }
    subdirs.iter().find_map(|d| scan(d, depth - 1, budget))
}

/// Logo eines Ordners: erst bekannte Orte, dann freie Suche.
pub fn find_in(folder: &Path) -> Option<PathBuf> {
    for base in CANDIDATES {
        for ext in EXTENSIONS {
            let p = folder.join(format!("{base}.{ext}"));
            if usable(&p) {
                return Some(p);
            }
        }
    }
    scan(folder, 3, &mut SCAN_BUDGET.clone())
}

pub fn data_url(path: &Path) -> Option<String> {
    if !usable(path) {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{};base64,{b64}", mime(path)?))
}

/// Logo eines Projekts als Data-URL: selbst gewähltes Bild, sonst das erste gefundene in den Ordnern.
/// Ist das gewählte Bild verschwunden oder unbrauchbar, wird ebenfalls in den Ordnern gesucht.
/// Gelesen werden nur Bilddateien (Endung) bis `MAX_BYTES`, auch bei einem frei übergebenen Pfad.
pub fn project_logo(folders: &[String], custom: Option<&str>) -> Option<String> {
    if let Some(url) = custom.filter(|c| !c.is_empty()).and_then(|c| data_url(Path::new(c))) {
        return Some(url);
    }
    folders.iter().find_map(|f| find_in(Path::new(f))).and_then(|p| data_url(&p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aic-logo-{name}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn findet_logo_und_bevorzugt_es_vor_favicon() {
        let d = tmp("pref");
        fs::create_dir_all(d.join("public")).unwrap();
        fs::write(d.join("public/favicon.ico"), b"ico").unwrap();
        assert_eq!(find_in(&d), Some(d.join("public/favicon.ico")));
        fs::write(d.join("public/logo.svg"), b"<svg/>").unwrap();
        assert_eq!(find_in(&d), Some(d.join("public/logo.svg")));
        let url = project_logo(&[d.to_string_lossy().to_string()], None).unwrap();
        assert!(url.starts_with("data:image/svg+xml;base64,"));
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn freie_suche_ueberspringt_node_modules() {
        let d = tmp("scan");
        fs::create_dir_all(d.join("node_modules/x")).unwrap();
        fs::write(d.join("node_modules/x/logo.png"), b"png").unwrap();
        assert_eq!(find_in(&d), None);
        fs::create_dir_all(d.join("brand/web")).unwrap();
        fs::write(d.join("brand/web/Logo-Dark.png"), b"png").unwrap();
        assert_eq!(find_in(&d), Some(d.join("brand/web/Logo-Dark.png")));
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn eigenes_logo_vor_suche_und_rueckfall_wenn_es_fehlt() {
        let d = tmp("custom");
        fs::write(d.join("logo.svg"), b"<svg/>").unwrap();
        fs::write(d.join("eigen.png"), b"png").unwrap();
        let folders = [d.to_string_lossy().to_string()];
        let eigen = d.join("eigen.png").to_string_lossy().to_string();
        assert!(project_logo(&folders, Some(&eigen)).unwrap().starts_with("data:image/png;"));
        let weg = d.join("weg.png").to_string_lossy().to_string();
        assert!(project_logo(&folders, Some(&weg)).unwrap().starts_with("data:image/svg+xml;"));
        // Kein Bild (falsche Endung) wird auch als eigener Pfad nicht gelesen
        fs::write(d.join("geheim.txt"), b"x").unwrap();
        let txt = d.join("geheim.txt").to_string_lossy().to_string();
        assert!(project_logo(&[], Some(&txt)).is_none());
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn freie_suche_endet_am_budget() {
        let d = tmp("budget");
        for i in 0..20 {
            fs::create_dir_all(d.join(format!("a{i:02}"))).unwrap();
        }
        fs::write(d.join("a19/logo.png"), b"png").unwrap();
        assert_eq!(scan(&d, 3, &mut 1000), Some(d.join("a19/logo.png")));
        assert_eq!(scan(&d, 3, &mut 10), None);
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn leere_oder_fremde_dateien_zaehlen_nicht() {
        let d = tmp("empty");
        fs::write(d.join("logo.png"), b"").unwrap();
        fs::write(d.join("logo.txt"), b"x").unwrap();
        assert_eq!(find_in(&d), None);
        fs::remove_dir_all(d).ok();
    }
}
