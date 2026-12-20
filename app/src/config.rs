//! Persistent configuration at `~/.config/rtool/config.json`.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutsConfig {
    /// Shortcut that opens the Color Picker.
    #[serde(default = "default_pick_color")]
    pub pick_color: String,
    /// Shortcut that starts a region screenshot.
    #[serde(default = "default_screenshot")]
    pub screenshot: String,
}

fn default_pick_color() -> String {
    String::from("Ctrl+Shift+Alt+C")
}

fn default_screenshot() -> String {
    String::from("Ctrl+Shift+P")
}

impl Default for ShortcutsConfig {
    fn default() -> Self {
        Self {
            pick_color: default_pick_color(),
            screenshot: default_screenshot(),
        }
    }
}

fn default_true() -> bool {
    true
}

/// Tools shown in the screenshot annotation editor's top toolbar.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorToolsConfig {
    #[serde(default = "default_true")]
    pub pencil: bool,
    #[serde(default = "default_true")]
    pub marker: bool,
    #[serde(default)]
    pub line: bool,
    #[serde(default = "default_true")]
    pub arrow: bool,
    #[serde(default = "default_true")]
    pub rectangle: bool,
    #[serde(default)]
    pub circle: bool,
    #[serde(default = "default_true")]
    pub text: bool,
    #[serde(default = "default_true")]
    pub blur: bool,
    #[serde(default)]
    pub invert: bool,
    #[serde(default = "default_true")]
    pub crop: bool,
}

impl Default for EditorToolsConfig {
    fn default() -> Self {
        Self {
            pencil: true,
            marker: true,
            line: false,
            arrow: true,
            rectangle: true,
            circle: false,
            text: true,
            blur: true,
            invert: false,
            crop: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenshotConfig {
    /// Where captures are saved; empty means ~/Pictures/Screenshots.
    #[serde(default)]
    pub save_dir: String,
    /// Imgur API client id for the editor's Upload button; empty disables it.
    #[serde(default)]
    pub imgur_client_id: String,
}

impl Default for ScreenshotConfig {
    fn default() -> Self {
        Self {
            save_dir: String::new(),
            imgur_client_id: String::new(),
        }
    }
}

impl ScreenshotConfig {
    pub fn resolved_save_dir(&self) -> PathBuf {
        if !self.save_dir.trim().is_empty() {
            return PathBuf::from(self.save_dir.trim());
        }
        let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
        home.join("Pictures").join("Screenshots")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub shortcuts: ShortcutsConfig,
    #[serde(default)]
    pub screenshot: ScreenshotConfig,
    #[serde(default)]
    pub editor_tools: EditorToolsConfig,
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let base = std::env::var("XDG_CONFIG_HOME")
            .ok()
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("rtool");
        let _ = fs::create_dir_all(&dir);
        dir.join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let tmp = path.with_extension("tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(tmp, path);
            }
        }
    }
}

/// Does a key event match a shortcut string like `Ctrl+Shift+Alt+C`?
/// Modifiers must match exactly (Caps Lock / Num Lock are ignored).
pub fn matches_shortcut(
    shortcut: &str,
    keyval: gtk4::gdk::Key,
    state: gtk4::gdk::ModifierType,
) -> bool {
    use gtk4::gdk::{Key, ModifierType};

    let mut req = ModifierType::empty();
    let mut target = "";
    for part in shortcut.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => req |= ModifierType::CONTROL_MASK,
            "shift" => req |= ModifierType::SHIFT_MASK,
            "alt" => req |= ModifierType::ALT_MASK,
            "super" | "win" | "logo" => req |= ModifierType::SUPER_MASK,
            _ => target = part,
        }
    }
    let relevant =
        ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK | ModifierType::ALT_MASK | ModifierType::SUPER_MASK;
    if (state & relevant) != req || target.is_empty() {
        return false;
    }

    let lower = keyval.to_lower();
    let target = target.to_ascii_lowercase();
    match target.as_str() {
        "plus" | "=" | "+" => matches!(lower, Key::plus | Key::equal | Key::KP_Add),
        "minus" | "-" => matches!(lower, Key::minus | Key::KP_Subtract),
        "tab" => matches!(lower, Key::Tab | Key::KP_Tab | Key::ISO_Left_Tab),
        "enter" | "return" => matches!(lower, Key::Return | Key::KP_Enter),
        "space" => lower == Key::space,
        "escape" | "esc" => lower == Key::Escape,
        _ => {
            if let Some(ch) = lower.to_unicode() {
                if ch.is_ascii_alphanumeric() {
                    return ch.to_ascii_lowercase().to_string() == target;
                }
            }
            Key::from_name(&target)
                .map(|k| k.to_lower() == lower)
                .unwrap_or(false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gtk4::gdk::{Key, ModifierType};

    #[test]
    fn default_pick_shortcut() {
        assert_eq!(AppConfig::default().shortcuts.pick_color, "Ctrl+Shift+Alt+C");
        assert_eq!(AppConfig::default().shortcuts.screenshot, "Ctrl+Shift+P");
    }

    #[test]
    fn old_or_empty_config_falls_back_to_default_shortcut() {
        let cfg: AppConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(cfg.shortcuts.pick_color, "Ctrl+Shift+Alt+C");
        assert_eq!(cfg.shortcuts.screenshot, "Ctrl+Shift+P");
        let cfg: AppConfig = serde_json::from_str(r#"{"shortcuts":{}}"#).unwrap();
        assert_eq!(cfg.shortcuts.pick_color, "Ctrl+Shift+Alt+C");
        assert_eq!(cfg.shortcuts.screenshot, "Ctrl+Shift+P");
        let cfg: AppConfig = serde_json::from_str(r#"{"shortcuts":{"pick_color":"Ctrl+P"}}"#).unwrap();
        assert_eq!(cfg.shortcuts.pick_color, "Ctrl+P");
        assert_eq!(cfg.shortcuts.screenshot, "Ctrl+Shift+P");
        assert!(cfg.screenshot.imgur_client_id.is_empty());
    }

    #[test]
    fn editor_tool_defaults_disable_line_circle_invert() {
        let tools = AppConfig::default().editor_tools;
        assert!(tools.pencil && tools.marker && tools.arrow && tools.rectangle);
        assert!(tools.text && tools.blur && tools.crop);
        assert!(!tools.line && !tools.circle && !tools.invert);
        let cfg: AppConfig = serde_json::from_str("{}").unwrap();
        assert!(!cfg.editor_tools.line);
        assert!(cfg.editor_tools.pencil);
    }

    #[test]
    fn matches_default_shortcut_exactly() {
        let all = ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK | ModifierType::ALT_MASK;
        assert!(matches_shortcut("Ctrl+Shift+Alt+C", Key::c, all));
        assert!(matches_shortcut("Ctrl+Shift+Alt+C", Key::C, all));
        assert!(!matches_shortcut("Ctrl+Shift+Alt+C", Key::c, ModifierType::CONTROL_MASK));
        assert!(!matches_shortcut(
            "Ctrl+Shift+Alt+C",
            Key::v,
            all
        ));
        assert!(!matches_shortcut(
            "Ctrl+Shift+Alt+C",
            Key::c,
            all | ModifierType::SUPER_MASK
        ));
    }

    #[test]
    fn matches_other_keys() {
        assert!(matches_shortcut("Ctrl+Plus", Key::equal, ModifierType::CONTROL_MASK));
        assert!(matches_shortcut("Ctrl+0", Key::_0, ModifierType::CONTROL_MASK));
        assert!(matches_shortcut("Ctrl+Shift+Tab", Key::ISO_Left_Tab, ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK));
    }
}
