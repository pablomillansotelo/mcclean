use crate::app::McCleanApp;
use crate::platform;
use crate::theme::*;
use gpui::{div, prelude::*, px, rgb, Context, SharedString};

impl McCleanApp {
    pub fn render_explorer_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let total: u64 = self.explorer_items.iter().map(|i| i.size).sum();
        let can_back = !self.explorer_history.is_empty();
        let home = dirs::home_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| platform::DEFAULT_ROOT.to_string());

        let jump_pill = |id: &'static str, label: &'static str, target: String| {
            let active = self.explorer_path == target;
            div()
                .id(id)
                .px_3()
                .py_1()
                .rounded_full()
                .text_xs()
                .cursor_pointer()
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
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.trigger_explorer_scan(target.clone(), true, cx);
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
                            .child("Explorador de Espacio"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!(
                                "{}  •  Total físico: {}",
                                self.explorer_path,
                                format_bytes_decimal(total)
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .when(can_back, |d| {
                        d.child(
                            div()
                                .id("btn-exp-back")
                                .px_3()
                                .py_2()
                                .rounded_lg()
                                .bg(rgb(BG_CARD))
                                .border_1()
                                .border_color(rgb(BORDER_SUBTLE))
                                .text_xs()
                                .text_color(rgb(TEXT_PRIMARY))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(prev) = this.explorer_history.pop() {
                                        this.trigger_explorer_scan(prev, false, cx);
                                    }
                                }))
                                .child("← Atrás"),
                        )
                    })
                    .child(
                        div()
                            .id("btn-exp-rescan")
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
                                let p = this.explorer_path.clone();
                                this.trigger_explorer_scan(p, false, cx);
                            }))
                            .child(if self.explorer_loading {
                                "Escaneando..."
                            } else {
                                "Escanear"
                            }),
                    ),
            );

        #[cfg(not(target_os = "windows"))]
        let shortcuts = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(jump_pill("jmp-home", "Usuario (~)", home.clone()))
            .child(jump_pill(
                "jmp-lib",
                "~/Library",
                format!("{}/Library", home),
            ))
            .child(jump_pill(
                "jmp-dl",
                "~/Downloads",
                format!("{}/Downloads", home),
            ))
            .child(jump_pill(
                "jmp-apps",
                "/Applications",
                "/Applications".to_string(),
            ))
            .child(jump_pill("jmp-root", "Disco (/)", "/".to_string()));

        #[cfg(target_os = "windows")]
        let shortcuts = {
            let local_appdata = std::env::var("LOCALAPPDATA")
                .unwrap_or_else(|_| format!("{}\\AppData\\Local", home));
            let downloads = dirs::download_dir()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| format!("{}\\Downloads", home));
            let sys_drive = std::env::var("SystemDrive")
                .unwrap_or_else(|_| "C:".to_string());
            let drive_root = format!("{}\\", sys_drive.trim_end_matches('\\'));
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .child(jump_pill("jmp-home", "Usuario", home.clone()))
                .child(jump_pill("jmp-lib", "AppData", local_appdata))
                .child(jump_pill("jmp-dl", "Descargas", downloads))
                .child(jump_pill(
                    "jmp-apps",
                    "Program Files",
                    r"C:\Program Files".to_string(),
                ))
                .child(jump_pill("jmp-root", "Disco (C:\\)", drive_root))
        };

        if self.explorer_loading {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .size_full()
                .child(header)
                .child(shortcuts)
                .child(loading_card(
                    platform::EXPLORER_LOADING_TITLE,
                    platform::EXPLORER_LOADING_SUBTITLE,
                ));
        }

        let colors = DATA_PALETTE;
        let mut rows = div().flex().flex_col().gap_2();

        let cw = self.content_width();
        let show_bar = cw >= 620.0;
        let bar_max_w = if cw >= 860.0 { 220.0 } else { 110.0 };

        for (i, item) in self.explorer_items.iter().take(60).enumerate() {
            let pct = if total > 0 {
                (item.size as f32 / total as f32 * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };
            let color = colors[i % colors.len()];
            let is_dir = item.is_directory;
            let path = item.path.clone();
            let path_finder = item.path.clone();
            let path_trash = item.path.clone();
            let name_trash = item.name.clone();
            let bar_w = px((pct / 100.0) * bar_max_w);

            rows = rows.child(
                div()
                    .id(SharedString::from(format!("exp-row-{}", i)))
                    .px_4()
                    .py_3()
                    .rounded_lg()
                    .bg(rgb(BG_CARD))
                    .border_1()
                    .border_color(rgb(BORDER_SUBTLE))
                    .hover(|s| s.bg(rgb(BG_CARD_HOVER)))
                    .when(is_dir, |d| {
                        d.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| {
                            this.trigger_explorer_scan(path.clone(), true, cx);
                        }))
                    })
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(140.0))
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().size(px(10.0)).rounded_sm().bg(rgb(color)))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(if is_dir {
                                        format!("{}/", item.name)
                                    } else {
                                        item.name.clone()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when(show_bar, |d| {
                                d.child(
                                    div()
                                        .w(px(bar_max_w))
                                        .h(px(6.0))
                                        .rounded_full()
                                        .bg(rgb(BG_ELEVATED))
                                        .overflow_hidden()
                                        .child(
                                            div().h_full().w(bar_w).bg(rgb(color)).rounded_full(),
                                        ),
                                )
                            })
                            .child(
                                div()
                                    .w(px(80.0))
                                    .text_right()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(format_bytes_decimal(item.size)),
                            )
                            .child(
                                div()
                                    .w(px(42.0))
                                    .text_right()
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(format!("{:.1}%", pct)),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("exp-finder-{}", i)))
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(BG_ELEVATED))
                                    .text_xs()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .on_click(move |_, _, _| {
                                        reveal_in_finder(&path_finder);
                                    })
                                    .child(platform::FILE_MANAGER_NAME),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("exp-trash-{}", i)))
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(SEMANTIC_DANGER_BG))
                                    .hover(|s| s.bg(rgb(SEMANTIC_DANGER_HOVER)))
                                    .text_xs()
                                    .text_color(rgb(SEMANTIC_DANGER_TEXT))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.trash_path(
                                            path_trash.clone(),
                                            name_trash.clone(),
                                            cx,
                                        );
                                    }))
                                    .child("Papelera"),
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
            .child(shortcuts)
            .child(
                div()
                    .id("explorer-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(rows),
            )
    }
}
