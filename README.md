# toolbox

A native Linux toolbox in Rust (GTK4 + libadwaita). First tool: **Color Picker**.
More tools are planned.

## Features

- Pick a color from anywhere on the screen (works on Wayland via the XDG
  desktop portal; no root needed).
- Live swatch plus five formats: HEX, RGB, HSL, HSV, CMYK.
- One-click copy of any format to the clipboard.
- Tool sidebar, ready for more tools.
- In-app **Check for Updates** (header-bar icon): queries GitHub releases and
  installs via `pkexec dpkg -i`, then relaunches.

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
make test      # unit tests
make deb       # build app/target/deb-stage/toolbox_<version>_amd64.deb
make install-user
```

## Install (this machine)

From a GitHub release `.deb`:

```bash
sudo apt install -y ./toolbox_0.1.0_amd64.deb
```

Or from source:

```bash
make install-user
```

## Release

```bash
git tag v0.1.0
git push origin main --tags
./packaging/deb/build-deb.sh 0.1.0 amd64
gh release create v0.1.0 app/target/deb-stage/toolbox_0.1.0_amd64.deb \
  --title "v0.1.0" --notes "First release: Color Picker"
```

## Layout

```
app/         Rust application (Cargo project)
docs/        PRD and architecture
build/       Build scripts and packaging notes
data/        Desktop entry, metainfo, icon
packaging/   Debian packaging
```

The binary/package name is `toolbox`; the GitHub repo is `linux_toolkit`.
