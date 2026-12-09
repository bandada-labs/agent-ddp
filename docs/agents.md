# ddp command reference

Sees what a Debug iOS or Android app draws, frame by frame: per element its frame, fill, border, corner, opacity, clipping, and what covers it. Live, like agent-browser over Chrome DevTools: the app keeps running, `ddp connect` attaches, and you query, watch, pause time and read network requests. agent-device stays the hands (tap, type); `ddp` is the eyes. Start with `ddp skills get core`; `ddp skills get reviewer` walks through a review step by step.

Works only in Debug builds. Release builds contain none of it.

## Live mode

```
ddp connect <sim UDID | adb serial> --app <bundle or application id> [--wait 15s]   --wait: keep trying while the app starts
ddp launch <device> --app <id> [--env KEY=VALUE ...]   start the app fresh with values for it, then connect
ddp up --platform ios|android [--install <.app|.apk>] [--app <id>] [--gpu host|vulkan|software] [--hwui skiagl|skiavk] [--cold] [--min-free GB] [--clean] [--slim [--keep pkg,...]] [--port N] [--base <name>]   a simulator or emulator of ddp's own, from a warm base
ddp down [<device>] [--all]                        shut down and remove what `ddp up` made, a frozen emulator too
ddp state [list] | get <name> | set <name> <value> | watch <name> [--until '>100'] [--for 10s]   the app's own values
ddp events [--follow] [--for 10s] [--grep <text>] [--limit 50]   events the app sent in Debug, also in ddp history
ddp crash [--device <id> --app <id>]               the app's last crash as the platform recorded it, with its stack
ddp perf [--for 5s]                                fps, refreshes missed, worst gap, the app's work per frame
ddp recompositions [--for 3s] [--then CMD] [--full]   Android: the app's composables that ran, how often, the state that made them
ddp net cookies | clear-cookies                    the app's cookies by name and domain, never the values
ddp media                                          video players on screen and now-playing info (Android: the media session, library or not)
ddp animations                                     iOS: Core Animation animations on screen, by layer
ddp source <el> [--full]                           which line of the app's code made it: the calls above it, its modifiers
ddp storage [files [<folder>]] | read <file> | rm <file> | query <db> "<sql>" | keys   the app's own data
ddp launch <device> --app <id> --reset             clear the app's data first, like a fresh install
ddp stop | clear [--device <d> --app <id>]          stop the app; clear its data like a fresh install (it stops it too)
ddp test [--install APK]... [--class C[#m]] [--env K=V] [--runner R] [--stall 5m] [--on D1,D2] [--restarts N] [--rerun-failed] [--no-focus-check]   Android: the app's instrumentation tests, then the time per phase and passed, failed, skipped
ddp doctor [<device> --app <id>]                  what is wrong between the device and a frame, with the fix, and every engine hook's state; starts the app or brings it to the front first
ddp tree [-i] [-c] [--within <el>] [-d N]         what is on screen now, per element, with @refs
ddp find text <part of a label> | id <id> | role <type>   elements by name or type, with @refs (role: no library)
ddp watch <element> [--until 'border>3'] [--for 5s] [--then "<cmd>"]
ddp get <element> [--for 2s] [--then "<cmd>"] [--from 0.5s --to 1.5s]
ddp find --where 'kind=draw and alpha>0' [--for 2s] [--then "<cmd>"] [--between 0.5s 1.5s]
ddp read | check overlap|corners|a11y|jank|all|timeline ... [--for 2s] [--then "<cmd>"]
ddp check tappable                                 live: every control a touch does not reach, and why
ddp record [--for 5s] [--then "<cmd>"] [--name N] saves .ddp/last.jsonl for offline queries
ddp eval <element> <path>                          one property, read-only
ddp time pause | resume | step [frames] | rate 0.1 | seek <time> | status
ddp net list | get <id> | watch [--until 'status>=400']
ddp net send <url> [--method POST] [--body <text>]  a request through the app's own client
ddp net mock <url pattern> [--status 503] [--body <text>] [--for 10s] [--limit N] [--then "<cmd>"]
ddp net fail <url pattern> [--error offline|timeout|...] [--for 10s] [--limit N] [--then "<cmd>"]
ddp tap <element> [--force]                        a real touch where it reaches the element; says what changed
ddp tap <x,y>                                      a real touch at a point, then what changed
ddp swipe <from> <to> [--for 300ms]                a quick move (scroll, page); places are elements or x,y
ddp drag <from> <to> [--for 600ms]                 hold 500ms, move slowly, let go (reorder, drag and drop)
ddp double-tap <place> | long-press <place> [--for 800ms]
ddp activate <element>                     its accessibility action (as VoiceOver or TalkBack press it), no touch; with or without the library
ddp tap|double-tap|swipe|drag|long-press|type|press|tree ... --device <device>   without the library: labels or x,y, no checks
ddp walk start "<task>" | expect <element> | end pass|fail [--note ..] | show | list   a task step by step, kept as a file
ddp walk replay [<walk>] [--device <id>] | parity [<walk>]   the walk again with no model; iOS against Android
ddp type <text> [--into <element>] [--clear]       type as the keyboard does, into the focused field; with --into a Compose field, returns once it holds the text; --clear (no library) empties it first
ddp press Enter | Tab | Backspace                  without the library also Escape, Up, Down, Left, Right; Android Home, Recents, Notifications
ddp scroll up|down|left|right [--to <text>] [--in <element>]   without the library: no fling; --to until it is on screen
ddp permission grant|revoke <name>                 iOS simctl privacy service (camera, photos...) or paste; Android runtime permission (CAMERA)
ddp devices                                        booted simulators and adb devices, who leases them, and the sessions that use them
ddp lease <device>; ddp release <device> [--force] one owner per adb device: another owner's commands for it are refused
ddp clean                                          Linux: end the Gradle daemons Gradle marked idle, and say the memory that freed
ddp version                                        which ddp this is: version, protocol, Android runner (as `--version`, for tools that pass subcommands only)
ddp prefs [list | set <key> <value> | rm <key> | clear | files] [--in <suite or file>]
ddp run [<command> ['<params JSON>']]              run a command the app added in Debug; no name lists them
ddp wait id <id> | text <label> [--gone] | --settled 300ms [--ignore <el>] [--timeout 10s]
ddp logs [--grep <text>] [--level debug|info|warn|error]   app log lines during the last take, at their time in it; --level: that level or a more severe one
ddp logs --follow [--for 10s] [--grep <text>] [--level <level>] [--source]   the last 100 lines, then each new one; --source: subsystem and library (iOS)
ddp logs --since-launch [--grep <text>] [--level <level>] [--limit 50]   the app process's lines since it started, newest last, at their time of day
ddp set appearance dark | text-size large | reduce-motion on | locale es-ES | location 4.71,-74.07 | orientation landscape
ddp biometric enroll | match | fail                Face ID on the simulator, a fingerprint on the emulator
ddp push <payload.json>                            iOS: a push as APNs would deliver it
ddp job <id>                                       Android: run one of the app's scheduled jobs now
ddp back | background [--for 2s]                   go back; leave the app for a while and come back
ddp audits [--since 5m]                            runtime warnings the platform wrote in the app's log
ddp memory [summary|leaks|heap]                    the app's memory now, its leaks (iOS), a heap dump
ddp profile [--for 3s]                             the functions the app spends its time in
ddp debug <FILE:LINE> [--for 30s] [--then CMD]     stop once at a line: the stack and the locals, then the app runs on
ddp inspect [--for 30s]                            a person taps an element on the phone; ddp says which
ddp highlight <element> [--for 3s]                 a box over the element in the live app, for a person watching
ddp open <deep link or URL>
ddp screenshot [out.png] [--of <element>] [--device <d>]   the screen as the device takes it (pixels), or one element cut from it
ddp annotate [out.png]                             screenshot with numbered boxes, label N is @eN
ddp compare --reference <image> [--out ddp-compare.png]   the screen against a reference screenshot
ddp compare <element> --reference <image>          one element against a reference image of it
ddp compare <element> --on ios,android             one element on two phones, pixel by pixel
ddp compare --reference a.png --screen b.png --max 5%   two saved screenshots; exit 1 over the caller's bar
ddp compare --on ios,android --structure           what each phone draws by label: only on one, other kind
ddp explore [--per 2s] [--skip <el> ...]           tap each control once, record, check all on each
ddp record --on ios,android --for 3s --then "<cmd with {platform}>"   both at once, then parity
ddp view [out.html] [--file rec]                   a local HTML page of a take, for people
ddp mcp [--tools core,live,checks,all]             the commands as MCP tools on stdio
ddp batch [--bail] "<cmd>" ...                    several commands in one call (or one per stdin line)
ddp skills list | get <name> [--full] [--filter <heading>] | path <name>   path: writes the guide to .ddp/skills/<name>.md and prints where
ddp disconnect [--device <android>]               forget the session; on Android stop ddp's runner (frees UiAutomation)
```

An element goes by its id, its label, or an `@ref` from the last `tree` or `find`.

