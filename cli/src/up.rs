//! `ddp up` and `ddp down`: a simulator or emulator of ddp's own for a run, made from a warm base and removed after.
//!
//! iOS clones a base simulator that has booted once (`simctl clone`), so the clone skips first-boot work.
//! Android starts the base AVD read-only from a snapshot, so several runs share one AVD and leave nothing on disk:
//! the base's quickboot snapshot, or on the graphics card a snapshot of its own per renderer, made on first use.
//! Only devices listed in `.ddp/devices.json` are ever shut down or deleted by `ddp down`.
use crate::args::Args;
use crate::live;
use crate::py;
use crate::state::{adb_path, capture, ctx, failure, now_ms, read_json, write_file, Failure, Result};
use crate::{android_slim, ios_slim};
use crate::{fail, say};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const IOS_BASE: &str = "ddp-base";
const ANDROID_BASE: &str = "ddp_base";
/// The Android guest's RAM, in MB. The emulator raises anything under 2560 to 2560 unless it is started with -lowram;
/// at 1792 an app's full test set passed the same as at 2560, with 3.0 GB of host memory per emulator (built-in apps off)
/// against 3.8 GB. 1536
/// saves another 0.25 GB, but one of two emulators ran out of swap in each of 3 full sets, and in none at 1792.
const ANDROID_GUEST_MB: u32 = 1792;

/// A line about work done on the way to the device: with --json stdout holds only the answer, so it goes to stderr.
macro_rules! progress {
    ($($arg:tt)*) => {
        if ctx().json { crate::warn!($($arg)*) } else { say!($($arg)*) }
    };
}
const IOS_RUN_PREFIX: &str = "ddp-run-";
/// Emulator console ports ddp may take. 5554-5558 are left to people and other tools.
const ANDROID_PORTS: std::ops::RangeInclusive<u16> = 5560..=5680;
const BOOT_PATIENCE: Duration = Duration::from_secs(180);
/// How long `up --app` waits for the app's AgentDDP endpoint before saying it has none.
const ENDPOINT_PATIENCE: Duration = Duration::from_secs(8);

fn devices_file() -> PathBuf {
    ctx().dir.join("devices.json")
}

fn owned_devices() -> Vec<Value> {
    read_json(&devices_file()).and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

/// Changes the folder's list of devices, read again under a lock: two commands can end at the same moment, and one that
/// took a minute must not write back the list it read at its start.
fn change_owned(change: impl FnOnce(&mut Vec<Value>)) -> Result<()> {
    let _one_at_a_time = machine_lock("devices");
    let mut devices = owned_devices();
    change(&mut devices);
    write_file(&devices_file(), py::dumps(&Value::Array(devices)))
}

/// Puts a device just started in the folder's list, in place of an entry with its serial: that one's emulator is gone,
/// or the port would not have been free.
fn own(device: &Value) -> Result<()> {
    change_owned(|devices| {
        devices.iter().filter(|old| old["device"] == device["device"]).for_each(remove_temp_images);
        devices.retain(|old| old["device"] != device["device"]);
        devices.push(device.clone());
    })?;
    let Some(file) = machine_file(&py::str(&device["device"])).filter(|_| device["platform"] == "android") else {
        return Ok(());
    };
    let mut entry = device.clone();
    if let Ok(folder) = std::env::current_dir() {
        entry["folder"] = json!(folder.display().to_string());
    }
    if let Some(session) = ctx().session_name {
        entry["session"] = json!(session);
    }
    write_file(&file, py::dumps(&entry))
}

fn lock_file(name: &str) -> Option<std::fs::File> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    let folder = PathBuf::from(home).join(".ddp").join("locks");
    std::fs::create_dir_all(&folder).ok()?;
    // Read too: Windows does not lock a file opened only to append.
    std::fs::OpenOptions::new().create(true).read(true).append(true).open(folder.join(format!("{name}.lock"))).ok()
}

/// A lock every ddp on this machine waits for, let go when it is dropped or the process ends. None when it cannot be
/// made: the work goes on without it.
fn machine_lock(name: &str) -> Option<std::fs::File> {
    let file = lock_file(name)?;
    file.lock().ok()?;
    Some(file)
}

/// The lock on preparing an AVD, with a line when another up holds it: that one can take half a minute.
fn avd_lock(avd: &str) -> Option<std::fs::File> {
    let file = lock_file(&format!("avd-{avd}"))?;
    let started = Instant::now();
    while matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock)) {
        // Most ups hold it for a moment only, to look.
        if started.elapsed() > Duration::from_secs(1) {
            progress!("waiting for another ddp up that is making {avd} ready");
            file.lock().ok()?;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Some(file)
}

/// The emulators `ddp up` made on this machine, in any folder, kept in the home folder like the leases, so
/// `ddp devices` gives the same answer from anywhere. `down` and restarts still go through the folder `up` ran in.
fn machine_file(device: &str) -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".ddp").join("emulators").join(format!("{device}.json")))
}

fn machine_devices() -> Vec<Value> {
    let Some(folder) = machine_file("x").and_then(|file| file.parent().map(Path::to_path_buf)) else {
        return Vec::new();
    };
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    files.filter_map(|entry| read_json(&entry.path())).collect()
}

/// Every refused `up` leaves a dated line here, in the home folder: a caller in a folder deleted after the run (a
/// gate's worktree) or one that dropped ddp's answer can still read why.
fn refusals_file() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".ddp").join("up-refused.log"))
}

/// Ports the people on this machine keep for themselves, one per line in `~/.ddp/kept-ports` (`#` starts a comment):
/// `up --port` refuses them. ddp's own range (5560 and up) never needs the file.
fn kept_ports() -> Vec<u16> {
    let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) else {
        return Vec::new();
    };
    std::fs::read_to_string(PathBuf::from(home).join(".ddp").join("kept-ports"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split('#').next()?.trim().parse().ok())
        .collect()
}

pub fn up(args: &mut Args) -> Result<i32> {
    let asked = format!(
        "platform={} port={} base={}",
        args.platform.as_deref().unwrap_or("-"),
        args.port.map_or("-".to_string(), |port| port.to_string()),
        args.name.as_deref().unwrap_or("-")
    );
    if let Some(device) = args.join.clone() {
        return join(&device);
    }
    let in_background = args.background;
    let answered = if in_background { up_in_background(args) } else { up_or_refuse(args) };
    let answered = answered.inspect_err(|refused| {
        let line = format!(
            "{} owner={} {asked} code={} {}\n",
            chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ"),
            crate::lease::owner(),
            refused.code,
            refused.message
        );
        if let Some(file) = refusals_file() {
            let _ = file.parent().map(std::fs::create_dir_all);
            let opened = std::fs::OpenOptions::new().create(true).append(true).open(file);
            let _ = opened.and_then(|mut log| std::io::Write::write_all(&mut log, line.as_bytes()));
        }
    });
    // The up a --background started: its code goes beside its answer, for --join. In a file of its own, since the
    // command that started it may still be writing the marker.
    if let Some(marker) = std::env::var_os(BACKGROUND_MARKER).map(PathBuf::from).filter(|_| !in_background) {
        let _ = std::fs::write(marker.with_extension("code"), if answered.is_ok() { "0" } else { "1" });
    }
    answered
}

/// The environment variable that tells an up it was started by `up --background`, and where its marker is.
const BACKGROUND_MARKER: &str = "DDP_UP_BACKGROUND";
/// How long `--join` waits: longer than a first up that makes the base and then boots cold.
const JOIN_WAIT: Duration = Duration::from_secs(20 * 60);
/// A port a background up took and whose emulator adb may not list yet stays taken this long.
const BACKGROUND_HOLD: Duration = Duration::from_secs(10 * 60);

fn background_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".ddp").join("up-background"))
}

/// How long `--join` still waits for the process once its code is written: that is an up's last step.
const JOIN_LAST_WORDS: Duration = Duration::from_secs(5);

/// The exit code a background up wrote when it ended.
fn background_code(marker: &Path) -> Option<i32> {
    std::fs::read_to_string(marker.with_extension("code")).ok()?.trim().parse().ok()
}

/// Ports a background up took less than `BACKGROUND_HOLD` ago and that have no answer yet.
fn ports_starting() -> Vec<u16> {
    let Some(dir) = background_dir() else { return Vec::new() };
    let now = chrono::Utc::now().timestamp();
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|marker| background_code(marker).is_none())
        .filter_map(|marker| read_json(&marker))
        .filter(|marker| marker["pid"].as_u64().and_then(process_runs) != Some(false))
        .filter(|marker| now - marker["started"].as_i64().unwrap_or(0) < BACKGROUND_HOLD.as_secs() as i64)
        .filter_map(|marker| marker["port"].as_u64().map(|port| port as u16))
        .collect()
}

/// `up --background`: the port is chosen here, the same `up` with `--port` runs in a process of its own, and the
/// serial is the answer at once. The emulator boots while the caller builds; `--join` gives the up's own answer.
fn up_in_background(args: &Args) -> Result<i32> {
    if args.platform.as_deref() != Some("android") {
        fail!(
            "--background is for the Android emulator: its serial is known before the boot, a simulator's UDID is not",
            "bad_option",
            "ddp up --platform android --background"
        );
    }
    let chosen = match args.port {
        Some(port) => Port { number: asked_port(port)?, _held: None },
        None => free_emulator_port()?,
    };
    let port = chosen.number;
    let serial = format!("emulator-{port}");
    let Some(dir) = background_dir() else {
        fail!("no home folder for ~/.ddp/up-background", "sdk_missing", "set HOME");
    };
    std::fs::create_dir_all(&dir).map_err(|e| failure(format!("{}: {e}", dir.display()), "io", None))?;
    let (marker, out, err) =
        (dir.join(format!("{serial}.json")), dir.join(format!("{serial}.out")), dir.join(format!("{serial}.err")));
    // This command's own words, not the process's: under `ddp mcp` and `ddp batch` those are another command's.
    let mut argv: Vec<String> = args.argv.iter().filter(|arg| *arg != "--background").cloned().collect();
    if args.port.is_none() {
        argv.extend(["--port".to_string(), port.to_string()]);
    }
    let created =
        |path: &Path| std::fs::File::create(path).map_err(|e| failure(format!("{}: {e}", path.display()), "io", None));
    let _ = std::fs::remove_file(marker.with_extension("code"));
    let mut started = json!({"port": port, "started": chrono::Utc::now().timestamp()});
    write_file(&marker, py::dumps(&started))?;
    let child = Command::new(std::env::current_exe().map_err(|e| failure(format!("ddp's own path: {e}"), "io", None))?)
        .args(&argv)
        .env(BACKGROUND_MARKER, &marker)
        .stdin(Stdio::null())
        .stdout(created(&out)?)
        .stderr(created(&err)?)
        .spawn()
        .map_err(|e| failure(format!("could not start the background up: {e}"), "boot_failed", None))?;
    started["pid"] = json!(child.id());
    write_file(&marker, py::dumps(&started))?;
    if ctx().json {
        say!(
            "{}",
            py::dumps(
                &json!({"platform": "android", "device": serial, "background": true, "join": format!("ddp up --join {serial}")})
            )
        );
    } else {
        say!("starting {serial} in the background; ddp up --join {serial} waits for it and gives its answer");
    }
    Ok(0)
}

