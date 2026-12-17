//! The command line: every command, its options and their help.
use clap::{Arg, ArgAction, ArgMatches, Command};
use std::path::PathBuf;

/// Everything any command may be given. A command reads the fields it defined.
#[derive(Clone, Default)]
pub struct Args {
    /// The command's own words, as given: what `up --background` runs again in a process of its own.
    pub argv: Vec<String>,
    pub command: String,
    pub session: Option<String>,
    pub json: bool,
    pub max_output: Option<usize>,
    pub content_boundaries: bool,
    /// Set by check all and explore: checks print only problems.
    pub shared: bool,

    pub file: Option<PathBuf>,
    pub duration: Option<String>,
    pub frames: Option<i64>,
    pub then: Option<String>,
    pub id: Option<String>,
    /// `id` came from an `@eN` ref: it names one element exactly.
    pub id_from_ref: bool,
    pub device: Option<String>,
    pub app: Option<String>,
    pub platform: Option<String>,
    /// `up --gpu`: what the Android emulator draws with.
    pub gpu: Option<String>,
    /// `test --stall`: stop the run when no test starts or finishes for this long.
    pub stall: Option<String>,
    /// `test --install`: the APKs to put on every device first.
    pub installs: Vec<String>,
    /// `up --cold`: boot without a snapshot.
    pub cold: bool,
    /// `up --hwui`: the guest's `debug.hwui.renderer`.
    pub hwui: Option<String>,
    /// `test --restarts`: how often a lost emulator is started again.
    pub restarts: Option<usize>,
    /// `test --no-focus-check`.
    pub no_focus_check: bool,
    /// `test --rerun-failed`: each failed test runs once more.
    pub rerun_failed: bool,
    /// `up --min-free`: the memory that has to be available before the emulator starts.
    pub min_free: Option<String>,
    /// `up --clean`: end the idle Gradle daemons when memory is short, then look again.
    pub clean: bool,
    /// `up --keep`: what slim leaves on, comma separated (Android apps, iOS categories or launchd labels).
    pub keep: Option<String>,
    /// `up --wait-network`: return only once the emulator's guest has a network address of its own.
    pub wait_network: bool,
    /// `up --file-backed`: boot from a snapshot whose RAM the emulator maps from a file, shared between emulators.
    pub file_backed: bool,
    pub background: bool,
    pub join: Option<String>,
    /// `up --port`: the emulator's console port, instead of the first free one from 5560.
    pub port: Option<u16>,
    /// `up --memory`: the Android guest's RAM in MB, instead of ddp's default.
    pub guest_memory: Option<u32>,
    /// `up --image`: the API level ddp_base is made from, instead of the newest installed.
    pub image: Option<u32>,
    pub name: Option<String>,
    pub on: Option<String>,
    pub action: Option<String>,
    pub what: Option<String>,
    pub value: Option<String>,
    pub by: Option<String>,
    pub path: Option<String>,
    pub request_id: Option<String>,
    pub until: Option<String>,
    pub expect: Option<PathBuf>,
    pub against: Option<PathBuf>,
    pub junit: Option<PathBuf>,
    pub settled: Option<String>,
    pub timeout: String,
    /// `connect --wait`: how long to keep trying while the app starts.
    pub connect_wait: Option<String>,
    pub ignore: Vec<String>,
    pub grep: Option<String>,
    /// `logs --level`: the least severe level to show.
    pub level: Option<String>,
    pub limit: Option<usize>,
    pub at: Option<String>,
    pub interactive: bool,
    pub changed: bool,
    pub within: Option<String>,
    pub depth: Option<i64>,
    pub start: Option<String>,
    pub end: Option<String>,
    pub curve: bool,
    pub where_: Option<String>,
    pub between: Option<(String, String)>,
    pub recordings: Vec<PathBuf>,
    pub out: String,
    pub url: Option<String>,
    pub per: String,
    pub skip: Vec<String>,
    pub tools: String,
    pub lines: Vec<String>,
    pub bail: bool,
    pub full: bool,
    pub filter: Option<String>,
    pub since: String,
    pub time: Option<String>,
    pub dir: Option<PathBuf>,
    pub method: Option<String>,
    pub body: Option<String>,
    pub status: Option<u16>,
    pub error: Option<String>,
    pub key: Option<String>,
    pub follow: bool,
    pub source: bool,
    pub force: bool,
    pub reset: bool,
    /// `launch --clock`: start an iOS app with ddp's clock library, for `ddp clock`.
    pub clock: bool,
    pub structure: bool,
    pub reference: Option<PathBuf>,
    pub masks: Vec<String>,
    pub screen: Option<PathBuf>,
    pub max: Option<String>,
    pub max_band: Option<String>,
    pub env: Vec<String>,
    pub through: Vec<String>,
    pub scale: Option<String>,
    pub launch_args: Vec<String>,
    pub set_value: Option<String>,
    pub since_launch: bool,
    /// `type --clear`: empty the field first.
    pub clear: bool,
    /// `wait --gone`: until no element matches.
    pub gone: bool,
}

const ABOUT: &str = "ddp: see what a Debug iOS/Android app draws, frame by frame, live or from a recording.

Start here (for agents): ddp skills get core
  The guides ship with the CLI, so they always match this version. `ddp doctor` when something fails.

  connect | launch | disconnect | doctor   attach to a running Debug app, or start it fresh; check the setup
  stop | clear | test                      stop the app; clear its data; run its instrumentation tests (Android)
  up | down | devices | version           a simulator or emulator of ddp's own for a run, removed after; what is running; which ddp
  tree | find | get | read | watch | eval  what is drawn, now or over a take (@refs from tree and find)
  record | wait | tap | type | press       take a recording, wait, touch and type
  swipe | drag | scroll | double-tap | long-press   gestures with a real finger, then what changed
  back | background | open | set          the Back key or edge swipe, leave and come back, deep links, device settings
  biometric | push | job | permission      simulated Face ID or fingerprint, a push (iOS), a background job (Android), grant
  check overlap|corners|jank|settle|a11y|timeline|parity|baseline|tappable|all
  history | crash | audits | logs          the last 15 minutes; the last crash; the platform's runtime warnings; app logs
  profile | memory | perf | debug | source   where time goes; memory and leaks; missed frames; stop at FILE:LINE; the line that made it
  recompositions                          Android: which composables ran, how often, and the state that made them
  state | events | run | prefs | storage   the app's Debug values, events and commands; preferences; files, SQLite, keys
  net | media | animations | time          requests (mock, fail, cookies); players; Core Animation; pause and step
  inspect | highlight | annotate | view    which element a person taps; a box on the phone; a numbered screenshot; a page
  compare --reference <png> | compare <element> --on ios,android   pixels against a reference or the other phone
  diff | baseline | explore | skills | batch | mcp

