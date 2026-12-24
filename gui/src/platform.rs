#[cfg(target_os = "macos")]
mod inner {
    pub const IS_MACOS: bool = true;
    pub const SEARCH_SHORTCUT: &str = "⌘K";
    pub const FILE_MANAGER_NAME: &str = "Finder";
    pub const DEFAULT_ROOT: &str = "/";
    pub const DISK_LABEL: &str = "Disco (APFS)";
    pub const STORAGE_NAV_LABEL: &str = "Radiografía Mac";
    pub const STORAGE_VIEW_SUBTITLE: &str =
        "Espacio físico real en APFS (st_blocks) — enfocado en lo que consume tu Mac";
    pub const STORAGE_LOADING_TITLE: &str = "Analizando categorías de macOS en paralelo...";
    pub const STORAGE_LOADING_SUBTITLE: &str =
        "Midiendo Cachés, Application Support, Desarrollador, Apps y Nube local";
    pub const STORAGE_TOP_TITLE: &str = "Top Recuperable en tu Mac";
    pub const STORAGE_DEFAULT_VOLUME: &str = "Macintosh HD";
    pub const DASHBOARD_TITLE: &str = "Resumen de tu Mac";
    pub const DASHBOARD_SCAN_BUSY: &str = "Escaneando Mac...";
    pub const DASHBOARD_STORAGE_HINT: &str = "Ver Radiografía Mac →";
    pub const DASHBOARD_TRASH_LABEL: &str = "Papelera de macOS";
    pub const ABOUT_TEXT: &str = "McClean 0.2.0 — Utilidad nativa de almacenamiento para macOS";

    pub const PKG_NAV_LABEL: &str = "Homebrew";
    pub const PKG_COMPACT_LABEL: &str = "Brew";
    pub const PKG_TITLE: &str = "Homebrew";
    pub const PKG_COUNT_SUFFIX: &str = "fórmulas detectadas (outdated + leaves)";
    pub const PKG_UPGRADING_TOAST: &str = "Actualizando paquetes de Homebrew...";
    pub const PKG_UPGRADED_TOAST: &str = "Homebrew actualizado correctamente.";
    pub const PKG_UPGRADE_WARN_TOAST: &str = "brew upgrade terminó con advertencias.";
    pub const PKG_LOADING_TITLE: &str = "Consultando Homebrew...";
    pub const PKG_LOADING_SUBTITLE: &str =
        "Leyendo fórmulas desactualizadas y paquetes instalados";
    pub const PKG_EMPTY_TITLE: &str = "Sin paquetes de Homebrew";
    pub const PKG_EMPTY_SUBTITLE: &str =
        "No se detectaron fórmulas instaladas o Homebrew no está disponible.";
    pub const PKG_UNINSTALL_CONFIRM_TITLE: &str = "Desinstalar Paquete Homebrew";
    pub const PKG_UNINSTALL_CMD_LABEL: &str = "brew uninstall";

    pub const APP_ACTION_LABEL: &str = "Papelera";
    pub const APP_CONFIRM_TITLE: &str = "Mover Aplicación a la Papelera";
    pub const APP_CONFIRM_BTN: &str = "Confirmar";
    pub const APP_SCAN_LOADING_TITLE: &str = "Escaneando /Applications...";
    pub const APP_SCAN_LOADING_SUBTITLE: &str =
        "Midiendo tamaño físico real de cada aplicación instalada";
    pub const APP_ORPHANS_LOADING_SUBTITLE: &str =
        "Comparando ~/Library contra las apps actualmente instaladas";
    pub const APP_NO_LEFTOVERS: &str = "No se encontraron archivos asociados en ~/Library.";

    pub const STARTUP_SUBTITLE_SUFFIX: &str = "LaunchAgents y LaunchDaemons detectados";
    pub const STARTUP_LOADING_TITLE: &str = "Leyendo LaunchAgents y LaunchDaemons...";
    pub const STARTUP_LOADING_SUBTITLE: &str = "Consultando servicios de inicio en macOS";
    pub const STARTUP_ERROR_PREFIX: &str = "Error launchctl";

    pub const PRIVACY_SUBTITLE: &str =
        "Historial y rastros locales de navegadores (Safari, Chrome, Firefox)";

    pub const JUNK_LOADING_SUBTITLE: &str =
        "Escaneando ~/Library/Caches, ~/Library/Logs, /Library/Caches y /Library/Logs";
    pub const LARGE_FILES_SUBTITLE_PREFIX: &str =
        "En Descargas, Documentos, Escritorio y Películas";
    pub const LARGE_FILES_LOADING_SUBTITLE: &str =
        "Midiendo tamaño físico real en Descargas, Documentos, Escritorio y Películas";
    pub const EXPLORER_LOADING_TITLE: &str = "Calculando tamaños físicos APFS...";
    pub const EXPLORER_LOADING_SUBTITLE: &str =
        "Excluyendo firmlinks duplicados y midiendo bloques asignados en disco";
    pub const DEV_LOADING_SUBTITLE: &str =
        "Escaneando proyectos en ~ y contenedores/imágenes de Docker y Podman";
}

