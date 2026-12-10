//! Memory before an emulator boots, and what was left behind. `ddp up` does not start an emulator the machine has
//! no room for, and `ddp clean` ends the Gradle daemons that Gradle itself marked idle. Both read `/proc`, so they
//! are for Linux; elsewhere the amounts are unknown and nothing is refused.
use crate::args::Args;
use crate::state::{capture, Result};
use crate::{fail, say};
use std::path::Path;
use std::time::{Duration, Instant};

/// What an emulator takes beyond its guest's RAM (its own process, the renderer), kept free on top of it.
const HEADROOM_MB: u64 = 2048;
/// The share of the last minute in which every task that wanted to run waited on memory, from which `ddp up` starts
/// nothing. Read every minute on the night of 2026-12-09 (evidence/mem-night-2026-12-09 in the internal repo), the
/// host peaked at 10.1% with swap full and lost no emulator to memory; the bar is twice that, so it only refuses a
/// host that is thrashing.
const STALL_BAR_PERCENT: f64 = 20.0;
/// How long a Gradle daemon told to stop gets before ddp says it still runs.
const STOP_PATIENCE: Duration = Duration::from_secs(10);

fn field_kb(text: &str, name: &str) -> Option<u64> {
    text.lines().find_map(|line| line.strip_prefix(name)?.split_whitespace().next()?.parse().ok())
}

fn available_mb() -> Option<u64> {
    field_kb(&std::fs::read_to_string("/proc/meminfo").ok()?, "MemAvailable:").map(|kb| kb / 1024)
}

/// A size as an AVD's config or `--min-free` writes it: `2G`, `2048M`, or a bare number in `bare_mb` megabytes.
fn megabytes(text: &str, bare_mb: f64) -> Option<u64> {
    let text = text.trim();
    let (number, unit_mb) = match text.chars().last()?.to_ascii_lowercase() {
        'g' => (&text[..text.len() - 1], 1024.0),
        'm' => (&text[..text.len() - 1], 1.0),
        _ => (text, bare_mb),
    };
    number.trim().parse::<f64>().ok().filter(|n| *n >= 0.0).map(|n| (n * unit_mb) as u64)
}

/// The guest RAM in an AVD's `config.ini` (`hw.ramSize=2G`, or megabytes without a unit).
fn guest_ram_mb(config: &str) -> Option<u64> {
    let value = config.lines().find_map(|line| line.strip_prefix("hw.ramSize"))?;
    megabytes(value.trim_start().strip_prefix('=')?, 1.0)
}

fn gigabytes(mb: u64) -> String {
    format!("{:.1} GB", mb as f64 / 1024.0)
}

/// Whether a `--min-free` value asks for no bar at all.
pub fn no_bar(bar: &str) -> bool {
    megabytes(bar, 1024.0) == Some(0)
}

/// Stops `ddp up` before the boot when less memory is available than the emulator needs (its guest RAM plus
/// headroom, or the bar `--min-free` sets; 0 for none), or while the host is stalled on memory. With `clean`, the
/// idle Gradle daemons are ended first and the memory read again. Silent where the amounts cannot be read.
pub fn guard(avd: &str, min_free: Option<&str>, clean: bool) -> Result<()> {
    let guest = crate::up::avd_folder(avd)
        .and_then(|folder| std::fs::read_to_string(folder.join("config.ini")).ok())
        .and_then(|config| guest_ram_mb(&config));
    let (needed, why) = match (min_free, guest) {
        (Some(bar), _) => {
            let Some(bar) = megabytes(bar, 1024.0) else {
                fail!(format!("--min-free takes gigabytes (8, 7.5, 6000m), not '{bar}'"), "bad_value", "--min-free 8");
            };
            (bar, "--min-free".to_string())
        }
        (None, Some(guest)) => (
            guest + HEADROOM_MB,
            format!("{} for {avd}'s guest and {} beside it", gigabytes(guest), gigabytes(HEADROOM_MB)),
        ),
        (None, None) => (0, String::new()),
    };
    if min_free.is_some() && needed == 0 {
        return Ok(());
    }
    let refused = room_for_emulator(
        clean,
        || shortage(needed, &why),
        || end_idle_gradle_daemons(&idle_gradle_daemons(), |line| crate::warn!("ddp: {line}")),
    );
    let Err((reason, otherwise)) = refused else {
        return Ok(());
    };
    let (held, next) = what_idle_daemons_hold(otherwise);
    fail!(format!("{reason}{held}"), "low_memory", next)
}

