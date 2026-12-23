use crate::app::{ConfirmAction, McCleanApp, SortMode};
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, Context, SharedString};
use mcclean_core::storage::{open_full_disk_access_settings, CleanupSafety, StorageItem};

impl McCleanApp {
    pub fn render_storage_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.0))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Radiografía de Almacenamiento"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child("Espacio físico real en APFS (st_blocks) — enfocado en lo que consume tu Mac"),
                    ),
            )
            .child(
                div()
                    .id("btn-rescan-storage")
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
                        this.trigger_storage_scan(cx);
                    }))
                    .child(if self.storage_loading {
                        "Analizando..."
                    } else {
                        "Re-escanear"
                    }),
            );

        if self.storage_loading && self.storage.is_none() {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(loading_card(
                    "Analizando categorías de macOS en paralelo...",
                    "Midiendo Cachés, Application Support, Desarrollador, Apps y Nube local",
                ));
        }

        if let Some(err) = &self.storage_error {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(
                    div()
                        .p_4()
                        .rounded_lg()
                        .bg(rgb(SEMANTIC_DANGER_BG))
                        .text_color(rgb(SEMANTIC_DANGER_TEXT))
                        .child(format!("Error: {}", err)),
                );
        }

        let Some(storage) = &self.storage else {
            return div().size_full().child(header);
        };

        // Segmented macOS-style storage bar — responsive to current window width
        let total = storage.total_bytes.max(1) as f32;
        let bar_total_px = (self.content_width() - 36.0).clamp(220.0, 1200.0);
        let mut bar_segments = div()
            .w(px(bar_total_px))
            .h(px(16.0))
            .rounded_md()
            .bg(rgb(BG_ELEVATED))
            .overflow_hidden()
            .flex()
            .flex_row();

        for cat in &storage.categories {
            if cat.size == 0 {
                continue;
            }
            let seg_w = ((cat.size as f32 / total) * bar_total_px).max(4.0);
            bar_segments = bar_segments.child(
                div()
                    .h_full()
                    .w(px(seg_w))
                    .bg(rgb(parse_hex_color(&cat.color))),
            );
        }

        // Category pills
        let mut pills = div().flex().flex_wrap().gap_2();
        let is_top = self.selected_category.is_none();
        pills = pills.child(
            div()
                .id("cat-top")
                .px_3()
                .py_1()
                .rounded_full()
                .text_xs()
                .cursor_pointer()
                .bg(if is_top {
                    rgb(ACCENT_PRIMARY)
                } else {
                    rgb(BG_CARD)
                })
                .text_color(if is_top {
                    rgb(0xffffff)
                } else {
                    rgb(TEXT_MUTED)
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.selected_category = None;
                    cx.notify();
                }))
                .child(format!(
                    "Top Recuperable ({})",
                    storage.top_reclaimable.len()
                )),
        );

        for cat in &storage.categories {
            let cat_id = cat.id.clone();
            let active = self.selected_category.as_deref() == Some(cat.id.as_str());
            let dot_color = parse_hex_color(&cat.color);
            pills = pills.child(
                div()
                    .id(SharedString::from(format!("cat-{}", cat.id)))
                    .px_3()
                    .py_1()
                    .rounded_full()
                    .text_xs()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .bg(if active {
                        rgb(ACCENT_PRIMARY)
                    } else {
                        rgb(BG_CARD)
                    })
                    .text_color(if active {
                        rgb(0xffffff)
                    } else {
                        rgb(TEXT_PRIMARY)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected_category = Some(cat_id.clone());
                        cx.notify();
                    }))
                    .child(div().size(px(8.0)).rounded_full().bg(rgb(dot_color)))
                    .child(format!("{} • {}", cat.name, format_bytes_decimal(cat.size))),
            );
        }

        let (section_title, section_desc, items): (String, String, Vec<StorageItem>) =
            if let Some(sel_id) = &self.selected_category {
                if let Some(cat) = storage.categories.iter().find(|c| &c.id == sel_id) {
                    (cat.name.clone(), cat.description.clone(), cat.items.clone())
                } else {
                    (
                        "Top Recuperable".to_string(),
                        "Los elementos más pesados que puedes limpiar o revisar ahora mismo."
                            .to_string(),
                        storage.top_reclaimable.clone(),
                    )
                }
            } else {
                (
                    "Top Recuperable en tu Mac".to_string(),
                    "Cachés, herramientas de desarrollo y datos de apps ordenados por espacio real ocupado."
                        .to_string(),
                    storage.top_reclaimable.clone(),
                )
            };

        let mut filtered_items: Vec<StorageItem> = items
            .into_iter()
            .filter(|i| self.matches_query(&i.name) || self.matches_query(&i.path))
            .collect();
        match self.sort_mode {
            SortMode::NameAsc => filtered_items
                .sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            _ => filtered_items.sort_by(|a, b| b.size.cmp(&a.size)),
        }

        let mut items_list = div().flex().flex_col().gap_2();
        for (idx, item) in filtered_items.into_iter().enumerate() {
            items_list = items_list.child(self.render_storage_row(idx, item, cx));
        }

        let mut body = div()
            .flex()
            .flex_col()
            .gap_3()
            .size_full()
            .child(header)
            .child(
                div()
                    .p_4()
                    .rounded_xl()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(storage.volume_name.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(format!(
                                        "{} de {} en uso  •  {} libres",
                                        format_bytes_decimal(storage.used_bytes),
                                        format_bytes_decimal(storage.total_bytes),
                                        format_bytes_decimal(storage.free_bytes)
                                    )),
                            ),
                    )
                    .child(bar_segments),
            );

        if !storage.has_full_disk_access {
            body = body.child(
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
                            .flex_1()
                            .min_w(px(200.0))
                            .text_xs()
                            .text_color(rgb(TEXT_PRIMARY))
                            .child("Acceso Total al Disco desactivado: macOS oculta el tamaño real de Papelera, Safari, Mail y Mensajes hasta habilitar McClean en Privacidad."),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                div()
                                    .id("btn-open-fda")
                                    .px_3()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(ACCENT_PRIMARY))
                                    .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER)))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(0xffffff))
                                    .cursor_pointer()
                                    .on_click(|_, _, _| {
                                        open_full_disk_access_settings();
                                    })
                                    .child("Abrir Ajustes de Privacidad"),
                            )
                            .child(
                                div()
                                    .id("btn-recheck-fda")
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
            );
        }

        if !storage.local_snapshots.is_empty() {
            body = body.child(
                div()
                    .px_4()
                    .py_2()
                    .rounded_lg()
                    .bg(rgb(SEMANTIC_WARN_BG))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .text_xs()
                    .text_color(rgb(SEMANTIC_WARN))
                    .child(format!(
                        "Snapshots locales de Time Machine detectados: {} (pueden inflar 'Datos del sistema'; limpia con `tmutil thinlocalsnapshots / 10000000000 4`).",
                        storage.local_snapshots.len()
                    )),
            );
        }

        body.child(pills)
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
                            .child(section_title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(section_desc),
                    ),
            )
            .child(
                div()
                    .id("storage-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(items_list),
            )
    }

    fn render_storage_row(
        &self,
        idx: usize,
        item: StorageItem,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (badge_label, badge_bg, badge_fg) = match item.safety {
            CleanupSafety::Safe => ("Seguro", SEMANTIC_SAFE_BG, SEMANTIC_SAFE),
            CleanupSafety::Review => ("Revisar", SEMANTIC_WARN_BG, SEMANTIC_WARN),
            CleanupSafety::System => ("Sistema", BG_ELEVATED, TEXT_MUTED),
        };

        let path_for_finder = item.path.clone();
        let path_for_trash = item.path.clone();
        let name_for_trash = item.name.clone();
        let is_trash_cat = item.category_id == "trash";
        let is_icloud_evictable =
            item.category_id == "cloud" && item.path.contains("Mobile Documents");
        let is_sparse_or_cloud = item.logical_size > item.size.saturating_mul(2);
        let path_for_evict = item.path.clone();
        let name_for_evict = item.name.clone();

        let mut actions = div().flex().items_center().gap_2().child(
            div()
                .id(SharedString::from(format!("finder-{}", idx)))
                .px_2()
                .py_1()
                .rounded_md()
                .bg(rgb(BG_ELEVATED))
                .hover(|s| s.bg(rgb(BG_ELEVATED_HOVER)))
                .text_xs()
                .text_color(rgb(TEXT_PRIMARY))
                .cursor_pointer()
                .on_click(move |_, _, _| {
                    reveal_in_finder(&path_for_finder);
                })
                .child("Finder"),
        );

        if is_icloud_evictable {
            actions = actions.child(
                div()
                    .id(SharedString::from(format!("evict-icloud-{}", idx)))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(ACCENT_PRIMARY))
                    .hover(|s| s.bg(rgb(ACCENT_PRIMARY_HOVER)))
                    .text_xs()
                    .text_color(rgb(0xffffff))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.request_confirm(
                            ConfirmAction::EvictICloud(
                                path_for_evict.clone(),
                                name_for_evict.clone(),
                            ),
                            cx,
                        );
                    }))
                    .child("Liberar local"),
            );
        } else if is_trash_cat {
            actions = actions.child(
                div()
                    .id(SharedString::from(format!("empty-trash-{}", idx)))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(SEMANTIC_DANGER_BG))
                    .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                    .text_xs()
                    .text_color(rgb(SEMANTIC_DANGER_TEXT))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.request_confirm(ConfirmAction::EmptyTrash, cx);
                    }))
                    .child("Vaciar"),
            );
        } else if item.can_trash {
            actions = actions.child(
                div()
                    .id(SharedString::from(format!("trash-{}", idx)))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(SEMANTIC_DANGER_BG))
                    .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                    .text_xs()
                    .text_color(rgb(SEMANTIC_DANGER_TEXT))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.trash_path(path_for_trash.clone(), name_for_trash.clone(), cx);
                    }))
                    .child("Limpiar"),
            );
        }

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
                    .min_w(px(200.0))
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
                                    .child(item.name),
                            )
                            .child(pill_badge(badge_label, badge_bg, badge_fg)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(item.description),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .child(item.path),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_end()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(format_bytes_decimal(item.size)),
                            )
                            .when(is_sparse_or_cloud, |d| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(SEMANTIC_INFO))
                                        .child(format!(
                                            "Lógico: {}",
                                            format_bytes_decimal(item.logical_size)
                                        )),
                                )
                            }),
                    )
                    .child(actions),
            )
    }
}
