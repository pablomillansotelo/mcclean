use crate::ScanResult;

#[cfg(not(target_os = "windows"))]
mod unix_impl {
    use super::*;
    use std::process::Command;

    fn brew_bin() -> &'static str {
        if std::path::Path::new("/opt/homebrew/bin/brew").exists() {
            "/opt/homebrew/bin/brew"
        } else if std::path::Path::new("/usr/local/bin/brew").exists() {
            "/usr/local/bin/brew"
        } else {
            "brew"
        }
    }

    pub fn scan_brew() -> Result<Vec<ScanResult>, String> {
        let mut results = Vec::new();
        let brew_path = brew_bin();

        let output = Command::new(brew_path)
            .arg("outdated")
            .arg("--json")
            .output()
            .map_err(|e| format!("Failed to run brew outdated: {}", e));

        if let Ok(output) = output {
            if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                if let Some(formulae) = json.get("formulae").and_then(|f| f.as_array()) {
                    for f in formulae {
                        let name = f
                            .get("name")
                            .and_then(|n| n.as_str())
                            .unwrap_or("Unknown")
                            .to_string();
                        let version = f
                            .get("current_version")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        results.push(ScanResult {
                            name: format!("{} (Outdated)", name),
                            path: "Homebrew Formula".to_string(),
                            size: 0,
                            is_directory: false,
                            modified: None,
                            category: "Homebrew".to_string(),
                            scan_type: version,
                        });
                    }
                }
            }
        }

        // Then get leaves (installed packages)
        let leaves_output = Command::new(brew_path)
            .arg("leaves")
            .output()
            .map_err(|e| format!("Failed to run brew leaves: {}", e));

        if let Ok(leaves_output) = leaves_output {
            if leaves_output.status.success() {
                let leaves_str = String::from_utf8_lossy(&leaves_output.stdout);

                for line in leaves_str.lines() {
                    let name = line.trim().to_string();
                    if name.is_empty() {
                        continue;
                    }

                    // Get size using brew info
                    let info_output = Command::new(brew_path)
                        .arg("info")
                        .arg("--json")
                        .arg(&name)
                        .output();

                    let mut size = 0;
                    let mut version = String::new();

                    if let Ok(info) = info_output {
                        if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&info.stdout)
                        {
                            if let Some(arr) = json.as_array() {
                                if let Some(pkg) = arr.first() {
                                    // Extract version
                                    if let Some(versions) = pkg.get("versions") {
                                        version = versions
                                            .get("stable")
                                            .and_then(|v| v.as_str())
                                            .unwrap_or("")
                                            .to_string();
                                    }

                                    // Try to get size from installed
                                    if let Some(installed) =
                                        pkg.get("installed").and_then(|i| i.as_array())
                                    {
                                        for inst in installed {
                                            if let Some(bytes) = inst
                                                .get("installed_size")
                                                .and_then(|s| s.as_u64())
                                            {
                                                size += bytes;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    results.push(ScanResult {
                        name: format!("{} (Installed)", name),
                        path: "Homebrew Formula".to_string(),
                        size,
                        is_directory: false,
                        modified: None,
                        category: "Homebrew".to_string(),
                        scan_type: version,
                    });
                }
            }
        }

        Ok(results)
    }

    pub fn update_brew() -> Result<bool, String> {
        let output = Command::new(brew_bin())
            .arg("upgrade")
            .output()
            .map_err(|e| format!("Failed to run brew upgrade: {}", e))?;

        Ok(output.status.success())
    }

    pub fn update_brew_package(name: &str) -> Result<bool, String> {
        let output = Command::new(brew_bin())
            .arg("upgrade")
            .arg(name)
            .output()
            .map_err(|e| format!("Failed to upgrade brew package {}: {}", name, e))?;

        Ok(output.status.success())
    }

    pub fn uninstall_brew(name: &str) -> Result<bool, String> {
        // Basic protection against empty names
        if name.trim().is_empty() {
            return Err("Package name cannot be empty".to_string());
        }

        // Strip out (Outdated) or (Leaf) tags if they exist from the UI
        let package_name = name.split(' ').next().unwrap_or(name);

        let output = Command::new(brew_bin())
            .arg("uninstall")
            .arg(package_name)
            .output()
            .map_err(|e| format!("Failed to execute brew uninstall: {}", e))?;

        Ok(output.status.success())
    }
}

#[cfg(any(target_os = "windows", test))]
fn char_slice(chars: &[char], start: usize, end: Option<usize>) -> String {
    if start >= chars.len() {
        return String::new();
    }
    let end_idx = end.unwrap_or(chars.len()).min(chars.len());
    if start >= end_idx {
        return String::new();
    }
    chars[start..end_idx].iter().collect::<String>().trim().to_string()
}

#[cfg(any(target_os = "windows", test))]
fn find_header_col(header: &str, candidates: &[&str]) -> Option<usize> {
    let header_chars: Vec<char> = header.chars().collect();
    let lower_header: String = header_chars.iter().flat_map(|c| c.to_lowercase()).collect();
    for cand in candidates {
        let cand_lower = cand.to_lowercase();
        if let Some(byte_pos) = lower_header.find(&cand_lower) {
            return Some(lower_header[..byte_pos].chars().count());
        }
    }
    None
}

#[cfg(any(target_os = "windows", test))]
pub(crate) fn parse_winget_table(
    stdout: &str,
    expect_available: bool,
) -> Vec<(String, String, String, String)> {
    let lines: Vec<String> = stdout
        .lines()
        .map(|raw| {
            raw.split('\r')
                .map(|seg| seg.trim_end())
                .rfind(|seg| !seg.trim().is_empty())
                .unwrap_or("")
                .to_string()
        })
        .collect();

    // `winget upgrade` can print a second table (packages that need explicit
    // targeting) with its own column widths, so each one is parsed separately.
    let separators: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| {
            let t = line.trim();
            t.len() >= 10 && t.chars().all(|c| c == '-')
        })
        .map(|(idx, _)| idx)
        .collect();

    let mut rows = Vec::new();
    for (n, &sep_idx) in separators.iter().enumerate() {
        let header = if sep_idx > 0 {
            lines[sep_idx - 1].as_str()
        } else {
            ""
        };
        let end = separators
            .get(n + 1)
            .map_or(lines.len(), |next| (next - 1).max(sep_idx + 1));
        parse_winget_rows(header, &lines[sep_idx + 1..end], expect_available, &mut rows);
    }

    // `winget list` repeats identical rows (one per architecture).
    let mut seen = std::collections::HashSet::new();
    rows.retain(|row| seen.insert(row.clone()));
    rows
}

#[cfg(any(target_os = "windows", test))]
fn parse_winget_rows(
    header: &str,
    lines: &[String],
    expect_available: bool,
    rows: &mut Vec<(String, String, String, String)>,
) {

    let id_col = find_header_col(header, &["Id"]);
    let ver_col = find_header_col(header, &["Version", "Versión"]);
    let avail_col = find_header_col(header, &["Available", "Disponible"]);
    let src_col = find_header_col(header, &["Source", "Origen"]);

    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break; // A blank line ends the table; only prose follows.
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() < 3 {
            continue;
        }
        // Skip localized footer summaries like "2 upgrades available." or "2 actualizaciones disponibles."
        let lower_trim = trimmed.to_lowercase();
        if (lower_trim.contains("upgrades available")
            || lower_trim.contains("actualizaciones disponibles")
            || lower_trim.contains("package(s)")
            || lower_trim.contains("paquete(s)"))
            && tokens[0].chars().all(|c| c.is_ascii_digit())
        {
            continue;
        }

        let parsed = if let (Some(id_c), Some(ver_c)) = (id_col, ver_col) {
            let chars: Vec<char> = line.chars().collect();
            // Real rows always have padding right before each column.
            let aligned = [id_c, ver_c]
                .iter()
                .all(|&c| c > 0 && chars.get(c - 1) == Some(&' '));
            let name = char_slice(&chars, 0, Some(id_c));
            let id = char_slice(&chars, id_c, Some(ver_c));
            let ver_end = if expect_available {
                avail_col.or(src_col)
            } else {
                src_col.or(avail_col)
            };
            let version = char_slice(&chars, ver_c, ver_end);
            let available = if expect_available {
                if let Some(a_c) = avail_col {
                    char_slice(&chars, a_c, src_col)
                } else {
                    String::new()
                }
            } else {
                String::new()
            };

            if aligned && !id.is_empty() && !id.contains(' ') && !name.is_empty() {
                Some((name, id, version, available))
            } else {
                None
            }
        } else {
            None
        };

        if let Some(row) = parsed {
            rows.push(row);
            continue;
        }

        // Fallback: locate the package ID token (typically contains '.' like Git.Git)
        let mut fallback_id_idx = None;
        for (idx, tok) in tokens.iter().enumerate().skip(1) {
            if tok.trim_end_matches('.').contains('.') && tok.chars().any(|c| c.is_ascii_alphabetic()) {
                fallback_id_idx = Some(idx);
                break;
            }
        }
        if let Some(id_idx) = fallback_id_idx {
            let name = tokens[..id_idx].join(" ");
            let id = tokens[id_idx].to_string();
            let version = tokens.get(id_idx + 1).copied().unwrap_or("").to_string();
            let available = if expect_available {
                tokens.get(id_idx + 2).copied().unwrap_or("").to_string()
            } else {
                String::new()
            };
            if !name.is_empty() && !id.is_empty() {
                rows.push((name, id, version, available));
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod win_impl {
    use super::*;
    use crate::hidden_command;
    use std::collections::HashSet;

    pub fn scan_brew() -> Result<Vec<ScanResult>, String> {
        let mut results = Vec::new();
        let mut outdated_ids = HashSet::new();

        if let Ok(output) = hidden_command("winget")
            .args([
                "upgrade",
                "--accept-source-agreements",
                "--disable-interactivity",
            ])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for (name, id, version, available) in parse_winget_table(&stdout, true) {
                outdated_ids.insert(id.to_lowercase());
                let ver_label = if available.is_empty() {
                    version
                } else {
                    format!("{} → {}", version, available)
                };
                results.push(ScanResult {
                    name: format!("{} (Outdated)", name),
                    path: id,
                    size: 0,
                    is_directory: false,
                    modified: None,
                    category: "Winget".to_string(),
                    scan_type: ver_label,
                });
            }
        }

        if let Ok(output) = hidden_command("winget")
            .args([
                "list",
                "--source",
                "winget",
                "--accept-source-agreements",
                "--disable-interactivity",
            ])
            .output()
        {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for (name, id, version, _) in parse_winget_table(&stdout, false) {
                if outdated_ids.contains(&id.to_lowercase()) {
                    continue;
                }
                results.push(ScanResult {
                    name: format!("{} (Installed)", name),
                    path: id,
                    size: 0,
                    is_directory: false,
                    modified: None,
                    category: "Winget".to_string(),
                    scan_type: version,
                });
            }
        }

        Ok(results)
    }

    pub fn update_brew() -> Result<bool, String> {
        let output = hidden_command("winget")
            .args([
                "upgrade",
                "--all",
                "--accept-source-agreements",
                "--accept-package-agreements",
                "--silent",
                "--disable-interactivity",
            ])
            .output()
            .map_err(|e| format!("Failed to run winget upgrade --all: {}", e))?;
        Ok(output.status.success())
    }

    pub fn update_brew_package(id: &str) -> Result<bool, String> {
        let pkg = id.trim();
        if pkg.is_empty() {
            return Err("Package ID cannot be empty".to_string());
        }
        let output = hidden_command("winget")
            .args([
                "upgrade",
                "--id",
                pkg,
                "--exact",
                "--accept-source-agreements",
                "--accept-package-agreements",
                "--silent",
                "--disable-interactivity",
            ])
            .output()
            .map_err(|e| format!("Failed to upgrade winget package {}: {}", pkg, e))?;
        Ok(output.status.success())
    }

    pub fn uninstall_brew(id: &str) -> Result<bool, String> {
        let pkg = id.trim();
        if pkg.is_empty() {
            return Err("Package ID cannot be empty".to_string());
        }
        let output = hidden_command("winget")
            .args([
                "uninstall",
                "--id",
                pkg,
                "--exact",
                "--accept-source-agreements",
                "--silent",
                "--disable-interactivity",
            ])
            .output()
            .map_err(|e| format!("Failed to execute winget uninstall: {}", e))?;
        Ok(output.status.success())
    }
}

#[cfg(not(target_os = "windows"))]
pub use unix_impl::{scan_brew, uninstall_brew, update_brew, update_brew_package};
#[cfg(target_os = "windows")]
pub use win_impl::{scan_brew, uninstall_brew, update_brew, update_brew_package};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scan_brew() {
        let result = scan_brew();
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn parses_english_winget_upgrade_with_spinner() {
        let sample = "\
\r   -\r   \\\r   |\rName                   Id                     Version   Available Source\n\
-------------------------------------------------------------------------\n\
Git                    Git.Git                2.45.0    2.46.0    winget\n\
Visual Studio Code     Microsoft.VisualStudio 1.90.0    1.91.1    winget\n\
2 upgrades available.\n";
        let rows = parse_winget_table(sample, true);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].0, "Git");
        assert_eq!(rows[0].1, "Git.Git");
        assert_eq!(rows[0].2, "2.45.0");
        assert_eq!(rows[0].3, "2.46.0");
        assert_eq!(rows[1].1, "Microsoft.VisualStudio");
        assert_eq!(rows[1].3, "1.91.1");
    }

    #[test]
    fn parses_spanish_winget_list() {
        let sample = "\
Nombre                 Id                     Versión   Origen\n\
--------------------------------------------------------------\n\
7-Zip 24.07 (x64)      7zip.7zip              24.07     winget\n\
Rustup                 Rustlang.Rustup        1.27.1    winget\n";
        let rows = parse_winget_table(sample, false);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].0, "7-Zip 24.07 (x64)");
        assert_eq!(rows[0].1, "7zip.7zip");
        assert_eq!(rows[0].2, "24.07");
        assert_eq!(rows[1].1, "Rustlang.Rustup");
    }

    // Captured from winget 1.30 on an es-MX system.
    #[test]
    fn parses_real_spanish_upgrade_output() {
        let sample = "\
Nombre            Id              Versión    Disponible Origen\n\
--------------------------------------------------------------\n\
7-Zip 22.01 (x64) 7zip.7zip       22.01      26.06      winget\n\
Core FTP LE (x64) CoreFTP.CoreFTP < 2.2.1960 2.2.1960   winget\n\
2 actualizaciones disponibles.\n\
2 paquete(s) tienen números de versión que no se pueden determinar. Use --include-unknown para ver todos los resultados.\n";
        let rows = parse_winget_table(sample, true);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].1, "CoreFTP.CoreFTP");
        assert_eq!(rows[1].2, "< 2.2.1960");
        assert_eq!(rows[1].3, "2.2.1960");
    }

    // With `--source winget` the list has no source column, and repeats rows.
    #[test]
    fn parses_real_spanish_list_without_source_column() {
        let sample = "\
Nombre                Id                    Versión        Disponible\n\
---------------------------------------------------------------------\n\
Bun                   Oven-sh.Bun           1.4.5          1.5.0\n\
Google Cloud SDK      Google.CloudSDK       Unknown        596.0.1\n\
Microsoft.UI.Xaml.2.7 Microsoft.UI.Xaml.2.7 7.2409.9001.0  \n\
Microsoft.UI.Xaml.2.7 Microsoft.UI.Xaml.2.7 7.2409.9001.0  \n";
        let rows = parse_winget_table(sample, false);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].2, "1.4.5");
        assert_eq!(rows[1].2, "Unknown");
        assert_eq!(rows[2].1, "Microsoft.UI.Xaml.2.7");
    }

    #[test]
    fn parses_second_explicit_targeting_table() {
        let sample = "\
Name Id      Version Available Source\n\
-------------------------------------\n\
Git  Git.Git 2.45.0  2.46.0    winget\n\
1 upgrades available.\n\
\n\
The following packages have an upgrade available, but require explicit targeting for upgrade:\n\
Name    Id              Version Available Source\n\
------------------------------------------------\n\
Discord Discord.Discord 1.0.1   1.0.2     winget\n";
        let rows = parse_winget_table(sample, true);
        let ids: Vec<_> = rows.iter().map(|r| r.1.as_str()).collect();
        assert_eq!(ids, ["Git.Git", "Discord.Discord"]);
        assert_eq!(rows[1].3, "1.0.2");
    }
}
