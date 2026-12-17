//! Whether a touch reaches an element, from the app's own hit test (`screen.hit`). `tap` checks before it touches and
//! looks for a change after; `check tappable` reports every control on screen without touching anything.
use crate::args::Args;
use crate::device::touch;
use crate::live::{open, require_session, snapshot_live, snapshot_messages};
use crate::model::{element_key, element_state, from_lines, missing_element, rect, Frame};
use crate::py::{self, f, truthy};
use crate::state::{failure, Result};
use crate::{fail, say};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long `tap` waits for an element to stop moving, become enabled or come out from under a cover.
const TAP_WAIT_MS: u64 = 2000;
/// How long `toggle` waits for the app to report the new state after the touch.
const TOGGLE_WAIT_MS: u64 = 2000;
/// How long `toggle` holds its touch before it lifts.
const TOGGLE_HOLD_MS: u64 = 250;
/// How long `tap` looks for a change on screen after the touch.
const CHANGE_WAIT_MS: u64 = 1000;
const POLL_MS: u64 = 50;
/// `by` of an `outside` hit whose point is past the window's edge, as the Android library writes it.
const OUTSIDE_THE_WINDOW: &str = "the window";
/// After the first change, the screen is settled when this many polls in a row bring nothing new.
const QUIET_POLLS: u32 = 3;
/// The longest `tap` waits for the screen to settle.
const SETTLE_WAIT_MS: u64 = 3000;
const BUSY_SAMPLE_MS: u64 = 100;
/// Two frames closer than this (in the platform's unit) are the same place: the element is not moving.
const STILL: f64 = 0.5;
/// One finger move per display frame while scrolling, so the app sees the speed of a real finger.
const SCROLL_FRAME_MS: u64 = 16;
/// Below this alpha an element is not drawn for a person (as `wait` reads it).
const VISIBLE_ALPHA: f64 = 0.05;

pub fn tap(args: &mut Args) -> Result<i32> {
    if crate::runner::device_mode(args) {
        return crate::runner::gesture(args);
    }
    let session = require_session()?;
    let key = args.id.clone().unwrap_or_default();
    if let Some(at) = point(&key) {
        return tap_point(&session, at);
    }
    let started = Instant::now();
    let before = snapshot_live(&session)?;
    let Some(element) = before.frames.last().unwrap().named(&key).cloned() else {
        return Err(missing_element(before.frames.last().unwrap(), &key, "ddp tree -i"));
    };
    let mut control = open(&session)?;
    if args.force {
        let [x, y, w, h] = rect(&element["frame"]);
        touch(&mut control, (x + w / 2.0, y + h / 2.0))?;
        control.close();
        say!("tapped {key} at ({:.0}, {:.0})", x + w / 2.0, y + h / 2.0);
        return Ok(0);
    }
    let window = window_size(&before.header);
    let (hit, moving) = wait_until_tappable(&mut control, &format!("tap {key}"), &key, &element, window)?;
    let (x, y) = (f(&hit["point"][0]), f(&hit["point"][1]));
    // Two frames a little apart, so a clock that ticks every frame shows as busy.
    std::thread::sleep(Duration::from_millis(BUSY_SAMPLE_MS).saturating_sub(started.elapsed()));
    let settled = frame_now(&session)?;
    // What changes with no touch at all (a clock, a spinner) says nothing about the tap.
    let busy = changed_keys(before.frames.last().unwrap(), &settled);
    touch(&mut control, (x, y))?;
    control.close();
    let (changed, after, still_changing) = wait_for_change(&session, &settled, &busy)?;
    let mut notes = Vec::new();
    if !text(&hit, "reason").is_empty() {
        notes.push(format!("its center is {}", detail(&hit)));
    }
    if moving {
        notes.push("it was still moving".to_string());
    }
    let (outcome, new) = outcome(&settled, &after, &changed, still_changing)?;
    let shown = json!({"appeared": appeared(&session, &settled, &after, &busy)?});
    note(
        &py::str(&session["platform"]),
        vec![(key.clone(), (x, y), Some(seen(&element)))],
        settled.elements(),
        &new,
        shown,
    );
    let notes = if notes.is_empty() { String::new() } else { format!(" ({})", notes.join(", ")) };
    say!("tapped {key} at ({x:.0}, {y:.0}){notes}; {outcome}");
    Ok(0)
}

