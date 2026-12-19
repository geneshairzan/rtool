# Architecture

## Layout

```
app/src/
├── main.rs      # libadwaita Application, CSS, single-instance startup, tray spawn
├── window.rs    # Header bar, tool sidebar + Settings footer, shortcut engine, tray wiring
├── settings.rs  # Two-column settings modal: Shortcuts + About (version check/updates)
├── config.rs    # Persistent AppConfig + shortcut matching (pure, unit-tested)
├── style.rs     # Dark "Antigravity" CSS shared with rmux
├── tools/
│   ├── mod.rs   # Tool trait + registry
│   ├── color_picker.rs  # Color Picker tool (swatch, formats, copy, pick action)
│   └── screenshot.rs    # Portal screenshot capture + annotation editor window
├── annotate.rs  # Pure cairo image ops (strokes, blur, pixelate, invert, crop) unit-tested
├── color.rs     # Pure color math (no GTK), unit-tested
├── portal.rs    # XDG desktop portal PickColor + Screenshot client (zbus)
├── tray.rs      # Top-bar indicator (StatusNotifierItem via ksni)
└── updater.rs   # GitHub release check + deb install + relaunch
```

## Design

- **Tools** are decoupled behind the `Tool` trait (`name`, `icon`, `view`, optional
  `shortcut` id + action). The window only knows the registry in `tools::all()`; a new
  tool is one file plus one line in the registry. Each tool's shortcut action is what
  the window's shortcut engine triggers.
- **Screenshot capture** uses `org.freedesktop.portal.Screenshot.Screenshot` (interactive
  region selector or full screen). The editor works on a cairo `ImageSurface` history
  stack (undo/redo), with pure image operations in `annotate.rs`. Blur/pixelate/invert/crop
  are applied to the selected rectangle; strokes are vector-rendered into the surface on
  release. Pin opens a separate window (Wayland exposes no keep-above API in GTK4).
  Imgur upload shells out to `curl` and needs `screenshot.imgur_client_id` in config.
- **Color math is pure** (`color.rs`) so the conversions are testable headless.
- **Screen picking goes through the portal** (`portal.rs`). On Wayland the
  compositor owns the pixels, so `org.freedesktop.portal.Screenshot.PickColor`
  is the only portable, root-free way to sample the screen. It returns an RGB
  triple in `[0, 1]`.
- **Settings** (`settings.rs`) mirror rmux: a two-column modal opened from the
  sidebar footer, with Shortcuts (capture, default `Ctrl+Shift+Alt+C`, reset)
  and About (version, Check for Updates / Download & Install / Restart Now).
  Config persists at `~/.config/rtool/config.json`.
- **Shortcut engine** (`window.rs`): a capture-phase `EventControllerKey` on the
  window matches the configured shortcut via `config::matches_shortcut` and runs
  the active tool's action. It works while rtool has focus (not a system-wide
  portal shortcut).

## Threading

`portal::pick_color` blocks until the user picks or cancels, so it runs on a
worker thread. The result crosses back to the GTK main loop over a `std::sync::mpsc`
channel drained by a 50 ms `glib::timeout_add_local` poller (same pattern as the
reference `rmux` terminal). Update checks and installs follow the same pattern.

## Close rule

`window.rs` hides to the top-bar indicator on `close_request` (Stop) unless the
shared `confirmed_quit` flag is set. The indicator's "Quit" menu (and the
update-install restart) set that flag and close for real, so the indicator is
the only quit path.
