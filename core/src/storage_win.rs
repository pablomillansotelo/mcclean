use super::{
    measure_single_target, scan_top_children, CleanupSafety, MacStorageAnalysis, StorageCategory,
    StorageItem, MIN_ITEM_BYTES,
};
use crate::space::physical_and_logical_size;
use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::Disks;

fn get_primary_volume_stats() -> (String, u64, u64, u64) {
    let sys_drive = std::env::var("SystemDrive")
        .unwrap_or_else(|_| "C:".to_string())
        .trim_end_matches('\\')
        .to_string();
    let mount_prefix = format!("{}\\", sys_drive).to_lowercase();

    let disks = Disks::new_with_refreshed_list();
    let primary = disks
        .iter()
        .find(|d| d.mount_point().to_string_lossy().to_lowercase() == mount_prefix)
        .or_else(|| {
            disks.iter().find(|d| {
                d.mount_point()
                    .to_string_lossy()
                    .to_lowercase()
                    .starts_with(&mount_prefix)
            })
        })
        .or_else(|| disks.iter().next());

    if let Some(disk) = primary {
        let total = disk.total_space();
        let free = disk.available_space();
        let used = total.saturating_sub(free);
        let name = disk.name().to_string_lossy().trim().to_string();
        let volume_name = if name.is_empty() {
            format!("Disco Local ({})", sys_drive)
        } else {
            format!("{} ({})", name, sys_drive)
        };
        (volume_name, total, used, free)
    } else {
        (format!("Disco Local ({})", sys_drive), 0, 0, 0)
    }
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

fn scan_system_data(home: &Path) -> StorageCategory {
    let mut items = Vec::new();
    let local = local_app_data(home);
    let roaming = roaming_app_data(home);

    let direct_targets = [
        (
            "Archivos Temporales de Usuario",
            std::env::temp_dir(),
            CleanupSafety::Safe,
            "Archivos temporales de aplicaciones del usuario (%TEMP%).",
            "Mover a Papelera",
            true,
        ),
        (
            "Archivos Temporales de Windows",
            PathBuf::from(r"C:\Windows\Temp"),
            CleanupSafety::Safe,
            "Temporales del sistema operativo. Puede requerir permisos de administrador.",
            "Mover a Papelera",
            true,
        ),
        (
            "Volcados de Error (CrashDumps)",
            local.join("CrashDumps"),
            CleanupSafety::Safe,
            "Archivos de diagnóstico generados cuando una aplicación se cierra inesperadamente.",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de Shaders DirectX",
            local.join("D3DSCache"),
            CleanupSafety::Safe,
            "Shaders compilados temporalmente por DirectX; Windows los regenera automáticamente.",
            "Mover a Papelera",
            true,
        ),
        (
            "Informes de Error de Windows (WER)",
            local.join(r"Microsoft\Windows\WER"),
            CleanupSafety::Safe,
            "Logs antiguos enviados a Windows Error Reporting.",
            "Mover a Papelera",
            true,
        ),
    ];

    for (name, path, safety, desc, hint, can_trash) in direct_targets {
        if let Some(item) =
            measure_single_target(name, path, "system_data", safety, desc, hint, can_trash)
        {
            items.push(item);
        }
    }

    items.extend(scan_top_children(
        &local,
        "system_data",
        CleanupSafety::Review,
        "LocalAppData",
        "Datos locales y cachés de aplicaciones en %LOCALAPPDATA%.",
        "Revisar en Explorador",
        false,
        &[
            "Temp",
            "CrashDumps",
            "D3DSCache",
            "Docker",
            "Programs",
            "Microsoft",
            "Packages",
            "npm-cache",
            "pip",
            "uv",
            "pnpm",
            "Android",
            "ms-playwright",
        ],
        10,
    ));

    items.extend(scan_top_children(
        &roaming,
        "system_data",
        CleanupSafety::Review,
        "AppData",
        "Configuración y datos persistentes de aplicaciones en %APPDATA%.",
        "Revisar en Explorador",
        false,
        &["Microsoft", "npm-cache"],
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
        description: "Temporales de Windows, CrashDumps, cachés de DirectX y datos en AppData."
            .to_string(),
        items,
    }
}

fn scan_developer(home: &Path) -> StorageCategory {
    let local = local_app_data(home);
    let targets: Vec<(&str, PathBuf, CleanupSafety, &str, &str, bool)> = vec![
        (
            "Docker Desktop (WSL / VMs)",
            local.join("Docker"),
            CleanupSafety::Review,
            "Discos virtuales WSL2 e imágenes de Docker. Usa `docker system prune -a` para liberar espacio.",
            "docker system prune",
            false,
        ),
        (
            "Caché de Cargo (Rust)",
            home.join(".cargo").join("registry"),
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
            "Caché de npm (~/.npm)",
            home.join(".npm"),
            CleanupSafety::Safe,
            "Paquetes cacheados por npm.",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de npm (LocalAppData)",
            local.join("npm-cache"),
            CleanupSafety::Safe,
            "Paquetes cacheados por npm en Windows.",
            "Mover a Papelera",
            true,
        ),
        (
            "Store de pnpm",
            local.join("pnpm").join("store"),
            CleanupSafety::Safe,
            "Store global de paquetes pnpm (`pnpm store prune`).",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de Bun",
            home.join(".bun").join("install").join("cache"),
            CleanupSafety::Safe,
            "Caché de paquetes instalados con Bun.",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de Gradle",
            home.join(".gradle").join("caches"),
            CleanupSafety::Safe,
            "Dependencias cacheadas por Gradle (Android/Java).",
            "Mover a Papelera",
            true,
        ),
        (
            "Repositorio Maven (.m2)",
            home.join(".m2").join("repository"),
            CleanupSafety::Safe,
            "Artefactos Java/Kotlin descargados por Maven.",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de Go Modules",
            home.join("go").join("pkg").join("mod"),
            CleanupSafety::Safe,
            "Módulos descargados por Go (`go clean -modcache`).",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de pip (Python)",
            local.join("pip").join("Cache"),
            CleanupSafety::Safe,
            "Wheels y paquetes descargados por pip.",
            "Mover a Papelera",
            true,
        ),
        (
            "Caché de uv (Python)",
            local.join("uv").join("cache"),
            CleanupSafety::Safe,
            "Caché global de paquetes de uv.",
            "Mover a Papelera",
            true,
        ),
        (
            "Android SDK & Emuladores",
            local.join("Android").join("Sdk"),
            CleanupSafety::Review,
            "SDKs e imágenes de emuladores Android.",
            "Revisar en Android Studio",
            false,
        ),
        (
            "Caché de Playwright",
            local.join("ms-playwright"),
            CleanupSafety::Safe,
            "Navegadores cacheados por Playwright para pruebas.",
            "Mover a Papelera",
            true,
        ),
        (
            "Modelos de Ollama (IA Local)",
            home.join(".ollama").join("models"),
            CleanupSafety::Review,
            "Pesos de modelos LLM locales descargados con Ollama.",
            "ollama rm <modelo>",
            false,
        ),
        (
            "Caché de Hugging Face (IA)",
            home.join(".cache").join("huggingface"),
            CleanupSafety::Review,
            "Modelos y datasets descargados de Hugging Face.",
            "Revisar en Explorador",
            false,
        ),
        (
            "Modelos de LM Studio (IA)",
            home.join(".lmstudio").join("models"),
            CleanupSafety::Review,
            "Modelos GGUF locales de LM Studio.",
            "Revisar en Explorador",
            false,
        ),
        (
            "Datos de Gemini / Antigravity (~/.gemini)",
            home.join(".gemini"),
            CleanupSafety::Review,
            "Plugins, caché y sesiones locales de Gemini / Antigravity.",
            "Revisar en Explorador",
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
    StorageCategory {
        id: "developer".to_string(),
        name: "Desarrollador e IA".to_string(),
        color: "#30d158".to_string(),
        size,
        reclaimable_size: size,
        description: "Docker/WSL, cachés de Cargo/npm/Gradle/pip y modelos de IA locales."
            .to_string(),
        items,
    }
}

fn scan_applications(home: &Path) -> StorageCategory {
    let local = local_app_data(home);
    let mut items = Vec::new();
    for dir in [
        PathBuf::from(r"C:\Program Files"),
        PathBuf::from(r"C:\Program Files (x86)"),
        local.join("Programs"),
    ] {
        if !dir.exists() {
            continue;
        }
        items.extend(scan_top_children(
            &dir,
            "applications",
            CleanupSafety::System,
            "",
            "Aplicación instalada en Windows.",
            "Abrir en Explorador",
            false,
            &["WindowsApps", "Common Files"],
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
        description: "Aplicaciones instaladas ordenadas por su peso en disco.".to_string(),
        items,
    }
}

fn scan_documents_and_downloads(home: &Path) -> StorageCategory {
    let mut items = Vec::new();
    let downloads = dirs::download_dir().unwrap_or_else(|| home.join("Downloads"));

    if let Ok(entries) = fs::read_dir(&downloads) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                let ext_lower = ext.to_lowercase();
                if matches!(ext_lower.as_str(), "exe" | "msi" | "msix" | "iso") {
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
                            description: "Instalador descargado (.exe/.msi/.msix/.iso) que suele poder eliminarse tras instalar.".to_string(),
                            action_hint: "Mover a Papelera".to_string(),
                            can_trash: true,
                        });
                    }
                }
            }
        }
    }

    let user_dirs = [
        ("Descargas (Total)", downloads),
        (
            "Documentos",
            dirs::document_dir().unwrap_or_else(|| home.join("Documents")),
        ),
        (
            "Escritorio",
            dirs::desktop_dir().unwrap_or_else(|| home.join("Desktop")),
        ),
    ];

    for (label, path) in user_dirs {
        if let Some(item) = measure_single_target(
            label,
            path,
            "documents",
            CleanupSafety::Review,
            "Archivos personales en tu carpeta de usuario.",
            "Abrir en Explorador",
            false,
        ) {
            items.push(item);
        }
    }

    items.sort_by(|a, b| b.size.cmp(&a.size));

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
        description: "Descargas, Documentos, Escritorio e instaladores (.exe/.msi/.iso) olvidados."
            .to_string(),
        items,
    }
}

