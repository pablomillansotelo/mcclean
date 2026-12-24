use crate::menus::*;
use crate::platform;
use crate::theme::*;
use crate::titlebar;
use crate::tray::MenuBarMonitor;
use gpui::{
    div, prelude::*, px, rgb, rgba, size, Context, FocusHandle, KeyDownEvent, MouseButton, Pixels,
    Window, WindowControlArea,
};
use mcclean_core::{
    apps::{find_associated_files, scan_apps, scan_orphaned_app_data, uninstall_app, OrphanedAppData},
    brew::{scan_brew, uninstall_brew, update_brew, update_brew_package},
    dev::scan_dev_tools,
    duplicates::{scan_duplicates, DuplicateGroup},
    privacy::{clean_privacy, scan_privacy},
    scan_system,
    space::{analyze_directory, scan_large_files},
    startup::{scan_startup_items, toggle_startup_item, StartupItem},
    storage::{
        analyze_mac_storage, check_full_disk_access, evict_icloud_path, MacStorageAnalysis,
    },
    sys::{get_processes, get_system_stats, kill_process, ProcessInfo, SystemStats},
    trash::{empty_trash, get_trash_size, move_to_trash},
    ScanResult,
};
use std::collections::HashMap;
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    SizeDesc,
    NameAsc,
    AgeDesc,
    CpuDesc,
}

#[derive(Clone)]
pub enum ConfirmAction {
    EmptyTrash,
    CleanAllSystemJunk(usize),
    CleanOldDuplicates(usize),
    CleanStaleDev(u64, usize),
    KillProcess(u32, String),
    UninstallBrew(String, String),
    TrashApp(String, String),
    TrashOrphan(String, String),
    EvictICloud(String, String),
}

impl ConfirmAction {
    pub fn title(&self) -> &'static str {
        match self {
            ConfirmAction::EmptyTrash => "Vaciar Papelera",
            ConfirmAction::CleanAllSystemJunk(_) => "Limpiar Basura del Sistema",
            ConfirmAction::CleanOldDuplicates(_) => "Limpiar Copias Duplicadas",
            ConfirmAction::CleanStaleDev(_, _) => "Limpiar Proyectos Antiguos",
            ConfirmAction::KillProcess(_, _) => "Finalizar Proceso",
            ConfirmAction::UninstallBrew(_, _) => platform::PKG_UNINSTALL_CONFIRM_TITLE,
            ConfirmAction::TrashApp(_, _) => platform::APP_CONFIRM_TITLE,
            ConfirmAction::TrashOrphan(_, _) => "Eliminar Restos Huérfanos",
            ConfirmAction::EvictICloud(_, _) => "Liberar Copia Local de iCloud",
        }
    }

    pub fn prompt(&self) -> String {
        match self {
            ConfirmAction::EmptyTrash => {
                "Se eliminarán permanentemente todos los archivos en la Papelera. Esta acción no se puede deshacer.".to_string()
            }
            ConfirmAction::CleanAllSystemJunk(n) => {
                format!("Se moverán los {} elementos de cachés y logs a la Papelera.", n)
            }
            ConfirmAction::CleanOldDuplicates(n) => {
                format!(
                    "Se moverán a la Papelera las copias antiguas de {} grupos duplicados (conservando la copia más reciente).",
                    n
                )
            }
            ConfirmAction::CleanStaleDev(days, n) => {
                format!(
                    "Se moverán a la Papelera {} carpetas de build/dependencias de proyectos sin modificar en más de {} días.",
                    n, days
                )
            }
            ConfirmAction::KillProcess(pid, name) => {
                format!("Se cerrará forzosamente el proceso '{}' (PID {}). Los cambios sin guardar podrían perderse.", name, pid)
            }
            ConfirmAction::UninstallBrew(_, name) => {
                format!(
                    "Se ejecutará `{}` para eliminar '{}'.",
                    platform::PKG_UNINSTALL_CMD_LABEL,
                    name
                )
            }
            ConfirmAction::TrashApp(_, name) => {
                if platform::IS_MACOS {
                    format!("Se moverá '{}' a la Papelera. Podrás restaurarla desde Finder si la necesitas.", name)
                } else {
                    format!("Se ejecutará el desinstalador de '{}'.", name)
                }
            }
            ConfirmAction::TrashOrphan(_, name) => {
                format!("Se moverá la carpeta huérfana '{}' a la Papelera.", name)
            }
            ConfirmAction::EvictICloud(_, name) => {
                format!(
                    "Se ejecutará `brctl evict` sobre '{}' para liberar su espacio local en el SSD. El archivo seguirá seguro en iCloud.",
                    name
                )
            }
        }
    }

    pub fn confirm_label(&self) -> &'static str {
        match self {
            ConfirmAction::EvictICloud(_, _) => "Liberar Local",
            ConfirmAction::EmptyTrash => "Vaciar Papelera",
            ConfirmAction::KillProcess(_, _) => "Finalizar",
            ConfirmAction::UninstallBrew(_, _) => "Desinstalar",
            ConfirmAction::TrashApp(_, _) => platform::APP_CONFIRM_BTN,
            _ => "Confirmar",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Dashboard,
    Storage,
    SpaceExplorer,
    SystemJunk,
    LargeFiles,
    Duplicates,
    Applications,
    Homebrew,
    DevTools,
    Startup,
    Privacy,
    Processes,
}

pub struct McCleanApp {
    pub focus_handle: FocusHandle,
    pub active_tab: ActiveTab,
    pub sidebar_override: Option<bool>,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub stats: Option<SystemStats>,
    pub trash_bytes: u64,
    pub has_full_disk_access: bool,
    pub menu_bar: MenuBarMonitor,
    pub toast: Option<(String, bool)>, // (message, is_error)
    pub pending_confirm: Option<ConfirmAction>,

    // Quick search & sort
    pub search_open: bool,
    pub search_query: String,
    pub sort_mode: SortMode,

    // Smart scan / Dashboard
    pub smart_scanning: bool,

    // Storage Analyzer (Radiografía Mac)
    pub storage: Option<MacStorageAnalysis>,
    pub storage_loading: bool,
    pub storage_error: Option<String>,
    pub selected_category: Option<String>,

    // Space Explorer
    pub explorer_path: String,
    pub explorer_history: Vec<String>,
    pub explorer_items: Vec<ScanResult>,
    pub explorer_loading: bool,

    // System Junk
    pub system_junk: Vec<ScanResult>,
    pub system_junk_loading: bool,
    pub system_junk_scanned: bool,

    // Large Files
    pub large_files: Vec<ScanResult>,
    pub large_files_loading: bool,
    pub large_files_scanned: bool,

    // Duplicates
    pub duplicates: Vec<DuplicateGroup>,
    pub duplicates_loading: bool,
    pub duplicates_scanned: bool,

    // Applications & Orphans
    pub apps: Vec<ScanResult>,
    pub apps_loading: bool,
    pub apps_scanned: bool,
    pub app_leftovers: HashMap<String, Vec<String>>,
    pub apps_show_orphans: bool,
    pub orphaned_apps: Vec<OrphanedAppData>,
    pub orphans_loading: bool,
    pub orphans_scanned: bool,

