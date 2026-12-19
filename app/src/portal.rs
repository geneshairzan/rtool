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
use zbus::zvariant::{OwnedValue, Value};
use zbus::MatchRule;

use crate::color::Rgb;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const REQUEST_IFACE: &str = "org.freedesktop.portal.Request";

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

/// Blocks until the user picks a color or cancels. Never call on the GTK thread.
pub fn pick_color() -> Result<PickResult, PickError> {
    let conn = Connection::session().map_err(|e| PickError(format!("no session bus: {e}")))?;

    // Register the response listener *before* the request: the portal emits
    // `Response` on its own schedule and we correlate by handle_token.
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(REQUEST_IFACE)
        .map_err(|e| PickError(format!("bad match rule: {e}")))?
        .member("Response")
        .map_err(|e| PickError(format!("bad match rule: {e}")))?
        .build();
    let iter = MessageIterator::for_match_rule(rule, &conn, Some(8))
        .map_err(|e| PickError(format!("match rule failed: {e}")))?;

    let token = format!("toolbox{}-{}", std::process::id(), TOKEN.fetch_add(1, Ordering::Relaxed));

    let mut options = HashMap::new();
    options.insert("handle_token".to_string(), Value::from(token.clone()));

    conn.call_method(
        Some(PORTAL),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.Screenshot"),
        "PickColor",
        &(String::new(), options),
    )
    .map_err(|e| PickError(format!("PickColor call failed: {e}")))?;

    for msg in iter {
        let msg = msg.map_err(|e| PickError(format!("read response: {e}")))?;
        let (code, results): (u32, HashMap<String, OwnedValue>) = msg
            .body()
            .deserialize()
            .map_err(|e| PickError(format!("parse response: {e}")))?;

        if !matches_token(&results, &token) {
            continue;
        }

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

fn matches_token(results: &HashMap<String, OwnedValue>, token: &str) -> bool {
    results
        .get("handle_token")
        .and_then(|v| match &**v {
            Value::Str(s) => Some(s.as_str() == token),
            _ => None,
        })
        .unwrap_or(false)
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