/// The refusal, if the host has no room: read the shortage, and with `clean` end the idle daemons and read it once
/// more. Err holds the reason and the step to offer when no idle daemon is left.
fn room_for_emulator(
    clean: bool,
    shortage: impl Fn() -> Option<Shortage>,
    end_idle: impl FnOnce() -> Freed,
) -> std::result::Result<(), (String, &'static str)> {
    let Some(short) = shortage() else {
        return Ok(());
    };
    if !clean {
        return Err((format!("no emulator started: {}", short.reason), short.otherwise));
    }
    let freed = end_idle();
    if freed.count == 0 {
        return Err((format!("no emulator started: {}", short.reason), short.otherwise));
    }
    match shortage() {
        None => Ok(()),
        Some(still) => {
            Err((format!("no emulator started after ending {}: {}", freed.daemons(), still.reason), still.otherwise))
        }
    }
}

/// Why the host has no room for an emulator now, and the step to offer when no idle Gradle daemon holds memory.
struct Shortage {
    reason: String,
    otherwise: &'static str,
}

fn shortage(needed: u64, why: &str) -> Option<Shortage> {
    let available = available_mb();
    if let Some(short) = available.filter(|available| *available < needed) {
        return Some(Shortage {
            reason: format!("{} of memory available, {} needed ({why})", gigabytes(short), gigabytes(needed)),
            otherwise: "set the bar yourself: --min-free <GB> (0 for none)",
        });
    }
    let minute = stalled_past_bar(&std::fs::read_to_string("/proc/pressure/memory").unwrap_or_default())?;
    let left = available.map(|mb| format!(", {} available", gigabytes(mb))).unwrap_or_default();
    Some(Shortage {
        reason: format!(
            "all tasks stalled on memory {minute:.1}% of the last minute (the bar is {STALL_BAR_PERCENT:.0}%){left}"
        ),
        otherwise: "wait until it settles, or boot anyway: --min-free 0",
    })
}

/// The idle Gradle daemons' memory for a refusal, and its next step: `ddp clean` when there are some, else `otherwise`.
fn what_idle_daemons_hold(otherwise: &str) -> (String, String) {
    let idle = idle_gradle_daemons();
    if idle.is_empty() {
        (String::new(), format!("free some memory, or {otherwise}"))
    } else {
        let total = idle.iter().map(|daemon| daemon.resident_mb).sum();
        let plural = if idle.len() == 1 { "" } else { "s" };
        (
            format!(
                "; {} idle Gradle daemon{plural} hold{} {}",
                idle.len(),
                if idle.len() == 1 { "s" } else { "" },
                gigabytes(total)
            ),
            "ddp clean, then the same command (or add --clean)".to_string(),
        )
    }
}

/// The last minute's full stall when it reaches the bar, from /proc/pressure/memory's text.
fn stalled_past_bar(pressure: &str) -> Option<f64> {
    full_stall(pressure, "avg60=").filter(|minute| *minute >= STALL_BAR_PERCENT)
}

/// The kernel's `full` line of /proc/pressure/memory for one window (`avg60=`): the percent of time every task that
/// wanted to run waited on memory. None on a kernel without PSI.
fn full_stall(pressure: &str, window: &str) -> Option<f64> {
    let stalled = pressure.lines().find_map(|line| line.strip_prefix("full "))?;
    stalled.split_whitespace().find_map(|field| field.strip_prefix(window)?.parse().ok())
}