    // Homebrew
    pub brew_items: Vec<ScanResult>,
    pub brew_loading: bool,
    pub brew_scanned: bool,
    pub brew_busy: bool,

    // Dev Tools
    pub dev_items: Vec<ScanResult>,
    pub dev_loading: bool,
    pub dev_scanned: bool,
    pub dev_min_age_days: u64,

    // Startup
    pub startup_items: Vec<StartupItem>,
    pub startup_loading: bool,
    pub startup_scanned: bool,

    // Privacy
    pub privacy_items: Vec<ScanResult>,
    pub privacy_loading: bool,
    pub privacy_scanned: bool,

    // Processes
    pub processes: Vec<ProcessInfo>,
    pub processes_loading: bool,
}

impl McCleanApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let home = dirs::home_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| platform::DEFAULT_ROOT.to_string());

        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle);
        let vp = window.viewport_size();

        let has_fda = dirs::home_dir()
            .map(|h| check_full_disk_access(&h))
            .unwrap_or(true);

        let mut app = Self {
            focus_handle,
            active_tab: ActiveTab::Dashboard,
            sidebar_override: None,
            viewport_width: f32::from(vp.width),
            viewport_height: f32::from(vp.height),
            stats: None,
            trash_bytes: get_trash_size().unwrap_or(0),
            has_full_disk_access: has_fda,
            menu_bar: MenuBarMonitor::new(),
            toast: None,
            pending_confirm: None,
            search_open: false,
            search_query: String::new(),
            sort_mode: SortMode::SizeDesc,
            smart_scanning: false,
            storage: None,
            storage_loading: false,
            storage_error: None,
            selected_category: None,
            explorer_path: home,
            explorer_history: Vec::new(),
            explorer_items: Vec::new(),
            explorer_loading: false,
            system_junk: Vec::new(),
            system_junk_loading: false,
            system_junk_scanned: false,
            large_files: Vec::new(),
            large_files_loading: false,
            large_files_scanned: false,
            duplicates: Vec::new(),
            duplicates_loading: false,
            duplicates_scanned: false,
            apps: Vec::new(),
            apps_loading: false,
            apps_scanned: false,
            app_leftovers: HashMap::new(),
            apps_show_orphans: false,
            orphaned_apps: Vec::new(),
            orphans_loading: false,
            orphans_scanned: false,
            brew_items: Vec::new(),
            brew_loading: false,
            brew_scanned: false,
            brew_busy: false,
            dev_items: Vec::new(),
            dev_loading: false,
            dev_scanned: false,
            dev_min_age_days: 0,
            startup_items: Vec::new(),
            startup_loading: false,
            startup_scanned: false,
            privacy_items: Vec::new(),
            privacy_loading: false,
            privacy_scanned: false,
            processes: Vec::new(),
            processes_loading: false,
        };

        // Kick off initial stats + storage analysis in background
        app.refresh_stats(cx);
        app.trigger_storage_scan(cx);
        app.start_stats_polling(cx);
        app
    }

    fn start_stats_polling(&self, cx: &mut Context<Self>) {
        let bg = cx.background_executor().clone();
        cx.spawn(async move |this, cx| loop {
            bg.timer(Duration::from_secs(5)).await;
            let (stats, trash) = bg
                .spawn(async {
                    let s = get_system_stats().ok();
                    let t = get_trash_size().unwrap_or(0);
                    (s, t)
                })
                .await;
            let updated = this.update(cx, |app, cx| {
                if let Some(s) = stats {
                    app.sync_menu_bar(&s);
                    app.stats = Some(s);
                }
                app.trash_bytes = trash;
                cx.notify();
            });
            if updated.is_err() {
                break;
            }
        })
        .detach();
    }

    pub fn sync_menu_bar(&self, stats: &SystemStats) {
        let mem_pct = if stats.memory.total > 0 {
            (stats.memory.used as f32 / stats.memory.total as f32 * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        let disk_pct = if stats.disk.total > 0 {
            ((stats.disk.total.saturating_sub(stats.disk.free)) as f32 / stats.disk.total as f32
                * 100.0)
                .clamp(0.0, 100.0)
        } else {
            0.0
        };
        let free_gb = stats.disk.free as f64 / 1_000_000_000.0;
        self.menu_bar
            .update(stats.cpu.load.clamp(0.0, 100.0), mem_pct, free_gb, disk_pct);
    }

    pub fn recheck_full_disk_access(&mut self, cx: &mut Context<Self>) {
        self.has_full_disk_access = dirs::home_dir()
            .map(|h| check_full_disk_access(&h))
            .unwrap_or(true);
        if self.has_full_disk_access {
            self.set_toast("Acceso Total al Disco verificado.", false, cx);
            self.trigger_storage_scan(cx);
        } else {
            self.set_toast(
                "Aún falta habilitar McClean en Privacidad > Acceso Total al Disco.",
                true,
                cx,
            );
        }
    }

    pub fn matches_query(&self, haystack: &str) -> bool {
        let q = self.search_query.trim();
        if q.is_empty() {
            return true;
        }
        haystack.to_lowercase().contains(&q.to_lowercase())
    }

    pub fn item_age_days(modified: Option<SystemTime>) -> Option<u64> {
        let m = modified?;
        let elapsed = SystemTime::now().duration_since(m).ok()?;
        Some(elapsed.as_secs() / 86400)
    }

    pub fn trigger_orphans_scan(&mut self, cx: &mut Context<Self>) {
        if self.orphans_loading {
            return;
        }
        self.orphans_loading = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async { scan_orphaned_app_data() });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.orphans_loading = false;
                app.orphans_scanned = true;
                if let Ok(items) = res {
                    app.orphaned_apps = items;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn clean_stale_dev_projects(&mut self, min_days: u64, cx: &mut Context<Self>) {
        let paths: Vec<String> = self
            .dev_items
            .iter()
            .filter(|i| {
                !i.path.starts_with("docker:")
                    && !i.path.starts_with("podman:")
                    && !i.path.starts_with("nix:")
            })
            .filter(|i| Self::item_age_days(i.modified).unwrap_or(0) >= min_days)
            .map(|i| i.path.clone())
            .collect();

        let mut cleaned = 0usize;
        for p in &paths {
            if move_to_trash(p).is_ok() {
                cleaned += 1;
                self.dev_items.retain(|i| i.path != *p);
            }
        }
        self.trash_bytes = get_trash_size().unwrap_or(self.trash_bytes);
        self.set_toast(
            format!(
                "Se movieron {} carpetas de proyectos (> {} días) a la Papelera.",
                cleaned, min_days
            ),
            false,
            cx,
        );
    }

    pub fn run_evict_icloud(&mut self, path: String, name: String, cx: &mut Context<Self>) {
        let p_clone = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { evict_icloud_path(&p_clone) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(_) => {
                    app.set_toast(
                        format!("Copia local liberada en iCloud: {}", name),
                        false,
                        cx,
                    );
                    app.trigger_storage_scan(cx);
                }
                Err(e) => app.set_toast(format!("No se pudo liberar {}: {}", name, e), true, cx),
            });
        })
        .detach();
    }

    pub fn handle_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            if self.pending_confirm.is_some() {
                self.pending_confirm = None;
                cx.notify();
                return;
            }
            if self.search_open {
                self.search_open = false;
                self.search_query.clear();
                cx.notify();
                return;
            }
        }
        if !self.search_open {
            return;
        }
        if event.keystroke.modifiers.platform || event.keystroke.modifiers.control {
            return;
        }
        match key {
            "backspace" => {
                self.search_query.pop();
                cx.notify();
            }
            "enter" => {
                cx.notify();
            }
            _ => {
                if let Some(ch) = &event.keystroke.key_char {
                    if !ch.chars().all(|c| c.is_control()) {
                        self.search_query.push_str(ch);
                        cx.notify();
                    }
                }
            }
        }
    }

    pub fn request_confirm(&mut self, action: ConfirmAction, cx: &mut Context<Self>) {
        self.pending_confirm = Some(action);
        cx.notify();
    }

    pub fn execute_confirmed(&mut self, cx: &mut Context<Self>) {
        let Some(action) = self.pending_confirm.take() else {
            return;
        };
        match action {
            ConfirmAction::EmptyTrash => self.run_empty_trash(cx),
            ConfirmAction::CleanAllSystemJunk(_) => self.trash_all_system_junk(cx),
            ConfirmAction::CleanOldDuplicates(_) => self.clean_all_old_duplicates(cx),
            ConfirmAction::CleanStaleDev(days, _) => self.clean_stale_dev_projects(days, cx),
            ConfirmAction::KillProcess(pid, name) => self.kill_process_by_pid(pid, name, cx),
            ConfirmAction::UninstallBrew(target, display) => {
                self.run_brew_uninstall(target, display, cx)
            }
            ConfirmAction::TrashApp(path, name) if platform::IS_MACOS => {
                self.trash_path(path, name, cx)
            }
            ConfirmAction::TrashApp(path, name) => {
                let p_clone = path.clone();
                let n_clone = name.clone();
                self.set_toast(format!("Desinstalando {}...", name), false, cx);
                let task = cx
                    .background_executor()
                    .spawn(async move { uninstall_app(&p_clone, &n_clone) });
                cx.spawn(async move |this, cx| {
                    let res = task.await;
                    let _ = this.update(cx, |app, cx| match res {
                        Ok(true) => {
                            app.apps.retain(|a| !(a.name == name && a.path == path));
                            app.trash_bytes = get_trash_size().unwrap_or(app.trash_bytes);
                            app.set_toast(
                                format!("Aplicación desinstalada: {}", name),
                                false,
                                cx,
                            );
                        }
                        Ok(false) => app.set_toast(
                            format!("La desinstalación de {} fue cancelada o falló.", name),
                            true,
                            cx,
                        ),
                        Err(e) => {
                            app.set_toast(format!("Error al desinstalar {}: {}", name, e), true, cx)
                        }
                    });
                })
                .detach();
            }
            ConfirmAction::TrashOrphan(path, name) => {
                if move_to_trash(&path).is_ok() {
                    self.orphaned_apps.retain(|o| o.path != path);
                    self.trash_bytes = get_trash_size().unwrap_or(self.trash_bytes);
                    self.set_toast(format!("Resto huérfano movido a Papelera: {}", name), false, cx);
                } else {
                    self.set_toast(format!("No se pudo mover {} a la Papelera.", name), true, cx);
                }
            }
            ConfirmAction::EvictICloud(path, name) => self.run_evict_icloud(path, name, cx),
        }
    }

    pub fn show_sidebar(&self) -> bool {
        self.sidebar_override
            .unwrap_or(self.viewport_width >= 820.0)
    }

    pub fn is_narrow(&self) -> bool {
        self.content_width() < 600.0
    }

    pub fn is_short(&self) -> bool {
        self.viewport_height < 520.0
    }

    pub fn content_width(&self) -> f32 {
        let sidebar_w = if self.show_sidebar() { 230.0 } else { 0.0 };
        (self.viewport_width - sidebar_w - 48.0).max(320.0)
    }

    pub fn rescan_active_tab(&mut self, cx: &mut Context<Self>) {
        match self.active_tab {
            ActiveTab::Dashboard => self.trigger_smart_scan(cx),
            ActiveTab::Storage => self.trigger_storage_scan(cx),
            ActiveTab::SpaceExplorer => {
                let p = self.explorer_path.clone();
                self.trigger_explorer_scan(p, false, cx);
            }
            ActiveTab::SystemJunk => self.trigger_system_junk_scan(cx),
            ActiveTab::LargeFiles => self.trigger_large_files_scan(cx),
            ActiveTab::Duplicates => self.trigger_duplicates_scan(cx),
            ActiveTab::Applications => self.trigger_apps_scan(cx),
            ActiveTab::Homebrew => self.trigger_brew_scan(cx),
            ActiveTab::DevTools => self.trigger_dev_scan(cx),
            ActiveTab::Startup => self.trigger_startup_scan(cx),
            ActiveTab::Privacy => self.trigger_privacy_scan(cx),
            ActiveTab::Processes => self.trigger_processes_refresh(cx),
        }
    }

    pub fn set_toast(&mut self, msg: impl Into<String>, is_error: bool, cx: &mut Context<Self>) {
        self.toast = Some((msg.into(), is_error));
        cx.notify();
    }

    pub fn refresh_stats(&mut self, cx: &mut Context<Self>) {
        let task = cx.background_executor().spawn(async {
            let stats = get_system_stats().ok();
            let trash = get_trash_size().unwrap_or(0);
            (stats, trash)
        });
        cx.spawn(async move |this, cx| {
            let (stats, trash) = task.await;
            let _ = this.update(cx, |app, cx| {
                if let Some(s) = stats {
                    app.sync_menu_bar(&s);
                    app.stats = Some(s);
                }
                app.trash_bytes = trash;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_smart_scan(&mut self, cx: &mut Context<Self>) {
        if self.smart_scanning {
            return;
        }
        self.smart_scanning = true;
        self.toast = None;
        cx.notify();

        self.trigger_storage_scan(cx);
        self.trigger_system_junk_scan(cx);
        self.trigger_large_files_scan(cx);
        self.trigger_apps_scan(cx);
        self.trigger_dev_scan(cx);

        let task = cx.background_executor().spawn(async {
            let stats = get_system_stats().ok();
            let trash = get_trash_size().unwrap_or(0);
            (stats, trash)
        });
        cx.spawn(async move |this, cx| {
            let (stats, trash) = task.await;
            let _ = this.update(cx, |app, cx| {
                app.stats = stats;
                app.trash_bytes = trash;
                app.smart_scanning = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_storage_scan(&mut self, cx: &mut Context<Self>) {
        if self.storage_loading {
            return;
        }
        self.storage_loading = true;
        self.storage_error = None;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async { analyze_mac_storage() });

        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                app.storage_loading = false;
                match result {
                    Ok(data) => {
                        app.storage = Some(data);
                        app.stats = get_system_stats().ok();
                        app.trash_bytes = get_trash_size().unwrap_or(0);
                    }
                    Err(e) => app.storage_error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_explorer_scan(&mut self, path: String, push_history: bool, cx: &mut Context<Self>) {
        if self.explorer_loading {
            return;
        }
        if push_history && self.explorer_path != path {
            let prev = self.explorer_path.clone();
            self.explorer_history.push(prev);
        }
        self.explorer_path = path.clone();
        self.explorer_loading = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async move { analyze_directory(&path, |_, _| {}) });

        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |app, cx| {
                app.explorer_loading = false;
                if let Ok(items) = result {
                    app.explorer_items = items;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_system_junk_scan(&mut self, cx: &mut Context<Self>) {
        if self.system_junk_loading {
            return;
        }
        self.system_junk_loading = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async { scan_system(|_, _| {}).map_err(|e| e.to_string()) });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.system_junk_loading = false;
                app.system_junk_scanned = true;
                if let Ok(mut items) = res {
                    items.retain(|i| i.size > 0);
                    app.system_junk = items;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_large_files_scan(&mut self, cx: &mut Context<Self>) {
        if self.large_files_loading {
            return;
        }
        self.large_files_loading = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async { scan_large_files(50 * 1_000_000) });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.large_files_loading = false;
                app.large_files_scanned = true;
                if let Ok(items) = res {
                    app.large_files = items;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_duplicates_scan(&mut self, cx: &mut Context<Self>) {
        if self.duplicates_loading {
            return;
        }
        self.duplicates_loading = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async { scan_duplicates(None) });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.duplicates_loading = false;
                app.duplicates_scanned = true;
                if let Ok(groups) = res {
                    app.duplicates = groups;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_apps_scan(&mut self, cx: &mut Context<Self>) {
        if self.apps_loading {
            return;
        }
        self.apps_loading = true;
        cx.notify();

        let task = cx.background_executor().spawn(async { scan_apps() });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.apps_loading = false;
                app.apps_scanned = true;
                if let Ok(items) = res {
                    app.apps = items;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn inspect_app_leftovers(&mut self, app_name: String, cx: &mut Context<Self>) {
        if self.app_leftovers.contains_key(&app_name) {
            self.app_leftovers.remove(&app_name);
            cx.notify();
            return;
        }
        let name_clone = app_name.clone();
        let task = cx
            .background_executor()
            .spawn(async move { find_associated_files(&name_clone) });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                if let Ok(files) = res {
                    app.app_leftovers.insert(app_name, files);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn trigger_brew_scan(&mut self, cx: &mut Context<Self>) {
        if self.brew_loading {
            return;
        }
        self.brew_loading = true;
        cx.notify();

        let task = cx.background_executor().spawn(async { scan_brew() });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.brew_loading = false;
                app.brew_scanned = true;
                if let Ok(items) = res {
                    app.brew_items = items;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_brew_upgrade_all(&mut self, cx: &mut Context<Self>) {
        if self.brew_busy {
            return;
        }
        self.brew_busy = true;
        self.set_toast(platform::PKG_UPGRADING_TOAST, false, cx);

        let task = cx.background_executor().spawn(async { update_brew() });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.brew_busy = false;
                match res {
                    Ok(true) => {
                        app.set_toast(platform::PKG_UPGRADED_TOAST, false, cx);
                        app.trigger_brew_scan(cx);
                    }
                    Ok(false) => app.set_toast(platform::PKG_UPGRADE_WARN_TOAST, true, cx),
                    Err(e) => app.set_toast(format!("Error: {}", e), true, cx),
                }
            });
        })
        .detach();
    }

    pub fn run_brew_upgrade_one(&mut self, raw_name: String, cx: &mut Context<Self>) {
        if self.brew_busy {
            return;
        }
        let pkg = if platform::IS_MACOS {
            raw_name.split(' ').next().unwrap_or(&raw_name).to_string()
        } else {
            raw_name.trim().to_string()
        };
        self.brew_busy = true;
        self.set_toast(format!("Actualizando {}...", pkg), false, cx);

        let pkg_clone = pkg.clone();
        let task = cx
            .background_executor()
            .spawn(async move { update_brew_package(&pkg_clone) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.brew_busy = false;
                match res {
                    Ok(true) => {
                        app.set_toast(format!("{} actualizado.", pkg), false, cx);
                        app.trigger_brew_scan(cx);
                    }
                    _ => app.set_toast(format!("No se pudo actualizar {}.", pkg), true, cx),
                }
            });
        })
        .detach();
    }

    pub fn run_brew_uninstall(
        &mut self,
        target: String,
        display: String,
        cx: &mut Context<Self>,
    ) {
        if self.brew_busy {
            return;
        }
        let pkg = if platform::IS_MACOS {
            target.split(' ').next().unwrap_or(&target).to_string()
        } else {
            target.trim().to_string()
        };
        self.brew_busy = true;
        let label = if platform::IS_MACOS {
            pkg.clone()
        } else {
            display.clone()
        };
        self.set_toast(format!("Desinstalando {}...", label), false, cx);

        let pkg_clone = pkg.clone();
        let target_clone = target.clone();
        let display_clone = display.clone();
        let task = cx
            .background_executor()
            .spawn(async move { uninstall_brew(&pkg_clone) });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.brew_busy = false;
                match res {
                    Ok(true) => {
                        app.brew_items.retain(|i| {
                            if platform::IS_MACOS {
                                i.name != display_clone
                            } else {
                                i.path != target_clone
                            }
                        });
                        app.set_toast(format!("{} desinstalado.", label), false, cx);
                    }
                    _ => app.set_toast(
                        format!("No se pudo desinstalar {}.", label),
                        true,
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    pub fn trigger_dev_scan(&mut self, cx: &mut Context<Self>) {
        if self.dev_loading {
            return;
        }
        self.dev_loading = true;
        cx.notify();

        let home = dirs::home_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| platform::DEFAULT_ROOT.to_string());

        let task = cx
            .background_executor()
            .spawn(async move { scan_dev_tools(&home) });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.dev_loading = false;
                app.dev_scanned = true;
                if let Ok(mut items) = res {
                    items.sort_by(|a, b| b.size.cmp(&a.size));
                    app.dev_items = items;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn trigger_startup_scan(&mut self, cx: &mut Context<Self>) {
        if self.startup_loading {
            return;
        }
        self.startup_loading = true;
        cx.notify();

        let task = cx
            .background_executor()
            .spawn(async { scan_startup_items() });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.startup_loading = false;
                app.startup_scanned = true;
                if let Ok(items) = res {
                    app.startup_items = items;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_startup(&mut self, path: String, enable: bool, cx: &mut Context<Self>) {
        let p_clone = path.clone();
        let task = cx
            .background_executor()
            .spawn(async move { toggle_startup_item(&p_clone, enable) });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(_) => {
                    if let Some(item) = app.startup_items.iter_mut().find(|i| i.path == path) {
                        item.enabled = enable;
                    }
                    app.set_toast(
                        if enable {
                            "Elemento de inicio activado."
                        } else {
                            "Elemento de inicio desactivado."
                        },
                        false,
                        cx,
                    );
                }
                Err(e) => app.set_toast(
                    format!("{}: {}", platform::STARTUP_ERROR_PREFIX, e),
                    true,
                    cx,
                ),
            });
        })
        .detach();
    }

    pub fn trigger_privacy_scan(&mut self, cx: &mut Context<Self>) {
        if self.privacy_loading {
            return;
        }
        self.privacy_loading = true;
        cx.notify();

        let task = cx.background_executor().spawn(async { scan_privacy() });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.privacy_loading = false;
                app.privacy_scanned = true;
                if let Ok(items) = res {
                    app.privacy_items = items;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn clean_privacy_item(&mut self, path: String, name: String, cx: &mut Context<Self>) {
        match clean_privacy(&path) {
            Ok(_) => {
                self.privacy_items.retain(|i| i.path != path);
                self.set_toast(format!("Limpiado: {}", name), false, cx);
            }
            Err(e) => self.set_toast(format!("No se pudo limpiar {}: {}", name, e), true, cx),
        }
    }

    pub fn trigger_processes_refresh(&mut self, cx: &mut Context<Self>) {
        if self.processes_loading {
            return;
        }
        self.processes_loading = true;
        cx.notify();

        let task = cx.background_executor().spawn(async { get_processes() });

        cx.spawn(async move |this, cx| {
            let res = task.await;
            let _ = this.update(cx, |app, cx| {
                app.processes_loading = false;
                if let Ok(mut procs) = res {
                    procs.truncate(50);
                    app.processes = procs;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn kill_process_by_pid(&mut self, pid: u32, name: String, cx: &mut Context<Self>) {
        match kill_process(pid) {
            Ok(true) => {
                self.processes.retain(|p| p.pid != pid);
                self.set_toast(format!("Proceso finalizado: {} (PID {})", name, pid), false, cx);
            }
            Ok(false) => self.set_toast(format!("No se pudo finalizar {} (permisos).", name), true, cx),
            Err(e) => self.set_toast(format!("Error: {}", e), true, cx),
        }
    }

    /// Products such as Office register several entries for one install folder;
    /// each folder counts once towards the total.
    pub fn apps_total_size(&self) -> u64 {
        let mut seen = std::collections::HashSet::new();
        self.apps
            .iter()
            .filter(|a| !a.is_directory || seen.insert(a.path.to_lowercase()))
            .map(|a| a.size)
            .sum()
    }

    pub fn trash_path(&mut self, path: String, label: String, cx: &mut Context<Self>) {
        match move_to_trash(&path) {
            Ok(_) => {
                // Remove from every list where this path might appear
                if let Some(storage) = &mut self.storage {
                    for cat in &mut storage.categories {
                        cat.items.retain(|i| i.path != path);
                        cat.size = cat.items.iter().map(|i| i.size).sum();
                    }
                    storage.top_reclaimable.retain(|i| i.path != path);
                }
                self.explorer_items.retain(|i| i.path != path);
                self.system_junk.retain(|i| i.path != path);
                self.large_files.retain(|i| i.path != path);
                self.apps.retain(|i| i.path != path);
                self.dev_items.retain(|i| i.path != path);
                for g in &mut self.duplicates {
                    g.files.retain(|f| f.path != path);
                }
                self.duplicates.retain(|g| g.files.len() > 1);

                self.trash_bytes = get_trash_size().unwrap_or(self.trash_bytes);
                self.set_toast(format!("Movido a la Papelera: {}", label), false, cx);
            }
            Err(e) => self.set_toast(format!("No se pudo mover {}: {}", label, e), true, cx),
        }
    }

    pub fn trash_all_system_junk(&mut self, cx: &mut Context<Self>) {
        let paths: Vec<String> = self.system_junk.iter().map(|i| i.path.clone()).collect();
        let mut cleaned = 0usize;
        for p in paths {
            if move_to_trash(&p).is_ok() {
                cleaned += 1;
                self.system_junk.retain(|i| i.path != p);
            }
        }
        self.trash_bytes = get_trash_size().unwrap_or(self.trash_bytes);
        self.set_toast(
            format!("Se movieron {} elementos de basura a la Papelera.", cleaned),
            false,
            cx,
        );
    }

    pub fn clean_all_old_duplicates(&mut self, cx: &mut Context<Self>) {
        let mut to_trash = Vec::new();
        for group in &self.duplicates {
            if group.files.len() < 2 {
                continue;
            }
            let mut sorted = group.files.clone();
            sorted.sort_by(|a, b| {
                let ta: u64 = a.modified.parse().unwrap_or(0);
                let tb: u64 = b.modified.parse().unwrap_or(0);
                tb.cmp(&ta)
            });
            for f in sorted.into_iter().skip(1) {
                to_trash.push(f.path);
            }
        }
        let mut removed = 0usize;
        for p in &to_trash {
            if move_to_trash(p).is_ok() {
                removed += 1;
            }
        }
        for g in &mut self.duplicates {
            g.files.retain(|f| !to_trash.contains(&f.path));
        }
        self.duplicates.retain(|g| g.files.len() > 1);
        self.trash_bytes = get_trash_size().unwrap_or(self.trash_bytes);
        self.set_toast(
            format!("Se movieron {} copias duplicadas a la Papelera.", removed),
            false,
            cx,
        );
    }

    pub fn run_empty_trash(&mut self, cx: &mut Context<Self>) {
        match empty_trash() {
            Ok(n) => {
                self.trash_bytes = 0;
                if let Some(storage) = &mut self.storage {
                    for cat in &mut storage.categories {
                        if cat.id == "trash" {
                            cat.items.clear();
                            cat.size = 0;
                            cat.reclaimable_size = 0;
                        }
                    }
                    storage.top_reclaimable.retain(|i| i.category_id != "trash");
                }
                self.set_toast(format!("Papelera vaciada ({} elementos).", n), false, cx);
            }
            Err(e) => self.set_toast(format!("Error al vaciar Papelera: {}", e), true, cx),
        }
    }

    pub fn navigate(&mut self, tab: ActiveTab, cx: &mut Context<Self>) {
        self.active_tab = tab;
        match tab {
            ActiveTab::Dashboard => {
                self.refresh_stats(cx);
            }
            ActiveTab::Storage => {
                if self.storage.is_none() && !self.storage_loading {
                    self.trigger_storage_scan(cx);
                }
            }
            ActiveTab::SpaceExplorer => {
                if self.explorer_items.is_empty() && !self.explorer_loading {
                    let p = self.explorer_path.clone();
                    self.trigger_explorer_scan(p, false, cx);
                }
            }
            ActiveTab::SystemJunk => {
                if !self.system_junk_scanned && !self.system_junk_loading {
                    self.trigger_system_junk_scan(cx);
                }
            }
            ActiveTab::LargeFiles => {
                if !self.large_files_scanned && !self.large_files_loading {
                    self.trigger_large_files_scan(cx);
                }
            }
            ActiveTab::Duplicates => {
                if !self.duplicates_scanned && !self.duplicates_loading {
                    self.trigger_duplicates_scan(cx);
                }
            }
            ActiveTab::Applications => {
                if !self.apps_scanned && !self.apps_loading {
                    self.trigger_apps_scan(cx);
                }
            }
            ActiveTab::Homebrew => {
                if !self.brew_scanned && !self.brew_loading {
                    self.trigger_brew_scan(cx);
                }
            }
            ActiveTab::DevTools => {
                if !self.dev_scanned && !self.dev_loading {
                    self.trigger_dev_scan(cx);
                }
            }
            ActiveTab::Startup => {
                if !self.startup_scanned && !self.startup_loading {
                    self.trigger_startup_scan(cx);
                }
            }
            ActiveTab::Privacy => {
                if !self.privacy_scanned && !self.privacy_loading {
                    self.trigger_privacy_scan(cx);
                }
            }
            ActiveTab::Processes => {
                if self.processes.is_empty() && !self.processes_loading {
                    self.trigger_processes_refresh(cx);
                }
            }
        }
        cx.notify();
    }

    fn render_mini_bar(
        &self,
        label: &'static str,
        value: String,
        pct: f32,
        color: u32,
    ) -> impl IntoElement {
        let bar_w: Pixels = px((pct / 100.0) * 180.0);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_xs()
                    .text_color(rgb(TEXT_MUTED))
                    .child(label)
                    .child(value),
            )
            .child(
                div()
                    .w(px(180.0))
                    .h(px(4.0))
                    .rounded_full()
                    .bg(rgb(BG_ELEVATED))
                    .overflow_hidden()
                    .child(div().h_full().w(bar_w).bg(rgb(color)).rounded_full()),
            )
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let nav_item = |id: &'static str, label: &'static str, tab: ActiveTab| {
            let active = self.active_tab == tab;
            div()
                .id(id)
                .px_3()
                .py(px(6.0))
                .rounded_lg()
                .cursor_pointer()
                .text_xs()
                .font_weight(if active {
                    gpui::FontWeight::SEMIBOLD
                } else {
                    gpui::FontWeight::NORMAL
                })
                .bg(if active {
                    rgb(ACCENT_PRIMARY)
                } else {
                    rgba(0x00000000)
                })
                .text_color(if active {
                    rgb(0xffffff)
                } else {
                    rgb(TEXT_MUTED)
                })
                .hover(|s| {
                    if active {
                        s
                    } else {
                        s.bg(rgb(BG_CARD)).text_color(rgb(TEXT_PRIMARY))
                    }
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.navigate(tab, cx);
                }))
                .child(label)
        };

        let group_title = |label: &'static str| {
            div()
                .px_3()
                .pt_2()
                .pb(px(2.0))
                .text_xs()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT_DIM))
                .child(label)
        };

        let stats_widget = if let Some(stats) = &self.stats {
            let mem_pct = if stats.memory.total > 0 {
                (stats.memory.used as f32 / stats.memory.total as f32 * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };
            let disk_pct = if stats.disk.total > 0 {
                ((stats.disk.total.saturating_sub(stats.disk.free)) as f32 / stats.disk.total as f32
                    * 100.0)
                    .clamp(0.0, 100.0)
            } else {
                0.0
            };
            let cpu_pct = stats.cpu.load.clamp(0.0, 100.0);

            if self.is_short() {
                div()
                    .px_3()
                    .py_2()
                    .rounded_lg()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .text_xs()
                    .text_color(rgb(TEXT_MUTED))
                    .child(format!(
                        "CPU {:.0}% • RAM {:.0}% • SSD {:.0}%",
                        cpu_pct, mem_pct, disk_pct
                    ))
            } else {
                div()
                    .p_3()
                    .rounded_lg()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.render_mini_bar(
                        "CPU",
                        format!("{:.0}%", cpu_pct),
                        cpu_pct,
                        SEMANTIC_SAFE,
                    ))
                    .child(self.render_mini_bar(
                        "Memoria",
                        format!("{:.0}%", mem_pct),
                        mem_pct,
                        ACCENT_PRIMARY,
                    ))
                    .child(self.render_mini_bar(
                        platform::DISK_LABEL,
                        format!("{:.0}%", disk_pct),
                        disk_pct,
                        SEMANTIC_WARN,
                    ))
                    .child(
                        div()
                            .pt_1()
                            .flex()
                            .justify_between()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .child("Tiempo Activo")
                            .child(format_uptime(stats.uptime)),
                    )
            }
        } else {
            div()
        };

        div()
            .w(px(230.0))
            .h_full()
            .bg(rgb(BG_SIDEBAR))
            .border_r_1()
            .border_color(rgb(BORDER_SUBTLE))
            .flex()
            .flex_col()
            .justify_between()
            .px_3()
            .pb_3()
            .when(!platform::IS_MACOS, |d| d.pt(titlebar::RESIZE_EDGE))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .flex_1()
                    .overflow_hidden()
                    .when(platform::IS_MACOS, |d| {
                        d.child(
                            // Top 38px native macOS titlebar drag/zoom region above sidebar
                            div()
                                .id("sidebar-titlebar-drag")
                                .h(px(38.0))
                                .w_full()
                                .flex_shrink_0()
                                .on_mouse_down(MouseButton::Left, |event, window, _| {
                                    if event.click_count == 2 {
                                        window.zoom_window();
                                    }
                                }),
                        )
                    })
                    .child(
                        div()
                            .px_2()
                            .pb_1()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .when(!platform::IS_MACOS, |d| {
                                        d.flex_1()
                                            .py(px(6.0))
                                            .occlude()
                                            .window_control_area(WindowControlArea::Drag)
                                    })
                                    .child("McClean"),
                            )
                            .child(
                                div()
                                    .id("btn-sidebar-search")
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_md()
                                    .bg(rgb(BG_CARD))
                                    .border_1()
                                    .border_color(rgb(BORDER_SUBTLE))
                                    .text_xs()
                                    .text_color(rgb(TEXT_DIM))
                                    .hover(|s| s.text_color(rgb(TEXT_PRIMARY)))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.search_open = !this.search_open;
                                        if !this.search_open {
                                            this.search_query.clear();
                                        }
                                        cx.notify();
                                    }))
                                    .child(platform::SEARCH_SHORTCUT),
                            ),
                    )
                    .child(
                        div()
                            .id("sidebar-nav-scroll")
                            .flex_1()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(group_title("GENERAL"))
                            .child(nav_item("nav-dash", "Resumen", ActiveTab::Dashboard))
                            .child(nav_item("nav-procs", "Procesos", ActiveTab::Processes))
                            .child(group_title("LIMPIEZA"))
                            .child(nav_item("nav-storage", platform::STORAGE_NAV_LABEL, ActiveTab::Storage))
                            .child(nav_item(
                                "nav-explorer",
                                "Explorador de Espacio",
                                ActiveTab::SpaceExplorer,
                            ))
                            .child(nav_item(
                                "nav-junk",
                                "Basura del Sistema",
                                ActiveTab::SystemJunk,
                            ))
                            .child(nav_item(
                                "nav-large",
                                "Archivos Grandes",
                                ActiveTab::LargeFiles,
                            ))
                            .child(nav_item("nav-dups", "Duplicados", ActiveTab::Duplicates))
                            .child(group_title("APPS Y PRIVACIDAD"))
                            .child(nav_item(
                                "nav-apps",
                                "Aplicaciones",
                                ActiveTab::Applications,
                            ))
                            .child(nav_item("nav-brew", platform::PKG_NAV_LABEL, ActiveTab::Homebrew))
                            .child(nav_item(
                                "nav-dev",
                                "Herramientas Dev",
                                ActiveTab::DevTools,
                            ))
                            .child(nav_item("nav-startup", "Inicio", ActiveTab::Startup))
                            .child(nav_item("nav-privacy", "Privacidad", ActiveTab::Privacy)),
                    ),
            )
            .child(
                div()
                    .pt_2()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(stats_widget)
                    .child(
                        div()
                            .px_2()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .size(px(7.0))
                                            .rounded_full()
                                            .bg(rgb(SEMANTIC_SAFE)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .child("Sistema Saludable"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("btn-refresh-stats")
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_md()
                                    .bg(rgb(BG_CARD))
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .cursor_pointer()
                                    .hover(|s| s.text_color(rgb(TEXT_PRIMARY)))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_stats(cx);
                                    }))
                                    .child("↻"),
                            ),
                    ),
            )
    }
    fn render_compact_topbar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs: [(&'static str, &'static str, ActiveTab); 12] = [
            ("tb-dash", "Resumen", ActiveTab::Dashboard),
            ("tb-storage", "Radiografía", ActiveTab::Storage),
            ("tb-exp", "Espacio", ActiveTab::SpaceExplorer),
            ("tb-junk", "Basura", ActiveTab::SystemJunk),
            ("tb-large", "Grandes", ActiveTab::LargeFiles),
            ("tb-dups", "Duplicados", ActiveTab::Duplicates),
            ("tb-apps", "Apps", ActiveTab::Applications),
            ("tb-brew", platform::PKG_COMPACT_LABEL, ActiveTab::Homebrew),
            ("tb-dev", "Dev", ActiveTab::DevTools),
            ("tb-startup", "Inicio", ActiveTab::Startup),
            ("tb-privacy", "Privacidad", ActiveTab::Privacy),
            ("tb-procs", "Procesos", ActiveTab::Processes),
        ];

        let mut tab_strip = div()
            .id("compact-tabs-scroll")
            .flex_1()
            .overflow_x_scroll()
            .flex()
            .flex_row()
            .items_center()
            .gap_1();

        for (id, label, tab) in tabs {
            let active = self.active_tab == tab;
            tab_strip = tab_strip.child(
                div()
                    .id(id)
                    .px_2()
                    .py(px(4.0))
                    .rounded_md()
                    .cursor_pointer()
                    .text_xs()
                    .bg(if active {
                        rgb(ACCENT_PRIMARY)
                    } else {
                        rgb(BG_CARD)
                    })
                    .text_color(if active {
                        rgb(0xffffff)
                    } else {
                        rgb(TEXT_MUTED)
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.navigate(tab, cx);
                    }))
                    .child(label),
            );
        }

        div()
            .id("compact-titlebar-drag")
            .w_full()
            .bg(rgb(BG_SIDEBAR))
            .border_b_1()
            .border_color(rgb(BORDER_SUBTLE))
            .when(platform::IS_MACOS, |d| {
                d.pt(px(10.0)).pb(px(10.0)).pl(px(82.0)).pr_3()
            })
            .when(!platform::IS_MACOS, |d| d.h(px(44.0)).flex_shrink_0().pl_3())
            .when(platform::IS_MACOS, |d| {
                d.on_mouse_down(MouseButton::Left, |event, window, _| {
                    if event.click_count == 2 {
                        window.zoom_window();
                    }
                })
            })
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .id("btn-toggle-sidebar-compact")
                    .px_2()
                    .py(px(4.0))
                    .rounded_md()
                    .bg(rgb(BG_CARD))
                    .text_xs()
                    .text_color(rgb(TEXT_PRIMARY))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = !this.show_sidebar();
                        this.sidebar_override = Some(next);
                        cx.notify();
                    }))
                    .child("☰"),
            )
            .child(tab_strip)
            .when(!platform::IS_MACOS, |d| {
                d.child(titlebar::drag_area().w(px(28.0)))
                    .children(titlebar::caption_buttons(window))
            })
    }
}

impl Render for McCleanApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vp = window.viewport_size();
        self.viewport_width = f32::from(vp.width);
        self.viewport_height = f32::from(vp.height);
        let show_sidebar = self.show_sidebar();
        let pad_x = if self.is_narrow() { px(14.0) } else { px(24.0) };
        let pad_top = if show_sidebar { px(34.0) } else { px(14.0) };

        let toast_banner = self.toast.as_ref().map(|(msg, is_err)| {
            let (bg, fg) = if *is_err {
                (SEMANTIC_DANGER_BG, SEMANTIC_DANGER_TEXT)
            } else {
                (SEMANTIC_SAFE_BG, SEMANTIC_SAFE)
            };
            div()
                .px_4()
                .py_2()
                .mb_3()
                .rounded_lg()
                .bg(rgb(bg))
                .text_xs()
                .text_color(rgb(fg))
                .flex()
                .justify_between()
                .items_center()
                .child(msg.clone())
                .child(
                    div()
                        .id("btn-dismiss-toast")
                        .cursor_pointer()
                        .px_2()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toast = None;
                            cx.notify();
                        }))
                        .child("✕"),
                )
        });

        let confirm_modal = self.pending_confirm.as_ref().map(|action| {
            div()
                .id("confirm-backdrop")
                .absolute()
                .inset_0()
                .bg(rgba(0x00000099))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(MouseButton::Left, |event, window, cx| {
                    // Minimize / maximize / close keep working behind the dialog.
                    if platform::IS_MACOS || !titlebar::over_caption_buttons(event.position, window) {
                        cx.stop_propagation();
                    }
                })
                .child(
                    div()
                        .w(px(420.0))
                        .max_w(px((self.viewport_width - 40.0).max(280.0)))
                        .p_5()
                        .rounded_xl()
                        .bg(rgb(BG_CARD))
                        .border_1()
                        .border_color(rgb(BORDER_SUBTLE))
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_base()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT_PRIMARY))
                                .child(action.title()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .child(action.prompt()),
                        )
                        .child(
                            div()
                                .pt_2()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    div()
                                        .id("btn-confirm-cancel")
                                        .px_3()
                                        .py(px(6.0))
                                        .rounded_md()
                                        .bg(rgb(BG_ELEVATED))
                                        .hover(|s| s.bg(rgb(BG_ELEVATED_HOVER)))
                                        .text_xs()
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.pending_confirm = None;
                                            cx.notify();
                                        }))
                                        .child("Cancelar (Esc)"),
                                )
                                .child(
                                    div()
                                        .id("btn-confirm-ok")
                                        .px_4()
                                        .py(px(6.0))
                                        .rounded_md()
                                        .bg(rgb(SEMANTIC_DANGER))
                                        .hover(|s| s.bg(rgb(SEMANTIC_DANGER_TEXT)))
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xffffff))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.execute_confirmed(cx);
                                        }))
                                        .child(action.confirm_label()),
                                ),
                        ),
                )
        });

        let search_bar = if self.search_open || !self.search_query.is_empty() {
            Some(
                div()
                    .px_3()
                    .py_2()
                    .mb_3()
                    .rounded_lg()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(if self.search_open {
                        ACCENT_PRIMARY
                    } else {
                        BORDER_SUBTLE
                    }))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(if self.search_query.is_empty() {
                                rgb(TEXT_DIM)
                            } else {
                                rgb(TEXT_PRIMARY)
                            })
                            .child(if self.search_query.is_empty() {
                                "Escribe para filtrar la vista actual... (Esc para cerrar)".to_string()
                            } else {
                                format!("Filtro: {}_", self.search_query)
                            }),
                    )
                    .child(
                        div()
                            .id("btn-clear-search")
                            .px_2()
                            .py(px(2.0))
                            .rounded_md()
                            .bg(rgb(BG_ELEVATED))
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.search_open = false;
                                this.search_query.clear();
                                cx.notify();
                            }))
                            .child("Cerrar"),
                    ),
            )
        } else {
            None
        };

        let main_view = match self.active_tab {
            ActiveTab::Dashboard => self.render_dashboard_view(cx).into_any_element(),
            ActiveTab::Storage => self.render_storage_view(cx).into_any_element(),
            ActiveTab::SpaceExplorer => self.render_explorer_view(cx).into_any_element(),
            ActiveTab::SystemJunk => self.render_system_junk_view(cx).into_any_element(),
            ActiveTab::LargeFiles => self.render_large_files_view(cx).into_any_element(),
            ActiveTab::Duplicates => self.render_duplicates_view(cx).into_any_element(),
            ActiveTab::Applications => self.render_applications_view(cx).into_any_element(),
            ActiveTab::Homebrew => self.render_homebrew_view(cx).into_any_element(),
            ActiveTab::DevTools => self.render_dev_tools_view(cx).into_any_element(),
            ActiveTab::Startup => self.render_startup_view(cx).into_any_element(),
            ActiveTab::Privacy => self.render_privacy_view(cx).into_any_element(),
            ActiveTab::Processes => self.render_processes_view(cx).into_any_element(),
        };

        div()
            .id("mcclean-root")
            .relative()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                this.handle_key_down(event, cx);
            }))
            .on_action(cx.listener(|this, _: &AboutApp, _, cx| {
                this.set_toast(platform::ABOUT_TEXT, false, cx);
            }))
            .on_action(cx.listener(|this, _: &QuickSearch, _, cx| {
                this.search_open = !this.search_open;
                if !this.search_open {
                    this.search_query.clear();
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ToggleMenuBarItem, _, cx| {
                let next = !this.menu_bar.is_visible();
                this.menu_bar.set_visible(next);
                this.set_toast(
                    if next {
                        "Monitor activado en la barra de menús de macOS."
                    } else {
                        "Monitor ocultado de la barra de menús."
                    },
                    false,
                    cx,
                );
            }))
            .on_action(cx.listener(|this, _: &SmartScan, _, cx| {
                this.trigger_smart_scan(cx);
            }))
            .on_action(cx.listener(|this, _: &RescanCurrent, _, cx| {
                this.rescan_active_tab(cx);
            }))
            .on_action(cx.listener(|this, _: &EmptyTrashAction, _, cx| {
                this.request_confirm(ConfirmAction::EmptyTrash, cx);
            }))
            .on_action(cx.listener(|_, _: &CloseWindow, window, _| {
                window.remove_window();
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
                let next = !this.show_sidebar();
                this.sidebar_override = Some(next);
                cx.notify();
            }))
            .on_action(cx.listener(|_, _: &ToggleFullscreen, window, _| {
                window.toggle_fullscreen();
            }))
            .on_action(cx.listener(|_, _: &MinimizeWindow, window, _| {
                window.minimize_window();
            }))
            .on_action(cx.listener(|_, _: &ZoomWindow, window, _| {
                window.zoom_window();
            }))
            .on_action(cx.listener(|_, _: &ResizeCompact, window, _| {
                window.resize(size(px(560.0), px(820.0)));
            }))
            .on_action(cx.listener(|_, _: &ResizeStandard, window, _| {
                window.resize(size(px(1160.0), px(760.0)));
            }))
            .on_action(cx.listener(|_, _: &ResizeWide, window, _| {
                window.resize(size(px(1440.0), px(900.0)));
            }))
            .on_action(cx.listener(|this, _: &GoDashboard, _, cx| {
                this.navigate(ActiveTab::Dashboard, cx);
            }))
            .on_action(cx.listener(|this, _: &GoStorage, _, cx| {
                this.navigate(ActiveTab::Storage, cx);
            }))
            .on_action(cx.listener(|this, _: &GoExplorer, _, cx| {
                this.navigate(ActiveTab::SpaceExplorer, cx);
            }))
            .on_action(cx.listener(|this, _: &GoSystemJunk, _, cx| {
                this.navigate(ActiveTab::SystemJunk, cx);
            }))
            .on_action(cx.listener(|this, _: &GoLargeFiles, _, cx| {
                this.navigate(ActiveTab::LargeFiles, cx);
            }))
            .on_action(cx.listener(|this, _: &GoDuplicates, _, cx| {
                this.navigate(ActiveTab::Duplicates, cx);
            }))
            .on_action(cx.listener(|this, _: &GoApplications, _, cx| {
                this.navigate(ActiveTab::Applications, cx);
            }))
            .on_action(cx.listener(|this, _: &GoHomebrew, _, cx| {
                this.navigate(ActiveTab::Homebrew, cx);
            }))
            .on_action(cx.listener(|this, _: &GoDevTools, _, cx| {
                this.navigate(ActiveTab::DevTools, cx);
            }))
            .on_action(cx.listener(|this, _: &GoProcesses, _, cx| {
                this.navigate(ActiveTab::Processes, cx);
            }))
            .size_full()
            .bg(rgb(BG_MAIN))
            .text_color(rgb(TEXT_PRIMARY))
            .flex()
            .map(|root| {
                if show_sidebar {
                    root.flex_row().child(self.render_sidebar(cx))
                } else {
                    root.flex_col().child(self.render_compact_topbar(window, cx))
                }
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    // Dedicated 38px macOS titlebar strip: double-click expands/restores without Full Screen
                    .when(show_sidebar && platform::IS_MACOS, |d| {
                        d.child(
                            div()
                                .id("main-titlebar-drag")
                                .h(px(36.0))
                                .w_full()
                                .flex_shrink_0()
                                .on_mouse_down(MouseButton::Left, |event, window, _| {
                                    if event.click_count == 2 {
                                        window.zoom_window();
                                    }
                                }),
                        )
                    })
                    .when(show_sidebar && !platform::IS_MACOS, |d| {
                        d.child(
                            div()
                                .h(titlebar::HEIGHT)
                                .w_full()
                                .flex_shrink_0()
                                .flex()
                                .child(titlebar::drag_area().flex_1())
                                .children(titlebar::caption_buttons(window)),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .pt(if show_sidebar {
                                px(0.0)
                            } else {
                                pad_top
                            })
                            .px(pad_x)
                            .pb_5()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .children(search_bar)
                            .children(toast_banner)
                            .child(div().flex_1().min_h_0().overflow_hidden().child(main_view)),
                    ),
            )
            .children(confirm_modal)
    }
}
