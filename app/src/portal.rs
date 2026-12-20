//! Screen capture and color picking via the XDG Desktop Portal.
//!
//! On Wayland only the compositor owns screen pixels, so the sanctioned ways
//! to sample the screen are `org.freedesktop.portal.Screenshot.PickColor` and
//! `org.freedesktop.portal.Screenshot.Screenshot`. Callers must run these on
//! a worker thread: they block until the user responds or cancels with Esc.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::MatchRule;

use crate::color::Rgb;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const REQUEST_IFACE: &str = "org.freedesktop.portal.Request";
const REQUEST_PATH_PREFIX: &str = "/org/freedesktop/portal/desktop/request";
const MUTTER_SCREENCAST: &str = "org.gnome.Mutter.ScreenCast";
const SCREENCAST_SESSION: &str = "org.gnome.Mutter.ScreenCast.Session";

/// Monitor target for a flash-free Mutter ScreenCast capture.
#[derive(Clone, Debug, Default)]
pub struct CaptureTarget {
    pub connector: Option<String>,
    pub area: Option<(i32, i32, i32, i32)>,
}

#[derive(Debug)]
pub enum PickResult {
    Color(Rgb),
    Cancelled,
}

#[derive(Debug)]
pub struct PickError {
    message: String,
    code: Option<u32>,
}

impl PickError {
    pub fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), code: None }
    }

    fn portal(code: u32) -> Self {
        Self { message: format!("portal error code {code}"), code: Some(code) }
    }

    /// Portal response code 2 means "other error"; for Screenshot that is what
    /// GNOME returns when the screenshot permission hasn't been granted yet.
    pub fn is_other(&self) -> bool {
        self.code == Some(2)
    }
}

impl std::fmt::Display for PickError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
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
    let conn = Connection::session().map_err(|e| PickError::new(format!("no session bus: {e}")))?;

    // Register the response listener *before* the request so no signal is
    // lost. Responses carry no handle_token: they are matched by the
    // Request object path returned from the call.
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(REQUEST_IFACE)
        .map_err(|e| PickError::new(format!("bad match rule: {e}")))?
        .member("Response")
        .map_err(|e| PickError::new(format!("bad match rule: {e}")))?
        .path_namespace(REQUEST_PATH_PREFIX)
        .map_err(|e| PickError::new(format!("bad match rule: {e}")))?
        .build();
    let iter = MessageIterator::for_match_rule(rule, &conn, Some(8))
        .map_err(|e| PickError::new(format!("match rule failed: {e}")))?;

    let token = next_token();
    let mut options: HashMap<String, Value<'_>> = HashMap::new();
    options.insert("handle_token".to_string(), Value::from(token));
    for (k, v) in extra {
        options.insert(k.to_string(), Value::from(v));
    }

    let reply = conn
        .call_method(Some(PORTAL), PORTAL_PATH, Some(interface), method, &(String::new(), options))
        .map_err(|e| PickError::new(format!("{method} call failed: {e}")))?;
    let handle: OwnedObjectPath = reply
        .body()
        .deserialize()
        .map_err(|e| PickError::new(format!("parse {method} handle: {e}")))?;
    let handle = handle.as_str().to_string();

    for msg in iter {
        let msg = msg.map_err(|e| PickError::new(format!("read response: {e}")))?;
        let header = msg.header();
        let Some(path) = header.path() else { continue };
        if path.as_str() != handle {
            continue;
        }
        let (code, results): (u32, HashMap<String, OwnedValue>) = msg
            .body()
            .deserialize()
            .map_err(|e| PickError::new(format!("parse response: {e}")))?;
        return Ok((code, results));
    }

    Err(PickError::new("portal closed before responding"))
}

/// Blocks until the user picks a color or cancels. Never call on the GTK thread.
pub fn pick_color() -> Result<PickResult, PickError> {
    let (code, results) = portal_request("org.freedesktop.portal.Screenshot", "PickColor", Vec::new())?;
    match code {
        0 => color_from(&results)
            .map(PickResult::Color)
            .ok_or_else(|| PickError::new("portal returned no color")),
        1 => Ok(PickResult::Cancelled),
        other => Err(PickError::portal(other)),
    }
}

