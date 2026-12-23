use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use crate::{get_path_size, ScanResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanedAppData {
    pub name: String,
    pub path: String,
    pub location: String,
    pub size: u64,
}

const MIN_ORPHAN_BYTES: u64 = 5 * 1024 * 1024; // 5 MB

const SYSTEM_PREFIXES: &[&str] = &[
    "com.apple.",
    "group.com.apple.",
    "apple",
    "addressbook",
    "callhistory",
    "clouddocs",
    "cloudkit",
    "coredata",
    "crashreporter",
    "differentialprivacy",
    "dock",
    "facetime",
    "fileprovider",
    "geoservices",
    "handoff",
    "icloud",
    "identityservices",
    "knowledge",
    "launchservices",
    "mail",
    "mediaanalysisd",
    "messages",
    "mobilesync",
    "passkit",
    "photos",
    "preferences",
    "quicklook",
    "safari",
    "siri",
    "spotlight",
    "syncservices",
    "system",
    "wallpaper",
    "webkit",
    "windowserver",
];

fn extract_bundle_id(app_path: &Path) -> Option<String> {
    let plist_path = app_path.join("Contents/Info.plist");
    let content = fs::read_to_string(plist_path).ok()?;
    let key_idx = content.find("<key>CFBundleIdentifier</key>")?;
    let after_key = &content[key_idx..];
    let start = after_key.find("<string>")? + "<string>".len();
    let end = after_key[start..].find("</string>")?;
    Some(after_key[start..start + end].trim().to_lowercase())
}

fn collect_installed_app_tokens() -> HashSet<String> {
    let mut tokens = HashSet::new();
    let mut app_dirs = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
        PathBuf::from("/System/Applications/Utilities"),
    ];
    if let Some(home) = dirs::home_dir() {
        app_dirs.push(home.join("Applications"));
    }

    for dir in app_dirs {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("app") {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        let lower = stem.to_lowercase();
                        tokens.insert(lower.clone());
                        // Also add compact version without spaces (e.g. "Google Chrome" -> "googlechrome", "chrome")
                        tokens.insert(lower.replace(' ', ""));
                        for word in lower.split_whitespace() {
                            if word.len() >= 4 {
                                tokens.insert(word.to_string());
                            }
                        }
                    }
                    if let Some(bid) = extract_bundle_id(&path) {
                        tokens.insert(bid.clone());
                        for part in bid.split('.') {
                            if part.len() >= 4 && !matches!(part, "com" | "org" | "net" | "app" | "desktop" | "macos") {
                                tokens.insert(part.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    tokens
}

fn is_system_or_installed(folder_name: &str, installed_tokens: &HashSet<String>) -> bool {
    let lower = folder_name.to_lowercase();
    if lower.starts_with('.') {
        return true;
    }
    for prefix in SYSTEM_PREFIXES {
        if lower.starts_with(prefix) || lower.contains(&format!(".{}", prefix)) {
            return true;
        }
    }
    // Check direct or substring match against installed apps & bundle IDs
    let compact = lower.replace([' ', '-', '_'], "");
    for tok in installed_tokens {
        if tok.len() >= 4 && (lower == *tok || lower.contains(tok.as_str()) || compact.contains(tok.as_str())) {
            return true;
        }
    }
    false
}

/// Scans `~/Library/Application Support`, `~/Library/Caches`, and `~/Library/Containers`
/// for heavy folders (>= 5 MB) that do not match any currently installed application
/// or macOS system service.
pub fn scan_orphaned_app_data() -> Result<Vec<OrphanedAppData>, String> {
    let home = dirs::home_dir().ok_or_else(|| "Home directory not found".to_string())?;
    let installed_tokens = collect_installed_app_tokens();

    let locations = [
        ("Application Support", home.join("Library/Application Support")),
        ("Caches", home.join("Library/Caches")),
        ("Containers", home.join("Library/Containers")),
    ];

    let mut orphans = Vec::new();
    for (loc_label, dir) in locations {
        if !dir.exists() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry.file_name().to_string_lossy().to_string();
                if is_system_or_installed(&name, &installed_tokens) {
                    continue;
                }
                let path = entry.path();
                let size = get_path_size(&path).unwrap_or(0);
                if size >= MIN_ORPHAN_BYTES {
                    orphans.push(OrphanedAppData {
                        name,
                        path: path.to_string_lossy().to_string(),
                        location: loc_label.to_string(),
                        size,
                    });
                }
            }
        }
    }

    orphans.sort_by(|a, b| b.size.cmp(&a.size));
    Ok(orphans)
}

pub fn scan_apps() -> Result<Vec<ScanResult>, String> {
    let mut results = Vec::new();
    let app_dirs = vec![
        PathBuf::from("/Applications"),
        dirs::home_dir().map(|h| h.join("Applications")).unwrap_or_default(),
    ];

    for dir in app_dirs {
        if !dir.exists() {
            continue;
        }

        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("app") {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                    let metadata = entry.metadata().ok();
                    let modified = metadata.as_ref().and_then(|m| m.modified().ok());
                    let size = get_path_size(&path).unwrap_or(0);

                    results.push(ScanResult {
                        name,
                        path: path.to_string_lossy().to_string(),
                        size,
                        is_directory: true,
                        modified,
                        category: "Applications".to_string(),
                        scan_type: "App".to_string(),
                    });
                }
            }
        }
    }

    results.sort_by(|a, b| b.size.cmp(&a.size));
    Ok(results)
}

pub fn find_associated_files(app_name: &str) -> Result<Vec<String>, String> {
    let mut results = Vec::new();
    let home = match dirs::home_dir() {
        Some(h) => h,
        None => return Err("Home directory not found".to_string()),
    };

    let name_without_ext = app_name.trim_end_matches(".app");
    let name_lower = name_without_ext.to_lowercase();

    let search_dirs = vec![
        home.join("Library/Application Support"),
        home.join("Library/Caches"),
        home.join("Library/Preferences"),
        home.join("Library/Logs"),
        home.join("Library/Saved Application State"),
        home.join("Library/Containers"),
    ];

    for dir in search_dirs {
        if !dir.exists() {
            continue;
        }

        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let file_name = entry.file_name().to_string_lossy().to_lowercase();
                if file_name.contains(&name_lower) {
                    results.push(entry.path().to_string_lossy().to_string());
                }
            }
        }
    }

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_apps() {
        let result = scan_apps();
        assert!(result.is_ok());
    }
}
