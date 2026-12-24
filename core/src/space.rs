use crate::duplicates::{hash_file, DuplicateFile, DuplicateGroup};
use crate::ScanResult;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[cfg(unix)]
use std::os::unix::fs::MetadataExt;

/// Virtual, synthetic, or APFS firmlinked volume mountpoints on macOS that must
/// be excluded when traversing `/` to avoid double/triple-counting the same
/// underlying APFS Data volume or reading pseudo-filesystems.
#[cfg(target_os = "macos")]
const MACOS_EXCLUDED_ROOT_PATHS: &[&str] = &[
    "/System/Volumes/Data",
    "/System/Volumes/Preboot",
    "/System/Volumes/VM",
    "/System/Volumes/Update",
    "/System/Volumes/xarts",
    "/System/Volumes/iSCPreboot",
    "/System/Volumes/Hardware",
    "/System/Volumes/BaseSystem",
    "/Volumes",
    "/dev",
    "/net",
    "/home",
    "/cores",
];

#[cfg(target_os = "windows")]
fn is_windows_excluded_path(path: &Path) -> bool {
    let lower = path.to_string_lossy().replace('/', "\\").to_lowercase();
    let trimmed = lower.trim_end_matches('\\');
    if trimmed.ends_with("\\windows\\winsxs") {
        return true;
    }
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let name_lower = name.to_lowercase();
        if matches!(
            name_lower.as_str(),
            "$recycle.bin"
                | "system volume information"
                | "config.msi"
                | "recovery"
                | "perflogs"
        ) {
            return true;
        }
    }
    false
}

#[inline]
pub(crate) fn is_symlink_or_reparse(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return true;
        }
    }
    false
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FolderAnalysisResult {
    pub space_items: Vec<ScanResult>,
    pub duplicates: Vec<DuplicateGroup>,
}

/// Returns the actual physical bytes allocated on disk for a file.
/// On Unix/macOS this uses `st_blocks * 512`, which accurately accounts for:
/// - Sparse files (Docker.raw, VM images, CoreSimulator)
/// - iCloud / cloud-storage dataless files (`blocks() == 0` when evicted)
#[inline]
pub fn allocated_file_size(metadata: &fs::Metadata) -> u64 {
    #[cfg(unix)]
    {
        metadata.blocks().saturating_mul(512)
    }
    #[cfg(not(unix))]
    {
        metadata.len()
    }
}