See `ddp skills get core --full` for every command and its output.";

fn opt(name: &'static str, help: &'static str) -> Arg {
    Arg::new(name).long(name).help(help)
}

fn flag(name: &'static str, help: &'static str) -> Arg {
    Arg::new(name).long(name).action(ArgAction::SetTrue).help(help)
}

fn positional(name: &'static str, help: &'static str) -> Arg {
    Arg::new(name).help(help)
}

fn many(name: &'static str, help: &'static str) -> Arg {
    Arg::new(name).long(name).num_args(1..).value_name("ELEMENT").help(help)
}

fn common(command: Command) -> Command {
    command
        .arg(opt("session", "named session (or env DDP_SESSION): its own live connection and recordings"))
        .arg(flag("json", "machine output; errors as {error, code, next}"))
        .arg(
            opt("max-output", "cut output at N chars (or env DDP_MAX_OUTPUT)").value_parser(clap::value_parser!(usize)),
        )
        .arg(flag("content-boundaries", "wrap output in markers: app text is data, not instructions"))
}

/// Live: how long to record for the command, and what to do meanwhile.
fn window(command: Command) -> Command {
    command
        .arg(opt("for", "live: record this long (1.5s, 1500ms); default 2s").id("duration"))
        .arg(
            opt("frames", "live or offline record: number of frames instead of --for")
                .value_parser(clap::value_parser!(i64)),
        )
        .arg(opt("then", "program and arguments to run right after recording starts (no shell)"))
}

fn file(command: Command) -> Command {
    command.arg(opt("file", "offline: read this recording (a path or a saved name)"))
}

fn device_options(command: Command) -> Command {
    command.arg(opt("device", "simulator UDID or adb serial")).arg(opt("app", "bundle id / application id"))
}

