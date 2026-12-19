# Product Requirements Document (PRD)
## rtool — Color Picker (first tool)

**Status:** Draft v0.1
**Platform:** Ubuntu 26.04 LTS (Wayland)
**Category:** Native Linux desktop application
**Language:** Rust (GTK4 + libadwaita)

---

## 1. Overview

A small, fast, native Linux **toolbox** called **rtool**: a single window hosting a sidebar of
small utilities. The first utility is a **screen color picker**, modelled on
PowerToys Color Picker: sample a color from anywhere on screen and copy it in
several formats.

## 2. Goals

- Native GTK4/libadwaita UI, no webview.
- Pick a color from the whole screen on Wayland without root.
- Show and copy HEX, RGB, HSL, HSV, CMYK.
- A tool sidebar so more utilities can be added without touching existing tools,
  with Settings pinned to its bottom.
- Keyboard shortcut to trigger the Color Picker (default `Ctrl+Shift+Alt+C`,
  configurable in Settings).
- Settings modal with Shortcuts and About (version + update check/install).

## 3. Non-goals (MVP)

- Global activation shortcut (Win+Shift+C equivalent) — needs the
  GlobalShortcuts portal; later.
- Color-name lookup, history, editor, palette.
- Windows and macOS.

## 4. Lifecycle rule

> Closing the window hides it to the top-bar indicator (the app keeps running);
> quitting happens only from the indicator's "Quit" menu, or an update-install
> relaunch.

Picking a color, switching tools, or a portal error must never terminate the
process. The top-bar indicator is the single, explicit quit path.

## 5. Functional requirements (Color Picker)

| ID | Requirement |
|---|---|
| F-01 | Sample a color from anywhere on screen via the XDG desktop portal |
| F-02 | Show the picked color as a large swatch |
| F-03 | Display HEX, RGB, HSL, HSV, CMYK values |
| F-04 | Copy any format to the clipboard in one click |
| F-05 | Cancel with Esc returns to the previous state |
| F-06 | Fail gracefully (message, no crash) when the portal is unavailable |
| F-07 | Trigger picking from the configured shortcut (default `Ctrl+Shift+Alt+C`) |
| F-08 | Settings (sidebar footer): edit/reset shortcut; About with version check and update install |

## 6. Future tools

Candidates only — each lands as a new `Tool` implementation:

- Color contrast checker
- Screen ruler
- Unit / timestamp converters
- Regex tester

None of these block the Color Picker MVP.
