<p align="center"><img src="docs/images/linhex-logo.png" width="104" alt="LinHex logo"></p>

<h1 align="center">LinHex</h1>

<p align="center">
  <a href="README.md">English</a> · <b>简体中文</b>
</p>

<p align="center">
  <a href="https://github.com/Wglly/linhex/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/Wglly/linhex/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://github.com/Wglly/linhex/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Wglly/linhex?label=release&amp;color=2ea44f"></a>
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/github/license/Wglly/linhex?label=license&amp;color=2ea44f"></a>
  <img alt="Rust 1.85+" src="https://img.shields.io/badge/rust-1.85%2B-orange?logo=rust&amp;logoColor=white">
  <img alt="Linux" src="https://img.shields.io/badge/platform-Linux-2f6f3e?logo=linux&amp;logoColor=white">
  <img alt="Material Design 3" src="https://img.shields.io/badge/UI-Material%20Design%203-6750A4">
</p>

<p align="center"><strong>面向 Linux 的 Material Design 3 磁盘与分区管理器</strong><br>Rust + egui · Arch / Debian / Fedora</p>

LinHex 是一个独立的开源磁盘工具，参考 DiskGenius 的常用工作流重新实现：磁盘与分区总览、GPT/MBR 分区表检查、创建/删除/格式化分区、整盘镜像备份恢复、SMART 健康读取、丢失分区签名扫描。界面与动画完全使用 Rust 绘制，遵循 Material Design 3 的颜色、圆角、层次与动效规范。

> **关于“把 DiskGenius 移植到 Linux”**
>
> DiskGenius 是闭源商业软件，包含大量文件系统驱动、恢复算法与授权组件；逐字节移植既不现实，也不允许复制其代码或资源。
> LinHex 是**独立重写**：没有使用 DiskGenius 的任何二进制、图标、字符串或反编译结果，只参考公开的磁盘工具工作流。它覆盖核心的“看盘、分区、格式化、备份、体检”场景，不宣称与 DiskGenius 功能完全对等。

## 界面

| 概览 | 分区管理 |
| :--: | :--: |
| ![概览](docs/images/linhex-overview.png) | ![分区](docs/images/linhex-partitions.png) |

| 工具箱 | 健康 |
| :--: | :--: |
| ![工具](docs/images/linhex-tools.png) | ![健康](docs/images/linhex-health.png) |

| 新建分区（MD3 对话框） | 关于 |
| :--: | :--: |
| ![新建分区](docs/images/linhex-new-partition.png) | ![关于](docs/images/linhex-about.png) |

| 十六进制编辑器 | 外观与配色 |
| :--: | :--: |
| ![Hex](docs/images/linhex-hex.png) | ![Theme](docs/images/linhex-theme.png) |

| 文件恢复扫描 | 文件详情 / 块簇信息 |
| :--: | :--: |
| ![Recovery scan](docs/images/linhex-recover.png) | ![Recovery details](docs/images/linhex-recover-details.png) |

| 本地磁盘/分区列表 | 原始磁盘只读视图 |
| :--: | :--: |
| ![Disks](docs/images/linhex-disks.png) | ![Raw disk](docs/images/linhex-rawdisk.png) |

| 文件恢复 / 解密模式 |
| :--: |
| ![Recovery](docs/images/linhex-recovery.png) |

| 内置文件浏览器 / 搜索 |
| :--: |
| ![Browser](docs/images/linhex-browser.png) |

## 功能状态

