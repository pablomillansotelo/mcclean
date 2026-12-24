use crate::space::physical_and_logical_size;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::Command;
#[cfg(not(target_os = "windows"))]
use sysinfo::Disks;

#[cfg(target_os = "windows")]
#[path = "storage_win.rs"]
mod storage_win;

/// Safety level indicating how safe it is to delete or clean an item.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum CleanupSafety {
    /// Caches, logs, DerivedData, Trash, old installers — safe to clean anytime.
    Safe,
    /// App data, Docker, simulators, Messages attachments, AI models — review before deleting.
    Review,
    /// macOS system, installed Applications, Photos Library — informational or manage via Finder.
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageItem {
    pub name: String,
    pub path: String,
    /// Actual allocated bytes on disk (`st_blocks * 512`).
    pub size: u64,
    /// Logical apparent size (`st_size`) — useful to spot sparse or iCloud-evicted files.
    pub logical_size: u64,
    pub category_id: String,
    pub safety: CleanupSafety,
    pub description: String,
    pub action_hint: String,
    pub can_trash: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageCategory {
    pub id: String,
    pub name: String,
    pub color: String,
    pub size: u64,
    pub reclaimable_size: u64,
    pub description: String,
    pub items: Vec<StorageItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacStorageAnalysis {
    pub volume_name: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub has_full_disk_access: bool,
    pub local_snapshots: Vec<String>,
    pub categories: Vec<StorageCategory>,
    pub top_reclaimable: Vec<StorageItem>,
}

/// Checks whether the current process has macOS Full Disk Access by probing
/// protected user directories (`~/Library/Safari`, `~/Library/Mail`, `~/.Trash`).
pub fn check_full_disk_access(home: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        for probe in [
            home.join("Library/Safari"),
            home.join("Library/Mail"),
            home.join(".Trash"),
        ] {
            if probe.exists() {
                if let Err(e) = fs::read_dir(&probe) {
                    if e.kind() == std::io::ErrorKind::PermissionDenied {
                        return false;
                    }
                }
            }
        }
        true
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = home;
        true
    }
}

/// Opens macOS System Settings directly to Privacy & Security -> Full Disk Access.
pub fn open_full_disk_access_settings() {
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .spawn();
    }
}

/// Evicts local downloaded copies of an iCloud Drive file or folder using macOS `brctl evict`.
/// Files remain safely stored in iCloud; only local SSD blocks are freed.
pub fn evict_icloud_path(path: &str) -> Result<bool, String> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("brctl")
            .args(["evict", path])
            .output()
            .map_err(|e| format!("Failed to run brctl evict: {}", e))?;
        if output.status.success() {
            Ok(true)
        } else {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(if err.is_empty() {
                "brctl evict no pudo liberar esta ruta".to_string()
            } else {
                err
            })
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Err("brctl solo está disponible en macOS".to_string())
    }
}

pub(super) const MIN_ITEM_BYTES: u64 = 5 * 1024 * 1024; // 5 MB minimum to avoid noise

#[cfg(not(target_os = "windows"))]
fn get_primary_volume_stats() -> (String, u64, u64, u64) {
    let disks = Disks::new_with_refreshed_list();
    let primary = disks
        .iter()
        .find(|d| d.mount_point() == Path::new("/System/Volumes/Data"))
        .or_else(|| disks.iter().find(|d| d.mount_point() == Path::new("/")));

    if let Some(disk) = primary {
        let total = disk.total_space();
        let free = disk.available_space();
        let used = total.saturating_sub(free);
        let name = disk.name().to_string_lossy().to_string();
        let volume_name = if name.is_empty() || name == "Data" {
            "Macintosh HD".to_string()
        } else {
            name
        };
        (volume_name, total, used, free)
    } else {
        ("Macintosh HD".to_string(), 0, 0, 0)
    }
}

