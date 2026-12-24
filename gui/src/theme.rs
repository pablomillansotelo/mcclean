use gpui::{div, prelude::*, px, rgb, SharedString};
use std::process::Command;

// Official macOS Graphite Neutral Palette (see DESIGN_GUIDELINES.md)
pub const BG_SIDEBAR: u32 = 0x161618;
pub const BG_MAIN: u32 = 0x1c1c1f;
pub const BG_CARD: u32 = 0x232327;
pub const BG_CARD_HOVER: u32 = 0x2a2a2f;
pub const BG_ELEVATED: u32 = 0x2e2e34;
pub const BG_ELEVATED_HOVER: u32 = 0x383840;
pub const BORDER_SUBTLE: u32 = 0x2f2f35;

// Single Primary Accent — macOS System Blue
pub const ACCENT_PRIMARY: u32 = 0x0a84ff;
pub const ACCENT_PRIMARY_HOVER: u32 = 0x2e96ff;

// Semantic Tokens (strictly for status & data)
pub const SEMANTIC_SAFE: u32 = 0x30d158;
pub const SEMANTIC_SAFE_BG: u32 = 0x142c1d;
pub const SEMANTIC_WARN: u32 = 0xff9f0a;
pub const SEMANTIC_WARN_BG: u32 = 0x302310;
pub const SEMANTIC_DANGER: u32 = 0xff453a;
pub const SEMANTIC_DANGER_BG: u32 = 0x3a1b1d;
pub const SEMANTIC_DANGER_HOVER: u32 = 0x4d2225;
pub const SEMANTIC_DANGER_TEXT: u32 = 0xff6961;
pub const SEMANTIC_INFO: u32 = 0x64d2ff;

// Typography Hierarchy
pub const TEXT_PRIMARY: u32 = 0xf5f5f7;
pub const TEXT_MUTED: u32 = 0xa1a1aa;
pub const TEXT_DIM: u32 = 0x71717a;

// Calibrated macOS data visualization palette (Explorer bars)
pub const DATA_PALETTE: [u32; 7] = [
    0x0a84ff, // System Blue
    0x64d2ff, // Sky
    0x30d158, // Green
    0xff9f0a, // Amber
    0xff453a, // Red
    0x8e8e93, // Graphite
    0xaeaeb2, // Silver
];

pub fn format_bytes_decimal(bytes: u64) -> String {
    const KB: f64 = 1_000.0;
    const MB: f64 = 1_000_000.0;
    const GB: f64 = 1_000_000_000.0;
    const TB: f64 = 1_000_000_000_000.0;
    let b = bytes as f64;
    if b >= TB {
        format!("{:.2} TB", b / TB)
    } else if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{}d {}h {}m", days, hours, mins)
    } else {
        format!("{}h {}m", hours, mins)
    }
}

pub fn parse_hex_color(hex: &str) -> u32 {
    u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x636366)
}

pub fn reveal_in_finder(path: &str) {
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").args(["-R", path]).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        if path.eq_ignore_ascii_case("shell:RecycleBinFolder") {
            let _ = Command::new("explorer").arg("shell:RecycleBinFolder").spawn();
        } else {
            let mut normalized = path.replace('/', "\\");
            // A trailing backslash would escape the closing quote (drive roots keep it).
            while normalized.len() > 3 && normalized.ends_with('\\') {
                normalized.pop();
            }
            // Only the path may be quoted; explorer ignores a quoted "/select,...".
            use std::os::windows::process::CommandExt;
            let _ = Command::new("explorer")
                .raw_arg(format!("/select,\"{}\"", normalized))
                .spawn();
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let _ = path;
}

pub fn pill_badge(label: impl Into<SharedString>, bg_hex: u32, fg_hex: u32) -> impl IntoElement {
    div()
        .px_2()
        .py(px(2.0))
        .rounded_md()
        .bg(rgb(bg_hex))
        .text_xs()
        .text_color(rgb(fg_hex))
        .child(label.into())
}

pub fn loading_card(title: &'static str, subtitle: &'static str) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT_PRIMARY))
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(TEXT_MUTED))
                .child(subtitle),
        )
}

pub fn empty_card(title: &'static str, subtitle: &'static str) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .p_8()
        .rounded_xl()
        .bg(rgb(BG_CARD))
        .border_1()
        .border_color(rgb(BORDER_SUBTLE))
        .child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT_PRIMARY))
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(TEXT_MUTED))
                .child(subtitle),
        )
}
