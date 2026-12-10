//! Page content for the five destinations in the navigation rail.

use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, Sense,
    Shadow, Stroke, StrokeKind, Ui, Vec2,
};

use crate::model::{format_bytes, format_bytes_short, Disk, Partition};
use crate::ui::app::{Dialog, JobKind, Lang, LinHexApp, Page};
use crate::ui::icons::{paint_centered, Icon};
use crate::ui::widgets::*;

impl LinHexApp {
    pub(crate) fn page_content(&mut self, ui: &mut Ui) {
        match self.page {
            Page::Overview => self.page_overview(ui),
            Page::Partitions => self.page_partitions(ui),
            Page::Tools => self.page_tools(ui),
            Page::Health => self.page_health(ui),
            Page::Recover => self.page_recover(ui),
            Page::Hex => self.page_hex(ui),
            Page::Theme => self.page_theme(ui),
            Page::About => self.page_about(ui),
        }
    }

    fn page_overview(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        let disk_count = self.disks.len();
        let total_capacity: u64 = self.disks.iter().map(|d| d.size).sum();
        let partition_count: usize = self.disks.iter().map(|d| d.partitions.len()).sum();
        let mounted: usize = self
            .disks
            .iter()
            .flat_map(|d| d.partitions.iter())
            .filter(|p| p.mounted())
            .count();

        if let Some(error) = self.error.clone() {
            danger_banner(ui, &palette, &error);
            gap(ui, 12.0);
        }

        section_header(
            ui,
            &palette,
            self.t("存储概览", "Storage overview"),
            self.t(
                "所有数据来自本机 lsblk / df / smartctl，不经过网络",
                "Everything is read locally from lsblk / df / smartctl",
            ),
        );
        gap(ui, 12.0);
        ui.columns(4, |columns| {
            metric_card(
                &mut columns[0],
                &palette,
                Icon::Disk,
                palette.primary,
                self.t("磁盘", "Disks"),
                &disk_count.to_string(),
                self.t("块设备", "block devices"),
            );
            metric_card(
                &mut columns[1],
                &palette,
                Icon::Partitions,
                palette.tertiary,
                self.t("总容量", "Capacity"),
                &format_bytes(total_capacity),
                self.t("所有磁盘", "all disks"),
            );
            metric_card(
                &mut columns[2],
                &palette,
                Icon::Scan,
                palette.secondary,
                self.t("分区", "Partitions"),
                &partition_count.to_string(),
                self.t("已识别", "detected"),
            );
            metric_card(
                &mut columns[3],
                &palette,
                Icon::Health,
                palette.success,
                self.t("已挂载", "Mounted"),
                &mounted.to_string(),
                self.t("正在使用", "in use"),
            );
        });

        gap(ui, 22.0);
        section_header(
            ui,
            &palette,
            self.t("磁盘", "Disks"),
            self.t(
                "点击卡片进入分区管理；所有写操作都需要管理员授权",
                "Open a disk to manage partitions; writes require authorization",
            ),
        );
        gap(ui, 10.0);

        if self.disks.is_empty() {
            if self.loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    muted(ui, self.t("正在扫描磁盘…", "Scanning disks…"), &palette);
                });
            } else {
                empty_state(
                    ui,
                    &palette,
                    Icon::Disk,
                    self.t("没有找到磁盘", "No disks found"),
                    self.t(
                        "请确认 util-linux 已安装并点击刷新",
                        "Check util-linux and refresh",
                    ),
                );
            }
            return;
        }

        let disks = self.disks.clone();
        let mut open_disk = None;
        for pair in disks.chunks(2) {
            ui.columns(2, |columns| {
                for (offset, disk) in pair.iter().enumerate() {
                    let index = disks.iter().position(|d| d.path == disk.path).unwrap_or(0);
                    if disk_card(&mut columns[offset], &palette, disk, self.lang).clicked() {
                        open_disk = Some(index);
                    }
                }
                if pair.len() == 1 {
                    columns[1].allocate_space(columns[1].available_size());
                }
            });
            gap(ui, 12.0);
        }
        if let Some(index) = open_disk {
            self.selected_disk = index;
            self.page = Page::Partitions;
            self.page_time = 0.0;
        }
    }

    fn page_partitions(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        if self.disks.is_empty() {
            empty_state(
                ui,
                &palette,
                Icon::Partitions,
                self.t("没有可管理的磁盘", "No disk to manage"),
                self.t("刷新后再试", "Refresh and try again"),
            );
            return;
        }
        section_header(
            ui,
            &palette,
            self.t("分区管理", "Partition management"),
            self.t(
                "读取自 lsblk；写入通过 sfdisk 与 pkexec 完成",
                "Read from lsblk; writes run through sfdisk under pkexec",
            ),
        );
        gap(ui, 10.0);

        let disks = self.disks.clone();
        ui.horizontal_wrapped(|ui| {
            for (index, disk) in disks.iter().enumerate() {
                let label = format!("{} · {}", disk.name, format_bytes_short(disk.size));
                if chip(ui, &palette, &label, index == self.selected_disk).clicked() {
                    self.selected_disk = index;
                    self.selected_partition = None;
                }
            }
        });
        gap(ui, 14.0);

        let Some(disk) = self.disk().cloned() else {
            return;
        };
        self.disk_header(ui, &disk);
        if disk.mounted() {
            gap(ui, 8.0);
            label(
                ui,
                self.t(
                    "该磁盘上有已挂载分区：新建/删除/格式化会被拒绝，请先卸载。",
                    "This disk has mounted partitions: create/delete/format are refused until unmounted.",
                ),
                11.0,
                palette.warning,
            );
        }
        gap(ui, 14.0);

        let mut open_table = false;
        let mut new_partition = false;
        let mut delete_partition = None;
        let mut format_partition = None;
        let mut select_partition = None;

        card(ui, &palette, |ui| {
            ui.horizontal(|ui| {
                strong(
                    ui,
                    self.t("分区列表", "Partitions"),
                    16.0,
                    palette.on_surface,
                );
                ui.add_space(8.0);
                badge(
                    ui,
                    &palette,
                    &format!("{}", disk.partitions.len()),
                    palette.on_secondary_container,
                    palette.secondary_container,
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button_with_icon(
                        ui,
                        &palette,
                        self.t("分区表", "Table"),
                        Some(Icon::Info),
                        ButtonKind::Text,
                        true,
                    )
                    .clicked()
                    {
                        open_table = true;
                    }
                    if button_with_icon(
                        ui,
                        &palette,
                        self.t("新建", "New"),
                        Some(Icon::Plus),
                        ButtonKind::Filled,
                        !self.loading && !disk.mounted(),
                    )
                    .clicked()
                    {
                        new_partition = true;
                    }
                });
            });
            gap(ui, 10.0);
            table_header(ui, &palette, self.lang);

            if disk.partitions.is_empty() {
                ui.add_space(18.0);
                ui.vertical_centered(|ui| {
                    paint_centered(
                        ui.painter(),
                        ui.cursor().center(),
                        1.0,
                        Icon::Partitions,
                        palette.outline,
                    );
                    ui.add_space(6.0);
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                    paint_centered(
                        ui.painter(),
                        rect.center(),
                        36.0,
                        Icon::Partitions,
                        palette.outline,
                    );
                    ui.add_space(6.0);
                    display(
                        ui,
                        self.t("尚未创建分区", "No partitions yet"),
                        16.0,
                        palette.on_surface,
                    );
                    muted(
                        ui,
                        self.t(
                            "点击“新建”创建第一个分区",
                            "Use New to create the first partition",
                        ),
                        &palette,
                    );
                    ui.add_space(16.0);
                });
            } else {
                for partition in &disk.partitions {
                    let selected = self.selected_partition == Some(partition.number);
                    let (row_clicked, action) =
                        partition_row(ui, &palette, partition, selected, self.lang);
                    if row_clicked {
                        select_partition = Some(partition.number);
                    }
                    match action {
                        Some(PartAction::Delete) => delete_partition = Some(partition.number),
                        Some(PartAction::Format) => format_partition = Some(partition.number),
                        None => {}
                    }
                }
            }
        });
        if let Some(number) = select_partition {
            self.selected_partition = Some(number);
        }
        if new_partition {
            self.new_size = String::new();
            self.new_fs = 0;
            self.new_label = String::new();
            self.dialog = Dialog::NewPartition;
        }
        if open_table {
            self.open_table();
        }
        if let Some(number) = delete_partition {
            self.dialog = Dialog::Delete { number };
        }
        if let Some(number) = format_partition {
            self.format_fs = 0;
            self.format_label = String::new();
            self.dialog = Dialog::Format { number };
        }

        gap(ui, 14.0);
        if let Some(partition) = self.selected_partition().cloned() {
            partition_details(ui, &palette, &partition, self.lang);
            gap(ui, 10.0);
            ui.horizontal(|ui| {
                if button_with_icon(
                    ui,
                    &palette,
                    self.t("格式化", "Format"),
                    Some(Icon::Format),
                    ButtonKind::Tonal,
                    !partition.mounted(),
                )
                .clicked()
                {
                    self.format_fs = 0;
                    self.format_label.clear();
                    self.dialog = Dialog::Format {
                        number: partition.number,
                    };
                }
                if button_with_icon(
                    ui,
                    &palette,
                    self.t("删除", "Delete"),
                    Some(Icon::Trash),
                    ButtonKind::Danger,
                    !partition.mounted(),
                )
                .clicked()
                {
                    self.dialog = Dialog::Delete {
                        number: partition.number,
                    };
                }
                if partition.mounted() {
                    muted(
                        ui,
                        self.t(
                            "分区已挂载：请先在文件管理器中卸载再操作",
                            "Mounted: unmount it before modifying",
                        ),
                        &palette,
                    );
                }
            });
        }
    }

    fn disk_header(&self, ui: &mut Ui, disk: &Disk) {
        let palette = self.palette;
        let used: u64 = disk.partitions.iter().map(|p| p.size).sum();
        let fraction = if disk.size > 0 {
            used as f32 / disk.size as f32
        } else {
            0.0
        };
        card(ui, &palette, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                ui.painter()
                    .circle_filled(rect.center(), 28.0, palette.primary_container);
                paint_centered(
                    ui.painter(),
                    rect.center(),
                    30.0,
                    Icon::Disk,
                    palette.on_primary_container,
                );
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        display(
                            ui,
                            if disk.model.is_empty() {
                                disk.name.clone()
                            } else {
                                disk.model.clone()
                            },
                            20.0,
                            palette.on_surface,
                        );
                        badge(
                            ui,
                            &palette,
                            &disk.table_kind.to_uppercase(),
                            palette.on_tertiary_container,
                            palette.tertiary_container,
                        );
                    });
                    label(
                        ui,
                        format!("{} · {}", disk.path, format_bytes(disk.size)),
                        12.0,
                        palette.on_surface_variant,
                    );
                    ui.add_space(4.0);
                    let mut details = Vec::new();
                    if !disk.serial.is_empty() {
                        details.push(format!("SN {}", disk.serial));
                    }
                    if !disk.transport.is_empty() {
                        details.push(disk.transport.to_uppercase());
                    }
                    details.push(if disk.rotational {
                        "HDD".into()
                    } else {
                        "SSD".into()
                    });
                    label(ui, details.join("  ·  "), 11.0, palette.on_surface_variant);
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    donut(
                        ui,
                        &palette,
                        92.0,
                        fraction,
                        &format!("{:.0}%", fraction * 100.0),
                        self.t("已分配", "allocated"),
                    );
                });
            });
        });
    }

    fn page_tools(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        section_header(
            ui,
            &palette,
            self.t("工具箱", "Toolbox"),
            self.t(
                "底层编辑、文件恢复、镜像备份与诊断；全部为本地操作",
                "Low-level editing, file recovery, imaging and diagnostics — all local",
            ),
        );
        gap(ui, 14.0);
        ui.columns(2, |columns| {
            card(&mut columns[0], &palette, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    ui.painter()
                        .circle_filled(rect.center(), 19.0, alpha(palette.primary, 42));
                    paint_centered(
                        ui.painter(),
                        rect.center(),
                        21.0,
                        Icon::Hex,
                        palette.primary,
                    );
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        strong(
                            ui,
                            self.t("十六进制编辑器", "Hex editor"),
                            16.0,
                            palette.on_surface,
                        );
                        label(
                            ui,
                            self.t("文件 / 镜像 / 原始磁盘", "Files / images / raw disks"),
                            10.0,
                            palette.on_surface_variant,
                        );
                    });
                });
                gap(ui, 8.0);
                label(
                    ui,
                    self.t(
                        "Hex、ASCII、UTF-16 视图；XOR/ADD/移位/转码、XOR 分析、校验和与数据检查器。",
                        "Hex, ASCII and UTF-16 views; XOR/ADD/shift/transcode, XOR analysis, checksums and inspector.",
                    ),
                    12.0,
                    palette.on_surface_variant,
                );
                gap(ui, 10.0);
                if button_with_icon(
                    ui,
                    &palette,
                    self.t("打开编辑器", "Open editor"),
                    Some(Icon::Hex),
                    ButtonKind::Tonal,
                    true,
                )
                .clicked()
                {
                    self.set_page(Page::Hex, ui.ctx());
                }
            });

            card(&mut columns[1], &palette, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    ui.painter()
                        .circle_filled(rect.center(), 19.0, alpha(palette.tertiary, 42));
                    paint_centered(
                        ui.painter(),
                        rect.center(),
                        21.0,
                        Icon::Scan,
                        palette.tertiary,
                    );
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        strong(
                            ui,
                            self.t("文件恢复扫描", "File recovery scan"),
                            16.0,
                            palette.on_surface,
                        );
                        label(
                            ui,
                            self.t("按块/簇定位可雕刻文件", "Carve files with block/cluster details"),
                            10.0,
                            palette.on_surface_variant,
                        );
                    });
                });
                gap(ui, 8.0);
                label(
                    ui,
                    self.t(
                        "扫描磁盘/分区，按签名恢复 JPEG/PNG/PDF/ZIP 等文件；点击结果查看块、簇、预览并导出。",
                        "Scan a disk/partition by signature (JPEG/PNG/PDF/ZIP, …); inspect blocks, clusters, preview and export.",
                    ),
                    12.0,
                    palette.on_surface_variant,
                );
                gap(ui, 10.0);
                if button_with_icon(
                    ui,
                    &palette,
                    self.t("打开恢复扫描", "Open recovery scan"),
                    Some(Icon::Scan),
                    ButtonKind::Filled,
                    true,
                )
                .clicked()
                {
                    self.set_page(Page::Recover, ui.ctx());
                }
            });
        });

        gap(ui, 16.0);
        strong(
            ui,
            self.t("镜像与分区工具", "Imaging & partition tools"),
            14.0,
            palette.on_surface,
        );
        gap(ui, 8.0);

        let disks = self.disks.clone();
        ui.horizontal_wrapped(|ui| {
            for (index, candidate) in disks.iter().enumerate() {
                let title = format!(
                    "{} · {}",
                    candidate.name,
                    format_bytes_short(candidate.size)
                );
                if chip(ui, &palette, &title, index == self.selected_disk).clicked() {
                    self.selected_disk = index;
                }
            }
        });
        gap(ui, 12.0);
        let Some(disk) = self.disk().cloned() else {
            empty_state(
                ui,
                &palette,
                Icon::Tools,
                self.t("没有选择磁盘", "No disk selected"),
                self.t("请先回到概览刷新磁盘", "Refresh disks in Overview"),
            );
            return;
        };

        ui.columns(2, |columns| {
            card(&mut columns[0], &palette, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    ui.painter()
                        .circle_filled(rect.center(), 19.0, alpha(palette.primary, 26));
                    paint_centered(
                        ui.painter(),
                        rect.center(),
                        20.0,
                        Icon::Backup,
                        palette.primary,
                    );
                    ui.add_space(8.0);
                    strong(
                        ui,
                        self.t("备份为镜像", "Backup to image"),
                        16.0,
                        palette.on_surface,
                    );
                });
                gap(ui, 8.0);
                label(
                    ui,
                    self.t(
                        "逐字节复制整个磁盘到 .img 文件，可用于离线恢复。",
                        "Byte-for-byte copy of the whole disk to an .img file.",
                    ),
                    12.0,
                    palette.on_surface_variant,
                );
                gap(ui, 10.0);
                label(
                    ui,
                    format!("{} · {}", disk.path, format_bytes(disk.size)),
                    12.0,
                    palette.on_surface,
                );
                if disk.mounted() {
                    label(
                        ui,
                        self.t(
                            "磁盘正在使用：镜像可能不一致，建议先卸载。",
                            "Disk is in use: the image may be inconsistent; unmount first.",
                        ),
                        11.0,
                        palette.warning,
                    );
                }
                gap(ui, 10.0);
                if button_with_icon(
                    ui,
                    &palette,
                    self.t("选择输出并备份", "Choose output"),
                    Some(Icon::Backup),
                    ButtonKind::Tonal,
                    self.job.is_none(),
                )
                .clicked()
                {
                    self.backup_path = default_backup_path(&disk);
                    self.dialog = Dialog::Backup;
                }
            });

            card(&mut columns[1], &palette, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                    ui.painter()
                        .circle_filled(rect.center(), 19.0, alpha(palette.error, 26));
                    paint_centered(
                        ui.painter(),
                        rect.center(),
                        20.0,
                        Icon::Restore,
                        palette.error,
                    );
                    ui.add_space(8.0);
                    strong(
                        ui,
                        self.t("从镜像恢复", "Restore image"),
                        16.0,
                        palette.on_surface,
                    );
                });
                gap(ui, 8.0);
                label(
                    ui,
                    self.t(
                        "写回镜像会覆盖目标磁盘的全部内容，需要输入 ERASE 确认。",
                        "Restoring overwrites the target disk; type ERASE to confirm.",
                    ),
                    12.0,
                    palette.on_surface_variant,
                );
                gap(ui, 10.0);
                if button_with_icon(
                    ui,
                    &palette,
                    self.t("选择镜像", "Choose image"),
                    Some(Icon::Restore),
                    ButtonKind::Outlined,
                    self.job.is_none(),
                )
                .clicked()
                {
                    self.restore_path.clear();
                    self.restore_confirm.clear();
                    self.dialog = Dialog::Restore;
                }
            });
        });

        gap(ui, 16.0);
        card(ui, &palette, |ui| {
            ui.horizontal(|ui| {
                paint_centered(
                    ui.painter(),
                    ui.cursor().left_top() + Vec2::new(11.0, 11.0),
                    22.0,
                    Icon::Scan,
                    palette.tertiary,
                );
                ui.add_space(32.0);
                ui.vertical(|ui| {
                    strong(
                        ui,
                        self.t("丢失分区扫描", "Lost partition scan"),
                        16.0,
                        palette.on_surface,
                    );
                    label(
                        ui,
                        self.t(
                            "在磁盘首尾区域查找 ext / NTFS / FAT / XFS / Btrfs 超级块签名（只读）。",
                            "Looks for ext / NTFS / FAT / XFS / Btrfs superblocks in the first and last regions (read-only).",
                        ),
                        12.0,
                        palette.on_surface_variant,
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if self.scan_loading {
                        self.t("扫描中…", "Scanning…")
                    } else {
                        self.t("开始扫描", "Scan now")
                    };
                    if button_with_icon(
                        ui,
                        &palette,
                        label,
                        Some(Icon::Scan),
                        ButtonKind::Filled,
                        self.job.is_none() && !self.scan_loading,
                    )
                    .clicked()
                    {
                        self.open_scan();
                    }
                });
            });
            gap(ui, 8.0);
            ui.horizontal(|ui| {
                let mut quick = self.quick_scan;
                if switch(ui, &palette, &mut quick).clicked() {
                    self.quick_scan = quick;
                }
                label(
                    ui,
                    if self.quick_scan {
                        self.t(
                            "快速扫描（首 256 MiB + 尾 128 MiB）",
                            "Quick scan (first 256 MiB + last 128 MiB)",
                        )
                    } else {
                        self.t(
                            "深度扫描（首 2 GiB + 尾 128 MiB）",
                            "Deep scan (first 2 GiB + last 128 MiB)",
                        )
                    },
                    12.0,
                    palette.on_surface_variant,
                );
            });
            if self.scan_loading {
                gap(ui, 8.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    muted(ui, self.t("正在读取磁盘…", "Reading disk…"), &palette);
                });
            }
            if let Some(scan) = &self.scan {
                gap(ui, 10.0);
                label(
                    ui,
                    format!(
                        "{} {} · {}",
                        self.t("已扫描", "Scanned"),
                        format_bytes(scan.scanned_bytes),
                        self.t("只读", "read-only")
                    ),
                    11.0,
                    palette.on_surface_variant,
                );
                if scan.candidates.is_empty() {
                    muted(
                        ui,
                        self.t(
                            "未发现可识别的文件系统签名",
                            "No recognizable filesystem signatures",
                        ),
                        &palette,
                    );
                } else {
                    egui::Grid::new("scan-results")
                        .num_columns(4)
                        .spacing([18.0, 8.0])
                        .show(ui, |ui| {
                            for title in ["FS", "Offset", "Size", "Detail"] {
                                label(ui, title, 11.0, palette.on_surface_variant);
                            }
                            ui.end_row();
                            for candidate in &scan.candidates {
                                badge(
                                    ui,
                                    &palette,
                                    &candidate.fs,
                                    palette.on_secondary_container,
                                    palette.secondary_container,
                                );
                                mono(ui, &format!("0x{:X}", candidate.offset), &palette);
                                label(
                                    ui,
                                    candidate
                                        .size
                                        .map(format_bytes)
                                        .unwrap_or_else(|| "—".into()),
                                    12.0,
                                    palette.on_surface,
                                );
                                label(ui, &candidate.detail, 11.0, palette.on_surface_variant);
                                ui.end_row();
                            }
                        });
                }
            }
        });
    }

    fn page_health(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        section_header(
            ui,
            &palette,
            self.t("磁盘健康", "Disk health"),
            self.t(
                "通过 smartmontools 读取 SMART；读取需要管理员权限",
                "SMART via smartmontools; reading requires administrator rights",
            ),
        );
        gap(ui, 10.0);
        let disks = self.disks.clone();
        if disks.is_empty() {
            empty_state(
                ui,
                &palette,
                Icon::Health,
                self.t("没有磁盘", "No disks"),
                self.t("刷新后再试", "Refresh first"),
            );
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (index, disk) in disks.iter().enumerate() {
                let title = format!(
                    "{} · {}",
                    if disk.model.is_empty() {
                        disk.name.clone()
                    } else {
                        disk.model.clone()
                    },
                    format_bytes_short(disk.size)
                );
                if chip(ui, &palette, &title, index == self.health_disk).clicked() {
                    self.health_disk = index;
                    self.smart = None;
                }
            }
        });
        gap(ui, 12.0);

        let disk = disks[self.health_disk].clone();
        let mut load = false;
        card(ui, &palette, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                ui.painter()
                    .circle_filled(rect.center(), 23.0, alpha(palette.tertiary, 26));
                paint_centered(
                    ui.painter(),
                    rect.center(),
                    26.0,
                    Icon::Health,
                    palette.tertiary,
                );
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    strong(
                        ui,
                        if disk.model.is_empty() {
                            disk.name.clone()
                        } else {
                            disk.model.clone()
                        },
                        18.0,
                        palette.on_surface,
                    );
                    label(
                        ui,
                        format!(
                            "{} · SN {}",
                            disk.path,
                            if disk.serial.is_empty() {
                                "—"
                            } else {
                                &disk.serial
                            }
                        ),
                        11.0,
                        palette.on_surface_variant,
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button_with_icon(
                        ui,
                        &palette,
                        if self.smart_loading {
                            self.t("读取中…", "Reading…")
                        } else {
                            self.t("读取 SMART", "Read SMART")
                        },
                        Some(Icon::Refresh),
                        ButtonKind::Tonal,
                        !self.smart_loading,
                    )
                    .clicked()
                    {
                        load = true;
                    }
                });
            });
        });

        if self.smart_loading {
            gap(ui, 12.0);
            ui.horizontal(|ui| {
                ui.spinner();
                muted(
                    ui,
                    self.t("正在请求授权并读取…", "Requesting authorization…"),
                    &palette,
                );
            });
        }
        if let Some(smart) = self.smart.clone() {
            gap(ui, 14.0);
            let passed = smart.passed.unwrap_or(false);
            hero_card(ui, &palette, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::hover());
                    ui.painter().circle_filled(
                        rect.center(),
                        27.0,
                        if passed {
                            palette.primary
                        } else {
                            palette.error_container
                        },
                    );
                    paint_centered(
                        ui.painter(),
                        rect.center(),
                        30.0,
                        if passed { Icon::Check } else { Icon::Warning },
                        if passed {
                            palette.on_primary
                        } else {
                            palette.on_error_container
                        },
                    );
                    ui.add_space(10.0);
                    ui.vertical(|ui| {
                        display(
                            ui,
                            if passed {
                                self.t("SMART 自检通过", "SMART passed")
                            } else if smart.passed.is_none() {
                                self.t("没有 SMART 结论", "No SMART verdict")
                            } else {
                                self.t("SMART 报告故障", "SMART is failing")
                            },
                            22.0,
                            palette.on_primary_container,
                        );
                        label(
                            ui,
                            format!(
                                "{} · {}",
                                smart.protocol,
                                if smart.model.is_empty() {
                                    "—"
                                } else {
                                    &smart.model
                                }
                            ),
                            12.0,
                            alpha(palette.on_primary_container, 200),
                        );
                    });
                });
            });
            gap(ui, 12.0);
            ui.columns(4, |columns| {
                metric_card(
                    &mut columns[0],
                    &palette,
                    Icon::Health,
                    palette.tertiary,
                    self.t("温度", "Temperature"),
                    &smart
                        .temperature_c
                        .map(|v| format!("{v:.0} °C"))
                        .unwrap_or_else(|| "—".into()),
                    self.t("当前", "current"),
                );
                metric_card(
                    &mut columns[1],
                    &palette,
                    Icon::Scan,
                    palette.secondary,
                    self.t("通电时间", "Power-on time"),
                    &smart
                        .power_on_hours
                        .map(|v| format!("{v} h"))
                        .unwrap_or_else(|| "—".into()),
                    self.t("累计", "total"),
                );
                metric_card(
                    &mut columns[2],
                    &palette,
                    Icon::Warning,
                    palette.warning,
                    self.t("重映射扇区", "Reallocated"),
                    &smart
                        .reallocated
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "—".into()),
                    self.t("越小越好", "lower is better"),
                );
                metric_card(
                    &mut columns[3],
                    &palette,
                    Icon::Disk,
                    palette.primary,
                    self.t("磨损", "Wear"),
                    &smart
                        .wear_level
                        .map(|v| format!("{v:.0}%"))
                        .unwrap_or_else(|| "—".into()),
                    self.t("已使用寿命", "life used"),
                );
            });
            if !smart.attributes.is_empty() {
                gap(ui, 14.0);
                card(ui, &palette, |ui| {
                    strong(
                        ui,
                        self.t("SMART 属性", "SMART attributes"),
                        16.0,
                        palette.on_surface,
                    );
                    gap(ui, 8.0);
                    egui::Grid::new("smart-attrs")
                        .num_columns(5)
                        .spacing([20.0, 6.0])
                        .show(ui, |ui| {
                            for title in ["ID", "Attribute", "Value", "Worst", "Raw"] {
                                label(ui, title, 11.0, palette.on_surface_variant);
                            }
                            ui.end_row();
                            for attr in &smart.attributes {
                                mono(ui, &attr.id.to_string(), &palette);
                                label(ui, &attr.name, 12.0, palette.on_surface);
                                label(ui, attr.value.to_string(), 12.0, palette.on_surface);
                                label(ui, attr.worst.to_string(), 12.0, palette.on_surface);
                                mono(ui, &attr.raw, &palette);
                                ui.end_row();
                            }
                        });
                });
            }
        } else if !self.smart_loading {
            gap(ui, 14.0);
            muted(
                ui,
                self.t(
                    "尚未读取。点击“读取 SMART”时会弹出 polkit 授权窗口。",
                    "Not read yet. The SMART button opens a polkit prompt.",
                ),
                &palette,
            );
        }

        if load {
            self.open_smart(self.health_disk);
        }
    }

    fn page_recover(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        if button(
            ui,
            &palette,
            self.t("← 工具箱", "← Toolbox"),
            ButtonKind::Text,
            true,
        )
        .clicked()
        {
            self.set_page(Page::Tools, ui.ctx());
            return;
        }
        gap(ui, 4.0);
        let mut source_choice: Option<String> = None;
        let mut scan_now = false;
        let mut export_now = false;
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());

        section_header(
            ui,
            &palette,
            self.t("文件恢复扫描", "File recovery scan"),
            self.t(
                "按文件签名扫描块设备/镜像，列出可雕刻文件及其块、簇坐标；原始文件名需要文件系统解析。",
                "Signature-carve a block device or image and list files with block/cluster coordinates; original names need a filesystem parser.",
            ),
        );
        gap(ui, 12.0);

        if self.recover_show_controls || self.file_scan.is_none() {
            if self.recover_source.is_empty() {
                if let Some(disk) = self.disks.get(self.recover_disk) {
                    self.recover_source = disk.path.clone();
                } else if let Some(disk) = self.disks.first() {
                    self.recover_source = disk.path.clone();
                }
            }

            card(ui, &palette, |ui| {
                strong(
                    ui,
                    self.t("扫描来源", "Scan source"),
                    16.0,
                    palette.on_surface,
                );
                gap(ui, 6.0);
                if self.disks.is_empty() {
                    muted(
                        ui,
                        self.t("尚未发现磁盘，请先刷新", "No disks found; refresh first"),
                        &palette,
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    for (index, disk) in self.disks.iter().enumerate() {
                        let selected = self.recover_disk == index;
                        if chip(
                            ui,
                            &palette,
                            &format!("{} · {}", disk.name, format_bytes(disk.size)),
                            selected,
                        )
                        .clicked()
                        {
                            self.recover_disk = index;
                            source_choice = Some(disk.path.clone());
                        }
                    }
                });
                gap(ui, 4.0);
                if let Some(disk) = self.disks.get(self.recover_disk) {
                    ui.horizontal_wrapped(|ui| {
                        for partition in &disk.partitions {
                            let selected = self.recover_source == partition.path;
                            if chip(
                                ui,
                                &palette,
                                &format!(
                                    "{} · {} · {}",
                                    partition.path,
                                    partition.fs_label(),
                                    format_bytes(partition.size)
                                ),
                                selected,
                            )
                            .clicked()
                            {
                                source_choice = Some(partition.path.clone());
                            }
                        }
                    });
                }
                gap(ui, 6.0);
                label(
                    ui,
                    format!(
                        "{}: {}",
                        self.t("当前来源", "Selected source"),
                        if self.recover_source.is_empty() {
                            "—"
                        } else {
                            &self.recover_source
                        }
                    ),
                    11.0,
                    palette.primary,
                );
            });

            gap(ui, 12.0);
            card(ui, &palette, |ui| {
                strong(
                    ui,
                    self.t("扫描范围", "Scan range"),
                    16.0,
                    palette.on_surface,
                );
                gap(ui, 6.0);
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(220.0, 70.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            field(
                                ui,
                                &palette,
                                self.t("起始偏移", "Start offset"),
                                &mut self.recover_start,
                                "0",
                            );
                        },
                    );
                    ui.allocate_ui_with_layout(
                        Vec2::new(220.0, 70.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            field(
                                ui,
                                &palette,
                                self.t("长度（512M/2G…）", "Length (512M/2G…)"),
                                &mut self.recover_length,
                                "512M",
                            );
                        },
                    );
                    let mut full = self.recover_full;
                    if chip(
                        ui,
                        &palette,
                        self.t("扫描整个来源（慢）", "Whole source (slow)"),
                        full,
                    )
                    .clicked()
                    {
                        full = !full;
                        self.recover_full = full;
                    }
                    for (label_text, value) in [("512M", "512M"), ("2G", "2G"), ("8G", "8G")] {
                        if button(ui, &palette, label_text, ButtonKind::Text, true).clicked() {
                            self.recover_length = value.into();
                            self.recover_full = false;
                        }
                    }
                });
                gap(ui, 6.0);
                ui.horizontal(|ui| {
                    if button_with_icon(
                        ui,
                        &palette,
                        if self.file_scan_loading {
                            self.t("正在扫描…", "Scanning…")
                        } else {
                            self.t("开始文件扫描", "Start file scan")
                        },
                        Some(Icon::Scan),
                        ButtonKind::Filled,
                        !self.file_scan_loading && self.job.is_none(),
                    )
                    .clicked()
                    {
                        scan_now = true;
                    }
                    if self.file_scan.is_some()
                        && button(
                            ui,
                            &palette,
                            self.t("清空结果", "Clear results"),
                            ButtonKind::Text,
                            true,
                        )
                        .clicked()
                    {
                        self.file_scan = None;
                        self.recover_selected = None;
                    }
                    if self.file_scan_loading {
                        ui.spinner();
                    }
                });
                muted(
                ui,
                self.t(
                    "扫描是只读操作，不会写磁盘；单次最多 16 GiB、2000 个候选。建议先备份重要数据。",
                    "Read-only; max 16 GiB and 2000 candidates per run. Back up important data first.",
                ),
                &palette,
            );
            });
        } else {
            card(ui, &palette, |ui| {
                ui.horizontal(|ui| {
                    strong(
                        ui,
                        self.t("文件恢复扫描", "File recovery scan"),
                        16.0,
                        palette.on_surface,
                    );
                    if let Some(scan) = &self.file_scan {
                        badge(
                            ui,
                            &palette,
                            &format!("{} files", scan.files.len()),
                            palette.on_primary_container,
                            palette.primary_container,
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(
                            ui,
                            &palette,
                            self.t("调整扫描范围", "Adjust scan range"),
                            ButtonKind::Tonal,
                            true,
                        )
                        .clicked()
                        {
                            self.recover_show_controls = true;
                        }
                    });
                });
                if let Some(scan) = &self.file_scan {
                    muted(
                        ui,
                        format!(
                            "{} · {} · {}",
                            scan.device,
                            self.t("已扫描", "scanned"),
                            format_bytes(scan.scanned_bytes)
                        ),
                        &palette,
                    );
                }
            });
            gap(ui, 10.0);
        }

        if scan_now {
            let start = crate::model::parse_size(&self.recover_start).unwrap_or(0);
            let source_size = self
                .disks
                .iter()
                .flat_map(|disk| {
                    std::iter::once((disk.path.as_str(), disk.size)).chain(
                        disk.partitions
                            .iter()
                            .map(|partition| (partition.path.as_str(), partition.size)),
                    )
                })
                .find(|(path, _)| *path == self.recover_source)
                .map(|(_, size)| size)
                .unwrap_or(0);
            let length = if self.recover_full {
                source_size.saturating_sub(start)
            } else {
                crate::model::parse_size(&self.recover_length).unwrap_or(512 << 20)
            };
            if self.recover_source.is_empty() || length == 0 {
                self.toast(
                    self.t(
                        "请选择来源并设置有效长度",
                        "Choose a source and a valid length",
                    )
                    .to_string(),
                    true,
                );
            } else {
                self.file_scan_loading = true;
                self.file_scan = None;
                self.recover_selected = None;
                self.start_job(
                    JobKind::FileScan,
                    format!(
                        "{} {} @ {}",
                        self.t("文件扫描", "File scan"),
                        format_bytes(length),
                        self.recover_source
                    ),
                    "filescan",
                    serde_json::json!({
                        "device": self.recover_source,
                        "start": start,
                        "length": length,
                    }),
                );
            }
        }

        if let Some(source) = source_choice {
            self.recover_source = source;
            self.recover_selected = None;
        }

        let scan_snapshot = self.file_scan.clone();
        if let Some(scan) = scan_snapshot {
            gap(ui, 12.0);
            card(ui, &palette, |ui| {
                ui.horizontal_wrapped(|ui| {
                    strong(
                        ui,
                        self.t("扫描结果", "Scan results"),
                        16.0,
                        palette.on_surface,
                    );
                    badge(
                        ui,
                        &palette,
                        &format!("{} files", scan.files.len()),
                        palette.on_primary_container,
                        palette.primary_container,
                    );
                    badge(
                        ui,
                        &palette,
                        &format!("cluster {}", format_bytes(scan.cluster_size)),
                        palette.on_secondary_container,
                        palette.secondary_container,
                    );
                    if scan.truncated {
                        badge(
                            ui,
                            &palette,
                            self.t("已截断", "truncated"),
                            palette.on_error_container,
                            palette.error_container,
                        );
                    }
                });
                muted(
                    ui,
                    format!(
                        "{} · {} · {}",
                        scan.device,
                        self.t("已扫描", "scanned"),
                        format_bytes(scan.scanned_bytes)
                    ),
                    &palette,
                );
                gap(ui, 6.0);
                let left_width = (ui.available_width() - 380.0).max(520.0);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_width, 460.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            let header_width = ui.available_width();
                            let (header, _) = ui.allocate_exact_size(
                                Vec2::new(header_width, 22.0),
                                Sense::hover(),
                            );
                            let painter = ui.painter();
                            for (x, text) in [
                                (8.0, "#"),
                                (44.0, "TYPE"),
                                (180.0, "START BLOCK"),
                                (300.0, "CLUSTER"),
                                (390.0, "SIZE"),
                                (480.0, "CONF"),
                            ] {
                                painter.text(
                                    Pos2::new(header.left() + x, header.top() + 4.0),
                                    Align2::LEFT_TOP,
                                    text,
                                    FontId::proportional(9.0),
                                    palette.on_surface_variant,
                                );
                            }
                            let mut clicked = None;
                            egui::ScrollArea::vertical()
                                .id_salt("file-scan-results")
                                .max_height(420.0)
                                .auto_shrink([false, false])
                                .show_rows(ui, 30.0, scan.files.len(), |ui, range| {
                                    for index in range {
                                        let hit = &scan.files[index];
                                        let selected = self.recover_selected == Some(index);
                                        let (rect, response) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 28.0),
                                            Sense::click(),
                                        );
                                        let hover = ui.ctx().animate_bool_with_time(
                                            response.id.with("hover"),
                                            response.hovered(),
                                            0.12,
                                        );
                                        if selected || hover > 0.01 {
                                            ui.painter().rect_filled(
                                                rect,
                                                10.0,
                                                if selected {
                                                    alpha(palette.primary, 60)
                                                } else {
                                                    palette.surface_container_high
                                                },
                                            );
                                        }
                                        let painter = ui.painter();
                                        painter.text(
                                            Pos2::new(rect.left() + 8.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            hit.index.to_string(),
                                            FontId::proportional(10.0),
                                            palette.on_surface_variant,
                                        );
                                        painter.text(
                                            Pos2::new(rect.left() + 44.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            format!(".{} · {}", hit.extension, hit.kind),
                                            FontId::proportional(10.0),
                                            palette.on_surface,
                                        );
                                        painter.text(
                                            Pos2::new(rect.left() + 180.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            format!("{}", hit.sector),
                                            FontId::monospace(10.0),
                                            palette.on_surface,
                                        );
                                        painter.text(
                                            Pos2::new(rect.left() + 300.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            format!("{}", hit.cluster),
                                            FontId::monospace(10.0),
                                            palette.on_surface,
                                        );
                                        painter.text(
                                            Pos2::new(rect.left() + 390.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            hit.size
                                                .map(format_bytes)
                                                .unwrap_or_else(|| "?".into()),
                                            FontId::monospace(10.0),
                                            palette.on_surface,
                                        );
                                        painter.text(
                                            Pos2::new(rect.left() + 480.0, rect.center().y),
                                            Align2::LEFT_CENTER,
                                            &hit.confidence,
                                            FontId::proportional(9.0),
                                            if hit.confidence == "high" {
                                                palette.success
                                            } else {
                                                palette.warning
                                            },
                                        );
                                        if response.clicked() {
                                            clicked = Some(index);
                                        }
                                    }
                                });
                            if let Some(index) = clicked {
                                self.recover_selected = Some(index);
                                if let Some(hit) = self.file_scan.as_ref().and_then(|scan| scan.files.get(index)) {
                                    self.recover_output =
                                        format!("{home}/Recovered/{}", hit.name);
                                }
                            }
                            if scan.files.is_empty() {
                                empty_state(
                                    ui,
                                    &palette,
                                    Icon::Scan,
                                    self.t("没有发现可雕刻文件", "No carving candidates"),
                                    self.t("尝试扩大范围或扫描其他分区", "Try a wider range or another partition"),
                                );
                            }
                        },
                    );
                    ui.add_space(8.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(360.0, 460.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("recover-file-details")
                                .max_height(460.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                            Frame::new()
                                .fill(palette.surface_container_low)
                                .corner_radius(18)
                                .inner_margin(Margin::same(16))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    strong(
                                        ui,
                                        self.t("文件详细信息", "File details"),
                                        15.0,
                                        palette.on_surface,
                                    );
                                    gap(ui, 6.0);
                                    if let Some(hit) = self
                                        .recover_selected
                                        .and_then(|index| scan.files.get(index))
                                    {
                                        ui.horizontal(|ui| {
                                            strong(ui, &hit.name, 14.0, palette.primary);
                                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                                if button_with_icon(
                                                    ui,
                                                    &palette,
                                                    self.t("导出", "Export"),
                                                    Some(Icon::Restore),
                                                    ButtonKind::Tonal,
                                                    self.job.is_none()
                                                        && hit.size.is_some()
                                                        && !self.recover_output.trim().is_empty(),
                                                )
                                                .clicked()
                                                {
                                                    export_now = true;
                                                }
                                            });
                                        });
                                        label(ui, &hit.kind, 11.0, palette.on_surface_variant);
                                        gap(ui, 6.0);
                                        detail_line(ui, &palette, self.t("偏移", "Offset"), &format!("0x{:X} ({})", hit.offset, hit.offset));
                                        detail_line(ui, &palette, self.t("起始块", "Start block"), &format!("{} (512 B)", hit.sector));
                                        detail_line(ui, &palette, self.t("起始簇", "Start cluster"), &format!("{} × {}", hit.cluster, format_bytes(hit.cluster_size)));
                                        detail_line(ui, &palette, self.t("大小", "Size"), &hit.size.map(format_bytes).unwrap_or_else(|| self.t("未知", "unknown").into()));
                                        detail_line(ui, &palette, self.t("置信度", "Confidence"), &hit.confidence);
                                        detail_line(ui, &palette, self.t("熵", "Entropy"), &format!("{:.3} bits/byte", hit.entropy));
                                        detail_line(ui, &palette, self.t("签名", "Signature"), &hit.signature);
                                        gap(ui, 6.0);
                                        label(ui, self.t("预览", "Preview"), 10.0, palette.on_surface_variant);
                                        let preview = if hit.preview.is_empty() { "—" } else { &hit.preview };
                                        ui.label(
                                            egui::RichText::new(preview)
                                                .font(FontId::monospace(10.0))
                                                .color(palette.on_surface_variant),
                                        );
                                        gap(ui, 8.0);
                                        divider(ui, &palette);
                                        strong(ui, self.t("恢复此文件", "Recover this file"), 13.0, palette.on_surface);
                                        field(ui, &palette, self.t("输出路径", "Output path"), &mut self.recover_output, "/home/user/Recovered/file.jpg");
                                        gap(ui, 4.0);
                                        muted(
                                            ui,
                                            self.t(
                                                "输出文件不能已存在；导出由 pkexec 执行，并归属当前用户。",
                                                "Output must not exist; export runs through pkexec and is chowned to you.",
                                            ),
                                            &palette,
                                        );
                                    } else {
                                        muted(
                                            ui,
                                            self.t("点击左侧文件查看块/簇与预览", "Select a file to inspect its blocks/clusters"),
                                            &palette,
                                        );
                                    }
                                });
                                });
                        },
                    );
                });
            });
        }

        if export_now {
            if let Some(hit) = self
                .recover_selected
                .and_then(|index| self.file_scan.as_ref()?.files.get(index))
                .cloned()
            {
                if let Some(length) = hit.size {
                    if let Some(source) = self.file_scan.as_ref().map(|scan| scan.device.clone()) {
                        self.start_job(
                            JobKind::Extract,
                            format!("{} {}", self.t("导出", "Export"), hit.name),
                            "extract",
                            serde_json::json!({
                                "device": source,
                                "offset": hit.offset,
                                "length": length,
                                "output": self.recover_output,
                            }),
                        );
                    }
                }
            }
        }
    }

    fn page_theme(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        section_header(
            ui,
            &palette,
            self.t("外观与配色", "Appearance & colours"),
            self.t(
                "选择预设或逐项调整 Material 3 颜色；设置保存在 ~/.config/linhex/settings.json",
                "Pick a preset or tune Material 3 colours; saved to ~/.config/linhex/settings.json",
            ),
        );
        gap(ui, 12.0);

        let mut apply = false;
        ui.horizontal_wrapped(|ui| {
            for (index, (name, _, _)) in crate::settings::PRESETS.iter().enumerate() {
                let selected = self.settings.theme.preset == index;
                if chip(ui, &palette, name, selected).clicked() {
                    self.settings.theme.apply_preset(index);
                    apply = true;
                }
            }
        });
        gap(ui, 12.0);

        card(ui, &palette, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    strong(
                        ui,
                        self.t("深色模式", "Dark mode"),
                        14.0,
                        palette.on_surface,
                    );
                    muted(
                        ui,
                        self.t(
                            "明暗两套颜色分别保存",
                            "Light and dark colours are stored separately",
                        ),
                        &palette,
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut dark = self.dark;
                    if switch(ui, &palette, &mut dark).clicked() {
                        self.dark = dark;
                        self.settings.dark = dark;
                        apply = true;
                    }
                });
            });
        });

        gap(ui, 12.0);
        let mut colors = *self.settings.theme.current(self.dark);
        let mut colors_changed = false;
        card(ui, &palette, |ui| {
            strong(
                ui,
                self.t("自定义颜色", "Custom colours"),
                16.0,
                palette.on_surface,
            );
            muted(
                ui,
                self.t(
                    "修改任意颜色后自动生成容器色、文字色与描边色",
                    "Containers, text and outlines are derived from these five roles",
                ),
                &palette,
            );
            gap(ui, 10.0);
            egui::Grid::new("theme-colours")
                .num_columns(3)
                .spacing([18.0, 10.0])
                .show(ui, |ui| {
                    for (label_text, key) in [
                        (self.t("主色", "Primary"), &mut colors.primary),
                        (self.t("辅色", "Secondary"), &mut colors.secondary),
                        (self.t("强调色", "Tertiary"), &mut colors.tertiary),
                        (self.t("背景色", "Surface"), &mut colors.surface),
                        (self.t("错误色", "Error"), &mut colors.error),
                    ] {
                        label(ui, label_text, 12.0, palette.on_surface_variant);
                        let mut current = crate::settings::color(*key);
                        if ui.color_edit_button_srgba(&mut current).changed() {
                            *key = crate::settings::value(current);
                            colors_changed = true;
                        }
                        label(
                            ui,
                            format!("#{:06X}", *key),
                            11.0,
                            palette.on_surface_variant,
                        );
                        ui.end_row();
                    }
                });
            gap(ui, 10.0);
            ui.horizontal(|ui| {
                if button(
                    ui,
                    &palette,
                    self.t("重置为 Sage", "Reset to Sage"),
                    ButtonKind::Text,
                    true,
                )
                .clicked()
                {
                    self.settings.theme.apply_preset(0);
                    apply = true;
                }
                if colors_changed {
                    *self.settings.theme.current_mut(self.dark) = colors;
                    self.settings.theme.preset = usize::MAX; // custom
                    apply = true;
                }
            });
        });

        if apply || colors_changed {
            self.palette =
                crate::ui::theme::palette(self.settings.theme.current(self.dark), self.dark);
            crate::ui::theme::install(ui.ctx(), self.dark, &self.palette);
            self.settings.save();
            ui.ctx().request_repaint();
        }

        gap(ui, 14.0);
        card(ui, &self.palette, |ui| {
            let palette = self.palette;
            strong(ui, self.t("预览", "Preview"), 16.0, palette.on_surface);
            gap(ui, 8.0);
            ui.horizontal_wrapped(|ui| {
                button(
                    ui,
                    &palette,
                    self.t("主要按钮", "Filled"),
                    ButtonKind::Filled,
                    true,
                );
                button(
                    ui,
                    &palette,
                    self.t("次要按钮", "Tonal"),
                    ButtonKind::Tonal,
                    true,
                );
                button(
                    ui,
                    &palette,
                    self.t("描边按钮", "Outlined"),
                    ButtonKind::Outlined,
                    true,
                );
                button(
                    ui,
                    &palette,
                    self.t("文字按钮", "Text"),
                    ButtonKind::Text,
                    true,
                );
                chip(ui, &palette, self.t("标签", "Chip"), true);
            });
            gap(ui, 8.0);
            ui.horizontal(|ui| {
                for (name, value) in [
                    ("primary", palette.primary),
                    ("secondary", palette.secondary),
                    ("tertiary", palette.tertiary),
                    ("surface", palette.surface),
                    ("error", palette.error),
                ] {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(42.0), Sense::hover());
                    ui.painter().rect_filled(rect, 12.0, value);
                    let _ = name;
                }
                muted(
                    ui,
                    self.t(
                        "所有页面立即生效，无需重启",
                        "Applied to every page immediately",
                    ),
                    &palette,
                );
            });
        });
    }

    fn page_about(&mut self, ui: &mut Ui) {
        let palette = self.palette;
        let mut shortcuts = false;
        hero_card(ui, &palette, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(64.0), Sense::hover());
                if let Some(logo) = &self.logo {
                    ui.painter().image(
                        logo.id(),
                        rect,
                        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    ui.painter()
                        .circle_filled(rect.center(), 32.0, palette.primary);
                    paint_centered(
                        ui.painter(),
                        rect.center(),
                        38.0,
                        Icon::Disk,
                        palette.on_primary,
                    );
                }
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    display(ui, "LinHex", 26.0, palette.on_primary_container);
                    label(
                        ui,
                        self.t(
                            "面向 Linux 的 Material Design 3 磁盘与分区管理器",
                            "A Material Design 3 disk & partition manager for Linux",
                        ),
                        12.0,
                        alpha(palette.on_primary_container, 210),
                    );
                    label(
                        ui,
                        concat!("v", env!("CARGO_PKG_VERSION"), " · MIT · Rust + egui"),
                        11.0,
                        alpha(palette.on_primary_container, 170),
                    );
                });
            });
        });
        gap(ui, 14.0);

        ui.columns(2, |columns| {
            card(&mut columns[0], &palette, |ui| {
                strong(
                    ui,
                    self.t("已实现", "Implemented"),
                    16.0,
                    palette.on_surface,
                );
                gap(ui, 6.0);
                for item in [
                    self.t(
                        "磁盘 / 分区总览（lsblk、df）",
                        "Disk & partition overview (lsblk, df)",
                    ),
                    self.t(
                        "GPT / MBR 分区表解析与校验",
                        "GPT / MBR parsing and CRC checks",
                    ),
                    self.t(
                        "新建 / 删除分区（sfdisk）",
                        "Create / delete partitions (sfdisk)",
                    ),
                    self.t(
                        "格式化 ext4/Btrfs/XFS/FAT/exFAT/NTFS/swap",
                        "Format ext4/Btrfs/XFS/FAT/exFAT/NTFS/swap",
                    ),
                    self.t("整盘镜像备份与恢复", "Whole-disk image backup / restore"),
                    self.t("SMART 健康与属性", "SMART health and attributes"),
                    self.t(
                        "丢失分区签名扫描（只读）",
                        "Lost-partition signature scan (read-only)",
                    ),
                    self.t(
                        "Hex / ASCII / UTF-16 编辑器与底层变换",
                        "Hex / ASCII / UTF-16 editor with transforms",
                    ),
                    self.t(
                        "MD3 主题预设与自定义配色",
                        "MD3 theme presets and custom colours",
                    ),
                    self.t(
                        "本地磁盘/分区原始扇区只读查看",
                        "Read-only raw view of local disks/partitions",
                    ),
                    self.t(
                        "文件恢复/解密模式（源文件不被覆盖）",
                        "File recovery/decrypt mode (source is never overwritten)",
                    ),
                    self.t(
                        "工具箱集成：十六进制编辑器 + 文件恢复扫描",
                        "Toolbox integration: hex editor + file recovery scan",
                    ),
                    self.t(
                        "内置文件浏览器与文件名搜索",
                        "Built-in file browser and filename search",
                    ),
                ] {
                    bullet(ui, &palette, item, palette.success);
                }
            });
            card(&mut columns[1], &palette, |ui| {
                strong(
                    ui,
                    self.t("尚未实现 / 边界", "Not implemented / boundaries"),
                    16.0,
                    palette.on_surface,
                );
                gap(ui, 6.0);
                for item in [
                    self.t(
                        "分区移动 / 无损调整大小",
                        "Moving / online resizing partitions",
                    ),
                    self.t(
                        "原始文件名 / 文件系统目录树恢复",
                        "Original filenames / filesystem directory trees",
                    ),
                    self.t(
                        "安全擦除 / TRIM / 磁盘克隆校验",
                        "Secure erase, TRIM, verified cloning",
                    ),
                    self.t(
                        "LVM / LUKS / RAID 拓扑编辑",
                        "LVM / LUKS / RAID topology editing",
                    ),
                    self.t("启动修复与虚拟磁盘", "Boot repair and virtual disks"),
                    self.t(
                        "直接编辑物理磁盘扇区",
                        "Editing physical disk sectors directly",
                    ),
                ] {
                    bullet_kind(ui, &palette, item, Icon::Warning, palette.warning);
                }
                gap(ui, 8.0);
                muted(
                    ui,
                    self.t(
                        "这是独立实现，不包含 DiskGenius 的任何代码或资源。",
                        "Independent implementation; no DiskGenius code or assets are used.",
                    ),
                    &palette,
                );
            });
        });

        gap(ui, 14.0);
        card(ui, &palette, |ui| {
            strong(
                ui,
                self.t("安全模型", "Safety model"),
                16.0,
                palette.on_surface,
            );
            gap(ui, 6.0);
            for item in [
                self.t(
                    "普通读取不需要 root；所有写入均通过 pkexec 以 root 执行。",
                    "Reads run unprivileged; every write goes through pkexec as root.",
                ),
                self.t(
                    "设备路径必须是 /dev 下的块设备；已挂载的磁盘/分区会被拒绝。",
                    "Paths must be block devices under /dev; mounted disks are refused.",
                ),
                self.t(
                    "命令使用参数数组而非 shell 字符串，避免注入。",
                    "Commands use argument arrays, never a shell string.",
                ),
                self.t(
                    "恢复镜像要求输入 ERASE，且镜像不得大于目标设备。",
                    "Restore requires typing ERASE and an image no larger than the target.",
                ),
            ] {
                bullet(ui, &palette, item, palette.primary);
            }
            gap(ui, 8.0);
            ui.horizontal(|ui| {
                if button_with_icon(
                    ui,
                    &palette,
                    self.t("快捷键", "Shortcuts"),
                    Some(Icon::Info),
                    ButtonKind::Text,
                    true,
                )
                .clicked()
                {
                    shortcuts = true;
                }
                if button_with_icon(
                    ui,
                    &palette,
                    self.t("检查依赖", "Check dependencies"),
                    Some(Icon::Settings),
                    ButtonKind::Text,
                    true,
                )
                .clicked()
                {
                    let report = dependency_report();
                    self.toast(report, false);
                }
            });
        });

        gap(ui, 12.0);
        ui.horizontal(|ui| {
            muted(
                ui,
                self.t(
                    "依赖：util-linux · polkit · smartmontools · e2fsprogs · btrfs-progs · xfsprogs · dosfstools",
                    "Dependencies: util-linux · polkit · smartmontools · e2fsprogs · btrfs-progs · xfsprogs · dosfstools",
                ),
                &palette,
            );
        });
        if shortcuts {
            self.dialog = Dialog::Shortcuts;
        }
    }
}

