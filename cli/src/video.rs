//! `ddp video start|stop`: the device's own screen recorder (`adb shell screenrecord`, `simctl io recordVideo`), and
//! on stop the touches ddp made during it drawn on the video with ffmpeg, when ffmpeg is there. ddp knows its own
//! touches only: a person's or a test's finger is in the video as the app answered it, with no dot.
//!
//! The recorder is the platform's process, left running between two ddp commands like an emulator `up` started; ddp
//! keeps no process of its own. The touches go to a file as each command makes them.
use crate::args::Args;
use crate::state::{ctx, failure, read_json, which, write_file, Result};
use crate::{fail, say, warn};
use serde_json::{json, Value};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long a recorder gets to say it started, and to end and write its file once asked.
const RECORDER_WAIT: Duration = Duration::from_secs(15);
/// A tap's dot stays this long after the finger lifts, so a viewer sees it.
const DOT_AFTER_MS: f64 = 300.0;
/// The most points one stroke keeps for its path in the video: ffmpeg gets one expression per stroke.
const STROKE_POINTS: usize = 24;
/// The most bytes of drawing instructions ffmpeg gets: they are one argument, and Linux takes 128 KB in one, Windows
/// 32 KB on the whole command line. With many strokes each keeps fewer points.
const FILTER_BYTES: usize = if cfg!(windows) { 24_000 } else { 100_000 };
/// screenrecord's last --verbose line before its first frame.
const ANDROID_STARTED: &str = "Content area is";
/// Android's screenrecord stops by itself after 3 minutes.
const ANDROID_LIMIT_S: f64 = 180.0;

fn io(error: std::io::Error) -> crate::state::Failure {
    failure(format!("video: {error}"), "io", None)
}

fn state_file() -> PathBuf {
    ctx().dir.join("video.json")
}

fn touches_file() -> PathBuf {
    ctx().dir.join("video-touches.jsonl")
}

fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
}

/// The recording this touch belongs to, read at each touch: `ddp mcp` and `ddp batch` start and stop one between two
/// touches of the same process. None for a touch on another device.
fn recording(device: &Value) -> Option<Value> {
    read_json(&state_file()).filter(|state| state["device"] == *device && state["stopped_ms"].is_null())
}

fn log(recording: &Value, events: &[Value]) {
    let started = recording["started_ms"].as_f64().unwrap_or(0.0);
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(touches_file()) else { return };
    for event in events {
        let mut event = event.clone();
        event["t"] = json!(event["t"].as_f64().unwrap_or(0.0) - started);
        let _ = writeln!(file, "{event}");
    }
}

fn event(t: f64, finger: u32, phase: &str, (x, y): (f64, f64)) -> Value {
    json!({"t": t, "finger": finger, "phase": phase, "x": x, "y": y})
}

fn point(value: &Value) -> (f64, f64) {
    (value["x"].as_f64().unwrap_or(0.0), value["y"].as_f64().unwrap_or(0.0))
}