/// Live: turn a switch, checkbox or radio on or off with one real touch, then read the state back from the app. The
/// control is the element itself, or the one element inside it with a state (a settings row and its switch; the idea
/// comes from mobai-e2e's controlOf). An element the app gives no on or off is refused: a touch alone proves nothing.
pub fn toggle(args: &mut Args) -> Result<i32> {
    let session = require_session()?;
    let key = args.id.clone().unwrap_or_default();
    let wanted = match args.value.as_deref() {
        Some("on") => true,
        Some("off") => false,
        _ => fail!("toggle needs on or off after the element", "bad_value", format!("ddp toggle {key} on")),
    };
    let before = snapshot_live(&session)?;
    let frame = before.frames.last().unwrap();
    let Some(element) = frame.named(&key).cloned() else {
        return Err(missing_element(frame, &key, "ddp tree -i"));
    };
    let control = checked_control(frame, &element, &key, before.tolerance)?;
    let control_key = element_key(&control);
    let shown = if control_key == element_key(&element) { key.clone() } else { format!("{key} ({control_key})") };
    let Some(now) = control["checked"].as_bool() else {
        fail!(
            format!(
                "{shown} is {}: neither on nor off, so ddp cannot say what one touch does",
                py::str(&control["checked"])
            ),
            "mixed_state",
            format!("ddp tap {key}, then ddp tree --id {control_key}")
        );
    };
    // In a walk this is a step whether or not a touch was needed: a replay may find it the other way.
    let walked = |at: (f64, f64)| {
        let place = (key.clone(), at, Some(seen(&element)));
        note(
            &py::str(&session["platform"]),
            vec![place],
            before.frames.last().unwrap().elements(),
            &[],
            json!({"to": on_off(wanted)}),
        );
    };
    if now == wanted {
        let [x, y, w, h] = rect(&element["frame"]);
        walked((x + w / 2.0, y + h / 2.0));
        say!("{shown} is already {}", on_off(wanted));
        return Ok(0);
    }
    if !wanted && control["role"] == "radio" {
        fail!(
            format!("{shown} is a radio: it turns off when another one of its group turns on"),
            "radio_off",
            "ddp toggle <another radio> on"
        );
    }
    let mut link = open(&session)?;
    let again = format!("toggle {control_key} {}", on_off(wanted));
    let (hit, _) = wait_until_tappable(&mut link, &again, &control_key, &control, window_size(&before.header))?;
    let at = (f(&hit["point"][0]), f(&hit["point"][1]));
    // A switch on the iOS 27 simulator ignores a touch that lifts at once (12-11, sample); a held one turns it. Under
    // Android's long-press time, so there it is still a tap.
    link.call("input.touch", json!({"phase": "down", "x": at.0, "y": at.1}))?;
    std::thread::sleep(Duration::from_millis(TOGGLE_HOLD_MS));
    link.call("input.touch", json!({"phase": "up", "x": at.0, "y": at.1}))?;
    link.close();
    let deadline = Instant::now() + Duration::from_millis(TOGGLE_WAIT_MS);
    loop {
        let reported = frame_now(&session)?.element(&control_key).map(|e| e["checked"].clone());
        if reported.as_ref().and_then(Value::as_bool) == Some(wanted) {
            walked(at);
            say!(
                "turned {shown} {} at ({:.0}, {:.0}); the app reports it {}",
                on_off(wanted),
                at.0,
                at.1,
                on_off(wanted)
            );
            return Ok(0);
        }
        if Instant::now() >= deadline {
            let still = match reported {
                // A row that leaves its list when ticked: the app may well have taken the touch.
                None => fail!(
                    format!(
                        "tapped {shown} at ({:.0}, {:.0}) and it left the screen, so whether it is {} is unknown",
                        at.0,
                        at.1,
                        on_off(wanted)
                    ),
                    "state_unknown",
                    "ddp tree -i"
                ),
                Some(Value::Bool(state)) => format!("the app still reports it {}", on_off(state)),
                Some(other) => format!("the app reports it {}", py::str(&other)),
            };
            fail!(
                format!("tapped {shown} at ({:.0}, {:.0}), {still} after {TOGGLE_WAIT_MS}ms", at.0, at.1),
                "not_toggled",
                format!("ddp tree --id {control_key}, or ddp check tappable")
            );
        }
        std::thread::sleep(Duration::from_millis(POLL_MS));
    }
}