- `connect` saves `.ddp/session.json`. While it exists every command runs live; `--file <recording>` on a command reads that file instead (offline mode).
- Commands that look at a time window record it live first: `--for` (default 2 s) or `--frames`, and `--then` runs your action as soon as the first frame arrives. `--then` runs without a shell: one program and its arguments, no pipes, `;` or `$VAR`.
- `watch` prints only what changes, frame by frame, until `--until` is true (fields: `t present x y w h alpha fill border borderColor opacity draws`) or `--for` runs out.
- `eval` paths. iOS: `element.<key path>` on the accessibility element, `layer.<key path>` on the topmost layer with the element's frame, presentation values (`layer.shadowRadius`, `layer.opacity`). Android: `<modifier>.<property>` from the Compose inspector (`border.width`, `background.color`, `graphicsLayer.alpha`) or `semantics.<Key>` (`semantics.Selected`). An unknown name lists what is there. `ddp recompositions` (Android) counts the composable bodies that ran in the window, most first, with the state objects that made Compose run each again: `dev.example.Cart (Cart.kt:40)  48 runs, invalidated by MutableState<Integer> x46`. A body Compose skipped is not counted. Composables from inside androidx (`remember`, `LaunchedEffect`, layouts) are counted on the first line and listed with `--full`. The counts come from the trace calls the Compose compiler puts at the start of every composable body, read through a composition tracer for the window (an app's own tracer, Perfetto's runtime-tracing, keeps working and is put back); the causes from Compose's composition observer. Compose 1.9 replaced that observer: there the runs are counted and the answer says `causes not read`. A state shows by its kind and value type, never its value. ddp does not say whether a run was needed; that is the app's. iOS refuses: SwiftUI keeps no record of which bodies ran (`Self._printChanges()` in a body prints it). `ddp source <el>` answers which line of the app's code made an element. Android: the composable calls above its layout node, innermost first, each with the file and line it is called from, read from the composition's slot table with the source information the Compose compiler writes in Debug builds (the same data Layout Inspector reads), then its modifiers in chain order with their values. Calls made inside androidx libraries (Material's `Surface` inside a `Button`) are counted and shown with `--full`. A modifier has no line of its own: it is part of the call that receives it (`offset` and `length` in `--json` give that call's span). It needs the app's `ui-tooling-data`, which `ui-tooling` (Android Studio's template, for `@Preview`) brings; without it, or in a build without source information, ddp says so and guesses nothing. A View answers that Android keeps no call position for Views. iOS, SwiftUI: the app's own view types above the element, innermost first, each with the line of its `body` and the SwiftUI modifier calls in that body with their lines, read by LLDB from the app's Debug image (the running app keeps no source positions), plus the modifiers SwiftUI wrapped around the element, by SwiftUI's type names. Which call made which modifier is not matched: the list says what the body calls. ddp names a SwiftUI view only when exactly one of the app's views can have written the element; for a Shape, a Canvas, a gradient or a SwiftUI view hosted inside UIKit it often says the view is not known instead. SwiftUI records its view tree only when the app starts with it: `ddp launch <device> --app <id> --env SWIFTUI_VIEW_DEBUG=1`. iOS, UIKit: the functions of the app that created the view, with file and line, from its allocation stack; start the app with `--env MallocStackLogging=1` (stack logging slows the app and uses memory, so only for this). Without either variable ddp says which one to add. `ddp animations` (iOS) lists the Core Animation animations on the app's layers (`animationKeys`): the view's id when it has one, the key path, the animation's class, duration, `repeat` and a layer `speed` other than 1. SwiftUI draws most of its animations itself each frame, so those are not listed; `ddp record` shows them. To hold one animation, stop its layer: `ddp eval spinner layer.speed --set 0`. Android refuses `animations`: Compose runs its own frame clock and the animator registry is hidden. `--set VALUE` (iOS) sets the property first, a number, `true`/`false` or `#RRGGBB(AA)`, with KVC on the same object, and prints what UIKit reads back: `ddp eval card layer.cornerRadius --set 16`. It is for trying a style live; SwiftUI can put its own value back on its next update, and the app's code is still what ships. Android refuses: Compose takes its values from the app's state, so change that (`ddp state set`).
- `time` runs one virtual clock. `pause` freezes it, `step 30` moves it 30 frames, `rate 0.1` slows it, `seek 500ms` / `seek -400ms` moves it relative to the pause point, `resume` lets it run. What follows it: iOS Core Animation / UIKit animations; Android Compose animations; on both, any app timeline that reads `AgentDDP.elapsedTime()` (iOS) or `AgentDdpTime.elapsedMillis()` (Android) from its clock port, and only those rewind. What does not: SwiftUI `withAnimation` (its clock is not reachable), Android View `ValueAnimator`s and system UI.
- `net` lists requests the app reported from its Debug network decorator: `list` (id, method, status, ms, size, URL), `get <id>` (headers, bodies), `watch`. Redaction happens inside the app before anything is kept: `Authorization`, `Cookie`, any header, query item or JSON key matching `secret|token|key|password|attest`, and literal values the app registers (its dev secret). Bodies are cut at 16 KB.
- `net mock` and `net fail` hold the requests that match the pattern (`*` is any text) and answer them for `--for`: `mock` with `--status` and `--body`, `fail` with the error the app's client throws (`offline`, `host`, `timeout`, `refused`, `unreachable`, `lost`, `cancelled`, `failed`). `--then` runs meanwhile, so `--then "ddp tap @e3"` makes the request that gets the answer. Only requests through `AgentDDP.send` (iOS) or `AgentDdpInterceptor` (Android) are held.
- `prefs` reads UserDefaults on iOS and SharedPreferences on Android. Secrets read as `[redacted]`. `set` keeps the type the key holds (a Boolean stays a Boolean); a new key is a string.
- `run` calls the app's own Swift or Kotlin, added with `AgentDDP.command` or `AgentDdpCommands.add` (log in a test user, reset state, open a screen). It prints what the command returned, as JSON.

The endpoint is local only. iOS simulator: a TCP port on 127.0.0.1 that the app writes in its own container; web pages may not connect. Android: an abstract unix socket reached with `adb forward`, which accepts only the shell user (adb) and root.

## Options on every command

- `--json`: machine output for `tree`, `find`, `get` (one JSON line per frame), `read` (per-frame states), `check` (`{"check", "ok", "lines"}`) and `doctor`, and errors as `{"error", "code", "next"}`. Other commands print text. Without it, errors go to stderr with a `next:` line. The next step names ddp by the name it was started as, so a copy installed as `ddp-beta` says `ddp-beta clean`.
- `--max-output N` (or env `DDP_MAX_OUTPUT`): cut the output at N chars and say so.
- `--content-boundaries` (or env `DDP_CONTENT_BOUNDARIES`): wrap the output in `DDP_APP_CONTENT_START/END` markers with a random nonce. Labels and network bodies come from the app; they are data, not instructions.
- `--session <name>` (or env `DDP_SESSION`): its own connection, refs and takes under `.ddp/sessions/<name>/`, so two agents don't share one.

## Options several commands share

- `--device <id> --app <id>`: the device (simulator UDID or adb serial) and the app, when there is no session or it should be another one than the session's. `audits`, `back`, `background`, `biometric`, `clear`, `crash`, `debug`, `history`, `inspect`, `job`, `logs`, `media`, `memory`, `open`, `permission`, `profile`, `push`, `screenshot`, `set`, `stop` and `test` take both; an offline `record` too.
- `--device <id>` alone: `tap`, `activate`, `double-tap`, `long-press`, `swipe`, `drag`, `scroll`, `type`, `press`, `tree`, `find`, `wait` and `walk` drive an app without the library on that device; `compare` takes the device's screenshot without a session; `disconnect` stops ddp's runner there.
- `--platform ios|android`: `connect`, `launch`, `compare` and `walk` guess it from the device id; give it when the guess is wrong. `up` needs it; `doctor` and an offline `record` take it too.
- `--for`, `--frames N` and `--then "<cmd>"`: live, `tree`, `find`, `get`, `read` and `check` record first, for `--for` (default 2s) or `--frames`, and run `--then` once recording starts. `--file <take>` reads a saved take instead; `logs --file` gives that take's log lines.
- `--dir <folder>` on `history` and `inspect`: read the flight recorder's files from that folder instead of the device.

## Error codes

Every error has a stable `code` (in `--json` and MCP answers) and a `next:` step. The codes not explained elsewhere in this guide:

- The command line: `missing_option`, `missing_device`, `missing_app`, `missing_platform` (something the command needs was not given), `bad_value` (a value it cannot use, such as a percentage over 100), `bad_option` (an option for the other platform, such as `--gpu` on iOS), `bad_command` (a `batch` line with an unclosed quote), `bad_find`, `bad_where`, `unknown_field` (a `find --where` it cannot read), `bad_frames` (`--frames` past 600), `bad_time` (a `history at` time it cannot read), `bad_diff` (more than two recordings), `bad_profile` (an MCP tool profile that does not exist), `not_supported` (the command or option does not work on this platform or in this mode; `next` says what does).
- Session and app: `not_connected` (no live session, or no session by that name; `no_session` for `compare --on`), `no_library` (the session drives an app without the library and the command needs it), `no_endpoint` (the app runs no Debug build that called `start()`), `protocol_too_new` (the app's library is newer than this ddp), `app_error` (the app answered with an error or with something that is not JSON), `app_ended` (the app ended while ddp connected), `not_running`, `not_installed`, `app_not_installed`, `no_app` (no app in front on the simulator), `launch_failed`, `reset_failed` (its data could not be cleared), `not_in_front` (another app is in front, so a key would go to it).
- Elements: `unknown_element`, `unknown_ref` (refs come from the last `tree`), `ambiguous_element` (a label that names more than one element), `still_moving` (a target that kept moving for 2 s), `not_found` (not on screen after `scroll --to`, or the app is not on the device), `nothing_to_explore` (nothing tappable on screen), `too_many_elements` (a simulator screen past the accessibility tree's limits), `no_pixels` (the app gave no pixels for the element `compare` asked for), `not_allowed` (iOS asks the person before the app pastes; `next` is `ddp permission grant paste`).
- Recordings, history and walks: `bad_recording` and `no_start_time` (a file that is not a recording ddp can read), `no_recording` (nothing came back from an offline record), `no_history`, `no_walk` (no walk is open), `walk_open` (one already is), `unknown_walk`, `missing_replay` (`walk parity` needs a replay on both platforms), `unknown_skill`.
- Devices: `unknown_device` and `device_not_booted` (simulators), `device_not_found` (a device that does not say which boot it is on, so it cannot be leased), `not_owned` (`down` refuses a device `ddp up` did not make here), `no_port` (no free emulator port from 5560 to 5680), `no_image` and `no_runtime` (no system image or iOS runtime to make a base from), `base_busy` (the base simulator is not shut down), `no_display` (`--gpu host` with no X server), `property_not_set` (the emulator did not take `--hwui`), `snapshot_failed`, `sdk_missing` and `adb_missing` (no Android SDK or adb found), `no_tests` and `ambiguous` (no instrumentation, or several and no `--runner`).
- The platform's tools: `command_failed` (adb, `simctl` or another tool the command runs failed; its own words follow), `install_failed`, `forward_failed`, `broadcast_failed`, `open_failed`, `set_failed`, `hook_failed` (a private platform piece did not answer, see `ddp doctor`), `file_not_found`, `bad_png`, `io_error` and `write_failed` (a file ddp could not read or write).

## Takes and history

Every take goes to `.ddp/last.jsonl` and a gzipped copy to `.ddp/recordings/` (the last 10 are kept). `record --name before` keeps one under `.ddp/saved/before.jsonl.gz`, never pruned; `--file before` reads it back. `--file` takes plain or gzipped recordings. `diff` with no recordings compares the last two takes, with one it compares that one against the last take; without `--id` it diffs the screen at the end of each take, one line per element.

## The last 15 minutes

```
ddp history [--since 5m] [--limit 60] [--ignore spinner]
ddp history at 14:31:02.5 --for 2s [--name flicker]
```

The library keeps a flight recorder in the Debug build: every frame that changed, plus taps, swipes, screen changes and app launches, for the last 15 minutes, in `Library/Caches/agent-ddp/history/` (iOS) or `files/agent-ddp/history/` (Android), one file per minute, gzipped when closed. Nothing has to be started first, and a run that crashed is still there on the next launch. A still screen costs nothing: Android captures after the activity window draws, iOS when the main run loop goes to sleep after a turn. While only something that never stops changes (a clock, a spinner), it captures 4 times a second; as soon as anything else changes it captures every frame again. On the sample apps, with a clock that never stops, it costs about 4% CPU. A live `record` or `read` feeds it too, so recording does not capture twice. Touches are stamped when the finger went down. On iOS the screen name is the top view controller's title, or its class. On Android, while the app runs under an instrumented test, the history keeps events but no screens: capturing reads Compose semantics on the main thread, and a test reading them from its own thread at the same time crashes the app. `ddp test --env agentddp.history=on` keeps the screens, and `history` says when they were not kept.

`history` prints one line per change: `+name` appeared, `-name` went, `"old" -> "new"` for a text that changed, `changed a, b` for elements that moved or repainted, with how long it took. Taps say which element they hit. Requests show up when the app is connected live. Elements that change in most frames are left out and named in the first line. Times are the host's clock.

`history at` cuts a take from the history: the screen as it was at that time, every change after it, and the screen held until the end. It goes to `.ddp/last.jsonl` like any take, so `read`, `get --curve`, `check all` and the rest work on it with `--file .ddp/last.jsonl`. `check jank` does not judge it, because the frames that did not change are not there. `--dir` reads a pulled copy of the folder instead of the device.

## Offline mode (recordings)

```
ddp record --platform ios|android --app <id> --device <sim UDID | adb serial> [--frames 120] [--then "<cmd>"]
ddp read [--id <element>] [--json] [--file rec.jsonl]
ddp tree --at 1.2s | get <element> --from 1s --to 2s | find --where ... --between 1s 2s   [--file rec.jsonl]
ddp check overlap|corners|a11y|jank|settle|all | check timeline --expect cases.json   [--file rec.jsonl]
ddp check parity --file ios.jsonl --against android.jsonl
ddp diff ios.jsonl android.jsonl --id <element> [--ignore frame]
```

Without a session, `record` asks the app by Darwin notification (iOS) or broadcast (Android, needs the DUMP permission adb has) and fetches the file with `simctl` / `run-as`. `--frames` is 1..600 there. The `--then` command runs while ddp waits for the file, and Android asks again each second until the app starts recording: `--then "adb shell am instrument -w ..."` starts a new app process that was not listening when the first request went out. Queries read `.ddp/last.jsonl` unless `--file` says otherwise. `--device` can come from env `DDP_DEVICE`.

## What the commands report

Every `check` exits 1 when it finds a problem and 0 when it finds none.

Two rules decide what a check may say (ARCHITECTURE.md). It reports a problem only when it is sure. And the answer comes from the platform itself, never from ddp's own model of it. Live, `check`, `explore` and `record` end each take by asking the app for those answers, between two frames (`inspect`, about half a second): its hit test for every control, with how far a touch reaches it, and the pixels its own windows show (`screen.pixels`: the render server on iOS, `PixelCopy` on Android). Only what is the same in both frames is judged from the pixels, and a system alert or notification over the app is not in them. The answers go into the take as an `inspect` line, so `--file` reads them too. A take without them (history, or a file recorded before 0.3.0) says `not judged` for overlap, corners, touch size, contrast and jank.

### read

`read` prints, per element, its last state and every property that changed: first and last value, a sparkline of numeric tracks, time window, min and max. `TRANSIENT` marks a value that is the same at start and end but different in between, such as a border that flashes during an animation. `--id` prints the per-frame timeline of one element instead. It also tracks `pixels` (main color and peak alpha) for SwiftUI `Canvas` / `drawingGroup`, sampled at up to 64 px a side, so a hairline reads fainter than it is.

### tree, get, find, diff

`tree` prints each element and the nodes it owns at one moment (with `--within`, also the nodes drawn inside that element's frame that another element owns, such as an overlay on its icon, each with its `owner`; `inside` in `--json`); `get` the per-frame rows of one element (repeated rows skipped); `find` the nodes matching `--where` (fields: `t z kind op owner source fill border borderColor corner opacity alpha x y w h`; operators `= != > < >= <= ~`, `~` is contains), with a count and the first `--limit` rows; `diff` one element across two recordings lined up on their first change, sizes in pt.

### check overlap

`check overlap` reports text something is drawn over, so it cannot be seen, from the app's pixels at the end of the take. iOS: the screen shows the same color where the text's own bitmap has ink as around it. Android: none of the text's colors shows anywhere in its frame. Text that is only partly covered, see-through, under a filter or blend mode, or in a text field is not judged.

```
COVERED coveredLabel: the screen shows #8E8E93FF where its text has ink and around it, so the text cannot be seen in [199, 352.33, 104.33, 20.33]
```

A control covered for touch is `check tappable`'s.

### check corners

`check corners` reports a fill, hatch or line drawn past an element's rounded corners. The recorded geometry says where to look (line ends, 8 points round ovals, rect corners, each corner with its own radius), and the app's pixels decide: the node's color must show there, and differ from what the screen shows right outside the corner. So a clip the renderer applied, or a square corner the app asked for, is never reported.

### check timeline

`check timeline` compares a recording with what should be on screen, and exits 1 when something is off. Per case it prints `ok`, `MISSING` (with why: not in the recording, too faint, or not at the expected frame), `LATE` or `EARLY` (by how many ms). Cases file:

```json
{"origin": "first-change", "toleranceMs": 50, "expect": [
  {"id": "finalGlow", "at": 2000, "until": 2400, "minAlpha": 0.5, "frame": [x, y, w, h], "tolerancePt": 4},
  {"text": "welcome back", "absent": true, "at": 0, "until": 800}
]}
```

`id` is the element id or label; `text` matches part of a label instead (any case). `"absent": true` turns a case around: the element must not be drawn between `at` and `until` (default: the end of the recording), and it reports `SHOWN` with how many frames and when. The absent window is narrowed by the tolerance at both ends, so a fade that ends on time does not count. `at` / `until` are ms from the origin: `first-change` (the action, default) or `start` (the first recorded frame). `until`, `minAlpha` (default 0.05, peak alpha of what the element owns), `frame` (in pt) and `tolerancePt` are optional. An element on screen from the first frame counts as on time for a case at 0. Record long enough to cover the last case: a recording that ends early reports the late cases as missing.

### get --curve

`get <element> --curve` splits each numeric track (x, y, w, h, alpha, border, opacity) into moves and prints `from -> to over <ms> from <ms>`, plus which named curve the recorded values match (`linear`, `easeIn`, `easeOut`, `easeInOut`, `fastOutSlowIn`) and by how much, or how far it overshoots. It is a comparison with named curves, not the curve the app asked for: SwiftUI and Compose do not say which one they run. A match off by more than 5% says `matches no named curve` with the nearest one. A flash that comes back is two moves, out and back.

### check a11y

`check a11y` reports:

- `SMALL TARGET`: a control a touch reaches over less than 44x44 pt (iOS) or 48x48 dp (Android), measured with the app's hit test from its center outward. SwiftUI hit-tests a touch with a radius (20 pt) and Compose widens small controls to 48 dp, so a small control alone is usually fine; one crowded by a neighbor is not. Controls no touch reaches, and disabled ones, are `check tappable`'s.
- `NO LABEL`: a control the accessibility tree gives no label.
- `LOW CONTRAST`: text under WCAG AA (4.5:1, or 3:1 for text of 18 pt, or 14 pt bold), from the app's pixels at the end of the take. iOS takes both colors from the screen, at the text's ink and around it; Android takes the text's color and the screen's background. A SwiftUI text's size is estimated, so only the 3:1 limit is used for it. Text of a disabled control is not judged, as WCAG asks. Text over an image or a gradient, in more than one color, or covered, is listed as not judged.

### tap, check tappable

`tap` asks the app's own hit test (`screen.hit`) where a touch on the element would land before it touches, the same calls a real finger goes through. iOS: UIKit's `hitTest`, and in SwiftUI content the gesture hit test with the radius UIKit gives a touch; whether the gesture that wins is the control's own is SwiftUI's answer too (the responders its accessibility node keeps). Android: the walk ViewGroup dispatch makes, with its own methods for order, transforms and scroll, and Compose's `hitTest`. When the platform cannot say (app code decides, or a hook does not work on that version), the point counts as reaching: nothing is reported that the platform did not decide. It waits up to 2 s for the element to hold still, become enabled and have a point a touch reaches (the center first, then 8 more points), then touches there and waits for the screen to settle: the first change within 1 s, then until three looks in a row bring nothing new (at most 3 s; past that the line says `still changing`). The line names what changed, what is new and what is gone, each with its `@eN`, so the next step needs no `tree`. An element keeps its ref for the session: neither an action nor `tree` renumbers the ones you hold:

```
$ ddp tap @e1
tapped animatedButton at (201, 146); changed: @e1 animatedButton, @e4 flashBox
$ ddp tap trapCovered
ddp: trapCovered is covered by TapGesture: no point of it takes a touch
next: ddp check tappable, or ddp tap trapCovered --force to touch it anyway
```

An element with no part inside the window (the keyboard's pan or a scroll moved it out) is refused before the hit test counts: `ddp: animatedButton is off screen at [383,-385 315x137]: bring it into view first`, code `off_screen`, and `next:` is the swipe that moves the content back (`ddp swipe 540,720 540,1680, then ddp tap animatedButton`). `check tappable` leaves such elements out. The error codes are `disabled`, `covered` (something on top takes the touch), `untouchable` (nothing takes it: SwiftUI `allowsHitTesting(false)`, iOS `isUserInteractionEnabled = false`, or a Compose element with only an accessibility action, where the touch goes on to the list behind it; `ddp activate` does the element's accessibility action, the way VoiceOver and TalkBack do, and `next:` says so), `outside` (the element is drawn outside its parent's bounds, so the parent never passes the touch on) and `intercepted` (Android only: the touch reaches the element, but a parent's `onInterceptTouchEvent` or a Compose parent that consumes the press in `PointerEventPass.Initial` takes it on its way down). For `intercepted`, each parent is asked with a press and then a cancel, so nothing is clicked. `nothing changed within 1000ms` after a tap means the touch reached nothing that reacts, or the action is slow (a request): look again before a second tap. `--force` touches the center with no checks.

`check tappable` runs the same hit test on every control on screen and touches nothing:

```
$ ddp check tappable
DISABLED trapDisabled
COVERED trapCovered: covered by TapGesture, no point of it takes a touch
UNTOUCHABLE trapIgnored: taking no touch, no point of it takes a touch
OUTSIDE trapOutside: outside its parent (UIView bounds), no point of it takes a touch
7 of 11 controls take a touch at their center
```

`PARTLY` is a control whose center is blocked while other points take a touch; `tap` uses one of those. `explore` skips the controls a touch does not reach and says why.

### state

`state` reads values the app added in its Debug code, in its own language: `AgentDDP.state(name, get:, set:)` on iOS, `AgentDdpState.add(name, get, set)` on Android. ddp knows nothing about the app's model or engine; the app decides what to show. `ddp state` lists every value with `(writable)` when the app gave a setter. `set` sends the value as JSON when it parses (`500`, `true`, `{"a": 1}`), else as text, and prints what the getter reads back. `watch` reads every 50 ms and prints each change, the first 20 and then only how many more came; with `--until` it exits 0 when it holds and 1 when `--for` (default 10s) ends first. A bare `--until '>100'` is about the watched value; `'total>100 and mode=done'` names values. `ddp skills get app` is the guide for adding the lines.

`events` shows events the app sent in its Debug code: `AgentDDP.event(name, fields)` on iOS, `AgentDdpEvents.send(name, fields)` on Android, from any thread. The library keeps the last 200; `--follow` prints them, then each new one. Each event also goes into History, so `ddp history` prints `event <name> key=value ...` next to frames and taps, after a crash too.

### storage

`storage` reads the app's own data through the library, with paths from the app's home folder (iOS) or data folder (Android); a path that leads outside is refused. `files` lists a folder, `read` prints a file's text (50 lines unless `--limit`, from the first 256 KB, redacted as in `net`), `rm` removes a file or folder. `query` runs one SQL statement on a database opened read-only and prints 50 rows unless `--limit`, so SQLite itself refuses a write; a column with a secret name (token, password, key) is masked. `keys` lists Keychain items (class, service, account) or Keystore aliases, never their data. When the Keychain refuses (an unsigned build has no Keychain entitlement), it says `not all read`, not `no keys`.

`ddp launch --reset` clears the app's data before it starts: Android's `pm clear`, or on iOS the simulator's data container emptied (only a folder that is the app's data container on that simulator). The iOS Keychain lives outside the container and stays.

### perf

`perf` measures for `--for` (default 5s) whatever is on screen, from the platform's own clocks, without a recording. Both platforms take the main thread's vsync callbacks (Choreographer, CADisplayLink): `fps` is how many ran a second, the rate the app can draw at, and a gap of two refresh periods is one refresh missed. Then the app's work, mean, p95 and how many took longer than a refresh. Android: for each frame it drew (FrameMetrics: input, animation, layout, draw, sync and commands), leaving out the wait for the GPU and the buffer queue, so a pipelined frame, or an emulator drawing in software, is not counted as slow. iOS does not tell an app which refreshes drew (the render server draws), so it is the main thread's work per refresh: the run loop's busy time from waking to sleeping after Core Animation's commit, which holds input, animations, layout and the commit. A still screen draws nothing on Android: `no frame drawn` is not a problem; on iOS its work per refresh is near zero. An app with a library older than 0.5.0 gives no fps (and on iOS no work). History captures nothing during the measure, so ddp's own cost is not in it. A measurement: it exits 0.

```
$ ddp perf --for 5s                     # iOS, a long list scrolling
5.0s: 59.8 fps, the main thread missed 1 of 299 refreshes (16.67 ms each), worst gap 37.36 ms; the main thread's work per refresh mean 2.81 ms, p95 10.09 ms, 1 over a refresh
$ ddp perf --for 5s                     # Android emulator, the same list
5.0s: 42.8 fps, the main thread missed 86 of 300 refreshes (16.67 ms each), worst gap 50 ms; 178 frames drawn, the app's work per frame mean 17.54 ms, p95 32.54 ms, 87 over a refresh
```

### crash

`crash` prints the app's last crash from the platform's own record, so it works after the app is gone and needs nothing in the app. iOS: the crash report macOS writes for a simulator app (`~/Library/Logs/DiagnosticReports/*.ips`, matched by bundle id and simulator), already symbolicated, plus the message the app logged as it died (`Fatal error: ...` or the uncaught exception's reason). It names the first frame in the app's own bundle. Android: the crash log buffer (`logcat -b crash`), for Java exceptions (with `Caused by:`) and native crashes (signal, abort message, backtrace). The first line says how long ago it was: an old crash is not the one you just caused. `no crash` means the platform kept none for this app on this device.

```
$ ddp crash
crash at 2026-10-29 15:50:49 (3 min ago) on ios 5A9A96DD-...: EXC_BREAKPOINT (SIGTRAP)
Fatal error: the sample crashed on purpose
first frame in the app: DDPSample.debug.dylib static SampleState.crash(_:) DDPSampleApp.swift:41
thread 0, com.apple.main-thread:
  libswiftCore.dylib _assertionFailure(_:_:file:line:flags:)
  DDPSample.debug.dylib static SampleState.crash(_:) DDPSampleApp.swift:41
  ...
report: /Users/you/Library/Logs/DiagnosticReports/DDPSample-2026-10-29-155054.ips
```

### gestures

`swipe`, `drag`, `double-tap` and `long-press` move one real finger with `input.touch`, the same finger `tap` uses, so gesture recognizers, SwiftUI and Compose see a touch. A place is an element (its center, read just before) or `x,y` in the frames' unit. `double-tap` and `long-press` on an element wait, like `tap`, until the app's hit test says a touch reaches it, and refuse a covered one (`--force` presses anyway). `swipe` moves in 12 steps over `--for`; `drag` holds 500 ms first so the app sees a long press that picks the item up; `double-tap` leaves 100 ms between taps. Each prints what changed, leaving out what changes on its own (a clock). A swipe can leave a list moving: wait (`ddp wait --settled 300ms`) before you touch something in it.

Without the library, `--device <device>` drives the app; after `ddp up` with an app that has no library, the session remembers it and `--device` can be left out. Android goes through ddp's runner: an instrumentation ddp carries inside its binary, installs and starts on the device the first time (`am instrument`, about 2 s; it ends itself after 5 minutes without a command, and `ddp disconnect --device <device>` ends it at once: while it runs it holds UiAutomation, so the app's own UI tests on that device fail with "UiAutomationService already registered"), and reaches through `adb forward`. Touches go in as the system's own input (UiAutomation): a tap takes about 35 ms. A place is `x,y` in screen pixels (the screenshot's), a label, content description or resource id from the platform's accessibility tree, or an `@eN`. Elements that share a label and have no id are `Delete`, `Delete [2]` in reading order, as with the library; a plain label or id that more than one element has is refused with their refs (`'Sets' names 2 elements: @e1 Group #Sets ..., @e9 RadioButton "Sets" ...`), so a touch never lands on a guess. An action waits up to 2 s for an element the tree does not list yet (a context menu still opening rebuilds its part of the tree), as `tap` with the library does. ddp looks twice, 100 ms apart, before it touches: a target that moved in between (a row the app puts above it as it finishes loading) is found again where it is now, and one that keeps moving for 2 s is refused (`'General' kept moving`), so a touch never lands on what took its place. `wait id|text`, `wait --settled` and `find text|id` take `--device` and read the same tree. `tree --device` lists those elements, one line each: `@e3 Button "Save" #save [x,y wxh] tap`. `type --device` types ASCII through the virtual keyboard map; text with a character the map has no key for (ñ, é, an emoji) is set into the focused field at its cursor, as an accessibility service sets it (`ACTION_SET_TEXT`, UiAutomator's setText): the app gets one change, not key presses, and a password field that already holds text refuses it. On iOS (simulators) ddp drives the simulator from the Mac, with nothing installed in it and no XCTest: touches and keys go into the simulator's own HID service, the same input as the Simulator window, and `tree --device` reads its accessibility service, the elements VoiceOver reads. A place is `x,y` in points or a label or accessibility identifier. `type --device` types ASCII as key presses on a US keyboard; text with a character a US keyboard has no key for (ñ, é, an emoji) goes in as a paste, Command-V from the simulator's pasteboard, and the pasteboard gets back what it held once the action settled. iOS asks the person before an app pastes what another app copied, so such text is refused before anything is touched until the app may paste (`next: ddp permission grant paste`). As with any paste, iOS may add a space between the pasted word and one next to it. Each command takes about 200 ms on a booted simulator (CoreSimulator's device list about 70 ms, then 80 ms so the last event reaches the app before ddp lets go of the connection). The accessibility tree is what VoiceOver reads: an element under the keyboard or another cover is not in it. Both pieces are private Apple API (docs/hooks.md, Mac host), checked on Xcode 27.2 with the iOS 26.5 and 27.0 simulators; on an older Xcode a command fails with the hook's name rather than act: `ddp doctor <sim UDID>` asks them, and a command fails when the simulator does not answer, never half done. Each action reads the accessibility tree before and after and says what changed once the screen settles, like `tap` with the library: `tap Save on <device> in 47ms; new: @e12 "Saved"; gone: @e5 "Save"; no checks (no SDK)`. `on <device>` is there only when `--device` named it; a device from the session goes without saying. A text known by its label that says something else at the same place is one change, `changed: @e7 "Last action: none" -> "Last action: rename"`, with the library too. Elements that change by themselves (a clock) are left out, and `N moved` counts what only moved (a scroll). An element that left the screen (scrolled away, pushed up by the keyboard, below the fold) counts as moved, not gone, as the library would say; it is `shown: false` and `tree` leaves it out. A touch on one is refused (`'consent-agree' is off screen at [16,2271 370x59]: scroll it into view first`, next `ddp scroll down --to 'consent-agree'`), since a touch there lands on nothing. On iOS an element partly on screen has the frame of that part, as Android gives it, so a touch lands on what shows. An element whose id shows up between two looks (SwiftUI names tab buttons a moment after launch) is the same element, not one gone and one new. `tree --device --json` gives each element its `parent`, the key of the nearest listed element above it (the navigation bar group for Close, `Tab Bar` for a tab), and on iOS its `traits` by UIKit's names (`button`, `selected`, `header`, `keyboardKey` for the keyboard's keys, and the others) and `window: "keyboard"` for every element in the keyboard's window: its keys, the prediction bar, Dictate. On iOS `tree` also reads the full accessibility tree (about 50 ms more) for named containers VoiceOver's flat tree leaves out, such as the navigation bar of a full screen cover over a sheet or the keyboard's `Typing Predictions`, and lists each before its elements as their parent. An iOS context menu is modal: while it is open the tree holds only its preview, its items and `Dismiss context menu`. On iOS 26 and later SwiftUI's navigation bar and tab bar are containers VoiceOver's flat tree leaves empty: ddp asks the full tree for their children, so Close, the toolbar buttons and the tabs are there. On iOS a touch on a named element goes where the app's accessibility says a touch reaches it (UIKit's visible point, the one VoiceOver touches): with a bar or a view over its middle, such as a chat's composer over the end of the list, the touch moves to the part that shows; with one over all of it the touch is refused (`'summary-card-make' is covered at [150,820 102x20]: the app's hit test reaches no point of it (a bar or a view over it); swipe it into view first`), and `tap --force` touches the middle anyway. A container keeps its middle (its point is a child's). A cover the app's accessibility does not know (a clear view that takes touches, a splash hidden from VoiceOver) is still not seen: a tap under it reads "nothing changed". An XCTest UI test run turns the simulator's app accessibility off when it ends, so apps launched after it have no tree: ddp turns it back on when it finds it off, and says so once. The app's engine is not there to ask on either platform, so nothing is checked: every line ends with `no checks (no SDK)`. Commands that need the library say so in a session without it.

Without the library there is more an agent can do with the same tree. `scroll up|down|left|right` moves the content over 40% of the screen (or of `--in <element>`, a list or a carousel) in 500 ms and holds still 100 ms before letting go, so nothing flings and each scroll moves about as far; it prints what changed like any action. `scroll down --to <text>` scrolls until an element whose label holds the text (any case), or with that id, is on screen, and prints it with its ref: `scroll down --to Privacy on <device>: @e41 TextView "Privacy" [0,1840 1080x147] on screen after 3 scrolls in 4210ms`. It stops when a scroll moves nothing (the end of the list) and after 15 scrolls. `type --clear` empties the field first with the keys a person with a keyboard presses: Control-A and Delete on Android, Command-A and Delete on iOS. `press` also takes `Escape` and the arrows (`Up`, `Down`, `Left`, `Right`); on Android `Home`, `Recents` and `Notifications` (the shade) too, as the system's own buttons. With the library `press` takes Enter, Tab and Backspace and refuses the others, and `type --clear` is refused: they would do nothing. `wait text|id <x> --gone` waits until no element matches (a spinner, a toast), with or without the library. `tree` marks the state the platform gives an element after its frame: `checked` or `unchecked` (a switch, a checkbox), `selected` (a tab), `expanded` or `collapsed`, `focused`, `password` and `error "..."` (a field the app marked wrong); an action that changes one says so (`changed: @e5 "Wi-Fi" checked`). The focus is left out of change lines: it moves with every tap. On Android an empty field is named by its hint and what was typed is its `value` (`changed: @e7 "Email" = "ana@x.io"`); a Compose field shows its placeholder as a separate element. On iOS an empty field's value is its placeholder, as VoiceOver reads it: the accessibility service gives no other. An element with neither label nor id is named by its type and place (`@e12 ImageButton [24,96 48x48]`): its ref ends when it moves, so a ref never lands on another unnamed element, and one that moved (a scroll, the keyboard's pan) counts as moved, or changed when its value did. On Android a line ends `in front: <package>, not <app>` when another app is over the session's (a permission dialog, the launcher, the shade), and so does `launch` when another app's activity stays over the one it started. A key (`back`, `press`) while another app is in front is refused (`com.miui.securitycenter is in front, not <app>: Back would go to it`): a key has no target, and Back on a USB install or permission dialog answers it for the person. Act on what is in front by its label instead. A menu, a dialog or a sheet of the app is a window of its own: while it takes every touch Android lists it alone, so the line says `window "Pop-Up Window" opened over "<app>", which takes no touches while it is open` and lists its elements as new, not the app's as gone; `tree` ends `"Pop-Up Window" is open over "<app>"`, a touch on an element under it is refused (`is in "<app>" under "Pop-Up Window"`), and when it closes the line says what changed under it. An element a window of the app lies over, when both are listed, is marked `covered` and a touch on it refused (`tap --force` touches anyway). ddp's runner keeps TalkBack and other accessibility services running while it holds UiAutomation, and keeps the screen on while it runs. On Android a touch or key while the screen is off or locked is refused (`the screen is locked: unlock the device`), since it would reach the lock screen, not the app. A phone that asks on its screen before each install over USB (MIUI) and says no by itself is reported as such (`the phone turned down the install of ddp's runner (INSTALL_FAILED_USER_RESTRICTED)`, next: tap Install on the phone when it asks). ddp installs its runner only when the device lacks the same APK byte for byte, so such a phone asks once per ddp version, not each time the runner starts again; when ddp installs it, it says so on stderr. On a MIUI phone `ddp doctor` reads "USB debugging (Security settings)" (`miui.adbInput` in docs/hooks.md): while it is off MIUI drops the touches, keys and permission grants adb sends. `ddp permission grant|revoke <name>` sets one of the app's permissions as the platform's own switch does, before the app asks: iOS `simctl privacy` with its service names (`camera`, `photos`, `location`, `contacts`, `microphone`...), which may end a running app; Android `pm grant|revoke` with a runtime permission (`CAMERA`, `POST_NOTIFICATIONS`), read back from the package afterwards: Android 16 says nothing when the app does not declare the permission, so ddp refuses then. iOS refuses an app that is not installed (`simctl privacy` would take any id). On iOS `paste` is the app's "Paste from Other Apps" (Allow or Deny), kept in the simulator's privacy store (`simulator.tcc` in docs/hooks.md), which `simctl privacy` has no service for. `back` without the library is the same edge swipe on iOS, sent through the simulator, and the Back key through the runner on Android; both say what changed. `ddp devices` lists the booted simulators and adb devices, with `ddp up made it` (from any folder: `up` also keeps its emulators in `~/.ddp/emulators/`) and the sessions in this folder that use each (on Android only sessions saved since the device booted: the next emulator on a port gets the same serial). For an Android device `ddp up` made or a session names, `devices` and `doctor` also say what it draws with, as SurfaceFlinger names it: `draws with NVIDIA GeForce RTX 4070 SUPER/PCIe/SSE2`, or `draws with Google SwiftShader (software, not the graphics card)`; an emulator falls back to software without a word when it cannot reach the card, and a UI test run on it is several times slower. `ddp up --platform android --gpu host` starts the emulator on the machine's graphics card and `--gpu software` on the CPU; without `--gpu` the emulator chooses. On Linux the card needs an X display even with no window: with `DISPLAY` unset ddp uses the first X server on the machine and `~/.Xauthority`. `--gpu host` boots cold and is refused, the emulator shut down again, when it still draws in software (`gpu_fallback`). For long runs on Linux use `--gpu vulkan`: with `--gpu host` (OpenGL through the X server) an emulator on one NVIDIA PC lost its context twice in a 9-minute suite and died; ddp then says the context was lost and names `--gpu vulkan` as the next step. An emulator that ends while booting (`emulator_died`), cannot start its renderer (`no_renderer`, its process ended at once) or does not boot in 180 s (`boot_failed`, its process ended) is reported with its last lines, kept in `.ddp/emulator-<port>.log`. Later, an emulator `ddp up` made that died (its process is gone) or froze (its process runs, adb gets no answer in 5 s) is reported as that by whatever command meets it, instead of the adb error or a wait with no end: `ddp: emulator-5560 died: the emulator's process (pid 1833872) is gone. The emulator's last lines: ...`, `next: ddp down emulator-5560, then ddp up --platform android --gpu host ...` (codes `emulator_died`, `emulator_hung`). When the emulator's own log says `detected a hanging thread` (its watchdog: a thread got no time for seconds), the message adds what this host reports at that moment on Linux: memory available, swap used and the share of time every task waited on memory (`/proc/pressure/memory`). ddp gives the numbers; it does not say they were the cause. A command still running after 15 s asks its emulator the same and ends with the answer. `ddp devices` says `died` or `hung` for it, `ddp doctor` stops at it, and `ddp down` ends a frozen emulator's process when it does not stop by itself. `ddp test` asks after 10 s without a line from the run, and stops with the tests counted so far; `ddp test --stall 5m` also stops a run in which no test starts or finishes for 5 minutes (a render thread waiting on the emulator's graphics, a test in a loop); a test that took longer than a third of that when it last ran (the times in `~/.ddp/test-times/`) gets 3 times its last time instead, so a slow test on a busy host is not stopped. It says how many frames the app drew in the last 2 s and stops the app. ddp says what it knows: that the run is silent and what was drawn, not why. `ddp test --on emulator-5560,emulator-5562 --app <id>` splits one run over those devices: each runs its share at the same time. ddp lists the tests on the first device (`listing` in the phases) and splits them by how long each took when it last ran, kept per app in `~/.ddp/test-times/<app>.json`: whole classes, the longest first onto the device with the least time so far. The shortest classes, about a tenth of the time, are kept back in a queue: a device that is done with its share takes the next classes from it (an even share of what is left, at least 15 s), so a device that runs slower this time does not leave the other one idle at the end. Each chunk is one more runner start (about 3 s); `--json` gives each device's `from_tail`, the chunks it took. A test with no time yet counts as the mean of the known ones; with none known the split is by count. Each device gets its tests in a file (`-e testFile`), the app and its test APK must be on each, and the answer is one line: `<runner> on 2 devices in 41.2s: 480 passed, 1 failed, 3 skipped (emulator-5560: 241 passed, 0 failed, 2 skipped in 40.8s; emulator-5562: 239 passed, 1 failed, 1 skipped in 41.1s)`, with `FAIL Class#test on emulator-5562: <reason>` above it. `--class`, `--env` and `--stall` apply to every device; a device that died or froze stops only its own shard, and the line says which. Only emulators ddp made are asked: for any other device the command's own error stands.

### walk

A walk is a task done step by step and kept as a file, for an agent testing an app like a person would. ddp calls no model: the agent walking is the model, ddp keeps the steps, the report and the replay.

```
$ ddp walk start "add a note, then delete it"
walk add-a-note-then-delete-it started on ios <udid> (no SDK: no checks); each tap, swipe, type and press is now a step ...
$ ddp tap "New note"
$ ddp type "milk" --into @e7
$ ddp walk expect "milk"
$ ddp walk end pass
walk add-a-note-then-delete-it: PASS, 3 steps on ios <udid>, no checks (no SDK)
task: add a note, then delete it
1. tap New note in 41ms; new: @e7 #noteField
2. typed 4 characters into @e7 in 380ms; changed: @e7 #noteField = "milk"
3. expect "milk": on screen
file: .ddp/walks/add-a-note-then-delete-it.jsonl; screenshots: .ddp/walks/add-a-note-then-delete-it
```

While a walk is open, every `tap`, `double-tap`, `long-press`, `swipe`, `drag`, `type` and `press` is a step: its line, the places it was given with the element seen there (label, id, frame), what changed, and a screenshot taken in the background after the screen settled (`step-01.png` ...). `walk expect <element>` waits up to 3 s for an element (label, id or ref) and adds it as a check; it fails when the element does not show. Works with the library and without it.

`walk replay [<walk>]` does the steps again with no model and no tokens: each target is found again by its id, else its label (the one nearest where it was, on the same platform), never by its old pixels; a point is replayed at the same spot of the element it landed on. It waits up to 3 s for each target. It fails only when a target or an expected element is not on screen: one line with the step and what the screen shows instead. It passes with one line: `replay add-a-note on ios <udid>: 3 steps passed in 2.4s`. It starts from the screen as it is: put the app where the walk started first (`ddp stop`, then `ddp launch`), or a toggle the walk turned on is turned off again. `--device` replays on another device, the other platform too: ids differ between platforms more often than labels, so a walk that should run on both is best walked by label. `walk parity` compares the last replay on iOS with the last on Android, step by step: which passed, and what appeared on one and not on the other.

### up, leases, test

`ddp up --platform android` starts the base AVD read-only from a snapshot, and says which: `up android emulator-5560 in 6.6s (from the snapshot ddp_vulkan); draws with NVIDIA GeForce RTX 4070 SUPER (Vulkan)`. The base's own snapshot holds the renderer the emulator chose by itself, so each renderer on the graphics card has a snapshot of its own next to it: `ddp_host` for `--gpu host` (OpenGL), `ddp_vulkan` for `--gpu vulkan` (`-gpu host -feature GuestAngle,Vulkan,VulkanSnapshots`; the emulator saves no snapshot with Vulkan without that last feature). The first `up` on a renderer makes its snapshot (one cold boot, said as `made the snapshot ...`); later ones start from it. On one PC with an RTX 4070: Vulkan 6.6 s from the snapshot against 17 to 25 s cold, OpenGL 7.6 s against 14 s. `--cold` boots without a snapshot (`(cold boot)`; Vulkan then runs with `GuestAngle,Vulkan` only). When the emulator turns a snapshot down, because it or the driver changed, ddp says so, removes it, and the next `up` makes it again.

Before the boot `up` reads the memory the machine has available (Linux, `/proc/meminfo`). With less than the AVD's guest RAM plus 2 GB it starts nothing: `no emulator started: 3.1 GB of memory available, 4.0 GB needed (2.0 GB for ddp_base's guest and 2.0 GB beside it); 1 idle Gradle daemon holds 3.2 GB`, code `low_memory`. `--min-free <GB>` sets the bar (`0` for none). It also starts nothing while the host is stalled on memory: when every task waited on memory 20% or more of the last minute (the `full avg60` of `/proc/pressure/memory`), `no emulator started: all tasks stalled on memory 27.4% of the last minute (the bar is 20%), 9.8 GB available`, code `low_memory`. The bar is twice the worst minute of a night of builds and two emulators with swap full in which no emulator was lost, so it only stops a host that is thrashing. `--min-free 0` turns off both bars; a kernel without the pressure file is not refused. `--clean` ends the Gradle daemons Gradle marked idle when either bar would refuse (what `ddp clean` does, one line each on stderr), then reads the memory again; the refusal then says `after ending 2 idle Gradle daemons (1.9 GB)`. A restart of the emulator (`ddp test` after one died) keeps `--clean` and asks room for itself only, its AVD's RAM plus 2 GB, whatever `--min-free` the first boot gave, since that bar may have held room for other emulators too. `ddp clean` ends the Gradle daemons whose own log ends on "Marking the daemon as idle", with the signal `gradle --stop` uses; a daemon with a build running is never touched. A read-only emulator keeps its overlay images in the temp folder (about 1 GB, in memory where `/tmp` is); one that was killed or died leaves them there. `up` writes down which ones are its emulator's, and `down` and a restart remove them once the process is gone. `--slim` (Android) turns the emulator's built-in apps off after the boot (`pm disable-user`: search, the assistant, Messages, Chrome, the dialer, Gmail, Maps and others; the keyboard, the launcher, Settings, System UI, Play services and WebView stay on), so their background work does not take CPU from the tests: on ddp_base an idle emulator used 12.4 CPU seconds a minute, 4.3 with them off. The host's memory stays the same (the guest keeps the pages it touched). `--keep com.android.chrome,...` leaves those on, for a test that opens a link, shares or dials. The line ends `21 built-in apps off (--slim)` and `--json` lists them in `off`: only the ones the package manager then lists as off. A restart keeps `--slim` and `--keep`. Only ddp's own base (`ddp_base`, `ddp-base` on iOS) is made on first use: an unknown `--base` is refused (`unknown_base`), with no AVD made and nothing booted. `--port` refuses a port listed in `~/.ddp/kept-ports` (one per line, `#` for a comment; `port_kept`), for a port the people on the machine keep for themselves. Every refused `up` adds a dated line to `~/.ddp/up-refused.log` (time in UTC, owner, platform, port, base, code, reason), so a caller that lost ddp's answer can still read it.

A lease gives a device one owner. `up` takes one for its emulator and `down` gives it back; `ddp lease <device>` takes one for any adb device (an emulator another tool started, a phone). The owner is `DDP_OWNER`, or the folder ddp runs in. A command for a device another owner holds stops before it does anything: `emulator-5560 is leased to /work/app since 14:02: one owner per device`, code `leased`. Leases live in `~/.ddp/leases`, so every folder and session sees them, and `ddp devices` lists them. A lease names one boot of the device (the kernel's boot id): a new emulator on the same port is another device and the old lease is gone. A device that does not answer is never refused on a lease's word. `ddp release <device> --force` is for an owner that is gone. Android only for now.

`ddp test --install app.apk --install app-test.apk` puts the APKs on every device first. One whose bytes the device already holds is not sent again (the SHA-256 of the file against the installed `base.apk`): `app.apk is on emulator-5560 already (com.app, the same bytes): not installed again, 0.1s`. `up --install` does the same. When Android turns an install down, the failure carries adb's own words; for an app installed with another signing key (`INSTALL_FAILED_UPDATE_INCOMPATIBLE`) the code is `signing_key_differs` and the next step is the uninstall. On an emulator `ddp up` started the app's data is disposable, so ddp uninstalls that package and installs once more, and says so; a phone or an emulator ddp did not start keeps its app and gets the refusal. Android decides that at the install, ddp does not guess it before. The run then says where its time went: `phases: boot 6.6s (from the snapshot ddp_vulkan, at ddp up), install 0.3s (2 of 2 unchanged), runner start 1.1s, tests 41.2s`. The boot is there for emulators `up` made, the install with `--install`; `runner start` is from `am instrument` to its first line. With `--json` the same under `phases`.

A run that ends early goes on with the tests that have no verdict yet: ddp asks the runner for the names of all tests (`-e log true`) and hands it the ones that are left in a file (`-e testFile`). Three cases. The app's process crashed in a test: `FAIL Class#method: Process crashed.`, and the rest runs on the same device. The emulator died or froze, or the run stalled (`--stall`): an emulator `ddp up` made is started again on its port the way it was asked for, the `--install` APKs go on it again, and the test that was running runs once more; `RESTARTED emulator-5560 in 16.9s (in Class#method): emulator-5560 died: ...` says so. Lost in the same test a second time, that test is given up on (`FAIL Class#method: the run ended in this test both times it ran: ...`) and the rest still runs. The output just ended and the device answers: the same, without a restart. `--restarts N` sets how often an emulator is started again (3; `0` stops at the first loss, as before); it needs `--install`, because the new emulator is a fresh device, and an emulator `ddp up` made in this folder. When ddp cannot go on it says `STOPPED` with the reason. A continued run that the runner did not take every name from ends as `STOPPED` with the count, never as a pass with tests missing. On one PC a restart with two APKs took 11 to 17 s.

Before the tests `ddp test` wakes the screen, dismisses the keyguard, opens Settings and waits until its window has the focus (`dumpsys window`, `mCurrentFocus`), then closes it; `focus 0.9s` in the phases. An emulator can leave the focus on the launcher with an app in front: popups never draw, injected touches reach nothing, and tests fail for the device's sake. One more try after the Home key; then an emulator of ddp's own is started again, and any other device ends the command with `no_focus` and what holds the focus. `--no-focus-check` skips it. Where the device does not answer these questions, ddp says nothing.

`--class A,B#method` takes several classes or tests with commas, and `--env notClass=A#method,B` leaves some out (both are the runner's own filters). A skipped test is named, `SKIPPED Class#method` (`skipped_tests` in `--json`). A run with no test in it is no pass: `STOPPED no test ran: the runner found none to run`, exit 1 (or why the device went away, when it did). `--rerun-failed` runs each failed test once more on the same device after the run: one that passes then is `FLAKY Class#method: failed first (<its first failure>), passed when run again`, counted as passed, and the summary adds `, 1 of the passed flaky` (`flaky` in `--json`); one that fails again, is skipped or does not get to run stays `FAIL`. Off by default: a test that fails once is a failure unless the caller says it accepts a second try.

`ddp up --platform android --port 5554` boots the emulator on that console port (even, 5554 to 5682) instead of the first free one from 5560, for a machine where each team keeps to its own ports; a port that is taken (an emulator on it, or anything listening on it or on the port after it) is refused before the boot, `port_taken`. A restart keeps the port, and the `next: ddp up ...` of a lost emulator names `--base` and `--port` when they were given. A machine can keep ports for its people: one port per line in `~/.ddp/kept-ports` (`#` starts a comment), and `--port` on one of them is refused, `port_kept`. `--base <name>` starts from another AVD or simulator; a name that does not exist is refused, `unknown_base`, and only ddp's own base is made on first use.

Every refused `up` adds one line to `~/.ddp/up-refused.log`: the UTC time, the owner, the platform, port and base that were asked for, the code and the reason. A caller that dropped ddp's answer, or ran in a folder that is gone, reads why there.

`ddp up --hwui skiagl|skiavk` sets what the apps in the guest draw with (the property `debug.hwui.renderer`) after the boot, reads it back, and says `debug.hwui.renderer=skiagl`; a restart sets it again. It is not the same as `--gpu`, which is what the emulator itself draws with on the host.

### device actions

`set location LAT,LON` moves the device: `simctl location` on iOS, the emulator console's `geo fix` on Android (an emulator only). `set orientation portrait|landscape` turns Android's auto-rotate off and sets the rotation; the simulator has no public way to rotate from the host, so ddp refuses there. For a time zone on iOS, launch with `ddp launch --env TZ=America/Bogota`.

`biometric enroll|match|fail` does what the simulator's and emulator's own menus do: Face ID enrollment and a matching or failing face on iOS, a finger touch on the emulator (`match` touches finger 1, the one enrolled first in Settings; `fail` touches one not enrolled). Android enrolls only through Settings. Neither platform confirms, so ddp says it sent it: check what the app shows next.

`push payload.json` delivers a push to the app on the simulator as APNs would (`simctl push`). iOS refuses it while the app has no notification permission (`not_authorized`); a `.provisional` request is granted without a dialog. Android has no local way to deliver an FCM push, so ddp refuses and points to running the app's handler as an app command. `job <id>` runs one of the app's scheduled jobs now on Android (`cmd jobscheduler run -f`, WorkManager included); iOS runs a background task early only from the debugger, so ddp refuses and gives the debugger line.

`back` is Android's Back key, or on iOS the edge swipe UIKit turns into back (a real finger from the screen's very edge; a screen with no back gesture does not move). `background --for 2s` leaves the app the way a person does (Home on Android, another app on iOS) and brings it back; the libraries write `background` and `foreground` into History from the platform's own notifications, so `ddp history` shows what the app did meanwhile.

### memory

`memory` reads the app's process with each platform's own tools. iOS: a simulator app is a macOS process, so `footprint` gives its footprint and biggest categories, `memory leaks` runs `leaks` (exit 1 when it finds one, with the first few), `memory heap` runs `heap` and lists the classes by bytes. Android: `dumpsys meminfo` gives the App Summary (Java heap, native heap, graphics, total PSS); `memory heap` runs `am dumpheap` and saves the `.hprof` in `.ddp/` for Android Studio. Android has no leak detector of its own, so `memory leaks` points to LeakCanary.

### profile

`debug <FILE:LINE>` stops the app once at a line with the platform's own debugger and prints the stack and the locals there, then lets the app go. iOS: LLDB attached to the simulator process, with a one-shot breakpoint at `File.swift:42`, then `bt` and `frame variable`, then `process detach`. Android: jdb over JDWP through an `adb forward` to the app's process, with jdb's own place, `com.example.MainActivity:42`, then `where` and `locals`; the breakpoint is cleared and jdb disconnects. Attaching takes a few seconds, so give the command that makes the line run as `--then`: it starts once the breakpoint is in (`ddp debug com.example.Repo:42 --then "ddp run load"`). jdb comes from `JAVA_HOME` when set, since `/usr/bin/jdb` runs the system's default JDK, which can be built for another CPU; a jdb that cannot start or attach is an error with its own words, never "not reached". When the line does not run within `--for` (default 30s), it says so, exits 1 and the app runs on; it also says when the debugger found no code at that line. A debug build only. One stop per command, no daemon: for a session with stepping, use Xcode or Android Studio.

`profile --for 3s` samples the app with the platform's own sampler and prints the top functions by their own samples, with their library: `sample` on the simulator process, `simpleperf record --app` on Android (Android 10 and later, a debuggable build). On iOS, threads asleep in a system call are idle time: they are counted on one line, not listed. A measurement: it exits 0.

### audits

`audits` prints the runtime warnings the platform itself wrote in the app's log in the last `--since` (default 5m), as `WARNING <the line>`, and exits 1 when there is one. They are the platform's words, so nothing is guessed. iOS: SwiftUI's "Publishing changes from within view updates" and "Modifying state during view update", AttributeGraph cycles, Auto Layout's "Unable to simultaneously satisfy constraints" (iOS 27 writes it only when the app runs with `-_UIConstraintBasedLayoutLogUnsatisfiable YES`, a scheme argument or `ddp launch <udid> --app <bundle> --arg -_UIConstraintBasedLayoutLogUnsatisfiable --arg YES`), the Main Thread Checker (when the app runs with it), a collection mutated while enumerated. Android: StrictMode violations (when the app turns StrictMode on; `penaltyLog` writes them), Choreographer's "Skipped N frames", a leaked window, a resource not closed.

### launch

`launch` stops the app if it runs, starts it again and connects, so the next command runs live on the new run. An app without the library gets a session through the platform instead (tree, actions and walks, no checks), as after `ddp up`; an Android build without the library's starter is not waited for, and an iOS app that writes no endpoint within 5 s is taken as one without it.

`stop` stops the app (`am force-stop`, `simctl terminate`) and keeps the session; `launch` starts it again. `clear` does what `launch --reset` does before a start: Android's `pm clear`, or the iOS data container emptied (the Keychain stays). `logs --since-launch` reads the app process's own lines: Android's `logcat --pid` as far as the log buffer reaches, iOS's `log show` for that process id since it started. `--level warn` on any `logs` keeps the lines of that level or a more severe one (debug, info, warn, error), read from the level the platform printed: logcat's priority letter (V and D are debug, F is an error), `log show`'s type column (a notice is info, a fault an error; iOS has no warn, so `warn` there means errors and faults; `--level debug` also asks `log show` for its debug lines). A line with no level ddp can read is left out and counted: `... 1 line left out: no level ddp could read`. `doctor` starts the app when it is not running, or brings it to the front when another app is (never a restart), says so in a `started` line, and the saved session follows the new run.

`test` runs the app's instrumentation (`am instrument -w -r`, the one whose target is the app; `--runner` when there are several) and prints a `FAIL Class#method: <first line of the stack>` per failure, `STOPPED` when the run could not go on, then `<runner> in 3.3s: 2 passed, 1 failed, 1 skipped`, and exits 1 on any failure. It stops ddp's runner first, so a UI test gets UiAutomation. `--class` takes `Class` or `Class#method`; `--env KEY=VALUE` becomes `-e KEY VALUE` for the tests. iOS tests run from Xcode's build (`xcodebuild test-without-building`). `--env KEY=VALUE` (repeatable) puts the app in a state at start, such as a backend URL or a demo mode. iOS gets each value as an environment variable (`ProcessInfo.processInfo.environment["KEY"]`, sent as `SIMCTL_CHILD_KEY`). Android has no per-launch environment for an app, so each value is a string extra of the launch intent (`intent.getStringExtra("KEY")`). On Android it starts the launcher activity the package manager resolves (`am start -S -W -n`), not `monkey`, which does not start every app. `launch` then asks the app which names it received (`app.launch`, the platform's answer) and prints `app received KEY`, or a warning for a name that did not arrive. Read them in the app with the platform's own API. To run app commands after it, chain them: `ddp launch $UDID --app ID --env MODE=demo && ddp run like`. `--arg` (repeatable, iOS) passes a launch argument as an Xcode scheme does, for a `UserDefaults` value such as `--arg -_UIConstraintBasedLayoutLogUnsatisfiable --arg YES`; an Android activity has no launch arguments, so ddp refuses and points to `--env`.

### doctor and engine hooks

Some answers need platform pieces that are not public API: SwiftUI's hit test and responders, UIKit's touch radius and touch events on iOS; hidden View members and Compose internals on Android. Each one is a hook the library counts in every run (`app.hooks`). `ddp doctor` runs the hit test once, then prints every hook: what it is (`private` or `hidden`: an OS member; `internal`: a framework's internals), how often it answered, failed, or let the platform's documented rule answer instead (`fallback`), and what depends on it. A failing hook fails doctor: the checks it feeds say nothing until it works again. [hooks.md](hooks.md) lists them with the versions they were checked on.

```
ok   hook swiftui.responders (internal): answered 7 times
ok   hook viewGroup.touchOrder (hidden): the platform's rule answers instead, 508 times (blocked; drawing order, then Z)
```

Every check, `check tappable` and `explore` also print one line per hook that failed in this app run, and a take keeps them in its `inspect` line. It is not a problem in the app and does not change the exit code: it says which answers ddp could not get. Tell the user, with the OS version, and run `ddp doctor`.

```
hook swiftui.responders (internal) failing: no AGGraphGetWeakValue or attachmentsStorage; not judged: whose gesture takes a touch (AGGraphGetWeakValue) (ddp doctor)
```

### check jank, settle

`check jank` reports refreshes the app missed, as the libraries count them from the platform's own frame times (`CADisplayLink` on iOS, Choreographer and the display's refresh rate on Android), with their own capture time left out: a refresh counts only when the app's own work took longer than it. History takes are not judged. `check settle` reports elements still changing in the last 500 ms (`NOT SETTLED`: a loop, or a take that ended too early) and positions that shake by 1 pt or less (`JITTER`). It needs a take of 1 s or more.

A simulator booted with `xcrun simctl boot` and no Simulator.app window still draws frames, so `read`, `check jank` and the other live commands work headless. Measured on the iOS 27.0 simulator with the sample app, whose clock is a SwiftUI `TimelineView(.animation)`: 121 frames in 2 s, the clock moved every 16.7 ms, and `check jank` said `no jank: 121 frames, no refresh missed`. The frames are read by the library, so the app must have it.

### check all, baseline

`check all` runs overlap, corners, jank, settle and a11y on one take, prints only problems and a summary, and exits 1 on any. Live, it records first, then asks the app for its answers (see above). `baseline save <name>` stores the last take (or `--file`) in `ddp-baselines/<name>.jsonl.gz`, next to the code so it can be committed. `check baseline --against <name>` lines the take up with it on the first change and prints `CHANGED <element> from t=...` with the first differences; `--junit <file>` also writes a JUnit report for CI.

### compare

`compare` measures how far two images are apart and writes them side by side with a third panel, red where they differ. It is a measurement, not a check: it reports no problem and exits 0. The agent decides what the numbers mean. Only a bar the caller sets changes the exit code (see `--max`).

- `compare --reference ref.png` takes the device's own screenshot (status bar included), scales the reference to the screen's width, puts the top edges together and compares the height both have. It works without a session when given `--device`, so the app does not need the library. `--screen saved.png` takes a saved screenshot instead of the device's, so both phones can be captured first and compared later with the devices off (`--ignore` needs the live screen there; use `--mask`).
- `compare <element> --reference card.png` and `compare <element> --on ios,android` take the element's pixels from the app's own windows (`screen.pixels`), and scale both images to the smaller width and height. `--on` takes two named sessions, as in `record --on`.
- The reference is a PNG, or on macOS any image `sips` opens (JPEG, WebP, HEIC).
- `--ignore <element>...` leaves elements out of the scores, such as a clock or a spinner: on the screen it needs a session to find them, and across two phones each phone's place for it is left out. `--mask x,y,w,h` (whole screen only, repeatable) leaves out a rectangle in screenshot pixels, such as the status bar, whose time never matches a reference. Left-out pixels are dark gray in the picture and count in no score.
- `difference` is the mean of each pixel's largest channel difference. `pixels that differ` is the share more than 32 of 255 apart, which is the same tolerance the pixel checks use for "the same color". Then the same two numbers per band, top to bottom: 8 bands for the screen, 4 for an element. Resampling a reference to another width moves edges by a pixel, so text and borders show as small red lines even when nothing changed.
- `compare --on ios,android --structure` compares what the two phones draw by label, not pixels, so platform idiom (a large title, an inset list, a FAB) does not hide a real gap. It prints the labels only one phone has (a missing tab, search field or chip), and a label drawn as another kind on each (`Home (ios button, android tab)`). Labels match case and spaces aside; a label twice on one phone and once on the other leaves one over. A side is a session or a device id (`--on <udid>,emulator-5554`). When either app has no library, both sides come from the platform's accessibility tree: a label the platform merged (`Row 1, Detail`) counts as its parts, a text field counts its placeholder or text, and the only kind told apart is a text field (a button on one phone can be a tappable row's text on the other, and both are right). A list shows the rows that fit each screen, so compare lists at the same scroll place.
- `--max 5%` and `--max-band 20%` set a pass bar on `pixels that differ`, overall and in any one band. Over it, ddp prints `over --max: ...` or `over --max-band: band ...` and exits 1; under it, `within the bar` and exits 0. The bar is the caller's, so a run over many screens can count passes.

```
$ ddp compare --reference player-mobbin.png
screen 1206x2622 against player-mobbin.png 1180x2565 (scaled 1.022)
difference 0.3% (pixels that differ: 0.7%)
by band, top to bottom (328 px each):
      0-328     0.1%  differ 0.3%
   ...
   1312-1640    0.7%  differ 1.4%
   ...
ddp-compare.png: reference | screen | difference (red: differs)
```

### check parity

`check parity` compares two recordings of the same flow, element by element. It prints `DIFF <element>` with what differs: timing of the change window (over 50 ms), peak alpha (over 0.1), corner and shadow radius in pt (over 1 pt), shadow alpha. Corner is the outer edge of what is drawn: SwiftUI `.stroke` draws half its width outside the shape, Compose `border` draws inside.

Example:

```
$ ddp connect $UDID --app dev.agentddp.sample
connected to dev.agentddp.sample on ios ... (port 59405): 10 elements, 23 nodes on screen
$ ddp watch flashBox --until 'border>3' --then "agent-device press id=animatedButton"
t=0ms present True; x 98.67; y 342.33; w 60.33; h 40.33; alpha 1; fill None; border 0; ...
t=700ms ... border 0 -> 0.04; borderColor None -> #FF383CFF
...
until met at t=950ms
$ ddp check overlap
COVERED coveredLabel: the screen shows #8E8E93FF where its text has ink and around it, so the text cannot be seen in [199, 352.33, 104.33, 20.33]
```

## Elements and names

An element is what you would tap: an accessibility element on iOS, a semantics node with a test tag, text or content description on Android, or a View with text, content description or an app resource id. Its name is the accessibility id / test tag, or its label when it has none (so an untagged text that changes label shows up as two elements). Tag what you want to watch.

On Android a clickable that merges its children (Button, FilterChip, `Modifier.clickable`) is one element with its children's text; untagged children inside it are not elements.

A drawn node belongs to the element whose subtree drew it when the recorder knows (Android), otherwise to the smallest element whose frame holds it (4 pt tolerance). Ownership only names things in the output; no check decides a problem from it.

## Recording format (JSON lines)

```
{"type":"header","protocol":1,"platform":"ios","unit":"pt","scale":3,"frames":240}
{"type":"frame","i":0,"t":0,"elements":[{"id":"flashBox","label":"Flash","frame":[x,y,w,h]}],
 "nodes":[{"z":5,"kind":"layer","frame":[x,y,w,h],"visible":[x,y,w,h],"fill":"#RRGGBBAA",
           "border":{"width":2,"color":"#RRGGBBAA"},"corner":12,"opacity":0.5,"clips":true,"source":"ActionBarContainer"}]}
{"type":"end","frames":240,"averageCaptureMs":2.07,"slowestCaptureMs":4.27}
{"type":"inspect","minimum":44,"hit":[...],"frame":{...},"texts":[...],"corners":[...]}
```

- Coordinates are window coordinates: points on iOS, pixels on Android (`scale` converts).
- `nodes` are in paint order, `z` 0 first; a higher `z` paints over a lower one. Only nodes that draw something are listed.
- `kind`: `layer` (fill and/or border), `shape` (custom SwiftUI `Path` shapes), `gradient` (`gradient` holds the colors), `bitmap` (text, images, drawables), `opaque-drawing` (SwiftUI `Canvas` or `drawingGroup`: the shapes inside are gone, so `pixels` reads what it shows: `colors` (top 3 with their `share` of painted pixels), `peakAlpha`, `coverage` of its box), `draw` (one shape drawn this frame, with `op` such as `circle`, `rect`, `roundRect`, `oval`, `path`, `line` or `text`, and its fill or stroke; color alpha shows fades; `shader` for a gradient or image paint. Android: what a Compose `Canvas`, `drawBehind`, `drawWithContent` or `drawWithCache` drew; `text` with its string where the platform's call carries it (Android 10 and up draw text through `MeasuredText`, which gives its bounds only). iOS: what a SwiftUI `Canvas` or `drawingGroup` drew, from RenderBox, after its `opaque-drawing` node; text, images and nested layers in it are not read and show as `unread` (a count) on that node, and a clip or a transform it does not know leaves out all its draws). Tag the Canvas with `testTag` (Android) so it is reached. `read` reports `draws`, the number of visible draw ops an element owns, so a ring that flashes shows as `draws: 1 -> 1 ... max 2 TRANSIENT`.
- A Compose `Icon` or `Image` (`Modifier.paint`) is a `bitmap` node over its layout box, with the painter's class as `source` (`VectorPainter`, `BitmapPainter`) and `tint` when the icon is tinted (every pixel it draws takes that color). The box is where it draws, not each pixel of the glyph, so the pixel checks judge what it covers.
- `corner` is the largest corner radius; `corners` (`[top-left, top-right, bottom-right, bottom-left]`) when they differ (iOS `maskedCorners`, Android per-corner radii).
- `effects` when the node is under something that changes its pixels on screen: a filter, a compositing filter or a mask (iOS), a layer with its own paint, a render effect, a blend mode or a blur (Android). Pixel checks leave it out. Its own fill and border color are from before the effect (a toolbar item under Liquid Glass records white), so ddp shows them as `fill before effects` and `color before effects`, and no state, query or check reads them as the drawn color.
- `missed` on a frame: refreshes the app missed before it, its own work alone, with the library's capture left out. The header says `"missed": true` when frames count them.
- The `inspect` line, after the frames of a take a check recorded live: the app's hit test (`hit`, with `reach` for a control a touch reaches over less than `minimum`), the frame it was taken on, and per text and per corner place what the app's pixels show (`texts`, `corners`). The checks read only this line for overlap, corners, touch size and contrast.
- `points` (Android `draw` lines): `[x0, y0, x1, y1]` in window coordinates. `clipRound` (Android): `[x, y, w, h, radius]` of the rounded clip around the node.
- `shadow` (iOS): `{"radius", "opacity", "color"}` of a layer shadow, which is how SwiftUI draws `.shadow` and most glows.
- Optional fields appear only when they apply: `visible` when clipped, `opacity` when under 1, `clips` when the node clips its children, `source` when the native view class is known.
- `text` on a text node: `{"size", "color", "weight"}`, size in the recording's unit; `colors` when it draws in more than one (attributed text, spans, links); `unknownColor` when another color paints over it that the recorder cannot read (Compose `BasicText` with a color producer). Android reads it from the laid-out Compose style or the TextView; iOS from UILabel / UITextField, and for SwiftUI `Text` from its pixels every frame, sampled at 24 px a side (`"estimated": true`, size from the line height).
- `own` (Android): the index in `elements` of the element whose subtree drew the node, `-1` for none. The CLI uses it for ownership instead of geometry, so a plain box drawn over a label counts as covering it.
- Elements: `role`, the ARIA role a browser would give it (`button`, `link`, `textbox`, `searchbox`, `checkbox`, `radio`, `switch`, `slider`, `tab`, `combobox`, `heading`, `image`, `StaticText`, `generic`), from iOS accessibility traits or the Android Compose role, actions and View class. `tap` when the element is a control (iOS button, link or adjustable trait; Android click action), and `touch` (Android) when its touch area is bigger than what it draws, such as a Material chip padded to 48 dp. `disabled` when the platform says so (iOS `notEnabled` trait, Android `Disabled` semantics or a disabled View). `parent` (Android): the index in `elements` of the element whose subtree holds it, as the semantics tree and the View tree nest them, null at the top; the CLI turns it into that element's key, and `tree --json` gives it even where the element's frame leaves its parent's (a message scrolled half out of its list). Elsewhere `tree` nests by frame. `visible` (Android): the part of the element its clips and the window let show, when that is not all of it; null when none of it shows. iOS sends neither: its elements are VoiceOver's leaves, which never nest, and SwiftUI's scroll clips are not on the accessibility path, so a visible part there would be a guess.
- The header carries `startedAt` (ms since 1970) so `ddp logs` can line log lines up with the take.
- Android walks every Compose layout node in draw order, so nodes without semantics and `zIndex` count, and every window of the app, so menus, dialogs and popups are read. iOS sorts sublayers by `zPosition`. Android Views follow a custom child drawing order (API 29+). A `GradientDrawable` stroke and corner radius are read on Android.

## What it does not see yet

- Physical iOS devices: the CLI uses `simctl`.
- `history`, Android: it is woken by the activity window only, so a dialog that animates while the screen under it is still shows up at the next draw of the screen. iOS: animations Core Animation runs by itself (`UIView.animate`) do not wake the app, so only their start and end are kept; SwiftUI and display-link animations are kept frame by frame.
- Text and images inside a SwiftUI `Canvas` (counted as `unread`), and its shapes under a clip.
- System UI outside the app: iOS alerts like "Open in ...?", Android system dialogs. Pixel checks read only the app's own windows. The keyboard is placed from the platform's own answer (UIKit's keyboard notifications; Android's IME insets, API 30 and up): a control all under it is `COVERED by the keyboard` in `tap` and `check tappable`. A control partly under it, or any on Android before API 30, still counts as reaching.
- Text that is only partly covered; a corner bleed in the middle of an animation (pixel checks look at the end of the take); Android popups' pixels before API 34.
- A Compose `drawWithCache` that records into a graphics layer (`obtainGraphicsLayer`): its draws are not read, and the `compose.drawCache` hook says why.
- A parent that takes a touch only at its release or after a move, and on iOS any gesture that wins over the control once the touch is under way (a parent's `UITapGestureRecognizer`, a SwiftUI `highPriorityGesture`): UIKit decides that only during a real touch, so `screen.hit` says the touch reaches the control and `tap` shows it as `nothing changed`. Android: a View on top whose own code decides whether it takes a touch (a touch listener, a TouchDelegate, its own `onTouchEvent`, such as most Material widgets) is unknown and not reported.

## Adding it to an app (Debug only)

- The CLI: `npm i -g agent-ddp` (one native binary, no runtime), or `cargo install --git https://github.com/bandada-labs/agent-ddp agent-ddp`.
- iOS: add the Swift package `https://github.com/bandada-labs/agent-ddp` (or the local folder `ios/AgentDDP`; no dependencies) and call `AgentDDP.start()` at launch. Outside Debug every call is empty. Simulator only for now (the CLI uses `simctl`).
- Android: `debugImplementation("com.github.bandada-labs:agent-ddp:<tag>")` with `maven("https://jitpack.io")` in the repositories, or `debugImplementation(project(":agent-ddp"))` pointing at `android/agent-ddp`. It starts by itself through a ContentProvider; no app code. Needs a debuggable build. In Debug it installs its own Compose window recomposer factory (for `ddp time`); an app that sets its own factory replaces it.

Opt-ins from the app's Debug composition root (the app's own ports stay as they are):

- Network, iOS: wrap the app's network port in a decorator that sends through `AgentDDP.send(request) { try await session.data(for: $0, delegate: AgentDDP.timing) }`, and call `AgentDDP.redact(values: [devSecret])` once. `send` logs the request and lets a client pause, answer or fail it (`net.intercept`). A decorator that only calls `AgentDDP.logRequest(...)` when a request ends still logs, without pausing. `AgentDDP.timing` hands the request's URLSessionTaskMetrics to `net get` (`timing`); without it there is no timing. See `ObservedSession` in `samples/ios`.
- Network, Android: add `AgentDdpInterceptor()` to the Debug OkHttp client with `addInterceptor` (not `addNetworkInterceptor`, so a client can answer without sending) and call `AgentDdpNetwork.redact(devSecret)`; an app on `HttpURLConnection` wraps each connection it opens, `AgentDdpNetwork.wrap(url.openConnection() as HttpURLConnection)`, and uses what comes back as before: the request is listed when its status or its failure is known, and its response body is added once the app has read it (ddp reads no body by itself; a body closed before its end is not kept). Other clients call `AgentDdpNetwork.log(...)`. Neither is paused: `net mock` and `net fail` reach OkHttp only. `eventListenerFactory(AgentDdpNetwork.timing)` on the same client gives `net get` OkHttp's phases (`timing`); a client with its own event listener keeps it and gets no timing. See `samples/android/app/src/debug`.
- Commands: add named actions for agents from Debug code, `AgentDDP.command("login") { params in ... }` (iOS, async) or `AgentDdpCommands.add("login") { params -> ... }` (Android, on a background thread). Return any JSON value. See `addSampleCommands` in `samples/android` and `DDPSampleApp` in `samples/ios`.
- Time: let the app's clock port read `AgentDDP.elapsedTime()` (iOS) or `AgentDdpTime.elapsedMillis()` (Android) in Debug, so `ddp time` can pause and rewind the app's own timelines.

The library keeps recordings in `Library/Caches/agent-ddp/` (iOS) or `files/agent-ddp/` (Android) inside the app's own sandbox. On iOS it turns on the private accessibility automation switch that XCTest uses, so SwiftUI builds its accessibility tree.

Checks for the CLI: `cargo test --manifest-path cli/Cargo.toml`, then `python3 cli/test_ddp.py` runs the built binary from the outside.