#[cfg(not(target_os = "macos"))]
mod inner {
    pub const IS_MACOS: bool = false;
    pub const SEARCH_SHORTCUT: &str = "Ctrl+K";
    pub const FILE_MANAGER_NAME: &str = "Explorador";
    pub const DEFAULT_ROOT: &str = "C:\\";
    pub const DISK_LABEL: &str = "Disco (C:)";
    pub const STORAGE_NAV_LABEL: &str = "Radiografía PC";
    pub const STORAGE_VIEW_SUBTITLE: &str =
        "Espacio real ocupado en Windows — enfocado en lo que consume tu PC";
    pub const STORAGE_LOADING_TITLE: &str = "Analizando categorías de Windows en paralelo...";
    pub const STORAGE_LOADING_SUBTITLE: &str =
        "Midiendo Temporales, AppData, Desarrollador, Apps y Nube local";
    pub const STORAGE_TOP_TITLE: &str = "Top Recuperable en tu PC";
    pub const STORAGE_DEFAULT_VOLUME: &str = "Disco Local (C:)";
    pub const DASHBOARD_TITLE: &str = "Resumen de tu PC";
    pub const DASHBOARD_SCAN_BUSY: &str = "Escaneando PC...";
    pub const DASHBOARD_STORAGE_HINT: &str = "Ver Radiografía PC →";
    pub const DASHBOARD_TRASH_LABEL: &str = "Papelera de Reciclaje";
    pub const ABOUT_TEXT: &str = "McClean 0.2.0 — Utilidad nativa de almacenamiento para Windows";

    pub const PKG_NAV_LABEL: &str = "Winget";
    pub const PKG_COMPACT_LABEL: &str = "Winget";
    pub const PKG_TITLE: &str = "Winget";
    pub const PKG_COUNT_SUFFIX: &str = "paquetes detectados (actualizables + instalados)";
    pub const PKG_UPGRADING_TOAST: &str = "Actualizando paquetes de Winget...";
    pub const PKG_UPGRADED_TOAST: &str = "Paquetes de Winget actualizados correctamente.";
    pub const PKG_UPGRADE_WARN_TOAST: &str = "winget upgrade terminó con advertencias.";
    pub const PKG_LOADING_TITLE: &str = "Consultando Winget...";
    pub const PKG_LOADING_SUBTITLE: &str =
        "Leyendo actualizaciones disponibles y paquetes instalados";
    pub const PKG_EMPTY_TITLE: &str = "Sin paquetes de Winget";
    pub const PKG_EMPTY_SUBTITLE: &str =
        "No se detectaron paquetes administrados por Winget o winget no está disponible.";
    pub const PKG_UNINSTALL_CONFIRM_TITLE: &str = "Desinstalar Paquete Winget";
    pub const PKG_UNINSTALL_CMD_LABEL: &str = "winget uninstall";

    pub const APP_ACTION_LABEL: &str = "Desinstalar";
    pub const APP_CONFIRM_TITLE: &str = "Desinstalar Aplicación";
    pub const APP_CONFIRM_BTN: &str = "Desinstalar";
    pub const APP_SCAN_LOADING_TITLE: &str = "Leyendo programas instalados...";
    pub const APP_SCAN_LOADING_SUBTITLE: &str =
        "Consultando el registro de desinstalación de Windows";
    pub const APP_ORPHANS_LOADING_SUBTITLE: &str =
        "Comparando AppData contra las apps actualmente instaladas";
    pub const APP_NO_LEFTOVERS: &str = "No se encontraron archivos asociados en AppData.";

    pub const STARTUP_SUBTITLE_SUFFIX: &str = "elementos de inicio (Registro + carpeta Startup)";
    pub const STARTUP_LOADING_TITLE: &str = "Leyendo elementos de inicio...";
    pub const STARTUP_LOADING_SUBTITLE: &str =
        "Consultando el registro de Windows y la carpeta Startup";
    pub const STARTUP_ERROR_PREFIX: &str = "Error de inicio";

    pub const PRIVACY_SUBTITLE: &str =
        "Historial y rastros locales de navegadores (Chrome, Edge, Brave, Opera, Firefox)";

    pub const JUNK_LOADING_SUBTITLE: &str =
        "Escaneando %TEMP%, C:\\Windows\\Temp, CrashDumps, D3DSCache y cachés de Explorer";
    pub const LARGE_FILES_SUBTITLE_PREFIX: &str =
        "En Descargas, Documentos, Escritorio y Videos";
    pub const LARGE_FILES_LOADING_SUBTITLE: &str =
        "Midiendo tamaño en Descargas, Documentos, Escritorio y Videos";
    pub const EXPLORER_LOADING_TITLE: &str = "Calculando tamaños en disco...";
    pub const EXPLORER_LOADING_SUBTITLE: &str =
        "Excluyendo carpetas protegidas y puntos de reanálisis NTFS";
    pub const DEV_LOADING_SUBTITLE: &str =
        "Escaneando proyectos en tu carpeta de usuario y contenedores Docker/Podman";
}

pub use inner::*;
