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
| Settings | Left-panel footer opens a two-column settings modal (Shortcuts, About rtool) |
| Shortcuts | Configurable Color Picker shortcut, default `Ctrl+Shift+Alt+C` (while rtool is open) |
| Updates | "Check for Updates" in Settings → About installs new releases via `pkexec` |

A sibling of [rmux](https://github.com/geneshairzan/rmux) — the native Linux
terminal — sharing the same Rust + GTK4 stack and update mechanism.

## Install

### From .deb (Ubuntu)

Download the latest `.deb` from [GitHub Releases](https://github.com/geneshairzan/rtool/releases/latest), then:

```bash
curl -LO https://github.com/geneshairzan/rtool/releases/download/v0.4.2/rtool_0.4.2_amd64.deb
sudo apt install -y ./rtool_0.4.2_amd64.deb
```

Build the package from source:

```bash
./packaging/deb/build-deb.sh 0.4.2 amd64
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
├── main.rs       # App entry, CSS, top-bar indicator startup
├── window.rs     # Root window, sidebar footer, shortcut engine, close-to-tray
├── settings.rs   # Settings modal: Shortcuts (capture/reset) + About/updates
├── config.rs     # Persistent config (~/.config/rtool/config.json) + shortcut matching
├── style.rs      # Dark "Antigravity" CSS shared with rmux
├── tools/
│   ├── mod.rs        # Tool trait + registry
│   └── color_picker.rs  # Color Picker tool (swatch, formats, copy, pick action)
├── color.rs      # Color math (HEX/RGB/HSL/HSV/CMYK), unit-tested
├── portal.rs     # XDG desktop portal PickColor client
├── tray.rs       # Top-bar indicator (StatusNotifierItem)
└── updater.rs    # Update check, deb install and relaunch
```

## Configuration

Settings are stored at `~/.config/rtool/config.json`:

```json
{
  "shortcuts": {
    "pick_color": "Ctrl+Shift+Alt+C"
  }
}
```

## License

[MIT](LICENSE).