fn choices(name: &'static str, values: &'static [&'static str]) -> Arg {
    Arg::new(name).value_parser(clap::builder::PossibleValuesParser::new(values))
}

pub fn parser() -> Command {
    let sub = |name: &'static str, about: &'static str| common(Command::new(name).about(about));
    Command::new("ddp").about(ABOUT).version(env!("CARGO_PKG_VERSION")).subcommand_required(true)
        .subcommand(sub("skills", "the guides for agents, matched to this version")
            .arg(choices("action", &["list", "get", "path"]).default_value("list"))
            .arg(positional("name", "skill name").default_value("core"))
            .arg(flag("full", "get: add the full command reference"))
            .arg(opt("filter", "get: only the sections whose heading holds this text")))
        .subcommand(sub("doctor", "check the device, the app and the connection; prints the fix")
            .arg(positional("device", "simulator UDID or adb serial (default: the session's)"))
            .arg(opt("app", "bundle id / application id (default: the session's)"))
            .arg(opt("platform", "ios or android").value_parser(["ios", "android"])))
        .subcommand(sub("batch", "run several ddp commands in one call (arguments or stdin lines)")
            .arg(positional("lines", "commands without the leading \"ddp\", e.g. \"tree -i\"").num_args(0..))
            .arg(flag("bail", "stop at the first command that fails")))
        .subcommand(sub("connect", "attach to the running app (live mode)")
            .arg(positional("device", "simulator UDID or adb serial").required(true))
            .arg(opt("app", "bundle id / application id").required(true))
            .arg(opt("platform", "default: guessed from the device id").value_parser(["ios", "android"]))
            .arg(opt("wait", "keep trying this long while the app starts (15s): an `am instrument` run opens its endpoint seconds later").id("connect-wait")))
        .subcommand(sub("launch", "start the app fresh, with values for it, then connect (live mode)")
            .arg(positional("device", "simulator UDID or adb serial").required(true))
            .arg(opt("app", "bundle id / application id").required(true))
            .arg(opt("platform", "default: guessed from the device id").value_parser(["ios", "android"]))
            .arg(flag("reset", "clear the app's data first (its files and preferences), like a fresh install"))
            .arg(Arg::new("env").long("env").num_args(1).action(ArgAction::Append).value_name("KEY=VALUE")
                .help("a value for the app: iOS environment variable, Android launch intent string extra; repeat for more"))
            .arg(Arg::new("arg").long("arg").num_args(1).action(ArgAction::Append).allow_hyphen_values(true).value_name("ARG")
                .help("iOS: a launch argument, as an Xcode scheme passes it (--arg -SomeDefault --arg YES); repeat for more"))
            .arg(flag("clock", "iOS simulator: start the app with ddp's clock library, so ddp clock can move its wall clock")))
        .subcommand(sub("disconnect", "forget the live session; on Android also stop ddp's runner, which holds UiAutomation")
            .arg(opt("device", "Android device whose runner to stop (default: the session's)")))
        .subcommand(sub("up", "a simulator or emulator of ddp's own, from a warm base; installs and starts the app, then connects")
            .arg(opt("platform", "ios or android").value_parser(["ios", "android"]).required_unless_present("join"))
            .arg(opt("install", "app build to install: a .app folder (iOS) or an .apk (Android)").id("path"))
            .arg(flag("background", "Android: answer with the emulator's serial at once and boot it in a process of its own; ddp up --join <serial> waits for it"))
            .arg(opt("join", "wait for an up started with --background and give its answer and exit code").conflicts_with("background"))
            .arg(opt("app", "bundle id / application id to start and connect to"))
            .arg(opt("base", "base simulator name or AVD to start from (ddp-base / ddp_base, made on first use)").id("name"))
            .arg(opt("image", "Android: the API level of the system image ddp_base is made from on first use (default: the newest installed); a base already made on another level is refused")
                .value_parser(clap::value_parser!(u32).range(21..)))
            .arg(opt("gpu", "Android: draw on the graphics card through OpenGL (host) or Vulkan (vulkan), or in software; default: the emulator's own choice").value_parser(["host", "vulkan", "software"]))
            .arg(flag("cold", "Android: boot without a snapshot (slower; for when a snapshot's state is in doubt)"))
            .arg(opt("hwui", "Android: what the apps in the guest draw with (the property debug.hwui.renderer), set after the boot").value_parser(["skiagl", "skiavk"]))
            .arg(opt("min-free", "Android, Linux: refuse to boot with less memory available than this, in GB (default: the guest's RAM, see --memory, + 2; 0 for no bar, and no stall bar either)"))
            .arg(flag("clean", "Android, Linux: when memory is short, end the Gradle daemons Gradle marked idle (as ddp clean does) and look again; kept for a restart"))
            .arg(flag("slim", "the default, kept for callers that pass it: Android turns the built-in apps off after the boot, iOS the background services from the first boot"))
            .arg(flag("full", "keep the device stock. Android: the built-in apps stay on (search, assistant, messages, Chrome, the dialer...); by default they are turned off after the boot, so their background work does not take CPU from the tests. iOS: about 175 background services stay on (Siri, widgets, iCloud, Spotlight...); by default they are off from the first boot (simslim measured 4.0 GB down to 0.9 GB per simulator)").conflicts_with("slim"))
            .arg(opt("keep", "what slim leaves on, comma separated. Android: categories (browser, assistant, phone, google, files, system) or packages (com.android.chrome). iOS: categories (push and StoreKit are in store, universal links in web) or launchd labels (com.apple.apsd)").conflicts_with("full"))
            .arg(opt("memory", "Android: the guest's RAM in MB (default 1792, started with -lowram so the emulator keeps it instead of raising it to 2560; an app's full test set passed the same at 1792, with 0.5 to 0.9 GB less host memory per emulator); kept for a restart")
                .value_parser(clap::value_parser!(u32).range(1024..)))
            .arg(flag("file-backed", "Android, with --gpu host or vulkan: boot from a snapshot whose RAM the emulator maps from a file, so emulators from it share its clean pages (two measured 4.1 GB instead of 6.6 GB); each renderer gets a base of its own next to the base (<base>_vulkan, <base>_host) made on first use; off by default, as the emulator marks the feature unstable; kept for a restart"))
            .arg(flag("wait-network","Android: return only once the guest has a network address of its own (from the snapshot it comes 7 to 15 s after the boot), up to 30 s; kept for a restart"))
            .arg(opt("port", "Android: the emulator's console port, even, 5554 to 5682 (default: the first free one from 5560)")
                .value_parser(clap::value_parser!(u16))))
        .subcommand(sub("down", "shut down and remove a device `ddp up` made (default: the session's)")
            .arg(positional("device", "simulator UDID or emulator serial from `ddp up`"))
            .arg(flag("all", "every device `ddp up` made from this folder").id("full")))
        .subcommand(file(window(sub("record", "record frames (live, or offline by notification/broadcast)")
            .arg(opt("platform", "offline only").value_parser(["ios", "android"]))
            .arg(opt("app", "offline only: bundle id / application id"))
            .arg(opt("device", "offline only: simulator UDID or adb serial (or env DDP_DEVICE)"))
            .arg(opt("name", "keep this take under a name (never pruned); use it as --file NAME"))
            .arg(opt("on", "sessions to record at once, e.g. ios,android; --then may use {platform} {device} {app}; \
                            then check parity runs on the two takes")))))
        .subcommand(sub("watch", "live: print an element's changes frame by frame")
            .arg(positional("id", "element id, label or @ref").required(true))
            .arg(opt("until", "stop when true, e.g. 'border>3' or 'present=false' \
                               (fields: t present x y w h alpha fill border borderColor opacity draws)"))
            .arg(opt("for", "stop after this long (1.5s, 1500ms)").id("duration"))
            .arg(opt("then", "program to run once watching starts (no shell)")))
        .subcommand(sub("eval", "live: read one property of an element, or set it (iOS)")
            .arg(positional("id", "element id, label or @ref").required(true))
            .arg(positional("path", "iOS: element.<key path> or layer.<key path>; \
                                     Android: <modifier>.<property> (border.width) or semantics.<Key>").required(true))
            .arg(opt("set", "iOS: set it first, a number, true/false or #RRGGBB(AA); prints what UIKit reads back")
                .allow_hyphen_values(true)))
        .subcommand(sub("net", "live: the app's requests (redacted): see them, send one, or answer them yourself")
            .arg(choices("action", &["list", "get", "watch", "send", "mock", "fail", "cookies", "clear-cookies"]).required(true))
            .arg(positional("request_id", "get: request id from `ddp net list`; send: URL; mock, fail: URL pattern with *"))
            .arg(opt("until", "watch: stop when true, e.g. 'status>=400' or 'url~/api'"))
            .arg(opt("method", "send: GET, POST..."))
            .arg(opt("body", "send: request body; mock: response body"))
            .arg(opt("status", "mock: response status (default 200)").value_parser(clap::value_parser!(u16).range(100..600)))
            .arg(choices("error", &["offline", "host", "timeout", "refused", "unreachable", "lost", "cancelled", "failed"])
                .long("error").help("fail: what the app's client throws (default offline)"))
            .arg(opt("for", "mock, fail: how long to answer requests (default 10s)").id("duration"))
            .arg(opt("limit", "mock, fail: stop after this many requests").value_parser(clap::value_parser!(usize)))
            .arg(opt("then", "mock, fail: program to run meanwhile (no shell)")))
        .subcommand(sub("clock", "live, iOS simulator: freeze, move or speed up the wall clock the app reads (after ddp launch --clock)")
            .arg(choices("action", &["freeze", "travel", "scale", "reset", "status"]).required(true))
            .arg(positional("value", "freeze, travel: 2027-01-01T09:00:00Z or a move such as +1d, -2h30m; scale: factor (60)")
                .allow_hyphen_values(true)))
        .subcommand(sub("time", "live: pause, step, slow down or seek the app's animations")
            .arg(choices("action", &["pause", "resume", "step", "rate", "seek", "status"]).required(true))
            .arg(positional("value", "step: frames (default 1); rate: factor (0.1); seek: time from the pause point (500ms, -1s)")
                .allow_hyphen_values(true)))
        .subcommand(file(window(sub("read", "summarize what changed per element (--json: per-frame states)")
            .arg(opt("id", "one element (id, label or @ref): print its per-frame timeline")))))
        .subcommand(file(window(sub("check", "checks over a recording (live: records first)")
            .arg(choices("what", &crate::checks::CHECK_NAMES).required(true))
            .arg(opt("expect", "timeline: expected cases JSON (ddp skills get core --filter timeline)"))
            .arg(opt("against", "parity: the other platform's recording; baseline: its name"))
            .arg(opt("junit", "baseline: also write a JUnit XML report here")))))
        .subcommand(sub("tap", "live: tap an element with a real touch, once the app's hit test says a touch reaches it")
            .arg(positional("id", "element id, label or @ref; or x,y to touch a point").required(true))
            .arg(flag("force", "touch the center without the checks"))
            .arg(opt("device", "without the library: an iOS simulator or Android device (x,y in points on iOS, pixels on Android)")))
        .subcommand(sub("toggle", "live: turn a switch, checkbox or radio on or off with a real touch, confirmed by the state the app reports")
            .arg(positional("id", "element id, label or @ref: the control, or a row with one control inside").required(true))
            .arg(choices("value", &["on", "off"]).required(true)))
        .subcommand(sub("activate", "live: press an element through its accessibility action, as a screen reader does (no touch)")
            .arg(positional("id", "element id, label or @ref").required(true))
            .arg(opt("action", "another of its accessibility actions: increment or decrement (a slider), the label of one of the app's own, or on Android long-press, dismiss, expand, collapse, scroll-forward, scroll-back (default: its click)"))
            .arg(opt("device", "an iOS simulator or Android device; with the library the session's")))
        .subcommand(sub("swipe", "live: a quick finger move from one place to another, then what changed")
            .arg(positional("id", "from: an element (its center) or x,y").required(true))
            .arg(positional("value", "to: an element or x,y").required(true))
            .arg(opt("for", "how long the move takes (default 300ms)").id("duration"))
            .arg(Arg::new("through").long("through").num_args(1).action(ArgAction::Append).value_name("PLACE")
                .help("a place the finger passes on its way, in order (repeat for more legs); --for is spread by length"))
            .arg(opt("device", "without the library: an iOS simulator or Android device (x,y in points on iOS, pixels on Android)")))
        .subcommand(sub("drag", "live: hold, then move slowly to another place and let go, then what changed")
            .arg(positional("id", "from: an element (its center) or x,y").required(true))
            .arg(positional("value", "to: an element or x,y").required(true))
            .arg(opt("for", "how long the move takes after a 500ms hold (default 600ms)").id("duration"))
            .arg(Arg::new("through").long("through").num_args(1).action(ArgAction::Append).value_name("PLACE")
                .help("a place the finger passes on its way, in order (repeat for more legs); --for is spread by length"))
            .arg(opt("device", "without the library: an iOS simulator or Android device (x,y in points on iOS, pixels on Android)")))
        .subcommand(sub("pinch", "live: two fingers apart or together across a place (zoom a map, a photo), then what changed")
            .arg(positional("id", "an element (its center) or x,y").required(true))
            .arg(opt("scale", "how far apart the fingers end against how they start: 2 spreads (zoom in), 0.5 pinches").required(true))
            .arg(opt("for", "how long the move takes (default 400ms)").id("duration"))
            .arg(flag("force", "touch the center without the checks"))
            .arg(opt("device", "without the library: an Android device (iOS: not yet)")))
        .subcommand(sub("double-tap", "live: two quick taps, then what changed")
            .arg(positional("id", "an element (its center) or x,y").required(true))
            .arg(flag("force", "touch the center without waiting for the hit test to reach the element"))
            .arg(opt("device", "without the library: an iOS simulator or Android device (x,y in points on iOS, pixels on Android)")))
        .subcommand(sub("long-press", "live: hold a finger down, then what changed")
            .arg(positional("id", "an element (its center) or x,y").required(true))
            .arg(flag("force", "touch the center without waiting for the hit test to reach the element"))
            .arg(opt("for", "how long to hold (default 800ms)").id("duration"))
            .arg(opt("device", "without the library: an iOS simulator or Android device (x,y in points on iOS, pixels on Android)")))
        .subcommand(sub("type", "live: type into the focused field, as the keyboard does")
            .arg(positional("value", "the text").required(true))
            .arg(opt("into", "tap this element first (id, label or @ref)").id("id"))
            .arg(flag("clear", "without the library: empty the field first (the focused one, or --into's)"))
            .arg(opt("device", "without the library: an iOS simulator or Android device")))
        .subcommand(sub("scroll", "without the library: move the content, slowly and without a fling, then what changed")
            .arg(choices("value", &["up", "down", "left", "right"]).required(true))
            .arg(opt("to", "scroll until an element whose label holds this text (or with this id) is on screen").id("end"))
            .arg(opt("in", "scroll inside this element (a list, a carousel); default the whole screen").id("within"))
            .arg(opt("device", "an iOS simulator or Android device")))
        .subcommand(sub("walk", "a task walked step by step and kept as a file; replayed later with no model")
            .arg(choices("action", &["start", "end", "expect", "show", "list", "replay", "parity"]).required(true))
            .arg(positional("value", "start: the task in plain words; end: pass or fail; expect: an element; show, replay, parity: the walk (default the last)"))
            .arg(opt("note", "end: why it passed or failed").id("what"))
            .arg(opt("device", "start, replay: an app without the library on this device (default: the session's)"))
            .arg(opt("junit", "replay: also write a JUnit XML report here, one case per step"))
            .arg(opt("platform", "with --device: ios or android (default: guessed from the id)").value_parser(["ios", "android"])))
        .subcommand(sub("press", "live: press a key in the focused field")
            .arg(choices("value", &["Enter", "Tab", "Backspace", "Escape", "Up", "Down", "Left", "Right", "Home", "Recents", "Notifications"])
                .required(true).help("Enter, Tab, Backspace; without the library also Escape and the arrows, and on Android Home, Recents, Notifications"))
            .arg(opt("device", "without the library: an iOS simulator or Android device")))
        .subcommand(sub("prefs", "live: the app's UserDefaults (iOS) or SharedPreferences (Android), secrets redacted")
            .arg(choices("action", &["list", "set", "rm", "clear", "files"]).default_value("list"))
            .arg(positional("key", "set, rm: the key"))
            .arg(positional("value", "set: the value as text; the key keeps its type"))
            .arg(opt("in", "a suite (iOS) or preferences file (Android); default the app's own").id("name")))
        .subcommand(sub("storage", "live: the app's files, its SQLite databases read-only, its Keychain/Keystore names")
            .arg(choices("action", &["files", "read", "rm", "query", "keys"]).default_value("files"))
            .arg(positional("key", "files: a folder (default the app's home); read, rm: a file; query: a database file"))
            .arg(positional("value", "query: one SQL statement, run read-only"))
            .arg(opt("limit", "read: lines, query: rows to print").value_parser(clap::value_parser!(usize)).default_value("50")))
        .subcommand(sub("state", "live: values the app added in Debug; read, watch, and set the writable ones")
            .arg(choices("action", &["list", "get", "set", "watch"]).default_value("list"))
            .arg(positional("key", "get, set, watch: the value's name"))
            .arg(positional("value", "set: the new value, as JSON (500, true, \"text\") or plain text"))
            .arg(opt("until", "watch: stop when true, e.g. '>100', '>budget' (another app value) or 'total>100 and mode=done'"))
            .arg(opt("for", "watch: stop after this long (default 10s)").id("duration")))
        .subcommand(sub("run", "live: run a command the app added in Debug; without a name, list them")
            .arg(positional("name", "the command's name"))
            .arg(positional("value", "params as a JSON object")))
        .subcommand(sub("wait", "live: until an element is drawn, a label shows, or the screen settles")
            .arg(choices("by", &["id", "text"]))
            .arg(positional("value", "the id or the text"))
            .arg(opt("settled", "until nothing changes for this long (300ms)"))
            .arg(opt("timeout", "give up after this long").default_value("10s"))
            .arg(many("ignore", "--settled: elements that never stop (a spinner, a clock) and should not count"))
            .arg(flag("gone", "with id or text: until no element matches (a spinner or a toast gone)"))
            .arg(opt("device", "without the library: the accessibility tree of an iOS simulator or Android device")))
        .subcommand(file(device_options(sub("logs", "the app's log lines during the last take, at their time in it")
            .arg(flag("follow", "live: the last 100 lines, then each new one"))
            .arg(flag("since-launch", "the app process's lines since it started, the newest --limit of them, at their time of day"))
            .arg(flag("source", "--follow: where each line came from (iOS: subsystem and library)"))
            .arg(opt("for", "--follow: stop after this long").id("duration"))
            .arg(opt("grep", "only lines holding this text"))
            .arg(opt("level", "only lines of this level or a more severe one").value_parser(["debug", "info", "warn", "error"]))
            .arg(opt("limit", "at most this many lines").value_parser(clap::value_parser!(usize)).default_value("50")))))
        .subcommand(device_options(sub("crash", "the app's last crash as the platform recorded it, with its stack (the app may be gone)")))
        .subcommand(device_options(sub("media", "live: the players the platform shows (video layers, now playing), with their state; Android's media session without the library too")))
        .subcommand(sub("animations", "live, iOS: the Core Animation animations on screen, by layer"))
        .subcommand(sub("source", "live: where an element comes from in the app's code: the calls above it with file:line, and its modifiers")
            .arg(positional("id", "element id, label or @ref").required(true))
            .arg(flag("full", "also the calls inside androidx libraries")))
        .subcommand(sub("recompositions", "live, Android: which composables ran in a window, how often, and the state that made them run")
            .arg(opt("for", "how long to measure (default 3s)").id("duration"))
            .arg(opt("then", "program to run once measuring starts (no shell)"))
            .arg(flag("full", "also the composables inside androidx libraries")))
        .subcommand(sub("perf", "live: fps, refreshes missed, worst gap and the app's work per frame, for whatever is on screen")
            .arg(opt("for", "how long to measure (default 5s)").id("duration")))
        .subcommand(sub("events", "live: events the app sent in Debug (a rule that fired, a sync that ended)")
            .arg(flag("follow", "the kept ones, then each new one"))
            .arg(opt("for", "--follow: stop after this long").id("duration"))
            .arg(opt("grep", "only events whose name or fields hold this text"))
            .arg(opt("limit", "without --follow: the last this many").value_parser(clap::value_parser!(usize)).default_value("50")))
        .subcommand(device_options(sub("history", "the last 15 minutes from the app's flight recorder")
            .arg(choices("action", &["list", "at"]).default_value("list"))
            .arg(positional("time", "at: a time from the list, e.g. 14:31:02.5"))
            .arg(opt("since", "list: how far back (90s, 5m); default 15m").default_value("15m"))
            .arg(opt("for", "at: how long the take is").id("duration").default_value("2s"))
            .arg(opt("limit", "list: the last N lines").value_parser(clap::value_parser!(usize)).default_value("60"))
            .arg(opt("name", "at: keep the take under a name"))
            .arg(many("ignore", "list: elements to leave out (the ones that change in most frames already are)"))
            .arg(opt("dir", "read history files from this folder instead of the device"))))
        .subcommand(device_options(sub("set", "device settings: appearance, text size, reduce motion, locale, location, orientation, fold")
            .arg(choices("what", &["appearance", "text-size", "reduce-motion", "locale", "location", "orientation", "fold"]).required(true))
            .arg(positional("value", "appearance dark|light; text-size (both: default, largest; iOS: large, extra-large, \
                                      accessibility-large...; Android: small|large or a factor); reduce-motion on|off; locale es-ES; \
                                      location LAT,LON; orientation portrait|landscape (Android); \
                                      fold closed|half|open or the hinge angle 0-180 (Android emulator with a hinge)")
                .required(true))))
        .subcommand(device_options(sub("profile", "where the app spends its time, from the platform's sampler (sample, simpleperf)")
            .arg(opt("for", "how long to sample (default 3s)").id("duration"))))
        .subcommand(device_options(sub("debug", "stop once at a line with the platform's debugger: the stack and the locals, then the app runs on")
            .arg(positional("path", "iOS: File.swift:LINE (LLDB); Android: com.example.Class:LINE (jdb)").required(true)
                .value_name("FILE:LINE"))
            .arg(opt("for", "how long to wait for the line (default 30s)").id("duration"))
            .arg(opt("then", "program to run once the breakpoint is in, to make the line run (no shell)"))))
        .subcommand(sub("highlight", "live: draw a box over an element in the live app, for a person watching")
            .arg(positional("id", "element id, label or @ref").required(true))
            .arg(opt("for", "how long (default 3s)").id("duration")))
        .subcommand(device_options(sub("inspect", "live: wait for a person to tap an element on the phone, then say which it was")
            .arg(opt("for", "how long to wait (default 30s)").id("duration"))
            .arg(opt("dir", "read history files from this folder instead of the device"))))
        .subcommand(device_options(sub("memory", "the app's memory now, its leaks (iOS) or a heap dump, with the platform's tools")
            .arg(choices("action", &["summary", "leaks", "heap"]).default_value("summary"))))
        .subcommand(device_options(sub("audits", "runtime warnings the platform wrote in the app's log (SwiftUI, Auto Layout, StrictMode)")
            .arg(opt("since", "how far back (default 5m)").default_value("5m"))))
        .subcommand(device_options(sub("back", "go back: the Back key on Android, the edge swipe on iOS")))
        .subcommand(device_options(sub("background", "send the app to the background for a while, then bring it back")
            .arg(opt("for", "how long in the background (default 2s)").id("duration"))))
        .subcommand(device_options(sub("permission", "grant or revoke one of the app's permissions, as the platform's own switch does")
            .arg(choices("action", &["grant", "revoke"]).required(true))
            .arg(positional("value", "iOS: simctl privacy's service (camera, photos, location, contacts, microphone...); \
                                      Android: a runtime permission (CAMERA, POST_NOTIFICATIONS or android.permission.CAMERA)")
                .required(true))))
        .subcommand(sub("devices", "the booted simulators and adb devices, who leases them, and which sessions in this folder use them"))
        .subcommand(sub("lease", "take an adb device for this owner (env DDP_OWNER, default: this folder); other owners' commands for it are refused")
            .arg(positional("device", "adb serial").required(true)))
        .subcommand(sub("release", "give a leased device back")
            .arg(positional("device", "adb serial").required(true))
            .arg(flag("force", "also when another owner holds it (for an owner that is gone)")))
        .subcommand(sub("clean", "Linux: end the Gradle daemons that Gradle marked idle, and say what memory that freed"))
        .subcommand(sub("version", "which ddp this is, as a command: for a runner that passes subcommands only, not --version"))
        .subcommand(device_options(sub("biometric", "simulated Face ID / Touch ID or fingerprint: enroll, then match or fail")
            .arg(choices("action", &["enroll", "match", "fail"]).required(true))))
        .subcommand(device_options(sub("push", "iOS: deliver a push notification to the app, as APNs would")
            .arg(positional("path", "the payload JSON file ({\"aps\": {\"alert\": \"Hi\"}})").required(true))))
        .subcommand(device_options(sub("stop", "stop the app (Android am force-stop, iOS simctl terminate); ddp launch starts it again")))
        .subcommand(device_options(sub("clear", "clear the app's data, like a fresh install (Android pm clear; iOS its data container, the Keychain stays)")))
        .subcommand(device_options(sub("test", "Android: run the app's instrumentation tests (am instrument), then what passed, failed and was skipped")
            .arg(opt("class", "only this class, or Class#method; several with commas: A,B#method").id("filter"))
            .arg(opt("runner", "the instrumentation, package/runner, when the app has more than one").id("name"))
            .arg(Arg::new("env").long("env").num_args(1).action(ArgAction::Append).value_name("KEY=VALUE")
                .help("an argument for the tests (am instrument -e KEY VALUE); repeat for more; notClass=A#method,B leaves tests out"))
            .arg(opt("stall", "stop the run when no test starts or finishes for this long (5m), or for 3 times what the running test took when it last ran when that is longer; default: wait for it"))
            .arg(opt("restarts", "how often an emulator `ddp up` made is started again when it dies or freezes in the run, which then goes on with the tests that are left (3; 0: stop there); needs --install")
                .value_parser(clap::value_parser!(usize)))
            .arg(flag("no-focus-check", "do not check first that an app's window can take the focus on the device"))
            .arg(flag("rerun-failed", "run each failed test once more after the run; one that passes then is FLAKY, not failed"))
            .arg(Arg::new("install").long("install").num_args(1).action(ArgAction::Append).value_name("APK")
                .help("an APK to put on every device first (the app, the test APK); not sent again when the device has the same bytes; repeat for more"))
            .arg(opt("on", "split the run over these devices, by how long each test took last time, all at once: emulator-5560,emulator-5562"))
            .arg(opt("junit", "also write a JUnit XML report here, one case per test, as the runner reported it"))))
        .subcommand(device_options(sub("job", "Android: run one of the app's scheduled jobs now (JobScheduler, WorkManager)")
            .arg(positional("value", "the job id").required(true))))
        .subcommand(sub("compare", "how far the screen is from a reference image, or one element from the other phone")
            .arg(positional("id", "an element: its pixels in the app's windows (without it, the device's whole screen)"))
            .arg(opt("reference", "a reference image (PNG; on macOS any image sips opens), scaled to the screen's width"))
            .arg(opt("on", "with an element: two sessions to compare it across, e.g. ios,android"))
            .arg(opt("device", "without a session: simulator UDID or adb serial"))
            .arg(opt("platform", "default: guessed from the device id").value_parser(["ios", "android"]))
            .arg(many("ignore", "elements to leave out of the scores, such as a clock (needs a session)"))
            .arg(Arg::new("mask").long("mask").num_args(1).action(ArgAction::Append).value_name("X,Y,W,H")
                .help("the whole screen: a rectangle in screenshot pixels to leave out, such as the status bar; repeat for more"))
            .arg(opt("screen", "the whole screen: a saved screenshot instead of the device's, to compare offline"))
            .arg(flag("structure", "with --on and no element: what each phone draws by label, not pixels; sessions or device ids"))
            .arg(opt("max", "exit 1 when more than this share of pixels differ overall (5 or 5%)"))
            .arg(opt("max-band", "exit 1 when more than this share of pixels differ in any band (20 or 20%)"))
            .arg(opt("out", "where to write the side-by-side PNG").default_value("ddp-compare.png")))
        .subcommand(device_options(sub("screenshot", "the screen as the device takes it, as a PNG (pixels)")
            .arg(positional("out", "where to write the PNG").default_value("ddp-screen.png"))
            .arg(opt("of", "only this element (id, label or @ref), cut from the screen").id("id"))))
        .subcommand(sub("video", "the screen as a video from the device's own recorder, with ddp's touches drawn on it at stop (ffmpeg)")
            .arg(choices("action", &["start", "stop"]).required(true))
            .arg(positional("out", "stop: where to write the MP4").default_value("ddp-video.mp4"))
            .arg(opt("device", "simulator UDID or adb serial; default: the session's")))
        .subcommand(sub("annotate", "live: a screenshot with numbered boxes, label N is @eN")
            .arg(positional("out", "where to write the PNG").default_value("ddp-annotated.png")))
        .subcommand(sub("explore", "live: tap each control once, record it, run check all on each")
            .arg(opt("per", "how long to record after each tap").default_value("2s"))
            .arg(many("skip", "controls not to tap")))
        .subcommand(sub("mcp", "a Model Context Protocol server on stdio (tools: core, live, checks, all)")
            .arg(opt("tools", "comma-separated profiles: core, live, checks, all").default_value("core")))
        .subcommand(file(sub("view", "a local HTML page of a take, frame by frame, for people")
            .arg(positional("out", "where to write the page").default_value("ddp-take.html"))))
        .subcommand(device_options(sub("open", "open a deep link or URL on the device")
            .arg(positional("url", "the link").required(true))))
        .subcommand(file(sub("baseline", "keep a take under ddp-baselines/ to check against later")
            .arg(choices("action", &["save"]).required(true))
            .arg(positional("name", "the baseline's name").required(true))))
        .subcommand(file(window(sub("tree", "elements and what they drew at one moment (live: now)")
            .arg(opt("device", "without the library: the platform's accessibility elements on an iOS simulator or Android device"))
            .arg(opt("at", "offline: time (1.5s, 1500ms, 1500); default the last frame"))
            .arg(opt("id", "only this element"))
            .arg(Arg::new("interactive").short('i').long("interactive").action(ArgAction::SetTrue)
                .help("elements only, no paint nodes"))
            .arg(Arg::new("changed").short('c').long("changed").action(ArgAction::SetTrue)
                .help("only elements that change in the recording (live: records --for first)"))
            .arg(opt("within", "only this element and what is inside it"))
            .arg(Arg::new("depth").short('d').long("depth").value_parser(clap::value_parser!(i64))
                .help("nesting levels to print (0: top level only)")))))
        .subcommand(file(window(sub("get", "one element per frame over a time window")
            .arg(positional("id", "element id, label or @ref").required(true))
            .arg(opt("from", "time (1.5s, 1500ms)").id("start"))
            .arg(opt("to", "time (1.5s, 1500ms)").id("end"))
            .arg(flag("curve", "each move as from -> to, duration, delay and easing (or spring overshoot)")))))
        .subcommand(file(window(sub("find", "elements by text or id, or drawn nodes matching --where")
            .arg(positional("by", "text | id | role (without the library: the type tree prints)"))
            .arg(positional("value", "part of a label (text) or an element id (id)"))
            .arg(opt("where", "e.g. 'kind=draw and alpha>0'; fields: t z kind op owner source fill border \
                               borderColor corner opacity alpha x y w h; operators = != > < >= <= ~(contains)"))
            .arg(Arg::new("between").long("between").num_args(2).value_names(["FROM", "TO"]).allow_hyphen_values(true))
            .arg(opt("limit", "at most this many rows").value_parser(clap::value_parser!(usize)).default_value("20"))
            .arg(opt("device", "without the library: text or id in the accessibility tree of an iOS simulator or Android device")))))
        .subcommand(sub("diff", "two recordings (default: the last two takes): the screen, or one element")
            .arg(positional("recordings", "0, 1 (against the last take) or 2 recordings").num_args(0..))
            .arg(opt("id", "one element frame by frame; without it, the screen at the end of each"))
            .arg(Arg::new("ignore").long("ignore").num_args(1..).value_name("FIELD")
                .help("fields to leave out: frame alpha fill border borderColor opacity draws")))
}

fn has(matches: &ArgMatches, id: &str) -> bool {
    matches.try_contains_id(id).unwrap_or(false)
}

fn string(matches: &ArgMatches, id: &str) -> Option<String> {
    if !has(matches, id) {
        return None;
    }
    matches.try_get_one::<String>(id).ok().flatten().cloned()
}

fn strings(matches: &ArgMatches, id: &str) -> Vec<String> {
    if !has(matches, id) {
        return Vec::new();
    }
    matches.try_get_many::<String>(id).ok().flatten().map(|v| v.cloned().collect()).unwrap_or_default()
}

fn boolean(matches: &ArgMatches, id: &str) -> bool {
    has(matches, id) && matches.try_get_one::<bool>(id).ok().flatten().copied().unwrap_or(false)
}

fn number<T: Clone + Send + Sync + 'static>(matches: &ArgMatches, id: &str) -> Option<T> {
    if !has(matches, id) {
        return None;
    }
    matches.try_get_one::<T>(id).ok().flatten().cloned()
}

