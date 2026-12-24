use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct StartupItem {
    pub name: String,
    pub path: String,
    pub r#type: String,
    pub enabled: bool,
}

#[cfg(not(target_os = "windows"))]
mod unix_impl {
    use super::*;
    use std::fs;

    pub fn scan_startup_items() -> Result<Vec<StartupItem>, String> {
        let mut items = Vec::new();

        let search_dirs = vec![
            ("/Library/LaunchAgents", "LaunchAgent"),
            ("/Library/LaunchDaemons", "LaunchDaemon"),
        ];

        let home = dirs::home_dir().map(|h| h.join("Library/LaunchAgents"));
        let mut all_dirs = search_dirs
            .into_iter()
            .map(|(p, t)| (std::path::PathBuf::from(p), t))
            .collect::<Vec<_>>();

        if let Some(h) = home {
            all_dirs.push((h, "LaunchAgent"));
        }

        // Get disabled lists
        let uid = std::process::Command::new("id")
            .arg("-u")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_else(|_| "501".to_string());

        let gui_disabled = std::process::Command::new("launchctl")
            .arg("print-disabled")
            .arg(format!("gui/{}", uid))
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();

        let sys_disabled = std::process::Command::new("launchctl")
            .arg("print-disabled")
            .arg("system")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();

        let all_disabled_output = format!("{}\n{}", gui_disabled, sys_disabled);

        for (dir, item_type) in all_dirs {
            if !dir.exists() {
                continue;
            }

            if let Ok(entries) = fs::read_dir(&dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.ends_with(".plist") {
                        let label = name.replace(".plist", "");

                        // Check if disabled. If "label" => disabled is in the output, it's disabled.
                        let disabled_marker = format!("\"{}\" => disabled", label);
                        let is_disabled = all_disabled_output.contains(&disabled_marker);

                        items.push(StartupItem {
                            name,
                            path: entry.path().to_string_lossy().to_string(),
                            r#type: item_type.to_string(),
                            enabled: !is_disabled,
                        });
                    }
                }
            }
        }

        Ok(items)
    }

    pub fn toggle_startup_item(path: &str, enable: bool) -> Result<bool, String> {
        let flag = if enable { "load" } else { "unload" };

        let output = std::process::Command::new("launchctl")
            .arg(flag)
            .arg("-w") // writes to the overrides database
            .arg(path)
            .output()
            .map_err(|e| format!("Failed to run launchctl: {}", e))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("launchctl error: {}", err));
        }

        Ok(true)
    }
}

#[cfg(target_os = "windows")]
mod win_impl {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RegType};
    use winreg::{RegKey, RegValue};

    const HKCU_RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const HKLM_RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
    const HKCU_APPROVED_RUN: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const HKLM_APPROVED_RUN: &str =
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const HKCU_APPROVED_FOLDER: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";

    fn is_approved_enabled(hive: winreg::HKEY, approved_path: &str, name: &str) -> bool {
        let root = RegKey::predef(hive);
        let Ok(key) = root.open_subkey(approved_path) else {
            return true;
        };
        let Ok(val) = key.get_raw_value(name) else {
            return true;
        };
        // In Windows StartupApproved, odd first byte (e.g. 0x03) means disabled; even (0x02/0x06) means enabled.
        !val.bytes.first().map(|b| b % 2 == 1).unwrap_or(false)
    }

    fn set_approved_enabled(
        hive: winreg::HKEY,
        approved_path: &str,
        name: &str,
        enable: bool,
    ) -> Result<bool, String> {
        let root = RegKey::predef(hive);
        let (key, _) = root
            .create_subkey(approved_path)
            .map_err(|e| format!("No se pudo abrir la clave de inicio: {}", e))?;
        let mut bytes = vec![0u8; 12];
        bytes[0] = if enable { 0x02 } else { 0x03 };
        let value = RegValue {
            vtype: RegType::REG_BINARY,
            bytes,
        };
        key.set_raw_value(name, &value)
            .map_err(|e| format!("No se pudo actualizar el estado de inicio: {}", e))?;
        Ok(true)
    }

    pub fn scan_startup_items() -> Result<Vec<StartupItem>, String> {
        let mut items = Vec::new();

        for (hive, run_path, approved_path, prefix, item_type) in [
            (
                HKEY_CURRENT_USER,
                HKCU_RUN,
                HKCU_APPROVED_RUN,
                "HKCU\\Run::",
                "Registry (HKCU)",
            ),
            (
                HKEY_LOCAL_MACHINE,
                HKLM_RUN,
                HKLM_APPROVED_RUN,
                "HKLM\\Run::",
                "Registry (HKLM)",
            ),
        ] {
            let root = RegKey::predef(hive);
            if let Ok(key) = root.open_subkey(run_path) {
                for (name, _) in key.enum_values().filter_map(|v| v.ok()) {
                    let enabled = is_approved_enabled(hive, approved_path, &name);
                    items.push(StartupItem {
                        name: name.clone(),
                        path: format!("{}{}", prefix, name),
                        r#type: item_type.to_string(),
                        enabled,
                    });
                }
            }
        }

        if let Some(roaming) = std::env::var_os("APPDATA").map(PathBuf::from) {
            let startup_dir = roaming.join(r"Microsoft\Windows\Start Menu\Programs\Startup");
            if let Ok(entries) = fs::read_dir(&startup_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.eq_ignore_ascii_case("desktop.ini") {
                        continue;
                    }
                    let enabled = is_approved_enabled(HKEY_CURRENT_USER, HKCU_APPROVED_FOLDER, &name);
                    items.push(StartupItem {
                        name,
                        path: entry.path().to_string_lossy().to_string(),
                        r#type: "Startup Folder".to_string(),
                        enabled,
                    });
                }
            }
        }

        Ok(items)
    }

    pub fn toggle_startup_item(path: &str, enable: bool) -> Result<bool, String> {
        if let Some(name) = path.strip_prefix("HKCU\\Run::") {
            return set_approved_enabled(HKEY_CURRENT_USER, HKCU_APPROVED_RUN, name, enable);
        }
        if let Some(name) = path.strip_prefix("HKLM\\Run::") {
            return set_approved_enabled(HKEY_LOCAL_MACHINE, HKLM_APPROVED_RUN, name, enable);
        }
        if let Some(file_name) = Path::new(path).file_name().and_then(|n| n.to_str()) {
            return set_approved_enabled(HKEY_CURRENT_USER, HKCU_APPROVED_FOLDER, file_name, enable);
        }
        Err("Elemento de inicio no reconocido".to_string())
    }
}

#[cfg(not(target_os = "windows"))]
pub use unix_impl::{scan_startup_items, toggle_startup_item};
#[cfg(target_os = "windows")]
pub use win_impl::{scan_startup_items, toggle_startup_item};
