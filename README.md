# rtool

A native Linux toolbox in Rust (GTK4 + libadwaita). First tool: **Color Picker**.
More tools are planned.

A sibling of [rmux](https://github.com/geneshairzan/rmux) — the native Linux
terminal — sharing the same Rust + GTK4 stack and update mechanism.

## Features

- Pick a color from anywhere on the screen (works on Wayland via the XDG
  desktop portal; no root needed).
- Live swatch plus five formats: HEX, RGB, HSL, HSV, CMYK.
- One-click copy of any format to the clipboard.
- Tool sidebar, ready for more tools.
- Top-bar indicator: closing the window hides it to the Ubuntu top bar and
  keeps running — restore it from the indicator icon, or quit from its menu.
- In-app **Check for Updates** (header-bar icon): queries GitHub releases and
  installs via `pkexec dpkg -i`, then relaunches.

Closing the window hides to the top-bar indicator instead of quitting; picking
a color, switching tools or an error never quits the app.

## Build

System deps (Ubuntu):

```bash
sudo apt install -y build-essential libgtk-4-dev libadwaita-1-dev
```

```bash
make build     # release build
make run       # debug run
make test      # unit tests
make deb       # build app/target/deb-stage/rtool_<version>_amd64.deb
make install-user
```

## Install

From a GitHub release `.deb`:

```bash
sudo apt install -y ./rtool_0.2.0_amd64.deb
```

Or from source:

```bash
make install-user
```

> The top-bar icon needs the `rtool` icon in the icon theme (installed by the
> `.deb` or `make install-user`) and, on stock GNOME, the AppIndicator
> extension (Ubuntu ships `ubuntu-appindicators`).

## Release

```bash
git tag v0.2.0
git push origin main --tags
./packaging/deb/build-deb.sh 0.2.0 amd64
gh release create v0.2.0 app/target/deb-stage/rtool_0.2.0_amd64.deb \
  --title "v0.2.0" --notes "Rebranded as rtool"
```

## Layout

```
app/         Rust application (Cargo project)
docs/        PRD and architecture
build/       Build scripts and packaging notes
data/        Desktop entry, metainfo, icon
packaging/   Debian packaging
```

## License

MIT (add `LICENSE` before publishing).