fn record_stream(conn: &Connection, session: &str, target: &CaptureTarget) -> Option<OwnedObjectPath> {
    let options = || {
        let mut opts: HashMap<String, Value<'static>> = HashMap::new();
        opts.insert("cursor-mode".to_string(), Value::U32(0));
        opts
    };
    if let Some((x, y, w, h)) = target.area {
        if let Ok(reply) = conn.call_method(
            Some(MUTTER_SCREENCAST),
            session,
            Some(SCREENCAST_SESSION),
            "RecordArea",
            &(x, y, w, h, options()),
        ) {
            if let Ok(path) = reply.body().deserialize::<OwnedObjectPath>() {
                return Some(path);
            }
        }
    }
    let connector = target.connector.as_deref()?;
    let reply = conn
        .call_method(
            Some(MUTTER_SCREENCAST),
            session,
            Some(SCREENCAST_SESSION),
            "RecordMonitor",
            &(connector, options()),
        )
        .ok()?;
    reply.body().deserialize().ok()
}

fn grab_gst_frame(node: u32) -> Option<PathBuf> {
    let path = std::env::temp_dir().join(format!(
        "rtool-cast-{}-{}.png",
        std::process::id(),
        TOKEN.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_file(&path);
    let path_arg = format!("path={node}");
    let location_arg = format!("location={}", path.display());
    let mut child = Command::new("gst-launch-1.0")
        .args([
            "-q",
            "pipewiresrc",
            &path_arg,
            "num-buffers=1",
            "!",
            "videoconvert",
            "!",
            "pngenc",
            "!",
            "filesink",
            &location_arg,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let finished = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status.success()),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let ok = finished.unwrap_or(false)
        && std::fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false);
    if ok {
        Some(path)
    } else {
        let _ = std::fs::remove_file(&path);
        None
    }
}

/// Grab one frame via Mutter's ScreenCast + PipeWire to avoid GNOME's
/// screenshot shutter flash/sound. Returns None when unavailable so callers
/// can fall back to the XDG portal.
fn screencast_capture(target: &CaptureTarget) -> Option<PathBuf> {
    let conn = Connection::session().ok()?;
    let reply = conn
        .call_method(
            Some(MUTTER_SCREENCAST),
            "/org/gnome/Mutter/ScreenCast",
            Some(MUTTER_SCREENCAST),
            "CreateSession",
            &(HashMap::<String, Value<'_>>::new(),),
        )
        .ok()?;
    let session: OwnedObjectPath = reply.body().deserialize().ok()?;
    let session_path = session.as_str().to_string();

    let result = (|| {
        let stream = record_stream(&conn, session_path.as_str(), target)?;
        let rule = MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.gnome.Mutter.ScreenCast.Stream").ok()?
            .member("PipeWireStreamAdded").ok()?
            .path(stream.as_str()).ok()?
            .build();
        let mut iter = MessageIterator::for_match_rule(rule, &conn, Some(4)).ok()?;
        let (tx, rx) = std::sync::mpsc::channel::<u32>();
        let waiter = std::thread::spawn(move || {
            if let Some(Ok(msg)) = iter.next() {
                if let Ok(node) = msg.body().deserialize::<u32>() {
                    let _ = tx.send(node);
                }
            }
        });
        let started = conn
            .call_method(
                Some(MUTTER_SCREENCAST),
                session_path.as_str(),
                Some(SCREENCAST_SESSION),
                "Start",
                &(),
            )
            .is_ok();
        let node = if started {
            rx.recv_timeout(Duration::from_secs(5)).ok()
        } else {
            None
        };
        if node.is_none() {
            let _ = conn.clone().close();
        }
        let _ = waiter.join();
        let node = node?;
        grab_gst_frame(node)
    })();

    let _ = conn.call_method(
        Some(MUTTER_SCREENCAST),
        session_path.as_str(),
        Some(SCREENCAST_SESSION),
        "Stop",
        &(),
    );
    result
}

/// Take a non-interactive full-screen screenshot and return the local path of
/// the PNG. On GNOME Wayland this uses Mutter ScreenCast first (no shutter
/// flash/sound); otherwise or on failure it falls back to the XDG portal.
/// Never call on the GTK thread.
pub fn capture_screenshot(target: &CaptureTarget) -> Result<Option<PathBuf>, PickError> {
    if let Some(path) = screencast_capture(target) {
        return Ok(Some(path));
    }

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
                .ok_or_else(|| PickError::new("portal returned no screenshot uri"))?;
            uri_to_path(&uri)
                .map(Some)
                .ok_or_else(|| PickError::new(format!("unsupported screenshot uri: {uri}")))
        }
        1 => Ok(None),
        other => Err(PickError::portal(other)),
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
    fn only_portal_code_2_is_other_error() {
        assert!(PickError::portal(2).is_other());
        assert!(!PickError::portal(1).is_other());
        assert!(!PickError::new("x").is_other());
    }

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
