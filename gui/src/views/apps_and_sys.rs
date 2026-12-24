use crate::app::{ConfirmAction, McCleanApp, SortMode};
use crate::platform;
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, Context, SharedString};
use mcclean_core::storage::open_full_disk_access_settings;

impl McCleanApp {
    pub fn render_applications_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let total = self.apps_total_size();
        let orphans_total: u64 = self.orphaned_apps.iter().map(|o| o.size).sum();

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Aplicaciones"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(if self.apps_show_orphans {
                                format!(
                                    "{} restos huérfanos de apps desinstaladas • {}",
                                    self.orphaned_apps.len(),
                                    format_bytes_decimal(orphans_total)
                                )
                            } else {
                                format!(
                                    "{} apps instaladas • {} en total",
                                    self.apps.len(),
                                    format_bytes_decimal(total)
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("tab-apps-installed")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(if !self.apps_show_orphans {
                                rgb(ACCENT_PRIMARY)
                            } else {
                                rgb(BG_CARD)
                            })
                            .text_xs()
                            .text_color(if !self.apps_show_orphans {
                                rgb(0xffffff)
                            } else {
                                rgb(TEXT_MUTED)
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.apps_show_orphans = false;
                                cx.notify();
                            }))
                            .child("Instaladas"),
                    )
                    .child(
                        div()
                            .id("tab-apps-orphans")
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(if self.apps_show_orphans {
                                rgb(ACCENT_PRIMARY)
                            } else {
                                rgb(BG_CARD)
                            })
                            .text_xs()
                            .text_color(if self.apps_show_orphans {
                                rgb(0xffffff)
                            } else {
                                rgb(TEXT_MUTED)
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.apps_show_orphans = true;
                                if !this.orphans_scanned && !this.orphans_loading {
                                    this.trigger_orphans_scan(cx);
                                }
                                cx.notify();
                            }))
                            .child("Restos Huérfanos"),
                    )
                    .child(
                        div()
                            .id("btn-apps-sort")
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(BG_ELEVATED))
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sort_mode = match this.sort_mode {
                                    SortMode::SizeDesc => SortMode::NameAsc,
                                    _ => SortMode::SizeDesc,
                                };
                                cx.notify();
                            }))
                            .child(if self.sort_mode == SortMode::NameAsc {
                                "Orden: Nombre"
                            } else {
                                "Orden: Tamaño"
                            }),
                    )
                    .child(
                        div()
                            .id("btn-apps-scan")
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .bg(rgb(ACCENT_PRIMARY))
                            .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER)))
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.apps_show_orphans {
                                    this.trigger_orphans_scan(cx);
                                } else {
                                    this.trigger_apps_scan(cx);
                                }
                            }))
                            .child(if self.apps_loading || self.orphans_loading {
                                "Escaneando..."
                            } else {
                                "Actualizar"
                            }),
                    ),
            );

        if self.apps_show_orphans {
            if self.orphans_loading {
                return div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .size_full()
                    .child(header)
                    .child(loading_card(
                        "Buscando restos huérfanos...",
                        platform::APP_ORPHANS_LOADING_SUBTITLE,
                    ));
            }
            let mut orphans: Vec<_> = self
                .orphaned_apps
                .iter()
                .filter(|o| self.matches_query(&o.name) || self.matches_query(&o.path))
                .cloned()
                .collect();
            if self.sort_mode == SortMode::NameAsc {
                orphans.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            }
            if orphans.is_empty() {
                return div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .size_full()
                    .child(header)
                    .child(empty_card(
                        "Sin restos huérfanos detectados",
                        "No se encontraron carpetas pesadas (>= 5 MB) de aplicaciones desinstaladas.",
                    ));
            }

            let mut o_rows = div().flex().flex_col().gap_2();
            for (i, orphan) in orphans.into_iter().enumerate() {
                let p_finder = orphan.path.clone();
                let p_trash = orphan.path.clone();
                let n_trash = orphan.name.clone();
                o_rows = o_rows.child(
                    div()
                        .px_4()
                        .py_3()
                        .rounded_lg()
                        .bg(rgb(BG_CARD))
                        .border_1()
                        .border_color(rgb(BORDER_SUBTLE))
                        .hover(|s| s.bg(rgb(BG_CARD_HOVER)))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(180.0))
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .child(orphan.name),
                                        )
                                        .child(pill_badge(
                                            orphan.location,
                                            SEMANTIC_WARN_BG,
                                            SEMANTIC_WARN,
                                        )),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_DIM))
                                        .child(orphan.path),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .mr_2()
                                        .child(format_bytes_decimal(orphan.size)),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("orph-f-{}", i)))
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(BG_ELEVATED))
                                        .text_xs()
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .on_click(move |_, _, _| reveal_in_finder(&p_finder))
                                        .child(platform::FILE_MANAGER_NAME),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("orph-t-{}", i)))
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(SEMANTIC_DANGER_BG))
                                        .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                                        .text_xs()
                                        .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.request_confirm(
                                                ConfirmAction::TrashOrphan(
                                                    p_trash.clone(),
                                                    n_trash.clone(),
                                                ),
                                                cx,
                                            );
                                        }))
                                        .child("Papelera"),
                                ),
                        ),
                );
            }

            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(
                    div()
                        .id("orphans-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .child(o_rows),
                );
        }

        if self.apps_loading {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(loading_card(
                    platform::APP_SCAN_LOADING_TITLE,
                    platform::APP_SCAN_LOADING_SUBTITLE,
                ));
        }

        let mut filtered_apps: Vec<_> = self
            .apps
            .iter()
            .filter(|a| self.matches_query(&a.name) || self.matches_query(&a.path))
            .collect();
        if self.sort_mode == SortMode::NameAsc {
            filtered_apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        }

        let mut rows = div().flex().flex_col().gap_2();
        for (i, app) in filtered_apps.into_iter().enumerate() {
            let name_for_leftovers = app.name.clone();
            let p_finder = app.path.clone();
            let p_trash = app.path.clone();
            let name_trash = app.name.clone();
            let leftovers = self.app_leftovers.get(&app.name).cloned();

            let mut card = div()
                .px_4()
                .py_3()
                .rounded_lg()
                .bg(rgb(BG_CARD))
                .border_1()
                .border_color(rgb(BORDER_SUBTLE))
                .hover(|s| s.bg(rgb(BG_CARD_HOVER)))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .child(app.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_DIM))
                                        .child(app.path.clone()),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .mr_2()
                                        .child(format_bytes_decimal(app.size)),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("app-left-{}", i)))
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(BG_ELEVATED))
                                        .text_xs()
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.inspect_app_leftovers(
                                                name_for_leftovers.clone(),
                                                cx,
                                            );
                                        }))
                                        .child(if leftovers.is_some() {
                                            "Ocultar restos"
                                        } else {
                                            "Ver restos"
                                        }),
                                )
                                .when(platform::IS_MACOS || std::path::Path::new(&p_finder).exists(), |d| {
                                    d.child(
                                        div()
                                            .id(SharedString::from(format!("app-f-{}", i)))
                                            .px_2()
                                            .py_1()
                                            .rounded_md()
                                            .bg(rgb(BG_ELEVATED))
                                            .text_xs()
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .cursor_pointer()
                                            .on_click(move |_, _, _| reveal_in_finder(&p_finder))
                                            .child(platform::FILE_MANAGER_NAME),
                                    )
                                })
                                .child(
                                    div()
                                        .id(SharedString::from(format!("app-t-{}", i)))
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(SEMANTIC_DANGER_BG))
                                        .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                                        .text_xs()
                                        .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.request_confirm(
                                                ConfirmAction::TrashApp(
                                                    p_trash.clone(),
                                                    name_trash.clone(),
                                                ),
                                                cx,
                                            );
                                        }))
                                        .child(platform::APP_ACTION_LABEL),
                                ),
                        ),
                );

            if let Some(files) = leftovers {
                let mut sub = div()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .flex_col()
                    .gap_1();
                if files.is_empty() {
                    sub = sub.child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .child(platform::APP_NO_LEFTOVERS),
                    );
                } else {
                    for (fi, lf) in files.iter().enumerate() {
                        let lf_finder = lf.clone();
                        let lf_trash = lf.clone();
                        sub = sub.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(div().text_xs().text_color(rgb(TEXT_MUTED)).child(lf.clone()))
                                .child(
                                    div()
                                        .flex()
                                        .gap_1()
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "lf-f-{}-{}",
                                                    i, fi
                                                )))
                                                .px_2()
                                                .py(px(1.0))
                                                .rounded_sm()
                                                .bg(rgb(BG_ELEVATED))
                                                .text_xs()
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .cursor_pointer()
                                                .on_click(move |_, _, _| {
                                                    reveal_in_finder(&lf_finder)
                                                })
                                                .child(platform::FILE_MANAGER_NAME),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "lf-t-{}-{}",
                                                    i, fi
                                                )))
                                                .px_2()
                                                .py(px(1.0))
                                                .rounded_sm()
                                                .bg(rgb(SEMANTIC_DANGER_BG))
                                                .text_xs()
                                                .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.trash_path(
                                                        lf_trash.clone(),
                                                        lf_trash.clone(),
                                                        cx,
                                                    );
                                                }))
                                                .child("Limpiar"),
                                        ),
                                ),
                        );
                    }
                }
                card = card.child(sub);
            }

            rows = rows.child(card);
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .size_full()
            .child(header)
            .child(
                div()
                    .id("apps-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(rows),
            )
    }

    pub fn render_homebrew_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(platform::PKG_TITLE),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!(
                                "{} {}",
                                self.brew_items.len(),
                                platform::PKG_COUNT_SUFFIX
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .id("btn-brew-upgrade-all")
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .bg(rgb(ACCENT_PRIMARY))
                            .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER)))
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_brew_upgrade_all(cx);
                            }))
                            .child(if self.brew_busy {
                                "Ejecutando..."
                            } else {
                                "Actualizar Todo"
                            }),
                    )
                    .child(
                        div()
                            .id("btn-brew-scan")
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .bg(rgb(ACCENT_PRIMARY))
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_brew_scan(cx);
                            }))
                            .child(if self.brew_loading {
                                "Escaneando..."
                            } else {
                                "Re-escanear"
                            }),
                    ),
            );

        if self.brew_loading {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(loading_card(
                    platform::PKG_LOADING_TITLE,
                    platform::PKG_LOADING_SUBTITLE,
                ));
        }

        if self.brew_items.is_empty() {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(empty_card(
                    platform::PKG_EMPTY_TITLE,
                    platform::PKG_EMPTY_SUBTITLE,
                ));
        }

        let mut rows = div().flex().flex_col().gap_2();
        for (i, item) in self.brew_items.iter().enumerate() {
            let is_outdated = item.name.contains("(Outdated)");
            let pkg_target = if platform::IS_MACOS {
                item.name.clone()
            } else {
                item.path.clone()
            };
            let target_up = pkg_target.clone();
            let target_un = pkg_target;
            let name_un = item.name.clone();
            let show_id = !platform::IS_MACOS && !item.path.is_empty();

            rows = rows.child(
                div()
                    .px_4()
                    .py_3()
                    .rounded_lg()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .when(!platform::IS_MACOS, |d| {
                                d.flex_1().min_w(px(160.0)).overflow_hidden()
                            })
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(item.name.clone()),
                                    )
                                    .when(!item.scan_type.is_empty(), |d| {
                                        d.child(pill_badge(
                                            if item.scan_type.contains('→') {
                                                item.scan_type.clone()
                                            } else {
                                                format!("v{}", item.scan_type)
                                            },
                                            BG_ELEVATED,
                                            TEXT_MUTED,
                                        ))
                                    })
                                    .when(is_outdated, |d| {
                                        d.child(pill_badge("Actualizable", SEMANTIC_WARN_BG, SEMANTIC_WARN))
                                    }),
                            )
                            .when(show_id, |d| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_DIM))
                                        .child(item.path.clone()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when(item.size > 0, |d| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_MUTED))
                                        .mr_2()
                                        .child(format_bytes_decimal(item.size)),
                                )
                            })
                            .when(is_outdated, |d| {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("brew-up-{}", i)))
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(ACCENT_PRIMARY))
                                        .text_xs()
                                        .text_color(rgb(0xffffff))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.run_brew_upgrade_one(target_up.clone(), cx);
                                        }))
                                        .child("Actualizar"),
                                )
                            })
                            .child(
                                div()
                                    .id(SharedString::from(format!("brew-un-{}", i)))
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(SEMANTIC_DANGER_BG))
                                    .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                                    .text_xs()
                                    .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.request_confirm(
                                            ConfirmAction::UninstallBrew(
                                                target_un.clone(),
                                                name_un.clone(),
                                            ),
                                            cx,
                                        );
                                    }))
                                    .child("Desinstalar"),
                            ),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .size_full()
            .child(header)
            .child(
                div()
                    .id("brew-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(rows),
            )
    }

    pub fn render_dev_tools_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let total: u64 = self.dev_items.iter().map(|i| i.size).sum();
        let stale_30: Vec<_> = self
            .dev_items
            .iter()
            .filter(|i| {
                !i.path.starts_with("docker:")
                    && !i.path.starts_with("podman:")
                    && !i.path.starts_with("nix:")
            })
            .filter(|i| Self::item_age_days(i.modified).unwrap_or(0) >= 30)
            .collect();
        let stale_30_bytes: u64 = stale_30.iter().map(|i| i.size).sum();
        let stale_30_count = stale_30.len();

        let age_pill = |id: &'static str, label: &'static str, days: u64| {
            let active = self.dev_min_age_days == days;
            div()
                .id(id)
                .px_2()
                .py_1()
                .rounded_md()
                .bg(if active {
                    rgb(ACCENT_PRIMARY)
                } else {
                    rgb(BG_CARD)
                })
                .text_xs()
                .text_color(if active {
                    rgb(0xffffff)
                } else {
                    rgb(TEXT_MUTED)
                })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dev_min_age_days = days;
                    cx.notify();
                }))
                .child(label)
        };

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Herramientas de Desarrollador"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!(
                                "node_modules, Rust target/, .venv, Gradle, Pods, Docker/Podman • {}",
                                format_bytes_decimal(total)
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(age_pill("dev-age-all", "Todos", 0))
                    .child(age_pill("dev-age-30", "> 30d", 30))
                    .child(age_pill("dev-age-90", "> 90d", 90))
                    .child(
                        div()
                            .id("btn-dev-sort")
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(BG_ELEVATED))
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sort_mode = match this.sort_mode {
                                    SortMode::SizeDesc => SortMode::AgeDesc,
                                    SortMode::AgeDesc => SortMode::NameAsc,
                                    _ => SortMode::SizeDesc,
                                };
                                cx.notify();
                            }))
                            .child(match self.sort_mode {
                                SortMode::AgeDesc => "Orden: Antigüedad",
                                SortMode::NameAsc => "Orden: Nombre",
                                _ => "Orden: Tamaño",
                            }),
                    )
                    .child(
                        div()
                            .id("btn-dev-scan")
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .bg(rgb(ACCENT_PRIMARY))
                            .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER)))
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_dev_scan(cx);
                            }))
                            .child(if self.dev_loading {
                                "Escaneando..."
                            } else {
                                "Re-escanear"
                            }),
                    ),
            );

        if self.dev_loading {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(loading_card(
                    "Buscando artefactos de desarrollo...",
                    platform::DEV_LOADING_SUBTITLE,
                ));
        }

        if self.dev_items.is_empty() {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(empty_card(
                    "Sin artefactos dev encontrados",
                    "No se encontraron node_modules, targets de Rust ni contenedores.",
                ));
        }

        let mut filtered_dev: Vec<_> = self
            .dev_items
            .iter()
            .filter(|i| self.matches_query(&i.name) || self.matches_query(&i.path))
            .filter(|i| {
                if self.dev_min_age_days == 0 {
                    true
                } else {
                    Self::item_age_days(i.modified).unwrap_or(0) >= self.dev_min_age_days
                }
            })
            .collect();

        match self.sort_mode {
            SortMode::AgeDesc => filtered_dev.sort_by(|a, b| {
                Self::item_age_days(b.modified)
                    .unwrap_or(0)
                    .cmp(&Self::item_age_days(a.modified).unwrap_or(0))
            }),
            SortMode::NameAsc => filtered_dev
                .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            _ => filtered_dev.sort_by(|a, b| b.size.cmp(&a.size)),
        }

        let mut rows = div().flex().flex_col().gap_2();
        for (i, item) in filtered_dev.into_iter().take(100).enumerate() {
            let is_virtual = item.path.starts_with("docker:")
                || item.path.starts_with("podman:")
                || item.path.starts_with("nix:");
            let p_finder = item.path.clone();
            let p_trash = item.path.clone();
            let name_trash = item.name.clone();
            let age_label = Self::item_age_days(item.modified).map(|d| {
                if d == 0 {
                    "Hoy".to_string()
                } else {
                    format!("Hace {}d", d)
                }
            });

            rows = rows.child(
                div()
                    .px_4()
                    .py_3()
                    .rounded_lg()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .hover(|s| s.bg(rgb(BG_CARD_HOVER)))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.0))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(item.name.clone()),
                                    )
                                    .child(pill_badge(
                                        item.scan_type.clone(),
                                        SEMANTIC_SAFE_BG,
                                        SEMANTIC_SAFE,
                                    ))
                                    .when_some(age_label, |d, lbl| {
                                        let is_old =
                                            Self::item_age_days(item.modified).unwrap_or(0) >= 30;
                                        d.child(pill_badge(
                                            lbl,
                                            if is_old {
                                                SEMANTIC_WARN_BG
                                            } else {
                                                BG_ELEVATED
                                            },
                                            if is_old { SEMANTIC_WARN } else { TEXT_MUTED },
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_DIM))
                                    .child(item.path.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .mr_2()
                                    .child(format_bytes_decimal(item.size)),
                            )
                            .when(!is_virtual, |d| {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("dev-f-{}", i)))
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(BG_ELEVATED))
                                        .text_xs()
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .on_click(move |_, _, _| reveal_in_finder(&p_finder))
                                        .child(platform::FILE_MANAGER_NAME),
                                )
                            })
                            .child(
                                div()
                                    .id(SharedString::from(format!("dev-t-{}", i)))
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(SEMANTIC_DANGER_BG))
                                    .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                                    .text_xs()
                                    .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.trash_path(p_trash.clone(), name_trash.clone(), cx);
                                    }))
                                    .child("Limpiar"),
                            ),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_3()
            .size_full()
            .child(header)
            .when(stale_30_count > 0, |d| {
                d.child(
                    div()
                        .px_4()
                        .py_3()
                        .rounded_lg()
                        .bg(rgb(BG_CARD))
                        .border_1()
                        .border_color(rgb(BORDER_SUBTLE))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_PRIMARY))
                                .child(format!(
                                    "Proyectos sin tocar en > 30 días: {} ({} carpetas de build/dependencias)",
                                    format_bytes_decimal(stale_30_bytes),
                                    stale_30_count
                                )),
                        )
                        .child(
                            div()
                                .id("btn-dev-clean-stale")
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .bg(rgb(SEMANTIC_DANGER_BG))
                                .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                                .text_xs()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.request_confirm(
                                        ConfirmAction::CleanStaleDev(30, stale_30_count),
                                        cx,
                                    );
                                }))
                                .child("Limpiar > 30 días"),
                        ),
                )
            })
            .child(
                div()
                    .id("dev-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(rows),
            )
    }

    pub fn render_startup_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Elementos de Inicio"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!(
                                "{} {}",
                                self.startup_items.len(),
                                platform::STARTUP_SUBTITLE_SUFFIX
                            )),
                    ),
            )
            .child(
                div()
                    .id("btn-startup-scan")
                    .px_4()
                    .py_2()
                    .rounded_lg()
                    .bg(rgb(ACCENT_PRIMARY))
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.trigger_startup_scan(cx);
                    }))
                    .child(if self.startup_loading {
                        "Escaneando..."
                    } else {
                        "Actualizar"
                    }),
            );

        if self.startup_loading {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(loading_card(
                    platform::STARTUP_LOADING_TITLE,
                    platform::STARTUP_LOADING_SUBTITLE,
                ));
        }

        let mut rows = div().flex().flex_col().gap_2();
        for (i, item) in self.startup_items.iter().enumerate() {
            let p_toggle = item.path.clone();
            let next_enable = !item.enabled;
            let p_finder = item.path.clone();

            rows = rows.child(
                div()
                    .px_4()
                    .py_3()
                    .rounded_lg()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.0))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(item.name.clone()),
                                    )
                                    .child(pill_badge(item.r#type.clone(), BG_ELEVATED, TEXT_MUTED))
                                    .child(if item.enabled {
                                        pill_badge("Activo", SEMANTIC_SAFE_BG, SEMANTIC_SAFE)
                                    } else {
                                        pill_badge("Desactivado", SEMANTIC_DANGER_BG, SEMANTIC_DANGER_TEXT)
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_DIM))
                                    .child(item.path.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .when(platform::IS_MACOS || std::path::Path::new(&p_finder).exists(), |d| {
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("st-f-{}", i)))
                                        .px_2()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(BG_ELEVATED))
                                        .text_xs()
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .on_click(move |_, _, _| reveal_in_finder(&p_finder))
                                        .child(platform::FILE_MANAGER_NAME),
                                )
                            })
                            .child(
                                div()
                                    .id(SharedString::from(format!("st-t-{}", i)))
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .bg(if item.enabled {
                                        rgb(SEMANTIC_WARN_BG)
                                    } else {
                                        rgb(SEMANTIC_SAFE_BG)
                                    })
                                    .text_xs()
                                    .text_color(if item.enabled {
                                        rgb(SEMANTIC_WARN)
                                    } else {
                                        rgb(SEMANTIC_SAFE)
                                    })
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.toggle_startup(p_toggle.clone(), next_enable, cx);
                                    }))
                                    .child(if item.enabled {
                                        "Desactivar"
                                    } else {
                                        "Activar"
                                    }),
                            ),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .size_full()
            .child(header)
            .child(
                div()
                    .id("startup-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(rows),
            )
    }

    pub fn render_privacy_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Privacidad"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(platform::PRIVACY_SUBTITLE),
                    ),
            )
            .child(
                div()
                    .id("btn-priv-scan")
                    .px_4()
                    .py_2()
                    .rounded_lg()
                    .bg(rgb(ACCENT_PRIMARY))
                    .text_xs()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.trigger_privacy_scan(cx);
                    }))
                    .child(if self.privacy_loading {
                        "Escaneando..."
                    } else {
                        "Re-escanear"
                    }),
            );

        if self.privacy_loading {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(loading_card(
                    "Buscando datos de privacidad...",
                    "Revisando historiales locales de navegadores",
                ));
        }

        if self.privacy_items.is_empty() {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .when(!self.has_full_disk_access, |d| {
                    d.child(
                        div()
                            .px_4()
                            .py_3()
                            .rounded_lg()
                            .bg(rgb(BG_CARD))
                            .border_1()
                            .border_color(rgb(SEMANTIC_WARN))
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child("Safari requiere Acceso Total al Disco para inspeccionar su historial."),
                            )
                            .child(
                                div()
                                    .id("priv-fda-open")
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(ACCENT_PRIMARY))
                                    .text_xs()
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .on_click(|_, _, _| open_full_disk_access_settings())
                                    .child("Abrir Ajustes"),
                            ),
                    )
                })
                .child(empty_card(
                    "Sin datos de rastreo detectados",
                    "No se encontraron bases de datos de historial accesibles.",
                ));
        }

        let mut rows = div().flex().flex_col().gap_2();
        for (i, item) in self.privacy_items.iter().enumerate() {
            let p_clean = item.path.clone();
            let name_clean = item.name.clone();
            let p_finder = item.path.clone();

            rows = rows.child(
                div()
                    .px_4()
                    .py_3()
                    .rounded_lg()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.0))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(item.name.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_DIM))
                                    .child(item.path.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .mr_2()
                                    .child(format_bytes_decimal(item.size)),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("priv-f-{}", i)))
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(BG_ELEVATED))
                                    .text_xs()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .on_click(move |_, _, _| reveal_in_finder(&p_finder))
                                    .child(platform::FILE_MANAGER_NAME),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("priv-c-{}", i)))
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(SEMANTIC_DANGER_BG))
                                    .text_xs()
                                    .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.clean_privacy_item(
                                            p_clean.clone(),
                                            name_clean.clone(),
                                            cx,
                                        );
                                    }))
                                    .child("Limpiar"),
                            ),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .size_full()
            .child(header)
            .child(
                div()
                    .id("privacy-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(rows),
            )
    }

    pub fn render_processes_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Procesos Activos"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child("Top 50 procesos ordenados por consumo de memoria RAM"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("btn-procs-sort")
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(BG_ELEVATED))
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sort_mode = match this.sort_mode {
                                    SortMode::SizeDesc => SortMode::CpuDesc,
                                    SortMode::CpuDesc => SortMode::NameAsc,
                                    _ => SortMode::SizeDesc,
                                };
                                cx.notify();
                            }))
                            .child(match self.sort_mode {
                                SortMode::CpuDesc => "Orden: CPU",
                                SortMode::NameAsc => "Orden: Nombre",
                                _ => "Orden: RAM",
                            }),
                    )
                    .child(
                        div()
                            .id("btn-procs-refresh")
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .bg(rgb(ACCENT_PRIMARY))
                            .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER)))
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_processes_refresh(cx);
                            }))
                            .child(if self.processes_loading {
                                "Actualizando..."
                            } else {
                                "Actualizar"
                            }),
                    ),
            );

        let mut filtered_procs: Vec<_> = self
            .processes
            .iter()
            .filter(|p| {
                self.matches_query(&p.name) || self.matches_query(&p.pid.to_string())
            })
            .collect();
        match self.sort_mode {
            SortMode::CpuDesc => filtered_procs.sort_by(|a, b| {
                b.cpu
                    .partial_cmp(&a.cpu)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
            SortMode::NameAsc => filtered_procs
                .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            _ => filtered_procs.sort_by(|a, b| b.memory.cmp(&a.memory)),
        }

        let mut rows = div().flex().flex_col().gap_2();
        for (i, proc) in filtered_procs.into_iter().enumerate() {
            let pid = proc.pid;
            let pname = proc.name.clone();
            rows = rows.child(
                div()
                    .px_4()
                    .py_2()
                    .rounded_lg()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .w(px(62.0))
                                    .text_xs()
                                    .text_color(rgb(TEXT_DIM))
                                    .child(format!("PID {}", proc.pid)),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(proc.name.clone()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(format!("CPU {:.1}%", proc.cpu)),
                            )
                            .child(
                                div()
                                    .w(px(84.0))
                                    .text_right()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(SEMANTIC_INFO))
                                    .child(format_bytes_decimal(proc.memory)),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("proc-kill-{}", i)))
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(SEMANTIC_DANGER_BG))
                                    .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                                    .text_xs()
                                    .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.request_confirm(
                                            ConfirmAction::KillProcess(pid, pname.clone()),
                                            cx,
                                        );
                                    }))
                                    .child("Terminar"),
                            ),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .size_full()
            .child(header)
            .child(
                div()
                    .id("procs-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(rows),
            )
    }
}