/// What a touch request to the library or to ddp's Android runner will do, as finger events from now on: the library
/// moves the finger as asked, the runner plays a whole gesture whose times the request names.
pub fn requested(device: &Value, method: &str, params: &Value) {
    if !method.starts_with("input.") {
        return;
    }
    let Some(recording) = recording(device) else { return };
    let t = now_ms();
    let at = point(params);
    let events = match method {
        "input.touch" => vec![event(t, 0, params["phase"].as_str().unwrap_or("move"), at)],
        "input.tap" => vec![event(t, 0, "down", at), event(t, 0, "up", at)],
        "input.doubleTap" => vec![
            event(t, 0, "down", at),
            event(t, 0, "up", at),
            event(t + 60.0, 0, "down", at),
            event(t + 60.0, 0, "up", at),
        ],
        "input.longPress" => {
            vec![event(t, 0, "down", at), event(t + params["ms"].as_f64().unwrap_or(600.0), 0, "up", at)]
        }
        "input.drag" => {
            let mut path = vec![point(&params["from"])];
            path.extend(params["through"].as_array().into_iter().flatten().map(point));
            path.push(point(&params["to"]));
            let mut at_ms = t + params["hold"].as_f64().unwrap_or(0.0);
            // Still through the hold: the move starts after it.
            let mut events = vec![event(t, 0, "down", path[0]), event(at_ms, 0, "move", path[0])];
            for (_, end, leg_ms) in crate::hit::legs(&path, params["ms"].as_f64().unwrap_or(300.0)) {
                at_ms += leg_ms;
                events.push(event(at_ms, 0, "move", end));
            }
            let end = *path.last().unwrap();
            events.push(event(at_ms + params["still"].as_f64().unwrap_or(0.0), 0, "up", end));
            events
        }
        "input.pinch" => {
            let gap = |name: &str| params[name].as_f64().unwrap_or(0.0) / 2.0;
            let end = t + params["ms"].as_f64().unwrap_or(400.0);
            (0..2)
                .flat_map(|finger| {
                    let side = if finger == 0 { -1.0 } else { 1.0 };
                    let from = (at.0 + side * gap("from"), at.1);
                    let to = (at.0 + side * gap("to"), at.1);
                    [event(t, finger, "down", from), event(end, finger, "move", to), event(end, finger, "up", to)]
                })
                .collect()
        }
        _ => return,
    };
    log(&recording, &events);
}

/// One finger event on the iOS simulator, as ddp sends it.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn finger(device: &str, phase: &str, at: (f64, f64)) {
    if let Some(recording) = recording(&json!(device)) {
        log(&recording, &[event(now_ms(), 0, phase, at)]);
    }
}

pub fn video(args: &mut Args) -> Result<i32> {
    match args.action.as_deref() {
        Some("start") => start(args),
        _ => stop(args),
    }
}

fn start(args: &Args) -> Result<i32> {
    if let Some(old) = read_json(&state_file()) {
        fail!(
            format!(
                "a video of {} {}, since {}",
                crate::py::str(&old["device"]),
                if old["stopped_ms"].is_null() { "is already recording" } else { "was stopped and is not saved yet" },
                crate::py::str(&old["since"])
            ),
            "already_recording",
            "ddp video stop <file.mp4>"
        );
    }
    let (platform, device, _) = crate::device::target(args)?;
    if platform == "ios" {
        fail!(
            "ddp video is not checked on an iOS simulator yet",
            "not_supported",
            "record an Android emulator: ddp video start --device <emulator>"
        );
    }
    let out = ctx().dir.join("video-recorder.log");
    let _ = std::fs::remove_file(touches_file());
    let mut state =
        json!({"platform": platform, "device": device, "since": chrono::Local::now().format("%H:%M:%S").to_string()});
    if platform == "ios" {
        let raw = ctx().dir.join("video-raw.mp4");
        let child = Command::new("xcrun")
            .args(["simctl", "io", &device, "recordVideo", "--codec=h264", "--force"])
            .arg(&raw)
            .stdin(Stdio::null())
            .stdout(std::fs::File::create(&out).map_err(io)?)
            .stderr(std::fs::File::create(ctx().dir.join("video-recorder.err")).map_err(io)?)
            .spawn()
            .map_err(|e| failure(format!("could not start simctl's recorder: {e}"), "not_supported", None))?;
        // simctl says so once its first frame is in: touches are timed from then.
        wait_for_line(&ctx().dir.join("video-recorder.err"), "Recording started", child.id())?;
        state["pid"] = json!(child.id());
        state["raw"] = json!(raw);
        state["scale"] = json!(ios_scale(&device)?);
    } else {
        let adb = crate::state::adb_path()?;
        let remote = format!("/sdcard/ddp-video-{}.mp4", chrono::Local::now().format("%Y%m%d-%H%M%S"));
        // `echo $$` then `exec`: the shell's pid becomes screenrecord's, the one `stop` interrupts on the device.
        // --verbose says when its encoder is set up, which is when the video's time starts.
        let child = Command::new(&adb)
            .args([
                "-s",
                &device,
                "shell",
                &format!("echo $$; exec screenrecord --verbose --bit-rate 8000000 {remote}"),
            ])
            .stdin(Stdio::null())
            .stdout(std::fs::File::create(&out).map_err(io)?)
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| failure(format!("could not start screenrecord: {e}"), "not_supported", None))?;
        let remote_pid = wait_for_line(&out, "", child.id())?;
        // A screenrecord that does not print it starts the video's time at the pid line, a little early.
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(3)
            && !std::fs::read_to_string(&out).unwrap_or_default().contains(ANDROID_STARTED)
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        state["pid"] = json!(child.id());
        state["remote"] = json!(remote);
        state["remote_pid"] = json!(remote_pid.trim());
        state["scale"] = json!(1.0);
    }
    state["started_ms"] = json!(now_ms());
    write_file(&state_file(), crate::py::dumps(&state))?;
    say!("recording {platform} {device}; ddp's touches are kept to draw on it; end with ddp video stop <file.mp4>");
    Ok(0)
}

