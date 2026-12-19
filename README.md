<div align="center">

<img src="data/icons/rtool.svg" width="128" height="128" alt="rtool logo"/>

# rtool

**A fast, small, native Linux toolbox.**

Color picker first, more tools to come. Pure Rust, GTK4.

</div>

---

## Features

| Area | Detail |
|---|---|
| Color Picker | Pick any color on screen (Wayland portal, no root) and copy it in five formats |
| Formats | HEX, RGB, HSL, HSV and CMYK with one-click copy to the clipboard |
| Tool sidebar | Ready for more tools — each tool is one file behind a shared `Tool` trait |
| Top-bar indicator | Close hides to the Ubuntu top bar, the app keeps running |
| Updates | In-app "Check for Updates" installs new releases via `pkexec`, then relaunches |

A sibling of [rmux](https://github.com/geneshairzan/rmux) — the native Linux
terminal — sharing the same Rust + GTK4 stack and update mechanism.

## Install

### From .deb (Ubuntu)

```bash
sudo apt install -y ./rtool_0.3.2_amd64.deb
```

Build the package from source:

```bash
./packaging/deb/build-deb.sh 0.3.2 amd64
```

### From source

```bash
sudo apt install -y build-essential libgtk-4-dev libadwaita-1-dev
cargo run --release
make install-user
```

### Tests

```bash
cargo test
```

## Source layout

```
app/src/
├── main.rs       # App entry, top-bar indicator startup
├── window.rs     # Root window, header bar, close-to-tray
├── tools/
│   ├── mod.rs        # Tool trait + registry
│   └── color_picker.rs  # Color Picker tool (swatch, formats, copy, pick)
├── color.rs      # Color math (HEX/RGB/HSL/HSV/CMYK), unit-tested
├── portal.rs     # XDG desktop portal PickColor client
├── tray.rs       # Top-bar indicator (StatusNotifierItem)
└── updater.rs    # Update check, deb install and relaunch
```

## License

[MIT](LICENSE).
