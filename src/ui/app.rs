//! Application shell: state, background jobs, MD3 layout and dialogs.

use std::sync::mpsc::{self, Receiver};

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Layout, Margin, Modal, Pos2, Rect, Sense,
    Shadow, Stroke, StrokeKind, Ui, Vec2, ViewportCommand,
};
use serde_json::{json, Value};

use crate::disk;
use crate::model::{format_bytes, parse_size, Disk, ScanReport, Smart, TableInfo};
use crate::privileged;
use crate::settings::Settings;
use crate::ui::hex::HexPage;
use crate::ui::icons::{paint_centered, Icon};
use crate::ui::theme::{install, palette, semibold_family, Palette};
use crate::ui::widgets::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    Partitions,
    Tools,
    Health,
    Recover,
    Hex,
    Theme,
    About,
}

#[derive(Clone)]
pub enum Dialog {
    None,
    NewPartition,
    Delete { number: u32 },
    Format { number: u32 },
    Backup,
    Restore,
    Table,
    Shortcuts,
}

#[derive(Clone)]
pub enum JobKind {
    Table,
    Smart,
    Scan,
    Create,
    Delete,
    Format,
    Backup,
    Restore,
    FileScan,
    Extract,
}

pub(crate) struct Job {
    rx: Receiver<Result<Value, String>>,
    kind: JobKind,
    label: String,
    started: f64,
}

#[derive(Clone)]
struct Toast {
    text: String,
    error: bool,
    at: f64,
}

pub struct LinHexApp {
    pub palette: Palette,
    pub logo: Option<egui::TextureHandle>,
    pub settings: Settings,
    pub dark: bool,
    pub lang: Lang,
    pub page: Page,
    pub(crate) page_time: f64,
    pub disks: Vec<Disk>,
    pub selected_disk: usize,
    pub loading: bool,
    pub last_refresh: f64,
    pub error: Option<String>,
    refresh_rx: Option<Receiver<Result<Vec<Disk>, String>>>,
    pub table: Option<TableInfo>,
    pub table_loading: bool,
    pub smart: Option<Smart>,
    pub smart_loading: bool,
    pub scan: Option<ScanReport>,
    pub scan_loading: bool,
    pub scan_disk: String,
    pub file_scan: Option<crate::model::FileScanReport>,
    pub file_scan_loading: bool,
    pub recover_disk: usize,
    pub recover_source: String,
    pub recover_start: String,
    pub recover_length: String,
    pub recover_full: bool,
    pub recover_show_controls: bool,
    pub recover_selected: Option<usize>,
    pub recover_output: String,
    pub(crate) job: Option<Job>,
    toast: Option<Toast>,
    pub dialog: Dialog,
    pub new_size: String,
    pub new_fs: usize,
    pub new_label: String,
    pub format_fs: usize,
    pub format_label: String,
    pub backup_path: String,
    pub restore_path: String,
    pub restore_confirm: String,
    pub selected_partition: Option<u32>,
    pub health_disk: usize,
    pub hex: HexPage,
    dialog_anim: f32,
    pub(crate) pending_dialog: Option<Dialog>,
    pub(crate) quick_scan: bool,
}