/// The first line of `file` that holds `wanted` (any line for ""), while the recorder `pid` runs.
fn wait_for_line(file: &Path, wanted: &str, pid: u32) -> Result<String> {
    let started = Instant::now();
    while started.elapsed() < RECORDER_WAIT {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        if let Some(line) = text.lines().find(|line| line.contains(wanted) && !line.trim().is_empty()) {
            return Ok(line.to_string());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    stop_local(pid);
    fail!(
        format!("the screen recorder did not start in {} s", RECORDER_WAIT.as_secs()),
        "not_supported",
        format!("look at {}", file.display())
    )
}

#[cfg(target_os = "macos")]
fn ios_scale(device: &str) -> Result<f64> {
    Ok(crate::simulator::Simulator::open(device)?.scale())
}

#[cfg(not(target_os = "macos"))]
fn ios_scale(_device: &str) -> Result<f64> {
    fail!("an iOS simulator needs a Mac", "not_supported", "ddp video start --device <adb serial>")
}

/// Asks a recorder on this machine to end as Control-C does, so it writes its file whole.
fn stop_local(pid: u32) {
    let _ = Command::new("kill").args(["-INT", &pid.to_string()]).stderr(Stdio::null()).status();
}

fn running(pid: u32) -> bool {
    Command::new("kill").args(["-0", &pid.to_string()]).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

fn stop(args: &Args) -> Result<i32> {
    let Some(mut state) = read_json(&state_file()) else {
        fail!("no video is recording", "not_recording", "ddp video start");
    };
    let out = PathBuf::from(&args.out);
    let device = crate::py::str(&state["device"]);
    let pid = state["pid"].as_u64().unwrap_or(0) as u32;
    let ended_ms = state["stopped_ms"].as_f64().unwrap_or_else(now_ms);
    let seconds = (ended_ms - state["started_ms"].as_f64().unwrap_or(0.0)) / 1000.0;
    if let Some(folder) = out.parent() {
        std::fs::create_dir_all(folder).map_err(io)?;
    }
    let already_here = state["stopped_ms"].is_number().then(|| PathBuf::from(crate::py::str(&state["raw"])));
    let raw = if let Some(raw) = already_here {
        // A stop that could not write its file ended the recorder and left the video here.
        raw
    } else if state["platform"] == "ios" {
        stop_local(pid);
        wait_until(|| !running(pid));
        PathBuf::from(crate::py::str(&state["raw"]))
    } else {
        let adb = crate::state::adb_path()?;
        let remote_pid = crate::py::str(&state["remote_pid"]);
        let on_device = |args: &[&str]| Command::new(&adb).arg("-s").arg(&device).args(args).output();
        // screenrecord ends its file on SIGINT; it already ended by itself at its 3-minute limit.
        let _ = on_device(&["shell", "kill", "-2", &remote_pid]);
        // Asked on the device, so it holds on any host: screenrecord is done once its process is gone.
        let alive = format!("test -d /proc/{remote_pid} && echo alive");
        wait_until(|| {
            !on_device(&["shell", &alive]).is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("alive"))
        });
        let raw = ctx().dir.join("video-raw.mp4");
        let remote = crate::py::str(&state["remote"]);
        let pulled = on_device(&["pull", &remote, &raw.to_string_lossy()]);
        if !pulled.is_ok_and(|o| o.status.success()) {
            let _ = std::fs::remove_file(state_file());
            fail!(
                format!("could not copy the video from {device}; ddp left it there, at {remote}"),
                "not_found",
                format!("adb -s {device} pull {remote}")
            );
        }
        let _ = on_device(&["shell", "rm", "-f", &remote]);
        raw
    };
    if !raw.exists() {
        let _ = std::fs::remove_file(state_file());
        fail!(
            "the recorder wrote no video",
            "not_found",
            format!("look at {}", ctx().dir.join("video-recorder.err").display())
        );
    }
    // Kept until the file is written: another stop, to a place that can be written, finds the video.
    state["raw"] = json!(raw);
    state["stopped_ms"] = json!(ended_ms);
    write_file(&state_file(), crate::py::dumps(&state))?;
    let unwritten = |error: std::io::Error| {
        failure(
            format!("could not write {}: {error}; the video is in {}", out.display(), raw.display()),
            "io",
            Some("ddp video stop <a file you can write>"),
        )
    };
    let touches: Vec<Value> = std::fs::read_to_string(touches_file())
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect();
    let strokes = strokes(&touches, state["scale"].as_f64().unwrap_or(1.0));
    let limit = if state["platform"] == "android" && seconds > ANDROID_LIMIT_S {
        "; screenrecord stops at 3 minutes, so it ends there"
    } else {
        ""
    };
    let drawn = match (strokes.is_empty(), which("ffmpeg")) {
        (true, _) => {
            std::fs::rename(&raw, &out).or_else(|_| std::fs::copy(&raw, &out).map(|_| ())).map_err(unwritten)?;
            "no touches by ddp".to_string()
        }
        (false, None) => {
            std::fs::rename(&raw, &out).or_else(|_| std::fs::copy(&raw, &out).map(|_| ())).map_err(unwritten)?;
            warn!("{} not drawn: ffmpeg is not on PATH", touches_count(strokes.len()));
            format!("{} not drawn (no ffmpeg)", touches_count(strokes.len()))
        }
        (false, Some(ffmpeg)) => {
            let undrawn = draw(&ffmpeg, &raw, &out, strokes.clone());
            if let Some(why) = undrawn {
                std::fs::copy(&raw, &out).map_err(unwritten)?;
                forget(&raw);
                fail!(
                    format!("ffmpeg could not draw the touches, the video is saved without them: {why}"),
                    "ffmpeg_failed",
                    format!("ffplay {}", out.display())
                );
            }
            format!("{} drawn", touches_count(strokes.len()))
        }
    };
    forget(&raw);
    say!("video of {device} in {}: {:.1}s, {drawn}{limit}", out.display(), seconds);
    Ok(0)
}

/// The recording is over and its file written: nothing of it is kept.
fn forget(raw: &Path) {
    for file in [raw, &touches_file(), &state_file()] {
        let _ = std::fs::remove_file(file);
    }
}

fn touches_count(count: usize) -> String {
    format!("{count} {}", if count == 1 { "touch" } else { "touches" })
}

fn wait_until(done: impl Fn() -> bool) {
    let started = Instant::now();
    while !done() && started.elapsed() < RECORDER_WAIT {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// One finger from down to up: its times in seconds from the video's start and its places in the video's pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub points: Vec<(f64, f64, f64)>,
}

/// The touches as strokes, one per finger from down to up, each with at most `STROKE_POINTS` points (evenly kept,
/// first and last always).
pub fn strokes(touches: &[Value], scale: f64) -> Vec<Stroke> {
    let mut open: [Option<Vec<(f64, f64, f64)>>; 2] = [None, None];
    let mut done = Vec::new();
    for touch in touches {
        let finger = (touch["finger"].as_u64().unwrap_or(0) as usize).min(1);
        let at = (
            touch["t"].as_f64().unwrap_or(0.0) / 1000.0,
            touch["x"].as_f64().unwrap_or(0.0) * scale,
            touch["y"].as_f64().unwrap_or(0.0) * scale,
        );
        match touch["phase"].as_str().unwrap_or("") {
            "down" => open[finger] = Some(vec![at]),
            "move" => open[finger].iter_mut().for_each(|points| points.push(at)),
            "up" => {
                if let Some(mut points) = open[finger].take() {
                    points.push(at);
                    done.push(Stroke { points: thinned(points, STROKE_POINTS) });
                }
            }
            _ => {}
        }
    }
    done.sort_by(|a, b| a.points[0].0.total_cmp(&b.points[0].0));
    done
}

fn thinned(points: Vec<(f64, f64, f64)>, most: usize) -> Vec<(f64, f64, f64)> {
    if points.len() <= most {
        return points;
    }
    let last = points.len() - 1;
    (0..most).map(|index| points[index * last / (most - 1)]).collect()
}

/// ffmpeg's expression for one coordinate of a stroke at time `t`: straight between its points.
pub fn along(points: &[(f64, f64, f64)], coordinate: impl Fn(&(f64, f64, f64)) -> f64) -> String {
    let mut expression = format!("{:.1}", coordinate(points.last().unwrap()));
    for pair in points.windows(2).rev() {
        let (a, b) = (&pair[0], &pair[1]);
        let span = (b.0 - a.0).max(0.001);
        expression = format!(
            "if(lt(t,{:.3}),{:.1}+({:.1})*(t-{:.3})/{:.3},{expression})",
            b.0,
            coordinate(a),
            coordinate(b) - coordinate(a),
            a.0,
            span
        );
    }
    expression
}

/// ffmpeg's instructions for the strokes, each with as many points as fit in `FILTER_BYTES`, and the name of the last
/// picture in them.
fn fitting_filter(height: f64, mut strokes: Vec<Stroke>) -> (String, String) {
    let mut most = STROKE_POINTS;
    loop {
        let (filter, last) = filter(height, &strokes);
        if filter.len() <= FILTER_BYTES || most <= 2 {
            return (filter, last);
        }
        most /= 2;
        strokes = strokes.into_iter().map(|stroke| Stroke { points: thinned(stroke.points, most.max(2)) }).collect();
    }
}

/// A white dot with a dark rim for each stroke (seen on a light screen and a dark one), following it from down until a
/// little after up.
fn filter(height: f64, strokes: &[Stroke]) -> (String, String) {
    let size = (height * 0.045).round().max(24.0) as u32;
    let half = size as f64 / 2.0;
    let shade = format!("if(gt(hypot(X-{half},Y-{half}),{:.1}),40,255)", half * 0.78);
    let dot = format!(
        "color=c=white@0:s={size}x{size},format=rgba,geq=r='{shade}':g='{shade}':b='{shade}':a='if(lte(hypot(X-{half},Y-{half}),{half}),190,0)'"
    );
    let mut filter = format!("{dot},split={}", strokes.len());
    filter.push_str(&(0..strokes.len()).map(|index| format!("[d{index}]")).collect::<String>());
    filter.push(';');
    // screenrecord writes a frame only when the screen changes: at a steady rate a dot shows on a still screen too.
    filter.push_str("[0:v]fps=30[base];");
    let mut last = "base".to_string();
    for (index, stroke) in strokes.iter().enumerate() {
        let start = stroke.points[0].0;
        let end = stroke.points.last().unwrap().0 + DOT_AFTER_MS / 1000.0;
        let x = along(&stroke.points, |p| p.1 - half);
        let y = along(&stroke.points, |p| p.2 - half);
        let next = format!("v{index}");
        filter.push_str(&format!(
            "[{last}][d{index}]overlay=x='{x}':y='{y}':eval=frame:shortest=1:enable='between(t,{start:.3},{end:.3})'[{next}];"
        ));
        last = next;
    }
    filter.pop();
    (filter, last)
}

/// Writes the video with the strokes drawn. Why not, when ffmpeg could not.
fn draw(ffmpeg: &str, raw: &Path, out: &Path, strokes: Vec<Stroke>) -> Option<String> {
    let (filter, last) = fitting_filter(probe_height(raw).unwrap_or(2400.0), strokes);
    let output = Command::new(ffmpeg)
        .args(["-y", "-v", "error", "-i"])
        .arg(raw)
        .args([
            "-filter_complex",
            &filter,
            "-map",
            &format!("[{last}]"),
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(out)
        .output();
    match output {
        Ok(output) if output.status.success() => None,
        Ok(output) => Some(String::from_utf8_lossy(&output.stderr).trim().to_string()),
        Err(error) => Some(error.to_string()),
    }
}

fn probe_height(raw: &Path) -> Option<f64> {
    let output = Command::new(which("ffprobe")?)
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=height", "-of", "csv=p=0"])
        .arg(raw)
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout).trim().trim_end_matches(',').parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn touches_become_one_stroke_per_finger_in_video_pixels() {
        let touches = vec![
            json!({"t": 1000.0, "finger": 0, "phase": "down", "x": 10.0, "y": 20.0}),
            json!({"t": 1000.0, "finger": 1, "phase": "down", "x": 30.0, "y": 20.0}),
            json!({"t": 1500.0, "finger": 0, "phase": "move", "x": 5.0, "y": 20.0}),
            json!({"t": 1500.0, "finger": 0, "phase": "up", "x": 5.0, "y": 20.0}),
            json!({"t": 1500.0, "finger": 1, "phase": "up", "x": 40.0, "y": 20.0}),
            json!({"t": 2000.0, "finger": 0, "phase": "up", "x": 1.0, "y": 1.0}),
        ];
        let strokes = strokes(&touches, 3.0);
        assert_eq!(strokes.len(), 2, "an up with no finger down draws nothing");
        assert_eq!(strokes[0].points, vec![(1.0, 30.0, 60.0), (1.5, 15.0, 60.0), (1.5, 15.0, 60.0)]);
        assert_eq!(strokes[1].points, vec![(1.0, 90.0, 60.0), (1.5, 120.0, 60.0)]);
    }

    #[test]
    fn a_long_stroke_keeps_its_ends_and_at_most_24_points() {
        let mut touches = vec![json!({"t": 0.0, "phase": "down", "x": 0.0, "y": 0.0})];
        touches.extend((1..100).map(|i| json!({"t": i as f64 * 10.0, "phase": "move", "x": i as f64, "y": 0.0})));
        touches.push(json!({"t": 1000.0, "phase": "up", "x": 100.0, "y": 0.0}));
        let points = &strokes(&touches, 1.0)[0].points;
        assert_eq!(points.len(), 24);
        assert_eq!((points[0], points[23]), ((0.0, 0.0, 0.0), (1.0, 100.0, 0.0)));
    }

    #[test]
    fn a_stroke_moves_straight_between_its_points() {
        let x = along(&[(1.0, 10.0, 0.0), (2.0, 30.0, 0.0)], |p| p.1);
        assert_eq!(x, "if(lt(t,2.000),10.0+(20.0)*(t-1.000)/1.000,30.0)");
    }

    #[test]
    fn many_long_strokes_still_fit_in_one_argument() {
        let stroke = |start: f64| Stroke {
            points: (0..STROKE_POINTS).map(|i| (start + i as f64 * 0.1, 1000.0 + i as f64, 2000.0)).collect(),
        };
        let one = fitting_filter(2400.0, vec![stroke(0.0)]).0;
        assert_eq!(one.matches("lt(t,").count(), 2 * (STROKE_POINTS - 1), "a single stroke keeps its points");
        let (many, last) = fitting_filter(2400.0, (0..120).map(|i| stroke(i as f64)).collect());
        assert!(many.len() <= FILTER_BYTES && last == "v119", "{} bytes, {last}", many.len());
    }
}