fn on_off(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

/// The element `toggle` touches: the one asked for when the app gives it a state, else the only element inside it
/// that has one. Several inside, or none, is refused with what is there.
fn checked_control(frame: &Frame, element: &Value, key: &str, tolerance: f64) -> Result<Value> {
    if element.get("checked").is_some_and(|state| !state.is_null()) {
        return Ok(element.clone());
    }
    let parents = crate::queries::parents(frame, tolerance);
    let outer = element_key(element);
    let inside_outer = |mut inner: String| {
        while let Some(Some(parent)) = parents.get(&inner) {
            if *parent == outer {
                return true;
            }
            inner = parent.clone();
        }
        false
    };
    let inside: Vec<&Value> = frame
        .elements()
        .iter()
        .filter(|e| e.get("checked").is_some_and(|state| !state.is_null()) && inside_outer(element_key(e)))
        .collect();
    match inside.as_slice() {
        [one] => Ok((*one).clone()),
        [] => fail!(
            format!("{key} has no on or off the app reports, nor anything inside it that has one"),
            "no_checked_state",
            format!("ddp tree --within {key}; ddp tap {key} touches it without the check")
        ),
        many => fail!(
            format!(
                "{key} holds {} controls with an on or off: {}",
                many.len(),
                many.iter().map(|e| element_key(e)).collect::<Vec<_>>().join(", ")
            ),
            "ambiguous_control",
            "ddp toggle <one of them> on"
        ),
    }
}

/// Live: every control on screen, checked with the app's hit test. Nothing is touched.
pub fn check_tappable(args: &Args) -> Result<usize> {
    let session = require_session()?;
    let mut control = open(&session)?;
    let hits = control.call("screen.hit", json!({}))?;
    let window = window_size(&control.call("app.info", json!({}))?);
    let hooks = crate::inspect::troubled_hooks(&mut control);
    control.close();
    crate::inspect::say_hooks(&hooks);
    let mut hits = hits["elements"].as_array().cloned().unwrap_or_default();
    // Scrolled or panned out of the window is where content waits, not a control a touch misses.
    hits.retain(|hit| !window.is_some_and(|window| off_window(rect(&hit["frame"]), window)));
    let mut problems = 0;
    for hit in &hits {
        let key = element_key(hit);
        let line = match (text(hit, "reason"), hit["points"].as_u64().unwrap_or(0)) {
            ("", _) => continue,
            ("disabled", _) => format!("DISABLED {key}"),
            (reason, 0) => format!("{} {key}: {}, no point of it takes a touch", reason.to_uppercase(), detail(hit)),
            (_, points) => format!(
                "PARTLY {key}: its center is {}; {points}/9 points take a touch, ddp tap uses ({}, {})",
                detail(hit),
                py::str(&hit["point"][0]),
                py::str(&hit["point"][1])
            ),
        };
        problems += 1;
        say!("{line}");
    }
    if !args.shared {
        say!("{} of {} controls take a touch at their center", hits.len() - problems, hits.len());
    }
    Ok(problems)
}

/// Controls a touch does not reach now, keyed like the tree, with why. For `explore`, which skips them.
pub fn unreachable(session: &Value) -> Result<Vec<(String, String)>> {
    let mut control = open(session)?;
    let hits = control.call("screen.hit", json!({}))?;
    control.close();
    Ok(hits["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|hit| hit["reason"] == "disabled" || hit["points"].as_u64() == Some(0))
        .map(|hit| (element_key(hit), detail(hit)))
        .collect())
}

/// Why a touch misses, for a person: "covered by TapGesture", "outside its parent (UIView bounds)".
fn detail(hit: &Value) -> String {
    let by = text(hit, "by");
    match text(hit, "reason") {
        "disabled" => "disabled".into(),
        "covered" => format!("covered by {}", if by.is_empty() { "another view" } else { by }),
        "outside" if by == OUTSIDE_THE_WINDOW => "outside the window".into(),
        "outside" => format!("outside its parent ({by})"),
        "intercepted" => format!("taken first by a parent's {by}"),
        _ if by.is_empty() => "taking no touch".into(),
        _ => format!("taking no touch ({by})"),
    }
}

/// The window's size in the frames' unit, from `app.info` or a take's header. None when the library gave none.
fn window_size(info: &Value) -> Option<(f64, f64)> {
    let size = info["screen"].as_array()?;
    Some((size.first()?.as_f64()?, size.get(1)?.as_f64()?))
}

/// No part of the frame is inside the window: none of it is drawn and no finger gets there.
fn off_window([x, y, w, h]: [f64; 4], (width, height): (f64, f64)) -> bool {
    x + w <= 0.0 || y + h <= 0.0 || x >= width || y >= height
}

/// The swipe that moves the content toward the window from the side the frame left it on.
fn swipe_toward([x, y, w, h]: [f64; 4], (width, height): (f64, f64)) -> String {
    let (near, far) = (0.3, 0.7);
    let (from, to) = if y + h <= 0.0 {
        ((width / 2.0, height * near), (width / 2.0, height * far))
    } else if y >= height {
        ((width / 2.0, height * far), (width / 2.0, height * near))
    } else if x + w <= 0.0 {
        ((width * near, height / 2.0), (width * far, height / 2.0))
    } else {
        ((width * far, height / 2.0), (width * near, height / 2.0))
    };
    format!("ddp swipe {:.0},{:.0} {:.0},{:.0}", from.0, from.1, to.0, to.1)
}

/// Asks the app until the element holds still, is enabled and has a point a touch reaches, or the wait is over.
/// Returns the hit and whether the element was still moving when the wait ran out. `window` is the window's size:
/// an element with no part inside it is refused, whatever the app's hit test says of points past the edge (the
/// Android library up to 0.5.0 took a panned window's content above the screen as reachable). `again` is the command
/// to offer once the element takes a touch.
fn wait_until_tappable(
    control: &mut crate::control::Control,
    again: &str,
    key: &str,
    element: &Value,
    window: Option<(f64, f64)>,
) -> Result<(Value, bool)> {
    let name = py::str(element.get("id").filter(|v| truthy(Some(*v))).unwrap_or(&element["label"]));
    let deadline = Instant::now() + Duration::from_millis(TAP_WAIT_MS);
    let mut last = rect(&element["frame"]);
    loop {
        let answer = control.call("screen.hit", json!({"id": name}))?;
        // Elements can share a name; the one nearest to where the element was is the one asked for.
        let Some(hit) = answer["elements"]
            .as_array()
            .and_then(|hits| py::min_first(hits.iter(), |h| distance(rect(&h["frame"]), last)).cloned())
        else {
            fail!(format!("no element '{key}' on screen"), "unknown_element", "ddp tree -i");
        };
        let now = rect(&hit["frame"]);
        let moving = distance(now, last) > STILL;
        last = now;
        let off_screen = window.filter(|window| off_window(now, *window));
        let reachable = hit["reason"] != "disabled" && truthy(hit.get("point")) && off_screen.is_none();
        if reachable && !moving {
            return Ok((hit, false));
        }
        if Instant::now() >= deadline {
            if reachable {
                return Ok((hit, true));
            }
            if let Some(window) = off_screen {
                let [x, y, w, h] = now;
                return Err(failure(
                    format!("{key} is off screen at [{x:.0},{y:.0} {w:.0}x{h:.0}]: bring it into view first"),
                    "off_screen",
                    Some(&format!("{}, then ddp {again}", swipe_toward(now, window))),
                ));
            }
            let reason = text(&hit, "reason");
            let next = match reason {
                // Only an accessibility action takes it (a Compose `semantics { onClick }`, a SwiftUI `allowsHitTesting(false)`):
                // pressed without a touch.
                "" | "untouchable" => format!("ddp activate {key}, or ddp check tappable"),
                // toggle reads the state back, so it has no --force: a forced touch is tap's.
                _ if again.starts_with("toggle ") => {
                    format!("ddp check tappable, or ddp tap {key} --force to touch it anyway")
                }
                _ => format!("ddp check tappable, or ddp {again} --force to touch it anyway"),
            };
            let message = if reason == "disabled" {
                format!("{key} is disabled")
            } else {
                format!("{key} is {}: no point of it takes a touch", detail(&hit))
            };
            return Err(failure(message, if reason.is_empty() { "untouchable" } else { reason }, Some(&next)));
        }
        std::thread::sleep(Duration::from_millis(POLL_MS));
    }
}

/// A text field of the hit, empty when the app left it out.
fn text<'a>(hit: &'a Value, field: &str) -> &'a str {
    hit.get(field).and_then(Value::as_str).unwrap_or("")
}