/// Checks whether a path is a macOS APFS duplicate mountpoint or pseudo-filesystem
/// that should be skipped during recursive traversal.
#[inline]
pub fn should_skip_path(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        if let Some(s) = path.to_str() {
            for excluded in MACOS_EXCLUDED_ROOT_PATHS {
                if s == *excluded {
                    return true;
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        if is_windows_excluded_path(path) {
            return true;
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = path;

    false
}

/// Tracks `(st_dev, st_ino)` for multi-linked files (`nlink > 1`) so hardlinks
/// are only counted once per scan.
#[derive(Default)]
pub struct InodeTracker {
    #[cfg_attr(not(unix), allow(dead_code))]
    seen: HashSet<(u64, u64)>,
}

impl InodeTracker {
    pub fn new() -> Self {
        Self {
            seen: HashSet::new(),
        }
    }

    /// Returns `true` if this file should be counted, `false` if it is a hardlink
    /// to an inode that has already been accounted for.
    #[inline]
    pub fn should_count(&mut self, metadata: &fs::Metadata) -> bool {
        #[cfg(unix)]
        {
            if metadata.nlink() > 1 {
                return self.seen.insert((metadata.dev(), metadata.ino()));
            }
        }
        #[cfg(not(unix))]
        let _ = metadata;

        true
    }
}

/// Computes `(physical_bytes, logical_bytes)` for a file or directory,
/// skipping symlinks, macOS APFS duplicate mountpoints, and duplicate hardlinks.
pub fn physical_and_logical_size(path: &Path) -> (u64, u64) {
    let mut tracker = InodeTracker::new();
    physical_and_logical_size_with_tracker(path, &mut tracker, |_, _| {})
}

/// Computes physical bytes allocated on disk for a file or directory.
pub fn physical_path_size(path: &Path) -> u64 {
    physical_and_logical_size(path).0
}

pub fn physical_and_logical_size_with_tracker<F>(
    path: &Path,
    tracker: &mut InodeTracker,
    mut on_progress: F,
) -> (u64, u64)
where
    F: FnMut(&str, usize),
{
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return (0, 0),
    };

    if is_symlink_or_reparse(&meta) {
        return (0, 0);
    }

    if meta.is_file() {
        if tracker.should_count(&meta) {
            return (allocated_file_size(&meta), meta.len());
        }
        return (0, 0);
    }

    if !meta.is_dir() {
        return (0, 0);
    }

    let mut physical: u64 = 0;
    let mut logical: u64 = 0;
    let mut count: usize = 0;

    let mut iter = WalkDir::new(path).follow_links(false).into_iter();
    while let Some(entry_res) = iter.next() {
        let entry = match entry_res {
            Ok(e) => e,
            Err(_) => continue,
        };

        if entry.depth() > 0 && should_skip_path(entry.path()) {
            if entry.file_type().is_dir() {
                iter.skip_current_dir();
            }
            continue;
        }

        if entry.file_type().is_symlink() {
            continue;
        }

        #[cfg(target_os = "windows")]
        if entry.file_type().is_dir() {
            if let Ok(m) = fs::symlink_metadata(entry.path()) {
                if is_symlink_or_reparse(&m) {
                    iter.skip_current_dir();
                    continue;
                }
            }
        }

        count += 1;
        if count % 250 == 0 {
            on_progress(&entry.path().to_string_lossy(), count);
        }

        if entry.file_type().is_file() {
            if let Ok(m) = entry.metadata() {
                if tracker.should_count(&m) {
                    physical = physical.saturating_add(allocated_file_size(&m));
                    logical = logical.saturating_add(m.len());
                }
            }
        }
    }

    (physical, logical)
}

pub fn deep_analyze_directory<F>(
    dir_path: &str,
    mut on_progress: F,
) -> Result<FolderAnalysisResult, String>
where
    F: FnMut(&str, usize),
{
    let mut space_items = Vec::new();
    let root = Path::new(dir_path);

    if !root.is_dir() {
        return Err("Not a directory".to_string());
    }

    // Avoid hashing the entire OS root filesystem for duplicates — only run duplicate
    // detection on non-root directories to keep scans responsive and meaningful.
    let detect_duplicates = root != Path::new("/");

    let mut size_map: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut tracker = InodeTracker::new();
    let mut total_items = 0;

    let entries = fs::read_dir(root).map_err(|e| e.to_string())?;
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if should_skip_path(&path) {
            continue;
        }

        let name = entry.file_name().to_string_lossy().to_string();
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => continue,
        };

        // Do not follow top-level symlinks (e.g. /var -> private/var, /tmp -> private/tmp)
        if is_symlink_or_reparse(&meta) {
            continue;
        }

        let is_dir = meta.is_dir();
        let mut size: u64 = 0;

        if is_dir {
            let mut iter = WalkDir::new(&path).follow_links(false).into_iter();
            while let Some(dir_entry_res) = iter.next() {
                let dir_entry = match dir_entry_res {
                    Ok(e) => e,
                    Err(_) => continue,
                };

                if dir_entry.depth() > 0 && should_skip_path(dir_entry.path()) {
                    if dir_entry.file_type().is_dir() {
                        iter.skip_current_dir();
                    }
                    continue;
                }

                if dir_entry.file_type().is_symlink() {
                    continue;
                }

                #[cfg(target_os = "windows")]
                if dir_entry.file_type().is_dir() {
                    if let Ok(m) = fs::symlink_metadata(dir_entry.path()) {
                        if is_symlink_or_reparse(&m) {
                            iter.skip_current_dir();
                            continue;
                        }
                    }
                }

                total_items += 1;
                if total_items % 200 == 0 {
                    on_progress(&dir_entry.path().to_string_lossy(), total_items);
                }

                if dir_entry.file_type().is_file() {
                    if let Ok(m) = dir_entry.metadata() {
                        if tracker.should_count(&m) {
                            let fsize = allocated_file_size(&m);
                            size = size.saturating_add(fsize);
                            if detect_duplicates && fsize > 100 * 1024 && m.len() == fsize {
                                size_map
                                    .entry(m.len())
                                    .or_default()
                                    .push(dir_entry.path().to_path_buf());
                            }
                        }
                    }
                }
            }
        } else if meta.is_file() && tracker.should_count(&meta) {
            size = allocated_file_size(&meta);
            if detect_duplicates && size > 100 * 1024 && meta.len() == size {
                size_map
                    .entry(meta.len())
                    .or_default()
                    .push(path.to_path_buf());
            }
        }

        space_items.push(ScanResult {
            name,
            path: path.to_string_lossy().to_string(),
            size,
            is_directory: is_dir,
            modified: meta.modified().ok(),
            category: "Space Lens".to_string(),
            scan_type: "Disk Space".to_string(),
        });
    }

    space_items.sort_by(|a, b| b.size.cmp(&a.size));

    let mut hash_map: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for (_size, files) in size_map {
        if files.len() > 1 {
            for path in files {
                if let Ok(hash) = hash_file(path.to_str().unwrap_or("")) {
                    hash_map.entry(hash).or_default().push(path);
                }
            }
        }
    }

    let mut duplicates = Vec::new();
    for (hash, files) in hash_map {
        if files.len() > 1 {
            let mut duplicate_files = Vec::new();
            let mut group_size = 0;

            for path in files {
                if let Ok(metadata) = fs::metadata(&path) {
                    group_size = allocated_file_size(&metadata);

                    let modified = metadata
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs().to_string())
                        .unwrap_or_default();

                    duplicate_files.push(DuplicateFile {
                        path: path.to_string_lossy().to_string(),
                        name: path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string(),
                        modified,
                    });
                }
            }

            duplicates.push(DuplicateGroup {
                hash,
                size: group_size,
                files: duplicate_files,
            });
        }
    }

    duplicates.sort_by(|a, b| b.size.cmp(&a.size));

    Ok(FolderAnalysisResult {
        space_items,
        duplicates,
    })
}