/// `up --join <serial>`: waits for the background up's process to end, then prints what it printed, on the same
/// streams, and ends with its exit code.
fn join(device: &str) -> Result<i32> {
    let Some(marker) = background_dir().map(|dir| dir.join(format!("{device}.json"))).filter(|m| m.exists()) else {
        fail!(format!("no background up of {device}"), "not_found", "ddp devices");
    };
    let started = Instant::now();
    let mut code_since: Option<Instant> = None;
    let answered = loop {
        // The process first, then its code: one that ended in between has written it.
        let runs = read_json(&marker).and_then(|state| state["pid"].as_u64()).and_then(process_runs);
        match background_code(&marker) {
            Some(code) => {
                if runs != Some(true) || code_since.get_or_insert_with(Instant::now).elapsed() > JOIN_LAST_WORDS {
                    break code;
                }
            }
            None if !marker.exists() => {
                fail!(format!("another ddp up --join {device} took its answer"), "not_found", "ddp devices")
            }
            None if runs == Some(false) => {
                let said = last_words(&marker.with_extension("err"));
                let said = if said.is_empty() { said } else { format!(" It said:{said}") };
                forget_background(&marker);
                fail!(
                    format!("the background up of {device} ended without an answer (it was killed).{said}"),
                    "boot_failed",
                    "ddp devices says whether its emulator runs; else start it again"
                );
            }
            None => {}
        }
        if started.elapsed() > JOIN_WAIT {
            fail!(
                format!("the background up of {device} has not answered in {} minutes", JOIN_WAIT.as_secs() / 60),
                "boot_failed",
                "ddp devices"
            );
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let out = marker.with_extension("out");
    let err = marker.with_extension("err");
    let printed = std::fs::read_to_string(&out).unwrap_or_default();
    let warned = std::fs::read_to_string(&err).unwrap_or_default();
    // Its marker goes first: gone by now, the other files may have been too.
    if !marker.exists() {
        fail!(format!("another ddp up --join {device} took its answer"), "not_found", "ddp devices");
    }
    if !warned.is_empty() {
        eprint!("{warned}");
    }
    if !printed.is_empty() {
        say!("{}", printed.trim_end());
    }
    forget_background(&marker);
    Ok(answered)
}

fn forget_background(marker: &Path) {
    for extension in ["json", "out", "err", "code"] {
        let _ = std::fs::remove_file(marker.with_extension(extension));
    }
}

/// Whether a process on this machine still runs. One that ended and that nobody has waited for (a zombie, as in a
/// container whose first process reaps none) does not. None where nothing can say (Windows, no `ps`).
fn process_runs(pid: u64) -> Option<bool> {
    if cfg!(windows) {
        return None;
    }
    if cfg!(target_os = "linux") {
        // No /proc: no answer, rather than every process gone.
        Path::new("/proc/self/stat").exists().then_some(())?;
        let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else { return Some(false) };
        // "pid (name) state ...": the name may hold spaces and parentheses.
        return Some(!stat.rsplit(')').next().unwrap_or_default().trim_start().starts_with('Z'));
    }
    let listed = Command::new("ps").args(["-p", &pid.to_string(), "-o", "stat="]).output().ok()?;
    let state = String::from_utf8_lossy(&listed.stdout).trim().to_string();
    Some(!state.is_empty() && !state.starts_with('Z'))
}

fn up_or_refuse(args: &mut Args) -> Result<i32> {
    let Some(platform) = args.platform.clone() else {
        fail!("which platform?", "missing_platform", "ddp up --platform ios");
    };
    let started = Instant::now();
    let base = args.name.clone();
    let gpu = args.gpu.as_deref().map(Gpu::named);
    if gpu.is_some() && platform == "ios" {
        fail!(
            "--gpu is for the Android emulator: a simulator draws with the Mac's own",
            "bad_option",
            "ddp up --platform ios"
        );
    }
    if args.port.is_some() && platform == "ios" {
        fail!("--port is for the Android emulator: a simulator has no port", "bad_option", "ddp up --platform ios");
    }
    // Slim is the default (owner, 2026-12-09): an idle emulator with the apps on took three times the CPU, and an
    // iOS simulator with its background services on takes about four times the memory (simslim).
    let slim = !args.full;
    if args.wait_network && platform == "ios" {
        fail!(
            "--wait-network is for the Android emulator: a simulator shares the Mac's network",
            "bad_option",
            "ddp up --platform ios"
        );
    }
    if platform == "ios" && (args.guest_memory.is_some() || args.image.is_some()) {
        fail!(
            "--memory and --image are for the Android emulator: a simulator has no RAM size or system image of its own",
            "bad_option",
            "ddp up --platform ios"
        );
    }
    if args.file_backed && !gpu.is_some_and(Gpu::on_the_card) {
        fail!(
            "--file-backed needs --gpu host or vulkan: it replaces the renderer's snapshot, and only those have one",
            "bad_option",
            "ddp up --platform android --gpu vulkan --file-backed"
        );
    }
    if args.hwui.is_some() && platform == "ios" {
        fail!("--hwui is for Android: debug.hwui.renderer is its property", "bad_option", "ddp up --platform ios");
    }
    let mut device = if platform == "ios" {
        up_ios(base.as_deref(), slim.then_some(args.keep.as_deref()))?
    } else {
        let asked = Asked {
            base: base.as_deref().unwrap_or(ANDROID_BASE),
            gpu,
            cold: args.cold,
            min_free: args.min_free.as_deref(),
            hwui: args.hwui.as_deref(),
            clean: args.clean,
            slim,
            keep: args.keep.as_deref(),
            wait_network: args.wait_network,
            memory: args.guest_memory.unwrap_or(ANDROID_GUEST_MB),
            file_backed: args.file_backed,
            image: args.image,
        };
        up_android(&asked, args.port.map(asked_port).transpose()?)?
    };
    device["boot_s"] = json!(py::round_f(started.elapsed().as_secs_f64(), 1));
    // How it was asked for, so a device that died later can be started again the same way, or named with the
    // command that brings it back.
    let asked_with = [
        ("gpu", &args.gpu),
        ("install", &args.path),
        ("app", &args.app),
        ("min_free", &args.min_free),
        ("hwui", &args.hwui),
        ("keep", &args.keep),
    ];
    for (key, value) in asked_with {
        if let Some(value) = value {
            device[key] = json!(value);
        }
    }
    if let Some(memory) = args.guest_memory {
        device["memory"] = json!(memory);
    }
    if args.cold {
        device["cold"] = json!(true);
    }
    if args.clean {
        device["clean"] = json!(true);
    }
    if slim {
        device["slim"] = json!(true);
    }
    if args.wait_network {
        device["wait_network"] = json!(true);
    }
    if args.file_backed {
        device["file_backed"] = json!(true);
    }
    if let Some(port) = args.port {
        device["port"] = json!(port);
    }
    own(&device)?;
    let id = py::str(&device["device"]);
    let answer = up_answer(&device, py::round_f(started.elapsed().as_secs_f64(), 1), ctx().json);
    if !ctx().json {
        say!("{answer}");
    }
    if platform == "android" {
        // The emulator is this owner's until `down`. The port was free, so no lease that stands can be in the way.
        if let Err(no_lease) = crate::lease::take(&id, &device) {
            crate::warn!("ddp: {id} runs without a lease: {}", no_lease.message);
        }
    }

    // With --json the answer is one JSON value on stdout: what the install and the start say goes beside it.
    if ctx().json {
        crate::state::push_capture(false);
    }
    let installed = args.path.clone().map_or(Ok(()), |build| install(&platform, &id, &build));
    let started_app = args.app.clone().map_or(Ok(()), |app| start_app(&platform, &id, &app));
    if ctx().json {
        let said = crate::state::pop_capture();
        if !said.trim().is_empty() {
            crate::warn!("{}", said.trim_end());
        }
        say!("{answer}");
    }
    installed?;
    started_app?;
    if let Some(app) = args.app.clone() {
        args.device = Some(id.clone());
        args.platform = Some(platform.clone());
        if ctx().json {
            crate::state::push_capture(false);
        }
        let kept = live::session_after_start(&platform, &id, &app, ENDPOINT_PATIENCE)
            .and_then(|session| session.map_or(Ok(0), |(session, snapshot)| live::keep_session(&session, &snapshot)));
        if ctx().json {
            let said = crate::state::pop_capture();
            if !said.trim().is_empty() {
                crate::warn!("{}", said.trim_end());
            }
        }
        return kept;
    }
    Ok(0)
}

/// What `up` answers: one line, or with --json one object with the device's serial or UDID under `device`.
fn up_answer(device: &Value, seconds: f64, json: bool) -> String {
    if json {
        let mut answer = json!({"platform": device["platform"], "device": device["device"], "seconds": seconds});
        for key in [
            "boot",
            "boot_retried",
            "file_backed_base",
            "renderer",
            "hwui",
            "port",
            "off",
            "services_off",
            "services_slim",
            "slim_by",
            "network",
        ] {
            if !device[key].is_null() {
                answer[key] = device[key].clone();
            }
        }
        return py::dumps(&answer);
    }
    let draws = device["renderer"].as_str().map(|renderer| format!("; {}", drawn_with(renderer))).unwrap_or_default();
    let how = match device["boot"].as_str() {
        Some("cold") => " (cold boot)".to_string(),
        Some(snapshot) => match device["file_backed_base"].as_str() {
            Some(base) => format!(" (from the file-backed snapshot {snapshot} of {base})"),
            None => format!(" (from the snapshot {snapshot})"),
        },
        None => String::new(),
    };
    let hwui = device["hwui"].as_str().map(|hwui| format!("; debug.hwui.renderer={hwui}")).unwrap_or_default();
    let off = device["off"]
        .as_array()
        .map(|off| format!("; {} built-in apps off (--full keeps them on)", off.len()))
        .unwrap_or_default();
    let services = match (device["services_off"].as_u64(), device["services_slim"].as_u64()) {
        (Some(off), Some(slim)) if off == slim => format!("; {off} background services off (--full keeps them on)"),
        (Some(off), Some(slim)) => format!("; {off} of {slim} background services off (launchd kept the rest on)"),
        _ => device["slim_skipped"].as_str().map(|why| format!("; not slim: {why}")).unwrap_or_default(),
    };
    let network = match (device["network"].as_f64(), device["network"].as_str()) {
        (Some(waited), _) => format!("; waited {}s for the network", py::float(waited)),
        (_, Some("up")) => "; network up".to_string(),
        (_, Some("not yet")) => "; network not up yet (--wait-network waits for it)".to_string(),
        _ => String::new(),
    };
    format!(
        "up {} {} in {seconds:.1}s{how}{draws}{hwui}{off}{services}{network}",
        py::str(&device["platform"]),
        py::str(&device["device"])
    )
}

pub fn down(args: &mut Args) -> Result<i32> {
    let owned = owned_devices();
    let session = read_json(&ctx().session_file).unwrap_or(json!({}));
    let wanted: Vec<Value> = if args.full {
        owned.clone()
    } else {
        let id = args.device.clone().or_else(|| session["device"].as_str().map(String::from));
        let chosen = match id {
            Some(id) => owned.iter().find(|d| d["device"] == id.as_str()).cloned(),
            None if owned.len() == 1 => owned.first().cloned(),
            None => None,
        };
        let Some(chosen) = chosen else {
            let next = match (owned.first(), session_holding_devices()) {
                (Some(device), _) => format!("ddp down {}", py::str(&device["device"])),
                (None, Some(Some(name))) => format!("ddp down --session {name}"),
                (None, Some(None)) => "ddp down".to_string(),
                // ddp keeps what up made per folder: `up` in another folder left nothing here to read.
                (None, None) => "run ddp down in the folder where ddp up ran".to_string(),
            };
            fail!(format!("no device of ddp's own to shut down in {}", ctx().dir.display()), "not_owned", next);
        };
        vec![chosen]
    };
    for device in &wanted {
        let id = py::str(&device["device"]);
        if device["platform"] == "ios" {
            // The name check is a second lock: never delete a simulator ddp did not make.
            if !py::str(&device["name"]).starts_with(IOS_RUN_PREFIX) {
                fail!(format!("{id} is not a ddp run simulator"), "not_owned");
            }
            capture("xcrun", &["simctl", "shutdown", &id]);
            let deleted = capture("xcrun", &["simctl", "delete", &id]);
            if deleted.code != 0 && !deleted.stderr.contains("Invalid device") {
                fail!(format!("simctl delete failed: {}", deleted.stderr.trim()), "command_failed");
            }
            // launchd_sim keeps the overrides on the host, keyed by this clone's UDID: gone with the clone.
            let _ = std::fs::remove_dir_all(ios_slim::store_dir(&id));
        } else {
            // Once its process is gone, the emulator that answers on its serial is another owner's.
            let gone = emulator_runs(device) == Some(false);
            if !gone {
                // Read-only: the emulator saves nothing back to the base AVD.
                capture_within(&adb_path()?, &["-s", &id, "emu", "kill"], ADB_PATIENCE);
            }
            if crate::lease::held(&id).is_none_or(|lease| !gone || lease["pid"] == device["pid"]) {
                crate::lease::drop_lease(&id);
            }
            let forced = end_emulator_process(device);
            let held = if gone || released_by_adb(&id)? {
                ""
            } else {
                "; adb still lists it, so ddp up on its port refuses until adb lets it go"
            };
            if forced {
                say!("down android {id}: it did not stop when asked, so its process was ended{held}");
                continue;
            }
            if !held.is_empty() {
                say!("down android {id}{held}");
                continue;
            }
        }
        say!("down {} {id}", py::str(&device["platform"]));
    }
    for device in &wanted {
        let file = machine_file(&py::str(&device["device"]));
        if let Some(file) = file.filter(|file| read_json(file).is_some_and(|entry| entry["pid"] == device["pid"])) {
            let _ = std::fs::remove_file(file);
        }
    }
    change_owned(|devices| devices.retain(|device| !wanted.contains(device)))?;
    if wanted.iter().any(|d| session["device"] == d["device"]) {
        let _ = std::fs::remove_file(ctx().session_file);
    }
    Ok(0)
}

/// Another session in this folder that has devices `up` made: Some(None) is the one without --session.
fn session_holding_devices() -> Option<Option<String>> {
    let holds = |dir: &Path| {
        read_json(&dir.join("devices.json")).and_then(|v| v.as_array().map(|a| !a.is_empty())) == Some(true)
    };
    let here = ctx().dir;
    if here != Path::new(".ddp") && holds(Path::new(".ddp")) {
        return Some(None);
    }
    let sessions = std::fs::read_dir(".ddp/sessions").ok()?;
    sessions
        .flatten()
        .map(|entry| entry.path())
        .filter(|dir| *dir != here && holds(dir))
        .find_map(|dir| dir.file_name().map(|name| Some(name.to_string_lossy().into_owned())))
}

fn seconds(since: Instant) -> String {
    format!("{:.1}", since.elapsed().as_secs_f64())
}

// iOS

/// `slim` holds what `--keep` named (categories or launchd labels of `ios_slim::CATEGORIES`) when the clone boots slim.
fn up_ios(base_name: Option<&str>, slim: Option<Option<&str>>) -> Result<Value> {
    let wanted_off = match slim.map(ios_slim::wanted_off) {
        Some(Err(unknown)) => fail!(
            format!("--keep: {} is neither a category nor a service of the slim table", unknown.join(", ")),
            "bad_option",
            ios_slim::categories_text()
        ),
        Some(Ok(wanted)) => Some(wanted),
        None => None,
    };
    if !cfg!(target_os = "macos") {
        fail!(
            "iOS simulators run on a Mac only: ddp up --platform ios has to run there",
            "not_supported",
            "ddp up --platform android here, or run ddp on the Mac that has Xcode"
        );
    }
    let base_name = base_name.unwrap_or(IOS_BASE);
    let base = match find_simulator(base_name)? {
        Some(found) => found,
        None if base_name == IOS_BASE => make_ios_base(base_name)?,
        None => fail!(
            format!("no simulator named {base_name}"),
            "unknown_base",
            "xcrun simctl list devices lists them; without --base ddp makes and uses its own"
        ),
    };
    if base.1 != "Shutdown" {
        fail!(
            format!("the base simulator {base_name} is {}; a clone needs it shut down", base.1),
            "base_busy",
            format!("xcrun simctl shutdown {}", base.0)
        );
    }
    let name = format!("{IOS_RUN_PREFIX}{}", now_ms() as u64);
    let cloned = capture("xcrun", &["simctl", "clone", &base.0, &name]);
    let id = cloned.stdout.trim().to_string();
    if cloned.code != 0 || id.is_empty() {
        fail!(format!("simctl clone failed: {}", cloned.stderr.trim()), "command_failed");
    }
    let mut device = json!({"platform": "ios", "device": id, "name": name, "base": base_name});
    // The base stays stock; only the clone is slimmed, before its first boot, so a change of --keep costs no base.
    let runtime = wanted_off.as_ref().map(|_| runtime_of(&id).as_deref().and_then(ios_slim::runtime_version));
    let persists = runtime.flatten().is_some_and(ios_slim::persists_overrides);
    if let (Some(wanted), true) = (&wanted_off, persists) {
        if let Err(error) = ios_slim::write_store(&id, wanted) {
            crate::warn!(
                "ddp: {}: could not write the clone's overrides ({error}); slimming it after the boot",
                ios_slim::HOOK
            );
        }
    }
    let booted = boot_ios(&id).and_then(|()| match &wanted_off {
        Some(wanted) if persists => slim_booted_ios(&id, wanted).map(|held| {
            if let Some((off, by)) = held {
                device["services_off"] = json!(off);
                device["services_slim"] = json!(wanted.len());
                device["slim_by"] = json!(by);
            }
        }),
        Some(_) => {
            let version = runtime.flatten().map(|(major, minor)| format!("iOS {major}.{minor}"));
            let why = format!(
                "{} keeps launchd overrides only until the next boot; slim needs iOS 18.5 or newer",
                version.unwrap_or_else(|| "this runtime".into())
            );
            device["slim_skipped"] = json!(why);
            Ok(())
        }
        None => Ok(()),
    });
    if let Err(reason) = booted {
        capture("xcrun", &["simctl", "shutdown", &id]);
        capture("xcrun", &["simctl", "delete", &id]);
        let _ = std::fs::remove_dir_all(ios_slim::store_dir(&id));
        return Err(reason);
    }
    Ok(device)
}

/// How many of `wanted` launchd holds disabled on the booted clone, read back from it, and how they got there. When
/// the runtime ignored the overrides written before the boot, each missing one goes through launchctl and the clone
/// boots once more, so the services that already started stop. None when launchd did not say: the simulator booted, so
/// it is kept, and how slim it is stays unknown.
fn slim_booted_ios(id: &str, wanted: &BTreeSet<&str>) -> Result<Option<(usize, &'static str)>> {
    let held = || {
        launchd_disabled(id)
            .inspect_err(|unread| {
                crate::warn!(
                    "ddp: {}: {}; {id} runs, and how many background services are off is unknown",
                    ios_slim::HOOK,
                    unread.message
                );
            })
            .ok()
    };
    let Some(disabled) = held() else { return Ok(None) };
    let missing: Vec<&str> = wanted.iter().copied().filter(|label| !disabled.contains(*label)).collect();
    if missing.is_empty() {
        return Ok(Some((wanted.len(), "overrides")));
    }
    crate::warn!(
        "ddp: {}: launchd did not take {} of {} overrides written before the boot; turning them off with launchctl and booting again",
        ios_slim::HOOK,
        missing.len(),
        wanted.len()
    );
    for label in &missing {
        capture("xcrun", &["simctl", "spawn", id, "launchctl", "disable", &format!("system/{label}")]);
    }
    capture("xcrun", &["simctl", "shutdown", id]);
    boot_ios(id)?;
    Ok(held().map(|disabled| (wanted.iter().filter(|label| disabled.contains(**label)).count(), "launchctl")))
}

/// `ddp doctor`: the overrides file of a booted simulator says what launchd holds. A simulator that never had a
/// service turned off has no file, and that is an answer too.
pub fn launchd_overrides_answer(udid: &str) -> Result<()> {
    let Some(stored) = ios_slim::store_disabled(udid) else { return Ok(()) };
    let disabled = launchd_disabled(udid)?;
    let missing = stored.iter().filter(|label| !disabled.contains(*label)).count();
    if missing > 0 {
        fail!(
            format!(
                "{}: launchd does not hold {missing} of the {} services the file has off",
                ios_slim::HOOK,
                stored.len()
            ),
            "hook_failed",
            format!("ddp doctor {udid}")
        );
    }
    Ok(())
}

/// The labels `launchctl print-disabled system` shows off. Right after a boot launchd_sim refuses spawns for a few
/// seconds ("Domain is tearing down"), so a failed read is tried again before it counts.
fn launchd_disabled(id: &str) -> Result<BTreeSet<String>> {
    let read = || capture("xcrun", &["simctl", "spawn", id, "launchctl", "print-disabled", "system"]);
    let mut output = read();
    for wait in [1, 2, 4, 8] {
        if output.code == 0 {
            break;
        }
        std::thread::sleep(Duration::from_secs(wait));
        output = read();
    }
    if output.code != 0 {
        fail!(format!("launchctl print-disabled failed on {id}: {}", output.stderr.trim()), "command_failed");
    }
    Ok(ios_slim::parse_disabled(&output.stdout))
}

/// The runtime identifier `simctl list` files the simulator under (com.apple.CoreSimulator.SimRuntime.iOS-26-0).
fn runtime_of(id: &str) -> Option<String> {
    let listed: Value = serde_json::from_str(&capture("xcrun", &["simctl", "list", "devices", "-j"]).stdout).ok()?;
    listed["devices"]
        .as_object()?
        .iter()
        .find(|(_, list)| list.as_array().is_some_and(|devices| devices.iter().any(|d| d["udid"] == id)))
        .map(|(runtime, _)| runtime.clone())
}

/// (udid, state) of the simulator with that name.
fn find_simulator(name: &str) -> Result<Option<(String, String)>> {
    let listed = capture("xcrun", &["simctl", "list", "devices", "-j"]);
    let devices: Value = serde_json::from_str(&listed.stdout)
        .map_err(|_| failure("simctl list failed", "command_failed", Some("xcode-select -p")))?;
    let found = devices["devices"]
        .as_object()
        .into_iter()
        .flat_map(|runtimes| runtimes.values())
        .flat_map(|list| list.as_array().cloned().unwrap_or_default())
        .find(|d| d["name"] == name && d["isAvailable"] != false);
    Ok(found.map(|d| (py::str(&d["udid"]), py::str(&d["state"]))))
}

/// The newest available iOS runtime with its newest iPhone, booted once and shut down so clones start warm.
fn make_ios_base(name: &str) -> Result<(String, String)> {
    let runtimes: Value = serde_json::from_str(&capture("xcrun", &["simctl", "list", "runtimes", "-j"]).stdout)
        .map_err(|_| failure("simctl list failed", "command_failed", None))?;
    let runtime = runtimes["runtimes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["platform"] == "iOS" && r["isAvailable"] == true)
        .max_by_key(|r| version_key(&py::str(&r["version"])));
    let Some(runtime) = runtime else {
        fail!("no iOS runtime installed", "no_runtime", "xcodebuild -downloadPlatform iOS");
    };
    let iphone = runtime["supportedDeviceTypes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| t["productFamily"] == "iPhone")
        .max_by_key(|t| {
            let name = py::str(&t["name"]);
            (version_key(&py::str(&t["minRuntimeVersionString"])), name.ends_with(" Pro"), name)
        });
    let Some(iphone) = iphone else {
        fail!("the iOS runtime lists no iPhone", "no_runtime");
    };
    let created = capture(
        "xcrun",
        &["simctl", "create", name, &py::str(&iphone["identifier"]), &py::str(&runtime["identifier"])],
    );
    let id = created.stdout.trim().to_string();
    if created.code != 0 || id.is_empty() {
        fail!(format!("simctl create failed: {}", created.stderr.trim()), "command_failed");
    }
    progress!(
        "made the base simulator {name} ({}, iOS {}), booting it once",
        py::str(&iphone["name"]),
        py::str(&runtime["version"])
    );
    boot_ios(&id)?;
    capture("xcrun", &["simctl", "shutdown", &id]);
    Ok((id, "Shutdown".into()))
}

fn version_key(version: &str) -> Vec<u32> {
    version.split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

fn boot_ios(id: &str) -> Result<()> {
    let booted = capture("xcrun", &["simctl", "boot", id]);
    if booted.code != 0 && !booted.stderr.contains("current state: Booted") {
        fail!(format!("simctl boot failed: {}", booted.stderr.trim()), "boot_failed");
    }
    // bootstatus -b waits until the device finished booting, not only until launchd runs.
    let ready = capture("xcrun", &["simctl", "bootstatus", id, "-b"]);
    if ready.code != 0 {
        fail!(format!("simulator did not finish booting: {}", ready.stderr.trim()), "boot_failed");
    }
    Ok(())
}

// Android

fn sdk_tool(relative: &str) -> Result<String> {
    for variable in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Ok(sdk) = std::env::var(variable) {
            let tool = Path::new(&sdk).join(relative);
            if tool.exists() {
                return Ok(tool.display().to_string());
            }
        }
    }
    fail!(format!("{relative} not found"), "sdk_missing", "set ANDROID_HOME to the Android SDK")
}

fn avd_exists(name: &str) -> Result<bool> {
    let listed = capture(&sdk_tool("emulator/emulator")?, &["-list-avds"]);
    Ok(listed.stdout.lines().any(|line| line.trim() == name))
}

/// What `ddp up --gpu` asks the emulator to draw with.
#[derive(Clone, Copy, PartialEq)]
enum Gpu {
    /// The machine's graphics card through OpenGL (`-gpu host`).
    Host,
    /// The machine's graphics card through Vulkan, the guest's OpenGL on ANGLE (`-gpu host -feature GuestAngle,Vulkan`).
    Vulkan,
    /// The emulator's own renderer on the CPU (`-gpu swiftshader_indirect`).
    Software,
}

impl Gpu {
    fn named(name: &str) -> Gpu {
        match name {
            "host" => Gpu::Host,
            "vulkan" => Gpu::Vulkan,
            _ => Gpu::Software,
        }
    }

    /// The emulator's arguments for it. With Vulkan the emulator saves and loads a snapshot only when asked to with
    /// VulkanSnapshots (`avd snapshot save` answers `UNSUPPORTED_VK_APP` without it); a cold boot leaves that out.
    fn emulator_arguments(self, with_snapshot: bool) -> &'static [&'static str] {
        match (self, with_snapshot) {
            (Gpu::Host, _) => &["-gpu", "host"],
            (Gpu::Vulkan, true) => &["-gpu", "host", "-feature", "GuestAngle,Vulkan,VulkanSnapshots"],
            (Gpu::Vulkan, false) => &["-gpu", "host", "-feature", "GuestAngle,Vulkan"],
            (Gpu::Software, _) => &["-gpu", "swiftshader_indirect"],
        }
    }

    /// The snapshot of the base that holds this renderer. The base's own (quickboot) snapshot holds the renderer the
    /// emulator chose by itself, so a run on the card cannot start from that one.
    fn snapshot(self) -> Option<&'static str> {
        match self {
            Gpu::Host => Some("ddp_host"),
            Gpu::Vulkan => Some("ddp_vulkan"),
            Gpu::Software => None,
        }
    }

    /// The base of its own that `--file-backed` boots on this renderer: the emulator maps a snapshot's RAM from a file
    /// only for a base's quickboot snapshot, never for a named one, so the renderer's state needs a base to hold it.
    fn base_of(self, base: &str) -> String {
        let renderer = match self {
            Gpu::Host => "host",
            Gpu::Vulkan => "vulkan",
            Gpu::Software => "software",
        };
        format!("{base}_{renderer}")
    }

    fn on_the_card(self) -> bool {
        self != Gpu::Software
    }
}

/// Renderers that draw on the CPU, by the names they give themselves.
const SOFTWARE_RENDERERS: [&str; 4] = ["SwiftShader", "llvmpipe", "softpipe", "Software Rasterizer"];

fn draws_in_software(renderer: &str) -> bool {
    SOFTWARE_RENDERERS.iter().any(|name| renderer.contains(name))
}

/// "draws with <renderer>", marked when it is a software renderer, so a silent fallback from the graphics card shows.
pub fn drawn_with(renderer: &str) -> String {
    let software = if draws_in_software(renderer) { " (software, not the graphics card)" } else { "" };
    format!("draws with {renderer}{software}")
}

/// What the device composes its screen with, as SurfaceFlinger names it (`GLES: vendor, renderer, version`). An
/// emulator's renderer is a translator around the one that draws: `Android Emulator OpenGL ES Translator (<that one>)`.
/// None when SurfaceFlinger prints no such line (a Vulkan render engine): unknown, never a guess.
pub fn android_renderer(adb: &str, device: &str) -> Option<String> {
    let dump = capture_within(adb, &["-s", device, "shell", "dumpsys", "SurfaceFlinger"], ADB_PATIENCE)?.stdout;
    renderer_in(&dump)
}

fn renderer_in(surface_flinger: &str) -> Option<String> {
    const TRANSLATOR: &str = "Android Emulator OpenGL ES Translator (";
    let line = surface_flinger.lines().find_map(|line| line.strip_prefix("GLES: "))?;
    let renderer = line.split(", ").nth(1)?.trim();
    let drawn_by = renderer.strip_prefix(TRANSLATOR).and_then(|inner| inner.strip_suffix(')')).unwrap_or(renderer);
    (!drawn_by.is_empty()).then(|| drawn_by.to_string())
}

/// How an Android emulator was asked for. Its device entry keeps this, so a restart boots the same one.
struct Asked<'a> {
    base: &'a str,
    gpu: Option<Gpu>,
    cold: bool,
    min_free: Option<&'a str>,
    /// `debug.hwui.renderer`, what the apps in the guest draw with.
    hwui: Option<&'a str>,
    /// End the idle Gradle daemons when memory is short.
    clean: bool,
    /// Turn the built-in apps off after the boot.
    slim: bool,
    /// What `slim` leaves on, comma separated: categories of `android_slim` or packages.
    keep: Option<&'a str>,
    /// Return only once the guest has a network address of its own.
    wait_network: bool,
    /// The guest's RAM in MB.
    memory: u32,
    /// Boot from the renderer's own base, whose snapshot RAM the emulator maps from a file.
    file_backed: bool,
    /// The API level of the system image the base is made from, or has to be on.
    image: Option<u32>,
}

/// Boots the emulator on a free port of ddp's range, or on the port given (an emulator of ddp's being started again).
fn up_android(asked: &Asked, port: Option<u16>) -> Result<Value> {
    let Asked {
        base: base_name,
        gpu,
        cold,
        min_free,
        hwui,
        clean,
        slim,
        keep,
        wait_network,
        memory,
        file_backed,
        image,
    } = *asked;
    // Before the memory guard and the boot: a mistyped --keep costs nothing.
    let wanted_off = match slim.then(|| android_slim::wanted_off(keep)) {
        Some(Err(unknown)) => fail!(
            format!("--keep: {} is neither a category nor an app of the slim table", unknown.join(", ")),
            "bad_option",
            android_slim::categories_text()
        ),
        Some(Ok(wanted)) => Some(wanted),
        None => None,
    };
    let display = if gpu == Some(Gpu::Host) { host_display()? } else { None };
    crate::memory::guard(base_name, u64::from(memory), min_free, clean)?;
    // Making a base or a snapshot takes a writable boot, beside which the emulator starts no other: a second up waits
    // here, then finds it made.
    let preparing = avd_lock(base_name);
    let mut remade_quickboot = false;
    if !avd_exists(base_name)? {
        // Only ddp's own base is made on first use: a mistyped --base must not cost a new AVD and a boot.
        if base_name != ANDROID_BASE {
            fail!(
                format!("no AVD named {base_name}"),
                "unknown_base",
                "emulator -list-avds lists them; without --base ddp makes and uses its own"
            );
        }
        make_android_base(base_name, image)?;
        remade_quickboot = true;
    } else if let Some(asked_level) = image {
        // Silent when the config cannot be read: only a level ddp has read is refused.
        if let Some(base_level) = avd_image_level(base_name).filter(|level| *level != asked_level) {
            fail!(
                format!("{base_name} is on android-{base_level}, not android-{asked_level}"),
                "base_image",
                format!("ddp up --platform android --base <an AVD on android-{asked_level}>, or without --image")
            );
        }
    }
    let on_the_card = gpu.filter(|gpu| gpu.on_the_card());
    let file_backed_base = match on_the_card.filter(|_| file_backed && !cold) {
        Some(gpu) => {
            let renderer_base = gpu.base_of(base_name);
            match ready_file_backed_base(base_name, &renderer_base, gpu, memory, display.as_ref()) {
                Ok(()) => Some(renderer_base),
                Err(not_made) => {
                    crate::warn!(
                        "ddp: no file-backed base {renderer_base}, so the usual snapshot: {}",
                        not_made.message
                    );
                    None
                }
            }
        }
        None => None,
    };
    let mut snapshot = on_the_card.and_then(Gpu::snapshot).filter(|_| !cold && file_backed_base.is_none());
    if let (Some(gpu), Some(name)) = (on_the_card, snapshot) {
        if !has_snapshot(base_name, name) {
            // Saving a snapshot takes a writable boot, which the emulator refuses while any emulator of the base runs,
            // read-only ones included: not tried then, so the boot goes cold at once.
            let made = if avd_runs(base_name) == Some(true) {
                Err(failure(
                    format!("another emulator of {base_name} is running, and only a boot with {base_name} to itself saves one; the next up with {base_name} free makes it"),
                    "snapshot_failed",
                    None,
                ))
            } else {
                make_snapshot(base_name, gpu, name, memory, display.as_ref())
            };
            // Without its snapshot the run still starts, cold as before.
            if let Err(not_made) = made {
                crate::warn!("ddp: no snapshot {name} of {base_name}, so a cold boot: {}", not_made.message);
                snapshot = None;
            }
        }
    }
    // ddp's own base boots from its quickboot snapshot when no renderer is asked for. Gone (an up removed one the
    // emulator turned down), it is saved again, at the default guest size only: an up with another --memory boots cold
    // and leaves it to the others.
    let quickboots = base_name == ANDROID_BASE && gpu.is_none() && !cold && memory == ANDROID_GUEST_MB;
    let can_save = quickboots
        && !remade_quickboot
        && !has_snapshot(base_name, QUICKBOOT_SNAPSHOT)
        && avd_folder(base_name).is_some_and(|folder| folder.is_dir() && !folder.join(NO_QUICKBOOT_MARK).exists());
    if can_save {
        let not_made = match avd_runs(base_name) {
            Some(false) => save_quickboot(base_name, memory).err().map(|failed| failed.message),
            Some(true) => {
                Some(format!("another emulator of {base_name} is running, and only a boot with it to itself saves one"))
            }
            None => None,
        };
        if let Some(why) = not_made {
            crate::warn!("ddp: no quickboot snapshot of {base_name}, so a cold boot: {why}");
        }
    }
    drop(preparing);
    let chosen = match port {
        Some(number) => Port { number, _held: None },
        None => free_emulator_port()?,
    };
    let port = chosen.number;
    let serial = format!("emulator-{port}");
    let boot_avd = file_backed_base.as_deref().unwrap_or(base_name);
    let from_a_snapshot = snapshot.is_some() || file_backed_base.is_some();
    let mut arguments = vec!["-read-only"];
    arguments.extend(gpu.map(|gpu| gpu.emulator_arguments(from_a_snapshot)).unwrap_or_default());
    match snapshot {
        Some(name) => arguments.extend(["-snapshot", name, "-no-snapshot-save"]),
        // The renderer's base boots from its own quickboot snapshot, the one the emulator can map from a file.
        None if file_backed_base.is_some() => arguments.push("-no-snapshot-save"),
        // The base's own snapshot holds the renderer it was saved with: on the card without one, the boot is cold.
        None if cold || on_the_card.is_some() => arguments.push("-no-snapshot"),
        None => {}
    }
    let start =
        || start_emulator(boot_avd, port, memory, &arguments, gpu, display.as_ref(), file_backed_base.is_some());
    let mut emulator = start()?;
    let adb = adb_path()?;
    let mut retried = false;
    if let Err(died) = wait_android_boot(&serial, &mut emulator) {
        // The emulator 37.3.10 crashed once in qemu (SIGSEGV) on a cold Vulkan boot beside another (mb-g0ub3); a crash
        // is the emulator's, not the guest's, so one more try, said on stderr. An exit with a code is not retried.
        // Nor is one ddp itself ended, after the boot timeout or without its renderer.
        if died.code != "emulator_died" || !ended_by_signal(&mut emulator) {
            return Err(died);
        }
        let kept_log = emulator.log_file.with_extension("died.log");
        let _ = std::fs::rename(&emulator.log_file, &kept_log);
        crate::warn!(
            "ddp: the emulator ended by a signal before {serial} booted, so it is started once more (its log: {})",
            kept_log.display()
        );
        wait_until_port_is_free(port);
        emulator = start()?;
        wait_android_boot(&serial, &mut emulator)?;
        retried = true;
    }
    let said = std::fs::read_to_string(&emulator.log_file).unwrap_or_default();
    let loaded = loaded_snapshot(&said);
    let has_quickboot = file_backed_base.is_some() || (quickboots && has_snapshot(base_name, QUICKBOOT_SNAPSHOT));
    let expected = snapshot.or(has_quickboot.then_some(QUICKBOOT_SNAPSHOT));
    if let Some(name) = expected.filter(|name| loaded.as_deref() != Some(name)) {
        // The emulator turns a snapshot down when it or the driver changed since. Removed, so the next up makes it again.
        if let Some(folder) = avd_folder(boot_avd) {
            let _ = std::fs::remove_dir_all(folder.join("snapshots").join(name));
        }
        crate::warn!("ddp: the emulator did not load the snapshot {name}, so this was a cold boot; the next up makes the snapshot again");
    }
    let renderer = android_renderer(&adb, &serial).or_else(|| vulkan_device(&said));
    // The emulator falls back to software without a word when it cannot reach the card.
    if let (Some(_), Some(renderer)) = (on_the_card, renderer.as_deref().filter(|r| draws_in_software(r))) {
        capture(&adb, &["-s", &serial, "emu", "kill"]);
        fail!(
            format!("asked for the graphics card, but {serial} {}; it is shut down again", drawn_with(renderer)),
            "gpu_fallback",
            "ddp up --platform android --gpu software, or start it from a session with a display and a working driver"
        );
    }
    let mut device = json!({"platform": "android", "device": serial, "name": base_name, "base": base_name,
        "pid": emulator.process.id(), "log": emulator.log_file.display().to_string(),
        "boot": loaded.unwrap_or_else(|| "cold".into())});
    if let Some(renderer_base) = &file_backed_base {
        device["file_backed_base"] = json!(renderer_base);
    }
    if retried {
        device["boot_retried"] = json!(true);
    }
    if let Some(renderer) = renderer {
        device["renderer"] = json!(renderer);
    }
    // Written down while it runs: once the process is gone nothing says which images were its own.
    emulator.note_temp_images();
    let images: Vec<String> = emulator.temp_images.iter().map(|image| image.display().to_string()).collect();
    if !images.is_empty() {
        device["temp"] = json!(images);
    }
    if let Some(hwui) = hwui {
        // A property of the running system: the apps started from now on read it. Believed only when read back.
        const PROPERTY: &str = "debug.hwui.renderer";
        capture(&adb, &["-s", &serial, "shell", "setprop", PROPERTY, hwui]);
        let now = capture(&adb, &["-s", &serial, "shell", "getprop", PROPERTY]).stdout;
        if now.trim() != hwui {
            capture(&adb, &["-s", &serial, "emu", "kill"]);
            fail!(
                format!("{serial} did not take {PROPERTY}={hwui} (it reads '{}'); it is shut down again", now.trim()),
                "property_not_set"
            );
        }
    }
    if let Some(wanted) = &wanted_off {
        device["off"] = json!(turn_built_in_apps_off(&adb, &serial, wanted));
    }
    // Without --wait-network one look, so the caller knows: many apps' tests need no network, and the wait costs
    // about 8 s on every boot and every restart.
    let patience = if wait_network { NETWORK_PATIENCE } else { Duration::ZERO };
    device["network"] = match wait_for_network(&adb, &serial, patience) {
        Some(waited) if wait_network => json!(py::round_f(waited.as_secs_f64(), 1)),
        Some(_) => json!("up"),
        None => {
            if wait_network {
                crate::warn!(
                    "ddp: {serial} has no network after {}s: a call to the host (10.0.2.2) or the internet fails until it comes",
                    NETWORK_PATIENCE.as_secs()
                );
            }
            json!("not yet")
        }
    };
    Ok(device)
}

/// How long `up --wait-network` waits for the guest's network. From the snapshot it came 6.7 to 15 s after the boot
/// was complete (2026-12-09, five boots); a call made before it got a ConnectException.
const NETWORK_PATIENCE: Duration = Duration::from_secs(30);

/// Waits until the guest has an IPv4 address of its own (eth0 or wlan0, not loopback). Returns how long that took, or
/// None when it did not come within `patience`.
fn wait_for_network(adb: &str, serial: &str, patience: Duration) -> Option<Duration> {
    let started = Instant::now();
    loop {
        let addresses = capture(adb, &["-s", serial, "shell", "ip", "-4", "-o", "addr", "show", "scope", "global"]);
        if addresses.stdout.contains("inet ") {
            return Some(started.elapsed());
        }
        if started.elapsed() >= patience {
            return None;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Turns the apps of `wanted` this image has off for the user (`pm disable-user`). Returns the ones the package
/// manager then lists as off: an app the image lacks, or one that refused, is not named.
fn turn_built_in_apps_off(adb: &str, serial: &str, wanted: &BTreeSet<&str>) -> Vec<String> {
    let shell = |words: &[&str]| capture(adb, &[&["-s", serial, "shell"][..], words].concat()).stdout;
    let listed = |flag: &str| -> Vec<String> {
        shell(&["pm", "list", "packages", flag])
            .lines()
            .filter_map(|line| line.trim().strip_prefix("package:").map(String::from))
            .collect()
    };
    let installed = listed("-e");
    let wanted: Vec<&str> = wanted.iter().copied().filter(|package| installed.iter().any(|on| on == package)).collect();
    if wanted.is_empty() {
        return Vec::new();
    }
    // One shell for all of them: one adb round trip, not twenty.
    let script: Vec<String> = wanted.iter().map(|package| format!("pm disable-user --user 0 {package}")).collect();
    shell(&[&script.join("; ")]);
    let off = listed("-d");
    wanted.into_iter().filter(|package| off.iter().any(|now| now == package)).map(String::from).collect()
}

/// Whether `ddp up` made this emulator in this folder, so ddp knows how to start it again.
pub fn can_restart(id: &str) -> bool {
    owned_devices().iter().any(|device| device["device"] == id && device["platform"] == "android")
}

/// Starts an emulator `ddp up` made again after it died or froze: what is left of the old one is ended, and a new one
/// boots on the same port, the way the first was asked for. A fresh device: nothing that was installed is on it.
pub fn restart(id: &str) -> Result<()> {
    // Two shards can lose their emulators at the same moment: one boot at a time.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let old = owned_devices().into_iter().find(|device| device["device"] == id && device["platform"] == "android");
    let port = id.strip_prefix("emulator-").and_then(|port| port.parse::<u16>().ok());
    let (Some(old), Some(port)) = (old, port) else {
        fail!(format!("{id} is not an emulator ddp up made in {}", ctx().dir.display()), "not_owned");
    };
    // Once its process is gone, what answers on its serial is another owner's emulator.
    if emulator_runs(&old) != Some(false) {
        capture_within(&adb_path()?, &["-s", id, "emu", "kill"], ADB_PATIENCE);
    }
    end_emulator_process(&old);
    wait_until_port_is_free(port);
    let asked = Asked {
        base: old["base"].as_str().unwrap_or(ANDROID_BASE),
        gpu: old["gpu"].as_str().map(Gpu::named),
        cold: old["cold"] == true,
        // The bar a first boot asked for may hold room for other emulators too; this one's own is freed by now, so a
        // restart asks only for itself (the AVD's RAM and headroom). A boot asked with no bar keeps none.
        min_free: old["min_free"].as_str().filter(|bar| crate::memory::no_bar(bar)),
        hwui: old["hwui"].as_str(),
        clean: old["clean"] == true,
        slim: old["slim"] == true,
        keep: old["keep"].as_str(),
        wait_network: old["wait_network"] == true,
        memory: old["memory"].as_u64().and_then(|memory| u32::try_from(memory).ok()).unwrap_or(ANDROID_GUEST_MB),
        file_backed: old["file_backed"] == true,
        // The base was there for the first boot, and on the level asked for then.
        image: None,
    };
    let mut fresh = up_android(&asked, Some(port))?;
    // The boot the phases name stays the one `ddp up` did: a restart's time is counted where it happens.
    for key in [
        "gpu",
        "install",
        "app",
        "min_free",
        "hwui",
        "cold",
        "clean",
        "slim",
        "keep",
        "wait_network",
        "memory",
        "file_backed",
        "port",
        "boot_s",
    ] {
        if !old[key].is_null() {
            fresh[key] = old[key].clone();
        }
    }
    own(&fresh)?;
    if let Err(no_lease) = crate::lease::take(id, &fresh) {
        crate::warn!("ddp: {id} runs without a lease: {}", no_lease.message);
    }
    Ok(())
}

/// The X display an emulator on the graphics card draws through, when this process has none: the emulator needs
/// one even with no window. On Linux only; elsewhere the emulator reaches the card by itself.
struct Display {
    name: String,
    authority: Option<PathBuf>,
}

fn host_display() -> Result<Option<Display>> {
    if !cfg!(target_os = "linux") || std::env::var_os("DISPLAY").is_some_and(|display| !display.is_empty()) {
        return Ok(None);
    }
    let mut numbers: Vec<u32> = std::fs::read_dir("/tmp/.X11-unix")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|socket| socket.file_name().to_string_lossy().strip_prefix('X')?.parse().ok())
        .collect();
    numbers.sort_unstable();
    let Some(number) = numbers.first() else {
        fail!(
            "the graphics card needs a display: DISPLAY is not set and no X server runs here (/tmp/.X11-unix)",
            "no_display",
            "ddp up --platform android --gpu software"
        );
    };
    let authority = std::env::var_os("XAUTHORITY")
        .is_none()
        .then(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".Xauthority"));
    Ok(Some(Display { name: format!(":{number}"), authority: authority.filter(|file| file.exists()) }))
}

/// Whether no emulator holds this console port and nothing listens on it or on its adb port (port + 1).
fn port_is_free(attached: &str, port: u16) -> bool {
    !attached.contains(&format!("emulator-{port}"))
        && TcpListener::bind(("127.0.0.1", port)).is_ok()
        && TcpListener::bind(("127.0.0.1", port + 1)).is_ok()
}

/// `up --port`: a port the caller chose, for a machine where each team keeps to its own. The emulator takes even
/// console ports from 5554 to 5682 only.
fn asked_port(port: u16) -> Result<u16> {
    if !port.is_multiple_of(2) || !(5554..=5682).contains(&port) {
        fail!(
            format!("--port {port} is no emulator console port"),
            "bad_value",
            "an even port from 5554 to 5682: --port 5554"
        );
    }
    if kept_ports().contains(&port) {
        fail!(
            format!("port {port} is kept for people on this machine (~/.ddp/kept-ports)"),
            "port_kept",
            "ddp up without --port takes a free one from 5560"
        );
    }
    let is_that_background_up = std::env::var_os(BACKGROUND_MARKER).is_some();
    if !is_that_background_up && ports_starting().contains(&port) {
        fail!(
            format!("port {port} is taken: a background up is starting emulator-{port}"),
            "port_taken",
            format!("ddp up --join emulator-{port}")
        );
    }
    if !port_is_free(&capture(&adb_path()?, &["devices"]).stdout, port) {
        fail!(
            format!("port {port} is taken: emulator-{port} runs, or something listens on {port} or {}", port + 1),
            "port_taken",
            "ddp devices"
        );
    }
    Ok(port)
}

/// Without -lowram the emulator raises a guest under 2560 MB to 2560 ("Increasing RAM size to 2560MB"). -lowram
/// lifts only that floor: the guest's ro.config.low_ram stays unset, so Android's low-RAM rules stay off.
fn guest_memory_arguments(guest_mb: u32) -> [String; 3] {
    ["-lowram".to_string(), "-memory".to_string(), guest_mb.to_string()]
}

/// A console port ddp chose, locked while its emulator starts: another up running now chooses the next one.
struct Port {
    number: u16,
    _held: Option<std::fs::File>,
}

/// The lowest even console port in ddp's range that no emulator holds, nobody keeps, and nothing listens on (port and
/// port + 1).
fn free_emulator_port() -> Result<Port> {
    let attached = capture(&adb_path()?, &["devices"]).stdout;
    // A background up's emulator may not be listed yet: its port is taken all the same.
    let taken = [ports_starting(), kept_ports()].concat();
    let free = ANDROID_PORTS.step_by(2).filter(|port| !taken.contains(port)).find_map(|number| {
        let held = lock_file(&format!("port-{number}"));
        if held.as_ref().is_some_and(|file| matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock))) {
            return None;
        }
        port_is_free(&attached, number).then_some(Port { number, _held: held })
    });
    match free {
        Some(port) => Ok(port),
        None => fail!("no free emulator port between 5560 and 5680", "no_port", "ddp down --all"),
    }
}