#[cfg(not(target_os = "windows"))]
fn list_local_snapshots() -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = Command::new("tmutil")
            .args(["listlocalsnapshots", "/"])
            .output()
        {
            if output.status.success() {
                return String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| l.starts_with("com.apple."))
                    .collect();
            }
        }
    }
    Vec::new()
}

pub(super) fn measure_single_target(
    name: &str,
    path: PathBuf,
    category_id: &str,
    safety: CleanupSafety,
    description: &str,
    action_hint: &str,
    can_trash: bool,
) -> Option<StorageItem> {
    if !path.exists() {
        return None;
    }
    let (physical, logical) = physical_and_logical_size(&path);
    if physical < MIN_ITEM_BYTES {
        return None;
    }
    Some(StorageItem {
        name: name.to_string(),
        path: path.to_string_lossy().to_string(),
        size: physical,
        logical_size: logical,
        category_id: category_id.to_string(),
        safety,
        description: description.to_string(),
        action_hint: action_hint.to_string(),
        can_trash,
    })
}

pub(super) fn scan_top_children(
    dir: &Path,
    category_id: &str,
    safety: CleanupSafety,
    prefix: &str,
    description: &str,
    action_hint: &str,
    can_trash: bool,
    exclude_names: &[&str],
    limit: usize,
) -> Vec<StorageItem> {
    let mut items = Vec::new();
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return items,
    };

    for entry in entries.filter_map(|e| e.ok()) {
        let file_name = entry.file_name().to_string_lossy().to_string();
        if exclude_names.iter().any(|ex| *ex == file_name) {
            continue;
        }
        let path = entry.path();
        let (physical, logical) = physical_and_logical_size(&path);
        if physical >= MIN_ITEM_BYTES {
            let display_name = if prefix.is_empty() {
                file_name
            } else {
                format!("{}: {}", prefix, file_name)
            };
            items.push(StorageItem {
                name: display_name,
                path: path.to_string_lossy().to_string(),
                size: physical,
                logical_size: logical,
                category_id: category_id.to_string(),
                safety,
                description: description.to_string(),
                action_hint: action_hint.to_string(),
                can_trash,
            });
        }
    }

    items.sort_by(|a, b| b.size.cmp(&a.size));
    items.truncate(limit);
    items
}

