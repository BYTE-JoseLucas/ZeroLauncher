use crate::models::{Catalog, EmulatorCatalogEntry};
use crate::workspace::validate_console_id;
use std::time::Duration;

const EMBEDDED_CATALOG_JSON: &str = include_str!("../resources/catalog.json");
const MAX_CATALOG_BYTES: usize = 1024 * 1024; // 1 MiB

pub fn load_embedded_catalog() -> Result<Catalog, String> {
    serde_json::from_str::<Catalog>(EMBEDDED_CATALOG_JSON)
        .map_err(|e| format!("Falha ao ler catalog.json embutido: {}", e))
}

fn validate_remote_catalog(catalog: &Catalog) -> bool {
    if catalog.emulators.is_empty() {
        return false;
    }
    for emu in &catalog.emulators {
        if validate_console_id(&emu.id).is_err() {
            return false;
        }
        if emu.executable_name.is_empty()
            || emu.executable_name.contains('/')
            || emu.executable_name.contains('\\')
            || emu.executable_name.contains("..")
        {
            return false;
        }
        if let Some(ref dl) = emu.download_url {
            let t = dl.trim();
            if !t.is_empty() && !t.starts_with("https://") {
                return false;
            }
        }
        if let Some(ref api) = emu.api_base {
            let t = api.trim();
            if !t.is_empty() && !t.starts_with("https://") {
                return false;
            }
        }
    }
    true
}

pub async fn load_catalog(remote_url: Option<&str>) -> Result<Catalog, String> {
    if let Some(url) = remote_url {
        let trimmed = url.trim();
        // Require HTTPS strictly for remote catalogs to prevent MITM tampering
        if trimmed.starts_with("https://") {
            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .user_agent(concat!("ZeroLauncher/", env!("CARGO_PKG_VERSION")))
                .build()
                .map_err(|e| e.to_string())?;

            if let Ok(resp) = client.get(trimmed).send().await {
                if resp.status().is_success() {
                    let too_large = resp
                        .content_length()
                        .is_some_and(|len| len as usize > MAX_CATALOG_BYTES);
                    if !too_large {
                        if let Ok(bytes) = resp.bytes().await {
                            if bytes.len() <= MAX_CATALOG_BYTES {
                                if let Ok(remote_catalog) =
                                    serde_json::from_slice::<Catalog>(&bytes)
                                {
                                    if validate_remote_catalog(&remote_catalog) {
                                        return Ok(remote_catalog);
                                    }
                                }
                            }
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
                emu.pros.as_deref().is_some_and(|s| !s.is_empty()),
                "missing pros for {}",
                emu.id
            );
            assert!(
                emu.cons.as_deref().is_some_and(|s| !s.is_empty()),
                "missing cons for {}",
                emu.id
            );
            regex::Regex::new(&emu.asset_pattern)
                .unwrap_or_else(|e| panic!("invalid asset_pattern for {}: {}", emu.id, e));
        }
    }
}