fn start_emulator(
    avd: &str,
    port: u16,
    guest_mb: u32,
    arguments: &[&str],
    gpu: Option<Gpu>,
    display: Option<&Display>,
    file_backed: bool,
) -> Result<Emulator> {
    let mut command = Command::new(sdk_tool("emulator/emulator")?);
    if file_backed {
        // The emulator 37 turns QuickbootFileBacked off by itself ("disabled due to stability issues") unless told.
        command.env("ANDROID_EMU_FORCE_QUICKBOOT_FILE_BACKED", "1");
    }
    command.args(["-avd", avd, "-port", &port.to_string(), "-no-window", "-no-audio", "-no-boot-anim"]);
    command.args(guest_memory_arguments(guest_mb));
    command.args(arguments);
    // Vulkan needs no display, and it is started the way it was measured to hold: without one.
    if gpu == Some(Gpu::Vulkan) && cfg!(target_os = "linux") {
        command.env_remove("DISPLAY");
    }
    if let Some(display) = display {
        command.env("DISPLAY", &display.name);
        if let Some(authority) = &display.authority {
            command.env("XAUTHORITY", authority);
        }
    }
    // What the emulator says while it starts is the only word on why a boot failed.
    let log_file = emulator_log(port);
    let log = std::fs::create_dir_all(ctx().dir).and_then(|_| std::fs::File::create(&log_file));
    let (out, err) = match log.and_then(|file| Ok((file.try_clone()?, file))) {
        Ok((out, err)) => (Stdio::from(out), Stdio::from(err)),
        Err(_) => (Stdio::null(), Stdio::null()),
    };
    command.stdin(Stdio::null()).stdout(out).stderr(err);
    let process =
        command.spawn().map_err(|e| failure(format!("could not start the emulator: {e}"), "boot_failed", None))?;
    Ok(Emulator { process, log_file, temp_images: Vec::new() })
}

