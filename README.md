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
| Screenshot | Flash-free region/full-screen capture via Mutter ScreenCast on GNOME Wayland (XDG portal fallback), with optional delay (0/3/5/10 s) |
| After capture | Open editor, copy straight to clipboard, or save directly to the configured folder |
| Annotation editor | Configurable top toolbar (Settings → Editor); defaults: pencil, marker, arrow, box, text, blur, crop |
| Editor actions | Copy (Enter), Save As, undo/redo shortcuts, color palette + custom color, size control |
| Save folder | Configurable; defaults to `~/Pictures/Screenshots` (`rtool-YYYYMMDD-HHMMSS.png`) |
| Tool sidebar | Ready for more tools — each tool is one file behind a shared `Tool` trait |
| Top-bar indicator | Close hides to the Ubuntu top bar, the app keeps running |
| Settings | Left-panel footer opens a two-column settings modal (Shortcuts, Editor toolbar, About rtool) |
| Shortcuts | Configurable Color Picker (`Ctrl+Shift+Alt+C`) and Screenshot (`Ctrl+Shift+P`) shortcuts; `rtool --screenshot` works from a desktop keybinding too |
| Updates | "Check for Updates" in Settings → About installs new releases via `pkexec` |

A sibling of [rmux](https://github.com/geneshairzan/rmux) — the native Linux
terminal — sharing the same Rust + GTK4 stack and update mechanism.

## Install

### From .deb (Ubuntu)

Download the latest `.deb` from [GitHub Releases](https://github.com/geneshairzan/rtool/releases/latest), then:

```bash
curl -LO https://github.com/geneshairzan/rtool/releases/download/v0.5.1/rtool_0.5.1_amd64.deb
sudo apt install -y ./rtool_0.5.1_amd64.deb
```

Build the package from source:

```bash
./packaging/deb/build-deb.sh 0.5.1 amd64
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
│   ├── color_picker.rs  # Color Picker tool (swatch, formats, copy, pick action)
│   └── screenshot.rs    # Screenshot capture tool + annotation editor window
├── annotate.rs   # Pure cairo image ops: strokes, blur/pixelate/invert/crop (unit-tested)
├── color.rs      # Color math (HEX/RGB/HSL/HSV/CMYK), unit-tested
├── portal.rs     # XDG desktop portal PickColor + Screenshot client
├── tray.rs       # Top-bar indicator (StatusNotifierItem)
└── updater.rs    # Update check, deb install and relaunch
```

## Configuration

Settings are stored at `~/.config/rtool/config.json`:

```json
{
  "shortcuts": {
    "pick_color": "Ctrl+Shift+Alt+C",
    "screenshot": "Ctrl+Shift+P"
  },
  "screenshot": {
    "save_dir": "",
    "imgur_client_id": ""
  }
}
```

`screenshot.save_dir` defaults to `~/Pictures/Screenshots` when empty (also selectable from
the Screenshot tool). `editor_tools` controls which tools appear in the editor toolbar.

For a system-wide shortcut on GNOME, bind a custom keyboard shortcut to
`rtool --screenshot` (the running tray instance captures immediately without
opening the main window). Area selection is rtool's own fullscreen overlay
(drag to select, double-click or Enter to confirm, Esc to cancel).

## License

[MIT](LICENSE).