impl LinHexApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let settings = Settings::load();
        let initial_palette = palette(settings.theme.current(settings.dark), settings.dark);
        let initial_dark = settings.dark;
        let initial_lang = if settings.lang_zh { Lang::Zh } else { Lang::En };
        install(&cc.egui_ctx, initial_dark, &initial_palette);
        let logo = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/linhex-256.png"))
            .ok()
            .map(|data| {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [data.width as usize, data.height as usize],
                    &data.rgba,
                );
                cc.egui_ctx
                    .load_texture("linhex-logo", image, egui::TextureOptions::LINEAR)
            });
        let mut app = Self {
            palette: initial_palette,
            logo,
            settings,
            dark: initial_dark,
            lang: initial_lang,
            page: Page::Overview,
            page_time: 0.0,
            disks: Vec::new(),
            selected_disk: 0,
            loading: false,
            last_refresh: 0.0,
            error: None,
            refresh_rx: None,
            table: None,
            table_loading: false,
            smart: None,
            smart_loading: false,
            scan: None,
            scan_loading: false,
            scan_disk: String::new(),
            file_scan: None,
            file_scan_loading: false,
            recover_disk: 0,
            recover_source: String::new(),
            recover_start: "0".into(),
            recover_length: "512M".into(),
            recover_full: false,
            recover_show_controls: true,
            recover_selected: None,
            recover_output: String::new(),
            job: None,
            toast: None,
            dialog: Dialog::None,
            new_size: String::new(),
            new_fs: 0,
            new_label: String::new(),
            format_fs: 0,
            format_label: String::new(),
            backup_path: String::new(),
            restore_path: String::new(),
            restore_confirm: String::new(),
            selected_partition: None,
            health_disk: 0,
            hex: HexPage::default(),
            dialog_anim: 0.0,
            pending_dialog: None,
            quick_scan: true,
        };
        app.refresh();
        if let Ok(file) = std::env::var("LINHEX_FILE") {
            app.hex.pending_open = Some(file);
        }
        if let Ok(file) = std::env::var("LINHEX_RECOVERY") {
            app.hex.pending_recovery = Some(file);
        }
        if std::env::var_os("LINHEX_BROWSER").is_some() {
            app.hex.open_browser();
        }
        if let Ok(path) = std::env::var("LINHEX_RECOVER_DEMO") {
            if let Ok(text) = std::fs::read_to_string(path) {
                if let Ok(value) = serde_json::from_str(&text) {
                    app.file_scan = Some(file_scan_from_json(&value));
                    app.recover_show_controls = false;
                    app.recover_selected = Some(0);
                    app.recover_output = format!(
                        "{}/Recovered/Recovered_0001.jpg",
                        std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())
                    );
                }
            }
        }
        if let Ok(device) = std::env::var("LINHEX_DEVICE") {
            if let Ok(meta) = std::fs::metadata(&device) {
                app.hex.pending_device = Some((std::path::PathBuf::from(device), meta.len()));
            }
        }
        if let Ok(page) = std::env::var("LINHEX_PAGE") {
            app.page = match page.as_str() {
                "2" => Page::Partitions,
                "3" => Page::Tools,
                "4" => Page::Health,
                "5" => Page::Hex,
                "6" => Page::Theme,
                "7" => Page::About,
                "8" => Page::Recover,
                _ => Page::Overview,
            };
        }
        if let Ok(dialog) = std::env::var("LINHEX_DIALOG") {
            if dialog == "new" {
                app.pending_dialog = Some(Dialog::NewPartition);
            }
        }
        if std::env::var("LINHEX_LIGHT").is_ok() {
            app.dark = false;
            app.settings.dark = false;
            app.palette = crate::ui::theme::palette(app.settings.theme.current(false), false);
            install(&cc.egui_ctx, false, &app.palette);
        }
        app
    }

    pub fn t<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        match self.lang {
            Lang::Zh => zh,
            Lang::En => en,
        }
    }

    pub fn disk(&self) -> Option<&Disk> {
        self.disks.get(self.selected_disk)
    }

    pub fn selected_partition(&self) -> Option<&crate::model::Partition> {
        let disk = self.disk()?;
        let number = self.selected_partition?;
        disk.partition(number)
    }

    pub fn refresh(&mut self) {
        if self.loading {
            return;
        }
        self.loading = true;
        self.error = None;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(disk::discover());
        });
        self.refresh_rx = Some(rx);
    }

    pub(crate) fn start_job(
        &mut self,
        kind: JobKind,
        label: String,
        command: &'static str,
        args: Value,
    ) {
        if self.job.is_some() {
            self.toast(
                self.t("已有任务在执行，请稍候", "Another task is already running")
                    .to_string(),
                true,
            );
            return;
        }
        let now = self.now();
        self.job = Some(Job {
            rx: privileged::call_async(command, args),
            kind,
            label,
            started: now,
        });
    }

    fn now(&self) -> f64 {
        // Approximation that does not depend on having a Context at hand.
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0)
    }

    pub(crate) fn toast(&mut self, text: String, error: bool) {
        let at = self.now();
        self.toast = Some(Toast { text, error, at });
    }

    fn poll_jobs(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.refresh_rx {
            if let Ok(result) = rx.try_recv() {
                self.refresh_rx = None;
                self.loading = false;
                match result {
                    Ok(mut disks) => {
                        if std::env::var_os("LINHEX_REDACT").is_some() {
                            for disk in &mut disks {
                                disk.serial.clear();
                            }
                        }
                        self.disks = disks;
                        self.last_refresh = self.now();
                        if self.selected_disk >= self.disks.len() {
                            self.selected_disk = 0;
                        }
                        if self.health_disk >= self.disks.len() {
                            self.health_disk = 0;
                        }
                        self.error = None;
                        if let Some(dialog) = self.pending_dialog.take() {
                            self.dialog = dialog;
                        }
                    }
                    Err(err) => {
                        self.error = Some(err);
                    }
                }
            }
        }

        if let Some(job) = &self.job {
            if let Ok(result) = job.rx.try_recv() {
                let kind = job.kind.clone();
                let label = job.label.clone();
                self.job = None;
                match result {
                    Ok(value) => self.on_job_success(kind, label, value),
                    Err(err) => {
                        self.table_loading = false;
                        self.smart_loading = false;
                        self.scan_loading = false;
                        self.file_scan_loading = false;
                        self.toast(
                            format!("{}: {}", self.t("操作失败", "Operation failed"), err),
                            true,
                        );
                    }
                }
            }
        }

        if let Some(toast) = &self.toast {
            if self.now() - toast.at > 4.5 {
                self.toast = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
        }
        if self.loading {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
        if self.job.is_some() {
            ctx.request_repaint();
        }
    }

    fn on_job_success(&mut self, kind: JobKind, label: String, value: Value) {
        match kind {
            JobKind::Table => {
                self.table = Some(table_from_json(&value));
                self.table_loading = false;
                self.toast(
                    self.t("分区表已读取", "Partition table loaded").to_string(),
                    false,
                );
            }
            JobKind::Smart => {
                let mut smart = smart_from_json(&value);
                if std::env::var_os("LINHEX_REDACT").is_some() {
                    smart.serial.clear();
                }
                self.smart = Some(smart);
                self.smart_loading = false;
                self.toast(
                    self.t("SMART 数据已读取", "SMART data loaded").to_string(),
                    false,
                );
            }
            JobKind::Scan => {
                self.scan = Some(scan_from_json(&value));
                self.scan_loading = false;
                let count = self.scan.as_ref().map(|s| s.candidates.len()).unwrap_or(0);
                self.toast(
                    format!(
                        "{}: {count}",
                        self.t("扫描完成，发现候选分区", "Scan complete, candidates found")
                    ),
                    false,
                );
            }
            JobKind::FileScan => {
                self.file_scan = Some(file_scan_from_json(&value));
                self.file_scan_loading = false;
                self.recover_show_controls = false;
                self.recover_selected = None;
                let count = self
                    .file_scan
                    .as_ref()
                    .map(|scan| scan.files.len())
                    .unwrap_or(0);
                self.toast(
                    format!(
                        "{}: {count}",
                        self.t(
                            "文件扫描完成，发现候选文件",
                            "File scan complete, candidates found"
                        )
                    ),
                    false,
                );
            }
            JobKind::Extract => {
                let bytes = value.get("bytes").and_then(Value::as_u64).unwrap_or(0);
                let path = value
                    .get("path")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                self.toast(
                    format!(
                        "{} {} → {}",
                        self.t("恢复文件完成", "File recovered"),
                        format_bytes(bytes),
                        path
                    ),
                    false,
                );
            }
            JobKind::Backup => {
                let bytes = value.get("bytes").and_then(Value::as_u64).unwrap_or(0);
                let path = value
                    .get("path")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                self.toast(
                    format!(
                        "{} {} → {}",
                        self.t("备份完成", "Backup complete"),
                        format_bytes(bytes),
                        path
                    ),
                    false,
                );
            }
            JobKind::Restore => {
                self.toast(
                    self.t(
                        "镜像恢复完成，正在重新读取分区表",
                        "Image restored; refreshing",
                    )
                    .to_string(),
                    false,
                );
                self.table = None;
                self.refresh();
            }
            JobKind::Create | JobKind::Delete | JobKind::Format => {
                self.toast(format!("{}: {label}", self.t("成功", "Success")), false);
                self.table = None;
                self.smart = None;
                self.scan = None;
                self.refresh();
            }
        }
    }

    pub(crate) fn set_page(&mut self, page: Page, ctx: &egui::Context) {
        if self.page != page {
            self.page = page;
            self.page_time = ctx.input(|i| i.time);
            ctx.request_repaint();
        }
    }

    fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.dark = !self.dark;
        self.settings.dark = self.dark;
        self.palette = palette(self.settings.theme.current(self.dark), self.dark);
        install(ctx, self.dark, &self.palette);
        self.settings.save();
        ctx.request_repaint();
    }

    pub(crate) fn open_table(&mut self) {
        if self.job.is_some() {
            self.toast(
                self.t("请等待当前任务完成", "Wait for the current task")
                    .to_string(),
                true,
            );
            return;
        }
        if self.disk().is_none() {
            return;
        }
        self.dialog = Dialog::Table;
        self.table = None;
        self.table_loading = true;
        if let Some(disk) = self.disk() {
            let device = disk.path.clone();
            self.start_job(
                JobKind::Table,
                "table".into(),
                "table",
                json!({ "device": device }),
            );
        }
    }

    pub(crate) fn open_smart(&mut self, disk_index: usize) {
        self.smart = None;
        self.smart_loading = true;
        if let Some(disk) = self.disks.get(disk_index) {
            let device = disk.path.clone();
            let label = disk.name.clone();
            self.start_job(JobKind::Smart, label, "smart", json!({ "device": device }));
        }
    }

    pub(crate) fn open_scan(&mut self) {
        if self.job.is_some() {
            self.toast(
                self.t("请等待当前任务完成", "Wait for the current task")
                    .to_string(),
                true,
            );
            return;
        }
        self.scan = None;
        self.scan_loading = true;
        if let Some(disk) = self.disk() {
            let device = disk.path.clone();
            self.scan_disk = device.clone();
            self.start_job(
                JobKind::Scan,
                "scan".into(),
                "scan",
                json!({
                    "device": device,
                    "limit_mb": if self.quick_scan { 256 } else { 2048 },
                }),
            );
        }
    }

    pub(crate) fn request_delete(&mut self, number: u32) {
        if let Some(disk) = self.disk() {
            let device = disk.path.clone();
            let label = format!("{} {}", self.t("删除分区", "Delete partition"), number);
            self.dialog = Dialog::None;
            self.start_job(
                JobKind::Delete,
                label,
                "delete",
                json!({ "device": device, "number": number }),
            );
        }
    }

    pub(crate) fn request_create(&mut self) {
        let Some(disk) = self.disk().cloned() else {
            return;
        };
        let used: u64 = disk.partitions.iter().map(|p| p.size).sum();
        let free = disk.size.saturating_sub(used);
        let size = match parse_size(&self.new_size) {
            Ok(size) if size > 0 => size.min(free),
            _ => free,
        };
        let fs = crate::ops::FILESYSTEMS
            .get(self.new_fs)
            .copied()
            .unwrap_or("ext4");
        let device = disk.path.clone();
        let label = format!("{} {}", self.t("新建分区", "New partition"), fs);
        self.dialog = Dialog::None;
        self.start_job(
            JobKind::Create,
            label,
            "create",
            json!({
                "device": device,
                "size_bytes": size,
                "fstype": fs,
                "label": self.new_label.trim(),
            }),
        );
    }

    pub(crate) fn request_format(&mut self, number: u32) {
        let Some(disk) = self.disk().cloned() else {
            return;
        };
        let partition_path = disk
            .partitions
            .iter()
            .find(|p| p.number == number)
            .map(|p| p.path.clone());
        let Some(path) = partition_path else { return };
        let fs = crate::ops::FILESYSTEMS
            .get(self.format_fs)
            .copied()
            .unwrap_or("ext4");
        self.dialog = Dialog::None;
        self.start_job(
            JobKind::Format,
            format!("{} {}", self.t("格式化", "Format"), fs),
            "format",
            json!({ "device": path, "fstype": fs, "label": self.format_label.trim() }),
        );
    }

    pub(crate) fn request_backup(&mut self) {
        let Some(disk) = self.disk().cloned() else {
            return;
        };
        let device = disk.path.clone();
        let name = disk.name.clone();
        let path = expand_home(&self.backup_path);
        self.dialog = Dialog::None;
        self.start_job(
            JobKind::Backup,
            name,
            "backup",
            json!({ "device": device, "path": path }),
        );
    }

    pub(crate) fn request_restore(&mut self) {
        if self.restore_confirm.trim() != "ERASE" {
            self.toast(
                self.t("请输入 ERASE 以确认", "Type ERASE to confirm")
                    .to_string(),
                true,
            );
            return;
        }
        let Some(disk) = self.disk().cloned() else {
            return;
        };
        let device = disk.path.clone();
        let path = expand_home(&self.restore_path);
        self.dialog = Dialog::None;
        self.start_job(
            JobKind::Restore,
            disk.name.clone(),
            "restore",
            json!({ "device": device, "path": path, "confirm": "ERASE" }),
        );
    }
}

