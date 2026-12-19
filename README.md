# Toolbox

A native Linux toolbox in Rust (GTK4 + libadwaita). First tool: **Color Picker**.
More tools are planned.

## Features

- Pick a color from anywhere on the screen (works on Wayland via the XDG
  desktop portal; no root needed).
- Live swatch plus five formats: HEX, RGB, HSL, HSV, CMYK.
- One-click copy of any format to the clipboard.
- Tool sidebar, ready for more tools.

The window **never closes except via the header-bar close button** — picking a
color, switching tools or an error never quits the app.

## Build

System deps (Ubuntu):

```bash
sudo apt install -y build-essential libgtk-4-dev libadwaita-1-dev
```

```bash
make build     # release build
make run       # debug run
make test      # unit tests (color math)
make install-user
```

## Layout

```
app/    Rust application (Cargo project)
docs/   PRD and architecture
build/  Build scripts and packaging notes
```

The application id and binary name are `toolbox` placeholders — rename before
release.

## License

MIT (add `LICENSE` before publishing).