fn distance(a: [f64; 4], b: [f64; 4]) -> f64 {
    a.iter().zip(b).map(|(p, q)| (p - q).abs()).fold(0.0, f64::max)
}

/// One frame of what is on screen, kept in memory: polling must not replace the last take on disk.
pub fn frame_now(session: &Value) -> Result<Frame> {
    let recording = from_lines(snapshot_messages(session)?, PathBuf::from("live"))?;
    Ok(recording.frames.into_iter().last().unwrap())
}

/// Elements that appeared, went away or changed state between two frames.
fn changed_keys(a: &Frame, b: &Frame) -> BTreeSet<String> {
    let keys: BTreeSet<String> = a.keys().into_iter().chain(b.keys()).collect();
    let state = |frame: &Frame, key: &str| element_state(frame, key).map(|s| py::dumps_sorted(&s));
    // "?" is an element with no name (the keyboard's keys): nothing an agent can act on.
    keys.into_iter().filter(|key| key != "?" && state(a, key) != state(b, key)).collect()
}

/// Polls until the screen settles: the first change other than the busy elements within 1 s, then until three polls
/// in a row bring nothing new, at most 3 s. The changed keys against `settled`, the last frame, whether it was still
/// changing when the wait ran out.
fn wait_for_change(session: &Value, settled: &Frame, busy: &BTreeSet<String>) -> Result<(Vec<String>, Frame, bool)> {
    let started = Instant::now();
    let mut last: Option<Frame> = None;
    let mut quiet = 0;
    loop {
        std::thread::sleep(Duration::from_millis(POLL_MS));
        let now = frame_now(session)?;
        let changed_since = |frame: &Frame| changed_keys(frame, &now).difference(busy).count() > 0;
        match &last {
            None if !changed_since(settled) => {
                if started.elapsed() >= Duration::from_millis(CHANGE_WAIT_MS) {
                    return Ok((Vec::new(), now, false));
                }
            }
            Some(previous) if !changed_since(previous) => {
                quiet += 1;
                if quiet >= QUIET_POLLS {
                    let changed = changed_keys(settled, &now).difference(busy).cloned().collect();
                    return Ok((changed, now, false));
                }
            }
            _ => {
                quiet = 0;
                if started.elapsed() >= Duration::from_millis(SETTLE_WAIT_MS) {
                    let changed = changed_keys(settled, &now).difference(busy).cloned().collect();
                    return Ok((changed, now, true));
                }
                last = Some(now);
            }
        }
    }
}

/// The change as the agent reads it: changed, new and gone elements, each with the `@eN` to act on next.
fn outcome(settled: &Frame, after: &Frame, changed: &[String], still_changing: bool) -> Result<(String, Vec<String>)> {
    if changed.is_empty() {
        return Ok((format!("nothing changed within {CHANGE_WAIT_MS}ms; look again before a second tap"), Vec::new()));
    }
    let refs = crate::runner::refs_for(changed)?;
    let (was, is) = (settled.keys(), after.keys());
    let named = |key: &String| refs.get(key).map(|r| format!("{r} {key}")).unwrap_or_else(|| key.clone());
    // A text known by its label that says something else now, at the same place: `@e3 "A" -> "B"`, one change.
    let text_at = |frame: &Frame, key: &String| {
        frame.named(key).filter(|e| e["id"].is_null() && e["label"] == key.as_str()).map(|e| rect(&e["frame"]))
    };
    let mut relabeled: Vec<(String, String)> = Vec::new();
    for new_key in changed.iter().filter(|k| !was.contains(k)) {
        let Some(place) = text_at(after, new_key) else { continue };
        let old_key = changed.iter().find(|k| {
            !is.contains(k)
                && !relabeled.iter().any(|(old, _)| old == *k)
                && text_at(settled, k).is_some_and(|old| old[..2] == place[..2])
        });
        if let Some(old_key) = old_key {
            relabeled.push((old_key.clone(), new_key.clone()));
        }
    }
    let paired = |key: &String| relabeled.iter().any(|(old, new)| old == key || new == key);
    let quoted = |key: &String| py::dumps(&json!(key));
    let mut changed_text: Vec<String> = relabeled
        .iter()
        .map(|(old, new)| match refs.get(new) {
            Some(r) => format!("{r} {} -> {}", quoted(old), quoted(new)),
            None => format!("{} -> {}", quoted(old), quoted(new)),
        })
        .collect();
    // A switch's new state is the change a person sees, said the way `tree` marks it.
    let state_of =
        |frame: &Frame, key: &String| frame.element(key).map(|e| e["checked"].clone()).unwrap_or(Value::Null);
    changed_text.extend(changed.iter().filter(|k| was.contains(k) && is.contains(k)).map(|key| {
        match (state_of(settled, key), state_of(after, key)) {
            (before, now) if before != now && !now.is_null() => {
                format!("{}{}", named(key), crate::queries::checked_mark(&now))
            }
            _ => named(key),
        }
    }));
    let new = changed.iter().filter(|k| !was.contains(k)).cloned().collect();
    let changed: Vec<String> = changed.iter().filter(|k| !paired(k)).cloned().collect();
    let changed = &changed[..];
    let group = |label: &str, keep: &dyn Fn(&String) -> bool| {
        let keys: Vec<&String> = changed.iter().filter(|k| keep(k)).collect();
        (!keys.is_empty()).then(|| {
            let mut shown: Vec<String> = keys.iter().take(5).map(|k| named(k)).collect();
            if keys.len() > 5 {
                shown.push(format!("+{}", keys.len() - 5));
            }
            format!("{label}: {}", shown.join(", "))
        })
    };
    let listed = |label: &str, items: Vec<String>| {
        (!items.is_empty()).then(|| {
            let mut shown: Vec<String> = items.iter().take(5).cloned().collect();
            if items.len() > 5 {
                shown.push(format!("+{}", items.len() - 5));
            }
            format!("{label}: {}", shown.join(", "))
        })
    };
    let mut parts: Vec<String> =
        [listed("changed", changed_text), group("new", &|k| !was.contains(k)), group("gone", &|k| !is.contains(k))]
            .into_iter()
            .flatten()
            .collect();
    if still_changing {
        parts.push("still changing".into());
    }
    Ok((parts.join("; "), new))
}