/// What the emulator writes when it gives up on drawing; it does not end by itself then.
const NO_RENDERER: &str = "Could not start renderer";

/// The emulator process `up` started and the file its own output goes to.
struct Emulator {
    process: Child,
    log_file: PathBuf,
    /// Its overlays in the temp folder, noted while it boots: one that dies before the boot ends leaves them, and once
    /// its process is gone nothing else says which were its own.
    temp_images: Vec<PathBuf>,
}

impl Emulator {
    fn note_temp_images(&mut self) {
        self.temp_images.extend(held_temp_images(self.process.id()));
        self.temp_images.sort();
        self.temp_images.dedup();
    }

    /// Removes the overlays noted for it, only once its process has ended.
    fn remove_temp_images_once_ended(&mut self) {
        if matches!(self.process.try_wait(), Ok(Some(_))) {
            for image in self.temp_images.drain(..) {
                let _ = std::fs::remove_file(image);
            }
        }
    }
}

fn emulator_log(port: u16) -> PathBuf {
    ctx().dir.join(format!("emulator-{port}.log"))
}

/// Whether the emulator's log says its OpenGL context on the host was lost: the X server's error, then EGL's.
fn lost_gl_context(device: &Value) -> bool {
    let log = device["log"].as_str().and_then(|log| std::fs::read_to_string(log).ok()).unwrap_or_default();
    ["GLXBadContextTag", "eglMakeCurrent failed"].iter().any(|line| log.contains(line))
}

