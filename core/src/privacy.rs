use crate::{get_path_size, ScanResult};
use std::fs;

pub fn scan_privacy() -> Result<Vec<ScanResult>, String> {
    let mut results = Vec::new();
    let home = match dirs::home_dir() {
        Some(h) => h,
        None => return Err("Home directory not found".to_string()),
    };

    #[cfg(not(target_os = "windows"))]
    let browsers = vec![
        ("Safari History", home.join("Library/Safari/History.db")),
        (
            "Chrome History",
            home.join("Library/Application Support/Google/Chrome/Default/History"),
        ),
        (
            "Firefox History",
            home.join("Library/Application Support/Firefox/Profiles"),
        ),
    ];

    #[cfg(target_os = "windows")]
    let browsers = {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Local"));
        let roaming = std::env::var_os("APPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Roaming"));
        vec![
            (
                "Chrome History",
                local.join(r"Google\Chrome\User Data\Default\History"),
            ),
            (
                "Edge History",
                local.join(r"Microsoft\Edge\User Data\Default\History"),
            ),
            (
                "Brave History",
                local.join(r"BraveSoftware\Brave-Browser\User Data\Default\History"),
            ),
            (
                "Opera History",
                roaming.join(r"Opera Software\Opera Stable\History"),
            ),
            (
                "Firefox History",
                roaming.join(r"Mozilla\Firefox\Profiles"),
            ),
        ]
    };

    for (name, path) in browsers {
        if path.exists() {
            let size = get_path_size(&path).unwrap_or(0);
            results.push(ScanResult {
                name: name.to_string(),
                path: path.to_string_lossy().to_string(),
                size,
                is_directory: path.is_dir(),
                modified: path.metadata().ok().and_then(|m| m.modified().ok()),
                category: "Privacy".to_string(),
                scan_type: "Browser Data".to_string(),
            });
        }
    }

    Ok(results)
}

pub fn clean_privacy(path: &str) -> Result<bool, String> {
    let p = std::path::Path::new(path);
    if p.exists() {
        let res = if p.is_dir() {
            fs::remove_dir_all(p)
        } else {
            fs::remove_file(p)
        };
        res.map_err(|e| {
            #[cfg(target_os = "windows")]
            if e.kind() == std::io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32) {
                return "El archivo está en uso. Cierra el navegador e intenta de nuevo."
                    .to_string();
            }
            e.to_string()
        })?;
        Ok(true)
    } else {
        Ok(false)
    }
}