| 能力 | 状态 | 说明 |
| --- | :--: | --- |
| 磁盘 / 分区 / 挂载 / 用量总览 | ✅ | `lsblk`、`df`，无需 root |
| GPT / MBR 分区表解析 | ✅ | 自研解析器，校验 header/entries CRC32、GUID 类型名 |
| 新建分区 | ✅ | `sfdisk --append`，1 MiB 对齐，GPT/MBR 自动选择类型 |
| 删除分区 | ✅ | `sfdisk --delete`，已挂载拒绝执行 |
| 格式化 | ✅ | ext4 / Btrfs / XFS / FAT32 / exFAT / NTFS / swap |
| 整盘镜像备份 | ✅ | 原始 `.img` 逐字节复制 |
| 镜像恢复 | ✅ | 必须输入 `ERASE`，镜像不得大于目标盘 |
| SMART 健康与属性 | ✅ | `smartctl --json`，NVMe/ATA 字段兼容 |
| 丢失分区签名扫描 | ✅（只读） | ext / NTFS / FAT / exFAT / XFS / Btrfs / LUKS，扫描首尾区域 |
| 明暗主题 / 中英切换 / MD3 动效 | ✅ | 页面淡入、导航指示、对话框、Snackbar、悬停 |
| 可自定义主题 | ✅ | 6 组预设；主色/辅色/强调色/背景/错误色逐项调整；容器与文字色自动推导；即时生效并持久化 |
| 十六进制编辑器 | ✅ | Hex / ASCII / UTF-16LE 视图，编辑、插入、删除、撤销/重做、查找、跳转、选区、复制粘贴 |
| 底层变换 / 解密 | ✅ | XOR、ADD、SUB、ROL、ROR、SHL、SHR、NOT、NEG、位反转、半字节交换、2/4/8 字节交换、整体反转、单字节 XOR 自动分析 |
| 转码 | ✅ | UTF-8↔UTF-16LE/BE、Base64、URL、十六进制文本、ROT13 |
| 校验和 / 数据检查器 | ✅ | CRC32、Adler32、MD5、SHA-256、熵、u8/i8…f64、ASCII/UTF-16 预览 |
| 本地原始磁盘查看 | ✅ | Hex 页列出本地磁盘/分区；通过 pkexec 分页只读读取，未加载扇区显示 `??`；不写物理磁盘 |
| 单独文件恢复/解密 | ✅ | 以磁盘同款界面打开单个文件；XOR/ADD/移位/转码/XOR 分析；结果默认另存，源文件绝不被覆盖 |
| 内置文件浏览器 | ✅ | 目录导航、文件名搜索、包含子目录、隐藏文件、双击打开、恢复模式打开；附「粘贴」按钮 |
| MD3 视觉与动效 | ✅ | 28px 卡片圆角、18px 输入框、胶囊形按钮/标签、层级阴影；导航图标缩放/按压缩放、按钮悬浮提升、字段聚焦描边 |
| 文件级扫盘恢复 | ✅ | 文件签名雕刻（JPEG/PNG/PDF/ZIP/RAR/7z/ELF/SQLite/MP3/MP4 等）；显示起始块、簇号、大小、置信度；点击查看详情并导出 |
| 分区移动 / 无损调整大小 | ⛔ | 高风险，需要文件系统级实现，路线图 |
| 原始文件名 / 文件系统目录树 | ⛔ | 当前为签名雕刻，原名需要 NTFS MFT / FAT 目录项 / ext inode 解析 |
| 安全擦除 / TRIM / 克隆校验 | ⛔ | 路线图 |
| 直接写入块设备 | ⛔ | 原始磁盘只读查看；编辑请使用镜像 |
| LVM / LUKS / RAID 拓扑编辑 | ⛔ | 只读展示其挂载状态，不编辑 |
| 启动修复 / 虚拟磁盘 | ⛔ | 不在本版本范围 |

## 本机已构建产物

`dist/` 目录包含可直接分发的构建结果（详见 `dist/SHA256SUMS`）：

- `linhex-0.4.1-linux-x86_64.tar.gz` — 通用便携包（解压后 `sudo ./install.sh`）
- `linhex_0.4.1_amd64.deb` — Debian/Ubuntu
- `linhex-0.4.1-1-x86_64.pkg.tar.zst` — Arch 系
- `linhex` — 已编译的发布二进制

## 安装

### Arch Linux / CachyOS / Manjaro

