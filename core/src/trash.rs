use std::fs;
use std::process::Command;

pub fn get_trash_size() -> Result<u64, String> {
    let home = match dirs::home_dir() {
        Some(h) => h,
        None => return Err("Home directory not found".to_string()),
    };

    let trash_path = home.join(".Trash");
    if trash_path.exists() {
        crate::get_path_size(&trash_path).map_err(|e| e.to_string())
    } else {
        Ok(0)
    }
}

pub fn move_to_trash(path: &str) -> Result<bool, String> {
    // Intercept special virtual paths
    if path.starts_with("docker:image:") {
        let id = path.replace("docker:image:", "");
        return Command::new("docker").arg("rmi").arg("-f").arg(&id).status().map(|s| s.success()).map_err(|e| e.to_string());
    } else if path.starts_with("docker:container:") {
        let id = path.replace("docker:container:", "");
        return Command::new("docker").arg("rm").arg("-f").arg(&id).status().map(|s| s.success()).map_err(|e| e.to_string());
    } else if path.starts_with("podman:image:") {
        let id = path.replace("podman:image:", "");
        return Command::new("podman").arg("rmi").arg("-f").arg(&id).status().map(|s| s.success()).map_err(|e| e.to_string());
    } else if path.starts_with("podman:container:") {
        let id = path.replace("podman:container:", "");
        return Command::new("podman").arg("rm").arg("-f").arg(&id).status().map(|s| s.success()).map_err(|e| e.to_string());
    } else if path.starts_with("nix:pkg:") {
        let pkg = path.replace("nix:pkg:", "");
        return Command::new("nix-env").arg("-e").arg(&pkg).status().map(|s| s.success()).map_err(|e| e.to_string());
    } else if path == "nix:gc:" {
        return Command::new("nix-collect-garbage").arg("-d").status().map(|s| s.success()).map_err(|e| e.to_string());
    }

    let home = match dirs::home_dir() {
        Some(h) => h,
        None => return Err("Home directory not found".to_string()),
    };

    let target_path = std::path::Path::new(path);
    if !target_path.exists() {
        return Ok(false);
    }

    // On macOS, prefer native Finder trash via AppleScript so items support
    // cross-volume moves and Finder's "Put Back" (Poner de vuelta).
    #[cfg(target_os = "macos")]
    {
        let escaped = path.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "tell application \"Finder\" to delete POSIX file \"{}\"",
            escaped
        );
        if let Ok(output) = Command::new("osascript").args(["-e", &script]).output() {
            if output.status.success() {
                return Ok(true);
            }
        }
    }

    // Fallback: direct move into ~/.Trash with collision-safe filename
    let trash_path = home.join(".Trash");
    let file_name = target_path.file_name().unwrap_or_default();

    let mut dest_path = trash_path.join(file_name);
    if dest_path.exists() {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let stem = target_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "item".to_string());
        let ext = target_path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        dest_path = trash_path.join(format!("{}_{}{}", stem, ts, ext));
    }

    fs::rename(target_path, dest_path).map_err(|e| format!("Failed to move to trash: {}", e))?;

    Ok(true)
}

pub fn empty_trash() -> Result<usize, String> {
    let home = dirs::home_dir().ok_or_else(|| "Home directory not found".to_string())?;
    let trash_path = home.join(".Trash");
    if !trash_path.exists() {
        return Ok(0);
    }
    let mut removed = 0usize;
    if let Ok(entries) = fs::read_dir(&trash_path) {
        for entry in entries.filter_map(|e| e.ok()) {
            let p = entry.path();
            let res = if p.is_dir() {
                fs::remove_dir_all(&p)
            } else {
                fs::remove_file(&p)
            };
            if res.is_ok() {
                removed += 1;
            }
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_trash_size() {
        let size = get_trash_size();
        assert!(size.is_ok());
    }
}