/// What a walk keeps of an element: enough to find it again on another run.
pub fn seen(element: &Value) -> Value {
    json!({"key": element_key(element), "id": element.get("id"), "label": element.get("label"), "frame": element["frame"]})
}

/// The smallest element under a point: what a finger there lands on.
fn under(frame: &Frame, (x, y): (f64, f64)) -> Option<Value> {
    let area = |e: &Value| {
        let [_, _, w, h] = rect(&e["frame"]);
        w * h
    };
    frame
        .elements()
        .iter()
        .filter(|e| {
            let [ex, ey, w, h] = rect(&e["frame"]);
            x >= ex && x <= ex + w && y >= ey && y <= ey + h
        })
        .min_by(|a, b| area(a).total_cmp(&area(b)))
        .map(seen)
}

/// A walk step with the library: the places as given with what was there, and the keys that changed.
/// Labels on screen after the action that were not before it, whatever element holds them (see walk parity).
/// During a replay, labels must still be there one more look later (see `runner::confirmed`).
fn appeared(session: &Value, settled: &Frame, after: &Frame, busy: &BTreeSet<String>) -> Result<Vec<String>> {
    let labels = |frame: &Frame| -> Vec<String> {
        frame
            .elements()
            .iter()
            .filter(|e| !busy.contains(&element_key(e)))
            .filter_map(|e| e["label"].as_str().filter(|l| !l.is_empty()).map(String::from))
            .collect()
    };
    let was = labels(settled);
    let appeared: Vec<String> = labels(after).into_iter().filter(|l| !was.contains(l)).collect();
    if !crate::walk::replaying() || appeared.is_empty() {
        return Ok(appeared);
    }
    std::thread::sleep(crate::runner::CONFIRM_LOOK);
    let later = labels(&frame_now(session)?);
    Ok(appeared.into_iter().filter(|l| later.contains(l)).collect())
}

/// `elements`: the screen the places were found on.
pub fn note(
    platform: &str,
    places: Vec<(String, (f64, f64), Option<Value>)>,
    elements: &[Value],
    new: &[String],
    given: Value,
) {
    let mut note = json!({
        "mode": "sdk",
        "platform": platform,
        "places": places.into_iter().map(|(given, at, seen)| crate::walk::place_note(&given, at, seen, elements)).collect::<Vec<_>>(),
        "new": new,
    });
    if let (Some(note), Some(given)) = (note.as_object_mut(), given.as_object()) {
        note.extend(given.clone());
    }
    crate::walk::note(note);
}

/// A point has no element to ask the hit test about: touch it, then say what changed.
fn tap_point(session: &Value, at: (f64, f64)) -> Result<i32> {
    let before = frame_now(session)?;
    std::thread::sleep(Duration::from_millis(BUSY_SAMPLE_MS));
    let settled = frame_now(session)?;
    let busy = changed_keys(&before, &settled);
    let mut control = open(session)?;
    touch(&mut control, at)?;
    control.close();
    let (changed, after, still_changing) = wait_for_change(session, &settled, &busy)?;
    let (outcome, new) = outcome(&settled, &after, &changed, still_changing)?;
    note(
        &py::str(&session["platform"]),
        vec![(format!("{},{}", at.0, at.1), at, under(&settled, at))],
        settled.elements(),
        &new,
        json!({"appeared": appeared(session, &settled, &after, &busy)?}),
    );
    say!("tapped ({:.0}, {:.0}); {outcome}", at.0, at.1);
    Ok(0)
}

/// Moves in a swipe or a drag, spread over its time: enough for a gesture recognizer to see a velocity.
const GESTURE_STEPS: u32 = 12;
/// A drag holds still this long first, so the app sees a long press that picks the item up.
pub const DRAG_HOLD_MS: u64 = 500;
/// The pause between the two taps of a double tap, under both platforms' double-tap timeout (300 ms).
pub const DOUBLE_TAP_GAP_MS: u64 = 100;

/// A leg of a finger's path: where it starts, where it ends, its ms.
pub type Leg = ((f64, f64), (f64, f64), f64);

/// The legs of a finger's path through `points`, each with its share of `ms` by its length, so the finger keeps one
/// speed through every leg. A path with no length shares the time evenly.
pub fn legs(points: &[(f64, f64)], ms: f64) -> Vec<Leg> {
    let pairs: Vec<_> = points.windows(2).map(|pair| (pair[0], pair[1])).collect();
    let length = |(a, b): &((f64, f64), (f64, f64))| (b.0 - a.0).hypot(b.1 - a.1);
    let total: f64 = pairs.iter().map(length).sum();
    pairs
        .iter()
        .map(|pair| {
            let share = if total > 0.0 { length(pair) / total } else { 1.0 / pairs.len() as f64 };
            (pair.0, pair.1, ms * share)
        })
        .collect()
}