/// The last lines the emulator wrote, for a boot that failed or an emulator that died.
fn last_words(log_file: &Path) -> String {
    last_words_of(&std::fs::read_to_string(log_file).unwrap_or_default())
}

/// Its last five lines, and above them the last watchdog line when they do not hold it: a dying emulator keeps writing
/// INFO lines after the one that says a thread hung (mb-9qbkf). Not every ERROR line: a sound boot writes some too
/// ('stop: Not implemented').
fn last_words_of(text: &str) -> String {
    const LINES: usize = 5;
    let lines: Vec<&str> = text.lines().map(str::trim_end).filter(|line| !line.is_empty()).collect();
    let tail = &lines[lines.len().saturating_sub(LINES)..];
    let hang = lines.iter().rev().find(|line| line.contains(crate::memory::HUNG_THREAD));
    let hang = hang.filter(|hang| !tail.contains(hang)).map(|hang| format!("\n  {hang}\n  ...")).unwrap_or_default();
    hang + &tail.iter().map(|line| format!("\n  {line}")).collect::<String>()
}

/// Waits until Android says it booted. An emulator that ended, or that did not boot in time, is not left behind:
/// one that never reached adb cannot be told to stop through it, so its process is ended here.
/// Whether the emulator process ended by a signal (a crash or a kill) rather than with an exit code.
fn ended_by_signal(emulator: &mut Emulator) -> bool {
    matches!(emulator.process.try_wait(), Ok(Some(status)) if status.code().is_none())
}

/// Whether an emulator of this AVD runs, read from the processes' command lines. None where there is no `ps` to ask.
fn avd_runs(avd: &str) -> Option<bool> {
    if cfg!(windows) {
        return None;
    }
    let listed = capture("ps", &["-axww", "-o", "args="]);
    (listed.code == 0).then(|| runs_avd(&listed.stdout, avd))
}

/// An emulator's command line names its AVD as `-avd <name>` (the launcher's and qemu's alike), after a program
/// named `emulator` or `qemu-system-*` (a wrapper such as a shell may come first).
fn runs_avd(command_lines: &str, avd: &str) -> bool {
    let is_emulator = |word: &&str| {
        let name = Path::new(word).file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        name == "emulator" || name.starts_with("qemu-system")
    };
    command_lines.lines().any(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        words
            .windows(2)
            .position(|pair| pair[0] == "-avd" && pair[1] == avd)
            .is_some_and(|at| words[..at].iter().any(is_emulator))
    })
}

fn wait_android_boot(serial: &str, emulator: &mut Emulator) -> Result<()> {
    let adb = adb_path()?;
    let deadline = Instant::now() + BOOT_PATIENCE;
    let log = emulator.log_file.display().to_string();
    while Instant::now() < deadline {
        if let Ok(Some(status)) = emulator.process.try_wait() {
            let how = status.code().map(|code| format!("exit {code}")).unwrap_or_else(|| "ended by a signal".into());
            emulator.remove_temp_images_once_ended();
            fail!(
                format!(
                    "the emulator ended before {serial} booted ({how}).{} It said:{}",
                    crate::memory::hung_thread_note(&std::fs::read_to_string(&emulator.log_file).unwrap_or_default()),
                    last_words(&emulator.log_file)
                ),
                "emulator_died",
                format!("cat {log}")
            );
        }
        // Asked only while its own process runs: on a port another emulator won, the serial is that one's.
        let booted = capture(&adb, &["-s", serial, "shell", "getprop", "sys.boot_completed"]);
        if booted.stdout.trim() == "1" {
            return Ok(());
        }
        // Without its renderer the emulator stays up and never boots: no reason to wait the 180 s out.
        if std::fs::read_to_string(&emulator.log_file).is_ok_and(|said| said.contains(NO_RENDERER)) {
            let _ = emulator.process.kill();
            let _ = emulator.process.wait();
            emulator.remove_temp_images_once_ended();
            fail!(
                format!(
                    "the emulator could not start its renderer, so {serial} is stopped. It said:{}",
                    last_words(&emulator.log_file)
                ),
                "no_renderer",
                "ddp up --platform android --gpu software, or check that DISPLAY names a display this user may use"
            );
        }
        emulator.note_temp_images();
        std::thread::sleep(Duration::from_millis(500));
    }
    let _ = emulator.process.kill();
    let _ = emulator.process.wait();
    emulator.remove_temp_images_once_ended();
    fail!(
        format!(
            "{serial} did not finish booting in {}s; the emulator is stopped. It said:{}",
            BOOT_PATIENCE.as_secs(),
            last_words(&emulator.log_file)
        ),
        "boot_failed",
        format!("cat {log}")
    )
}

/// The API level of the system image an AVD's config names (`image.sysdir.1=system-images/android-35/...`).
fn avd_image_level(avd: &str) -> Option<u32> {
    let config = std::fs::read_to_string(avd_folder(avd)?.join("config.ini")).ok()?;
    image_level_of_config(&config)
}

fn image_level_of_config(config: &str) -> Option<u32> {
    let sysdir = config.lines().find_map(|line| line.trim().strip_prefix("image.sysdir.1="))?;
    sysdir.split('/').find_map(|part| part.strip_prefix("android-")?.parse().ok())
}