#[cfg(not(target_os = "windows"))]
fn scan_system_data(home: &Path) -> StorageCategory {
    let mut items = Vec::new();

    // User Caches — safe to clean per app
    items.extend(scan_top_children(
        &home.join("Library/Caches"),
        "system_data",
        CleanupSafety::Safe,
        "Caché",
        "Caché temporal de aplicación; macOS y la app la regeneran si la necesitan.",
        "Mover a Papelera",
        true,
        &[
            "Homebrew",
            "pip",
            "uv",
            "CloudKit",
            "pnpm",
            "bun",
            "go-build",
            "ms-playwright-go",
            "podman-desktop-updater",
        ],
        12,
    ));

    // macOS animated aerial wallpapers (often 1-5 GB)
    if let Some(item) = measure_single_target(
        "Fondos Animados de macOS",
        home.join("Library/Application Support/com.apple.wallpaper"),
        "system_data",
        CleanupSafety::Safe,
        "Videos aéreos descargados para fondos de pantalla de macOS.",
        "Mover a Papelera",
        true,
    ) {
        items.push(item);
    }

    // User Logs — safe to clean
    if let Some(item) = measure_single_target(
        "Logs de Usuario",
        home.join("Library/Logs"),
        "system_data",
        CleanupSafety::Safe,
        "Registros de diagnóstico y fallos de aplicaciones.",
        "Mover a Papelera",
        true,
    ) {
        items.push(item);
    }

    // Application Support — biggest hidden consumer of "Datos del sistema"
    items.extend(scan_top_children(
        &home.join("Library/Application Support"),
        "system_data",
        CleanupSafety::Review,
        "Datos de App",
        "Datos locales, bases de datos y cachés internas dentro de Application Support.",
        "Revisar en Finder",
        false,
        &["MobileSync", "com.apple.wallpaper"],
        12,
    ));

    // iOS Device Backups (often 10-40 GB!)
    if let Some(item) = measure_single_target(
        "Respaldos de iPhone / iPad",
        home.join("Library/Application Support/MobileSync/Backup"),
        "system_data",
        CleanupSafety::Review,
        "Copias de seguridad locales de dispositivos iOS.",
        "Revisar en Finder",
        false,
    ) {
        items.push(item);
    }

    // Sandboxed Containers (exclude Docker which is counted in Developer)
    items.extend(scan_top_children(
        &home.join("Library/Containers"),
        "system_data",
        CleanupSafety::Review,
        "Contenedor",
        "Almacenamiento aislado de apps sandboxed (App Store / Electron).",
        "Revisar en Finder",
        false,
        &["com.docker.docker", "com.utmapp.UTM"],
        8,
    ));

    // Group Containers (WhatsApp, Teams, Office, etc.)
    items.extend(scan_top_children(
        &home.join("Library/Group Containers"),
        "system_data",
        CleanupSafety::Review,
        "Grupo de Apps",
        "Datos compartidos entre apps (ej. WhatsApp, Microsoft Office, Telegram).",
        "Revisar en Finder",
        false,
        &[],
        8,
    ));

    items.sort_by(|a, b| b.size.cmp(&a.size));

    let size: u64 = items.iter().map(|i| i.size).sum();
    let reclaimable_size: u64 = items
        .iter()
        .filter(|i| i.safety != CleanupSafety::System)
        .map(|i| i.size)
        .sum();

    StorageCategory {
        id: "system_data".to_string(),
        name: "Datos del Sistema y Cachés".to_string(),
        color: "#636366".to_string(),
        size,
        reclaimable_size,
        description: "Cachés de apps, Application Support, Contenedores y logs que macOS oculta en 'Datos del sistema'.".to_string(),
        items,
    }
}