/// The gap between a pinch's two fingers at its start and at its end, across a box whose smaller side is `side`: a
/// spread (`scale` over 1) starts close and ends at most 90% of the side apart; a pinch starts 80% apart.
pub fn pinch_gaps(side: f64, scale: f64) -> (f64, f64) {
    let start = if scale >= 1.0 { (side * 0.2).min(side * 0.9 / scale) } else { side * 0.8 };
    (start, start * scale)
}

/// `--scale` for `pinch`: how far the fingers end apart against how they started, 0.1 to 10 and not 1.
pub fn pinch_scale(text: Option<&str>) -> Result<f64> {
    let scale = text.and_then(|text| text.trim_end_matches('x').parse::<f64>().ok());
    match scale {
        Some(scale) if (0.1..=10.0).contains(&scale) && scale != 1.0 => Ok(scale),
        _ => fail!(
            format!("pinch needs --scale between 0.1 and 10, not 1 (got {})", text.unwrap_or("none")),
            "bad_value",
            "ddp pinch map --scale 2 (spread, zoom in) or --scale 0.5 (pinch, zoom out)"
        ),
    }
}

/// `--through` places, refs resolved; only `swipe` and `drag` take them.
pub fn through_places(args: &Args) -> Result<Vec<String>> {
    args.through.iter().map(|text| crate::queries::resolve_ref(text)).collect()
}

/// `swipe`, `drag`, `double-tap`, `long-press`: one finger on `input.touch`, the real finger the libraries give, then
/// what changed. A place is an element (its center) or `x,y` in the frames' unit (pt on iOS, px on Android).
pub fn gesture(args: &mut Args) -> Result<i32> {
    if crate::runner::device_mode(args) {
        return crate::runner::gesture(args);
    }
    let session = require_session()?;
    let gesture = args.command.clone();
    let from_text = args.id.clone().unwrap_or_default();
    let before = snapshot_live(&session)?;
    let frame = before.frames.last().unwrap();
    let from = place(frame, &from_text)?;
    let to = match (&gesture[..], &args.value) {
        ("swipe" | "drag", Some(text)) => Some(place(frame, &crate::queries::resolve_ref(text)?)?),
        ("swipe" | "drag", None) => {
            fail!(format!("{gesture} needs where to: FROM TO"), "missing_option", format!("ddp {gesture} list 0,400"))
        }
        _ => None,
    };
    let default_ms = match &gesture[..] {
        "swipe" => 300.0,
        "drag" => 600.0,
        _ => 800.0,
    };
    let ms = args.duration.as_deref().map(crate::state::parse_ms).transpose()?.unwrap_or(default_ms);
    let through_texts = through_places(args)?;
    let through = through_texts.iter().map(|text| place(frame, text)).collect::<Result<Vec<_>>>()?;
    let started = Instant::now();
    let mut control = open(&session)?;
    // A press on an element waits, like tap, until the app's hit test says a touch reaches it, and goes where it does.
    let from = match (&gesture[..], frame.named(&from_text)) {
        ("double-tap" | "long-press", Some(element)) if !args.force => {
            let (hit, _) = wait_until_tappable(
                &mut control,
                &format!("{gesture} {from_text}"),
                &from_text,
                element,
                window_size(&before.header),
            )?;
            (f(&hit["point"][0]), f(&hit["point"][1]))
        }
        _ => from,
    };
    // Two frames a little apart, so a clock that ticks every frame shows as busy.
    std::thread::sleep(Duration::from_millis(BUSY_SAMPLE_MS).saturating_sub(started.elapsed()));
    let settled = frame_now(&session)?;
    let busy = changed_keys(frame, &settled);
    let mut finger = |phase: &str, (x, y): (f64, f64)| {
        control.call("input.touch", json!({"phase": phase, "x": x, "y": y})).map(|_| ())
    };
    let pause = |ms: f64| std::thread::sleep(Duration::from_millis(ms.max(0.0) as u64));
    match (&gesture[..], to) {
        ("double-tap", _) => {
            for second in [false, true] {
                if second {
                    pause(DOUBLE_TAP_GAP_MS as f64);
                }
                finger("down", from)?;
                finger("up", from)?;
            }
        }
        ("long-press", _) => {
            finger("down", from)?;
            pause(ms);
            finger("up", from)?;
        }
        (_, Some(to)) => {
            finger("down", from)?;
            if gesture == "drag" {
                pause(DRAG_HOLD_MS as f64);
            }
            let path: Vec<_> = [from].into_iter().chain(through.iter().copied()).chain([to]).collect();
            for (start, end, leg_ms) in legs(&path, ms) {
                for step in 1..=GESTURE_STEPS {
                    pause(leg_ms / GESTURE_STEPS as f64);
                    let share = step as f64 / GESTURE_STEPS as f64;
                    finger("move", (start.0 + (end.0 - start.0) * share, start.1 + (end.1 - start.1) * share))?;
                }
            }
            finger("up", to)?;
        }
        _ => unreachable!("swipe and drag have a place to go"),
    }
    control.close();
    let (changed, after, still_changing) = wait_for_change(&session, &settled, &busy)?;
    let (outcome, new) = outcome(&settled, &after, &changed, still_changing)?;
    let outcome = outcome.replace("; look again before a second tap", "");
    let to_text = args.value.clone().map(|text| crate::queries::resolve_ref(&text)).transpose()?;
    let mut places = vec![(from_text.clone(), from, place_seen(frame, &from_text, from))];
    if let (Some(text), Some(to)) = (&to_text, to) {
        places.push((text.clone(), to, place_seen(frame, text, to)));
    }
    // After from and to, so a replay reads the first two as before and the rest as --through.
    for (text, at) in through_texts.iter().zip(&through) {
        places.push((text.clone(), *at, place_seen(frame, text, *at)));
    }
    let given = if gesture == "double-tap" {
        json!({"appeared": appeared(&session, &settled, &after, &busy)?})
    } else {
        json!({"appeared": appeared(&session, &settled, &after, &busy)?, "ms_given": args.duration.as_deref().map(crate::state::parse_ms).transpose()?})
    };
    note(&py::str(&session["platform"]), places, frame.elements(), &new, given);
    let places = match to {
        Some(to) => {
            let via: String = through.iter().map(|at| format!(" -> ({:.0}, {:.0})", at.0, at.1)).collect();
            format!("({:.0}, {:.0}){via} -> ({:.0}, {:.0})", from.0, from.1, to.0, to.1)
        }
        None => format!("({:.0}, {:.0})", from.0, from.1),
    };
    say!("{gesture} {from_text} {places}; {outcome}");
    Ok(0)
}

