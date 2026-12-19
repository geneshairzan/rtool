//! Screen color picking via the XDG Desktop Portal.
//!
//! On Wayland only the compositor owns screen pixels, so the sanctioned way
//! to sample a color is `org.freedesktop.portal.Screenshot.PickColor`. It
//! shows a crosshair overlay and replies with an RGB triple in [0, 1].
//! Callers must run `pick_color` on a worker thread: it blocks until the
//! user picks, or cancels with Esc.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::MatchRule;

use crate::color::Rgb;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const REQUEST_IFACE: &str = "org.freedesktop.portal.Request";
const REQUEST_PATH_PREFIX: &str = "/org/freedesktop/portal/desktop/request";

#[derive(Debug)]
pub enum PickResult {
    Color(Rgb),
    Cancelled,
}

#[derive(Debug)]
pub struct PickError(String);

impl std::fmt::Display for PickError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

static TOKEN: AtomicU64 = AtomicU64::new(0);

/// Handle token; must be a valid D-Bus object path element (letters, digits,
/// underscore only — a hyphen is rejected by the portal as InvalidArgument).
fn next_token() -> String {
    format!("rtool{}_{}", std::process::id(), TOKEN.fetch_add(1, Ordering::Relaxed))
}

/// Blocks until the user picks a color or cancels. Never call on the GTK thread.
pub fn pick_color() -> Result<PickResult, PickError> {
    let conn = Connection::session().map_err(|e| PickError(format!("no session bus: {e}")))?;

    // Register the response listener *before* the request so no signal is
    // lost. Responses carry no handle_token: they are matched by the
    // Request object path returned from PickColor.
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(REQUEST_IFACE)
        .map_err(|e| PickError(format!("bad match rule: {e}")))?
        .member("Response")
        .map_err(|e| PickError(format!("bad match rule: {e}")))?
        .path_namespace(REQUEST_PATH_PREFIX)
        .map_err(|e| PickError(format!("bad match rule: {e}")))?
        .build();
    let iter = MessageIterator::for_match_rule(rule, &conn, Some(8))
        .map_err(|e| PickError(format!("match rule failed: {e}")))?;

    let token = next_token();

    let mut options = HashMap::new();
    options.insert("handle_token".to_string(), Value::from(token));

    let reply = conn
        .call_method(
            Some(PORTAL),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Screenshot"),
            "PickColor",
            &(String::new(), options),
        )
        .map_err(|e| PickError(format!("PickColor call failed: {e}")))?;
    let handle: OwnedObjectPath = reply
        .body()
        .deserialize()
        .map_err(|e| PickError(format!("parse PickColor handle: {e}")))?;
    let handle = handle.as_str().to_string();

    for msg in iter {
        let msg = msg.map_err(|e| PickError(format!("read response: {e}")))?;
        let header = msg.header();
        let Some(path) = header.path() else { continue };
        if path.as_str() != handle {
            continue;
        }
        let (code, results): (u32, HashMap<String, OwnedValue>) = msg
            .body()
            .deserialize()
            .map_err(|e| PickError(format!("parse response: {e}")))?;

        return match code {
            0 => color_from(&results)
                .map(PickResult::Color)
                .ok_or_else(|| PickError("portal returned no color".into())),
            1 => Ok(PickResult::Cancelled),
            other => Err(PickError(format!("portal error code {other}"))),
        };
    }

    Err(PickError("portal closed before responding".into()))
}

fn color_from(results: &HashMap<String, OwnedValue>) -> Option<Rgb> {
    let v = results.get("color")?;
    let Value::Structure(s) = &**v else { return None };
    let f = s.fields();
    let d = |i: usize| match f.get(i)? {
        Value::F64(x) => Some(*x),
        _ => None,
    };
    Some(Rgb::new(d(0)?, d(1)?, d(2)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_valid_object_path_element() {
        let t = next_token();
        assert!(!t.is_empty());
        assert!(t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "bad token: {t}");
    }
}
