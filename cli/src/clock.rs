//! `ddp clock`: the wall clock an iOS simulator app reads. `ddp launch --clock` loads ios/clock/ddp_clock.c into the
//! app, built here for the simulator on first use; `ddp clock` writes the state file it reads and confirms through
//! the library what time the app reads before it says the clock moved.

use crate::live::{open, require_session};
use crate::state::{failure, Result};
use crate::{fail, py, say};
use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

const SOURCE: &str = include_str!("../../ios/clock/ddp_clock.c");
// How long the app may take to read a new state file: it reads it on its next clock call.
const CONFIRM_WAIT: Duration = Duration::from_secs(2);
// A running clock is read some milliseconds after ddp computed what it should read.
const RUNNING_SLACK_S: f64 = 1.0;
const FROZEN_SLACK_S: f64 = 0.001;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClockState {
    Real,
    Frozen { at: f64 },
    Running { real_anchor: f64, mock_anchor: f64, rate: f64 },
}

impl ClockState {
    /// What the app's clock reads at this real time, in Unix seconds.
    pub fn reads_at(&self, real: f64) -> f64 {
        match *self {
            ClockState::Real => real,
            ClockState::Frozen { at } => at,
            ClockState::Running { real_anchor, mock_anchor, rate } => mock_anchor + (real - real_anchor) * rate,
        }
    }

    fn rate(&self) -> f64 {
        match *self {
            ClockState::Frozen { .. } => 0.0,
            ClockState::Running { rate, .. } => rate,
            ClockState::Real => 1.0,
        }
    }

    /// The state file's one line, as ddp_clock.c reads it.
    pub fn line(&self, revision: i64) -> String {
        match *self {
            ClockState::Real => format!("{revision} real\n"),
            ClockState::Frozen { at } => format!("{revision} frozen {at:.6}\n"),
            ClockState::Running { real_anchor, mock_anchor, rate } => {
                format!("{revision} running {real_anchor:.6} {mock_anchor:.6} {rate}\n")
            }
        }
    }

    pub fn parse(line: &str) -> Option<(i64, ClockState)> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let revision = words.first()?.parse().ok()?;
        let number = |index: usize| words.get(index).and_then(|word| word.parse::<f64>().ok());
        let state = match *words.get(1)? {
            "real" => ClockState::Real,
            "frozen" => ClockState::Frozen { at: number(2)? },
            "running" => ClockState::Running { real_anchor: number(2)?, mock_anchor: number(3)?, rate: number(4)? },
            _ => return None,
        };
        Some((revision, state))
    }
}

/// A time to set: an RFC 3339 instant (2027-01-01T09:00:00Z) or a move from the clock's time now (+1d, -2h30m, +90s).
pub fn parse_target(text: &str, clock_now: f64) -> Result<f64> {
    if let Ok(instant) = DateTime::parse_from_rfc3339(text) {
        return Ok(instant.timestamp_micros() as f64 / 1e6);
    }
    let bad = || {
        failure(
            format!("can't read time '{text}'"),
            "bad_time",
            Some("an instant such as 2027-01-01T09:00:00Z, or a move such as +1d, -2h30m, +90s"),
        )
    };
    let (sign, rest) = match text.chars().next() {
        Some('+') => (1.0, &text[1..]),
        Some('-') => (-1.0, &text[1..]),
        _ => return Err(bad()),
    };
    let mut seconds = 0.0;
    let mut digits = String::new();
    for character in rest.chars() {
        if character.is_ascii_digit() || character == '.' {
            digits.push(character);
            continue;
        }
        let unit = match character {
            'd' => 86_400.0,
            'h' => 3_600.0,
            'm' => 60.0,
            's' => 1.0,
            _ => return Err(bad()),
        };
        seconds += digits.parse::<f64>().map_err(|_| bad())? * unit;
        digits.clear();
    }
    if !digits.is_empty() || rest.is_empty() {
        return Err(bad());
    }
    Ok(clock_now + sign * seconds)
}

pub fn shown(seconds: f64) -> String {
    DateTime::<Utc>::from_timestamp_micros((seconds * 1e6).round() as i64)
        .map(|instant| instant.to_rfc3339_opts(SecondsFormat::Millis, true))
        .unwrap_or_else(|| format!("{seconds} s"))
}

fn clock_folder() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".ddp").join("clock")
}

pub fn state_file(device: &str, app: &str) -> PathBuf {
    clock_folder().join(format!("{device}-{app}.state"))
}