struct GradleDaemon {
    pid: u32,
    version: String,
    resident_mb: u64,
}

/// Whether Gradle's own log of a daemon ends on idle: its last "Marking the daemon as ..." line. None without one.
fn marked_idle(daemon_log: &str) -> Option<bool> {
    const MARK: &str = "Marking the daemon as ";
    let last = daemon_log.rfind(MARK)?;
    Some(daemon_log[last + MARK.len()..].starts_with("idle"))
}

/// The Gradle daemons of this user that Gradle marked idle: no build runs in them, and they only hold memory until
/// their own timeout (3 hours). A daemon with a build, or one whose log cannot be read, is not in the list.
fn idle_gradle_daemons() -> Vec<GradleDaemon> {
    let processes = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    processes
        .filter_map(|entry| {
            let pid: u32 = entry.file_name().to_string_lossy().parse().ok()?;
            let command = std::fs::read(entry.path().join("cmdline")).ok()?;
            if !String::from_utf8_lossy(&command).contains("org.gradle.launcher.daemon.bootstrap.GradleDaemon") {
                return None;
            }
            // A daemon runs in its own folder, ~/.gradle/daemon/<version>, next to its log.
            let folder = std::fs::read_link(entry.path().join("cwd")).ok()?;
            let log = std::fs::read(folder.join(format!("daemon-{pid}.out.log"))).ok()?;
            if marked_idle(&String::from_utf8_lossy(&log)) != Some(true) {
                return None;
            }
            let status = std::fs::read_to_string(entry.path().join("status")).ok()?;
            Some(GradleDaemon {
                pid,
                version: folder.file_name()?.to_string_lossy().into_owned(),
                resident_mb: field_kb(&status, "VmRSS:")? / 1024,
            })
        })
        .collect()
}

/// The emulator's own watchdog line when one of its threads stops answering for seconds.
pub const HUNG_THREAD: &str = "detected a hanging thread";

/// For an emulator that ended or froze after its log said a thread hung: the host's memory as the machine gives it
/// now, so the reader can see a host short of memory. Empty when the log says no such thing or /proc cannot be read.
/// It states what the machine reports and never says the memory was the cause.
pub fn hung_thread_note(emulator_log: &str) -> String {
    let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let pressure = std::fs::read_to_string("/proc/pressure/memory").unwrap_or_default();
    note_from(emulator_log, &meminfo, &pressure)
}

fn note_from(emulator_log: &str, meminfo: &str, pressure: &str) -> String {
    if !emulator_log.contains(HUNG_THREAD) {
        return String::new();
    }
    let mut host = Vec::new();
    if let Some(available) = field_kb(meminfo, "MemAvailable:") {
        host.push(format!("{} of memory available", gigabytes(available / 1024)));
    }
    if let (Some(total), Some(free)) = (field_kb(meminfo, "SwapTotal:"), field_kb(meminfo, "SwapFree:")) {
        if total > 0 {
            host.push(format!("swap {} of {} used", gigabytes((total - free) / 1024), gigabytes(total / 1024)));
        }
    }
    if let (Some(minute), Some(five)) = (full_stall(pressure, "avg60="), full_stall(pressure, "avg300=")) {
        host.push(format!("all tasks stalled on memory {minute:.1}% of the last minute, {five:.1}% of 5 minutes"));
    }
    if host.is_empty() {
        return String::new();
    }
    format!(" Its log says '{HUNG_THREAD}'; this host now: {}.", host.join(", "))
}

