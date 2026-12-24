use crate::app::{ActiveTab, ConfirmAction, McCleanApp};
use crate::platform;
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, Context};
use mcclean_core::storage::open_full_disk_access_settings;

impl McCleanApp {
    pub fn render_dashboard_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let storage_reclaimable: u64 = self
            .storage
            .as_ref()
            .map(|s| s.categories.iter().map(|c| c.reclaimable_size).sum())
            .unwrap_or(0);
        let junk_total: u64 = self.system_junk.iter().map(|i| i.size).sum();
        let dev_total: u64 = self.dev_items.iter().map(|i| i.size).sum();
        let apps_total = self.apps_total_size();

        let disk_summary = if let Some(s) = &self.storage {
            format!(
                "{} • {} de {} en uso ({} libres)",
                s.volume_name,
                format_bytes_decimal(s.used_bytes),
                format_bytes_decimal(s.total_bytes),
                format_bytes_decimal(s.free_bytes)
            )
        } else if let Some(st) = &self.stats {
            let used = st.disk.total.saturating_sub(st.disk.free);
            format!(
                "{} • {} de {} en uso ({} libres)",
                platform::STORAGE_DEFAULT_VOLUME,
                format_bytes_decimal(used),
                format_bytes_decimal(st.disk.total),
                format_bytes_decimal(st.disk.free)
            )
        } else {
            "Analizando volumen principal...".to_string()
        };

        let hw_info = if let Some(st) = &self.stats {
            format!(
                "{} ({} núcleos) • RAM: {} / {}",
                st.cpu.model,
                st.cpu.cores,
                format_bytes_decimal(st.memory.used),
                format_bytes_decimal(st.memory.total)
            )
        } else {
            String::new()
        };