fn detail_line(ui: &mut Ui, palette: &crate::ui::theme::Palette, key: &str, value: &str) {
    ui.horizontal(|ui| {
        label(ui, key, 10.0, palette.on_surface_variant);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                egui::RichText::new(value)
                    .font(FontId::monospace(10.0))
                    .color(palette.on_surface),
            );
        });
    });
}

pub(crate) fn section_header(
    ui: &mut Ui,
    palette: &crate::ui::theme::Palette,
    title: &str,
    subtitle: &str,
) {
    display(ui, title, 24.0, palette.on_surface);
    label(ui, subtitle, 12.0, palette.on_surface_variant);
}

fn bullet(ui: &mut Ui, palette: &crate::ui::theme::Palette, text: &str, color: Color32) {
    bullet_kind(ui, palette, text, Icon::Check, color);
}

fn bullet_kind(
    ui: &mut Ui,
    palette: &crate::ui::theme::Palette,
    text: &str,
    icon: Icon,
    color: Color32,
) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        paint_centered(ui.painter(), rect.center(), 12.0, icon, color);
        label(ui, text, 12.0, palette.on_surface_variant);
    });
}

fn mono(ui: &mut Ui, text: &str, palette: &crate::ui::theme::Palette) {
    ui.label(
        RichText::new(text)
            .font(FontId::monospace(11.0))
            .color(palette.on_surface_variant),
    );
}

