//! Screen capture and color picking via the XDG Desktop Portal.
//!
//! On Wayland only the compositor owns screen pixels, so the sanctioned ways
//! to sample the screen are `org.freedesktop.portal.Screenshot.PickColor` and
//! `org.freedesktop.portal.Screenshot.Screenshot`. Callers must run these on
//! a worker thread: they block until the user responds or cancels with Esc.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::MatchRule;

use crate::color::Rgb;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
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

/// Call a portal request method and block until its Request.Response arrives.
/// Returns (response_code, results); code 0 = success, 1 = cancelled.
fn portal_request(
    interface: &'static str,
    method: &'static str,
    extra: Vec<(&'static str, OwnedValue)>,
) -> Result<(u32, HashMap<String, OwnedValue>), PickError> {
    let conn = Connection::session().map_err(|e| PickError(format!("no session bus: {e}")))?;

    // Register the response listener *before* the request so no signal is
    // lost. Responses carry no handle_token: they are matched by the
    // Request object path returned from the call.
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
    let mut options: HashMap<String, Value<'_>> = HashMap::new();
    options.insert("handle_token".to_string(), Value::from(token));
    for (k, v) in extra {
        options.insert(k.to_string(), Value::from(v));
    }

    let reply = conn
        .call_method(Some(PORTAL), PORTAL_PATH, Some(interface), method, &(String::new(), options))
        .map_err(|e| PickError(format!("{method} call failed: {e}")))?;
    let handle: OwnedObjectPath = reply
        .body()
        .deserialize()
        .map_err(|e| PickError(format!("parse {method} handle: {e}")))?;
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
        return Ok((code, results));
    }

    Err(PickError("portal closed before responding".into()))
}

/// Blocks until the user picks a color or cancels. Never call on the GTK thread.
pub fn pick_color() -> Result<PickResult, PickError> {
    let (code, results) = portal_request("org.freedesktop.portal.Screenshot", "PickColor", Vec::new())?;
    match code {
        0 => color_from(&results)
            .map(PickResult::Color)
            .ok_or_else(|| PickError("portal returned no color".into())),
        1 => Ok(PickResult::Cancelled),
        other => Err(PickError(format!("portal error code {other}"))),
    }
}

/// Take a non-interactive full-screen screenshot through the portal and
/// return the local path of the PNG it wrote (None if cancelled/denied).
/// Area selection is done by rtool's own fullscreen overlay — GNOME's portal
/// interactive selector currently fails with "InteractiveScreenshot didn't
/// return a file" (portal error code 2) on this machine. Never call on the
/// GTK thread.
pub fn capture_screenshot() -> Result<Option<PathBuf>, PickError> {
    let (code, results) = portal_request(
        "org.freedesktop.portal.Screenshot",
        "Screenshot",
        vec![("interactive", OwnedValue::from(false))],
    )?;
    match code {
        0 => {
            let uri = results
                .get("uri")
                .and_then(|v| match &**v {
                    Value::Str(s) => Some(s.to_string()),
                    _ => None,
                })
                .ok_or_else(|| PickError("portal returned no screenshot uri".into()))?;
            uri_to_path(&uri)
                .map(Some)
                .ok_or_else(|| PickError(format!("unsupported screenshot uri: {uri}")))
        }
        1 => Ok(None),
        other => Err(PickError(format!("portal error code {other}"))),
    }
}

fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost/").map(|r| format!("/{r}")).unwrap_or_else(|| rest.to_string());
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = percent_decode(&rest)?;
    String::from_utf8(bytes).ok().map(PathBuf::from)
}

fn percent_decode(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hi = (*b.get(i + 1)? as char).to_digit(16)?;
            let lo = (*b.get(i + 2)? as char).to_digit(16)?;
            out.push((hi * 16 + lo) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    Some(out)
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

    #[test]
    fn file_uri_decodes_to_path() {
        assert_eq!(
            uri_to_path("file:///home/u/Pictures/Screenshot%20from%202026.png"),
            Some(PathBuf::from("/home/u/Pictures/Screenshot from 2026.png"))
        );
        assert_eq!(
            uri_to_path("file://localhost/tmp/a%2Bb.png"),
            Some(PathBuf::from("/tmp/a+b.png"))
        );
        assert_eq!(uri_to_path("https://example.com/a.png"), None);
        assert_eq!(uri_to_path("file://relative.png"), None);
    }
}