```bash
sudo pacman -S --needed base-devel rust util-linux polkit smartmontools \
  e2fsprogs btrfs-progs xfsprogs dosfstools exfatprogs ntfs-3g parted

git clone <this-repo> linhex && cd linhex
cargo build --release
sudo ./install.sh
```

或者用 PKGBUILD：

```bash
cd packaging/arch
makepkg -si
```

### Debian 13 / Ubuntu 26.04

```bash
sudo apt install build-essential cargo pkg-config libxkbcommon-dev libwayland-dev \
  libgl1-mesa-dev util-linux policykit-1 smartmontools \
  e2fsprogs btrfs-progs xfsprogs dosfstools exfatprogs ntfs-3g parted

cargo build --release
sudo ./install.sh
```

### Fedora 44+

```bash
sudo dnf install gcc gcc-c++ cargo pkg-config libxkbcommon-devel wayland-devel \
  mesa-libGL-devel util-linux polkit smartmontools \
  e2fsprogs btrfs-progs xfsprogs dosfstools exfatprogs ntfs-3g parted

cargo build --release
sudo ./install.sh
```

`install.sh` 默认安装到 `/usr/local`，可以用 `PREFIX=/usr sudo -E ./install.sh` 覆盖。安装内容：二进制、`.desktop`、图标、AppStream 元数据、许可证。

> `mkfs.ntfs` 来自 `ntfs-3g`（部分发行版包名为 `ntfsprogs`）。只有当你需要 NTFS 格式化时才必须安装；缺失时 LinHex 会给出明确错误。

## 运行

```bash
linhex                 # 打开图形界面
linhex --selftest      # 输出磁盘/环境 JSON，适合排障
linhex --version
```

- 读取操作不需要 root。
- 所有写入（新建、删除、格式化、恢复）通过 `pkexec` 以 root 执行，会弹出 polkit 授权窗口。
- 首次写入前建议先“备份为镜像”。

## 页面与工具箱

主导航保留六个入口，底层编辑与恢复统一收进「工具箱」：

1. **概览**：磁盘数量、总容量、分区数、已挂载数；每块磁盘卡片显示型号、接口、分区表类型和分配比例。
2. **分区**：磁盘切换、分区表、容量/文件系统/挂载点/用量；支持新建、删除、格式化、查看 GPT/MBR 原始条目。
3. **工具箱**：
   - **十六进制编辑器**：Hex / ASCII / UTF-16LE，编辑、变换/解密、转码、XOR 分析、校验和与数据检查器；可直接只读打开本地磁盘/分区。
   - **文件恢复扫描**：选择磁盘/分区与范围，按签名扫描；结果显示起始块/簇、大小、置信度，点击查看详情并导出恢复文件。
   - **镜像与分区工具**：镜像备份、镜像恢复、丢失分区扫描。
4. **健康**：SMART 总览（温度、通电时间、重映射扇区、磨损）与属性表。
5. **外观**：预设与逐项自定义颜色；明暗两套配色分别保存。
6. **关于**：能力边界、安全模型、依赖检查、快捷键。

十六进制与恢复页面顶部都有「← 工具箱」返回入口；进入后左侧导航的「工具」保持高亮。

十六进制编辑器的完整说明（每个变换/转码的语义、快捷键、容量限制）见 [docs/HEXEDITOR.md](docs/HEXEDITOR.md)；文件恢复扫描的块/簇语义、支持格式与 R-Studio 能力对照见 [docs/RECOVERY.md](docs/RECOVERY.md)。Logo 的含义、配色与最小尺寸见 [docs/BRAND.md](docs/BRAND.md)。

## 快捷键