fn table_header(ui: &mut Ui, palette: &crate::ui::theme::Palette, _lang: Lang) {
    ui.horizontal(|ui| {
        for (text, width) in [
            ("#", 36.0),
            ("NAME", 150.0),
            ("FILESYSTEM", 92.0),
            ("SIZE", 96.0),
            ("MOUNT", 190.0),
            ("USAGE", 84.0),
            ("ACTIONS", 84.0),
        ] {
            ui.allocate_ui_with_layout(
                Vec2::new(width, 20.0),
                Layout::left_to_right(Align::Center),
                |ui| label(ui, text, 10.0, palette.on_surface_variant),
            );
        }
    });
}

#[derive(Clone, Copy)]
enum PartAction {
    Delete,
    Format,
}

/// Returns (row clicked, action clicked).
fn partition_row(
    ui: &mut Ui,
    palette: &crate::ui::theme::Palette,
    partition: &Partition,
    selected: bool,
    _lang: Lang,
) -> (bool, Option<PartAction>) {
    let mut clicked = false;
    let mut action = None;
    Frame::new()
        .fill(if selected {
            palette.secondary_container
        } else {
            Color32::TRANSPARENT
        })
        .corner_radius(14)
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                cell(ui, 36.0, |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(28.0, 24.0), Sense::click());
                    if response.clicked() {
                        clicked = true;
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        partition.number.to_string(),
                        FontId::proportional(12.0),
                        palette.on_surface_variant,
                    );
                });
                cell(ui, 150.0, |ui| {
                    if ui
                        .add(
                            egui::Label::new(
                                RichText::new(&partition.path)
                                    .size(12.0)
                                    .color(palette.on_surface),
                            )
                            .sense(Sense::click())
                            .truncate(),
                        )
                        .clicked()
                    {
                        clicked = true;
                    }
                });
                cell(ui, 92.0, |ui| {
                    if ui
                        .add(
                            egui::Label::new(
                                RichText::new(partition.fs_label())
                                    .size(11.0)
                                    .color(palette.on_surface_variant),
                            )
                            .sense(Sense::click()),
                        )
                        .clicked()
                    {
                        clicked = true;
                    }
                });
                cell(ui, 96.0, |ui| {
                    if ui
                        .add(
                            egui::Label::new(
                                RichText::new(format_bytes_short(partition.size))
                                    .size(12.0)
                                    .color(palette.on_surface),
                            )
                            .sense(Sense::click()),
                        )
                        .clicked()
                    {
                        clicked = true;
                    }
                });
                let mount = if partition.mounted() {
                    partition.mount_summary()
                } else {
                    "—".to_string()
                };
                cell(ui, 190.0, |ui| {
                    if ui
                        .add(
                            egui::Label::new(RichText::new(mount).size(11.0).color(
                                if partition.mounted() {
                                    palette.success
                                } else {
                                    palette.on_surface_variant
                                },
                            ))
                            .sense(Sense::click())
                            .truncate(),
                        )
                        .clicked()
                    {
                        clicked = true;
                    }
                });
                cell(ui, 84.0, |ui| {
                    if partition.usage.is_some() {
                        usage_mini(ui, palette, partition.usage_percent() / 100.0, 72.0);
                    } else {
                        label(ui, "—", 11.0, palette.on_surface_variant);
                    }
                });
                cell(ui, 84.0, |ui| {
                    if partition.mounted() {
                        paint_centered(
                            ui.painter(),
                            ui.cursor().left_top() + Vec2::new(9.0, 9.0),
                            16.0,
                            Icon::Lock,
                            palette.on_surface_variant,
                        );
                        ui.add_space(24.0);
                    } else {
                        if icon_button(ui, palette, Icon::Format, true).clicked() {
                            action = Some(PartAction::Format);
                        }
                        if icon_button(ui, palette, Icon::Trash, true).clicked() {
                            action = Some(PartAction::Delete);
                        }
                    }
                });
            });
        });
    (clicked, action)
}