/// Parses argv (without the program name). Err holds clap's message and exit code.
pub fn parse(argv: &[String]) -> Result<Args, clap::Error> {
    let given = argv.to_vec();
    let mut argv = given.clone();
    if argv.len() >= 2 && argv[0] == "time" && argv[1] == "seek" {
        argv.insert(2, "--".into()); // so a rewind like `seek -400ms` is a value, not a flag
    }
    let matches = parser().try_get_matches_from(std::iter::once("ddp".to_string()).chain(argv))?;
    let (command, m) = matches.subcommand().unwrap();
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let between = strings(m, "between");
    Ok(Args {
        argv: given,
        command: command.to_string(),
        session: string(m, "session").or_else(|| env("DDP_SESSION")),
        json: boolean(m, "json"),
        max_output: number::<usize>(m, "max-output").or_else(|| env("DDP_MAX_OUTPUT").and_then(|v| v.parse().ok())),
        content_boundaries: boolean(m, "content-boundaries") || env("DDP_CONTENT_BOUNDARIES").is_some(),
        shared: false,
        file: string(m, "file").map(PathBuf::from),
        duration: string(m, "duration"),
        frames: number::<i64>(m, "frames"),
        then: string(m, "then"),
        id: string(m, "id"),
        device: string(m, "device"),
        app: string(m, "app"),
        platform: string(m, "platform"),
        gpu: string(m, "gpu"),
        stall: string(m, "stall"),
        installs: if command == "test" { strings(m, "install") } else { Vec::new() },
        cold: boolean(m, "cold"),
        hwui: string(m, "hwui"),
        restarts: number::<usize>(m, "restarts"),
        no_focus_check: boolean(m, "no-focus-check"),
        rerun_failed: boolean(m, "rerun-failed"),
        min_free: string(m, "min-free"),
        clean: command == "up" && boolean(m, "clean"),
        keep: if command == "up" { string(m, "keep") } else { None },
        wait_network: command == "up" && boolean(m, "wait-network"),
        file_backed: command == "up" && boolean(m, "file-backed"),
        background: command == "up" && boolean(m, "background"),
        join: if command == "up" { string(m, "join") } else { None },
        port: number::<u16>(m, "port"),
        guest_memory: if command == "up" { number::<u32>(m, "memory") } else { None },
        image: if command == "up" { number::<u32>(m, "image") } else { None },
        name: string(m, "name"),
        on: string(m, "on"),
        action: string(m, "action"),
        what: string(m, "what"),
        value: string(m, "value"),
        by: string(m, "by"),
        path: string(m, "path"),
        request_id: string(m, "request_id"),
        until: string(m, "until"),
        expect: string(m, "expect").map(PathBuf::from),
        reference: string(m, "reference").map(PathBuf::from),
        masks: strings(m, "mask"),
        screen: string(m, "screen").map(PathBuf::from),
        max: string(m, "max"),
        max_band: string(m, "max-band"),
        env: strings(m, "env"),
        through: strings(m, "through"),
        scale: if command == "pinch" { string(m, "scale") } else { None },
        launch_args: strings(m, "arg"),
        set_value: string(m, "set"),
        against: string(m, "against").map(PathBuf::from),
        junit: string(m, "junit").map(PathBuf::from),
        settled: string(m, "settled"),
        timeout: string(m, "timeout").unwrap_or_else(|| "10s".into()),
        connect_wait: string(m, "connect-wait"),
        ignore: strings(m, "ignore"),
        grep: string(m, "grep"),
        level: string(m, "level"),
        limit: number::<usize>(m, "limit"),
        at: string(m, "at"),
        interactive: boolean(m, "interactive"),
        changed: boolean(m, "changed"),
        within: string(m, "within"),
        depth: number::<i64>(m, "depth"),
        start: string(m, "start"),
        end: string(m, "end"),
        curve: boolean(m, "curve"),
        where_: string(m, "where"),
        between: (between.len() == 2).then(|| (between[0].clone(), between[1].clone())),
        recordings: strings(m, "recordings").into_iter().map(PathBuf::from).collect(),
        out: string(m, "out").unwrap_or_default(),
        url: string(m, "url"),
        per: string(m, "per").unwrap_or_else(|| "2s".into()),
        skip: strings(m, "skip"),
        tools: string(m, "tools").unwrap_or_else(|| "core".into()),
        lines: strings(m, "lines"),
        bail: boolean(m, "bail"),
        full: boolean(m, "full"),
        filter: string(m, "filter"),
        since: string(m, "since").unwrap_or_else(|| "15m".into()),
        time: string(m, "time"),
        dir: string(m, "dir").map(PathBuf::from),
        method: string(m, "method"),
        body: string(m, "body"),
        status: number::<u16>(m, "status"),
        error: string(m, "error"),
        key: string(m, "key"),
        follow: boolean(m, "follow"),
        since_launch: boolean(m, "since-launch"),
        source: boolean(m, "source"),
        force: boolean(m, "force"),
        id_from_ref: false,
        reset: boolean(m, "reset"),
        clock: boolean(m, "clock"),
        structure: boolean(m, "structure"),
        clear: boolean(m, "clear"),
        gone: boolean(m, "gone"),
    })
}