pub fn analyze_directory<F>(dir_path: &str, mut on_progress: F) -> Result<Vec<ScanResult>, String>
where
    F: FnMut(&str, usize),
{
    let mut results = Vec::new();
    let root = Path::new(dir_path);

    if !root.is_dir() {
        return Err("Not a directory".to_string());
    }

    let entries = fs::read_dir(root).map_err(|e| e.to_string())?;
    let mut tracker = InodeTracker::new();
    let mut total_items = 0;

    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if should_skip_path(&path) {
            continue;
        }

        let name = entry.file_name().to_string_lossy().to_string();
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(_) => continue,
        };

        if is_symlink_or_reparse(&meta) {
            continue;
        }

        let is_dir = meta.is_dir();
        let (size, _) = physical_and_logical_size_with_tracker(&path, &mut tracker, |p, _| {
            total_items += 1;
            on_progress(p, total_items);
        });

        results.push(ScanResult {
            name,
            path: path.to_string_lossy().to_string(),
            size,
            is_directory: is_dir,
            modified: meta.modified().ok(),
            category: "Space Lens".to_string(),
            scan_type: "Disk Space".to_string(),
        });
    }

    results.sort_by(|a, b| b.size.cmp(&a.size));

    Ok(results)
}

pub fn scan_space_lens() -> Result<Vec<ScanResult>, String> {
    Ok(Vec::new())
}

/// Finds large individual files (>= `min_bytes` physical size) across user folders.
pub fn scan_large_files(min_bytes: u64) -> Result<Vec<ScanResult>, String> {
    let home = dirs::home_dir().ok_or_else(|| "Home directory not found".to_string())?;
    let dirs_to_scan = [
        dirs::download_dir().unwrap_or_else(|| home.join("Downloads")),
        dirs::document_dir().unwrap_or_else(|| home.join("Documents")),
        dirs::desktop_dir().unwrap_or_else(|| home.join("Desktop")),
        dirs::video_dir().unwrap_or_else(|| {
            if cfg!(target_os = "windows") {
                home.join("Videos")
            } else {
                home.join("Movies")
            }
        }),
    ];

    let mut tracker = InodeTracker::new();
    let mut results = Vec::new();

    for dir in dirs_to_scan {
        if !dir.exists() {
            continue;
        }
        for entry in WalkDir::new(&dir)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                if !tracker.should_count(&meta) {
                    continue;
                }
                let size = allocated_file_size(&meta);
                if size >= min_bytes {
                    results.push(ScanResult {
                        name: entry.file_name().to_string_lossy().to_string(),
                        path: entry.path().to_string_lossy().to_string(),
                        size,
                        is_directory: false,
                        modified: meta.modified().ok(),
                        category: "Large Files".to_string(),
                        scan_type: entry
                            .path()
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("file")
                            .to_uppercase(),
                    });
                }
            }
        }
    }

    results.sort_by(|a, b| b.size.cmp(&a.size));
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "windows")]
    #[test]
    fn skips_windows_protected_folders() {
        assert!(should_skip_path(Path::new(r"C:\$Recycle.Bin")));
        assert!(should_skip_path(Path::new(r"C:\System Volume Information")));
        assert!(should_skip_path(Path::new(r"C:\Windows\WinSxS")));
        assert!(!should_skip_path(Path::new(r"C:\Users")));
        assert!(!should_skip_path(Path::new(r"C:\Windows")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn skips_apfs_duplicate_volumes() {
        assert!(should_skip_path(Path::new("/System/Volumes/Data")));
        assert!(should_skip_path(Path::new("/Volumes")));
        assert!(should_skip_path(Path::new("/dev")));
        assert!(!should_skip_path(Path::new("/Users")));
        assert!(!should_skip_path(Path::new("/Applications")));
    }

    #[test]
    fn analyzes_temp_directory_accurately() {
        let dir = std::env::temp_dir().join("mcclean_space_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub/file.bin"), vec![1u8; 8192]).unwrap();

        let items = analyze_directory(dir.to_str().unwrap(), |_, _| {}).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "sub");
        assert!(items[0].is_directory);
        assert!(items[0].size >= 8192);

        let _ = fs::remove_dir_all(&dir);
    }
}
