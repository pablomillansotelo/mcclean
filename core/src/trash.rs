#[cfg(not(target_os = "windows"))]
use std::fs;
use crate::hidden_command;

/// Shell operations pump window messages while they run. On the GUI thread that
/// would re-enter GPUI's event handling, so they always get a thread of their own.
#[cfg(target_os = "windows")]
fn on_shell_thread<T: Send>(f: impl FnOnce() -> T + Send) -> Result<T, String> {
    std::thread::scope(|s| s.spawn(f).join())
        .map_err(|_| "Shell operation failed unexpectedly".to_string())
}

/// Temp folders must keep existing: only their contents may be recycled.
#[cfg(target_os = "windows")]
fn is_temp_root(path: &std::path::Path) -> bool {
    let Ok(target) = path.canonicalize() else {
        return false;
    };
    [
        std::env::temp_dir(),
        std::path::PathBuf::from(r"C:\Windows\Temp"),
    ]
    .iter()
    .any(|t| t.canonicalize().is_ok_and(|t| t == target))
}

#[cfg(target_os = "windows")]
fn win_recycle(path: &str) -> Result<bool, String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
        FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW,
    };

    let normalized = path.replace('/', "\\");
    let cleaned = normalized.strip_prefix(r"\\?\").unwrap_or(&normalized);
    let mut wide: Vec<u16> = OsStr::new(cleaned).encode_wide().collect();
    wide.push(0);
    wide.push(0);

    // FOF_WANTNUKEWARNING: ask before permanently deleting anything that does
    // not fit in (or has no) Recycle Bin, instead of destroying it silently.
    let flags =
        FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING;
    let (res, aborted) = on_shell_thread(move || {
        let mut op = SHFILEOPSTRUCTW {
            hwnd: std::ptr::null_mut(),
            wFunc: FO_DELETE,
            pFrom: wide.as_ptr(),
            pTo: std::ptr::null(),
            fFlags: flags as u16,
            fAnyOperationsAborted: 0,
            hNameMappings: std::ptr::null_mut(),
            lpszProgressTitle: std::ptr::null(),
        };
        let res = unsafe { SHFileOperationW(&mut op) };
        (res, op.fAnyOperationsAborted != 0)
    })?;

    if res == 0 && !aborted {
        Ok(true)
    } else {
        Err(format!("Failed to move to Recycle Bin (code {})", res))
    }
}

#[cfg(target_os = "windows")]
fn win_query_recycle_bin() -> Result<(u64, i64), String> {
    use windows_sys::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    let mut info = SHQUERYRBINFO {
        cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
        i64Size: 0,
        i64NumItems: 0,
    };
    let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    if hr == 0 {
        Ok((info.i64Size.max(0) as u64, info.i64NumItems.max(0)))
    } else {
        Ok((0, 0))
    }
}

pub fn get_trash_size() -> Result<u64, String> {
    #[cfg(target_os = "windows")]
    {
        return win_query_recycle_bin().map(|(size, _)| size);
    }

    #[cfg(not(target_os = "windows"))]
    {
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
}

pub fn move_to_trash(path: &str) -> Result<bool, String> {
    // Intercept special virtual paths
    if path.starts_with("docker:image:") {
        let id = path.replace("docker:image:", "");
        return hidden_command("docker").arg("rmi").arg("-f").arg(&id).status().map(|s| s.success()).map_err(|e| e.to_string());
    } else if path.starts_with("docker:container:") {
        let id = path.replace("docker:container:", "");
        return hidden_command("docker").arg("rm").arg("-f").arg(&id).status().map(|s| s.success()).map_err(|e| e.to_string());
    } else if path.starts_with("podman:image:") {
        let id = path.replace("podman:image:", "");
        return hidden_command("podman").arg("rmi").arg("-f").arg(&id).status().map(|s| s.success()).map_err(|e| e.to_string());
    } else if path.starts_with("podman:container:") {
        let id = path.replace("podman:container:", "");
        return hidden_command("podman").arg("rm").arg("-f").arg(&id).status().map(|s| s.success()).map_err(|e| e.to_string());
    } else if path.starts_with("nix:pkg:") {
        let pkg = path.replace("nix:pkg:", "");
        return hidden_command("nix-env").arg("-e").arg(&pkg).status().map(|s| s.success()).map_err(|e| e.to_string());
    } else if path == "nix:gc:" {
        return hidden_command("nix-collect-garbage").arg("-d").status().map(|s| s.success()).map_err(|e| e.to_string());
    }

    let target_path = std::path::Path::new(path);
    if !target_path.exists() {
        return Ok(false);
    }

    #[cfg(target_os = "windows")]
    {
        if is_temp_root(target_path) {
            let entries: Vec<_> = std::fs::read_dir(target_path)
                .map_err(|e| e.to_string())?
                .filter_map(|e| e.ok())
                .collect();
            // Files held open by running programs are expected here; skip them.
            let moved = entries
                .iter()
                .filter(|e| win_recycle(&e.path().to_string_lossy()).is_ok())
                .count();
            if moved == 0 && !entries.is_empty() {
                return Err("Temporary files are in use or need administrator rights".to_string());
            }
            return Ok(true);
        }
        return win_recycle(path);
    }

    #[cfg(not(target_os = "windows"))]
    {
        let home = match dirs::home_dir() {
            Some(h) => h,
            None => return Err("Home directory not found".to_string()),
        };

        // On macOS, prefer native Finder trash via AppleScript so items support
        // cross-volume moves and Finder's "Put Back" (Poner de vuelta).
        #[cfg(target_os = "macos")]
        {
            let escaped = path.replace('\\', "\\\\").replace('"', "\\\"");
            let script = format!(
                "tell application \"Finder\" to delete POSIX file \"{}\"",
                escaped
            );
            if let Ok(output) = hidden_command("osascript").args(["-e", &script]).output() {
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
}

pub fn empty_trash() -> Result<usize, String> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::Shell::{
            SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
        };
        let (_, count) = win_query_recycle_bin()?;
        if count <= 0 {
            return Ok(0);
        }
        let hr = on_shell_thread(|| unsafe {
            SHEmptyRecycleBinW(
                std::ptr::null_mut(),
                std::ptr::null(),
                SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
            )
        })?;
        if hr == 0 {
            return Ok(count as usize);
        }
        return Err(format!("Failed to empty Recycle Bin (HRESULT {:#x})", hr));
    }

    #[cfg(not(target_os = "windows"))]
    {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_trash_size() {
        let size = get_trash_size();
        assert!(size.is_ok());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn temp_roots_are_detected() {
        assert!(is_temp_root(&std::env::temp_dir()));
        assert!(!is_temp_root(&std::env::temp_dir().join("child")));
        assert!(!is_temp_root(std::path::Path::new(r"C:\Windows")));
    }
}
