//! Projektbaum: Gruppen (Ordner wie "Kunde A") und Projekte mit verknüpften Ordnern.
//! Wird als JSON im App-Datenverzeichnis gespeichert.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Group,
    Project,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: String,
    pub parent_id: Option<String>,
    pub kind: NodeKind,
    pub name: String,
    /// Verknüpfte Ordner (nur bei Projekten). Der erste Ordner ist das Arbeitsverzeichnis.
    #[serde(default)]
    pub folders: Vec<String>,
    #[serde(default)]
    pub order: i64,
    /// Farbmarkierung (Schlüssel aus `src/colors.ts`, z. B. "blue"). Projekte ohne eigene
    /// Farbe erben die ihres nächsten farbigen Ordners.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Selbst gewähltes Logo (Bilddatei). Fehlt es, sucht `logo.rs` in den Ordnern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Store {
    #[serde(default)]
    pub nodes: Vec<Node>,
}

impl Store {
    pub fn load(path: &PathBuf) -> Store {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Schreibt atomar (erst temporäre Datei, dann umbenennen), damit bei einem
    /// Absturz nie eine halbe Datei übrig bleibt.
    pub fn save(&self, path: &PathBuf) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    pub fn project(&self, id: &str) -> Option<&Node> {
        self.nodes
            .iter()
            .find(|n| n.id == id && n.kind == NodeKind::Project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn farbe_optional_und_abwaertskompatibel() {
        // Alte projects.json ohne Farbe lädt weiter
        let alt = r#"{"nodes":[{"id":"a","parentId":null,"kind":"project","name":"Webshop","folders":[],"order":0}]}"#;
        let s: Store = serde_json::from_str(alt).unwrap();
        assert_eq!(s.nodes[0].color, None);
        // Ohne Farbe wird das Feld nicht geschrieben, `null` aus der Oberfläche wird zu None
        assert!(!serde_json::to_string(&s).unwrap().contains("color"));
        let mit: Node = serde_json::from_str(
            r#"{"id":"b","parentId":null,"kind":"group","name":"Kunde A","color":"blue"}"#,
        )
        .unwrap();
        assert_eq!(mit.color.as_deref(), Some("blue"));
        let ohne: Node = serde_json::from_str(
            r#"{"id":"c","parentId":null,"kind":"group","name":"Kunde B","color":null}"#,
        )
        .unwrap();
        assert_eq!(ohne.color, None);
    }
}