fn scan_media(home: &Path) -> StorageCategory {
    let targets = [
        (
            "Imágenes y Fotos",
            dirs::picture_dir().unwrap_or_else(|| home.join("Pictures")),
            CleanupSafety::System,
            "Fotos e imágenes locales.",
        ),
        (
            "Videos",
            dirs::video_dir().unwrap_or_else(|| home.join("Videos")),
            CleanupSafety::Review,
            "Videos, grabaciones de pantalla y proyectos de edición.",
        ),
        (
            "Música",
            dirs::audio_dir().unwrap_or_else(|| home.join("Music")),
            CleanupSafety::Review,
            "Biblioteca de música local y audio.",
        ),
    ];

    let mut items: Vec<StorageItem> = targets
        .into_iter()
        .filter_map(|(name, path, safety, desc)| {
            measure_single_target(
                name,
                path,
                "media",
                safety,
                desc,
                "Abrir en Explorador",
                false,
            )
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
        name: "Fotos, Videos y Música".to_string(),
        color: "#ffd60a".to_string(),
        size,
        reclaimable_size,
        description: "Imágenes, videos y archivos de audio locales.".to_string(),
        items,
    }
}

fn scan_cloud_and_trash(home: &Path) -> (StorageCategory, StorageCategory) {
    let mut cloud_items = Vec::new();

    if let Ok(entries) = fs::read_dir(home) {
        for entry in entries.filter_map(|e| e.ok()) {
            let file_name = entry.file_name().to_string_lossy().to_string();
            let lower = file_name.to_lowercase();
            if lower == "onedrive"
                || lower.starts_with("onedrive -")
                || lower == "google drive"
                || lower == "dropbox"
            {
                let path = entry.path();
                if path.is_dir() {
                    if let Some(item) = measure_single_target(
                        &file_name,
                        path,
                        "cloud",
                        CleanupSafety::Review,
                        "Carpeta sincronizada con la nube. Puedes liberar copias locales desde la app de sincronización.",
                        "Abrir en Explorador",
                        false,
                    ) {
                        cloud_items.push(item);
                    }
                }
            }
        }
    }

    cloud_items.sort_by(|a, b| b.size.cmp(&a.size));
    let cloud_size: u64 = cloud_items.iter().map(|i| i.size).sum();
    let cloud_cat = StorageCategory {
        id: "cloud".to_string(),
        name: "Nube Local (OneDrive / Drive)".to_string(),
        color: "#64d2ff".to_string(),
        size: cloud_size,
        reclaimable_size: cloud_size,
        description: "Carpetas de OneDrive, Google Drive o Dropbox ocupando espacio local."
            .to_string(),
        items: cloud_items,
    };

    let mut trash_items = Vec::new();
    let trash_size = crate::trash::get_trash_size().unwrap_or(0);
    if trash_size > 0 {
        trash_items.push(StorageItem {
            name: "Papelera de Reciclaje".to_string(),
            path: "shell:RecycleBinFolder".to_string(),
            size: trash_size,
            logical_size: trash_size,
            category_id: "trash".to_string(),
            safety: CleanupSafety::Safe,
            description: "Archivos eliminados esperando ser vaciados permanentemente.".to_string(),
            action_hint: "Vaciar Papelera".to_string(),
            can_trash: false,
        });
    }

    let trash_cat = StorageCategory {
        id: "trash".to_string(),
        name: "Papelera de Reciclaje".to_string(),
        color: "#8e8e93".to_string(),
        size: trash_size,
        reclaimable_size: trash_size,
        description: "Espacio que puedes recuperar de inmediato vaciando la Papelera.".to_string(),
        items: trash_items,
    };

    (cloud_cat, trash_cat)
}

pub fn analyze_windows_storage() -> Result<MacStorageAnalysis, String> {
    let home = dirs::home_dir().ok_or_else(|| "Home directory not found".to_string())?;
    let (volume_name, total_bytes, used_bytes, free_bytes) = get_primary_volume_stats();

    let (system_data, developer, applications, documents, media, (cloud, trash)) =
        std::thread::scope(|s| {
            let h_sys = s.spawn(|| scan_system_data(&home));
            let h_dev = s.spawn(|| scan_developer(&home));
            let h_apps = s.spawn(|| scan_applications(&home));
            let h_docs = s.spawn(|| scan_documents_and_downloads(&home));
            let h_media = s.spawn(|| scan_media(&home));
            let h_cloud_trash = s.spawn(|| scan_cloud_and_trash(&home));

            (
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

    Ok(MacStorageAnalysis {
        volume_name,
        total_bytes,
        used_bytes,
        free_bytes,
        has_full_disk_access: true,
        local_snapshots: Vec::new(),
        categories,
        top_reclaimable,
    })
}