/// `pinch`: two fingers, so far only through ddp's Android runner; the libraries' `input.touch` moves one finger.
pub fn pinch(args: &mut Args) -> Result<i32> {
    if crate::runner::device_mode(args) {
        return crate::runner::pinch(args);
    }
    let session = require_session()?;
    let next = match py::str(&session["platform"]).as_str() {
        "android" => format!(
            "ddp pinch {} --scale <n> --device <emulator> (ddp's runner, two fingers)",
            args.id.clone().unwrap_or_default()
        ),
        _ => "test the pinch on an Android emulator: ddp pinch <place> --scale 2 --device <emulator>".to_string(),
    };
    fail!("the library touches with one finger: pinch needs two", "not_supported", next)
}

/// `scroll up|down|left|right [--in <element>] [--to <text>]` with the library: the same slow finger as without it,
/// on `input.touch`, and the app's own frames say what moved and when the element is on screen.
pub fn scroll(args: &Args, session: &Value) -> Result<i32> {
    use crate::runner::{count, opposite, MAX_SCROLLS};
    let direction = args.value.clone().unwrap_or_default();
    let within = args.within.as_deref().map(crate::queries::resolve_ref).transpose()?;
    let target = args.end.as_deref().map(crate::queries::resolve_ref).transpose()?;
    let started = Instant::now();
    let before = snapshot_live(session)?;
    let Some(window) = window_size(&before.header) else {
        fail!("the app's library gave no window size to scroll across", "not_supported", "ddp swipe 200,600 200,200");
    };
    let area = |frame: &Frame| -> Result<[f64; 4]> {
        match &within {
            Some(within) => match frame.named(within) {
                Some(element) => {
                    // The part on screen: a sheet half open or a list cut by its parent has the rest of its frame
                    // where no finger lands.
                    let whole = rect(&element["frame"]);
                    let shown = if element["visible"].is_array() { rect(&element["visible"]) } else { whole };
                    let in_window = overlap(overlap(whole, shown), [0.0, 0.0, window.0, window.1]);
                    if in_window[2] <= 0.0 || in_window[3] <= 0.0 {
                        fail!(
                            format!("{within} is off screen: bring it into view first"),
                            "off_screen",
                            format!("{}, then scroll in it", swipe_toward(whole, window))
                        );
                    }
                    Ok(in_window)
                }
                None => Err(missing_element(frame, within, "ddp tree -i")),
            },
            None => Ok([0.0, 0.0, window.0, window.1]),
        }
    };
    let mut given = json!({"direction": direction});
    for (field, text) in [("to", &target), ("in", &within)] {
        if let Some(text) = text {
            given[field] = json!(text);
        }
    }
    // Two frames a little apart, so a clock that ticks every frame shows as busy.
    std::thread::sleep(Duration::from_millis(BUSY_SAMPLE_MS).saturating_sub(started.elapsed()));
    let mut settled = frame_now(session)?;
    let busy = changed_keys(before.frames.last().unwrap(), &settled);
    let platform = py::str(&session["platform"]);
    let Some(target) = target else {
        scroll_once(session, &direction, area(&settled)?)?;
        let (changed, after, still_changing) = wait_for_change(session, &settled, &busy)?;
        let (outcome, new) = outcome(&settled, &after, &changed, still_changing)?;
        let outcome = outcome.replace("; look again before a second tap", "");
        note(&platform, Vec::new(), &[], &new, given);
        say!("scroll {direction}; {outcome}");
        return Ok(0);
    };
    for scrolls in 0..=MAX_SCROLLS {
        let found: Vec<&Value> =
            settled.elements().iter().filter(|e| shows(&settled, e, window) && names(e, &target)).collect();
        if let Some(first) = found.first() {
            let key = element_key(first);
            let refs = crate::runner::refs_for(std::slice::from_ref(&key))?;
            let more = if found.len() > 1 { format!(" (+{} more)", found.len() - 1) } else { String::new() };
            let ms = started.elapsed().as_millis();
            given["ms"] = json!(ms);
            note(&platform, Vec::new(), &[], &[], given);
            say!(
                "scroll {direction} --to {target}: {} {key} {}{more} on screen after {} in {ms}ms",
                refs[&key],
                py::str(&first["frame"]),
                count(scrolls, "scroll")
            );
            return Ok(0);
        }
        if scrolls == MAX_SCROLLS {
            break;
        }
        scroll_once(session, &direction, area(&settled)?)?;
        let (changed, after, _) = wait_for_change(session, &settled, &busy)?;
        if changed.is_empty() {
            fail!(
                format!(
                    "no '{target}' after {} {direction}: the last one moved nothing (the end, or nothing scrolls there)",
                    count(scrolls + 1, "scroll")
                ),
                "not_found",
                format!("ddp scroll {} --to '{target}', or ddp tree -i", opposite(&direction))
            );
        }
        settled = after;
    }
    fail!(format!("no '{target}' after {MAX_SCROLLS} scrolls {direction}"), "not_found", "ddp tree -i")
}

