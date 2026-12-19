PREFIX ?= $(HOME)/.local
BINDIR ?= $(PREFIX)/bin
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
	mkdir -p $(BINDIR)
	install -m 0755 app/target/release/toolbox $(BINDIR)/toolbox
	@echo "toolbox installed to $(BINDIR)/toolbox"

clean:
	cargo clean --manifest-path $(MANIFEST)