impl eframe::App for LinHexApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_jobs(&ctx);
        if self.page_time == 0.0 {
            self.page_time = ctx.input(|i| i.time);
        }
        self.handle_shortcuts(&ctx);

        let palette = self.palette;
        egui::Panel::left("rail")
            .resizable(false)
            .show_separator_line(false)
            .exact_size(96.0)
            .frame(
                Frame::new()
                    .fill(palette.surface_container_low)
                    .inner_margin(Margin::symmetric(10, 12)),
            )
            .show(ui, |ui| self.rail(ui));

        egui::Panel::top("topbar")
            .resizable(false)
            .show_separator_line(false)
            .exact_size(70.0)
            .frame(
                Frame::new()
                    .fill(palette.surface)
                    .inner_margin(Margin::symmetric(24, 10)),
            )
            .show(ui, |ui| self.top_bar(ui));

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.surface)
                    .inner_margin(Margin::symmetric(26, 16)),
            )
            .show(ui, |ui| {
                if self.page == Page::Hex {
                    self.page_content(ui);
                } else {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width().max(600.0));
                            let now = ctx.input(|i| i.time);
                            let t = ((now - self.page_time) / 0.28).clamp(0.0, 1.0) as f32;
                            if t < 1.0 {
                                ctx.request_repaint();
                            }
                            ui.set_opacity(0.2 + 0.8 * t);
                            ui.add_space((1.0 - t) * 10.0);
                            self.page_content(ui);
                        });
                }
            });

        self.show_toast(&ctx);
        self.show_dialog(&ctx);
    }
}