/// What two frames share; a width or height of 0 when they share nothing.
fn overlap([ax, ay, aw, ah]: [f64; 4], [bx, by, bw, bh]: [f64; 4]) -> [f64; 4] {
    let (x, y) = (ax.max(bx), ay.max(by));
    [x, y, ((ax + aw).min(bx + bw) - x).max(0.0), ((ay + ah).min(by + bh) - y).max(0.0)]
}

/// One slow finger across the middle of `area`, held still before it lets go, so the content does not fling.
fn scroll_once(session: &Value, direction: &str, area: [f64; 4]) -> Result<()> {
    use crate::runner::{scroll_way, SCROLL_MS, SCROLL_STILL_MS};
    let (from, to) = scroll_way(direction, area);
    let mut control = open(session)?;
    let mut finger = |phase: &str, (x, y): (f64, f64)| {
        control.call("input.touch", json!({"phase": phase, "x": x, "y": y})).map(|_| ())
    };
    let frame = Duration::from_millis(SCROLL_FRAME_MS);
    finger("down", from)?;
    let steps = (SCROLL_MS as u64 / SCROLL_FRAME_MS).max(1);
    for step in 1..=steps {
        std::thread::sleep(frame);
        let share = step as f64 / steps as f64;
        finger("move", (from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share))?;
    }
    // Moves on the same point: the velocity the app reads at the end is zero.
    for _ in 0..SCROLL_STILL_MS / SCROLL_FRAME_MS {
        std::thread::sleep(frame);
        finger("move", to)?;
    }
    finger("up", to)?;
    control.close();
    Ok(())
}

/// An element a person sees: some of it inside the window and not cut away by its list (`visible: null`), not hidden
/// by the library, drawn with some alpha.
fn shows(frame: &Frame, element: &Value, window: (f64, f64)) -> bool {
    element["shown"] != false
        && element.get("visible") != Some(&Value::Null)
        && !off_window(rect(&element["frame"]), window)
        && f(&crate::model::element_alpha(frame, &element_key(element))) >= VISIBLE_ALPHA
}

/// What `scroll --to` takes: the element's key or id, or part of its label in any case.
fn names(element: &Value, text: &str) -> bool {
    if element_key(element) == text || element["id"] == text {
        return true;
    }
    let wanted = crate::model::normalize_label(text).to_lowercase();
    element["label"].as_str().is_some_and(|label| label.to_lowercase().contains(&wanted))
}

/// A box over the live app for a while, for a person watching the phone (`screen.highlight`).
pub fn highlight(args: &mut Args) -> Result<i32> {
    let session = require_session()?;
    let key = args.id.clone().unwrap_or_default();
    let recording = snapshot_live(&session)?;
    let Some(element) = recording.frames.last().unwrap().named(&key).cloned() else {
        return Err(missing_element(recording.frames.last().unwrap(), &key, "ddp tree -i"));
    };
    let ms = args.duration.as_deref().map(crate::state::parse_ms).transpose()?.unwrap_or(3000.0);
    open(&session)?.call("screen.highlight", json!({"rect": element["frame"], "ms": ms}))?;
    say!("highlighted {key} {} for {}ms", py::str(&element["frame"]), ms as u64);
    Ok(0)
}

/// What was at a place a gesture was given: the element named, or the one under the point.
fn place_seen(frame: &Frame, text: &str, at: (f64, f64)) -> Option<Value> {
    match point(text) {
        Some(_) => under(frame, at),
        None => frame.named(text).map(seen),
    }
}

/// An element's center, or `x,y`.
fn place(frame: &Frame, text: &str) -> Result<(f64, f64)> {
    if let Some(point) = point(text) {
        return Ok(point);
    }
    let Some(element) = frame.named(text) else {
        return Err(missing_element(frame, text, "ddp tree -i, or give x,y"));
    };
    let [x, y, w, h] = rect(&element["frame"]);
    Ok((x + w / 2.0, y + h / 2.0))
}

/// `120,300` as a point; anything else is not one.
pub fn point(text: &str) -> Option<(f64, f64)> {
    let (x, y) = text.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::{legs, pinch_gaps, pinch_scale};

    #[test]
    fn a_path_shares_its_time_by_leg_length() {
        let legs = legs(&[(0.0, 0.0), (300.0, 0.0), (300.0, 100.0)], 800.0);
        assert_eq!(legs, vec![((0.0, 0.0), (300.0, 0.0), 600.0), ((300.0, 0.0), (300.0, 100.0), 200.0)]);
    }

    #[test]
    fn a_spread_ends_inside_the_box_and_a_pinch_starts_wide() {
        assert_eq!(pinch_gaps(500.0, 2.0), (100.0, 200.0));
        assert_eq!(pinch_gaps(500.0, 6.0), (75.0, 450.0));
        assert_eq!(pinch_gaps(500.0, 0.5), (400.0, 200.0));
    }

    #[test]
    fn pinch_takes_a_scale_from_a_tenth_to_ten_and_not_one() {
        assert_eq!(pinch_scale(Some("2")).unwrap(), 2.0);
        assert_eq!(pinch_scale(Some("0.5x")).unwrap(), 0.5);
        for bad in [Some("1"), Some("0"), Some("20"), Some("big"), None] {
            assert_eq!(pinch_scale(bad).unwrap_err().code, "bad_value");
        }
    }

    #[test]
    fn a_path_with_no_length_shares_its_time_evenly() {
        let legs = legs(&[(5.0, 5.0), (5.0, 5.0), (5.0, 5.0)], 600.0);
        assert_eq!(legs.iter().map(|leg| leg.2).collect::<Vec<_>>(), vec![300.0, 300.0]);
    }
}