#[cfg(not(target_os = "windows"))]
fn scan_developer(home: &Path) -> StorageCategory {
    let targets: Vec<(&str, PathBuf, CleanupSafety, &str, &str, bool)> = vec![
        (
            "Xcode DerivedData",
            home.join("Library/Developer/Xcode/DerivedData"),
            CleanupSafety::Safe,
            "Compilaciones intermedias e índices de Xcode. Totalmente seguro de borrar.",
            "Mover a Papelera",
            true,
        ),
        (
            "Xcode Archives",
            home.join("Library/Developer/Xcode/Archives"),
            CleanupSafety::Review,
            "Builds archivados de apps iOS/macOS para distribución.",
            "Revisar en Finder",
            false,
        ),
        (
            "Simuladores iOS (Devices)",
            home.join("Library/Developer/CoreSimulator/Devices"),
            CleanupSafety::Review,
            "Dispositivos virtuales de Xcode. Puedes limpiar con `xcrun simctl delete unavailable`.",
            "Revisar / simctl",
            false,
        ),
        (
            "Caché de Simuladores iOS",
            home.join("Library/Developer/CoreSimulator/Caches"),
            CleanupSafety::Safe,
            "Cachés de runtimes de simuladores iOS.",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de Homebrew",
            home.join("Library/Caches/Homebrew"),
            CleanupSafety::Safe,
            "Instaladores descargados de fórmulas y casks de Homebrew.",
            "Mover a Papelera",
            true,
        ),
        (
            "Docker Desktop (Imágenes y VMs)",
            home.join("Library/Containers/com.docker.docker"),
            CleanupSafety::Review,
            "Disco virtual de Docker (Docker.raw). Ejecuta `docker system prune -a` para liberar espacio.",
            "docker system prune",
            false,
        ),
        (
            "OrbStack (VMs y Contenedores)",
            home.join(".orbstack"),
            CleanupSafety::Review,
            "Imágenes y máquinas virtuales de OrbStack.",
            "Revisar en OrbStack",
            false,
        ),
        (
            "UTM (Máquinas Virtuales)",
            home.join("Library/Containers/com.utmapp.UTM"),
            CleanupSafety::Review,
            "Discos e imágenes de máquinas virtuales creadas en UTM.",
            "Revisar en Finder",
            false,
        ),
        (
            "Caché de Go Build",
            home.join("Library/Caches/go-build"),
            CleanupSafety::Safe,
            "Caché de compilación de Go (`go clean -cache`).",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de Playwright",
            home.join("Library/Caches/ms-playwright-go"),
            CleanupSafety::Safe,
            "Navegadores cacheados por Playwright para pruebas.",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de pnpm / Bun",
            home.join("Library/Caches/pnpm"),
            CleanupSafety::Safe,
            "Caché temporal de pnpm.",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de Bun (Library)",
            home.join("Library/Caches/bun"),
            CleanupSafety::Safe,
            "Caché temporal de Bun.",
            "Mover a Papelera",
            true,
        ),
        (
            "Actualizador Podman Desktop",
            home.join("Library/Caches/podman-desktop-updater"),
            CleanupSafety::Safe,
            "Instaladores de actualizaciones ya aplicadas de Podman Desktop.",
            "Mover a Papelera",
            true,
        ),
        (
            "Datos de Gemini / Antigravity (~/.gemini)",
            home.join(".gemini"),
            CleanupSafety::Review,
            "Plugins, caché y sesiones locales de Gemini / Antigravity.",
            "Revisar en Finder",
            false,
        ),
        (
            "Caché de Cargo (Rust)",
            home.join(".cargo/registry"),
            CleanupSafety::Safe,
            "Crates descargados por Cargo. Se vuelven a descargar al compilar.",
            "Mover a Papelera",
            true,
        ),
        (
            "Toolchains de Rustup",
            home.join(".rustup"),
            CleanupSafety::Review,
            "Versiones de compiladores Rust instalados.",
            "rustup toolchain list",
            false,
        ),
        (
            "Caché de npm",
            home.join(".npm"),
            CleanupSafety::Safe,
            "Paquetes cacheados por npm.",
            "Mover a Papelera",
            true,
        ),
        (
            "Store de pnpm",
            home.join("Library/pnpm/store"),
            CleanupSafety::Safe,
            "Store global de paquetes pnpm (`pnpm store prune`).",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de Bun",
            home.join(".bun/install/cache"),
            CleanupSafety::Safe,
            "Caché de paquetes instalados con Bun.",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de Gradle",
            home.join(".gradle/caches"),
            CleanupSafety::Safe,
            "Dependencias cacheadas por Gradle (Android/Java).",
            "Mover a Papelera",
            true,
        ),
        (
            "Repositorio Maven (.m2)",
            home.join(".m2/repository"),
            CleanupSafety::Safe,
            "Artefactos Java/Kotlin descargados por Maven.",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de Go Modules",
            home.join("go/pkg/mod"),
            CleanupSafety::Safe,
            "Módulos descargados por Go (`go clean -modcache`).",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de pip / uv (Python)",
            home.join("Library/Caches/pip"),
            CleanupSafety::Safe,
            "Wheels y paquetes descargados por pip.",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de uv (Python)",
            home.join(".cache/uv"),
            CleanupSafety::Safe,
            "Caché global de paquetes de uv.",
            "Mover a Papelera",
            true,
        ),
        (
            "Modelos de Ollama (IA Local)",
            home.join(".ollama/models"),
            CleanupSafety::Review,
            "Pesos de modelos LLM locales descargados con Ollama.",
            "ollama rm <modelo>",
            false,
        ),
        (
            "Caché de Hugging Face (IA)",
            home.join(".cache/huggingface"),
            CleanupSafety::Review,
            "Modelos y datasets descargados de Hugging Face.",
            "Revisar en Finder",
            false,
        ),
        (
            "Modelos de LM Studio (IA)",
            home.join(".lmstudio/models"),
            CleanupSafety::Review,
            "Modelos GGUF/MLX locales de LM Studio.",
            "Revisar en Finder",
            false,
        ),
        (
            "Android SDK & Emuladores",
            home.join("Library/Android"),
            CleanupSafety::Review,
            "SDKs e imágenes de emuladores Android.",
            "Revisar en Android Studio",
            false,
        ),
    ];

    let mut items: Vec<StorageItem> = targets
        .into_iter()
        .filter_map(|(name, path, safety, desc, hint, can_trash)| {
            measure_single_target(name, path, "developer", safety, desc, hint, can_trash)
        })
        .collect();

    items.sort_by(|a, b| b.size.cmp(&a.size));

    let size: u64 = items.iter().map(|i| i.size).sum();
    let reclaimable_size: u64 = items.iter().map(|i| i.size).sum();

    StorageCategory {
        id: "developer".to_string(),
        name: "Desarrollador e IA".to_string(),
        color: "#30d158".to_string(),
        size,
        reclaimable_size,
        description: "Xcode, Docker, Homebrew, cachés de npm/Cargo/Gradle y modelos de IA locales.".to_string(),
        items,
    }
}

