#![allow(unexpected_cfgs)]

use gpui::{actions, App, KeyBinding};
#[cfg(target_os = "macos")]
use gpui::{Menu, MenuItem, OsAction, SystemMenuType};

actions!(
    mcclean,
    [
        AboutApp,
        HideApp,
        HideOthers,
        ShowAllApps,
        QuitApp,
        SmartScan,
        RescanCurrent,
        EmptyTrashAction,
        CloseWindow,
        UndoAction,
        RedoAction,
        CutAction,
        CopyAction,
        PasteAction,
        SelectAllAction,
        ToggleSidebar,
        ToggleMenuBarItem,
        QuickSearch,
        ToggleFullscreen,
        MinimizeWindow,
        ZoomWindow,
        ResizeCompact,
        ResizeStandard,
        ResizeWide,
        GoDashboard,
        GoStorage,
        GoExplorer,
        GoSystemJunk,
        GoLargeFiles,
        GoDuplicates,
        GoApplications,
        GoHomebrew,
        GoDevTools,
        GoProcesses,
    ]
);

#[cfg(target_os = "macos")]
pub fn setup_menus_and_keys(cx: &mut App) {
    // Global app-level macOS actions
    cx.on_action(|_: &QuitApp, cx| cx.quit());
    cx.on_action(|_: &HideApp, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAllApps, cx| cx.unhide_other_apps());

    // Keyboard shortcuts (macOS standard bindings)
    cx.bind_keys([
        KeyBinding::new("cmd-q", QuitApp, None),
        KeyBinding::new("cmd-h", HideApp, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-m", MinimizeWindow, None),
        KeyBinding::new("ctrl-cmd-f", ToggleFullscreen, None),
        KeyBinding::new("cmd-\\", ToggleSidebar, None),
        KeyBinding::new("cmd-k", QuickSearch, None),
        KeyBinding::new("cmd-f", QuickSearch, None),
        KeyBinding::new("cmd-r", SmartScan, None),
        KeyBinding::new("cmd-shift-r", RescanCurrent, None),
        KeyBinding::new("cmd-shift-backspace", EmptyTrashAction, None),
        KeyBinding::new("cmd-z", UndoAction, None),
        KeyBinding::new("cmd-shift-z", RedoAction, None),
        KeyBinding::new("cmd-x", CutAction, None),
        KeyBinding::new("cmd-c", CopyAction, None),
        KeyBinding::new("cmd-v", PasteAction, None),
        KeyBinding::new("cmd-a", SelectAllAction, None),
        KeyBinding::new("cmd-1", GoDashboard, None),
        KeyBinding::new("cmd-2", GoStorage, None),
        KeyBinding::new("cmd-3", GoExplorer, None),
        KeyBinding::new("cmd-4", GoSystemJunk, None),
        KeyBinding::new("cmd-5", GoLargeFiles, None),
        KeyBinding::new("cmd-6", GoDuplicates, None),
        KeyBinding::new("cmd-7", GoApplications, None),
        KeyBinding::new("cmd-8", GoHomebrew, None),
        KeyBinding::new("cmd-9", GoDevTools, None),
        KeyBinding::new("cmd-0", GoProcesses, None),
    ]);

    cx.set_menus(vec![
        Menu {
            name: "McClean".into(),
            items: vec![
                MenuItem::action("Acerca de McClean", AboutApp),
                MenuItem::separator(),
                MenuItem::os_submenu("Servicios", SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::action("Ocultar McClean", HideApp),
                MenuItem::action("Ocultar Otros", HideOthers),
                MenuItem::action("Mostrar Todo", ShowAllApps),
                MenuItem::separator(),
                MenuItem::action("Salir de McClean", QuitApp),
            ],
        },
        Menu {
            name: "Archivo".into(),
            items: vec![
                MenuItem::action("Escaneo Inteligente", SmartScan),
                MenuItem::action("Re-escanear Vista Actual", RescanCurrent),
                MenuItem::separator(),
                MenuItem::action("Vaciar Papelera", EmptyTrashAction),
                MenuItem::separator(),
                MenuItem::action("Cerrar Ventana", CloseWindow),
            ],
        },
        Menu {
            name: "Edición".into(),
            items: vec![
                MenuItem::os_action("Deshacer", UndoAction, OsAction::Undo),
                MenuItem::os_action("Rehacer", RedoAction, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Cortar", CutAction, OsAction::Cut),
                MenuItem::os_action("Copiar", CopyAction, OsAction::Copy),
                MenuItem::os_action("Pegar", PasteAction, OsAction::Paste),
                MenuItem::os_action("Seleccionar Todo", SelectAllAction, OsAction::SelectAll),
            ],
        },
        Menu {
            name: "Vista".into(),
            items: vec![
                MenuItem::action("Mostrar / Ocultar Barra Lateral", ToggleSidebar),
                MenuItem::action("Mostrar / Ocultar Monitor en Barra de Menús", ToggleMenuBarItem),
                MenuItem::action("Búsqueda Rápida", QuickSearch),
                MenuItem::separator(),
                MenuItem::action("Resumen", GoDashboard),
                MenuItem::action("Radiografía Mac", GoStorage),
                MenuItem::action("Explorador de Espacio", GoExplorer),
                MenuItem::action("Basura del Sistema", GoSystemJunk),
                MenuItem::action("Archivos Grandes", GoLargeFiles),
                MenuItem::action("Duplicados", GoDuplicates),
                MenuItem::action("Aplicaciones", GoApplications),
                MenuItem::action("Homebrew", GoHomebrew),
                MenuItem::action("Herramientas Dev", GoDevTools),
                MenuItem::action("Procesos", GoProcesses),
                MenuItem::separator(),
                MenuItem::action("Pantalla Completa", ToggleFullscreen),
            ],
        },
        // Named "Window" so GPUI registers NSApplication.setWindowsMenu_,
        // which enables native macOS Move & Resize / Tiling (Left, Right, Top, Bottom, Fill, Center).
        Menu {
            name: "Window".into(),
            items: vec![
                MenuItem::action("Minimizar", MinimizeWindow),
                MenuItem::action("Zoom", ZoomWindow),
                MenuItem::separator(),
                MenuItem::action("Tamaño Compacto (Vertical)", ResizeCompact),
                MenuItem::action("Tamaño Estándar", ResizeStandard),
                MenuItem::action("Tamaño Amplio", ResizeWide),
            ],
        },
    ]);
}

#[cfg(not(target_os = "macos"))]
pub fn setup_menus_and_keys(cx: &mut App) {
    cx.on_action(|_: &QuitApp, cx| cx.quit());

    cx.bind_keys([
        KeyBinding::new("ctrl-q", QuitApp, None),
        KeyBinding::new("ctrl-w", CloseWindow, None),
        KeyBinding::new("f11", ToggleFullscreen, None),
        KeyBinding::new("ctrl-\\", ToggleSidebar, None),
        KeyBinding::new("ctrl-k", QuickSearch, None),
        KeyBinding::new("ctrl-f", QuickSearch, None),
        KeyBinding::new("ctrl-r", SmartScan, None),
        KeyBinding::new("ctrl-shift-r", RescanCurrent, None),
        KeyBinding::new("ctrl-shift-backspace", EmptyTrashAction, None),
        KeyBinding::new("ctrl-z", UndoAction, None),
        KeyBinding::new("ctrl-y", RedoAction, None),
        KeyBinding::new("ctrl-shift-z", RedoAction, None),
        KeyBinding::new("ctrl-x", CutAction, None),
        KeyBinding::new("ctrl-c", CopyAction, None),
        KeyBinding::new("ctrl-v", PasteAction, None),
        KeyBinding::new("ctrl-a", SelectAllAction, None),
        KeyBinding::new("ctrl-1", GoDashboard, None),
        KeyBinding::new("ctrl-2", GoStorage, None),
        KeyBinding::new("ctrl-3", GoExplorer, None),
        KeyBinding::new("ctrl-4", GoSystemJunk, None),
        KeyBinding::new("ctrl-5", GoLargeFiles, None),
        KeyBinding::new("ctrl-6", GoDuplicates, None),
        KeyBinding::new("ctrl-7", GoApplications, None),
        KeyBinding::new("ctrl-8", GoHomebrew, None),
        KeyBinding::new("ctrl-9", GoDevTools, None),
        KeyBinding::new("ctrl-0", GoProcesses, None),
    ]);
}