fn cell(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 30.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(width);
            add(ui);
        },
    );
}

fn usage_mini(ui: &mut Ui, palette: &crate::ui::theme::Palette, fraction: f32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 6.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 3.0, palette.surface_container_highest);
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction > 0.0 {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.min, Vec2::new(width * fraction, 6.0)),
            3.0,
            palette.primary,
        );
    }
}

fn disk_card(
    ui: &mut Ui,
    palette: &crate::ui::theme::Palette,
    disk: &Disk,
    lang: Lang,
) -> egui::Response {
    let used: u64 = disk.partitions.iter().map(|p| p.size).sum();
    let fraction = if disk.size > 0 {
        used as f32 / disk.size as f32
    } else {
        0.0
    };
    let mut manage = false;
    let frame_response = Frame::new()
        .fill(palette.surface_container)
        .corner_radius(24)
        .inner_margin(Margin::same(20))
        .stroke(Stroke::new(1.0, alpha(palette.outline_variant, 190)))
        .shadow(Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(42),
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        strong(
                            ui,
                            if disk.model.is_empty() {
                                disk.name.clone()
                            } else {
                                disk.model.clone()
                            },
                            16.0,
                            palette.on_surface,
                        );
                        badge(
                            ui,
                            palette,
                            &disk.table_kind.to_uppercase(),
                            palette.on_tertiary_container,
                            palette.tertiary_container,
                        );
                    });
                    label(
                        ui,
                        format!("{} · {}", disk.path, format_bytes(disk.size)),
                        11.0,
                        palette.on_surface_variant,
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        badge(
                            ui,
                            palette,
                            &format!(
                                "{} {}",
                                disk.partitions.len(),
                                match lang {
                                    Lang::Zh => "分区",
                                    Lang::En => "parts",
                                }
                            ),
                            palette.on_secondary_container,
                            palette.secondary_container,
                        );
                        if disk.mounted() {
                            badge(
                                ui,
                                palette,
                                match lang {
                                    Lang::Zh => "已挂载",
                                    Lang::En => "mounted",
                                },
                                palette.on_primary_container,
                                palette.primary_container,
                            );
                        }
                    });
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    donut(
                        ui,
                        palette,
                        86.0,
                        fraction,
                        &format!("{:.0}%", fraction * 100.0),
                        match lang {
                            Lang::Zh => "已分配",
                            Lang::En => "allocated",
                        },
                    );
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                label(
                    ui,
                    if disk.transport.is_empty() {
                        "SATA/NVMe".into()
                    } else {
                        disk.transport.to_uppercase()
                    },
                    10.0,
                    palette.on_surface_variant,
                );
                label(ui, "·", 10.0, palette.outline);
                label(
                    ui,
                    if disk.rotational { "HDD" } else { "SSD" },
                    10.0,
                    palette.on_surface_variant,
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if button(
                        ui,
                        palette,
                        match lang {
                            Lang::Zh => "管理",
                            Lang::En => "Manage",
                        },
                        ButtonKind::Text,
                        true,
                    )
                    .clicked()
                    {
                        manage = true;
                    }
                });
            });
        });
    let mut response = ui.interact(
        frame_response.response.rect,
        egui::Id::unique(("disk-card", disk.name.clone())),
        Sense::click(),
    );
    if manage {
        response.mark_changed();
    }
    let hover =
        ui.ctx()
            .animate_bool_with_time(response.id.with("hover"), response.hovered(), 0.12);
    if hover > 0.01 {
        ui.painter().rect_stroke(
            response.rect,
            20.0,
            Stroke::new(1.0, alpha(palette.primary, (90.0 * hover) as u8)),
            StrokeKind::Inside,
        );
    }
    response
}