| 快捷键 | 动作 |
| --- | --- |
| `Ctrl+1…8` | 切换页面（5=十六进制、8=恢复；也可从工具箱进入） |
| `Ctrl+R` | 刷新磁盘 |
| `Ctrl+D` | 切换明暗主题 |
| `Ctrl+T` | 查看分区表（需要授权） |
| `Ctrl+N` | 新建分区 |
| `Ctrl+S` / `Ctrl+O` | 十六进制页保存 / 打开 |
| `Ctrl+Z` / `Ctrl+Y` | 撤销 / 重做 |
| `Ctrl+F` / `Ctrl+G` | 查找 / 跳转偏移 |
| `Ctrl+C` / `Ctrl+V` | 复制 / 粘贴选区 |
| `Tab` | Hex / ASCII 模式切换 |
| `Ctrl+8` | 文件恢复页 |
| `Ctrl+Q` | 退出 |
| `Esc` | 关闭对话框 |

## 安全模型

- **最小权限**：UI 进程永远以普通用户运行；助手进程才做写入。
- **参数化命令**：使用 `Command` 参数数组，不拼接 shell，避免注入。
- **设备校验**：只接受 `/dev/` 下的块设备；拒绝挂载中的磁盘/分区（通过 `lsblk` 树识别 LUKS/LVM 子设备）。
- **破坏性确认**：恢复镜像必须输入 `ERASE`；删除/格式化在 UI 中二次确认。
- **可审计**：助手每次返回结构化 JSON；错误原样展示。
- **十六进制编辑器**可只读查看本地磁盘/分区原始扇区（pkexec 授权、分页读取）；编辑仍只针对普通文件/镜像（上限 256 MiB），不写物理磁盘；需要修改磁盘时先备份为 `.img`。

详见 [docs/SAFETY.md](docs/SAFETY.md)。

## 技术栈

- **Rust 2021**，`eframe/egui 0.38`（Glow + Wayland/X11）
- 自绘 Material 3 组件：颜色 token、导航栏、卡片、按钮、Chip、Switch、Donut、Dialog、Snackbar、页面过渡
- 无 GTK/Qt 运行时依赖；单个二进制
- 磁盘数据来自 `lsblk`/`df`/`smartctl`；写入使用 `sfdisk`/`mkfs.*`/`wipefs`
- 中文界面使用系统 Source Han Sans / Noto CJK，自动回退

架构与助手 JSON 协议见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)，与 DiskGenius 的功能对照见 [docs/COMPARISON.md](docs/COMPARISON.md)。

## 开发

```bash
cargo test                 # 单元测试（含 GPT CRC、SMART、扫描、路径校验）
cargo build --release
./target/release/linhex --selftest
cargo fmt
cargo clippy --all-targets
```

用镜像文件测试破坏性逻辑（不需要 root，也不会碰真实磁盘）：

```bash
truncate -s 64M /tmp/disk.img
printf 'label: gpt\nstart=2048,size=8192,type=L\n' | sfdisk /tmp/disk.img
LINHEX_ALLOW_IMAGE=1 ./target/release/linhex --helper table '{"device":"/tmp/disk.img"}'
```

测试与验收清单见 [docs/TESTING.md](docs/TESTING.md)。

## 打包

- Arch：`packaging/arch/PKGBUILD`
- Debian/Ubuntu：`packaging/debian/` + `packaging/build-deb.sh`
- Fedora/RHEL：`packaging/rpm/linhex.spec` + `packaging/build-rpm.sh`
- 通用：`install.sh` / `uninstall.sh`

细节见 [docs/PACKAGING.md](docs/PACKAGING.md)。

## 路线图

1. 分区移动 / 调整大小（先 ext4，再 Btrfs/XFS）
2. 克隆磁盘/分区并做 SHA-256 校验
3. 恢复引擎：文件系统目录/MFT 重建（签名雕刻已在 0.4 提供）
4. LUKS / LVM 安全识别与只读拓扑
5. 命令行批处理模式与脚本接口
6. 国际化（当前中英双语硬编码）

## 法律与商标

- LinHex 以 MIT 许可发布。
- “DiskGenius” 是其权利人的商标；本项目与其无关联，也未使用其代码、图标、文案或反编译产物。
- 磁盘操作具有数据丢失风险，请务必先备份。作者不对误操作造成的数据损失承担责任。
