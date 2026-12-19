# Architecture

## Layout

```
app/src/
├── main.rs      # libadwaita Application, single-instance startup, tray spawn
├── window.rs    # Header bar + tool sidebar + view stack + tray/update wiring
├── tools/
│   ├── mod.rs   # Tool trait + registry
│   └── color_picker.rs  # Color Picker tool (swatch, formats, copy, pick flow)
├── color.rs     # Pure color math (no GTK), unit-tested
├── portal.rs    # XDG desktop portal PickColor client (zbus)
├── tray.rs      # Top-bar indicator (StatusNotifierItem via ksni)
└── updater.rs   # GitHub release check + deb install + relaunch
```

## Design

- **Tools** are decoupled behind the `Tool` trait (`name`, `icon`, `view`).
  The window only knows the registry in `tools::all()`; a new tool is one file
  plus one line in the registry.
- **Color math is pure** (`color.rs`) so the conversions are testable headless.
- **Screen picking goes through the portal** (`portal.rs`). On Wayland the
  compositor owns the pixels, so `org.freedesktop.portal.Screenshot.PickColor`
  is the only portable, root-free way to sample the screen. It returns an RGB
  triple in `[0, 1]`.

## Threading

`portal::pick_color` blocks until the user picks or cancels, so it runs on a
worker thread. The result crosses back to the GTK main loop over a `std::sync::mpsc`
channel drained by a 50 ms `glib::timeout_add_local` poller (same pattern as the
reference `rmux` terminal).

## Close rule

`window.rs` hides to the top-bar indicator on `close_request` (Stop) unless the
shared `confirmed_quit` flag is set. The indicator's "Quit" menu (and the
update-install relaunch) set that flag and close for real, so the indicator is
the only quit path.
