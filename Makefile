PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin
DATADIR ?= $(PREFIX)/share
APPDIR ?= $(DATADIR)/applications
ICONDIR ?= $(DATADIR)/icons/hicolor/scalable/apps
ACTIONDIR ?= $(DATADIR)/icons/hicolor/scalable/actions
MANIFEST := app/Cargo.toml

.PHONY: all build run test deb install-user clean

all: build

build:
	cargo build --release --manifest-path $(MANIFEST)

run:
	cargo run --release --manifest-path $(MANIFEST)

test:
	cargo test --manifest-path $(MANIFEST)

deb:
	./packaging/deb/build-deb.sh

install-user: build
	mkdir -p $(BINDIR) $(APPDIR) $(ICONDIR) $(ACTIONDIR)
	install -m 0755 app/target/release/rtool $(BINDIR)/rtool
	install -m 0644 data/org.rtool.App.desktop $(APPDIR)/org.rtool.App.desktop
	install -m 0644 data/icons/rtool.svg $(ICONDIR)/rtool.svg
	install -m 0644 data/icons/hicolor/scalable/actions/rtool-picker-symbolic.svg $(ACTIONDIR)/rtool-picker-symbolic.svg
	install -m 0644 data/icons/hicolor/scalable/actions/rtool-screenshot-symbolic.svg $(ACTIONDIR)/rtool-screenshot-symbolic.svg
	update-desktop-database $(APPDIR) 2>/dev/null || true
	gtk-update-icon-cache $(DATADIR)/icons/hicolor 2>/dev/null || true
	@echo "rtool installed to $(BINDIR)/rtool"

clean:
	cargo clean --manifest-path $(MANIFEST)