#[cfg(not(target_os = "windows"))]
fn scan_applications(home: &Path) -> StorageCategory {
    let mut items = Vec::new();
    for dir in [PathBuf::from("/Applications"), home.join("Applications")] {
        if !dir.exists() {
            continue;
        }
        items.extend(scan_top_children(
            &dir,
            "applications",
            CleanupSafety::System,
            "",
            "Aplicación instalada en macOS.",
            "Abrir en Finder",
            false,
            &[],
            25,
        ));
    }

    items.sort_by(|a, b| b.size.cmp(&a.size));
    items.truncate(25);

    let size: u64 = items.iter().map(|i| i.size).sum();

    StorageCategory {
        id: "applications".to_string(),
        name: "Aplicaciones".to_string(),
        color: "#ff453a".to_string(),
        size,
        reclaimable_size: 0,
        description: "Aplicaciones instaladas ordenadas por su peso real en disco.".to_string(),
        items,
    }
}

#[cfg(not(target_os = "windows"))]
fn scan_documents_and_downloads(home: &Path) -> StorageCategory {
    let mut items = Vec::new();

    // Detect forgotten installers (.dmg, .pkg, .iso) in Downloads as Safe to delete
    let downloads = home.join("Downloads");
    if let Ok(entries) = fs::read_dir(&downloads) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                let ext_lower = ext.to_lowercase();
                if matches!(ext_lower.as_str(), "dmg" | "pkg" | "iso") {
                    let (physical, logical) = physical_and_logical_size(&path);
                    if physical >= MIN_ITEM_BYTES {
                        items.push(StorageItem {
                            name: format!(
                                "Instalador: {}",
                                entry.file_name().to_string_lossy()
                            ),
                            path: path.to_string_lossy().to_string(),
                            size: physical,
                            logical_size: logical,
                            category_id: "documents".to_string(),
                            safety: CleanupSafety::Safe,
                            description: "Instalador descargado (.dmg/.pkg/.iso) que ya no necesitas después de instalar la app.".to_string(),
                            action_hint: "Mover a Papelera".to_string(),
                            can_trash: true,
                        });
                    }
                }
            }
        }
    }

    for (label, sub) in [
        ("Descargas (Total)", "Downloads"),
        ("Documentos", "Documents"),
        ("Escritorio", "Desktop"),
    ] {
        if let Some(item) = measure_single_target(
            label,
            home.join(sub),
            "documents",
            CleanupSafety::Review,
            "Archivos personales en tu carpeta de usuario.",
            "Abrir en Finder",
            false,
        ) {
            items.push(item);
        }
    }

    items.sort_by(|a, b| b.size.cmp(&a.size));

    // Avoid double-counting installers inside Downloads total for the category sum
    let size: u64 = items
        .iter()
        .filter(|i| !i.name.starts_with("Instalador:"))
        .map(|i| i.size)
        .sum();
    let reclaimable_size: u64 = items
        .iter()
        .filter(|i| i.safety == CleanupSafety::Safe)
        .map(|i| i.size)
        .sum();

    StorageCategory {
        id: "documents".to_string(),
        name: "Documentos e Instaladores".to_string(),
        color: "#ff9f0a".to_string(),
        size,
        reclaimable_size,
        description: "Descargas, Documentos, Escritorio e instaladores (.dmg/.pkg) olvidados.".to_string(),
        items,
    }
}

