use crate::app::{ConfirmAction, McCleanApp};
use crate::platform;
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, Context, SharedString};

impl McCleanApp {
    pub fn render_system_junk_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let total: u64 = self.system_junk.iter().map(|i| i.size).sum();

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
                            .child("Basura del Sistema"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!(
                                "Cachés y logs de usuario/sistema • {} recuperables ({} elementos)",
                                format_bytes_decimal(total),
                                self.system_junk.len()
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .when(!self.system_junk.is_empty(), |d| {
                        d.child(
                            div()
                                .id("btn-junk-clean-all")
                                .px_4()
                                .py_2()
                                .rounded_lg()
                                .bg(rgb(SEMANTIC_DANGER_BG))
                                .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let count = this.system_junk.len();
                                    this.request_confirm(
                                        ConfirmAction::CleanAllSystemJunk(count),
                                        cx,
                                    );
                                }))
                                .child("Limpiar Todo"),
                        )
                    })
                    .child(
                        div()
                            .id("btn-junk-scan")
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
                                this.trigger_system_junk_scan(cx);
                            }))
                            .child(if self.system_junk_loading {
                                "Escaneando..."
                            } else {
                                "Escanear"
                            }),
                    ),
            );

        if self.system_junk_loading {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(loading_card(
                    "Buscando cachés y logs...",
                    platform::JUNK_LOADING_SUBTITLE,
                ));
        }

        if self.system_junk.is_empty() {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(empty_card(
                    "¡Tu sistema está limpio!",
                    "No se encontraron cachés o logs relevantes pendientes de limpiar.",
                ));
        }

        let mut rows = div().flex().flex_col().gap_2();
        for (i, item) in self
            .system_junk
            .iter()
            .filter(|i| self.matches_query(&i.name) || self.matches_query(&i.path))
            .take(80)
            .enumerate()
        {
            let p_finder = item.path.clone();
            let p_trash = item.path.clone();
            let name_trash = item.name.clone();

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
                                        BG_ELEVATED,
                                        TEXT_MUTED,
                                    )),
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
                            .gap_3()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(format_bytes_decimal(item.size)),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("junk-f-{}", i)))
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
                                    .id(SharedString::from(format!("junk-t-{}", i)))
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
            .gap_4()
            .size_full()
            .child(header)
            .child(
                div()
                    .id("junk-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(rows),
            )
    }

    pub fn render_large_files_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let total: u64 = self.large_files.iter().map(|i| i.size).sum();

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
                            .child("Archivos Grandes (> 50 MB)"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!(
                                "{} • {} en {} archivos",
                                platform::LARGE_FILES_SUBTITLE_PREFIX,
                                format_bytes_decimal(total),
                                self.large_files.len()
                            )),
                    ),
            )
            .child(
                div()
                    .id("btn-large-scan")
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
                        this.trigger_large_files_scan(cx);
                    }))
                    .child(if self.large_files_loading {
                        "Buscando..."
                    } else {
                        "Re-escanear"
                    }),
            );

        if self.large_files_loading {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(loading_card(
                    "Buscando archivos mayores a 50 MB...",
                    platform::LARGE_FILES_LOADING_SUBTITLE,
                ));
        }

        if self.large_files.is_empty() {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(empty_card(
                    "Sin archivos enormes detectados",
                    "No hay archivos mayores a 50 MB en tus carpetas personales principales.",
                ));
        }

        let mut rows = div().flex().flex_col().gap_2();
        for (i, item) in self
            .large_files
            .iter()
            .filter(|i| self.matches_query(&i.name) || self.matches_query(&i.path))
            .take(80)
            .enumerate()
        {
            let p_finder = item.path.clone();
            let p_trash = item.path.clone();
            let name_trash = item.name.clone();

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
                                        BG_ELEVATED,
                                        SEMANTIC_INFO,
                                    )),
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
                            .gap_3()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(SEMANTIC_WARN))
                                    .child(format_bytes_decimal(item.size)),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("large-f-{}", i)))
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
                                    .id(SharedString::from(format!("large-t-{}", i)))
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
                                    .child("Papelera"),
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
                    .id("large-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(rows),
            )
    }

    pub fn render_duplicates_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let wasted: u64 = self
            .duplicates
            .iter()
            .map(|g| g.size.saturating_mul(g.files.len().saturating_sub(1) as u64))
            .sum();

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
                            .child("Buscador de Duplicados"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!(
                                "{} grupos idénticos • {} desperdiciados",
                                self.duplicates.len(),
                                format_bytes_decimal(wasted)
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .when(!self.duplicates.is_empty(), |d| {
                        d.child(
                            div()
                                .id("btn-dups-clean-old")
                                .px_4()
                                .py_2()
                                .rounded_lg()
                                .bg(rgb(SEMANTIC_DANGER_BG))
                                .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let count = this.duplicates.len();
                                    this.request_confirm(
                                        ConfirmAction::CleanOldDuplicates(count),
                                        cx,
                                    );
                                }))
                                .child("Limpiar Copias Viejas"),
                        )
                    })
                    .child(
                        div()
                            .id("btn-dups-scan")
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
                                this.trigger_duplicates_scan(cx);
                            }))
                            .child(if self.duplicates_loading {
                                "Buscando..."
                            } else {
                                "Escanear"
                            }),
                    ),
            );

        if self.duplicates_loading {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(loading_card(
                    "Comparando hashes SHA-256...",
                    "Buscando archivos idénticos en tus carpetas de usuario",
                ));
        }

        if self.duplicates.is_empty() {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(empty_card(
                    "Sin duplicados encontrados",
                    "No se detectaron copias idénticas desperdiciando espacio.",
                ));
        }

        let mut groups_el = div().flex().flex_col().gap_3();
        for (gi, group) in self.duplicates.iter().take(40).enumerate() {
            let mut file_rows = div().flex().flex_col().gap_1();
            for (fi, f) in group.files.iter().enumerate() {
                let p_finder = f.path.clone();
                let p_trash = f.path.clone();
                let name_trash = f.name.clone();
                file_rows = file_rows.child(
                    div()
                        .px_3()
                        .py_2()
                        .rounded_md()
                        .bg(rgb(BG_MAIN))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .child(f.path.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("dup-f-{}-{}", gi, fi)))
                                        .px_2()
                                        .py(px(2.0))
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
                                        .id(SharedString::from(format!("dup-t-{}-{}", gi, fi)))
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_md()
                                        .bg(rgb(SEMANTIC_DANGER_BG))
                                        .text_xs()
                                        .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.trash_path(
                                                p_trash.clone(),
                                                name_trash.clone(),
                                                cx,
                                            );
                                        }))
                                        .child("Papelera"),
                                ),
                        ),
                );
            }

            let title = group
                .files
                .first()
                .map(|f| f.name.clone())
                .unwrap_or_else(|| "Archivo duplicado".to_string());

            groups_el = groups_el.child(
                div()
                    .p_3()
                    .rounded_xl()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(format!("{} ({} copias)", title, group.files.len())),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(SEMANTIC_DANGER))
                                    .child(format!("{} c/u", format_bytes_decimal(group.size))),
                            ),
                    )
                    .child(file_rows),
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
                    .id("dups-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(groups_el),
            )
    }
}
