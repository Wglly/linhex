PREFIX ?= /usr/local
DESTDIR ?=
BINDIR := $(DESTDIR)$(PREFIX)/bin
APPDIR := $(DESTDIR)$(PREFIX)/share/applications
ICONDIR := $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps
METADIR := $(DESTDIR)$(PREFIX)/share/metainfo
LICDIR := $(DESTDIR)$(PREFIX)/share/licenses/linhex

.PHONY: all build run test check fmt clippy install uninstall clean \
	package-arch package-deb package-rpm screenshots

all: build

build:
	cargo build --release --locked

run: build
	./target/release/linhex

test:
	cargo test

check: fmt clippy test

fmt:
	cargo fmt --all --check

clippy:
	cargo clippy --all-targets -- -D warnings

install: build
	install -Dm755 target/release/linhex $(BINDIR)/linhex
	install -Dm644 assets/linhex.desktop $(APPDIR)/linhex.desktop
	install -Dm644 assets/linhex.svg $(ICONDIR)/linhex.svg
	install -Dm644 assets/org.linhex.LinHex.metainfo.xml \
		$(METADIR)/org.linhex.LinHex.metainfo.xml
	install -Dm644 LICENSE $(LICDIR)/LICENSE
	-update-desktop-database $(DESTDIR)$(PREFIX)/share/applications 2>/dev/null || true
	-gtk-update-icon-cache -qtf $(DESTDIR)$(PREFIX)/share/icons/hicolor 2>/dev/null || true

uninstall:
	rm -f $(BINDIR)/linhex $(APPDIR)/linhex.desktop $(ICONDIR)/linhex.svg \
		$(METADIR)/org.linhex.LinHex.metainfo.xml $(LICDIR)/LICENSE
	-rmdir $(LICDIR) 2>/dev/null || true

clean:
	cargo clean

package-arch:
	./packaging/arch/make-package.sh

package-deb:
	./packaging/build-deb.sh

package-rpm:
	./packaging/build-rpm.sh

dist: build
	./packaging/build-portable.sh
	./packaging/build-deb.sh || true

screenshots: build
	LINHEX_PAGE=1 ./target/release/linhex & sleep 4; \
	spectacle -a -b -n -o docs/images/linhex-overview.png; kill $$! 2>/dev/null || true