/// The simulator library, built from the source in this binary; one file per source, so an upgrade builds anew.
fn library() -> Result<PathBuf> {
    let digest =
        SOURCE.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x100_0000_01b3));
    let folder = clock_folder();
    let built = folder.join(format!("ddp_clock-{digest:016x}.dylib"));
    if built.exists() {
        return Ok(built);
    }
    std::fs::create_dir_all(&folder).map_err(|e| failure(e.to_string(), "command_failed", None))?;
    let source = folder.join(format!("ddp_clock-{digest:016x}.c"));
    let partial = folder.join(format!("ddp_clock-{digest:016x}.{}.dylib", std::process::id()));
    std::fs::write(&source, SOURCE).map_err(|e| failure(e.to_string(), "command_failed", None))?;
    let compiled = Command::new("xcrun")
        .args(["--sdk", "iphonesimulator", "clang", "-O2", "-dynamiclib", "-arch", "arm64", "-arch", "x86_64"])
        .args(["-mios-simulator-version-min=15.0", "-framework", "CoreFoundation", "-o"])
        .arg(&partial)
        .arg(&source)
        .output()
        .map_err(|e| failure(format!("xcrun: {e}"), "command_failed", Some("xcode-select --install")))?;
    if !compiled.status.success() {
        fail!(
            format!("could not build the clock library: {}", String::from_utf8_lossy(&compiled.stderr).trim()),
            "command_failed",
            "xcrun --sdk iphonesimulator --show-sdk-path"
        );
    }
    std::fs::rename(&partial, &built).map_err(|e| failure(e.to_string(), "command_failed", None))?;
    Ok(built)
}

/// The environment `ddp launch --clock` starts an iOS app with.
pub fn launch_values(device: &str, app: &str) -> Result<Vec<(String, String)>> {
    Ok(vec![
        ("DYLD_INSERT_LIBRARIES".into(), library()?.display().to_string()),
        ("DDP_CLOCK_FILE".into(), state_file(device, app).display().to_string()),
    ])
}

/// What `ddp launch --clock` adds to its line when an earlier state still holds.
pub fn launch_note(device: &str, app: &str) -> String {
    match read_state(device, app) {
        Some((_, ClockState::Real)) | None => String::new(),
        Some((_, state)) => format!(
            "; its clock follows the last ddp clock: {} (ddp clock reset for the real time)",
            said(&state, now())
        ),
    }
}

fn read_state(device: &str, app: &str) -> Option<(i64, ClockState)> {
    std::fs::read_to_string(state_file(device, app)).ok().and_then(|text| ClockState::parse(&text))
}

fn write_state(device: &str, app: &str, revision: i64, state: &ClockState) -> Result<()> {
    let file = state_file(device, app);
    let partial = file.with_extension(format!("{}.partial", std::process::id()));
    // A new file renamed into place: the app sees a new inode, never half a line.
    std::fs::write(&partial, state.line(revision))
        .and_then(|()| std::fs::rename(&partial, &file))
        .map_err(|e| failure(e.to_string(), "command_failed", None))
}

fn now() -> f64 {
    crate::state::now_ms() / 1000.0
}

fn said(state: &ClockState, real: f64) -> String {
    match *state {
        ClockState::Real => "real".into(),
        ClockState::Frozen { at } => format!("frozen at {}", shown(at)),
        ClockState::Running { rate: 1.0, .. } => format!("at {}, running", shown(state.reads_at(real))),
        ClockState::Running { rate, .. } => format!("at {}, running {}x", shown(state.reads_at(real)), py::float(rate)),
    }
}

/// The app's own reading: its time now and the revision its clock follows (none when the clock library is not in it).
fn app_reads(session: &Value) -> Result<(f64, Option<i64>)> {
    let answer = open(session)?.call("clock.read", json!({})).map_err(|e| {
        if !e.message.contains("Unknown method") {
            return e;
        }
        failure(
            "the app's library does not read its clock: it is older than 0.7.0",
            "library_too_old",
            Some("update the app's AgentDDP library"),
        )
    })?;
    let reads = answer["now"].as_f64().ok_or_else(|| failure("the app gave no time", "bad_answer", None))?;
    Ok((reads, answer["revision"].as_i64()))
}

