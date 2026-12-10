//! WinHex-style hex editor page.

use std::path::{Path, PathBuf};
use std::process::Command;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Layout, Margin, Modal, Pos2, Response,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::hexedit::{
    adler32, crc32, entropy, parse_hex, xor_candidates, Checksums, DeviceDoc, EditMode, Encoding,
    HexDoc, Op, DEVICE_PAGE_SIZE,
};
use crate::model::Disk;
use crate::privileged::HelperSession;
use crate::settings::Settings;
use crate::ui::app::{Lang, LinHexApp, Page};
use crate::ui::icons::{paint_centered, Icon};
use crate::ui::pages::section_header;
use crate::ui::theme::Palette;
use crate::ui::widgets::*;

const BYTES_PER_ROW: usize = 16;
const ROW_HEIGHT: f32 = 22.0;
const GUTTER: f32 = 78.0;
const HEX_CELL: f32 = 23.0;
const ASCII_CELL: f32 = 9.0;
const UNICODE_CELL: f32 = 13.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum HexModal {
    None,
    Open,
    SaveAs,
    Goto,
    Find,
    Transform,
    Convert,
    Brute,
    Browser,
}

#[derive(Clone)]
struct BrowserEntry {
    path: PathBuf,
    label: String,
    is_dir: bool,
    size: u64,
}

pub struct HexPage {
    pub doc: Option<HexDoc>,
    pub device: Option<DeviceDoc>,
    session: Option<HelperSession>,
    device_ready: bool,
    device_scroll: Option<u64>,
    pub show_unicode: bool,
    pub insert_mode: bool,
    open_path: String,
    save_path: String,
    goto_text: String,
    search_text: String,
    search_hex: bool,
    search_case: bool,
    search_forward: bool,
    transform_op: usize,
    transform_operand: String,
    transform_key: String,
    transform_selection: bool,
    convert: usize,
    convert_selection: bool,
    brute_limit: usize,
    brute_selection: bool,
    brute_results: Vec<(u8, f32, String)>,
    checks: Option<((usize, usize), Checksums)>,
    modal: HexModal,
    notice: Option<(String, bool)>,
    scroll_row: Option<usize>,
    pub pending_open: Option<String>,
    pub pending_device: Option<(PathBuf, u64)>,
    pub pending_recovery: Option<String>,
    recovery: bool,
    recovery_source: Option<PathBuf>,
    browser_dir: PathBuf,
    browser_dir_text: String,
    browser_query: String,
    browser_entries: Vec<BrowserEntry>,
    browser_selected: Option<PathBuf>,
    browser_error: Option<String>,
    browser_hidden: bool,
    browser_recursive: bool,
    browser_dirty: bool,
    browser_truncated: bool,
}

impl Default for HexPage {
    fn default() -> Self {
        Self {
            doc: None,
            device: None,
            session: None,
            device_ready: false,
            device_scroll: None,
            show_unicode: true,
            insert_mode: false,
            open_path: String::new(),
            save_path: String::new(),
            goto_text: String::new(),
            search_text: String::new(),
            search_hex: false,
            search_case: false,
            search_forward: true,
            transform_op: 0,
            transform_operand: "FF".into(),
            transform_key: String::new(),
            transform_selection: true,
            convert: 0,
            convert_selection: true,
            brute_limit: 10,
            brute_selection: true,
            brute_results: Vec::new(),
            checks: None,
            modal: HexModal::None,
            notice: None,
            scroll_row: None,
            pending_open: None,
            pending_device: None,
            pending_recovery: None,
            recovery: false,
            recovery_source: None,
            browser_dir: PathBuf::from("/"),
            browser_dir_text: "/".into(),
            browser_query: String::new(),
            browser_entries: Vec::new(),
            browser_selected: None,
            browser_error: None,
            browser_hidden: false,
            browser_recursive: false,
            browser_dirty: false,
            browser_truncated: false,
        }
    }
}

impl LinHexApp {
    pub(crate) fn page_hex(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        let lang = self.lang;
        ui.horizontal(|ui| {
            if button(
                ui,
                &palette,
                if lang == Lang::Zh {
                    "← 工具箱"
                } else {
                    "← Toolbox"
                },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                self.set_page(Page::Tools, ui.ctx());
            }
        });
        self.hex
            .show(ui, &palette, lang, &mut self.settings, &self.disks);
    }
}