        let stat_card = |id: &'static str,
                         title: &'static str,
                         value: String,
                         subtitle: String,
                         accent: u32,
                         target_tab: ActiveTab| {
            div()
                .id(id)
                .flex_1()
                .min_w(px(180.0))
                .p_4()
                .rounded_xl()
                .bg(rgb(BG_CARD))
                .border_1()
                .border_color(rgb(BORDER_SUBTLE))
                .hover(|s| s.bg(rgb(BG_CARD_HOVER)))
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap_2()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.navigate(target_tab, cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().text_color(rgb(TEXT_MUTED)).child(title))
                        .child(div().size(px(8.0)).rounded_full().bg(rgb(accent))),
                )
                .child(
                    div()
                        .text_2xl()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child(value),
                )
                .child(div().text_xs().text_color(rgb(TEXT_DIM)).child(subtitle))
        };

        let is_scanning = self.smart_scanning || self.storage_loading;

        div()
            .id("dashboard-scroll")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_5()
            // Hero card
            .when(!self.has_full_disk_access, |d| {
                d.child(
                    div()
                        .px_4()
                        .py_3()
                        .rounded_xl()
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
                                .flex_1()
                                .min_w(px(200.0))
                                .text_xs()
                                .text_color(rgb(TEXT_PRIMARY))
                                .child("Acceso Total al Disco desactivado: habilita McClean en Privacidad para analizar Papelera, Safari, Mail y Mensajes."),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    div()
                                        .id("dash-fda-open")
                                        .px_3()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(ACCENT_PRIMARY))
                                        .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER)))
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(rgb(0xffffff))
                                        .cursor_pointer()
                                        .on_click(|_, _, _| open_full_disk_access_settings())
                                        .child("Abrir Ajustes"),
                                )
                                .child(
                                    div()
                                        .id("dash-fda-recheck")
                                        .px_3()
                                        .py_1()
                                        .rounded_md()
                                        .bg(rgb(BG_ELEVATED))
                                        .hover(|s| s.bg(rgb(BG_ELEVATED_HOVER)))
                                        .text_xs()
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.recheck_full_disk_access(cx);
                                        }))
                                        .child("Verificar"),
                                ),
                        ),
                )
            })
            .child(
                div()
                    .p_5()
                    .rounded_2xl()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(platform::DASHBOARD_TITLE),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(disk_summary),
                            )
                            .when(!hw_info.is_empty(), |d| {
                                d.child(div().text_xs().text_color(rgb(TEXT_DIM)).child(hw_info))
                            }),
                    )
                    .child(
                        div()
                            .id("btn-smart-scan")
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .bg(rgb(ACCENT_PRIMARY))
                            .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER)))
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(0xffffff))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_smart_scan(cx);
                            }))
                            .child(if is_scanning {
                                platform::DASHBOARD_SCAN_BUSY
                            } else {
                                "Escaneo Inteligente"
                            }),
                    ),
            )
            // 4 Metric cards
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(stat_card(
                        "card-storage",
                        "ESPACIO RECUPERABLE",
                        if self.storage.is_some() {
                            format_bytes_decimal(storage_reclaimable)
                        } else {
                            "—".to_string()
                        },
                        platform::DASHBOARD_STORAGE_HINT.to_string(),
                        ACCENT_PRIMARY,
                        ActiveTab::Storage,
                    ))
                    .child(stat_card(
                        "card-junk",
                        "BASURA DEL SISTEMA",
                        if self.system_junk_scanned {
                            format_bytes_decimal(junk_total)
                        } else {
                            "Pendiente".to_string()
                        },
                        format!("{} elementos detectados", self.system_junk.len()),
                        SEMANTIC_WARN,
                        ActiveTab::SystemJunk,
                    ))
                    .child(stat_card(
                        "card-dev",
                        "HERRAMIENTAS DEV",
                        if self.dev_scanned {
                            format_bytes_decimal(dev_total)
                        } else {
                            "Pendiente".to_string()
                        },
                        format!("{} cachés / proyectos", self.dev_items.len()),
                        SEMANTIC_SAFE,
                        ActiveTab::DevTools,
                    ))
                    .child(stat_card(
                        "card-apps",
                        "APLICACIONES",
                        if self.apps_scanned {
                            format_bytes_decimal(apps_total)
                        } else {
                            "Pendiente".to_string()
                        },
                        format!("{} apps instaladas", self.apps.len()),
                        SEMANTIC_INFO,
                        ActiveTab::Applications,
                    )),
            )
            // Trash quick action card
            .child(
                div()
                    .p_4()
                    .rounded_xl()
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
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(format!(
                                        "{}: {}",
                                        platform::DASHBOARD_TRASH_LABEL,
                                        format_bytes_decimal(self.trash_bytes)
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child("Vacía la Papelera para liberar este espacio de inmediato."),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-dash-empty-trash")
                            .px_4()
                            .py_2()
                            .rounded_lg()
                            .bg(rgb(SEMANTIC_DANGER_BG))
                            .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(SEMANTIC_DANGER_TEXT))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request_confirm(ConfirmAction::EmptyTrash, cx);
                            }))
                            .child("Vaciar Papelera"),
                    ),
            )
            // Quick actions grid
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_MUTED))
                            .child("Accesos Rápidos"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(self.quick_link("ql-storage", platform::STORAGE_NAV_LABEL, ActiveTab::Storage, cx))
                            .child(self.quick_link("ql-exp", "Explorador de Espacio", ActiveTab::SpaceExplorer, cx))
                            .child(self.quick_link("ql-large", "Archivos Grandes", ActiveTab::LargeFiles, cx))
                            .child(self.quick_link("ql-dups", "Duplicados", ActiveTab::Duplicates, cx))
                            .child(self.quick_link("ql-brew", platform::PKG_NAV_LABEL, ActiveTab::Homebrew, cx))
                            .child(self.quick_link("ql-startup", "Inicio", ActiveTab::Startup, cx))
                            .child(self.quick_link("ql-privacy", "Privacidad", ActiveTab::Privacy, cx))
                            .child(self.quick_link("ql-procs", "Procesos", ActiveTab::Processes, cx)),
                    ),
            )
    }

    fn quick_link(
        &self,
        id: &'static str,
        label: &'static str,
        tab: ActiveTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .px_4()
            .py_2()
            .rounded_lg()
            .bg(rgb(BG_CARD))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE))
            .hover(|s| s.bg(rgb(BG_CARD_HOVER)))
            .cursor_pointer()
            .text_xs()
            .text_color(rgb(TEXT_PRIMARY))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.navigate(tab, cx);
            }))
            .child(label)
    }
}