pub fn clock(args: &mut crate::args::Args) -> Result<i32> {
    let session = require_session()?;
    let (platform, device, app) =
        (py::str(&session["platform"]), py::str(&session["device"]), py::str(&session["app"]));
    if platform != "ios" {
        fail!(
            "ddp clock is iOS simulators only: an Android app's clock is the device's",
            "not_supported",
            "adb shell cmd alarm set-time <ms> on an emulator, or the app's own clock port"
        );
    }
    let action = args.action.clone().unwrap_or_default();
    let (reads, revision) = app_reads(&session)?;
    let Some(revision) = revision else {
        fail!(
            format!("{app} was not started with ddp's clock"),
            "clock_not_loaded",
            format!("ddp launch {device} --app {app} --clock")
        );
    };
    let current = read_state(&device, &app).filter(|(written, _)| *written == revision).map(|(_, state)| state);
    if action == "status" {
        let state = current.unwrap_or(ClockState::Real);
        say!("clock {}; the app reads {}", said(&state, now()), shown(reads));
        return Ok(0);
    }
    let rate = current.map(|state| state.rate()).unwrap_or(1.0);
    let value = args.value.clone();
    let real = now();
    let next = match action.as_str() {
        "freeze" => {
            ClockState::Frozen { at: value.map(|text| parse_target(&text, reads)).transpose()?.unwrap_or(reads) }
        }
        "travel" => {
            let Some(text) = value else { fail!("travel needs a time", "bad_time", "ddp clock travel +1d") };
            let rate = if rate == 0.0 { 1.0 } else { rate };
            ClockState::Running { real_anchor: real, mock_anchor: parse_target(&text, reads)?, rate }
        }
        "scale" => {
            let Some(factor) = value.and_then(|text| text.parse::<f64>().ok()).filter(|f| *f > 0.0 && f.is_finite())
            else {
                fail!("scale needs a factor above 0", "bad_value", "ddp clock scale 60");
            };
            ClockState::Running { real_anchor: real, mock_anchor: reads, rate: factor }
        }
        "reset" => ClockState::Real,
        other => fail!(format!("no clock action '{other}'"), "bad_value", "ddp clock freeze|travel|scale|reset|status"),
    };
    let written = revision.max(read_state(&device, &app).map(|(r, _)| r).unwrap_or(0)) + 1;
    write_state(&device, &app, written, &next)?;
    confirm(&session, &app, written, &next)
}

/// The clock moved only when the app says it follows the new state and reads the time that state gives.
fn confirm(session: &Value, app: &str, written: i64, next: &ClockState) -> Result<i32> {
    let started = Instant::now();
    loop {
        let before = now();
        let (reads, revision) = app_reads(session)?;
        let after = now();
        if revision == Some(written) {
            let slack = if matches!(next, ClockState::Frozen { .. }) { FROZEN_SLACK_S } else { RUNNING_SLACK_S };
            let (low, high) = (next.reads_at(before), next.reads_at(after));
            if reads + slack < low.min(high) || reads - slack > low.max(high) {
                fail!(
                    format!(
                        "{app} follows the new clock but reads {}, not {}",
                        shown(reads),
                        shown(next.reads_at(after))
                    ),
                    "clock_not_moved",
                    "ddp clock status"
                );
            }
            say!("clock {}; the app reads {}", said(next, after), shown(reads));
            return Ok(0);
        }
        if started.elapsed() > CONFIRM_WAIT {
            fail!(
                format!("{app} did not take the new clock within {}ms", CONFIRM_WAIT.as_millis()),
                "clock_not_moved",
                "ddp clock status"
            );
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_line_reads_back_as_written() {
        for state in [
            ClockState::Real,
            ClockState::Frozen { at: 1_798_794_000.25 },
            ClockState::Running { real_anchor: 1_765_000_000.5, mock_anchor: 1_798_794_000.0, rate: 60.0 },
        ] {
            assert_eq!(ClockState::parse(&state.line(7)), Some((7, state)));
        }
        assert_eq!(ClockState::parse("3 sideways 1"), None);
        assert_eq!(ClockState::parse("3 frozen"), None);
    }

    #[test]
    fn a_running_clock_moves_by_its_rate_from_its_anchors() {
        let state = ClockState::Running { real_anchor: 100.0, mock_anchor: 1000.0, rate: 60.0 };
        assert_eq!(state.reads_at(102.0), 1120.0);
        assert_eq!(ClockState::Frozen { at: 5.0 }.reads_at(99.0), 5.0);
        assert_eq!(ClockState::Real.reads_at(42.0), 42.0);
    }

    #[test]
    fn a_target_is_an_instant_or_a_move_from_the_clock_now() {
        assert_eq!(parse_target("2027-01-01T09:00:00Z", 0.0).unwrap(), 1_798_794_000.0);
        assert_eq!(parse_target("2027-01-01T10:00:00+01:00", 0.0).unwrap(), 1_798_794_000.0);
        assert_eq!(parse_target("+1d", 1000.0).unwrap(), 87_400.0);
        assert_eq!(parse_target("-2h30m", 10_000.0).unwrap(), 1000.0);
        assert_eq!(parse_target("+1.5s", 0.0).unwrap(), 1.5);
        for bad in ["tomorrow", "+", "+3", "+1w", "1d"] {
            assert_eq!(parse_target(bad, 0.0).unwrap_err().code, "bad_time", "{bad}");
        }
    }

    #[test]
    fn a_time_shows_in_utc_to_the_millisecond() {
        assert_eq!(shown(1_798_794_000.25), "2027-01-01T09:00:00.250Z");
    }
}