/// An AVD on the newest installed google_apis image for this machine's CPU, or on the level asked for, cold-booted
/// once and closed so the emulator saves its quickboot snapshot, which read-only runs then start from.
fn make_android_base(name: &str, asked_level: Option<u32>) -> Result<()> {
    let sdk = std::env::var("ANDROID_HOME").or_else(|_| std::env::var("ANDROID_SDK_ROOT")).map_err(|_| {
        failure("ANDROID_HOME is not set", "sdk_missing", Some("export ANDROID_HOME=<Android SDK folder>"))
    })?;
    let abi = if std::env::consts::ARCH == "aarch64" { "arm64-v8a" } else { "x86_64" };
    let images = Path::new(&sdk).join("system-images");
    let newest = std::fs::read_dir(&images)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|api| {
            let level: u32 = api.file_name().to_string_lossy().strip_prefix("android-")?.parse().ok()?;
            if asked_level.is_some_and(|asked| asked != level) {
                return None;
            }
            ["google_apis", "google_apis_playstore"]
                .into_iter()
                .find(|tag| api.path().join(tag).join(abi).exists())
                .map(|tag| (level, tag))
        })
        .max();
    let Some((level, tag)) = newest else {
        let (which, install_level) = match asked_level {
            Some(level) => (format!(" of android-{level}"), level),
            None => (String::new(), 35),
        };
        fail!(
            format!("no google_apis {abi} system image{which} installed"),
            "no_image",
            format!("sdkmanager \"system-images;android-{install_level};google_apis;{abi}\"")
        );
    };
    let package = format!("system-images;android-{level};{tag};{abi}");
    let mut create = Command::new(sdk_tool("cmdline-tools/latest/bin/avdmanager")?);
    create.args(["create", "avd", "-n", name, "-k", &package, "-d", "pixel_7"]).stdin(Stdio::piped());
    let mut child = create
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| failure(e.to_string(), "command_failed", None))?;
    // avdmanager asks whether to make a custom hardware profile.
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(b"no\n");
    }
    let made = child.wait_with_output().map_err(|e| failure(e.to_string(), "command_failed", None))?;
    if !made.status.success() {
        fail!(format!("avdmanager failed: {}", String::from_utf8_lossy(&made.stderr).trim()), "command_failed");
    }
    progress!("made the base AVD {name} ({package}), booting it once for its snapshot");
    match save_quickboot(name, ANDROID_GUEST_MB) {
        // The base boots: without the snapshot each up is only slower.
        Err(failed) if failed.code == "snapshot_failed" => crate::warn!("ddp: {}", failed.message),
        other => other?,
    }
    Ok(())
}

/// In an AVD's folder: the emulator saved no quickboot snapshot when asked, so ddp does not spend a boot on it at
/// every up.
const NO_QUICKBOOT_MARK: &str = "ddp-no-quickboot";

/// Boots the base once, writable, and closes it: the emulator saves its quickboot snapshot while it exits.
fn save_quickboot(name: &str, guest_mb: u32) -> Result<()> {
    let chosen = free_emulator_port()?;
    let serial = format!("emulator-{}", chosen.number);
    let mut emulator = start_emulator(name, chosen.number, guest_mb, &[], None, None, false)?;
    wait_android_boot(&serial, &mut emulator)?;
    capture(&adb_path()?, &["-s", &serial, "emu", "kill"]);
    wait_until_port_is_free(chosen.number);
    wait_for_exit(&mut emulator.process, Duration::from_secs(60));
    if !has_snapshot(name, QUICKBOOT_SNAPSHOT) {
        // One that crashed or is still at it says nothing about the next try.
        if !matches!(emulator.process.try_wait(), Ok(Some(status)) if status.success()) {
            fail!(
                format!("the emulator did not end well while it saved the quickboot snapshot of {name}"),
                "snapshot_failed"
            );
        }
        let mark = avd_folder(name).map(|folder| folder.join(NO_QUICKBOOT_MARK)).unwrap_or_default();
        let _ = std::fs::write(&mark, "");
        fail!(
            format!("the emulator saved no quickboot snapshot of {name} on exit, so its boots stay cold; ddp tries again once {} is removed", mark.display()),
            "snapshot_failed"
        );
    }
    Ok(())
}

