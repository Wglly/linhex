//! Modal dialogs: new partition, delete, format, backup, restore, table, shortcuts.

use eframe::egui::{self, Align, Layout, RichText, Ui, Vec2};

use crate::model::format_bytes;
use crate::ops::FILESYSTEMS;
use crate::ui::app::{Dialog, LinHexApp};
use crate::ui::icons::Icon;
use crate::ui::widgets::*;

impl LinHexApp {
    pub(crate) fn dialog_new(&mut self, ui: &mut Ui, close: &mut bool) {
        let palette = self.palette;
        let Some(disk) = self.disk().cloned() else {
            *close = true;
            return;
        };
        dialog_header(
            ui,
            &palette,
            self.t("新建分区", "New partition"),
            self.t(
                "写入操作会立即修改磁盘分区表，无法自动撤销。",
                "This writes the partition table immediately and cannot be undone.",
            ),
            close,
        );
        gap(ui, 12.0);
        let used: u64 = disk.partitions.iter().map(|p| p.size).sum();
        let free = disk.size.saturating_sub(used);
        let free_text = format!("{} {}", self.t("可用约", "free ≈"), format_bytes(free));
        label(
            ui,
            format!(
                "{} · {} · {}",
                disk.name,
                format_bytes(disk.size),
                free_text
            ),
            12.0,
            palette.on_surface_variant,
        );
        gap(ui, 12.0);
        let label_text = self
            .t(
                "大小（如 20G；max 或留空表示剩余空间）",
                "Size (e.g. 20G; max or empty = rest of disk)",
            )
            .to_string();
        let size_hint = self.t("20G", "20G").to_string();
        field(ui, &palette, &label_text, &mut self.new_size, &size_hint);
        gap(ui, 10.0);
        label(
            ui,
            self.t("文件系统", "Filesystem"),
            12.0,
            palette.on_surface_variant,
        );
        gap(ui, 4.0);
        ui.horizontal_wrapped(|ui| {
            for (index, fs) in FILESYSTEMS.iter().enumerate() {
                if chip(ui, &palette, fs, self.new_fs == index).clicked() {
                    self.new_fs = index;
                }
            }
        });
        gap(ui, 10.0);
        let label_hint = self.t("卷标（可选）", "Label (optional)").to_string();
        field(ui, &palette, &label_hint, &mut self.new_label, "DATA");
        gap(ui, 16.0);
        dialog_footer(ui, &palette, |ui| {
            if button(
                ui,
                &palette,
                self.t("取消", "Cancel"),
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
            if button_with_icon(
                ui,
                &palette,
                self.t("创建", "Create"),
                Some(Icon::Plus),
                ButtonKind::Filled,
                self.job.is_none(),
            )
            .clicked()
            {
                self.request_create();
            }
        });
    }

    pub(crate) fn dialog_delete(&mut self, ui: &mut Ui, number: u32, close: &mut bool) {
        let palette = self.palette;
        let Some(disk) = self.disk().cloned() else {
            *close = true;
            return;
        };
        let Some(partition) = disk.partition(number).cloned() else {
            *close = true;
            return;
        };
        dialog_header(
            ui,
            &palette,
            self.t("删除分区", "Delete partition"),
            self.t(
                "分区表中的条目会被删除，分区内的数据将不再可达。",
                "The entry is removed and its data becomes unreachable.",
            ),
            close,
        );
        gap(ui, 12.0);
        danger_banner(
            ui,
            &palette,
            &format!(
                "{} {} · {} · {}",
                self.t("即将删除", "Deleting"),
                partition.path,
                format_bytes(partition.size),
                partition.fs_label()
            ),
        );
        gap(ui, 12.0);
        label(
            ui,
            if partition.mounted() {
                self.t(
                    "该分区已挂载，工具会拒绝操作。",
                    "This partition is mounted; the helper will refuse.",
                )
            } else {
                self.t("建议先备份重要数据。", "Back up important data first.")
            },
            12.0,
            palette.on_surface_variant,
        );
        gap(ui, 16.0);
        dialog_footer(ui, &palette, |ui| {
            if button(
                ui,
                &palette,
                self.t("取消", "Cancel"),
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
            if button_with_icon(
                ui,
                &palette,
                self.t("删除分区", "Delete"),
                Some(Icon::Trash),
                ButtonKind::Danger,
                self.job.is_none() && !partition.mounted(),
            )
            .clicked()
            {
                self.request_delete(number);
            }
        });
    }

    pub(crate) fn dialog_format(&mut self, ui: &mut Ui, number: u32, close: &mut bool) {
        let palette = self.palette;
        let Some(disk) = self.disk().cloned() else {
            *close = true;
            return;
        };
        let Some(partition) = disk.partition(number).cloned() else {
            *close = true;
            return;
        };
        dialog_header(
            ui,
            &palette,
            self.t("格式化分区", "Format partition"),
            self.t(
                "wipefs + mkfs 会清除现有文件系统与签名。",
                "wipefs + mkfs removes the current filesystem and signatures.",
            ),
            close,
        );
        gap(ui, 12.0);
        danger_banner(
            ui,
            &palette,
            &format!(
                "{} · {} · {}",
                partition.path,
                format_bytes(partition.size),
                partition.fs_label()
            ),
        );
        gap(ui, 12.0);
        label(
            ui,
            self.t("目标文件系统", "Target filesystem"),
            12.0,
            palette.on_surface_variant,
        );
        gap(ui, 4.0);
        ui.horizontal_wrapped(|ui| {
            for (index, fs) in FILESYSTEMS.iter().enumerate() {
                if chip(ui, &palette, fs, self.format_fs == index).clicked() {
                    self.format_fs = index;
                }
            }
        });
        gap(ui, 10.0);
        let label_hint = self.t("卷标（可选）", "Label (optional)").to_string();
        field(ui, &palette, &label_hint, &mut self.format_label, "LINHEX");
        gap(ui, 16.0);
        dialog_footer(ui, &palette, |ui| {
            if button(
                ui,
                &palette,
                self.t("取消", "Cancel"),
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
            if button_with_icon(
                ui,
                &palette,
                self.t("格式化", "Format"),
                Some(Icon::Format),
                ButtonKind::Danger,
                self.job.is_none() && !partition.mounted(),
            )
            .clicked()
            {
                self.request_format(number);
            }
        });
    }

    pub(crate) fn dialog_backup(&mut self, ui: &mut Ui, close: &mut bool) {
        let palette = self.palette;
        let Some(disk) = self.disk().cloned() else {
            *close = true;
            return;
        };
        dialog_header(
            ui,
            &palette,
            self.t("备份磁盘镜像", "Back up disk image"),
            self.t(
                "逐字节读取整块磁盘并写入镜像文件，磁盘需要可读。",
                "Reads the whole block device and writes a raw image file.",
            ),
            close,
        );
        gap(ui, 12.0);
        label(
            ui,
            format!(
                "{} · {} · {}",
                disk.path,
                format_bytes(disk.size),
                self.t("只读操作", "read-only")
            ),
            12.0,
            palette.on_surface_variant,
        );
        gap(ui, 12.0);
        let path_label = self.t("镜像输出路径", "Output image path").to_string();
        field(
            ui,
            &palette,
            &path_label,
            &mut self.backup_path,
            "/home/user/disk.img",
        );
        gap(ui, 8.0);
        muted(
            ui,
            self.t(
                "镜像大小与磁盘相同，请确保目标文件系统有足够空间。",
                "The image is as large as the disk; ensure enough free space.",
            ),
            &palette,
        );
        gap(ui, 16.0);
        dialog_footer(ui, &palette, |ui| {
            if button(
                ui,
                &palette,
                self.t("取消", "Cancel"),
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
            if button_with_icon(
                ui,
                &palette,
                self.t("开始备份", "Start backup"),
                Some(Icon::Backup),
                ButtonKind::Filled,
                self.job.is_none() && !self.backup_path.trim().is_empty(),
            )
            .clicked()
            {
                self.request_backup();
            }
        });
    }

    pub(crate) fn dialog_restore(&mut self, ui: &mut Ui, close: &mut bool) {
        let palette = self.palette;
        let Some(disk) = self.disk().cloned() else {
            *close = true;
            return;
        };
        dialog_header(
            ui,
            &palette,
            self.t("从镜像恢复", "Restore image"),
            self.t(
                "这是破坏性操作：目标磁盘当前内容会被完整覆盖。",
                "Destructive: the target disk is completely overwritten.",
            ),
            close,
        );
        gap(ui, 12.0);
        danger_banner(
            ui,
            &palette,
            &format!("{}  {}", self.t("目标：", "Target:"), disk.path),
        );
        gap(ui, 12.0);
        let path_label = self.t("镜像路径", "Image path").to_string();
        field(
            ui,
            &palette,
            &path_label,
            &mut self.restore_path,
            "/home/user/disk.img",
        );
        gap(ui, 10.0);
        let confirm_label = self
            .t("输入 ERASE 以确认", "Type ERASE to confirm")
            .to_string();
        field(
            ui,
            &palette,
            &confirm_label,
            &mut self.restore_confirm,
            "ERASE",
        );
        gap(ui, 16.0);
        dialog_footer(ui, &palette, |ui| {
            if button(
                ui,
                &palette,
                self.t("取消", "Cancel"),
                ButtonKind::Text,
                true,
            )
            .clicked()
            {
                *close = true;
            }
            if button_with_icon(
                ui,
                &palette,
                self.t("覆盖并恢复", "Overwrite & restore"),
                Some(Icon::Restore),
                ButtonKind::Danger,
                self.job.is_none()
                    && self.restore_confirm.trim() == "ERASE"
                    && !self.restore_path.trim().is_empty(),
            )
            .clicked()
            {
                self.request_restore();
            }
        });
    }

    pub(crate) fn dialog_table(&mut self, ui: &mut Ui, close: &mut bool) {
        let palette = self.palette;
        let disk_name = self
            .disk()
            .map(|d| d.path.clone())
            .unwrap_or_else(|| "—".into());
        dialog_header(
            ui,
            &palette,
            self.t("分区表", "Partition table"),
            &format!(
                "{} · {}",
                disk_name,
                self.t(
                    "GPT/MBR 由 LinHex 直接解析，CRC 同时校验",
                    "Parsed by LinHex itself, including CRC verification"
                )
            ),
            close,
        );
        gap(ui, 12.0);
        if self.table_loading {
            ui.horizontal(|ui| {
                ui.spinner();
                muted(
                    ui,
                    self.t("正在读取分区表…", "Reading partition table…"),
                    &palette,
                );
            });
            return;
        }
        let Some(table) = self.table.clone() else {
            muted(ui, self.t("尚未读取。", "Not loaded yet."), &palette);
            return;
        };
        ui.horizontal(|ui| {
            badge(
                ui,
                &palette,
                &table.kind.to_uppercase(),
                palette.on_secondary_container,
                palette.secondary_container,
            );
            if let Some(ok) = table.header_crc_ok {
                badge(
                    ui,
                    &palette,
                    if ok {
                        "header CRC ok"
                    } else {
                        "header CRC bad"
                    },
                    palette.on_surface,
                    if ok {
                        palette.primary_container
                    } else {
                        palette.error_container
                    },
                );
            }
            if let Some(ok) = table.entries_crc_ok {
                badge(
                    ui,
                    &palette,
                    if ok {
                        "entries CRC ok"
                    } else {
                        "entries CRC bad"
                    },
                    palette.on_surface,
                    if ok {
                        palette.primary_container
                    } else {
                        palette.error_container
                    },
                );
            }
        });
        if !table.warnings.is_empty() {
            gap(ui, 8.0);
            for warning in &table.warnings {
                label(ui, format!("• {warning}"), 11.0, palette.warning);
            }
        }
        gap(ui, 10.0);
        egui::ScrollArea::vertical()
            .max_height(260.0)
            .show(ui, |ui| {
                egui::Grid::new("table-entries")
                    .num_columns(5)
                    .spacing([16.0, 6.0])
                    .show(ui, |ui| {
                        for title in ["#", "Start (LBA)", "Size", "Type", "Name"] {
                            label(ui, title, 10.0, palette.on_surface_variant);
                        }
                        ui.end_row();
                        for entry in &table.entries {
                            label(ui, entry.index.to_string(), 11.0, palette.on_surface);
                            label(ui, entry.start_lba.to_string(), 11.0, palette.on_surface);
                            label(
                                ui,
                                format_bytes(entry.size_bytes(table.sector_size)),
                                11.0,
                                palette.on_surface,
                            );
                            label(
                                ui,
                                &if entry.type_name.is_empty() {
                                    entry.type_guid.clone()
                                } else {
                                    entry.type_name.clone()
                                },
                                11.0,
                                palette.on_surface_variant,
                            );
                            label(
                                ui,
                                if entry.name.is_empty() {
                                    "—"
                                } else {
                                    entry.name.as_str()
                                },
                                11.0,
                                palette.on_surface_variant,
                            );
                            ui.end_row();
                        }
                    });
            });
        gap(ui, 12.0);
        dialog_footer(ui, &palette, |ui| {
            if button(
                ui,
                &palette,
                self.t("关闭", "Close"),
                ButtonKind::Filled,
                true,
            )
            .clicked()
            {
                *close = true;
            }
        });
    }

    pub(crate) fn dialog_shortcuts(&mut self, ui: &mut Ui, close: &mut bool) {
        let palette = self.palette;
        dialog_header(
            ui,
            &palette,
            self.t("快捷键", "Shortcuts"),
            self.t(
                "键盘导航与常用操作",
                "Keyboard navigation and common actions",
            ),
            close,
        );
        gap(ui, 12.0);
        let rows = [
            ("Ctrl + 1…8", self.t("切换页面", "Switch page")),
            ("Ctrl + R", self.t("刷新磁盘", "Refresh disks")),
            (
                "Ctrl + S / O",
                self.t("保存 / 打开（十六进制页）", "Save / open (hex page)"),
            ),
            ("Ctrl + Z / Y", self.t("撤销 / 重做", "Undo / redo")),
            ("Ctrl + F / G", self.t("查找 / 跳转", "Find / goto")),
            (
                "Ctrl + C / V",
                self.t("复制 / 粘贴选区", "Copy / paste selection"),
            ),
            (
                "Tab",
                self.t("Hex / ASCII 模式切换", "Toggle hex / ASCII mode"),
            ),
            ("Ctrl + D", self.t("切换主题", "Toggle theme")),
            ("Ctrl + T", self.t("分区表", "Partition table")),
            ("Ctrl + N", self.t("新建分区", "New partition")),
            ("Ctrl + Q", self.t("退出", "Quit")),
            ("Esc", self.t("关闭对话框", "Close dialog")),
        ];
        egui::Grid::new("shortcuts")
            .num_columns(2)
            .spacing([28.0, 8.0])
            .show(ui, |ui| {
                for (key, action) in rows {
                    badge(
                        ui,
                        &palette,
                        key,
                        palette.on_surface,
                        palette.surface_container_highest,
                    );
                    label(ui, action, 12.0, palette.on_surface_variant);
                    ui.end_row();
                }
            });
        gap(ui, 12.0);
        dialog_footer(ui, &palette, |ui| {
            if button(
                ui,
                &palette,
                self.t("关闭", "Close"),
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

fn dialog_header(
    ui: &mut Ui,
    palette: &crate::ui::theme::Palette,
    title: &str,
    subtitle: &str,
    close: &mut bool,
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            display(ui, title, 22.0, palette.on_surface);
            gap(ui, 2.0);
            label(ui, subtitle, 12.0, palette.on_surface_variant);
        });
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if icon_button(ui, palette, Icon::Close, true).clicked() {
                *close = true;
            }
        });
    });
}

fn dialog_footer(ui: &mut Ui, palette: &crate::ui::theme::Palette, add: impl FnOnce(&mut Ui)) {
    gap(ui, 4.0);
    divider(ui, palette);
    ui.with_layout(Layout::right_to_left(Align::Center), add);
}

#[allow(dead_code)]
fn spacer() -> Vec2 {
    Vec2::new(8.0, 8.0)
}

#[allow(dead_code)]
fn rt(text: &str) -> RichText {
    RichText::new(text)
}

#[allow(dead_code)]
fn unused(_: Dialog, _: egui::Context) {}