#[cfg(not(target_os = "windows"))]
fn scan_media_and_messages(home: &Path) -> StorageCategory {
    let targets: Vec<(&str, PathBuf, CleanupSafety, &str)> = vec![
        (
            "Fotos y Fototeca",
            home.join("Pictures"),
            CleanupSafety::System,
            "Fototeca de Apple Fotos e imágenes locales.",
        ),
        (
            "Videos y Películas",
            home.join("Movies"),
            CleanupSafety::Review,
            "Videos, grabaciones de pantalla y proyectos de edición.",
        ),
        (
            "Música y Podcasts",
            home.join("Music"),
            CleanupSafety::Review,
            "Biblioteca de música local y audio.",
        ),
        (
            "Adjuntos de Mensajes (iMessage)",
            home.join("Library/Messages/Attachments"),
            CleanupSafety::Review,
            "Fotos y videos recibidos por iMessage guardados localmente.",
        ),
        (
            "Correo (Apple Mail)",
            home.join("Library/Mail"),
            CleanupSafety::Review,
            "Correos y archivos adjuntos descargados por Mail.",
        ),
    ];

    let mut items: Vec<StorageItem> = targets
        .into_iter()
        .filter_map(|(name, path, safety, desc)| {
            measure_single_target(name, path, "media", safety, desc, "Abrir en Finder", false)
        })
        .collect();

    items.sort_by(|a, b| b.size.cmp(&a.size));
    let size: u64 = items.iter().map(|i| i.size).sum();
    let reclaimable_size: u64 = items
        .iter()
        .filter(|i| i.safety == CleanupSafety::Review)
        .map(|i| i.size)
        .sum();

    StorageCategory {
        id: "media".to_string(),
        name: "Fotos, Videos y Mensajes".to_string(),
        color: "#ffd60a".to_string(),
        size,
        reclaimable_size,
        description: "Fototeca, videos, adjuntos de Mensajes y correo local.".to_string(),
        items,
    }
}

#[cfg(not(target_os = "windows"))]
fn scan_cloud_and_trash(home: &Path) -> (StorageCategory, StorageCategory) {
    let mut cloud_items = Vec::new();
    let icloud_docs = home.join("Library/Mobile Documents/com~apple~CloudDocs");
    if icloud_docs.exists() {
        cloud_items.extend(scan_top_children(
            &icloud_docs,
            "cloud",
            CleanupSafety::Review,
            "iCloud Drive",
            "Copia local descargada en tu SSD. Puedes liberar espacio local con `brctl evict` sin borrarlo de iCloud.",
            "Liberar copia local",
            false,
            &[],
            10,
        ));
    }
    if cloud_items.is_empty() {
        if let Some(item) = measure_single_target(
            "iCloud Drive (Copias Locales)",
            home.join("Library/Mobile Documents"),
            "cloud",
            CleanupSafety::Review,
            "Solo cuenta los bytes realmente descargados en tu SSD (los archivos solo en la nube pesan 0 B).",
            "Liberar copia local",
            false,
        ) {
            cloud_items.push(item);
        }
    }

    cloud_items.extend(scan_top_children(
        &home.join("Library/CloudStorage"),
        "cloud",
        CleanupSafety::Review,
        "Nube",
        "Caché local de Google Drive / OneDrive / Dropbox.",
        "Abrir en Finder",
        false,
        &[],
        6,
    ));

    cloud_items.sort_by(|a, b| b.size.cmp(&a.size));
    let cloud_size: u64 = cloud_items.iter().map(|i| i.size).sum();
    let cloud_cat = StorageCategory {
        id: "cloud".to_string(),
        name: "Nube Local (iCloud / Drive)".to_string(),
        color: "#64d2ff".to_string(),
        size: cloud_size,
        reclaimable_size: cloud_size,
        description: "Archivos sincronizados de la nube que están ocupando espacio físico local.".to_string(),
        items: cloud_items,
    };

    let mut trash_items = Vec::new();
    if let Some(item) = measure_single_target(
        "Papelera",
        home.join(".Trash"),
        "trash",
        CleanupSafety::Safe,
        "Archivos eliminados esperando ser vaciados permanentemente.",
        "Vaciar Papelera",
        false,
    ) {
        trash_items.push(item);
    }
    let trash_size: u64 = trash_items.iter().map(|i| i.size).sum();
    let trash_cat = StorageCategory {
        id: "trash".to_string(),
        name: "Papelera".to_string(),
        color: "#8e8e93".to_string(),
        size: trash_size,
        reclaimable_size: trash_size,
        description: "Espacio que puedes recuperar de inmediato vaciando la Papelera.".to_string(),
        items: trash_items,
    };

    (cloud_cat, trash_cat)
}

