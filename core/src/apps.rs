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

#[cfg(not(target_os = "windows"))]
mod unix_impl {
    use super::*;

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
                                if part.len() >= 4
                                    && !matches!(
                                        part,
                                        "com" | "org" | "net" | "app" | "desktop" | "macos"
                                    )
                                {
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
            if tok.len() >= 4
                && (lower == *tok || lower.contains(tok.as_str()) || compact.contains(tok.as_str()))
            {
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
            dirs::home_dir()
                .map(|h| h.join("Applications"))
                .unwrap_or_default(),
        ];

        for dir in app_dirs {
            if !dir.exists() {
                continue;
            }

            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("app") {
                        let name = path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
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

    pub fn uninstall_app(path: &str, _name: &str) -> Result<bool, String> {
        crate::trash::move_to_trash(path)
    }
}

#[cfg(target_os = "windows")]
mod win_impl {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    const UNINSTALL_KEYS: &[(winreg::HKEY, &str)] = &[
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];

    const WIN_SYSTEM_FOLDERS: &[&str] = &[
        "microsoft",
        "windows",
        "packages",
        "temp",
        "crashdumps",
        "d3dscache",
        "programs",
        "connecteddevicesplatform",
        "comms",
        "dbg",
        "publishers",
        "peerdistrepub",
        "virtualstore",
        "squirreltemp",
        "elevateddiagnostics",
        "cef",
        "webview2",
        "ebwebview",
        "fontconfig",
        "low",
        "windowsapps",
        "cache",
        "nvidia",
        "intel",
        "amd",
    ];

    /// Live data of command-line tools and runtimes. They rarely have an uninstall
    /// entry, so they would look orphaned; `wsl` even holds the Linux disks.
    const TOOL_DATA_FOLDERS: &[&str] = &[
        "wsl", "docker", "containers", "podman", "npm", "npm-cache", "pnpm", "pnpm-cache",
        "pnpm-state", "pnpm-store", "yarn", "bun", "deno", "fnm", "fnm_multishells", "nvm",
        "node-gyp", "uv", "pip", "pypoetry", "pypa", "virtualenv", "go-build", "gopls", "cargo",
        "rustup", "nuget", "gradle", "android", "ms-playwright", "ms-playwright-go", "gcloud",
        "github cli", "powershell", "nvim", "nvim-data",
    ];

    /// Whether a (lowercase) AppData folder belongs to Windows, a developer tool
    /// or anything currently installed.
    fn is_known_folder(lower: &str, installed_tokens: &HashSet<String>) -> bool {
        if lower.starts_with('.')
            || WIN_SYSTEM_FOLDERS.contains(&lower)
            || TOOL_DATA_FOLDERS.contains(&lower)
        {
            return true;
        }
        let compact = lower.replace([' ', '-', '_', '.'], "");
        installed_tokens.iter().any(|tok| {
            // Short names ("Zed") must match exactly; longer ones may be a part.
            lower == tok
                || (tok.len() >= 4 && (lower.contains(tok.as_str()) || compact.contains(tok.as_str())))
        })
    }

    fn local_app_data(home: &Path) -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Local"))
    }

    fn roaming_app_data(home: &Path) -> PathBuf {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join("AppData").join("Roaming"))
    }

    fn is_safe_install_location(loc: &Path) -> bool {
        if !loc.is_dir() {
            return false;
        }
        let norm = loc
            .to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase();
        if norm.len() <= 3 {
            return false;
        }
        if matches!(
            norm.as_str(),
            r"c:\windows" | r"c:\program files" | r"c:\program files (x86)" | r"c:\users"
        ) {
            return false;
        }
        if let Some(home) = dirs::home_dir() {
            let h = home
                .to_string_lossy()
                .replace('/', "\\")
                .trim_end_matches('\\')
                .to_lowercase();
            let local_progs = local_app_data(&home)
                .join("Programs")
                .to_string_lossy()
                .replace('/', "\\")
                .trim_end_matches('\\')
                .to_lowercase();
            if norm == h || norm == local_progs {
                return false;
            }
        }
        true
    }

    fn push_tokens(tokens: &mut HashSet<String>, raw: &str) {
        let lower = raw.trim().to_lowercase();
        if lower.len() < 3 {
            return;
        }
        tokens.insert(lower.clone());
        let compact = lower.replace([' ', '-', '_', '.'], "");
        if compact.len() >= 4 {
            tokens.insert(compact);
        }
        for word in lower.split(|c: char| !c.is_alphanumeric()) {
            if word.len() >= 4
                && !matches!(
                    word,
                    "inc" | "corp" | "ltd" | "llc" | "software" | "app" | "apps" | "desktop"
                )
            {
                tokens.insert(word.to_string());
            }
        }
    }

    pub fn scan_apps() -> Result<Vec<ScanResult>, String> {
        let mut results = Vec::new();
        let mut seen = HashSet::new();

        for &(hive, subkey_path) in UNINSTALL_KEYS {
            let root = RegKey::predef(hive);
            let Ok(uninstall_key) = root.open_subkey(subkey_path) else {
                continue;
            };
            for sub_name in uninstall_key.enum_keys().filter_map(|k| k.ok()) {
                let Ok(app_key) = uninstall_key.open_subkey(&sub_name) else {
                    continue;
                };
                if app_key.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1 {
                    continue;
                }
                let Ok(display_name) = app_key.get_value::<String, _>("DisplayName") else {
                    continue;
                };
                let display_name = display_name.trim().to_string();
                if display_name.is_empty() {
                    continue;
                }
                let dedup_key = display_name.to_lowercase();
                if !seen.insert(dedup_key) {
                    continue;
                }

                let install_loc = app_key
                    .get_value::<String, _>("InstallLocation")
                    .unwrap_or_default()
                    .trim()
                    .trim_matches('"')
                    .to_string();
                let uninstall_str = app_key
                    .get_value::<String, _>("UninstallString")
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                let estimated_kb = app_key.get_value::<u32, _>("EstimatedSize").unwrap_or(0) as u64;

                let (size, is_dir, modified, path) = if !install_loc.is_empty()
                    && is_safe_install_location(Path::new(&install_loc))
                {
                    let p = Path::new(&install_loc);
                    let meta = fs::metadata(p).ok();
                    let sz = if estimated_kb > 0 {
                        estimated_kb.saturating_mul(1024)
                    } else {
                        get_path_size(p).unwrap_or(0)
                    };
                    (sz, true, meta.and_then(|m| m.modified().ok()), install_loc)
                } else {
                    (
                        estimated_kb.saturating_mul(1024),
                        false,
                        None,
                        if !install_loc.is_empty() {
                            install_loc
                        } else {
                            uninstall_str
                        },
                    )
                };

                results.push(ScanResult {
                    name: display_name,
                    path,
                    size,
                    is_directory: is_dir,
                    modified,
                    category: "Applications".to_string(),
                    scan_type: "App".to_string(),
                });
            }
        }

        results.sort_by(|a, b| b.size.cmp(&a.size));
        Ok(results)
    }

    pub fn find_associated_files(app_name: &str) -> Result<Vec<String>, String> {
        let mut results = Vec::new();
        let home = dirs::home_dir().ok_or_else(|| "Home directory not found".to_string())?;
        let name_lower = app_name.trim().to_lowercase();
        if name_lower.len() < 3 {
            return Ok(results);
        }

        let search_dirs = [local_app_data(&home), roaming_app_data(&home)];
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

    pub fn scan_orphaned_app_data() -> Result<Vec<OrphanedAppData>, String> {
        let home = dirs::home_dir().ok_or_else(|| "Home directory not found".to_string())?;
        let mut installed_tokens = HashSet::new();

        for &(hive, subkey_path) in UNINSTALL_KEYS {
            let root = RegKey::predef(hive);
            let Ok(uninstall_key) = root.open_subkey(subkey_path) else {
                continue;
            };
            for sub_name in uninstall_key.enum_keys().filter_map(|k| k.ok()) {
                let Ok(app_key) = uninstall_key.open_subkey(&sub_name) else {
                    continue;
                };
                if let Ok(name) = app_key.get_value::<String, _>("DisplayName") {
                    push_tokens(&mut installed_tokens, &name);
                }
                if let Ok(publisher) = app_key.get_value::<String, _>("Publisher") {
                    push_tokens(&mut installed_tokens, &publisher);
                }
                if let Ok(loc) = app_key.get_value::<String, _>("InstallLocation") {
                    if let Some(dir_name) = Path::new(loc.trim().trim_matches('"'))
                        .file_name()
                        .and_then(|n| n.to_str())
                    {
                        push_tokens(&mut installed_tokens, dir_name);
                    }
                }
            }
        }

        for dir in [
            PathBuf::from(r"C:\Program Files"),
            PathBuf::from(r"C:\Program Files (x86)"),
            local_app_data(&home).join("Programs"),
        ] {
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let name = entry.file_name().to_string_lossy().to_string();
                    push_tokens(&mut installed_tokens, &name);
                }
            }
        }

        // Store / MSIX apps have no uninstall entry; their package folders are
        // named "Publisher.App_hash".
        if let Ok(entries) = fs::read_dir(local_app_data(&home).join("Packages")) {
            for entry in entries.filter_map(|e| e.ok()) {
                let folder = entry.file_name().to_string_lossy().to_string();
                let package = folder.split('_').next().unwrap_or_default();
                push_tokens(&mut installed_tokens, package);
            }
        }

        let locations = [
            ("LocalAppData", local_app_data(&home)),
            ("AppData", roaming_app_data(&home)),
        ];

        // Anything reachable through PATH is in use, installer or not.
        let path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();

        let mut orphans = Vec::new();
        for (loc_label, dir) in locations {
            if !dir.exists() {
                continue;
            }
            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    if path_dirs.iter().any(|p| p.starts_with(entry.path())) {
                        continue;
                    }
                    let name = entry.file_name().to_string_lossy().to_string();
                    let lower = name.to_lowercase();
                    if is_known_folder(&lower, &installed_tokens) {
                        continue;
                    }
                    let path = entry.path();
                    if !path.is_dir() {
                        continue;
                    }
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

    fn find_uninstall_string(path: &str, name: &str) -> Option<String> {
        // Several products can share one InstallLocation, so an exact name match
        // anywhere always wins over a folder match.
        let mut path_match = None;
        let target_name = name.trim().to_lowercase();
        let target_path = path.trim().replace('/', "\\").trim_end_matches('\\').to_lowercase();

        for &(hive, subkey_path) in UNINSTALL_KEYS {
            let root = RegKey::predef(hive);
            let Ok(uninstall_key) = root.open_subkey(subkey_path) else {
                continue;
            };
            for sub_name in uninstall_key.enum_keys().filter_map(|k| k.ok()) {
                let Ok(app_key) = uninstall_key.open_subkey(&sub_name) else {
                    continue;
                };
                let display_name = app_key
                    .get_value::<String, _>("DisplayName")
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase();
                let install_loc = app_key
                    .get_value::<String, _>("InstallLocation")
                    .unwrap_or_default()
                    .trim()
                    .trim_matches('"')
                    .replace('/', "\\")
                    .trim_end_matches('\\')
                    .to_lowercase();

                let name_matches = !target_name.is_empty() && display_name == target_name;
                // Only trust the folder when the caller has no name to go by.
                let path_matches = target_name.is_empty()
                    && !install_loc.is_empty()
                    && install_loc == target_path;
                if !name_matches && !path_matches {
                    continue;
                }

                let command = ["UninstallString", "QuietUninstallString"]
                    .iter()
                    .filter_map(|v| app_key.get_value::<String, _>(v).ok())
                    .map(|v| v.trim().to_string())
                    .find(|v| !v.is_empty());
                if command.is_some() {
                    if name_matches {
                        return command;
                    }
                    path_match = path_match.or(command);
                }
            }
        }
        path_match
    }

    /// Many installers register `C:\Program Files\App\uninst.exe /x` without
    /// quotes, which `cmd` would split at the first space.
    fn quote_program(command: &str, exists: impl Fn(&str) -> bool) -> String {
        if command.starts_with('"') {
            return command.to_string();
        }
        let lower = command.to_ascii_lowercase();
        for (idx, _) in lower.match_indices(".exe") {
            let end = idx + ".exe".len();
            let program = &command[..end];
            if program.contains(' ') && exists(program) {
                return format!("\"{}\"{}", program, &command[end..]);
            }
        }
        command.to_string()
    }

    pub fn uninstall_app(path: &str, name: &str) -> Result<bool, String> {
        if let Some(cmd_str) = find_uninstall_string(path, name) {
            // Keep interactive console/GUI visible so uninstallers can prompt the user
            // `raw_arg` is required: std escapes inner quotes as \", which cmd rejects.
            let command = quote_program(&cmd_str, |p| Path::new(p).is_file());
            let status = Command::new("cmd")
                .raw_arg(format!("/S /C \"{}\"", command))
                .status()
                .map_err(|e| format!("Failed to run uninstaller: {}", e))?;
            // 3010 / 1641: uninstalled, restart pending / started.
            return Ok(matches!(status.code(), Some(0 | 1641 | 3010)));
        }
        if is_safe_install_location(Path::new(path)) {
            return crate::trash::move_to_trash(path);
        }
        Err(format!("No uninstall command found for '{}'", name))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn quotes_unquoted_program_paths() {
            let exists = |p: &str| p == r"C:\Program Files\App\uninst.exe";
            assert_eq!(
                quote_program(r"C:\Program Files\App\uninst.exe /x", exists),
                r#""C:\Program Files\App\uninst.exe" /x"#
            );
            assert_eq!(
                quote_program("MsiExec.exe /X{GUID}", exists),
                "MsiExec.exe /X{GUID}"
            );
            assert_eq!(quote_program(r#""C:\a b\u.exe" /S"#, exists), r#""C:\a b\u.exe" /S"#);
        }

        #[test]
        fn live_app_data_is_not_orphaned() {
            let mut tokens = HashSet::new();
            for name in ["Zed", "Claude", "Google Chrome"] {
                push_tokens(&mut tokens, name);
            }
            for folder in ["wsl", "uv", "pnpm", "zed", "claude-data", "google"] {
                assert!(is_known_folder(folder, &tokens), "{folder}");
            }
            assert!(!is_known_folder("oldgame", &tokens));
            assert!(!is_known_folder("organized", &tokens));
        }

        #[test]
        fn shared_roots_are_never_install_locations() {
            assert!(!is_safe_install_location(Path::new(r"C:\")));
            assert!(!is_safe_install_location(Path::new(r"C:\Program Files\")));
            assert!(!is_safe_install_location(&dirs::home_dir().unwrap()));
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub use unix_impl::{find_associated_files, scan_apps, scan_orphaned_app_data, uninstall_app};
#[cfg(target_os = "windows")]
pub use win_impl::{find_associated_files, scan_apps, scan_orphaned_app_data, uninstall_app};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_apps() {
        let result = scan_apps();
        assert!(result.is_ok());
    }
}