fn partition_details(
    ui: &mut Ui,
    palette: &crate::ui::theme::Palette,
    partition: &Partition,
    lang: Lang,
) {
    card(ui, palette, |ui| {
        strong(
            ui,
            format!(
                "{} · {}",
                match lang {
                    Lang::Zh => "分区",
                    Lang::En => "Partition",
                },
                partition.number
            ),
            16.0,
            palette.on_surface,
        );
        gap(ui, 6.0);
        let rows = [
            ("DEVICE", partition.path.clone()),
            ("FILESYSTEM", partition.fs_label().to_string()),
            ("LABEL", non_empty(&partition.label)),
            ("UUID", non_empty(&partition.uuid)),
            ("PART UUID", non_empty(&partition.part_uuid)),
            ("TYPE", non_empty(&partition.part_type)),
            (
                "MOUNT",
                if partition.mounted() {
                    partition.mount_summary()
                } else {
                    "—".into()
                },
            ),
            (
                "USAGE",
                partition
                    .usage
                    .as_ref()
                    .map(|u| {
                        format!(
                            "{} / {} ({:.0}%)",
                            format_bytes(u.used),
                            format_bytes(u.size),
                            u.percent
                        )
                    })
                    .unwrap_or_else(|| "—".into()),
            ),
        ];
        egui::Grid::new("partition-details")
            .num_columns(2)
            .spacing([24.0, 5.0])
            .show(ui, |ui| {
                for (key, value) in rows {
                    label(ui, key, 10.0, palette.on_surface_variant);
                    label(ui, value, 12.0, palette.on_surface);
                    ui.end_row();
                }
            });
    });
}

fn non_empty(value: &str) -> String {
    if value.trim().is_empty() {
        "—".into()
    } else {
        value.to_string()
    }
}

fn default_backup_path(disk: &Disk) -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    format!(
        "{home}/{}-{}.img",
        disk.name,
        crate::model::time_hms().replace(':', "")
    )
}

fn dependency_report() -> String {
    let tools = [
        "lsblk",
        "df",
        "sfdisk",
        "partprobe",
        "wipefs",
        "mkfs.ext4",
        "mkfs.btrfs",
        "mkfs.xfs",
        "mkfs.vfat",
        "mkfs.exfat",
        "mkfs.ntfs",
        "mkswap",
        "smartctl",
        "pkexec",
    ];
    let missing: Vec<&str> = tools.iter().copied().filter(|tool| !which(tool)).collect();
    if missing.is_empty() {
        "All optional tools found".to_string()
    } else {
        format!("Missing: {}", missing.join(", "))
    }
}

fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
        .unwrap_or(false)
}