/// `ddp clean`: ends the idle Gradle daemons and says what memory that freed.
pub fn clean(_args: &mut Args) -> Result<i32> {
    if !Path::new("/proc/meminfo").exists() {
        fail!("ddp clean reads /proc to find what was left behind: Linux only", "not_supported");
    }
    let idle = idle_gradle_daemons();
    let freed = end_idle_gradle_daemons(&idle, |line| say!("{line}"));
    let available = available_mb().map(|mb| format!("; {} available now", gigabytes(mb))).unwrap_or_default();
    if idle.is_empty() {
        say!("clean: no idle Gradle daemon{available}");
    } else {
        say!("clean: {} freed{available}", gigabytes(freed.resident_mb));
    }
    Ok(0)
}

/// The idle Gradle daemons that did end, and the memory they held.
struct Freed {
    count: usize,
    resident_mb: u64,
}

impl Freed {
    fn daemons(&self) -> String {
        let plural = if self.count == 1 { "" } else { "s" };
        format!("{} idle Gradle daemon{plural} ({})", self.count, gigabytes(self.resident_mb))
    }
}

/// Ends each daemon with the signal `gradle --stop` ends it with too (an idle daemon closes its caches and exits),
/// and tells `report` one line per daemon.
fn end_idle_gradle_daemons(idle: &[GradleDaemon], report: impl Fn(&str)) -> Freed {
    let mut freed = Freed { count: 0, resident_mb: 0 };
    for daemon in idle {
        let process = format!("/proc/{}", daemon.pid);
        capture("kill", &[&daemon.pid.to_string()]);
        let deadline = Instant::now() + STOP_PATIENCE;
        while Path::new(&process).exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        let held = gigabytes(daemon.resident_mb);
        if Path::new(&process).exists() {
            report(&format!(
                "idle Gradle daemon {} (Gradle {}) was told to stop and still runs: {held}",
                daemon.pid, daemon.version
            ));
        } else {
            freed.count += 1;
            freed.resident_mb += daemon.resident_mb;
            report(&format!("ended idle Gradle daemon {} (Gradle {}): {held}", daemon.pid, daemon.version));
        }
    }
    freed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_sizes_as_the_avd_and_the_option_write_them() {
        assert_eq!(guest_ram_mb("hw.lcd.width=1080\nhw.ramSize=2G\n"), Some(2048));
        assert_eq!(guest_ram_mb("hw.ramSize = 1536\n"), Some(1536));
        assert_eq!(guest_ram_mb("hw.lcd.width=1080\n"), None);
        assert_eq!(megabytes("8", 1024.0), Some(8192));
        assert_eq!(megabytes("7.5g", 1024.0), Some(7680));
        assert_eq!(megabytes("6000m", 1024.0), Some(6000));
        assert_eq!(megabytes("lots", 1024.0), None);
    }

    #[test]
    fn a_daemon_is_idle_only_by_gradles_last_mark() {
        let busy = "[INFO] Marking the daemon as idle, address: [x]\n[INFO] Marking the daemon as busy, address: [x]\n";
        assert_eq!(marked_idle(busy), Some(false));
        assert_eq!(
            marked_idle(&format!("{busy}[DEBUG] build\n[INFO] Marking the daemon as idle, address: [x]\n")),
            Some(true)
        );
        assert_eq!(marked_idle("[DEBUG] daemon started\n"), None);
    }

    #[test]
    fn a_hung_thread_note_gives_the_hosts_memory_only_when_the_emulator_said_so() {
        // Read on the PC at 19:21Z 2026-12-08, when emulator-5560's watchdog ended it.
        let log = "INFO | Created VkDevice\nERROR | detected a hanging thread 'QEMU2 CPU0 thread'. No response for 15506 ms\n";
        let meminfo = "MemTotal:       32738304 kB\nMemAvailable:    8388608 kB\nSwapTotal:      16223228 kB\nSwapFree:          36864 kB\n";
        let pressure = "some avg10=0.01 avg60=0.73 avg300=0.99 total=14863149679\n\
                        full avg10=0.01 avg60=0.55 avg300=0.76 total=12618573149\n";
        assert_eq!(
            note_from(log, meminfo, pressure),
            " Its log says 'detected a hanging thread'; this host now: 8.0 GB of memory available, swap 15.4 GB of 15.5 GB \
             used, all tasks stalled on memory 0.6% of the last minute, 0.8% of 5 minutes."
        );
        assert_eq!(note_from("INFO | Successfully loaded snapshot\n", meminfo, pressure), "");
        // No pressure file (a kernel without PSI): what can be read, and nothing made up.
        assert_eq!(
            note_from(log, meminfo, ""),
            " Its log says 'detected a hanging thread'; this host now: 8.0 GB of memory available, swap 15.4 GB of 15.5 GB used."
        );
        assert_eq!(note_from(log, "", ""), "");
    }

    fn short(reason: &str) -> Option<Shortage> {
        Some(Shortage { reason: reason.to_string(), otherwise: "set the bar yourself" })
    }

    #[test]
    fn clean_ends_idle_daemons_only_when_short_and_looks_again() {
        // The night of 2026-12-09: 8.6 GB available against 10 GB, two idle daemons holding 1.9 GB.
        let before = "8.6 GB of memory available, 10.0 GB needed (--min-free)";
        let two = || Freed { count: 2, resident_mb: 1946 };
        let never = || -> Freed { panic!("no daemon is ended without --clean or while there is room") };
        assert_eq!(room_for_emulator(true, || None, never), Ok(()));
        assert_eq!(
            room_for_emulator(false, || short(before), never),
            Err((format!("no emulator started: {before}"), "set the bar yourself"))
        );
        let looks = std::cell::Cell::new(0);
        let room_after_ending = || {
            looks.set(looks.get() + 1);
            if looks.get() == 1 {
                short(before)
            } else {
                None
            }
        };
        assert_eq!(room_for_emulator(true, room_after_ending, two), Ok(()));
        assert_eq!(
            room_for_emulator(true, || short("9.1 GB of memory available, 11.5 GB needed (--min-free)"), two),
            Err((
                "no emulator started after ending 2 idle Gradle daemons (1.9 GB): 9.1 GB of memory available, 11.5 GB \
                 needed (--min-free)"
                    .to_string(),
                "set the bar yourself"
            ))
        );
        let none_idle = || Freed { count: 0, resident_mb: 0 };
        assert_eq!(
            room_for_emulator(true, || short(before), none_idle),
            Err((format!("no emulator started: {before}"), "set the bar yourself"))
        );
    }

    #[test]
    fn a_restart_keeps_only_a_bar_of_none() {
        assert!(no_bar("0") && no_bar("0g") && no_bar("0.0"));
        assert!(!no_bar("11.5") && !no_bar("lots"));
    }

    #[test]
    fn up_stops_only_on_a_host_stalled_past_the_bar() {
        // The worst minute of the night of 2026-12-09 (01:02 CST, swap full), when no emulator was lost.
        let worst_night =
            "some avg10=13.48 avg60=11.90 avg300=5.25 total=1\nfull avg10=11.18 avg60=10.10 avg300=4.10 total=1\n";
        assert_eq!(stalled_past_bar(worst_night), None);
        let thrashing =
            "some avg10=41.00 avg60=33.20 avg300=9.00 total=1\nfull avg10=38.50 avg60=27.45 avg300=8.10 total=1\n";
        assert_eq!(stalled_past_bar(thrashing), Some(27.45));
        assert_eq!(
            stalled_past_bar(
                "some avg10=0.00 avg60=0.00 avg300=0.00 total=0\nfull avg10=0.00 avg60=20.00 avg300=0.00 total=0\n"
            ),
            Some(20.0)
        );
        // A kernel without PSI, or a `some` line alone: nothing to go on, so nothing is refused.
        assert_eq!(stalled_past_bar(""), None);
        assert_eq!(stalled_past_bar("some avg10=90.00 avg60=90.00 avg300=90.00 total=1\n"), None);
    }
}