/// Runs a fast, parallel, APFS-accurate macOS storage analysis focused on what
/// actually consumes SSD space on a Mac.
pub fn analyze_mac_storage() -> Result<MacStorageAnalysis, String> {
    #[cfg(target_os = "windows")]
    {
        return storage_win::analyze_windows_storage();
    }

    #[cfg(not(target_os = "windows"))]
    {
    let home = dirs::home_dir().ok_or_else(|| "Home directory not found".to_string())?;
    let (volume_name, total_bytes, used_bytes, free_bytes) = get_primary_volume_stats();

    let (local_snapshots, system_data, developer, applications, documents, media, (cloud, trash)) =
        std::thread::scope(|s| {
            let h_snap = s.spawn(list_local_snapshots);
            let h_sys = s.spawn(|| scan_system_data(&home));
            let h_dev = s.spawn(|| scan_developer(&home));
            let h_apps = s.spawn(|| scan_applications(&home));
            let h_docs = s.spawn(|| scan_documents_and_downloads(&home));
            let h_media = s.spawn(|| scan_media_and_messages(&home));
            let h_cloud_trash = s.spawn(|| scan_cloud_and_trash(&home));

            (
                h_snap.join().unwrap_or_default(),
                h_sys.join().unwrap(),
                h_dev.join().unwrap(),
                h_apps.join().unwrap(),
                h_docs.join().unwrap(),
                h_media.join().unwrap(),
                h_cloud_trash.join().unwrap(),
            )
        });

    let mut categories = vec![
        applications,
        system_data,
        developer,
        documents,
        media,
        cloud,
        trash,
    ];
    categories.sort_by(|a, b| b.size.cmp(&a.size));

    let mut top_reclaimable: Vec<StorageItem> = categories
        .iter()
        .flat_map(|c| c.items.iter())
        .filter(|i| i.safety == CleanupSafety::Safe || i.safety == CleanupSafety::Review)
        .filter(|i| !matches!(i.name.as_str(), "Descargas (Total)" | "Documentos" | "Escritorio"))
        .cloned()
        .collect();
    top_reclaimable.sort_by(|a, b| b.size.cmp(&a.size));
    top_reclaimable.truncate(15);

    let has_full_disk_access = check_full_disk_access(&home);

    Ok(MacStorageAnalysis {
        volume_name,
        total_bytes,
        used_bytes,
        free_bytes,
        has_full_disk_access,
        local_snapshots,
        categories,
        top_reclaimable,
    })
    }
}

#[cfg(all(test, not(target_os = "windows")))]
mod tests {
    use super::*;

    #[test]
    fn primary_volume_stats_are_sane() {
        let (_name, total, used, free) = get_primary_volume_stats();
        assert!(total > 0);
        assert!(used <= total);
        assert!(free <= total);
    }
}
