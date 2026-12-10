# Packaging notes

LinHex is a single dynamically linked Rust binary. It needs the usual desktop libraries
(`libxkbcommon`, Wayland/X11, OpenGL, fontconfig) at runtime, plus these external tools:

| Purpose | Arch | Debian/Ubuntu | Fedora |
| --- | --- | --- | --- |
| block devices / lsblk / sfdisk | `util-linux` | `util-linux` | `util-linux` |
| authorization | `polkit` | `policykit-1` | `polkit` |
| SMART | `smartmontools` | `smartmontools` | `smartmontools` |
| ext4 | `e2fsprogs` | `e2fsprogs` | `e2fsprogs` |
| Btrfs | `btrfs-progs` | `btrfs-progs` | `btrfs-progs` |
| XFS | `xfsprogs` | `xfsprogs` | `xfsprogs` |
| FAT | `dosfstools` | `dosfstools` | `dosfstools` |
| exFAT | `exfatprogs` | `exfatprogs` | `exfatprogs` |
| NTFS | `ntfs-3g` | `ntfs-3g` | `ntfs-3g` |
| partprobe | `parted` | `parted` | `parted` |

Build dependencies: Rust ≥ 1.85, `pkg-config`, `libxkbcommon`, Wayland/X11 headers, OpenGL
headers, fontconfig headers.

## Install layout

```
/usr/local/bin/linhex
/usr/local/share/applications/linhex.desktop
/usr/local/share/icons/hicolor/scalable/apps/linhex.svg
/usr/local/share/metainfo/org.linhex.LinHex.metainfo.xml
/usr/local/share/licenses/linhex/LICENSE
```

`PREFIX=/usr sudo -E ./install.sh` installs under `/usr` for distro packaging.

## Arch

```bash
cd packaging/arch
makepkg -si
```

The PKGBUILD expects a source tarball `linhex-$pkgver.tar.gz` in the same directory. Create it
from the repository root:

```bash
tar --exclude=target --exclude=.git -czf packaging/arch/linhex-0.4.1.tar.gz \
  --transform 's,^,linhex-0.4.1/,' .
```

`sha256sums=('SKIP')` is intentional for local builds; replace it with the real checksum before
uploading to the AUR.

## Debian / Ubuntu

```bash
./packaging/build-deb.sh
sudo dpkg -i packaging/linhex_0.4.1_amd64.deb
```

The script stages the binary, desktop file, icon, metainfo and license, then calls `dpkg-deb`.
It expects a release build in `target/release/linhex`.

## Fedora / RHEL

```bash
./packaging/build-rpm.sh
sudo dnf install packaging/rpmbuild/RPMS/x86_64/linhex-0.4.1-1.*.rpm
```

The spec uses the prebuilt binary (`%global debug_package %{nil}`) to avoid a second cargo run.

## Checks before release

- `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`
- `linhex --selftest` on each target distribution
- desktop file validates with `desktop-file-validate`
- metainfo validates with `appstreamcli validate`
- binary starts on Wayland and X11