impl LinHexApp {
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) && !matches!(self.dialog, Dialog::None) {
                self.dialog = Dialog::None;
            }
            return;
        }
        let (command, pressed) = ctx.input(|i| {
            let keys: Vec<Key> = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::R,
                Key::D,
                Key::T,
                Key::N,
                Key::Q,
                Key::Escape,
            ]
            .into_iter()
            .filter(|key| i.key_pressed(*key))
            .collect();
            (i.modifiers.command, keys)
        });
        if !command {
            if pressed.contains(&Key::Escape) {
                self.dialog = Dialog::None;
            }
            return;
        }
        for key in pressed {
            match key {
                Key::Num1 => self.set_page(Page::Overview, ctx),
                Key::Num2 => self.set_page(Page::Partitions, ctx),
                Key::Num3 => self.set_page(Page::Tools, ctx),
                Key::Num4 => self.set_page(Page::Health, ctx),
                Key::Num5 => self.set_page(Page::Hex, ctx),
                Key::Num6 => self.set_page(Page::Theme, ctx),
                Key::Num7 => self.set_page(Page::About, ctx),
                Key::Num8 => self.set_page(Page::Recover, ctx),
                Key::R => self.refresh(),
                Key::D => self.toggle_theme(ctx),
                Key::T if self.page != Page::Hex => self.open_table(),
                Key::N if self.page != Page::Hex && !self.disks.is_empty() => {
                    self.dialog = Dialog::NewPartition
                }
                Key::Q => ctx.send_viewport_cmd(ViewportCommand::Close),
                _ => {}
            }
        }
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        ui.horizontal_centered(|ui| {
            let (logo_rect, response) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
            if let Some(logo) = &self.logo {
                let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                let scale = 1.0
                    + 0.03
                        * ui.ctx().animate_bool_with_time(
                            response.id.with("logo-hover"),
                            response.hovered(),
                            0.2,
                        );
                let rect = Rect::from_center_size(logo_rect.center(), logo_rect.size() * scale);
                ui.painter().image(logo.id(), rect, uv, Color32::WHITE);
            } else {
                ui.painter()
                    .circle_filled(logo_rect.center(), 20.0, palette.primary_container);
                paint_centered(
                    ui.painter(),
                    logo_rect.center(),
                    24.0,
                    Icon::Disk,
                    palette.on_primary_container,
                );
            }
            ui.add_space(10.0);
            ui.vertical(|ui| {
                display(ui, "LinHex", 20.0, palette.on_surface);
                ui.add_space(-3.0);
                label(
                    ui,
                    self.t("磁盘与分区管理器", "Disk & partition manager"),
                    11.0,
                    palette.on_surface_variant,
                );
            });
            ui.add_space(28.0);
            ui.vertical(|ui| {
                ui.add_space(2.0);
                strong(
                    ui,
                    match self.page {
                        Page::Overview => self.t("概览", "Overview"),
                        Page::Partitions => self.t("分区", "Partitions"),
                        Page::Tools => self.t("工具", "Tools"),
                        Page::Health => self.t("健康", "Health"),
                        Page::Recover => self.t("文件恢复", "File recovery"),
                        Page::Hex => self.t("十六进制", "Hex editor"),
                        Page::Theme => self.t("外观", "Appearance"),
                        Page::About => self.t("关于", "About"),
                    },
                    14.0,
                    palette.on_surface,
                );
                label(
                    ui,
                    if self.loading {
                        self.t("正在刷新磁盘信息…", "Refreshing disks…")
                    } else {
                        self.t(
                            "本地磁盘 · 无云端数据",
                            "Local disks · nothing leaves the machine",
                        )
                    },
                    11.0,
                    palette.on_surface_variant,
                );
            });

            if let Some(job) = &self.job {
                ui.add_space(10.0);
                ui.spinner();
                label(
                    ui,
                    format!("{}…", job.label),
                    11.0,
                    palette.on_surface_variant,
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(
                    ui,
                    &palette,
                    if self.dark { Icon::Sun } else { Icon::Moon },
                    true,
                )
                .on_hover_text(self.t("切换明暗主题", "Toggle theme"))
                .clicked()
                {
                    self.toggle_theme(ui.ctx());
                }
                if icon_button(ui, &palette, Icon::Refresh, !self.loading)
                    .on_hover_text(self.t("刷新", "Refresh"))
                    .clicked()
                {
                    self.refresh();
                }
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(56.0, 34.0), Sense::click());
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                let hover = ui.ctx().animate_bool_with_time(
                    response.id.with("hover"),
                    response.hovered(),
                    0.16,
                );
                let press = ui.ctx().animate_bool_with_time(
                    response.id.with("press"),
                    response.is_pointer_button_down_on(),
                    0.08,
                );
                let rect =
                    Rect::from_center_size(rect.center(), rect.size() * (1.0 - 0.04 * press));
                ui.painter().rect_filled(
                    rect,
                    16.0,
                    mix(
                        palette.surface_container_high,
                        palette.primary_container,
                        hover,
                    ),
                );
                ui.painter().rect_stroke(
                    rect,
                    16.0,
                    Stroke::new(
                        1.0,
                        alpha(palette.outline_variant, (120.0 + 80.0 * hover) as u8),
                    ),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    match self.lang {
                        Lang::Zh => "EN",
                        Lang::En => "中",
                    },
                    FontId::proportional(12.0),
                    mix(
                        palette.on_surface_variant,
                        palette.on_primary_container,
                        hover,
                    ),
                );
                if response.clicked() {
                    self.lang = match self.lang {
                        Lang::Zh => Lang::En,
                        Lang::En => Lang::Zh,
                    };
                    self.settings.lang_zh = self.lang == Lang::Zh;
                    self.settings.save();
                }
                ui.add_space(6.0);
                let root = privileged::is_root();
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                ui.painter().circle_filled(
                    dot.center(),
                    4.0,
                    if root {
                        palette.success
                    } else {
                        palette.outline
                    },
                );
                label(
                    ui,
                    if root {
                        self.t("管理员", "root")
                    } else {
                        self.t("需要授权", "pkexec")
                    },
                    11.0,
                    palette.on_surface_variant,
                );
            });
        });
    }

    fn rail(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        let pages = [
            (Page::Overview, Icon::Disk, self.t("概览", "Overview")),
            (
                Page::Partitions,
                Icon::Partitions,
                self.t("分区", "Partitions"),
            ),
            (Page::Tools, Icon::Tools, self.t("工具", "Tools")),
            (Page::Health, Icon::Health, self.t("健康", "Health")),
            (Page::Theme, Icon::Palette, self.t("外观", "Theme")),
            (Page::About, Icon::Info, self.t("关于", "About")),
        ];
        let ctx = ui.ctx().clone();
        ui.vertical_centered(|ui| {
            ui.add_space(6.0);
            for (page, icon, title) in pages {
                let selected = self.page == page
                    || (page == Page::Tools && matches!(self.page, Page::Hex | Page::Recover));
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(76.0, 66.0), Sense::click());
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                let progress = ctx.animate_bool_with_time(response.id.with("page"), selected, 0.22);
                let hover =
                    ctx.animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.16);
                let press = ctx.animate_bool_with_time(
                    response.id.with("press"),
                    response.is_pointer_button_down_on(),
                    0.08,
                );
                let painter = ui.painter();
                let pill = Rect::from_center_size(rect.center(), Vec2::new(72.0, 58.0));
                if progress > 0.01 || hover > 0.01 {
                    painter.rect_filled(
                        pill,
                        18.0,
                        mix(
                            alpha(palette.on_surface, (20.0 * hover) as u8),
                            palette.primary_container,
                            progress,
                        ),
                    );
                    if progress > 0.01 {
                        painter.rect_stroke(
                            pill,
                            18.0,
                            Stroke::new(1.2, alpha(palette.primary, (150.0 * progress) as u8)),
                            StrokeKind::Inside,
                        );
                        let bar_h = 18.0 + 10.0 * progress;
                        painter.rect_filled(
                            Rect::from_center_size(
                                Pos2::new(pill.left() + 6.0, pill.center().y),
                                Vec2::new(3.0, bar_h),
                            ),
                            2.0,
                            palette.primary,
                        );
                    }
                }
                if press > 0.01 {
                    painter.circle_filled(
                        rect.center(),
                        20.0 + 10.0 * press,
                        alpha(palette.on_surface, (26.0 * press) as u8),
                    );
                }
                let color = if selected {
                    palette.on_primary_container
                } else {
                    mix(
                        palette.on_surface_variant,
                        palette.on_surface,
                        (0.5 * hover).clamp(0.0, 1.0),
                    )
                };
                let icon_size = 23.0 + 2.0 * progress + 1.5 * hover - 2.0 * press;
                paint_centered(
                    painter,
                    rect.center() - Vec2::new(0.0, 9.0 - 1.0 * progress - hover),
                    icon_size,
                    icon,
                    color,
                );
                painter.text(
                    rect.center() + Vec2::new(0.0, 18.0),
                    Align2::CENTER_CENTER,
                    title,
                    if selected {
                        FontId::new(10.0, semibold_family())
                    } else {
                        FontId::proportional(10.0)
                    },
                    color,
                );
                if response.clicked() {
                    self.set_page(page, &ctx);
                }
            }
            ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                ui.add_space(4.0);
                label(
                    ui,
                    self.t(
                        concat!("v", env!("CARGO_PKG_VERSION")),
                        concat!("v", env!("CARGO_PKG_VERSION")),
                    ),
                    10.0,
                    palette.on_surface_variant,
                );
            });
        });
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some(toast) = self.toast.clone() else {
            return;
        };
        let palette = self.palette;
        let age = self.now() - toast.at;
        let progress = (age / 0.22).clamp(0.0, 1.0) as f32;
        let offset = (1.0 - progress) * 60.0;
        egui::Area::new(Id::unique("toast"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -26.0 + offset))
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(if toast.error {
                        palette.error_container
                    } else {
                        palette.inverse_surface
                    })
                    .corner_radius(16)
                    .inner_margin(Margin::symmetric(18, 12))
                    .shadow(Shadow {
                        offset: [0, 4],
                        blur: 20,
                        spread: 0,
                        color: Color32::from_black_alpha(90),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            paint_centered(
                                ui.painter(),
                                ui.cursor().left_top() + Vec2::new(9.0, 9.0),
                                18.0,
                                if toast.error {
                                    Icon::Warning
                                } else {
                                    Icon::Check
                                },
                                if toast.error {
                                    palette.on_error_container
                                } else {
                                    palette.on_inverse_surface
                                },
                            );
                            ui.add_space(28.0);
                            label(
                                ui,
                                &toast.text,
                                12.0,
                                if toast.error {
                                    palette.on_error_container
                                } else {
                                    palette.on_inverse_surface
                                },
                            );
                        });
                    });
            });
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    fn show_dialog(&mut self, ctx: &egui::Context) {
        if matches!(self.dialog, Dialog::None) {
            ctx.animate_bool_with_time(Id::unique("dialog-anim"), false, 0.18);
            self.dialog_anim = 0.0;
            return;
        }
        let palette = self.palette;
        let anim = ctx.animate_bool_with_time(Id::unique("dialog-anim"), true, 0.18);
        let frame = Frame::new()
            .fill(palette.surface_container_high)
            .corner_radius(28)
            .inner_margin(Margin::same(24))
            .stroke(Stroke::new(1.0, palette.outline_variant))
            .shadow(Shadow {
                offset: [0, 8],
                blur: 36,
                spread: 0,
                color: Color32::from_black_alpha(120),
            });
        let mut close = false;
        let response = Modal::new(Id::unique("linhex-dialog"))
            .frame(frame)
            .backdrop_color(alpha(palette.scrim, (170.0 * anim) as u8))
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui.set_opacity(anim);
                match self.dialog.clone() {
                    Dialog::NewPartition => self.dialog_new(ui, &mut close),
                    Dialog::Delete { number } => self.dialog_delete(ui, number, &mut close),
                    Dialog::Format { number } => self.dialog_format(ui, number, &mut close),
                    Dialog::Backup => self.dialog_backup(ui, &mut close),
                    Dialog::Restore => self.dialog_restore(ui, &mut close),
                    Dialog::Table => self.dialog_table(ui, &mut close),
                    Dialog::Shortcuts => self.dialog_shortcuts(ui, &mut close),
                    Dialog::None => {}
                }
            });
        if response.backdrop_response.clicked() {
            close = true;
        }
        if close {
            self.dialog = Dialog::None;
        }
        let _ = self.dialog_anim;
        ctx.request_repaint();
    }
}