/// Waits until adb drops a stopped emulator and its ports bind, so an `up` on the same port right after works: the
/// process ends first, adb lists the serial as offline for a few seconds more. False when that took over 10 s.
fn released_by_adb(serial: &str) -> Result<bool> {
    let Some(port) = serial.strip_prefix("emulator-").and_then(|port| port.parse::<u16>().ok()) else {
        return Ok(true);
    };
    let adb = adb_path()?;
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if port_is_free(&capture(&adb, &["devices"]).stdout, port) {
            return Ok(true);
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Waits until an emulator told to stop has let go of its console port.
fn wait_until_port_is_free(port: u16) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline && TcpListener::bind(("127.0.0.1", port)).is_err() {
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// The folder of an AVD: its config and its snapshots.
pub fn avd_folder(name: &str) -> Option<PathBuf> {
    let avds = std::env::var_os("ANDROID_AVD_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".android").join("avd")))?;
    Some(avds.join(format!("{name}.avd")))
}

fn has_snapshot(base: &str, name: &str) -> bool {
    let folder = avd_folder(base).map(|folder| folder.join("snapshots").join(name));
    // ram.img is how the emulator keeps it when it maps the RAM from the file.
    folder.is_some_and(|folder| ["ram.bin", "ram.img"].iter().any(|ram| folder.join(ram).exists()))
}

/// How long the base runs after its boot before the snapshot is taken, so the launcher's first work is in it.
const SETTLE_BEFORE_SNAPSHOT: Duration = Duration::from_secs(3);

/// Boots the base once on this renderer and saves that state under the renderer's snapshot name, next to the base's
/// own. Nothing is saved on exit, so the base's own snapshot stays as it is.
fn make_snapshot(base: &str, gpu: Gpu, name: &str, guest_mb: u32, display: Option<&Display>) -> Result<()> {
    let started = Instant::now();
    let chosen = free_emulator_port()?;
    let port = chosen.number;
    let serial = format!("emulator-{port}");
    let mut arguments = gpu.emulator_arguments(true).to_vec();
    arguments.extend(["-no-snapshot-load", "-no-snapshot-save"]);
    let mut emulator = start_emulator(base, port, guest_mb, &arguments, Some(gpu), display, false)?;
    wait_android_boot(&serial, &mut emulator)?;
    std::thread::sleep(SETTLE_BEFORE_SNAPSHOT);
    let adb = adb_path()?;
    let saved = capture(&adb, &["-s", &serial, "emu", "avd", "snapshot", "save", name]);
    capture(&adb, &["-s", &serial, "emu", "kill"]);
    wait_until_port_is_free(port);
    if !saved.stdout.lines().any(|line| line.trim() == "OK") {
        let answer = format!("{}{}", saved.stdout.trim(), saved.stderr.trim());
        fail!(format!("the emulator did not save it ({answer})"), "snapshot_failed");
    }
    progress!(
        "made the snapshot {name} of {base} in {}s, once: the next boots on this renderer start from it",
        seconds(started)
    );
    Ok(())
}

/// The snapshot an AVD saves on exit and loads when started without `-snapshot`.
const QUICKBOOT_SNAPSHOT: &str = "default_boot";

/// The renderer's base with its file-backed snapshot: made the first time, from the base's config.
fn ready_file_backed_base(
    base: &str,
    renderer_base: &str,
    gpu: Gpu,
    guest_mb: u32,
    display: Option<&Display>,
) -> Result<()> {
    let started = Instant::now();
    if !avd_exists(renderer_base)? {
        copy_avd_config(base, renderer_base)?;
    } else if !avd_folder(renderer_base).is_some_and(|folder| folder.join(RENDERER_BASE_MARK).exists()) {
        // Booted writable and saved over on exit: never an AVD somebody else made under that name.
        fail!(
            format!("the AVD {renderer_base} has no mark of ddp's (a ddp before 0.7.0-beta.16 left none); if it is ddp's, avdmanager delete avd -n {renderer_base}, and the next up makes it again"),
            "unknown_base"
        );
    }
    let (level, base_level) = (avd_image_level(renderer_base), avd_image_level(base));
    if let (Some(level), Some(base_level)) = (level, base_level) {
        if level != base_level {
            fail!(
                format!("{renderer_base} is on android-{level} and {base} on android-{base_level}; avdmanager delete avd -n {renderer_base}, and the next up makes it again"),
                "base_image"
            );
        }
    }
    if has_file_backed_snapshot(renderer_base) {
        return Ok(());
    }
    let chosen = free_emulator_port()?;
    let port = chosen.number;
    let serial = format!("emulator-{port}");
    let mut arguments = gpu.emulator_arguments(true).to_vec();
    arguments.push("-no-snapshot-load");
    let mut emulator = start_emulator(renderer_base, port, guest_mb, &arguments, Some(gpu), display, true)?;
    wait_android_boot(&serial, &mut emulator)?;
    std::thread::sleep(SETTLE_BEFORE_SNAPSHOT);
    capture(&adb_path()?, &["-s", &serial, "emu", "kill"]);
    // The snapshot is written while the emulator exits, and its RAM file is the guest's whole RAM.
    wait_for_exit(&mut emulator.process, Duration::from_secs(120));
    wait_until_port_is_free(port);
    if !has_file_backed_snapshot(renderer_base) {
        fail!(format!("the emulator saved no file-backed snapshot of {renderer_base} on exit"), "snapshot_failed");
    }
    progress!(
        "made the base {renderer_base} with a file-backed snapshot in {}s, once: the next boots on this renderer start from it",
        seconds(started)
    );
    Ok(())
}

/// The file in an AVD's folder that says ddp made it as a renderer's base.
const RENDERER_BASE_MARK: &str = "ddp-renderer-base";

fn has_file_backed_snapshot(avd: &str) -> bool {
    avd_folder(avd).is_some_and(|folder| folder.join("snapshots").join(QUICKBOOT_SNAPSHOT).join("ram.img").exists())
}

/// A new AVD with the base's config and nothing else: the emulator makes its disks from the system image on its first
/// boot, so the base's own state is not copied.
fn copy_avd_config(base: &str, copy: &str) -> Result<()> {
    let (Some(from), Some(to)) = (avd_folder(base), avd_folder(copy)) else {
        fail!("no AVD folder: neither ANDROID_AVD_HOME nor HOME is set", "sdk_missing");
    };
    let not_copied = |e: std::io::Error| failure(format!("could not make the AVD {copy}: {e}"), "command_failed", None);
    let config = std::fs::read_to_string(from.join("config.ini")).map_err(not_copied)?;
    let pointer = std::fs::read_to_string(from.with_extension("ini")).map_err(not_copied)?;
    std::fs::create_dir_all(&to).map_err(not_copied)?;
    std::fs::write(to.join("config.ini"), renamed_avd_config(&config, copy)).map_err(not_copied)?;
    std::fs::write(to.join(RENDERER_BASE_MARK), format!("made by ddp from {base}\n")).map_err(not_copied)?;
    std::fs::write(to.with_extension("ini"), avd_pointer(&pointer, &to, copy)).map_err(not_copied)?;
    Ok(())
}

fn renamed_avd_config(config: &str, name: &str) -> String {
    config
        .lines()
        .map(|line| match line.split_once('=') {
            Some((key @ ("avd.id" | "avd.name"), _)) => format!("{key}={name}"),
            _ => line.to_string(),
        })
        .map(|line| line + "\n")
        .collect()
}

/// The `<name>.ini` next to the AVD folders, which tells the emulator where an AVD's folder is.
fn avd_pointer(base_pointer: &str, folder: &Path, name: &str) -> String {
    base_pointer
        .lines()
        .map(|line| match line.split_once('=') {
            Some(("path", _)) => format!("path={}", folder.display()),
            Some(("path.rel", _)) => format!("path.rel=avd/{name}.avd"),
            _ => line.to_string(),
        })
        .map(|line| line + "\n")
        .collect()
}

fn wait_for_exit(process: &mut Child, patience: Duration) {
    let deadline = Instant::now() + patience;
    while Instant::now() < deadline && matches!(process.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// The snapshot the emulator says it started from. None is a cold boot.
fn loaded_snapshot(emulator_said: &str) -> Option<String> {
    let name = emulator_said.lines().find_map(|line| line.split("Successfully loaded snapshot '").nth(1))?;
    Some(name.split('\'').next()?.to_string())
}

/// The card the emulator says it draws on through Vulkan, where SurfaceFlinger names no OpenGL renderer.
fn vulkan_device(emulator_said: &str) -> Option<String> {
    let device = emulator_said.lines().find_map(|line| line.split("Selecting Vulkan device: ").nth(1))?;
    Some(format!("{} (Vulkan)", device.split(", Version").next()?.trim()))
}

// An emulator that died or hangs

/// How long adb gets to answer before the device counts as not answering.
const ADB_PATIENCE: Duration = Duration::from_secs(5);
/// How long an emulator told to stop gets before its process is ended.
const STOP_PATIENCE: Duration = Duration::from_secs(5);

/// `capture` that gives up: None when the program did not end in time (it is ended) or did not start.
pub fn capture_within(program: &str, args: &[&str], patience: Duration) -> Option<crate::state::Output> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    // Read while it runs: a child that fills a pipe (64 KB, the listing of a few hundred tests) waits for a reader and
    // never ends, so waiting first and reading after ran into the deadline every time.
    let drain = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            String::from_utf8_lossy(&bytes).into_owned()
        })
    };
    let stdout = drain(child.stdout.take().map(|pipe| Box::new(pipe) as Box<dyn std::io::Read + Send>));
    let stderr = drain(child.stderr.take().map(|pipe| Box::new(pipe) as Box<dyn std::io::Read + Send>));
    let deadline = Instant::now() + patience;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    Some(crate::state::Output {
        code: status.code().unwrap_or(1),
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// A process's command line. None where nothing can say.
fn command_line(pid: u64) -> Option<String> {
    if cfg!(target_os = "linux") {
        return Some(String::from_utf8_lossy(&std::fs::read(format!("/proc/{pid}/cmdline")).ok()?).replace('\0', " "));
    }
    let listed = capture("ps", &["-ww", "-p", &pid.to_string(), "-o", "args="]);
    (listed.code == 0).then_some(listed.stdout)
}

/// Whether the emulator process `up` started still runs: its pid, with its own port on the command line, so a pid
/// the system gave to another process later does not count. None where there is no `ps` to ask (Windows) or the
/// device entry has no pid (made by an older ddp).
fn emulator_runs(device: &Value) -> Option<bool> {
    let pid = device["pid"].as_u64()?;
    let port = py::str(&device["device"]).strip_prefix("emulator-")?.to_string();
    if process_runs(pid)? {
        Some(command_line(pid)?.contains(&format!("-port {port}")))
    } else {
        Some(false)
    }
}

/// The images an emulator holds open in its own temp folder (`android-<user>/`, nothing else named android-*): the overlays of a read-only
/// run, about 1 GB on one PC. It removes them when it ends by itself; one that is killed or dies leaves them, and on
/// a temp folder kept in memory they take that memory.
fn held_temp_images(pid: u32) -> Vec<PathBuf> {
    let user = std::env::var("USER").ok().filter(|user| !user.is_empty()).unwrap_or_else(|| "unknown".into());
    let temp = std::env::temp_dir().join(format!("android-{user}"));
    let its_own = |file: &PathBuf| file.starts_with(&temp) && file.is_file();
    let open = std::fs::read_dir(format!("/proc/{pid}/fd")).into_iter().flatten().flatten();
    open.filter_map(|descriptor| std::fs::read_link(descriptor.path()).ok()).filter(its_own).collect()
}

/// Removes the temp images of an emulator whose process is gone. Only the ones written down at its boot.
fn remove_temp_images(device: &Value) {
    if emulator_runs(device) != Some(false) {
        return;
    }
    for image in device["temp"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let _ = std::fs::remove_file(image);
    }
}

/// Ends the emulator's process when it still runs after it was told to stop. True when it had to.
fn end_emulator_process(device: &Value) -> bool {
    let deadline = Instant::now() + STOP_PATIENCE;
    while emulator_runs(device) == Some(true) {
        if Instant::now() >= deadline {
            // A hung emulator takes no request to stop: only the kill signal ends it. Nothing is lost, it is read-only.
            capture("kill", &["-9", &py::str(&device["pid"])]);
            // The system needs a moment to let the process go.
            let gone = Instant::now() + STOP_PATIENCE;
            while emulator_runs(device) == Some(true) && Instant::now() < gone {
                std::thread::sleep(Duration::from_millis(50));
            }
            remove_temp_images(device);
            return true;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    remove_temp_images(device);
    false
}

/// The `ddp up` line that makes the same device again.
fn up_again(device: &Value) -> String {
    let mut command = "ddp up --platform android".to_string();
    if let Some(base) = device["base"].as_str().filter(|base| *base != ANDROID_BASE) {
        command.push_str(&format!(" --base {base}"));
    }
    if let Some(port) = device["port"].as_u64() {
        command.push_str(&format!(" --port {port}"));
    }
    for (option, key) in [("--gpu", "gpu"), ("--hwui", "hwui"), ("--install", "install"), ("--app", "app")] {
        if let Some(value) = device[key].as_str() {
            command.push_str(&format!(" {option} {value}"));
        }
    }
    if let Some(memory) = device["memory"].as_u64() {
        command.push_str(&format!(" --memory {memory}"));
    }
    if let Some(keep) = device["keep"].as_str() {
        command.push_str(&format!(" --keep {keep}"));
    }
    for (option, is_on) in [
        ("--full", device["slim"] != true),
        ("--cold", device["cold"] == true),
        ("--file-backed", device["file_backed"] == true),
        ("--wait-network", device["wait_network"] == true),
    ] {
        if is_on {
            command.push_str(&format!(" {option}"));
        }
    }
    command
}

/// What became of an emulator `ddp up` made in this folder, when it is gone or does not answer: the failure to
/// report instead of the one a command ran into. None when it answers, or when it is not ddp's emulator: then the
/// command's own failure stands.
pub fn lost_emulator(id: &str) -> Option<Failure> {
    let device = owned_devices().into_iter().find(|d| d["device"] == id && d["platform"] == "android")?;
    let pid = py::str(&device["pid"]);
    let said = device["log"].as_str().map(|log| last_words(Path::new(log))).unwrap_or_default();
    let said = if said.is_empty() { String::new() } else { format!(" The emulator's last lines:{said}") };
    let mut next = format!("ddp down {id}, then {}", up_again(&device));
    // On Linux with NVIDIA, OpenGL through GLX lost its context twice in a 9-minute suite (mb-fqy4); Vulkan lasts.
    let cause = if device["gpu"] == "host" && lost_gl_context(&device) {
        next = next.replace("--gpu host", "--gpu vulkan");
        " Its OpenGL context on the graphics card was lost (--gpu host); --gpu vulkan does not draw through it."
            .to_string()
    } else {
        // A watchdog line from the emulator (a host short of memory, 2026-12-08): what the host reports now.
        let log = device["log"].as_str().and_then(|log| std::fs::read_to_string(log).ok()).unwrap_or_default();
        crate::memory::hung_thread_note(&log)
    };
    if !emulator_runs(&device)? {
        return Some(failure(
            format!("{id} died: the emulator's process (pid {pid}) is gone.{cause}{said}"),
            "emulator_died",
            Some(&next),
        ));
    }
    let adb = adb_path().ok()?;
    let answered = capture_within(&adb, &["-s", id, "shell", "echo", "ok"], ADB_PATIENCE);
    if answered.as_ref().is_some_and(|answer| answer.stdout.trim() == "ok") {
        return None;
    }
    let adb_said = match &answered {
        None => format!("adb got no answer in {}s", ADB_PATIENCE.as_secs()),
        Some(answer) => format!("adb says: {}", answer.stderr.lines().next().unwrap_or("nothing").trim()),
    };
    Some(failure(
        format!("{id} is hung: the emulator's process runs (pid {pid}) but {adb_said}.{cause}{said}"),
        "emulator_hung",
        Some(&next),
    ))
}

// Apps

fn install(platform: &str, device: &str, build: &str) -> Result<()> {
    let started = Instant::now();
    if platform != "ios" {
        return crate::install::apk(device, build).map(|_| ());
    }
    let installed = capture("xcrun", &["simctl", "install", device, build]);
    if installed.code != 0 || installed.stdout.contains("Failure") {
        fail!(format!("install failed: {}{}", installed.stderr.trim(), installed.stdout.trim()), "install_failed");
    }
    say!("installed {build} in {}s", seconds(started));
    Ok(())
}

/// Starts the app, or brings it to the front if it runs: never a restart.
pub fn start_app(platform: &str, device: &str, app: &str) -> Result<()> {
    let started = if platform == "ios" {
        capture("xcrun", &["simctl", "launch", device, app])
    } else {
        let component = live::launcher_activity(device, app)?;
        // As a launcher tap, so a running app comes to the front and a later tap finds the same task.
        capture(
            &adb_path()?,
            &[
                "-s",
                device,
                "shell",
                "am",
                "start",
                "-W",
                "-a",
                "android.intent.action.MAIN",
                "-c",
                "android.intent.category.LAUNCHER",
                "-n",
                &component,
            ],
        )
    };
    if started.code != 0 || started.stdout.contains("Error") {
        fail!(format!("could not start {app}: {}{}", started.stderr.trim(), started.stdout.trim()), "launch_failed");
    }
    Ok(())
}

/// `ddp devices`: the booted simulators and the adb devices there are to drive, each with what this folder knows of
/// it: that `ddp up` made it, and the sessions that point at it.
pub fn devices(args: &mut Args) -> Result<i32> {
    let mut found: Vec<(String, String, String)> = Vec::new();
    if cfg!(target_os = "macos") && crate::state::which("xcrun").is_some() {
        let listing = capture("xcrun", &["simctl", "list", "devices", "booted", "-j"]).stdout;
        let listing: Value = serde_json::from_str(&listing).unwrap_or(json!({}));
        for group in listing["devices"].as_object().into_iter().flat_map(|groups| groups.values()) {
            for simulator in group.as_array().into_iter().flatten() {
                found.push(("ios".into(), py::str(&simulator["udid"]), py::str(&simulator["name"])));
            }
        }
    }
    let adb = adb_path().ok();
    if let Some(adb) = &adb {
        for line in capture(adb, &["devices"]).stdout.lines().skip(1) {
            if let Some((serial, state)) = line.split_once('\t') {
                found.push(("android".into(), serial.into(), state.into()));
            }
        }
    }
    let here = owned_devices();
    let elsewhere: Vec<Value> = machine_devices()
        .into_iter()
        .filter(|d| d["platform"] == "android" && !here.iter().any(|h| h["device"] == d["device"]))
        .collect();
    // The index outlives an emulator that died unseen; on a port adb lists, it counts only while its own process runs,
    // so an emulator another tool started later on that port is not taken for ddp's.
    let elsewhere: Vec<Value> = elsewhere
        .into_iter()
        .filter(|d| {
            let listed = found.iter().any(|(_, id, _)| d["device"] == id.as_str());
            !listed || emulator_runs(d) == Some(true)
        })
        .collect();
    // An emulator ddp up made that adb no longer lists: say what became of it, not nothing.
    for device in here.iter().chain(&elsewhere).filter(|d| d["platform"] == "android") {
        let id = py::str(&device["device"]);
        if found.iter().any(|(_, listed, _)| *listed == id) {
            continue;
        }
        let session = device["session"].as_str().map(|name| format!(" --session {name}")).unwrap_or_default();
        let down = match device["folder"].as_str() {
            Some(folder) => format!("ddp down {id}{session} in {folder}"),
            None => format!("ddp down {id}"),
        };
        let what = match emulator_runs(device) {
            Some(false) => format!("died, its process is gone ({down} clears it)"),
            Some(true) => "its process runs but adb does not list it".to_string(),
            None => "not listed by adb".to_string(),
        };
        found.push(("android".into(), id, what));
    }
    // One adb still lists as a device but that does not answer: said once here, and not asked anything more below.
    let mut hung: Vec<String> = Vec::new();
    for (_, id, what) in found.iter_mut().filter(|(platform, _, state)| platform == "android" && state == "device") {
        if lost_emulator(id).is_some_and(|lost| lost.code == "emulator_hung") {
            *what = format!("hung, its process runs but adb gets no answer (ddp down {id} ends it)");
            hung.push(id.clone());
        }
    }
    // The next emulator on a port gets the same serial: a session saved before the device booted named the one before.
    // Asked only of a device a session names, so ddp devices does not reach into every device on the machine.
    let saved_since_boot = |file: &Path, id: &str| {
        let listed = found.iter().any(|(p, d, _)| p == "android" && d == id) && !hung.iter().any(|h| h == id);
        let Some(adb) = adb.as_deref().filter(|_| listed) else {
            return true;
        };
        let Some(uptime) = capture_within(adb, &["-s", id, "shell", "cat", "/proc/uptime"], ADB_PATIENCE) else {
            return true;
        };
        let uptime = uptime.stdout;
        let Some(up_s) = uptime.split_whitespace().next().and_then(|s| s.parse::<f64>().ok()) else { return true };
        let saved = std::fs::metadata(file).and_then(|m| m.modified()).ok();
        let saved_ms =
            saved.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|t| t.as_secs_f64() * 1000.0);
        saved_ms.is_some_and(|saved_ms| saved_ms >= now_ms() - up_s * 1000.0)
    };
    let mut folders = vec![(None, PathBuf::from(".ddp"))];
    if let Ok(sessions) = std::fs::read_dir(".ddp/sessions") {
        folders.extend(
            sessions.flatten().map(|entry| (Some(entry.file_name().to_string_lossy().into_owned()), entry.path())),
        );
    }
    let made = |id: &str| {
        elsewhere.iter().any(|d| d["device"] == id)
            || folders.iter().any(|(_, dir)| {
                read_json(&dir.join("devices.json"))
                    .and_then(|v| v.as_array().cloned())
                    .is_some_and(|owned| owned.iter().any(|d| d["device"] == id))
            })
    };
    let sessions = |id: &str| -> Vec<String> {
        folders
            .iter()
            .filter_map(|(name, dir)| {
                let file = dir.join("session.json");
                let session = read_json(&file).filter(|s| s["device"] == id && saved_since_boot(&file, id))?;
                let how = if session["mode"] == "device" { "without the library" } else { "library" };
                let app = session["app"].as_str().map(|app| format!(" {app}")).unwrap_or_default();
                Some(format!("session {}:{app} ({how})", name.as_deref().unwrap_or("default")))
            })
            .collect()
    };
    // Asked only of a device ddp up made or a session names, as above.
    let renderer = |platform: &str, id: &str, known: bool| {
        let ask = platform == "android" && known && !hung.iter().any(|h| h == id);
        adb.as_deref().filter(|_| ask).and_then(|adb| android_renderer(adb, id))
    };
    // Asked only of a device a lease file names.
    let leased_to = |platform: &str, id: &str| {
        let standing = platform == "android" && !hung.iter().any(|h| h == id);
        standing.then(|| crate::lease::standing(id)).flatten().map(|lease| py::str(&lease["owner"]))
    };
    if args.json {
        let rows: Vec<Value> = found
            .iter()
            .map(|(platform, id, what)| {
                let (up, sessions) = (made(id), sessions(id));
                let mut row = json!({"platform": platform, "device": id, "name": what, "up": up, "sessions": sessions});
                if let Some(owner) = leased_to(platform, id) {
                    row["lease"] = json!(owner);
                }
                if let Some(renderer) = renderer(platform, id, up || !sessions.is_empty()) {
                    row["renderer"] = json!(renderer);
                }
                row
            })
            .collect();
        say!("{}", py::dumps(&json!({"devices": rows})));
        return Ok(0);
    }
    for (platform, id, what) in &found {
        let mut notes = vec![what.clone()];
        let (up, sessions) = (made(id), sessions(id));
        if up {
            notes.push("ddp up made it".into());
        }
        if let Some(renderer) = renderer(platform, id, up || !sessions.is_empty()) {
            notes.push(drawn_with(&renderer));
        }
        if let Some(owner) = leased_to(platform, id) {
            let yours = if owner == crate::lease::owner() { " (you)" } else { "" };
            notes.push(format!("leased to {owner}{yours}"));
        }
        notes.extend(sessions);
        say!("{platform} {id}: {}", notes.join("; "));
    }
    let plural = if found.len() == 1 { "" } else { "s" };
    say!(
        "{} device{plural}; next: ddp connect <device> --app <id>, or any command with --device <device> without the library",
        found.len()
    );
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_emulator_of_the_base_is_found_by_its_avd_argument() {
        let listed = "/sdk/emulator/qemu/linux-x86_64/qemu-system-x86_64-headless -avd pixel36 -port 5554 -read-only\n\
                      /usr/bin/python3 tools/run.py -avd pixel36\n\
                      /sdk/emulator/emulator -avd pixel36b -port 5558\n";
        assert!(runs_avd(listed, "pixel36"));
        assert!(runs_avd(listed, "pixel36b"));
        assert!(!runs_avd(listed, "pixel3"));
        assert!(!runs_avd("/usr/bin/python3 tools/run.py -avd ddp_base\n", "ddp_base"));
        assert!(runs_avd("/bin/bash /sdk/emulator/emulator -avd ddp_base -port 5560\n", "ddp_base"));
        assert!(!runs_avd("/usr/bin/tail -f emulator-tests/log -avd ddp_base\n", "ddp_base"));
    }

    #[test]
    fn the_image_level_comes_from_the_avd_config() {
        let config = "hw.lcd.density=420\nimage.sysdir.1=system-images/android-36/google_apis/x86_64/\n";
        assert_eq!(image_level_of_config(config), Some(36));
        assert_eq!(image_level_of_config("image.sysdir.1=system-images/android-Baklava/google_apis/x86_64/"), None);
        assert_eq!(image_level_of_config("hw.lcd.density=420"), None);
    }

    #[test]
    fn a_file_backed_base_is_the_base_config_under_its_own_name() {
        assert_eq!(Gpu::Vulkan.base_of("ddp_base"), "ddp_base_vulkan");
        assert_eq!(Gpu::Host.base_of("ddp_base"), "ddp_base_host");
        let config = "PlayStore.enabled=no\navd.id=ddp_base\navd.name=ddp_base\nhw.ramSize=2G\n";
        assert_eq!(
            renamed_avd_config(config, "ddp_base_vulkan"),
            "PlayStore.enabled=no\navd.id=ddp_base_vulkan\navd.name=ddp_base_vulkan\nhw.ramSize=2G\n"
        );
        let pointer = "avd.ini.encoding=UTF-8\npath=/home/me/.android/avd/ddp_base.avd\npath.rel=avd/ddp_base.avd\ntarget=android-36\n";
        assert_eq!(
            avd_pointer(pointer, Path::new("/home/me/.android/avd/ddp_base_vulkan.avd"), "ddp_base_vulkan"),
            "avd.ini.encoding=UTF-8\npath=/home/me/.android/avd/ddp_base_vulkan.avd\npath.rel=avd/ddp_base_vulkan.avd\ntarget=android-36\n"
        );
    }

    #[test]
    fn a_file_backed_up_names_the_base_it_booted() {
        let device = json!({"platform": "android", "device": "emulator-5560", "boot": "default_boot",
            "file_backed_base": "ddp_base_vulkan"});
        assert_eq!(
            up_answer(&device, 6.2, false),
            "up android emulator-5560 in 6.2s (from the file-backed snapshot default_boot of ddp_base_vulkan)"
        );
        let answer: Value = serde_json::from_str(&up_answer(&device, 6.2, true)).unwrap();
        assert_eq!(answer["file_backed_base"], "ddp_base_vulkan");
    }

    #[test]
    fn a_default_android_up_starts_the_guest_at_1792_mb_with_lowram() {
        let unset = crate::args::parse(&["up".into(), "--platform".into(), "android".into()]).unwrap();
        let guest_mb = unset.guest_memory.unwrap_or(ANDROID_GUEST_MB);
        assert_eq!(guest_memory_arguments(guest_mb), ["-lowram", "-memory", "1792"]);
        let asked =
            crate::args::parse(&["up".into(), "--platform".into(), "android".into(), "--memory".into(), "2560".into()]);
        assert_eq!(guest_memory_arguments(asked.unwrap().guest_memory.unwrap()), ["-lowram", "-memory", "2560"]);
        // 1024 left 174 MB free in the guest and 101 low-memory kills at boot: lower is refused by the parser.
        assert!(crate::args::parse(&[
            "up".into(),
            "--platform".into(),
            "android".into(),
            "--memory".into(),
            "512".into()
        ])
        .is_err());
    }

    #[test]
    #[cfg(unix)]
    fn slim_names_only_the_apps_the_package_manager_lists_off_and_leaves_the_kept_ones() {
        // A fake adb: Chrome, messaging and the dialer are on the image, messaging refuses to go off.
        let folder = std::env::temp_dir().join(format!("ddp-slim-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (adb, asked) = (folder.join("adb"), folder.join("asked"));
        std::fs::write(
            &adb,
            format!(
                "#!/bin/sh\necho \"$*\" >> {asked}\ncase \"$*\" in\n\
                 *'list packages -e'*) printf 'package:com.android.chrome\\npackage:com.google.android.apps.messaging\\npackage:com.google.android.dialer\\npackage:com.example.app\\n';;\n\
                 *'list packages -d'*) printf 'package:com.google.android.dialer\\n';;\n\
                 esac\n",
                asked = asked.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&adb, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let wanted = android_slim::wanted_off(Some("com.android.chrome")).unwrap();
        let off = turn_built_in_apps_off(adb.to_str().unwrap(), "emulator-5560", &wanted);
        assert_eq!(off, vec!["com.google.android.dialer".to_string()]);
        let said = std::fs::read_to_string(&asked).unwrap();
        assert!(said.contains("pm disable-user --user 0 com.google.android.apps.messaging"));
        assert!(!said.contains("disable-user --user 0 com.android.chrome"));
        assert!(said.lines().all(|line| line.starts_with("-s emulator-5560 shell ")));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    #[cfg(unix)]
    fn wait_network_waits_for_the_guests_own_address_and_a_plain_up_looks_once() {
        // A fake adb whose guest has only loopback for its first three answers, then eth0.
        let folder = std::env::temp_dir().join(format!("ddp-network-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (adb, asked) = (folder.join("adb"), folder.join("asked"));
        std::fs::write(
            &adb,
            format!(
                "#!/bin/sh\necho \"$*\" >> {asked}\n\
                 [ $(wc -l < {asked}) -gt 3 ] && echo '2: eth0    inet 10.0.2.15/24 brd 10.0.2.255 scope global eth0'\n\
                 exit 0\n",
                asked = asked.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&adb, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let adb = adb.to_str().unwrap();
        let waited = wait_for_network(adb, "emulator-5560", Duration::from_secs(10)).unwrap();
        assert!(waited >= Duration::from_millis(750), "{waited:?}");
        let said = std::fs::read_to_string(&asked).unwrap();
        assert_eq!(said.lines().count(), 4);
        assert!(said.lines().all(|line| line == "-s emulator-5560 shell ip -4 -o addr show scope global"));

        let loopback_only = folder.join("loopback-only");
        std::fs::write(&loopback_only, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&loopback_only, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        assert_eq!(
            wait_for_network(loopback_only.to_str().unwrap(), "emulator-5560", Duration::from_millis(600)),
            None
        );
        // Without --wait-network: one look, no wait.
        let looked = Instant::now();
        assert_eq!(wait_for_network(loopback_only.to_str().unwrap(), "emulator-5560", Duration::ZERO), None);
        assert!(looked.elapsed() < Duration::from_millis(250));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn up_answers_one_json_object_with_json_and_one_line_without() {
        let device = json!({"platform": "android", "device": "emulator-5554", "boot": "ddp_vulkan",
            "renderer": "NVIDIA GeForce RTX 4070 SUPER (Vulkan)", "hwui": "skiagl", "port": 5554, "pid": 7});
        let answer: Value = serde_json::from_str(&up_answer(&device, 3.8, true)).unwrap();
        assert_eq!(answer["device"], "emulator-5554");
        assert_eq!(answer["port"], 5554);
        assert!(answer.get("pid").is_none());
        assert_eq!(
            up_answer(&device, 3.8, false),
            "up android emulator-5554 in 3.8s (from the snapshot ddp_vulkan); draws with NVIDIA GeForce RTX 4070 SUPER (Vulkan); debug.hwui.renderer=skiagl"
        );
        let waited = json!({"platform": "android", "device": "emulator-5554", "boot": "cold", "network": 7.5});
        assert!(up_answer(&waited, 9.0, false).ends_with("(cold boot); waited 7.5s for the network"));
        assert_eq!(serde_json::from_str::<Value>(&up_answer(&waited, 9.0, true)).unwrap()["network"], 7.5);
        let up = json!({"platform": "android", "device": "emulator-5554", "boot": "cold", "network": "up"});
        assert!(up_answer(&up, 9.0, false).ends_with("(cold boot); network up"));
        let late = json!({"platform": "android", "device": "emulator-5554", "boot": "cold", "network": "not yet"});
        assert!(up_answer(&late, 9.0, false).ends_with("(cold boot); network not up yet (--wait-network waits for it)"));
        assert_eq!(serde_json::from_str::<Value>(&up_answer(&late, 9.0, true)).unwrap()["network"], "not yet");
        let slim = json!({"platform": "android", "device": "emulator-5554", "boot": "cold", "off": ["a.b", "c.d"]});
        assert!(up_answer(&slim, 3.8, false).ends_with("(cold boot); 2 built-in apps off (--full keeps them on)"));
        assert_eq!(serde_json::from_str::<Value>(&up_answer(&slim, 3.8, true)).unwrap()["off"], json!(["a.b", "c.d"]));
    }

    #[test]
    fn up_on_ios_says_how_many_services_launchd_holds_off_and_why_a_runtime_stays_stock() {
        let all = json!({"platform": "ios", "device": "A-1", "services_off": 173, "services_slim": 173});
        assert_eq!(
            up_answer(&all, 20.0, false),
            "up ios A-1 in 20.0s; 173 background services off (--full keeps them on)"
        );
        let part = json!({"platform": "ios", "device": "A-1", "services_off": 170, "services_slim": 173});
        assert!(
            up_answer(&part, 20.0, false).ends_with("; 170 of 173 background services off (launchd kept the rest on)")
        );
        assert_eq!(serde_json::from_str::<Value>(&up_answer(&part, 20.0, true)).unwrap()["services_off"], 170);
        let old = json!({"platform": "ios", "device": "A-1", "slim_skipped": "iOS 18.3 keeps launchd overrides only until the next boot; slim needs iOS 18.5 or newer"});
        assert!(up_answer(&old, 20.0, false).ends_with(
            "; not slim: iOS 18.3 keeps launchd overrides only until the next boot; slim needs iOS 18.5 or newer"
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_child_that_prints_more_than_a_pipe_holds_still_ends_in_time() {
        let started = Instant::now();
        let output = capture_within("sh", &["-c", "head -c 300000 /dev/zero | tr '\\0' x"], Duration::from_secs(10));
        assert_eq!(output.map(|output| output.stdout.len()), Some(300_000));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn names_what_the_emulator_translates_to() {
        let software =
            "------------RE GLES (Ganesh)------------\nGLES: Google (Google Inc.), Android Emulator OpenGL ES \
                        Translator (Google SwiftShader), OpenGL ES 3.0 (OpenGL ES 3.0 SwiftShader 4.0.0.1)\n";
        assert_eq!(renderer_in(software).as_deref(), Some("Google SwiftShader"));
        assert_eq!(drawn_with("Google SwiftShader"), "draws with Google SwiftShader (software, not the graphics card)");
    }

    #[test]
    fn keeps_a_phone_renderer_whole() {
        let phone = "GLES: Qualcomm, Adreno (TM) 610, OpenGL ES 3.2 V@0502.0\n";
        assert_eq!(renderer_in(phone).as_deref(), Some("Adreno (TM) 610"));
        assert_eq!(drawn_with("Adreno (TM) 610"), "draws with Adreno (TM) 610");
    }

    #[test]
    fn the_last_words_keep_a_hang_above_the_teardown() {
        let teardown = "INFO | a\nINFO | b\nINFO | c\nINFO | d\nINFO | e\n";
        let log = format!("ERROR | stop: Not implemented\nERROR | detected a hanging thread 'QEMU2 CPU0 thread'. No response for 15506 ms\n{teardown}");
        assert_eq!(
            last_words_of(&log),
            "\n  ERROR | detected a hanging thread 'QEMU2 CPU0 thread'. No response for 15506 ms\n  ...\n  INFO | a\n  INFO | b\n  INFO | c\n  INFO | d\n  INFO | e"
        );
        assert_eq!(
            last_words_of(&format!("ERROR | stop: Not implemented\n{teardown}")),
            "\n  INFO | a\n  INFO | b\n  INFO | c\n  INFO | d\n  INFO | e"
        );
        assert_eq!(
            last_words_of("INFO | x\nERROR | detected a hanging thread 'y'\n"),
            "\n  INFO | x\n  ERROR | detected a hanging thread 'y'"
        );
    }

    #[test]
    fn says_nothing_without_a_gles_line() {
        assert_eq!(renderer_in("RenderEngine: skiavk\n"), None);
    }

    #[test]
    fn the_step_after_a_lost_emulator_keeps_how_it_was_asked_for() {
        let lost = json!({"device": "emulator-5560", "base": "pixel36", "gpu": "vulkan", "slim": true, "keep": "browser",
            "memory": 4096, "file_backed": true, "wait_network": true});
        assert_eq!(
            up_again(&lost),
            "ddp up --platform android --base pixel36 --gpu vulkan --memory 4096 --keep browser --file-backed --wait-network"
        );
        assert_eq!(up_again(&json!({"device": "emulator-5560", "slim": true})), "ddp up --platform android");
        assert_eq!(up_again(&json!({"device": "emulator-5560"})), "ddp up --platform android --full");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_process_nobody_waited_for_does_not_run() {
        assert_eq!(process_runs(std::process::id().into()), Some(true));
        let mut ended = Command::new("true").spawn().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(process_runs(ended.id().into()), Some(false), "a zombie");
        ended.wait().unwrap();
        assert_eq!(process_runs(ended.id().into()), Some(false), "gone");
    }
}