impl HexPage {
    fn show(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        lang: Lang,
        settings: &mut Settings,
        disks: &[Disk],
    ) {
        if let Some((path, size)) = self.pending_device.take() {
            self.open_device(path, size);
        }
        if let Some(path) = self.pending_recovery.take() {
            self.open_recovery_file(&path, settings);
        }
        if let Some(path) = self.pending_open.take() {
            self.open_path = path.clone();
            self.open_file(&path, settings);
        }
        self.poll_session();
        if self.device.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
            self.device_toolbar(ui, palette, lang);
            self.notice_ui(ui, palette);
            gap(ui, 6.0);
            let height = ui.available_height().max(200.0);
            ui.horizontal_top(|ui| {
                let inspector_width = 330.0;
                let view_width = (ui.available_width() - inspector_width - 12.0).max(420.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(view_width, height),
                    Layout::top_down(Align::Min),
                    |ui| self.device_view(ui, palette),
                );
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(inspector_width, height),
                    Layout::top_down(Align::Min),
                    |ui| self.device_inspector(ui, palette, lang),
                );
            });
            self.handle_device_keys(ui.ctx());
            self.modal_ui(ui.ctx(), palette, lang, settings);
            return;
        }
        if self.doc.is_none() {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    self.open_screen(ui, palette, lang, settings, disks)
                });
            self.modal_ui(ui.ctx(), palette, lang, settings);
            return;
        }
        if self.recovery {
            self.recovery_toolbar(ui, palette, lang);
            self.notice_ui(ui, palette);
            gap(ui, 6.0);
            let height = ui.available_height().max(200.0);
            ui.horizontal_top(|ui| {
                let inspector_width = 330.0;
                let view_width = (ui.available_width() - inspector_width - 12.0).max(420.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(view_width, height),
                    Layout::top_down(Align::Min),
                    |ui| self.hex_view(ui, palette),
                );
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(inspector_width, height),
                    Layout::top_down(Align::Min),
                    |ui| self.inspector(ui, palette, lang),
                );
            });
            self.handle_keys(ui.ctx(), settings);
            self.modal_ui(ui.ctx(), palette, lang, settings);
            return;
        }
        self.toolbar(ui, palette, lang);
        if settings.hex_unicode != self.show_unicode || settings.hex_insert != self.insert_mode {
            settings.hex_unicode = self.show_unicode;
            settings.hex_insert = self.insert_mode;
            settings.save();
        }
        self.notice_ui(ui, palette);
        gap(ui, 6.0);
        let height = ui.available_height().max(200.0);
        ui.horizontal_top(|ui| {
            let inspector_width = 330.0;
            let view_width = (ui.available_width() - inspector_width - 12.0).max(420.0);
            ui.allocate_ui_with_layout(
                Vec2::new(view_width, height),
                Layout::top_down(Align::Min),
                |ui| self.hex_view(ui, palette),
            );
            ui.add_space(8.0);
            ui.allocate_ui_with_layout(
                Vec2::new(inspector_width, height),
                Layout::top_down(Align::Min),
                |ui| self.inspector(ui, palette, lang),
            );
        });
        self.handle_keys(ui.ctx(), settings);
        self.modal_ui(ui.ctx(), palette, lang, settings);
    }

    fn notice_ui(&mut self, ui: &mut Ui, palette: &Palette) {
        if let Some((text, error)) = self.notice.clone() {
            gap(ui, 6.0);
            Frame::new()
                .fill(if error {
                    palette.error_container
                } else {
                    palette.primary_container
                })
                .corner_radius(10)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    label(
                        ui,
                        &text,
                        11.0,
                        if error {
                            palette.on_error_container
                        } else {
                            palette.on_primary_container
                        },
                    );
                });
        }
    }

    fn poll_session(&mut self) {
        let mut messages = Vec::new();
        if let Some(session) = &self.session {
            while let Some(value) = session.try_recv() {
                messages.push(value);
            }
        }
        let mut failed = false;
        for value in messages {
            let ok = value
                .get("ok")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            if !ok {
                let error = value
                    .get("error")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("disk read failed")
                    .to_string();
                self.notice = Some((error, true));
                if let Some(device) = &mut self.device {
                    device.clear_pending();
                }
                failed = true;
                continue;
            }
            if value.get("pong").and_then(serde_json::Value::as_bool) == Some(true) {
                self.device_ready = true;
                self.notice = Some((
                    "Authorized: disk opened read-only / 已授权：磁盘以只读方式打开".into(),
                    false,
                ));
                continue;
            }
            let offset = value.get("offset").and_then(serde_json::Value::as_u64);
            let data = value.get("data").and_then(serde_json::Value::as_str);
            if let (Some(offset), Some(data), Some(device)) = (offset, data, self.device.as_mut()) {
                if let Ok(bytes) = BASE64.decode(data) {
                    device.insert_page(offset, bytes);
                }
            }
        }
        if failed {
            self.device_ready = false;
            self.session = None;
        }
        if self.device.is_some() && !self.device_ready {
            if let Some(session) = &mut self.session {
                if session.has_exited() {
                    self.notice = Some((
                        "Disk helper exited (authorization dismissed or pkexec unavailable) / 磁盘助手已退出"
                            .into(),
                        true,
                    ));
                    self.session = None;
                }
            }
        }
    }

    fn open_device(&mut self, path: PathBuf, size: u64) {
        let mut session = match HelperSession::open() {
            Ok(session) => session,
            Err(error) => {
                self.notice = Some((error, true));
                return;
            }
        };
        let _ = session.send(serde_json::json!({"cmd": "ping", "id": 0}));
        self.session = Some(session);
        self.device = Some(DeviceDoc::new(path, size));
        self.device_ready = false;
        self.device_scroll = Some(0);
        self.notice = Some((
            "Waiting for pkexec authorization… / 正在等待授权…".into(),
            false,
        ));
        self.request_device_pages(0, DEVICE_PAGE_SIZE.min(size));
    }

    fn request_device_pages(&mut self, start: u64, end: u64) {
        let Some(device) = &mut self.device else {
            return;
        };
        let requests = device.request_pages(start, end);
        if requests.is_empty() {
            return;
        }
        let path = device.path.to_string_lossy().to_string();
        for (offset, length) in requests {
            let Some(session) = &mut self.session else {
                return;
            };
            if let Err(error) = session.send(serde_json::json!({
                "cmd": "read",
                "id": offset,
                "path": path,
                "offset": offset,
                "length": length,
            })) {
                self.notice = Some((error, true));
                if let Some(device) = &mut self.device {
                    device.clear_pending();
                }
                return;
            }
        }
    }

    fn device_toolbar(&mut self, ui: &mut Ui, palette: &Palette, lang: Lang) {
        let zh = lang == Lang::Zh;
        let Some(device) = &self.device else { return };
        let name = device
            .path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| device.path.display().to_string());
        ui.horizontal_wrapped(|ui| {
            strong(ui, &name, 16.0, palette.on_surface);
            badge(
                ui,
                palette,
                &crate::model::format_bytes(device.size),
                palette.on_secondary_container,
                palette.secondary_container,
            );
            badge(
                ui,
                palette,
                if zh {
                    "原始磁盘 · 只读"
                } else {
                    "raw disk · read-only"
                },
                palette.on_error_container,
                palette.error_container,
            );
            badge(
                ui,
                palette,
                if self.device_ready {
                    if zh {
                        "已授权"
                    } else {
                        "authorized"
                    }
                } else if zh {
                    "等待授权"
                } else {
                    "authorizing"
                },
                palette.on_primary_container,
                palette.primary_container,
            );
        });
        label(
            ui,
            device.path.display().to_string(),
            10.0,
            palette.on_surface_variant,
        );
        gap(ui, 4.0);
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                palette,
                if zh { "跳转" } else { "Goto" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                self.goto_text.clear();
                self.modal = HexModal::Goto;
            }
            if button(
                ui,
                palette,
                if zh { "刷新当前页" } else { "Reload page" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                action = Some("reload");
            }
            if button(
                ui,
                palette,
                if zh { "复制选区" } else { "Copy selection" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                action = Some("copy");
            }
            if button(
                ui,
                palette,
                if zh {
                    "打开其他磁盘/文件"
                } else {
                    "Open another disk/file"
                },
                ButtonKind::Tonal,
                true,
            )
            .clicked()
            {
                action = Some("open");
            }
            if button(
                ui,
                palette,
                if zh { "关闭" } else { "Close" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                action = Some("close");
            }
        });
        match action {
            Some("reload") => {
                if let Some(device) = &self.device {
                    let start = device.cursor.saturating_sub(DEVICE_PAGE_SIZE);
                    self.request_device_pages(start, device.cursor + DEVICE_PAGE_SIZE);
                }
            }
            Some("copy") => {
                if let Some(device) = &self.device {
                    let (start, end) = device
                        .selection()
                        .unwrap_or((device.cursor, (device.cursor + 1).min(device.size)));
                    let len = (end - start).min(64 * 1024);
                    if let Some(bytes) = device.loaded_range(start, len) {
                        ui.ctx().copy_text(
                            bytes
                                .iter()
                                .map(|byte| format!("{byte:02X}"))
                                .collect::<String>(),
                        );
                        self.notice = Some((
                            format!("{} {} B", if zh { "已复制" } else { "Copied" }, bytes.len()),
                            false,
                        ));
                    } else {
                        self.notice = Some((
                            if zh {
                                "选区尚未完全加载".into()
                            } else {
                                "Selection is not fully loaded".to_string()
                            },
                            true,
                        ));
                    }
                }
            }
            Some("open") => {
                self.device = None;
                self.session = None;
                self.device_ready = false;
            }
            Some("retry") => {
                if let Some(device) = &self.device {
                    let path = device.path.clone();
                    let size = device.size;
                    self.open_device(path, size);
                }
            }
            Some("close") => {
                self.device = None;
                self.session = None;
                self.device_ready = false;
            }
            _ => {}
        }
    }

    fn device_view(&mut self, ui: &mut Ui, palette: &Palette) {
        let Some(device) = &self.device else { return };
        let rows = device.size.div_ceil(BYTES_PER_ROW as u64).max(1);
        self.column_header(ui, palette);
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("device-hex-scroll")
            .auto_shrink([false, false]);
        if let Some(row) = self.device_scroll.take() {
            scroll = scroll.vertical_scroll_offset((row as f32 * ROW_HEIGHT).max(0.0));
        }
        let mut clicked: Option<(u64, bool)> = None;
        let mut dragged: Option<u64> = None;
        let mut visible_start = u64::MAX;
        let mut visible_end = 0u64;
        scroll.show_rows(ui, ROW_HEIGHT, rows as usize, |ui, row_range| {
            for row in row_range {
                let start = row as u64 * BYTES_PER_ROW as u64;
                visible_start = visible_start.min(start);
                visible_end = visible_end.max((start + BYTES_PER_ROW as u64).min(device.size));
                let width = ui.available_width().max(600.0);
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(width, ROW_HEIGHT), Sense::click_and_drag());
                self.paint_device_row(ui, rect, row as u64, palette);
                if response.clicked() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some((index, ascii)) = hit_test(rect, pos, row, self.show_unicode) {
                            clicked = Some((start + index as u64, ascii));
                        }
                    }
                }
                if response.drag_started() || response.dragged() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some((index, _)) = hit_test(rect, pos, row, self.show_unicode) {
                            dragged = Some(start + index as u64);
                        }
                    }
                }
            }
        });
        if visible_end > visible_start {
            self.request_device_pages(visible_start, visible_end);
        }
        if let Some((offset, _ascii)) = clicked {
            if let Some(device) = &mut self.device {
                let extend = ui.input(|i| i.modifiers.shift);
                device.set_cursor(offset, extend);
            }
        }
        if let Some(offset) = dragged {
            if let Some(device) = &mut self.device {
                if device.anchor.is_none() {
                    device.anchor = Some(device.cursor);
                }
                device.set_cursor(offset, true);
            }
        }
    }

    fn paint_device_row(&self, ui: &mut Ui, rect: egui::Rect, row: u64, palette: &Palette) {
        let Some(device) = &self.device else { return };
        let start = row * BYTES_PER_ROW as u64;
        if start >= device.size {
            return;
        }
        let end = (start + BYTES_PER_ROW as u64).min(device.size);
        let selection = device.selection();
        let painter = ui.painter();
        if row % 2 == 1 {
            painter.rect_filled(rect, 2.0, palette.surface_container_low);
        }
        let mono = FontId::monospace(12.0);
        painter.text(
            egui::Pos2::new(rect.left() + 4.0, rect.top() + 4.0),
            Align2::LEFT_TOP,
            format!("{start:08X}"),
            mono.clone(),
            palette.on_surface_variant,
        );
        let hex_x = rect.left() + GUTTER;
        let ascii_x = hex_x + HEX_CELL * BYTES_PER_ROW as f32 + 14.0;
        for offset in start..end {
            let column = (offset - start) as usize;
            let extra = if column >= 8 { 8.0 } else { 0.0 };
            let cell_x = hex_x + column as f32 * HEX_CELL + extra;
            let byte_rect = egui::Rect::from_min_size(
                egui::pos2(cell_x, rect.top() + 2.0),
                Vec2::new(HEX_CELL, ROW_HEIGHT - 4.0),
            );
            let selected = selection
                .map(|(a, b)| offset >= a && offset < b)
                .unwrap_or(false);
            if selected {
                painter.rect_filled(byte_rect, 5.0, alpha(palette.primary, 70));
            }
            if offset == device.cursor {
                painter.rect_stroke(
                    byte_rect,
                    5.0,
                    Stroke::new(1.0, palette.primary),
                    StrokeKind::Inside,
                );
            }
            let byte = device.byte_at(offset);
            let text = byte
                .map(|value| format!("{value:02X}"))
                .unwrap_or_else(|| "??".into());
            painter.text(
                egui::pos2(cell_x + 1.0, rect.top() + 4.0),
                Align2::LEFT_TOP,
                text,
                mono.clone(),
                if byte.is_some() {
                    palette.on_surface
                } else {
                    palette.outline
                },
            );
            let ch = match byte {
                Some(value) if (0x20..=0x7E).contains(&value) => value as char,
                Some(_) => '.',
                None => ' ',
            };
            let ascii_rect = egui::Rect::from_min_size(
                egui::pos2(ascii_x + column as f32 * ASCII_CELL, rect.top() + 2.0),
                Vec2::new(ASCII_CELL, ROW_HEIGHT - 4.0),
            );
            if selected {
                painter.rect_filled(ascii_rect, 5.0, alpha(palette.tertiary, 70));
            }
            painter.text(
                egui::pos2(ascii_rect.left(), rect.top() + 4.0),
                Align2::LEFT_TOP,
                ch.to_string(),
                mono.clone(),
                palette.on_surface_variant,
            );
        }
        if self.show_unicode {
            let unicode_x = ascii_x + ASCII_CELL * BYTES_PER_ROW as f32 + 12.0;
            let mut text = String::new();
            let mut offset = start;
            while offset + 1 < end {
                if let (Some(lo), Some(hi)) = (device.byte_at(offset), device.byte_at(offset + 1)) {
                    let unit = u16::from_le_bytes([lo, hi]);
                    text.push(match char::from_u32(unit as u32) {
                        Some(ch) if !ch.is_control() => ch,
                        _ => '.',
                    });
                } else {
                    text.push('.');
                }
                offset += 2;
            }
            painter.text(
                egui::pos2(unicode_x, rect.top() + 4.0),
                Align2::LEFT_TOP,
                text,
                mono,
                palette.on_surface_variant,
            );
        }
    }

    fn device_inspector(&mut self, ui: &mut Ui, palette: &Palette, lang: Lang) {
        let zh = lang == Lang::Zh;
        let Some(device) = &self.device else { return };
        let mut reload = false;
        Frame::new()
            .fill(palette.surface_container_low)
            .corner_radius(16)
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                strong(
                    ui,
                    if zh {
                        "磁盘检查器"
                    } else {
                        "Disk inspector"
                    },
                    14.0,
                    palette.on_surface,
                );
                gap(ui, 6.0);
                label(
                    ui,
                    format!("Offset 0x{:X} ({})", device.cursor, device.cursor),
                    11.0,
                    palette.on_surface_variant,
                );
                if let Some((a, b)) = device.selection() {
                    label(
                        ui,
                        format!(
                            "{} {} B (0x{:X}..0x{:X})",
                            if zh { "选区" } else { "Selection" },
                            b - a,
                            a,
                            b - 1
                        ),
                        11.0,
                        palette.primary,
                    );
                }
                label(
                    ui,
                    format!(
                        "{} {}/{}",
                        if zh { "已加载页" } else { "Pages loaded" },
                        device.loaded_pages(),
                        device.size.div_ceil(DEVICE_PAGE_SIZE)
                    ),
                    10.0,
                    palette.on_surface_variant,
                );
                gap(ui, 6.0);
                let loaded = device.loaded_range(device.cursor, 32);
                match loaded {
                    Some(bytes) if !bytes.is_empty() => {
                        let take = |n: usize| bytes.get(..n).unwrap_or(&bytes);
                        egui::Grid::new("device-inspector")
                            .num_columns(2)
                            .spacing([12.0, 3.0])
                            .show(ui, |ui| {
                                for (key, value) in [
                                    (
                                        "u8",
                                        take(1).first().map(|b| b.to_string()).unwrap_or_default(),
                                    ),
                                    (
                                        "u16 LE",
                                        take(2)
                                            .try_into()
                                            .map(u16::from_le_bytes)
                                            .map(|v| v.to_string())
                                            .unwrap_or_default(),
                                    ),
                                    (
                                        "u32 LE",
                                        take(4)
                                            .try_into()
                                            .map(u32::from_le_bytes)
                                            .map(|v| v.to_string())
                                            .unwrap_or_default(),
                                    ),
                                    (
                                        "u64 LE",
                                        take(8)
                                            .try_into()
                                            .map(u64::from_le_bytes)
                                            .map(|v| v.to_string())
                                            .unwrap_or_default(),
                                    ),
                                    (
                                        "f32",
                                        take(4)
                                            .try_into()
                                            .map(f32::from_le_bytes)
                                            .map(|v| format!("{v:.6e}"))
                                            .unwrap_or_default(),
                                    ),
                                ] {
                                    label(ui, key, 10.0, palette.on_surface_variant);
                                    ui.label(
                                        egui::RichText::new(value)
                                            .font(FontId::monospace(11.0))
                                            .color(palette.on_surface),
                                    );
                                    ui.end_row();
                                }
                            });
                        divider(ui, palette);
                        label(
                            ui,
                            format!(
                                "ASCII: {}",
                                String::from_utf8_lossy(&bytes[..bytes.len().min(32)])
                                    .replace(['\n', '\r'], ".")
                            ),
                            10.0,
                            palette.on_surface_variant,
                        );
                    }
                    _ => {
                        label(
                            ui,
                            if zh {
                                "正在读取当前页…"
                            } else {
                                "Loading the current page…"
                            },
                            11.0,
                            palette.warning,
                        );
                    }
                }
                gap(ui, 6.0);
                ui.horizontal(|ui| {
                    if button(
                        ui,
                        palette,
                        if zh { "复制 Hex" } else { "Copy hex" },
                        ButtonKind::Text,
                        true,
                    )
                    .clicked()
                    {
                        if let Some(bytes) = device.loaded_range(device.cursor, 32) {
                            ui.ctx().copy_text(
                                bytes.iter().map(|b| format!("{b:02X}")).collect::<String>(),
                            );
                        }
                    }
                    if button(
                        ui,
                        palette,
                        if zh { "刷新" } else { "Reload" },
                        ButtonKind::Text,
                        true,
                    )
                    .clicked()
                    {
                        reload = true;
                    }
                });
                gap(ui, 6.0);
                divider(ui, palette);
                muted(
                    ui,
                    if zh {
                        "原始磁盘为只读；编辑请先备份为 .img 后打开。"
                    } else {
                        "Raw disks are read-only here; back up to .img to edit."
                    },
                    palette,
                );
            });
        if reload {
            if let Some(device) = &self.device {
                let cursor = device.cursor;
                self.request_device_pages(cursor, cursor + DEVICE_PAGE_SIZE);
            }
        }
    }

    fn handle_device_keys(&mut self, ctx: &egui::Context) {
        if self.modal != HexModal::None || ctx.egui_wants_keyboard_input() {
            return;
        }
        let Some(device) = &mut self.device else {
            return;
        };
        let ctrl = ctx.input(|i| i.modifiers.command);
        let shift = ctx.input(|i| i.modifiers.shift);
        if ctrl && ctx.input(|i| i.key_pressed(Key::G)) {
            self.modal = HexModal::Goto;
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::A)) {
            device.select_all();
            return;
        }
        if ctrl && ctx.input(|i| i.key_pressed(Key::C)) {
            let (start, end) = device
                .selection()
                .unwrap_or((device.cursor, device.cursor + 1));
            if let Some(bytes) = device.loaded_range(start, (end - start).min(64 * 1024)) {
                ctx.copy_text(bytes.iter().map(|b| format!("{b:02X}")).collect::<String>());
            }
            return;
        }
        for (key, delta) in [
            (Key::ArrowLeft, -1i64),
            (Key::ArrowRight, 1),
            (Key::ArrowUp, -(BYTES_PER_ROW as i64)),
            (Key::ArrowDown, BYTES_PER_ROW as i64),
            (Key::PageUp, -(BYTES_PER_ROW as i64) * 30),
            (Key::PageDown, BYTES_PER_ROW as i64 * 30),
        ] {
            if ctx.input(|i| i.key_pressed(key)) {
                device.move_cursor(delta, shift);
            }
        }
    }

    fn open_screen(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        lang: Lang,
        settings: &mut Settings,
        disks: &[Disk],
    ) {
        let zh = lang == Lang::Zh;
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::hover());
            super::icons::paint_centered(
                ui.painter(),
                rect.center(),
                42.0,
                Icon::Hex,
                palette.primary,
            );
            ui.add_space(8.0);
            display(
                ui,
                if zh {
                    "十六进制编辑器"
                } else {
                    "Hex editor"
                },
                24.0,
                palette.on_surface,
            );
            label(
                ui,
                if zh {
                    "Hex / ASCII / UTF-16 视图 · 编辑 · XOR/ADD/移位/转码 · 校验和"
                } else {
                    "Hex / ASCII / UTF-16 views · editing · XOR/ADD/shift/transcode · checksums"
                },
                12.0,
                palette.on_surface_variant,
            );
            ui.add_space(18.0);
        });
        let mut open = false;
        let mut recover = false;
        let mut open_disk: Option<(PathBuf, u64)> = None;
        card(ui, palette, |ui| {
            let hint = if zh {
                "文件路径（例如 /home/me/sample.bin）"
            } else {
                "File path (e.g. /home/me/sample.bin)"
            };
            field(ui, palette, hint, &mut self.open_path, "/path/to/file.bin");
            gap(ui, 8.0);
            ui.horizontal(|ui| {
                if button_with_icon(
                    ui,
                    palette,
                    if zh { "打开" } else { "Open" },
                    Some(Icon::Search),
                    ButtonKind::Filled,
                    !self.open_path.trim().is_empty(),
                )
                .clicked()
                {
                    open = true;
                }
                if button_with_icon(
                    ui,
                    palette,
                    if zh {
                        "恢复 / 解密"
                    } else {
                        "Recover / decrypt"
                    },
                    Some(Icon::Lock),
                    ButtonKind::Tonal,
                    !self.open_path.trim().is_empty(),
                )
                .clicked()
                {
                    recover = true;
                }
                if button(
                    ui,
                    palette,
                    if zh { "浏览…" } else { "Browse…" },
                    ButtonKind::Text,
                    true,
                )
                .clicked()
                {
                    self.open_browser();
                }
                if button(
                    ui,
                    palette,
                    if zh { "粘贴" } else { "Paste" },
                    ButtonKind::Text,
                    true,
                )
                .clicked()
                {
                    self.paste_path(ui.ctx());
                }
                if !settings.recent_files.is_empty()
                    && button(
                        ui,
                        palette,
                        if zh { "最近文件" } else { "Recent" },
                        ButtonKind::Text,
                        true,
                    )
                    .clicked()
                {
                    self.modal = HexModal::Open;
                }
            });
            gap(ui, 8.0);
            muted(
                ui,
                if zh {
                    "普通文件可直接编辑；「恢复 / 解密」在同一界面中处理可疑文件；下方磁盘只读。"
                } else {
                    "Regular files are editable; local disks below open raw sectors read-only."
                },
                palette,
            );
        });
        gap(ui, 10.0);
        if !settings.recent_files.is_empty() {
            card(ui, palette, |ui| {
                strong(
                    ui,
                    if zh { "最近打开" } else { "Recent files" },
                    14.0,
                    palette.on_surface,
                );
                gap(ui, 6.0);
                let mut picked = None;
                for path in settings.recent_files.clone() {
                    if button(ui, palette, &path, ButtonKind::Text, true).clicked() {
                        picked = Some(path);
                    }
                }
                if let Some(path) = picked {
                    self.open_path = path;
                    open = true;
                }
            });
        }
        if !disks.is_empty() {
            gap(ui, 12.0);
            section_header(
                ui,
                palette,
                if zh {
                    "本地磁盘（原始设备）"
                } else {
                    "Local disks (raw devices)"
                },
                if zh {
                    "点击只读打开；首次会弹出 pkexec 授权。未加载的扇区显示 ??。"
                } else {
                    "Open read-only; the first read asks for pkexec authorization. Unloaded sectors show ??."
                },
            );
            gap(ui, 8.0);
            for disk in disks {
                card(ui, palette, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        strong(ui, &disk.model, 14.0, palette.on_surface);
                        badge(
                            ui,
                            palette,
                            &disk.table_kind.to_uppercase(),
                            palette.on_secondary_container,
                            palette.secondary_container,
                        );
                        if disk.mounted() {
                            badge(
                                ui,
                                palette,
                                if zh { "已挂载" } else { "mounted" },
                                palette.on_error_container,
                                palette.error_container,
                            );
                        }
                    });
                    label(
                        ui,
                        format!(
                            "{} · {} · {} · {}",
                            disk.path,
                            crate::model::format_bytes(disk.size),
                            disk.transport,
                            if disk.rotational { "HDD" } else { "SSD" }
                        ),
                        11.0,
                        palette.on_surface_variant,
                    );
                    gap(ui, 6.0);
                    if button_with_icon(
                        ui,
                        palette,
                        if zh {
                            "只读打开整盘"
                        } else {
                            "Open whole disk (RO)"
                        },
                        Some(Icon::Hex),
                        ButtonKind::Tonal,
                        disk.size > 0,
                    )
                    .clicked()
                    {
                        open_disk = Some((PathBuf::from(&disk.path), disk.size));
                    }
                    if !disk.partitions.is_empty() {
                        gap(ui, 4.0);
                        egui::Grid::new(format!("hex-partitions-{}", disk.name))
                            .num_columns(4)
                            .spacing([12.0, 3.0])
                            .show(ui, |ui| {
                                for partition in &disk.partitions {
                                    label(ui, &partition.path, 10.0, palette.on_surface);
                                    label(
                                        ui,
                                        if partition.fstype.is_empty() {
                                            if zh {
                                                "未格式化"
                                            } else {
                                                "unformatted"
                                            }
                                        } else {
                                            &partition.fstype
                                        },
                                        10.0,
                                        palette.on_surface_variant,
                                    );
                                    label(
                                        ui,
                                        crate::model::format_bytes(partition.size),
                                        10.0,
                                        palette.on_surface_variant,
                                    );
                                    if button(
                                        ui,
                                        palette,
                                        if zh { "打开" } else { "Open" },
                                        ButtonKind::Text,
                                        partition.size > 0,
                                    )
                                    .clicked()
                                    {
                                        open_disk =
                                            Some((PathBuf::from(&partition.path), partition.size));
                                    }
                                    ui.end_row();
                                }
                            });
                    }
                });
                gap(ui, 8.0);
            }
        }
        if recover {
            self.open_recovery_file(&self.open_path.clone(), settings);
        } else if open {
            self.open_file(&self.open_path.clone(), settings);
        }
        if let Some((path, size)) = open_disk {
            self.open_device(path, size);
        }
    }

    fn open_file(&mut self, path: &str, settings: &mut Settings) {
        if self.doc.as_ref().map(|doc| doc.dirty).unwrap_or(false) {
            self.notice = Some((
                "Save or discard the current edits before opening another file / 请先保存当前修改"
                    .into(),
                true,
            ));
            return;
        }
        match HexDoc::open(path) {
            Ok(doc) => {
                self.show_unicode = settings.hex_unicode;
                self.insert_mode = settings.hex_insert;
                self.recovery = false;
                self.recovery_source = None;
                self.doc = Some(doc);
                self.notice = Some((
                    match self.doc.as_ref() {
                        Some(doc) => format!(
                            "{} · {}",
                            doc.path.display(),
                            crate::model::format_bytes(doc.len() as u64)
                        ),
                        None => String::new(),
                    },
                    false,
                ));
                settings.remember(path);
                settings.save();
                self.scroll_row = Some(0);
            }
            Err(error) => self.notice = Some((error, true)),
        }
    }

    fn open_recovery_file(&mut self, path: &str, settings: &mut Settings) {
        if self.doc.as_ref().map(|doc| doc.dirty).unwrap_or(false) {
            self.notice = Some((
                "Save or discard the current edits first / 请先保存当前修改".into(),
                true,
            ));
            return;
        }
        match HexDoc::open(path) {
            Ok(doc) => {
                let source = doc.path.clone();
                self.show_unicode = settings.hex_unicode;
                self.insert_mode = settings.hex_insert;
                self.doc = Some(doc);
                self.recovery = true;
                self.recovery_source = Some(source.clone());
                self.save_path = format!("{}.recovered", source.display());
                self.notice = Some((
                    "Recovery mode: edits stay in memory; use Save recovered file / 恢复模式：修改仅在内存中，请另存"
                        .into(),
                    false,
                ));
                settings.remember(path);
                settings.save();
                self.scroll_row = Some(0);
                self.checks = None;
            }
            Err(error) => self.notice = Some((error, true)),
        }
    }

    fn recovery_toolbar(&mut self, ui: &mut Ui, palette: &Palette, lang: Lang) {
        let zh = lang == Lang::Zh;
        let Some(doc) = &self.doc else { return };
        let name = doc
            .path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| doc.path.display().to_string());
        ui.horizontal_wrapped(|ui| {
            strong(ui, &name, 16.0, palette.on_surface);
            badge(
                ui,
                palette,
                &crate::model::format_bytes(doc.len() as u64),
                palette.on_secondary_container,
                palette.secondary_container,
            );
            badge(
                ui,
                palette,
                if zh { "恢复 / 解密" } else { "recovery" },
                palette.on_tertiary_container,
                palette.tertiary_container,
            );
            if doc.dirty {
                badge(
                    ui,
                    palette,
                    if zh {
                        "未保存结果"
                    } else {
                        "unsaved result"
                    },
                    palette.on_error_container,
                    palette.error_container,
                );
            }
        });
        if let Some(source) = &self.recovery_source {
            label(
                ui,
                format!(
                    "{} {}",
                    if zh {
                        "源文件（不会被覆盖）"
                    } else {
                        "source (never overwritten)"
                    },
                    source.display()
                ),
                10.0,
                palette.on_surface_variant,
            );
        }
        gap(ui, 4.0);
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            if button(
                ui,
                palette,
                if zh { "跳转" } else { "Goto" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                self.goto_text.clear();
                self.modal = HexModal::Goto;
            }
            if button(
                ui,
                palette,
                if zh { "查找" } else { "Find" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                self.modal = HexModal::Find;
            }
            if button(
                ui,
                palette,
                if zh {
                    "变换 / 解密"
                } else {
                    "Transform / decrypt"
                },
                ButtonKind::Filled,
                true,
            )
            .clicked()
            {
                self.modal = HexModal::Transform;
            }
            if button(
                ui,
                palette,
                if zh { "转码" } else { "Convert" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                self.modal = HexModal::Convert;
            }
            if button(ui, palette, "XOR 分析", ButtonKind::Text, true).clicked() {
                self.brute_results.clear();
                self.modal = HexModal::Brute;
            }
            if button(
                ui,
                palette,
                if zh { "撤销" } else { "Undo" },
                ButtonKind::Text,
                !doc.undo_is_empty(),
            )
            .clicked()
            {
                action = Some("undo");
            }
            if button(
                ui,
                palette,
                if zh { "重做" } else { "Redo" },
                ButtonKind::Text,
                !doc.redo_is_empty(),
            )
            .clicked()
            {
                action = Some("redo");
            }
            if button(
                ui,
                palette,
                if zh {
                    "保存恢复结果"
                } else {
                    "Save recovered file"
                },
                ButtonKind::Tonal,
                true,
            )
            .clicked()
            {
                action = Some("saveas");
            }
            if button(
                ui,
                palette,
                if zh {
                    "打开其他文件"
                } else {
                    "Open another file"
                },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                action = Some("open");
            }
            if button(
                ui,
                palette,
                if zh { "关闭" } else { "Close" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                action = Some("close");
            }
        });
        match action {
            Some("undo") => {
                if let Some(doc) = &mut self.doc {
                    doc.undo();
                }
                self.checks = None;
            }
            Some("redo") => {
                if let Some(doc) = &mut self.doc {
                    doc.redo();
                }
                self.checks = None;
            }
            Some("saveas") => {
                if self.save_path.trim().is_empty() {
                    if let Some(source) = &self.recovery_source {
                        self.save_path = format!("{}.recovered", source.display());
                    }
                }
                self.modal = HexModal::SaveAs;
            }
            Some("open") => {
                if self.doc.as_ref().map(|doc| doc.dirty).unwrap_or(false) {
                    self.notice = Some((
                        "Save the recovered result first / 请先保存恢复结果".into(),
                        true,
                    ));
                } else {
                    self.doc = None;
                    self.recovery = false;
                    self.recovery_source = None;
                    self.notice = None;
                }
            }
            Some("close") => {
                if self.doc.as_ref().map(|doc| doc.dirty).unwrap_or(false) {
                    self.notice = Some((
                        "Save the recovered result first / 请先保存恢复结果".into(),
                        true,
                    ));
                } else {
                    self.doc = None;
                    self.recovery = false;
                    self.recovery_source = None;
                    self.notice = None;
                }
            }
            _ => {}
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, palette: &Palette, lang: Lang) {
        let zh = lang == Lang::Zh;
        let Some(doc) = &self.doc else { return };
        let name = doc
            .path
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| doc.path.display().to_string());
        ui.horizontal_wrapped(|ui| {
            strong(ui, &name, 16.0, palette.on_surface);
            badge(
                ui,
                palette,
                &crate::model::format_bytes(doc.len() as u64),
                palette.on_secondary_container,
                palette.secondary_container,
            );
            if doc.dirty {
                badge(
                    ui,
                    palette,
                    if zh { "已修改" } else { "modified" },
                    palette.on_error_container,
                    palette.error_container,
                );
            }
        });
        gap(ui, 4.0);
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            if button_with_icon(
                ui,
                palette,
                if zh { "打开" } else { "Open" },
                Some(Icon::Search),
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                action = Some("open");
            }
            if button(
                ui,
                palette,
                if zh { "浏览…" } else { "Browse…" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                action = Some("browser");
            }
            if button(
                ui,
                palette,
                if zh { "磁盘" } else { "Disks" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                action = Some("disks");
            }
            if button(
                ui,
                palette,
                if zh { "恢复 / 解密" } else { "Recover" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                action = Some("recovery");
            }
            if button_with_icon(
                ui,
                palette,
                if zh { "保存" } else { "Save" },
                Some(Icon::Check),
                ButtonKind::Tonal,
                doc.dirty,
            )
            .clicked()
            {
                action = Some("save");
            }
            if button(
                ui,
                palette,
                if zh { "另存为" } else { "Save as" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                action = Some("saveas");
            }
            if button(ui, palette, "Undo", ButtonKind::Text, !doc.undo_is_empty()).clicked() {
                action = Some("undo");
            }
            if button(ui, palette, "Redo", ButtonKind::Text, !doc.redo_is_empty()).clicked() {
                action = Some("redo");
            }
            soft_separator(ui, palette);
            if button(
                ui,
                palette,
                if zh { "跳转" } else { "Goto" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                self.goto_text.clear();
                self.modal = HexModal::Goto;
            }
            if button(
                ui,
                palette,
                if zh { "查找" } else { "Find" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                self.modal = HexModal::Find;
            }
            if button(
                ui,
                palette,
                if zh { "变换/解密" } else { "Transform" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                self.modal = HexModal::Transform;
            }
            if button(
                ui,
                palette,
                if zh { "转码" } else { "Convert" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                self.modal = HexModal::Convert;
            }
            if button(ui, palette, "XOR 分析", ButtonKind::Text, true).clicked() {
                self.brute_results.clear();
                self.modal = HexModal::Brute;
            }
            soft_separator(ui, palette);
            if chip(ui, palette, "Hex", doc.mode == EditMode::Hex).clicked() {
                action = Some("hexmode");
            }
            if chip(ui, palette, "ASCII", doc.mode == EditMode::Ascii).clicked() {
                action = Some("asciimode");
            }
            let mut unicode = self.show_unicode;
            if chip(ui, palette, "UTF-16", unicode).clicked() {
                unicode = !unicode;
                self.show_unicode = unicode;
            }
            let mut insert = self.insert_mode;
            if chip(ui, palette, if zh { "插入" } else { "Insert" }, insert).clicked() {
                insert = !insert;
                self.insert_mode = insert;
            }
            if button(
                ui,
                palette,
                if zh { "关闭" } else { "Close" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                action = Some("close");
            }
        });
        match action {
            Some("open") => self.modal = HexModal::Open,
            Some("browser") => self.open_browser(),
            Some("disks") => {
                if self.doc.as_ref().map(|doc| doc.dirty).unwrap_or(false) {
                    self.notice = Some((
                        "Save or discard the current edits before switching / 请先保存当前修改"
                            .into(),
                        true,
                    ));
                } else {
                    self.doc = None;
                    self.notice = None;
                }
            }
            Some("recovery") => {
                if self.doc.as_ref().map(|doc| doc.dirty).unwrap_or(false) {
                    self.notice = Some((
                        "Save or discard the current edits before recovery mode / 请先保存当前修改"
                            .into(),
                        true,
                    ));
                } else if let Some(doc) = &self.doc {
                    self.recovery = true;
                    self.recovery_source = Some(doc.path.clone());
                    self.save_path = format!("{}.recovered", doc.path.display());
                    self.notice = Some((
                        "Recovery mode: edits stay in memory; use Save recovered file / 恢复模式：修改仅在内存中，请另存"
                            .into(),
                        false,
                    ));
                }
            }
            Some("save") => self.save(),
            Some("saveas") => {
                self.save_path = self
                    .doc
                    .as_ref()
                    .map(|doc| doc.path.display().to_string())
                    .unwrap_or_default();
                self.modal = HexModal::SaveAs;
            }
            Some("undo") => {
                if let Some(doc) = &mut self.doc {
                    doc.undo();
                }
                self.checks = None;
            }
            Some("redo") => {
                if let Some(doc) = &mut self.doc {
                    doc.redo();
                }
                self.checks = None;
            }
            Some("hexmode") => {
                if let Some(doc) = &mut self.doc {
                    doc.mode = EditMode::Hex;
                    doc.nibble = None;
                }
            }
            Some("asciimode") => {
                if let Some(doc) = &mut self.doc {
                    doc.mode = EditMode::Ascii;
                    doc.nibble = None;
                }
            }
            Some("close") => {
                if self.doc.as_ref().map(|doc| doc.dirty).unwrap_or(false) {
                    self.notice = Some((
                        "Save or discard the current edits before closing / 请先保存当前修改"
                            .into(),
                        true,
                    ));
                } else {
                    self.doc = None;
                    self.notice = None;
                }
            }
            _ => {}
        }
    }

    fn save(&mut self) {
        let Some(doc) = &mut self.doc else { return };
        match doc.save() {
            Ok(()) => {
                self.notice = Some((format!("Saved {}", doc.path.display()), false));
            }
            Err(error) => self.notice = Some((error, true)),
        }
    }

    fn hex_view(&mut self, ui: &mut Ui, palette: &Palette) {
        let Some(doc) = &self.doc else { return };
        let rows = doc.len().div_ceil(BYTES_PER_ROW).max(1);
        self.column_header(ui, palette);
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("hex-scroll")
            .auto_shrink([false, false]);
        if let Some(row) = self.scroll_row.take() {
            scroll = scroll.vertical_scroll_offset((row as f32 * ROW_HEIGHT).max(0.0));
        }
        let mut clicked: Option<(usize, bool)> = None;
        let mut dragged: Option<usize> = None;
        scroll.show_rows(ui, ROW_HEIGHT, rows, |ui, row_range| {
            for row in row_range {
                let width = ui.available_width().max(600.0);
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(width, ROW_HEIGHT), Sense::click_and_drag());
                self.paint_row(ui, rect, row, palette);
                if response.clicked() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some(hit) = hit_test(rect, pos, row, self.show_unicode) {
                            clicked = Some(hit);
                        }
                    }
                }
                if response.drag_started() || response.dragged() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        if let Some((index, _)) = hit_test(rect, pos, row, self.show_unicode) {
                            dragged = Some(index);
                        }
                    }
                }
            }
        });
        if let Some((index, ascii)) = clicked {
            if let Some(doc) = &mut self.doc {
                let extend = ui.input(|i| i.modifiers.shift);
                doc.set_cursor(index, extend);
                doc.mode = if ascii {
                    EditMode::Ascii
                } else {
                    EditMode::Hex
                };
            }
            self.checks = None;
        }
        if let Some(index) = dragged {
            if let Some(doc) = &mut self.doc {
                if doc.anchor.is_none() {
                    let current = doc.cursor;
                    doc.anchor = Some(current);
                }
                doc.set_cursor(index, true);
            }
        }
    }

    fn column_header(&self, ui: &mut Ui, palette: &Palette) {
        let width = ui.available_width().max(600.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
        let painter = ui.painter();
        let font = FontId::monospace(10.0);
        painter.text(
            egui::pos2(rect.left() + 4.0, rect.top() + 2.0),
            Align2::LEFT_TOP,
            "OFFSET",
            font.clone(),
            palette.on_surface_variant,
        );
        for column in 0..BYTES_PER_ROW {
            let extra = if column >= 8 { 8.0 } else { 0.0 };
            painter.text(
                egui::pos2(
                    rect.left() + GUTTER + column as f32 * HEX_CELL + extra,
                    rect.top() + 2.0,
                ),
                Align2::LEFT_TOP,
                format!("{column:02X}"),
                font.clone(),
                palette.on_surface_variant,
            );
        }
        let ascii_x = rect.left() + GUTTER + HEX_CELL * BYTES_PER_ROW as f32 + 14.0;
        painter.text(
            egui::pos2(ascii_x, rect.top() + 2.0),
            Align2::LEFT_TOP,
            "ASCII",
            font.clone(),
            palette.on_surface_variant,
        );
        if self.show_unicode {
            let unicode_x = ascii_x + ASCII_CELL * BYTES_PER_ROW as f32 + 12.0;
            painter.text(
                egui::pos2(unicode_x, rect.top() + 2.0),
                Align2::LEFT_TOP,
                "UTF-16LE",
                font,
                palette.on_surface_variant,
            );
        }
    }

    fn paint_row(&self, ui: &mut Ui, rect: egui::Rect, row: usize, palette: &Palette) {
        let Some(doc) = &self.doc else { return };
        let start = row * BYTES_PER_ROW;
        if start >= doc.data.len() {
            return;
        }
        let end = (start + BYTES_PER_ROW).min(doc.data.len());
        let selection = doc.selection();
        let painter = ui.painter();
        if row % 2 == 1 {
            painter.rect_filled(rect, 2.0, palette.surface_container_low);
        }
        let mono = FontId::monospace(12.0);
        painter.text(
            egui::Pos2::new(rect.left() + 4.0, rect.top() + 4.0),
            Align2::LEFT_TOP,
            format!("{start:08X}"),
            mono.clone(),
            palette.on_surface_variant,
        );
        let hex_x = rect.left() + GUTTER;
        let ascii_x = hex_x + HEX_CELL * BYTES_PER_ROW as f32 + 14.0;
        let unicode_x = ascii_x + ASCII_CELL * BYTES_PER_ROW as f32 + 12.0;

        for index in start..end {
            let column = index - start;
            let extra = if column >= 8 { 8.0 } else { 0.0 };
            let cell_x = hex_x + column as f32 * HEX_CELL + extra;
            let byte_rect = egui::Rect::from_min_size(
                egui::pos2(cell_x, rect.top() + 2.0),
                Vec2::new(HEX_CELL, ROW_HEIGHT - 4.0),
            );
            let selected = selection
                .map(|(a, b)| index >= a && index < b)
                .unwrap_or(false);
            if selected {
                painter.rect_filled(byte_rect, 5.0, alpha(palette.primary, 70));
            }
            if index == doc.cursor {
                painter.rect_stroke(
                    byte_rect,
                    5.0,
                    Stroke::new(1.0, palette.primary),
                    StrokeKind::Inside,
                );
            }
            let color = palette.on_surface;
            painter.text(
                egui::pos2(cell_x + 1.0, rect.top() + 4.0),
                Align2::LEFT_TOP,
                format!("{:02X}", doc.data[index]),
                mono.clone(),
                color,
            );
            let byte = doc.data[index];
            let ch = if (0x20..=0x7E).contains(&byte) {
                byte as char
            } else {
                '.'
            };
            let ascii_rect = egui::Rect::from_min_size(
                egui::pos2(ascii_x + column as f32 * ASCII_CELL, rect.top() + 2.0),
                Vec2::new(ASCII_CELL, ROW_HEIGHT - 4.0),
            );
            if selected {
                painter.rect_filled(ascii_rect, 5.0, alpha(palette.tertiary, 70));
            }
            painter.text(
                egui::pos2(ascii_rect.left(), rect.top() + 4.0),
                Align2::LEFT_TOP,
                ch.to_string(),
                mono.clone(),
                if selected {
                    palette.on_surface
                } else {
                    palette.on_surface_variant
                },
            );
        }

        if self.show_unicode {
            let mut text = String::new();
            let mut index = start;
            while index + 1 < end {
                let unit = u16::from_le_bytes([doc.data[index], doc.data[index + 1]]);
                if let Some(ch) = char::from_u32(unit as u32) {
                    text.push(if ch.is_control() { '.' } else { ch });
                } else {
                    text.push('.');
                }
                index += 2;
            }
            painter.text(
                egui::pos2(unicode_x, rect.top() + 4.0),
                Align2::LEFT_TOP,
                text,
                mono,
                palette.on_surface_variant,
            );
        }
    }

    fn inspector(&mut self, ui: &mut Ui, palette: &Palette, lang: Lang) {
        let Some(doc) = &self.doc else { return };
        let zh = lang == Lang::Zh;
        Frame::new()
            .fill(palette.surface_container_low)
            .corner_radius(16)
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                strong(
                    ui,
                    if zh { "数据检查器" } else { "Inspector" },
                    14.0,
                    palette.on_surface,
                );
                gap(ui, 6.0);
                label(
                    ui,
                    format!(
                        "{} 0x{:X} · {}",
                        if zh { "偏移" } else { "Offset" },
                        doc.cursor,
                        doc.cursor
                    ),
                    11.0,
                    palette.on_surface_variant,
                );
                if let Some((a, b)) = doc.selection() {
                    label(
                        ui,
                        format!(
                            "{} {} B  (0x{:X}..0x{:X})",
                            if zh { "选区" } else { "Selection" },
                            b - a,
                            a,
                            b - 1
                        ),
                        11.0,
                        palette.primary,
                    );
                }
                gap(ui, 6.0);
                let bytes = &doc.data[doc.cursor.min(doc.data.len().saturating_sub(1))..];
                let take = |n: usize| bytes.get(..n).unwrap_or(bytes);
                egui::Grid::new("hex-inspector")
                    .num_columns(2)
                    .spacing([12.0, 3.0])
                    .show(ui, |ui| {
                        let rows: Vec<(String, String)> = vec![
                            (
                                "u8".into(),
                                take(1).first().map(|b| b.to_string()).unwrap_or_default(),
                            ),
                            (
                                "i8".into(),
                                take(1)
                                    .first()
                                    .map(|b| (*b as i8).to_string())
                                    .unwrap_or_default(),
                            ),
                            (
                                "u16 LE".into(),
                                take(2)
                                    .try_into()
                                    .map(u16::from_le_bytes)
                                    .map(|v| v.to_string())
                                    .unwrap_or_default(),
                            ),
                            (
                                "u16 BE".into(),
                                take(2)
                                    .try_into()
                                    .map(u16::from_be_bytes)
                                    .map(|v| v.to_string())
                                    .unwrap_or_default(),
                            ),
                            (
                                "u32 LE".into(),
                                take(4)
                                    .try_into()
                                    .map(u32::from_le_bytes)
                                    .map(|v| v.to_string())
                                    .unwrap_or_default(),
                            ),
                            (
                                "u32 BE".into(),
                                take(4)
                                    .try_into()
                                    .map(u32::from_be_bytes)
                                    .map(|v| v.to_string())
                                    .unwrap_or_default(),
                            ),
                            (
                                "u64 LE".into(),
                                take(8)
                                    .try_into()
                                    .map(u64::from_le_bytes)
                                    .map(|v| v.to_string())
                                    .unwrap_or_default(),
                            ),
                            (
                                "i64 LE".into(),
                                take(8)
                                    .try_into()
                                    .map(i64::from_le_bytes)
                                    .map(|v| v.to_string())
                                    .unwrap_or_default(),
                            ),
                            (
                                "f32".into(),
                                take(4)
                                    .try_into()
                                    .map(f32::from_le_bytes)
                                    .map(|v| format!("{v:.6e}"))
                                    .unwrap_or_default(),
                            ),
                            (
                                "f64".into(),
                                take(8)
                                    .try_into()
                                    .map(f64::from_le_bytes)
                                    .map(|v| format!("{v:.6e}"))
                                    .unwrap_or_default(),
                            ),
                        ];
                        for (key, value) in rows {
                            label(ui, key, 10.0, palette.on_surface_variant);
                            ui.label(
                                egui::RichText::new(value)
                                    .font(FontId::monospace(11.0))
                                    .color(palette.on_surface),
                            );
                            ui.end_row();
                        }
                    });
                gap(ui, 6.0);
                divider(ui, palette);
                let scope = doc.selection().unwrap_or((0, doc.data.len()));
                let text_bytes = &doc.data[scope.0..scope.1.min(doc.data.len())];
                label(
                    ui,
                    format!(
                        "ASCII: {}",
                        String::from_utf8_lossy(&text_bytes[..text_bytes.len().min(48)])
                            .replace(['\n', '\r'], ".")
                    ),
                    10.0,
                    palette.on_surface_variant,
                );
                let units: Vec<u16> = text_bytes
                    .chunks_exact(2)
                    .take(24)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                label(
                    ui,
                    format!(
                        "UTF-16LE: {}",
                        String::from_utf16_lossy(&units).replace('\n', ".")
                    ),
                    10.0,
                    palette.on_surface_variant,
                );
                gap(ui, 6.0);
                ui.horizontal(|ui| {
                    if button(
                        ui,
                        palette,
                        if zh { "复制 Hex" } else { "Copy hex" },
                        ButtonKind::Text,
                        true,
                    )
                    .clicked()
                    {
                        let text = text_bytes
                            .iter()
                            .map(|b| format!("{b:02X}"))
                            .collect::<String>();
                        ui.ctx().copy_text(text);
                    }
                    if button(
                        ui,
                        palette,
                        if zh { "复制 ASCII" } else { "Copy ASCII" },
                        ButtonKind::Text,
                        true,
                    )
                    .clicked()
                    {
                        ui.ctx()
                            .copy_text(String::from_utf8_lossy(text_bytes).to_string());
                    }
                });
                gap(ui, 6.0);
                divider(ui, palette);
                strong(
                    ui,
                    if zh {
                        "校验和 / 统计"
                    } else {
                        "Checksums / stats"
                    },
                    13.0,
                    palette.on_surface,
                );
                if button(
                    ui,
                    palette,
                    if zh {
                        "计算（当前选区或整个文件）"
                    } else {
                        "Compute (selection or file)"
                    },
                    ButtonKind::Tonal,
                    true,
                )
                .clicked()
                {
                    self.checks = Some((
                        scope,
                        Checksums::compute(&doc.data[scope.0..scope.1.min(doc.data.len())]),
                    ));
                }
                if let Some(((start, end), checks)) = &self.checks {
                    if *start == scope.0 && *end == scope.1 {
                        let mono = |ui: &mut Ui, text: &str| {
                            ui.label(
                                egui::RichText::new(text)
                                    .font(FontId::monospace(10.0))
                                    .color(palette.on_surface),
                            );
                        };
                        gap(ui, 4.0);
                        mono(ui, &format!("CRC32   {:08X}", checks.crc32));
                        mono(ui, &format!("Adler32 {:08X}", checks.adler32));
                        mono(ui, &format!("Sum     {}", checks.sum));
                        mono(ui, &format!("MD5     {}", checks.md5));
                        mono(ui, &format!("SHA-256 {}", checks.sha256));
                        mono(
                            ui,
                            &format!(
                                "Entropy {:.4} bits/byte",
                                entropy(&doc.data[scope.0..scope.1.min(doc.data.len())])
                            ),
                        );
                        mono(ui, &format!("CRC(sel) {:08X}", crc32(text_bytes)));
                        mono(ui, &format!("Adler(sel) {:08X}", adler32(text_bytes)));
                    }
                }
            });
    }

    fn handle_keys(&mut self, ctx: &egui::Context, settings: &mut Settings) {
        if self.modal != HexModal::None || ctx.egui_wants_keyboard_input() {
            return;
        }
        let Some(doc) = &mut self.doc else { return };
        let (ctrl, shift, keys) = ctx.input(|i| {
            let mut keys = Vec::new();
            for key in [
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::ArrowUp,
                Key::ArrowDown,
                Key::Home,
                Key::End,
                Key::PageUp,
                Key::PageDown,
                Key::Backspace,
                Key::Delete,
                Key::Tab,
                Key::Insert,
                Key::Escape,
            ] {
                if i.key_pressed(key) {
                    keys.push(key);
                }
            }
            (i.modifiers.command, i.modifiers.shift, keys)
        });
        if ctrl {
            if ctx.input(|i| i.key_pressed(Key::S)) {
                if self.recovery {
                    self.modal = HexModal::SaveAs;
                    return;
                }
                match doc.save() {
                    Ok(()) => self.notice = Some((format!("Saved {}", doc.path.display()), false)),
                    Err(error) => self.notice = Some((error, true)),
                }
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Z)) {
                if let Some(doc) = self.doc.as_mut() {
                    doc.undo();
                }
                self.checks = None;
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Y)) {
                if let Some(doc) = self.doc.as_mut() {
                    doc.redo();
                }
                self.checks = None;
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::A)) {
                if let Some(doc) = self.doc.as_mut() {
                    doc.select_all();
                }
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::O)) {
                if !self.recovery {
                    self.open_browser();
                }
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::F)) {
                self.modal = HexModal::Find;
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::G)) {
                self.modal = HexModal::Goto;
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::C)) {
                if let Some((a, b)) = self.doc.as_ref().and_then(|doc| doc.selection()) {
                    let text = if self.doc.as_ref().map(|d| d.mode) == Some(EditMode::Hex) {
                        self.doc.as_ref().unwrap().data[a..b]
                            .iter()
                            .map(|byte| format!("{byte:02X}"))
                            .collect::<String>()
                    } else {
                        String::from_utf8_lossy(&self.doc.as_ref().unwrap().data[a..b]).to_string()
                    };
                    ctx.copy_text(text);
                }
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::V)) {
                let text = ctx.input(|i| {
                    i.events.iter().find_map(|event| match event {
                        egui::Event::Paste(text) => Some(text.clone()),
                        _ => None,
                    })
                });
                if let Some(text) = text {
                    let bytes = if self.doc.as_ref().map(|d| d.mode) == Some(EditMode::Hex) {
                        parse_hex(&text).unwrap_or_default()
                    } else {
                        text.into_bytes()
                    };
                    if !bytes.is_empty() {
                        if let Some(doc) = self.doc.as_mut() {
                            if let Some((a, b)) = doc.selection() {
                                doc.replace(a, b, &bytes);
                            } else {
                                doc.insert_bytes(&bytes);
                            }
                        }
                        self.checks = None;
                    }
                }
                return;
            }
        }
        for key in keys {
            match key {
                Key::ArrowLeft => doc.move_cursor(-1, shift),
                Key::ArrowRight => doc.move_cursor(1, shift),
                Key::ArrowUp => doc.move_cursor(-(BYTES_PER_ROW as isize), shift),
                Key::ArrowDown => doc.move_cursor(BYTES_PER_ROW as isize, shift),
                Key::Home => {
                    let offset = doc.cursor - doc.cursor % BYTES_PER_ROW;
                    doc.set_cursor(offset, shift);
                }
                Key::End => {
                    let offset = (doc.cursor - doc.cursor % BYTES_PER_ROW + BYTES_PER_ROW - 1)
                        .min(doc.len().saturating_sub(1));
                    doc.set_cursor(offset, shift);
                }
                Key::PageUp => doc.move_cursor(-(BYTES_PER_ROW as isize) * 20, shift),
                Key::PageDown => doc.move_cursor(BYTES_PER_ROW as isize * 20, shift),
                Key::Backspace => {
                    if doc.selection().is_some() {
                        doc.delete_selection();
                    } else if doc.cursor > 0 {
                        let at = doc.cursor - 1;
                        doc.replace(at, at + 1, &[]);
                    }
                    self.checks = None;
                }
                Key::Delete => {
                    doc.delete_selection();
                    self.checks = None;
                }
                Key::Tab => {
                    doc.mode = if doc.mode == EditMode::Hex {
                        EditMode::Ascii
                    } else {
                        EditMode::Hex
                    };
                    doc.nibble = None;
                }
                Key::Insert => self.insert_mode = !self.insert_mode,
                _ => {}
            }
        }
        settings.hex_insert = self.insert_mode;
        settings.hex_unicode = self.show_unicode;
        let texts = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Text(text) => Some(text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        });
        let mut text_changed = false;
        for text in texts {
            if !text.is_empty() {
                text_changed = true;
            }
            match doc.mode {
                EditMode::Hex => {
                    for ch in text.chars() {
                        if let Some(value) = ch.to_digit(16) {
                            doc.type_hex(value as u8);
                        }
                    }
                }
                EditMode::Ascii => {
                    for ch in text.chars() {
                        let mut buffer = [0u8; 4];
                        let bytes = ch.encode_utf8(&mut buffer).as_bytes();
                        if self.insert_mode {
                            doc.insert_bytes(bytes);
                        } else if let Some((a, b)) = doc.selection() {
                            doc.replace(a, b, bytes);
                        } else {
                            for byte in bytes {
                                doc.overwrite_byte(*byte);
                            }
                        }
                        self.checks = None;
                    }
                }
            }
        }
        if text_changed {
            self.checks = None;
        }
    }

    fn modal_ui(
        &mut self,
        ctx: &egui::Context,
        palette: &Palette,
        lang: Lang,
        settings: &mut Settings,
    ) {
        if self.modal == HexModal::None {
            return;
        }
        let frame = Frame::new()
            .fill(palette.surface_container_high)
            .corner_radius(24)
            .inner_margin(Margin::same(20))
            .stroke(Stroke::new(1.0, palette.outline_variant));
        let mut close = false;
        let response = Modal::new(Id::unique("hex-modal"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(480.0);
                match self.modal {
                    HexModal::Open => self.modal_open(ui, palette, lang, settings, &mut close),
                    HexModal::SaveAs => self.modal_save_as(ui, palette, lang, &mut close),
                    HexModal::Goto => self.modal_goto(ui, palette, lang, &mut close),
                    HexModal::Find => self.modal_find(ui, palette, lang, &mut close),
                    HexModal::Transform => self.modal_transform(ui, palette, lang, &mut close),
                    HexModal::Convert => self.modal_convert(ui, palette, lang, &mut close),
                    HexModal::Brute => self.modal_brute(ui, palette, lang, &mut close),
                    HexModal::Browser => {
                        self.modal_browser(ui, palette, lang, settings, &mut close)
                    }
                    HexModal::None => {}
                }
            });
        if response.backdrop_response.clicked() {
            close = true;
        }
        if close {
            self.modal = HexModal::None;
        }
    }

    pub(crate) fn open_browser(&mut self) {
        let typed = PathBuf::from(self.open_path.trim());
        let start = typed
            .parent()
            .filter(|path| path.is_dir())
            .map(Path::to_path_buf)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("/"));
        self.set_browser_dir(start);
        self.browser_query.clear();
        self.browser_selected = None;
        self.browser_error = None;
        self.browser_dirty = true;
        self.modal = HexModal::Browser;
    }

    fn set_browser_dir(&mut self, path: PathBuf) {
        let path = path.canonicalize().unwrap_or(path);
        if path.is_dir() {
            self.browser_dir = path.clone();
            self.browser_dir_text = path.display().to_string();
            self.browser_selected = None;
            self.browser_dirty = true;
            self.browser_error = None;
        } else {
            self.browser_error = Some(format!("{} is not a directory", path.display()));
        }
    }

    fn paste_path(&mut self, ctx: &egui::Context) {
        let mut text = None;
        for (program, args) in [
            ("wl-paste", vec!["--no-newline"]),
            ("xclip", vec!["-selection", "clipboard", "-o"]),
        ] {
            if let Ok(output) = Command::new(program).args(&args).output() {
                if output.status.success() {
                    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    if !value.is_empty() {
                        text = Some(value);
                        break;
                    }
                }
            }
        }
        match text {
            Some(value) => {
                self.open_path = value.clone();
                self.notice = Some((format!("Pasted {value}"), false));
            }
            None => {
                self.notice = Some((
                    "Clipboard is empty or wl-paste/xclip is unavailable".into(),
                    true,
                ));
            }
        }
        ctx.request_repaint();
    }

    fn browser_refresh(&mut self) {
        self.browser_dirty = false;
        self.browser_entries.clear();
        self.browser_selected = None;
        self.browser_truncated = false;
        self.browser_error = None;
        if !self.browser_dir.is_dir() {
            self.browser_error = Some(format!("{} is not a directory", self.browser_dir.display()));
            return;
        }
        let query = self.browser_query.trim().to_lowercase();
        let mut entries = Vec::new();
        let mut truncated = false;
        browser_collect(
            &self.browser_dir,
            &self.browser_dir,
            &query,
            self.browser_hidden,
            self.browser_recursive && !query.is_empty(),
            &mut entries,
            &mut truncated,
            0,
        );
        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
        });
        self.browser_entries = entries;
        self.browser_truncated = truncated;
    }

    fn modal_browser(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        lang: Lang,
        settings: &mut Settings,
        close: &mut bool,
    ) {
        let zh = lang == Lang::Zh;
        Self::modal_header(
            ui,
            palette,
            if zh {
                "内置文件浏览器"
            } else {
                "File browser"
            },
            close,
        );
        ui.set_width(760.0);
        let mut go_dir: Option<PathBuf> = None;
        ui.horizontal(|ui| {
            if button(ui, palette, "↑", ButtonKind::Text, true).clicked() {
                if let Some(parent) = self.browser_dir.parent() {
                    go_dir = Some(parent.to_path_buf());
                }
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.browser_dir_text)
                    .desired_width(430.0)
                    .font(FontId::monospace(11.0)),
            );
            if button(
                ui,
                palette,
                if zh { "转到" } else { "Go" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                go_dir = Some(PathBuf::from(self.browser_dir_text.trim()));
            }
            if button(ui, palette, "Home", ButtonKind::Text, true).clicked() {
                if let Some(home) = std::env::var_os("HOME") {
                    go_dir = Some(PathBuf::from(home));
                }
            }
            if button(ui, palette, "/", ButtonKind::Text, true).clicked() {
                go_dir = Some(PathBuf::from("/"));
            }
        });
        ui.horizontal(|ui| {
            for (title, dir) in [
                ("/tmp", "/tmp"),
                ("/mnt", "/mnt"),
                ("/media", "/media"),
                ("/home", "/home"),
            ] {
                if button(ui, palette, title, ButtonKind::Text, true).clicked() {
                    go_dir = Some(PathBuf::from(dir));
                }
            }
        });
        if let Some(dir) = go_dir {
            self.set_browser_dir(dir);
        }

        gap(ui, 6.0);
        let mut search = false;
        ui.horizontal(|ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.browser_query)
                    .hint_text(if zh {
                        "搜索文件名…"
                    } else {
                        "Search file name…"
                    })
                    .desired_width(300.0),
            );
            if response.changed() && !self.browser_recursive {
                self.browser_dirty = true;
            }
            if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                search = true;
            }
            if button(
                ui,
                palette,
                if zh { "搜索" } else { "Search" },
                ButtonKind::Filled,
                true,
            )
            .clicked()
            {
                search = true;
            }
            let mut hidden = self.browser_hidden;
            if chip(ui, palette, if zh { "隐藏文件" } else { "Hidden" }, hidden).clicked() {
                hidden = !hidden;
                self.browser_hidden = hidden;
                self.browser_dirty = true;
            }
            let mut recursive = self.browser_recursive;
            if chip(
                ui,
                palette,
                if zh { "包含子目录" } else { "Recursive" },
                recursive,
            )
            .clicked()
            {
                recursive = !recursive;
                self.browser_recursive = recursive;
                self.browser_dirty = true;
            }
        });
        if search {
            self.browser_dirty = true;
        }
        if self.browser_dirty {
            self.browser_refresh();
        }

        if let Some(error) = &self.browser_error {
            label(ui, error, 11.0, palette.error);
        } else {
            label(
                ui,
                format!(
                    "{} {} · {} {}",
                    if zh { "目录" } else { "Directory" },
                    self.browser_dir.display(),
                    if zh { "项目" } else { "entries" },
                    self.browser_entries.len()
                ),
                10.0,
                palette.on_surface_variant,
            );
        }
        if self.browser_truncated {
            label(
                ui,
                if zh {
                    "结果过多，已截断；请缩小搜索范围"
                } else {
                    "Too many results, list truncated; narrow the search"
                },
                10.0,
                palette.warning,
            );
        }
        gap(ui, 4.0);

        let mut open_file: Option<PathBuf> = None;
        let mut recover_file: Option<PathBuf> = None;
        let mut next_dir: Option<PathBuf> = None;
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let entries = self.browser_entries.clone();
                for entry in entries {
                    let selected = self
                        .browser_selected
                        .as_ref()
                        .map(|path| path == &entry.path)
                        .unwrap_or(false);
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width().max(420.0), 24.0),
                        Sense::click(),
                    );
                    let hover = ui.ctx().animate_bool_with_time(
                        response.id.with("hover"),
                        response.hovered(),
                        0.12,
                    );
                    let painter = ui.painter();
                    if selected || hover > 0.01 {
                        painter.rect_filled(
                            rect,
                            10.0,
                            if selected {
                                alpha(palette.primary, 62)
                            } else {
                                palette.surface_container_high
                            },
                        );
                    }
                    let color = if entry.is_dir {
                        palette.primary
                    } else {
                        palette.on_surface
                    };
                    paint_centered(
                        painter,
                        Pos2::new(rect.left() + 12.0, rect.center().y),
                        16.0,
                        if entry.is_dir {
                            Icon::Folder
                        } else {
                            Icon::File
                        },
                        color,
                    );
                    painter.text(
                        Pos2::new(rect.left() + 26.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        &entry.label,
                        FontId::monospace(11.0),
                        color,
                    );
                    if !entry.is_dir {
                        painter.text(
                            Pos2::new(rect.right() - 8.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            crate::model::format_bytes(entry.size),
                            FontId::monospace(10.0),
                            palette.on_surface_variant,
                        );
                    }
                    if response.clicked() {
                        self.browser_selected = Some(entry.path.clone());
                    }
                    if response.double_clicked() {
                        if entry.is_dir {
                            next_dir = Some(entry.path.clone());
                        } else {
                            open_file = Some(entry.path.clone());
                        }
                    }
                }
                if self.browser_entries.is_empty() {
                    muted(
                        ui,
                        if zh {
                            "没有匹配的文件"
                        } else {
                            "No matching files"
                        },
                        palette,
                    );
                }
            });
        if let Some(dir) = next_dir {
            self.set_browser_dir(dir);
        }

        gap(ui, 6.0);
        if let Some(path) = &self.browser_selected {
            label(
                ui,
                path.display().to_string(),
                11.0,
                palette.on_surface_variant,
            );
        }
        let selected_is_file = self
            .browser_selected
            .as_ref()
            .and_then(|path| path.metadata().ok())
            .map(|meta| meta.is_file())
            .unwrap_or(false);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(
                ui,
                palette,
                if zh {
                    "恢复 / 解密打开"
                } else {
                    "Open for recovery"
                },
                ButtonKind::Tonal,
                selected_is_file,
            )
            .clicked()
            {
                recover_file = self.browser_selected.clone();
            }
            if button(
                ui,
                palette,
                if zh { "打开文件" } else { "Open file" },
                ButtonKind::Filled,
                selected_is_file,
            )
            .clicked()
            {
                open_file = self.browser_selected.clone();
            }
            if button(
                ui,
                palette,
                if zh { "取消" } else { "Cancel" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
        });

        if let Some(path) = open_file {
            let text = path.display().to_string();
            self.open_file(&text, settings);
            *close = true;
        }
        if let Some(path) = recover_file {
            let text = path.display().to_string();
            self.open_recovery_file(&text, settings);
            *close = true;
        }
    }

    fn modal_header(ui: &mut Ui, palette: &Palette, title: &str, close: &mut bool) {
        ui.horizontal(|ui| {
            display(ui, title, 20.0, palette.on_surface);
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if icon_button(ui, palette, Icon::Close, true).clicked() {
                    *close = true;
                }
            });
        });
        gap(ui, 8.0);
    }

    fn modal_open(
        &mut self,
        ui: &mut Ui,
        palette: &Palette,
        lang: Lang,
        settings: &mut Settings,
        close: &mut bool,
    ) {
        let zh = lang == Lang::Zh;
        Self::modal_header(
            ui,
            palette,
            if zh { "打开文件" } else { "Open file" },
            close,
        );
        let hint = if zh { "文件路径" } else { "File path" };
        field(ui, palette, hint, &mut self.open_path, "/path/to/file.bin");
        gap(ui, 8.0);
        if !settings.recent_files.is_empty() {
            muted(ui, if zh { "最近" } else { "Recent" }, palette);
            let mut picked = None;
            for path in settings.recent_files.clone() {
                if button(ui, palette, &path, ButtonKind::Text, true).clicked() {
                    picked = Some(path);
                }
            }
            if let Some(path) = picked {
                self.open_path = path;
            }
        }
        gap(ui, 8.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(
                ui,
                palette,
                if zh { "打开" } else { "Open" },
                ButtonKind::Filled,
                !self.open_path.trim().is_empty(),
            )
            .clicked()
            {
                self.open_file(&self.open_path.clone(), settings);
                *close = true;
            }
            if button(
                ui,
                palette,
                if zh { "取消" } else { "Cancel" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
        });
    }

    fn modal_save_as(&mut self, ui: &mut Ui, palette: &Palette, lang: Lang, close: &mut bool) {
        let zh = lang == Lang::Zh;
        Self::modal_header(ui, palette, if zh { "另存为" } else { "Save as" }, close);
        field(
            ui,
            palette,
            if zh { "输出路径" } else { "Output path" },
            &mut self.save_path,
            "/path/to/out.bin",
        );
        gap(ui, 10.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(
                ui,
                palette,
                if zh { "保存" } else { "Save" },
                ButtonKind::Filled,
                !self.save_path.trim().is_empty(),
            )
            .clicked()
            {
                let path = PathBuf::from(self.save_path.trim());
                if self.recovery
                    && self
                        .recovery_source
                        .as_ref()
                        .map(|source| source == &path)
                        .unwrap_or(false)
                {
                    self.notice = Some((
                        "Recovery output must not overwrite the source file / 恢复结果不能覆盖源文件"
                            .into(),
                        true,
                    ));
                } else if let Some(doc) = &mut self.doc {
                    match doc.save_as(&path) {
                        Ok(()) => self.notice = Some((format!("Saved {}", path.display()), false)),
                        Err(error) => self.notice = Some((error, true)),
                    }
                }
                *close = true;
            }
            if button(
                ui,
                palette,
                if zh { "取消" } else { "Cancel" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
        });
    }

    fn modal_goto(&mut self, ui: &mut Ui, palette: &Palette, lang: Lang, close: &mut bool) {
        let zh = lang == Lang::Zh;
        Self::modal_header(
            ui,
            palette,
            if zh { "跳转偏移" } else { "Go to offset" },
            close,
        );
        field(
            ui,
            palette,
            if zh {
                "偏移（十进制或 0x 十六进制）"
            } else {
                "Offset (decimal or 0x hex)"
            },
            &mut self.goto_text,
            "0x1000",
        );
        gap(ui, 10.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(
                ui,
                palette,
                if zh { "跳转" } else { "Goto" },
                ButtonKind::Filled,
                true,
            )
            .clicked()
            {
                if let Some(offset) = parse_offset(&self.goto_text) {
                    if let Some(device) = &mut self.device {
                        let offset = offset as u64;
                        device.set_cursor(offset, false);
                        self.device_scroll = Some(offset / BYTES_PER_ROW as u64);
                    } else if let Some(doc) = &mut self.doc {
                        doc.set_cursor(offset, false);
                        self.scroll_row = Some(offset / BYTES_PER_ROW);
                    }
                } else {
                    self.notice =
                        Some((if zh { "无效偏移" } else { "Invalid offset" }.into(), true));
                }
                *close = true;
            }
            if button(
                ui,
                palette,
                if zh { "取消" } else { "Cancel" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
        });
    }

    fn modal_find(&mut self, ui: &mut Ui, palette: &Palette, lang: Lang, close: &mut bool) {
        let zh = lang == Lang::Zh;
        Self::modal_header(ui, palette, if zh { "查找" } else { "Find" }, close);
        field(
            ui,
            palette,
            if zh {
                "文本或十六进制"
            } else {
                "Text or hex"
            },
            &mut self.search_text,
            "pattern",
        );
        gap(ui, 6.0);
        ui.horizontal(|ui| {
            let mut hex = self.search_hex;
            if chip(ui, palette, "Hex", hex).clicked() {
                hex = !hex;
                self.search_hex = hex;
            }
            let mut case = self.search_case;
            if chip(ui, palette, if zh { "区分大小写" } else { "Case" }, case).clicked() {
                case = !case;
                self.search_case = case;
            }
            let mut forward = self.search_forward;
            if chip(ui, palette, if zh { "向前" } else { "Forward" }, forward).clicked() {
                forward = !forward;
                self.search_forward = forward;
            }
        });
        gap(ui, 10.0);
        let mut do_find = false;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(
                ui,
                palette,
                if zh { "查找" } else { "Find" },
                ButtonKind::Filled,
                !self.search_text.is_empty(),
            )
            .clicked()
            {
                do_find = true;
            }
            if button(
                ui,
                palette,
                if zh { "取消" } else { "Cancel" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
        });
        if do_find {
            let needle = if self.search_hex {
                parse_hex(&self.search_text).unwrap_or_default()
            } else {
                self.search_text.as_bytes().to_vec()
            };
            if let Some(doc) = &mut self.doc {
                let from = if self.search_forward {
                    doc.cursor.saturating_add(1)
                } else {
                    doc.cursor
                };
                if let Some(pos) = doc.find(&needle, from, !self.search_case, self.search_forward) {
                    doc.anchor = Some(pos);
                    doc.set_cursor(pos + needle.len().saturating_sub(1), true);
                    self.scroll_row = Some(pos / BYTES_PER_ROW);
                    self.notice = Some((
                        format!("{}{:X}", if zh { "找到于 0x" } else { "Found at 0x" }, pos),
                        false,
                    ));
                } else {
                    self.notice = Some((if zh { "未找到" } else { "Not found" }.into(), true));
                }
            }
            *close = true;
        }
    }

    fn modal_transform(&mut self, ui: &mut Ui, palette: &Palette, lang: Lang, close: &mut bool) {
        let zh = lang == Lang::Zh;
        Self::modal_header(
            ui,
            palette,
            if zh {
                "变换 / 解密"
            } else {
                "Transform / decrypt"
            },
            close,
        );
        ui.horizontal_wrapped(|ui| {
            for (index, op) in Op::ALL.iter().enumerate() {
                if chip(ui, palette, op.label(zh), self.transform_op == index).clicked() {
                    self.transform_op = index;
                }
            }
        });
        gap(ui, 8.0);
        field(
            ui,
            palette,
            if zh {
                "操作数（0x 或十进制，按位/加减用）"
            } else {
                "Operand (0x or decimal)"
            },
            &mut self.transform_operand,
            "0xFF",
        );
        field(
            ui,
            palette,
            if zh {
                "重复密钥（十六进制，可选）"
            } else {
                "Repeating key (hex, optional)"
            },
            &mut self.transform_key,
            "DEADBEEF",
        );
        let mut selection = self.transform_selection;
        if chip(
            ui,
            palette,
            if zh { "仅选区" } else { "Selection only" },
            selection,
        )
        .clicked()
        {
            selection = !selection;
            self.transform_selection = selection;
        }
        gap(ui, 10.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(
                ui,
                palette,
                if zh { "应用" } else { "Apply" },
                ButtonKind::Filled,
                true,
            )
            .clicked()
            {
                let op = Op::ALL[self.transform_op.min(Op::ALL.len() - 1)];
                let operand = parse_offset(&self.transform_operand).unwrap_or(0) as u32 & 0xFF;
                let key = if self.transform_key.trim().is_empty() {
                    Vec::new()
                } else {
                    parse_hex(&self.transform_key).unwrap_or_default()
                };
                if let Some(doc) = &mut self.doc {
                    match doc.apply_transform(op, operand, &key, self.transform_selection) {
                        Ok(len) => {
                            self.notice = Some((
                                format!("{} {} B", if zh { "已处理" } else { "Processed" }, len),
                                false,
                            ))
                        }
                        Err(error) => self.notice = Some((error, true)),
                    }
                }
                self.checks = None;
                *close = true;
            }
            if button(
                ui,
                palette,
                if zh { "取消" } else { "Cancel" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
        });
    }

    fn modal_convert(&mut self, ui: &mut Ui, palette: &Palette, lang: Lang, close: &mut bool) {
        let zh = lang == Lang::Zh;
        Self::modal_header(ui, palette, if zh { "转码" } else { "Convert" }, close);
        ui.horizontal_wrapped(|ui| {
            for (index, encoding) in Encoding::ALL.iter().enumerate() {
                if chip(ui, palette, encoding.label(zh), self.convert == index).clicked() {
                    self.convert = index;
                }
            }
        });
        let mut selection = self.convert_selection;
        if chip(
            ui,
            palette,
            if zh { "仅选区" } else { "Selection only" },
            selection,
        )
        .clicked()
        {
            selection = !selection;
            self.convert_selection = selection;
        }
        gap(ui, 10.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(
                ui,
                palette,
                if zh { "应用" } else { "Apply" },
                ButtonKind::Filled,
                true,
            )
            .clicked()
            {
                let encoding = Encoding::ALL[self.convert.min(Encoding::ALL.len() - 1)];
                if let Some(doc) = &mut self.doc {
                    match doc.convert(encoding, self.convert_selection) {
                        Ok(len) => {
                            self.notice = Some((
                                format!("{} {} B", if zh { "已转码" } else { "Converted" }, len),
                                false,
                            ))
                        }
                        Err(error) => self.notice = Some((error, true)),
                    }
                }
                self.checks = None;
                *close = true;
            }
            if button(
                ui,
                palette,
                if zh { "取消" } else { "Cancel" },
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
        });
    }

    fn modal_brute(&mut self, ui: &mut Ui, palette: &Palette, lang: Lang, close: &mut bool) {
        let zh = lang == Lang::Zh;
        Self::modal_header(
            ui,
            palette,
            if zh {
                "单字节 XOR 分析"
            } else {
                "Single-byte XOR analysis"
            },
            close,
        );
        let mut run = false;
        ui.horizontal(|ui| {
            let mut selection = self.brute_selection;
            if chip(
                ui,
                palette,
                if zh { "仅选区" } else { "Selection only" },
                selection,
            )
            .clicked()
            {
                selection = !selection;
                self.brute_selection = selection;
            }
            if button(
                ui,
                palette,
                if zh { "分析" } else { "Analyse" },
                ButtonKind::Tonal,
                true,
            )
            .clicked()
            {
                run = true;
            }
        });
        if run {
            if let Some(doc) = &self.doc {
                let bytes = if self.brute_selection {
                    doc.selection()
                        .map(|(a, b)| &doc.data[a..b])
                        .unwrap_or(&doc.data)
                } else {
                    &doc.data
                };
                self.brute_results = xor_candidates(bytes, self.brute_limit);
            }
        }
        gap(ui, 6.0);
        egui::ScrollArea::vertical()
            .max_height(260.0)
            .show(ui, |ui| {
                egui::Grid::new("xor-brute")
                    .num_columns(4)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        for title in ["Key", "Score", "Preview", ""] {
                            label(ui, title, 10.0, palette.on_surface_variant);
                        }
                        ui.end_row();
                        for (key, score, preview) in self.brute_results.clone() {
                            ui.label(
                                egui::RichText::new(format!("{key:02X}"))
                                    .font(FontId::monospace(11.0))
                                    .color(palette.on_surface),
                            );
                            label(ui, format!("{score:.2}"), 10.0, palette.on_surface_variant);
                            ui.label(
                                egui::RichText::new(preview)
                                    .font(FontId::monospace(10.0))
                                    .color(palette.on_surface_variant),
                            );
                            if button(
                                ui,
                                palette,
                                if zh { "应用" } else { "Apply" },
                                ButtonKind::Text,
                                true,
                            )
                            .clicked()
                            {
                                if let Some(doc) = &mut self.doc {
                                    let _ = doc.apply_transform(
                                        Op::Xor,
                                        key as u32,
                                        &[],
                                        self.brute_selection,
                                    );
                                }
                                self.checks = None;
                                self.notice = Some((format!("XOR 0x{key:02X}"), false));
                            }
                            ui.end_row();
                        }
                    });
            });
        gap(ui, 8.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(
                ui,
                palette,
                if zh { "关闭" } else { "Close" },
                ButtonKind::Filled,
                true,
            )
            .clicked()
            {
                *close = true;
            }
        });
    }
}