fn expand_home(path: &str) -> String {
    let trimmed = path.trim();
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return format!("{}/{}", home.to_string_lossy(), rest);
        }
    }
    trimmed.to_string()
}

fn table_from_json(value: &Value) -> TableInfo {
    let mut info = TableInfo {
        kind: value
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string(),
        sector_size: value
            .get("sector_size")
            .and_then(Value::as_u64)
            .unwrap_or(512),
        disk_size: value.get("disk_size").and_then(Value::as_u64).unwrap_or(0),
        header_crc_ok: value.get("header_crc_ok").and_then(Value::as_bool),
        entries_crc_ok: value.get("entries_crc_ok").and_then(Value::as_bool),
        entries: Vec::new(),
        warnings: value
            .get("warnings")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
    };
    if let Some(entries) = value.get("entries").and_then(Value::as_array) {
        for entry in entries {
            info.entries.push(crate::model::TableEntry {
                index: entry.get("index").and_then(Value::as_u64).unwrap_or(0) as u32,
                start_lba: entry.get("start_lba").and_then(Value::as_u64).unwrap_or(0),
                end_lba: entry.get("end_lba").and_then(Value::as_u64).unwrap_or(0),
                sectors: entry.get("sectors").and_then(Value::as_u64).unwrap_or(0),
                type_guid: entry
                    .get("type_guid")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                type_name: entry
                    .get("type_name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                unique_guid: entry
                    .get("unique_guid")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                name: entry
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                attributes: entry.get("attributes").and_then(Value::as_u64).unwrap_or(0),
                bootable: false,
            });
        }
    }
    info
}

fn smart_from_json(value: &Value) -> Smart {
    Smart {
        model: value
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        serial: value
            .get("serial")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        protocol: value
            .get("protocol")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        passed: value.get("passed").and_then(Value::as_bool),
        temperature_c: value.get("temperature_c").and_then(Value::as_f64),
        power_on_hours: value.get("power_on_hours").and_then(Value::as_u64),
        power_cycles: value.get("power_cycles").and_then(Value::as_u64),
        reallocated: value.get("reallocated").and_then(Value::as_u64),
        pending: value.get("pending").and_then(Value::as_u64),
        wear_level: value.get("wear_level").and_then(Value::as_f64),
        attributes: value
            .get("attributes")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| crate::model::SmartAttribute {
                        id: item.get("id").and_then(Value::as_u64).unwrap_or(0) as u32,
                        name: item
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        value: item.get("value").and_then(Value::as_i64).unwrap_or(0),
                        worst: item.get("worst").and_then(Value::as_i64).unwrap_or(0),
                        threshold: item.get("threshold").and_then(Value::as_i64).unwrap_or(0),
                        raw: item
                            .get("raw")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        raw_json: String::new(),
        error: String::new(),
    }
}

fn file_scan_from_json(value: &Value) -> crate::model::FileScanReport {
    crate::model::FileScanReport {
        device: value
            .get("device")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        start: value.get("start").and_then(Value::as_u64).unwrap_or(0),
        length: value.get("length").and_then(Value::as_u64).unwrap_or(0),
        scanned_bytes: value
            .get("scanned_bytes")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        cluster_size: value
            .get("cluster_size")
            .and_then(Value::as_u64)
            .unwrap_or(4096),
        truncated: value
            .get("truncated")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        warnings: value
            .get("warnings")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        files: value
            .get("files")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| crate::model::FileHit {
                        index: item.get("index").and_then(Value::as_u64).unwrap_or(0) as usize,
                        name: item
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        kind: item
                            .get("kind")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        extension: item
                            .get("extension")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        offset: item.get("offset").and_then(Value::as_u64).unwrap_or(0),
                        size: item.get("size").and_then(Value::as_u64),
                        sector: item.get("sector").and_then(Value::as_u64).unwrap_or(0),
                        cluster: item.get("cluster").and_then(Value::as_u64).unwrap_or(0),
                        cluster_size: item
                            .get("cluster_size")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        confidence: item
                            .get("confidence")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        preview: item
                            .get("preview")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        signature: item
                            .get("signature")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        entropy: item.get("entropy").and_then(Value::as_f64).unwrap_or(0.0),
                        method: item
                            .get("method")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn scan_from_json(value: &Value) -> ScanReport {
    ScanReport {
        device: value
            .get("device")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        scanned_bytes: value
            .get("scanned_bytes")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        candidates: value
            .get("candidates")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| crate::model::ScanCandidate {
                        offset: item.get("offset").and_then(Value::as_u64).unwrap_or(0),
                        fs: item
                            .get("fs")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                        size: item.get("size").and_then(Value::as_u64),
                        detail: item
                            .get("detail")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        warnings: Vec::new(),
    }
}
