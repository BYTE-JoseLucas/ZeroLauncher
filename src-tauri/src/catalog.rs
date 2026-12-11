use crate::models::{Catalog, EmulatorCatalogEntry};
use std::time::Duration;

const EMBEDDED_CATALOG_JSON: &str = include_str!("../resources/catalog.json");

pub fn load_embedded_catalog() -> Result<Catalog, String> {
    serde_json::from_str::<Catalog>(EMBEDDED_CATALOG_JSON)
        .map_err(|e| format!("Falha ao ler catalog.json embutido: {}", e))
}

pub async fn load_catalog(remote_url: Option<&str>) -> Result<Catalog, String> {
    if let Some(url) = remote_url {
        let trimmed = url.trim();
        if !trimmed.is_empty() && (trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .user_agent("ZeroLauncher/0.1.0")
                .build()
                .map_err(|e| e.to_string())?;

            if let Ok(resp) = client.get(trimmed).send().await {
                if resp.status().is_success() {
                    if let Ok(remote_catalog) = resp.json::<Catalog>().await {
                        if !remote_catalog.emulators.is_empty() {
                            return Ok(remote_catalog);
                        }
                    }
                }
            }
        }
    }

    load_embedded_catalog()
}

pub fn find_emulator_entry<'a>(
    catalog: &'a Catalog,
    emulator_id: &str,
) -> Result<&'a EmulatorCatalogEntry, String> {
    catalog
        .emulators
        .iter()
        .find(|e| e.id == emulator_id)
        .ok_or_else(|| format!("Emulador '{}' não encontrado no catálogo.", emulator_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embedded_catalog_parses_and_validates_all_regexes() {
        let catalog = load_embedded_catalog().expect("catalog.json must parse");
        assert_eq!(catalog.emulators.len(), 20);
        for emu in &catalog.emulators {
            assert!(
                matches!(emu.tier.as_deref(), Some("S") | Some("A") | Some("B")),
                "invalid tier for {}",
                emu.id
            );
            assert!(
                emu.rating.unwrap_or(0.0) >= 7.0,
                "missing rating for {}",
                emu.id
            );
            assert!(
                emu.pros.as_deref().map_or(false, |s| !s.is_empty()),
                "missing pros for {}",
                emu.id
            );
            assert!(
                emu.cons.as_deref().map_or(false, |s| !s.is_empty()),
                "missing cons for {}",
                emu.id
            );
            regex::Regex::new(&emu.asset_pattern)
                .unwrap_or_else(|e| panic!("invalid asset_pattern for {}: {}", emu.id, e));
        }
    }
}