fn hit_test(rect: egui::Rect, pos: egui::Pos2, row: usize, unicode: bool) -> Option<(usize, bool)> {
    let hex_x = rect.left() + GUTTER;
    let ascii_x = hex_x + HEX_CELL * BYTES_PER_ROW as f32 + 14.0;
    let unicode_x = ascii_x + ASCII_CELL * BYTES_PER_ROW as f32 + 12.0;
    if unicode && pos.x >= unicode_x {
        return None;
    }
    if pos.x >= ascii_x {
        let column = ((pos.x - ascii_x) / ASCII_CELL).floor() as usize;
        if column < BYTES_PER_ROW {
            return Some((row * BYTES_PER_ROW + column, true));
        }
        return None;
    }
    if pos.x >= hex_x {
        let mut x = hex_x;
        for column in 0..BYTES_PER_ROW {
            if column == 8 {
                x += 8.0;
            }
            let right = x + HEX_CELL;
            if pos.x >= x && pos.x < right {
                return Some((row * BYTES_PER_ROW + column, false));
            }
            x = right;
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn browser_collect(
    base: &Path,
    dir: &Path,
    query: &str,
    hidden: bool,
    recursive: bool,
    out: &mut Vec<BrowserEntry>,
    truncated: &mut bool,
    depth: usize,
) {
    if out.len() >= 4000 {
        *truncated = true;
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !hidden && name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        let matches = query.is_empty() || name.to_lowercase().contains(query);
        if is_dir {
            if recursive {
                if depth < 8 {
                    browser_collect(
                        base,
                        &path,
                        query,
                        hidden,
                        recursive,
                        out,
                        truncated,
                        depth + 1,
                    );
                }
                if !query.is_empty() && matches {
                    let label = path
                        .strip_prefix(base)
                        .unwrap_or(&path)
                        .display()
                        .to_string();
                    out.push(BrowserEntry {
                        path,
                        label,
                        is_dir: true,
                        size,
                    });
                }
            } else if matches {
                out.push(BrowserEntry {
                    path,
                    label: name,
                    is_dir: true,
                    size,
                });
            }
        } else if matches {
            let label = if recursive {
                path.strip_prefix(base)
                    .unwrap_or(&path)
                    .display()
                    .to_string()
            } else {
                name
            };
            out.push(BrowserEntry {
                path,
                label,
                is_dir: false,
                size,
            });
        }
        if out.len() >= 4000 {
            *truncated = true;
            break;
        }
    }
}

fn parse_offset(text: &str) -> Option<usize> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        usize::from_str_radix(hex, 16).ok()
    } else {
        text.parse()
            .ok()
            .or_else(|| usize::from_str_radix(text, 16).ok())
    }
}

#[allow(dead_code)]
fn unused(_: Response, _: Color32) {}
