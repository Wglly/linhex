Name:           linhex
Version:        0.4.1
Release:        1%{?dist}
Summary:        Material Design 3 disk and partition manager
License:        MIT
URL:            https://example.invalid/linhex
Source0:        %{name}-%{version}.tar.gz
BuildRequires:  cargo rust pkgconf-pkg-config libxkbcommon-devel wayland-devel mesa-libGL-devel
Requires:       util-linux polkit
Recommends:     smartmontools e2fsprogs btrfs-progs xfsprogs dosfstools exfatprogs ntfs-3g parted
%global debug_package %{nil}

%description
LinHex is a Rust desktop utility for inspecting disks and partitions,
creating, deleting and formatting partitions through pkexec, backing up raw
disk images, reading SMART health and scanning for lost partition signatures.

%prep
%autosetup -n %{name}-%{version}

%build
cargo build --release --locked

%install
install -Dm755 target/release/linhex %{buildroot}%{_bindir}/linhex
install -Dm644 assets/linhex.desktop %{buildroot}%{_datadir}/applications/linhex.desktop
install -Dm644 assets/linhex.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/linhex.svg
%{_datadir}/icons/hicolor/256x256/apps/linhex.png
install -Dm644 assets/linhex-256.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/linhex.png
install -Dm644 assets/org.linhex.LinHex.metainfo.xml \
  %{buildroot}%{_datadir}/metainfo/org.linhex.LinHex.metainfo.xml
install -Dm644 LICENSE %{buildroot}%{_licensedir}/linhex/LICENSE

%files
%{_bindir}/linhex
%{_datadir}/applications/linhex.desktop
%{_datadir}/icons/hicolor/scalable/apps/linhex.svg
%{_datadir}/icons/hicolor/256x256/apps/linhex.png
%{_datadir}/metainfo/org.linhex.LinHex.metainfo.xml
%license LICENSE
