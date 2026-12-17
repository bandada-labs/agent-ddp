# Changelog

Changes that users or agents will notice. Before 1.0, a minor version may change the protocol or the output; those changes are marked.

## 0.7.0 (2026-12-17)

### Added

- `ddp activate <el> --action <name>`: another of the element's accessibility actions, as VoiceOver and TalkBack offer them: `increment` and `decrement` on a slider, or one of the app's own actions by its label; on Android also `long-press`, `dismiss`, `expand`, `collapse`, `scroll-forward` and `scroll-back`. A name it lacks is refused with the ones it has. `activate` is now a walk step, replayed with its action. Android runner version 12.
- `ddp up` (Android) boots cold at once when the renderer's snapshot is missing and another emulator of the base runs, instead of a writable boot the emulator refuses; an emulator that crashes (ends by a signal) before the boot is started once more, said on stderr and as `boot_retried` in `--json`.
- `ddp up --background` (Android) answers with the emulator's serial at once and boots it in a process of its own; `ddp up --join <serial>` waits and gives that up's answer and exit code. `actions/up`, a GitHub composite action for Linux runners, starts it early in a job with ddp_base and the system image from the cache and joins it later; it installs only missing SDK packages, never upgrades. `ddp up --image <api>` makes ddp_base from that API level and refuses a base on another (`base_image`). Ideas from mobai-ci (MIT); no code was taken.
- `ddp video start|stop [out.mp4]` records an Android device's screen with its own recorder (`screenrecord`; iOS refused until checked) and on stop draws each touch ddp made as a dot that follows the finger, with ffmpeg when it is on PATH. The idea comes from MobAI's mobile-recorder-skill (MIT); no code was taken.
- `ddp swipe|drag ... --through <place>` moves one finger along a path through each place in order, `--for` spread over the legs by their length. `ddp pinch <place> --scale 2|0.5` spreads or pinches two fingers across a place, through ddp's Android runner (`--device`); with a library and on the iOS simulator it is refused for now. Both replay in a walk. The idea comes from mobai-e2e's drag paths (Apache-2.0); no code was taken.
- Failure evidence and JUnit for `ddp walk replay` and `ddp test`. A replay that fails keeps the screen, the tree and the app's last log lines at the failed step, in `<walk>/replay-<platform>/`, and says `evidence: <folder>`. Each failed instrumentation test gets a file in `.ddp/test-failures/` with its whole stack and its process's log lines between the runner's start and finish of the test; `FAIL` lines name it, `--json` too. No screenshot for tests: the runner reports a failure after the teardown, when the screen is no longer the one the test failed on. `--junit <file>` on both writes a JUnit report that repeats only what the replay or the runner found.
- `ddp clock freeze|travel|scale|reset|status` moves the wall clock an iOS simulator app reads (`Date()`, `gettimeofday`, `CLOCK_REALTIME`), for a trial that ends tomorrow or a streak that needs a new day. `ddp launch --clock` starts the app with a small library of ddp's, ported from simtime (Apache-2.0) and built for the simulator on first use. Every change is confirmed by the time the app itself reads through the AgentDDP library, and animations keep running on the real monotonic clock. Checked on the iOS 27.0 simulator.
- `ddp toggle <element> on|off` sets a switch, checkbox or radio with one real touch and reads the state back from the app, so a touch the app ignores is a failure, not a success. A row with one control inside counts as that control. Nothing is touched when the element is already in that state, and an element with no on or off the app reports is refused. Both libraries now send `checked` for the elements that have one, the live `tree` marks it, and a `tap` that turns a switch says `changed: @e3 airplane checked`. Checked on the iOS 27.0 simulator with the sample's SwiftUI and UIKit switches.
- `ddp set fold closed|half|open|<degrees>` turns the hinge of an Android foldable emulator and says the posture the system took (CLOSED, HALF_OPENED, OPENED, from `dumpsys device_state`). Closing brings up Android's keyguard ("swipe up to continue"); the line says so and gives the step that dismisses it. A device without a hinge is refused (`no_hinge`), and so is the simulator.
- A Claude Code plugin in the repository (`.claude-plugin/`): it carries the `ddp` skill, which points the agent at the guides of the installed CLI. No MCP server in it; the CLI is cheaper in tokens where the agent can run commands.
- An emulator that died or froze after its log said a thread hung says how this host stands on memory (available, swap, stall time).
- Android library: `AgentDdpNetwork.wrap(connection)` lists an app's `HttpURLConnection` requests in `ddp net list`, `net get` and `net watch`, redacted like the OkHttp ones. The app's reads and writes pass through unchanged. The response body shows once the app has read it. These requests are not paused, so `net mock` and `net fail` do not reach them.
- `ddp logs --level debug|info|warn|error` shows only lines of that level or a more severe one, in all three modes (the last take, `--follow`, `--since-launch`). The level is the one the platform printed: logcat's priority letter, the type column of iOS's `log show`, or the level the library sends. An iOS notice counts as info and a fault as an error; iOS has no warn level, so `--level warn` there shows errors and faults. A line whose level ddp cannot read is left out and counted in a last line.
- `ddp up` on Android turns the emulator's built-in apps off after the boot, `--keep <category|pkg,...>` leaves some on (categories: browser, assistant, phone, google, files, system; an unknown name is refused before the boot) and `--full` leaves them all on. An idle emulator used about a third of the CPU with them off, and an app's full test set passed the same. `--slim` asks for the default by name.
- `ddp up --platform ios` boots the clone slim: 173 background services (Siri, widgets, Spotlight, iCloud and others) stay off from the first boot. While an app's 2316 iOS tests ran, a simulator took 0.8 GB instead of 2.5 GB, with the same results: 2290 passed, 25 skipped and the same one failed on both (iOS 27.0). The base stays stock. `--keep <category|label,...>` leaves some on and `--full` all. The service table and the way it is applied come from simslim (MIT, see NOTICE). Runtimes before iOS 18.5 boot stock and the line says why.
- `ddp scroll` with the Android library: the same slow finger as without it, through the library's touch, and `scroll --to <text>` stops when the app's frames draw the element on screen. Before, it was refused with the library, and an agent had to swipe and look again by hand. With the iOS library it is still refused until it is checked on a simulator.
- `ddp test` adds one line per run to `~/.ddp/test-times/<app>.runs.jsonl`: per device its seconds, counts, restarts and chunks from the queue, and the gap between the devices, so a run can be measured after the fact.
- `ddp up --file-backed` (Android, with `--gpu host` or `vulkan`, off by default) boots from a snapshot whose RAM the emulator maps from a file, so emulators from it share its clean pages: 2333 MB Pss each instead of 2520 for two slim emulators at 1792 MB, and a 5 s boot. Each renderer gets a base of its own (`<base>_vulkan`, `<base>_host`) made on first use, since the emulator maps only a quickboot snapshot, never a named one. A restart keeps it.
- `ddp up --wait-network` (Android) returns only once the emulator has a network address, up to 30 s: from the snapshot it comes 7 to 15 s after the boot, and calls made before it fail. Without the flag the `up` line says `network up` or `network not up yet`.

### Changed

- `tree --device` indents each line by the listed elements above it, as the library's `tree` does; before, every line started at the margin and only `--json` gave the parent. `ddp mcp` marks `ddp_skills`, `ddp_tree` and `ddp_tap` with `anthropic/alwaysLoad`, so Claude Code keeps them loaded. Ideas from mobai-mcp (Apache-2.0); no code was taken.

- With `--json`, the lines `ddp up` prints while it makes a base or a snapshot go to stderr, so stdout holds only the answer.

- `ddp up --base <name>` refuses a base that does not exist (`unknown_base`) instead of making a new AVD under that name and booting it. Only ddp's own base is made on first use.
- `ddp up --port` refuses a port listed in `~/.ddp/kept-ports` (`port_kept`).
- Every refused `ddp up` adds a dated line to `~/.ddp/up-refused.log` with its code and reason.
- `ddp up` on Linux also starts nothing while the host is stalled on memory: every task waited on memory 20% or more of the last minute (`/proc/pressure/memory`, code `low_memory`). `--min-free 0` turns off both bars.
- `ddp up --clean` ends the idle Gradle daemons when memory is short and looks again, before it refuses. A restart keeps it.
- `ddp test --on` splits a class longer than one device's share by test, so a run with one big class no longer ends with one device running alone: an app's minified smoke run, where one class is 70% of the time, ended 48 to 50 s apart.
- `ddp test --on` keeps the shortest classes, about a tenth of the time, in a queue that the device done first takes from, so the devices end closer together when one runs slower than last time. `--json` gives each device's `from_tail`.
- `ddp test --stall` gives a test 3 times what it took when it last ran, when that is longer than the stall time, so a test that is slow on a busy host is not stopped while it still draws.
- `ddp up` on Android starts the guest with 1792 MB of RAM and `-lowram`, instead of the 2560 MB the emulator forces without it. An app's full test set passed the same (591 passed, 0 failed, none flaky), and with the built-in apps off each emulator took 3.0 GB on the host during the set instead of 3.8 GB. `--memory <MB>` (1024 or more) sets another size, and a restart keeps it; 1536 saves about 0.25 GB more, but the guest ran out of swap there. The memory bar before the boot counts this guest size plus 2 GB, not the AVD's `hw.ramSize`. A `--gpu` snapshot saved at another size does not load: that first `up` boots cold and the next one saves the snapshot again at the new size.
- The next step of an error names the binary that gave it, so a beta installed as `ddp-beta` says `ddp-beta clean`, not the `ddp` of another version on the PATH.

### Fixed

- Both libraries: a JSON body that does not parse, and on Android one over 16 KB, was kept with its secrets in clear text, since ddp masked only JSON it could parse. The value after each secret name is now masked in the text itself, and where the text stops being JSON the rest is masked whole. A value the app registered with `redact` is also masked where JSON writes its `/` as `\/`.
- Android library: a response with a trailing comma in a JSON array (`[1,2,]`) made the app's own OkHttp call fail, since ddp could not copy it.
- `ddp up` after an emulator died, with no `ddp down` in between, left the dead one's entry beside the new one: commands then said the live emulator had died. The new one takes its place.
- `ddp down` and a restart leave an emulator alone that another folder or tool started on the port of one that died.
- A plain `ddp up` (Android) whose snapshot the emulator turned down booted cold each time from then on. The next `up` saves it again.
- The step after a lost emulator names every option of the `up` that made it (`--memory`, `--keep`, `--full` and others).
- `ddp up` removes only the overlays in the emulator's own temp folder (`android-<user>`), never files in another folder named `android-*` there.
- `ddp walk replay` presses the element it found for an `activate` without the library, also when two elements share its label. On the other platform it no longer takes the first of several elements with the walked name when the walk does not say which, and an expected `Delete [2]` needs two on screen: both passed before.
- A JUnit report no longer holds characters XML does not allow (a terminal colour in a failure message), which made a parser refuse the whole file.
- `ddp up` (Android): an emulator that ended before its boot was done (a crash, or stopped after the boot timeout or a missing renderer) left its read-only overlays in the temp folder, hundreds of MB each and in memory where `/tmp` is. `up` now notes them while it waits for the boot and removes them once the process is gone.
- Android `tap` with the library touched a Compose element that the platform's action bar or a `Toolbar` lay over, in an app drawn edge to edge, and the touch went to the bar. The bars take every touch by their own code; the hit test now counts them, so the tap uses a point the bar leaves free or is refused as `covered`.
- `ddp background` without `--app` on Android refuses when another app is in front (`not_in_front`), naming both. It took the session's app, sent it away and brought it back, so the app that was in front ended behind it.
- The last lines of an emulator that died also show its last 'detected a hanging thread' line when the five at the end are teardown after it.
- `ddp down` on Android waits until adb drops the emulator (up to 10 s). adb listed it as offline for a few seconds after the process ended, and a `ddp up` on the same port right after failed with `port_taken`.
- `ddp set orientation` on Android comes back once the screen has turned and holds still for 300 ms (up to 3 s), when there is a session or `--device` to look at. It came back right away, `wait text` found the element at its new place while the screen still turned, and a tap then was dropped and exited 0.
- `ddp wait` ends by its `--timeout`, counted from the command's start. On an app that sent no frames (a blocked main thread), it ran past the timeout by the connect time plus half a second, so a caller with the same timeout stopped ddp before its answer.
- `ddp open <link>` on Android passes the whole link to the app. adb hands the command to the device's shell as one line, so a link with `&` was cut there and the rest ran as a second command.
- An emulator started again after it died asks room for itself only (its AVD's RAM plus 2 GB). It asked for the first boot's `--min-free`, which can hold room for two emulators, so the restart was refused with enough memory for one.
- `ddp launch` on Android no longer reports a failed launch when `am start` ends after "Starting:" without saying how the start went, while Android has the app in front. A launch that did fail says am's exit code.
- `ddp launch` and `ddp up --install` on Android start the app with the launcher's intent (action MAIN, category LAUNCHER), as Android Studio's Run and a tap on the icon do. The app saw no action and no category, and a later tap on its icon stacked a second copy of the activity on the task.

## 0.6.4 (2026-12-05)

### Fixed

- A live `record`, `read` or `watch` with a `--then` action slower than the take ended at its first frame (`recorded 1 frames live`, seen with a tap while the keyboard opened). The action now runs alongside the take, and the take stays open until the action ends.
- `ddp source <element>` for an element no longer on screen now says `no element '<element>' on screen` with `next: ddp tree -i` on both platforms, like the other commands. Before, it said the app's bare `No element` on Android, and printed no reason on iOS.

## 0.6.3 (2026-12-02)

### Fixed

- Android: under an instrumented test the history no longer captures screens. Capturing read Compose semantics on the main thread while the test read them from its own thread, and the app crashed with `Detected multithreaded access to SnapshotStateObserver`. Events are still kept; `ddp test --env agentddp.history=on` keeps the screens too, and `ddp history` says when they were not kept.

## 0.6.2 (2026-11-27)

### Added

- `ddp activate <element>` on iOS simulators: the element's accessibility action through the simulator's accessibility, as VoiceOver presses it, with no touch. It presses what `tap` refuses as `untouchable` (a SwiftUI `allowsHitTesting(false)` button, an element with only an `accessibilityAction`). A disabled element is refused before anything is sent (`no_action`); a press the app says did nothing is `refused`, never reported as pressed. With or without the library. Checked live on an iOS 27.0 simulator, Xcode 27.2.

### Changed

- `tap` on an `untouchable` element: `next:` is `ddp activate <element>` on both platforms, no longer Android only.

## 0.6.1 (2026-11-26)

### Changed

- `ddp activate` on a disabled element that has no click action: `next:` is `ddp tree` to wait until the app enables it, no longer a `ddp tap` that would be refused too.
- `ddp activate` with the library in the app ends `no checks (done through the accessibility tree)`, no longer `no checks (no SDK)`.
- README: a real recording of a walk and its replay on an Android emulator, images in place of most text; FAQ, MCP and limits moved to `docs/faq.md`. The npm page shows the same README and a new description.

### Fixed

- The README's npm, CI and license badges showed as broken images on GitHub (its image proxy timed out on the live badges); they are fixed badges now, and CI is GitHub's own.

## 0.6.0 (2026-11-25)

### Added

- Leases, one owner per Android device. `ddp up` takes one for its emulator and `ddp down` gives it back; `ddp lease <device>` and `ddp release <device>` do it for any adb device. The owner is `DDP_OWNER`, or the folder ddp runs in. A command for a device another owner holds is refused before it does anything (`emulator-5560 is leased to /work/app since 14:02: one owner per device`, code `leased`), and `ddp devices` lists who holds what. A lease names one boot of the device, so a new emulator on the same port is free.
- `ddp up --platform android` reads the available memory before the boot (Linux) and starts nothing with less than the AVD's guest RAM plus 2 GB (`low_memory`); `--min-free <GB>` sets the bar. `ddp clean` ends the Gradle daemons that Gradle marked idle and says the memory that freed.
- `ddp up --gpu vulkan`: the graphics card through Vulkan (`-gpu host -feature GuestAngle,Vulkan`), named as `draws with <card> (Vulkan)`.
- Warm boots on the graphics card. `--gpu host` and `--gpu vulkan` start from a snapshot of their own (`ddp_host`, `ddp_vulkan`), made on the first use, where they booted cold before: 6.6 s against 17 to 25 s with Vulkan, 7.6 s against 14 s with OpenGL on one PC. `up` says what it started from; `--cold` boots without a snapshot.
- `ddp test --install <apk>` (repeat for more) and `ddp up --install`: an APK the device already holds byte for byte is not sent again.
- `ddp test` prints where the time went: `phases: boot 6.6s (from the snapshot ddp_vulkan, at ddp up), install 0.3s (2 of 2 unchanged), runner start 1.1s, tests 41.2s`; `phases` in `--json`.
- `ddp test` goes on after a run ends early. An emulator `ddp up` made that dies or freezes in the run is started again on its port, gets the `--install` APKs again, and the run goes on with the test that was running and the ones after it (`RESTARTED emulator-5560 in 16.9s (in Class#method): ...`); a test the emulator is lost in twice is given up on and the rest still runs. `--restarts N` sets how often (3; 0 for the old behaviour).
- `ddp test` checks before the tests that an app's window can take the focus on the device (the screen on, the keyguard away, Settings opened and closed). A device where the focus stays on the launcher ends with `no_focus`, an emulator of ddp's own is started again. `--no-focus-check` skips it; `focus` is a phase.
- `ddp test --rerun-failed`: each failed test runs once more after the run; one that passes then is `FLAKY` and counts as passed. `--class` takes several classes with commas, and `--env notClass=...` leaves tests out.
- `ddp up --hwui skiagl|skiavk`: what the apps in the guest draw with (`debug.hwui.renderer`), set after the boot and read back.
- The core guide says how to use Xcode's own tools and ddp together.
- `ddp activate <element>` on Android: the element's click action through the accessibility service, as TalkBack presses it, with no touch. It presses what `tap` refuses as `untouchable` (a Compose `semantics { onClick }` with no pointer input). An element with no click action is refused (`no_action`), never reported as pressed. Android only for now: on iOS it is refused (`not_supported`); iOS follows in 0.6.1. With or without the library; the runner is version 10.

### Changed

- An install Android turns down is reported in adb's own words, whole. An app installed with another signing key gets its own code, `signing_key_differs`, and the uninstall as the next step.
- `ddp up --install` passes `-t` to adb, so a build marked test-only installs.
- `ddp test`: the app's process crashing in a test was `STOPPED in Class#method: Process crashed.` and ended the run. It is now `FAIL Class#method: Process crashed.` and the tests after it still run. `STOPPED` is left for a run that could not go on.
- `ddp test --on`: the run is split by how long each test took when it last ran (kept in `~/.ddp/test-times/<app>.json`), whole classes per device, not by AndroidJUnitRunner's `numShards`, which splits by count: on one suite of 360 tests its two halves took 205 s and 264 s. The first run of an app splits by count. `listing` is a new phase.
- `--install` on an emulator `ddp up` started: an app there signed with another key (one baked into the base's snapshot by an earlier build) is uninstalled and the install runs once more. Other devices still get `signing_key_differs`.
- `ddp up --json` printed its text line, not JSON. It now answers one object (`platform`, `device`, `seconds`, and `boot`, `renderer`, `hwui`, `port` when known); what the install and the app's start print goes to stderr.
- An adb command whose output did not fit in a pipe (64 KB) waited until its deadline and counted as no answer: a listing of a few hundred tests, so `ddp test --on` and a run that went on after a restart could not list the tests of a big suite. The output is now read while the command runs.
- Shorter action lines: without the library a line names the device only when `--device` gave it (`tap Save in 47ms; ...`, not `tap Save on emulator-5560 in 47ms; ...`), and on both paths a text that says something else at the same place is one change, `changed: @e7 "Last action: none" -> "Last action: rename"`, instead of one element new and one gone. A label change on the sample went from 125 to 103 bytes.
- Without the library, an action looks again as soon as the last look ends when that look took 100 ms or more, instead of waiting 100 ms more.
- `ddp up --platform android --port <N>`: the emulator's console port, even, 5554 to 5682, refused when taken (`port_taken`). Without it the first free port from 5560, as before.
- `ddp test` names each skipped test: `SKIPPED Class#method`, `skipped_tests` in `--json`.
- `ddp test`: a run with no test in it (a filter that matched none, a device gone before the first test) was a pass with `0 passed`. It is now `STOPPED no test ran ...` and exit 1.
- `ddp devices` gave another answer in another folder: an emulator `ddp up` made elsewhere had no `ddp up made it`, no `draws with`, and once dead it was not listed. `up` now also keeps its emulators in `~/.ddp/emulators/`, so `devices` says the same from any folder; a dead one names the folder to run `ddp down` in.
- An emulator from `--gpu host` that died because its OpenGL context was lost (`GLXBadContextTag`, `eglMakeCurrent failed` in its log; on Linux with NVIDIA, twice in a 9-minute suite) says so, and the next step is `--gpu vulkan`, which does not draw through that context.
- `ddp down` and a restart remove the temp images (about 1 GB per read-only emulator) of an emulator that was killed or died.

### Fixed

- Without the library on Android 14 and later, an action said `nothing changed within 1000ms` when the screen did change: the runner read a cached accessibility tree that a Compose app does not tell it to drop. On the sample, 7 of 8 taps and activates that changed a label were reported as no change. The runner now drops the cache before each read and reads the tree back a level at a time, each level asked for at once (the app answers one request a frame while it draws): every change seen, 16 of 16, at about 1.0 s per action against 1.3 s before. Before Android 14 a read can still be stale.
- Android with the library: an element that has only an accessibility action (a Compose `semantics { onClick }` with no pointer input) was reported as covered by its own parent. The reason is now `untouchable`.

## 0.5.1 (2026-11-16)

### Added

- `ddp up --platform android --gpu host|software`: what the emulator draws with. `host` is the machine's graphics card (`-gpu host`, a cold boot: the base's snapshot holds the renderer it was saved with). On Linux the emulator needs an X display for the card even with no window: when `DISPLAY` is not set, ddp uses the first X server running on the machine (and `~/.Xauthority`), and says so when there is none. `software` is the emulator's own renderer on the CPU. Without `--gpu` nothing changes: the emulator chooses, and with no display that is software.
- `ddp up`, `ddp devices` and `ddp doctor` name what an Android device draws with, as SurfaceFlinger says it: `draws with NVIDIA GeForce RTX 4070 SUPER/PCIe/SSE2`, or `draws with Google SwiftShader (software, not the graphics card)`, so a silent fallback to software shows. `devices --json` has `renderer`. `up --gpu host` that ends up in software is shut down and refused (`gpu_fallback`).

- An emulator `ddp up` made that died or froze is said so, by any command: `emulator-5560 died: the emulator's process (pid 1833872) is gone`, or `emulator-5560 is hung: the emulator's process runs (pid 1833872) but adb got no answer in 5s`, each with the emulator's last lines and `next: ddp down emulator-5560, then ddp up ...` with the options it was made with (codes `emulator_died`, `emulator_hung`). A command that fails on such an emulator reports that instead of what it ran into, and a command still waiting on it after 15 s ends with it: adb does not give up on a frozen emulator by itself. `ddp devices` lists it as `died` or `hung`, `ddp doctor` stops at it, and `ddp down` ends the process of one that does not stop when asked.
- `ddp test` reads the run as it goes. When the run goes silent it asks after 10 s whether the device is still there, and stops with what it counted so far when the emulator died or froze or adb lost the device (`STOPPED in Class#test: emulator-5560 is hung ...`). `--stall <duration>` also stops a run in which no test starts or finishes for that long, says how many frames the app drew in the last 2 s when the platform counts them, and stops the app.

- `ddp test --on <device>,<device>`: one instrumentation run split over several devices, one shard each at the same time (AndroidJUnitRunner's `numShards` and `shardIndex`, so every test runs on exactly one device). The counts are joined in one line with each device's part, a failing or stopped test says which device ran it (`FAIL Class#test on emulator-5562: ...`), and `--json` has `devices` and a `device` per failure. Every device is asked for the tests before any starts.

- `ddp version`: the version as a subcommand, with the protocol and the Android runner ddp carries (`ddp 0.5.1 (protocol 2, Android runner 9)`; `--json` for the three). For a tool that lets only subcommands through, where `ddp --version` is refused.

### Fixed

- Off a Mac, `ddp up --platform ios` said `simctl list failed`; it now says iOS simulators run on a Mac only.
- `ddp up --app <id>` and `ddp launch` on a device without the app said it `has no launcher activity`; they now say it is not installed, with the install as the next step.
- `ddp test --json` printed the note that ddp's runner was stopped before the JSON; the note goes to stderr there.
- `ddp devices` waited forever on a frozen emulator: its questions to a device now give up after 5 s.
- `ddp up` on Android left the emulator running when it did not boot in time: an emulator that never reached adb could not be told to stop through it. Its process is now ended, an emulator that ends by itself is reported at once (`emulator_died`) instead of after 180 s, and so is one that cannot start its renderer (`no_renderer`: a display it may not use), which stays up without ever booting. Each says the emulator's last lines, kept in `.ddp/emulator-<port>.log`.

- Android with the library: `tap`, `long-press` and `double-tap` touched an element the keyboard's pan had moved above the screen (`tapped animatedButton at (540, -316)`) and the app took it, though no finger gets there. The library asked each window by where its content was drawn, which under a pan reaches past the screen; it now asks by where the window sits. The CLI also refuses an element with no part inside the window, with any library version: `animatedButton is off screen at [383,-385 315x137]: bring it into view first`, next the swipe that brings it back. `check tappable` leaves such elements out: content scrolled out of the window is not a control a touch misses. `screen.hit` answers them `outside` by `the window`.

## 0.5.0 (2026-11-08)

### Added

- Without the library: `scroll up|down|left|right [--in <element>]` moves the content slowly and holds still before letting go, so nothing flings; `scroll down --to <text>` scrolls until the element is on screen and prints it with its ref, and stops at the end of the list. A touch on an element off screen now points at it (`next: ddp scroll down --to '<label>'`).
- Without the library: `type --clear` empties the field first (Control-A and Delete on Android, Command-A and Delete on iOS); `press` takes `Escape` and the arrows, and on Android `Home`, `Recents` and `Notifications`. With the library both are refused instead of doing nothing.
- `wait text|id <x> --gone`: until no element matches, with or without the library.
- Without the library, `type` takes text with characters a US keyboard has no key for (ñ, é, an emoji): iOS pastes it with Command-V from the simulator's pasteboard and puts back what the pasteboard held; Android sets it into the focused field at its cursor, as UiAutomator's setText does. Before, it was refused. iOS asks the person before an app pastes from another one, so ddp refuses such text until `ddp permission grant paste` (the app's "Paste from Other Apps", kept in the simulator's privacy store: new hook `simulator.tcc`, asked by `ddp doctor`).
- Android phones: the runner keeps the screen on while it runs, and a touch or key on a locked or dark screen is refused instead of reaching the lock screen. An install a phone turns down by itself (MIUI asks on its screen) says so and what to tap; on MIUI `ddp doctor` reads "USB debugging (Security settings)" (hook `miui.adbInput`). ddp installs its runner only when the device does not have the same one byte for byte, so a MIUI phone asks once per ddp version, not each time the runner starts again (after 5 minutes without a command).
- `ddp screenshot [out.png] [--of <element>]`: the screen as the device takes it, or the part one element covers (its frame in the screen's pixels), with or without the library. `find role <type>` without the library: the elements of one type, as `tree` prints it.
- Without the library, `tree` marks `checked`/`unchecked`, `selected`, `expanded`/`collapsed`, `focused`, `password` and `error "..."`, and an action that changes one says so (`changed: @e5 "Wi-Fi" checked`). On Android a line ends `in front: <package>, not <app>` when another app is over the session's.
- `ddp permission grant|revoke <name>`: one of the app's permissions, set as the platform's own switch does (iOS `simctl privacy`, Android `pm grant|revoke`).
- `ddp devices`: the booted simulators and adb devices, with the ones `ddp up` made and the sessions in this folder that use each.
- iOS without the library: `back` is the edge swipe, sent through the simulator. It needed the library, so it failed after iOS ended the app (a permission change does).
- Every action says what it changed, with refs: `tap`, `swipe`, `drag`, `double-tap`, `long-press` (and `type`, `press` without the library) wait for the screen to settle (the first change within 1 s, then until it stops, at most 3 s) and print `changed`, `new` and `gone` with the `@eN` of each, so the next step needs no `tree`. An element keeps its ref for the session: `tree` no longer renumbers refs an agent may still hold.
- `ddp walk`: a task walked step by step and kept as a file. `walk start "<task>"`, then every action is a step with what it touched, what changed and a screenshot taken in the background; `walk expect <element>` adds a check; `walk end pass|fail` prints one line per step. `walk replay` does it again with no model: targets are found again by id or label, never by pixels, and a replay fails only when a target or an expected element is not on screen. `walk parity` compares the last iOS and Android replays step by step. ddp calls no model; the agent walking is the model.
- App lifecycle without adb: `ddp stop` (force-stop / terminate), `ddp clear` (the app's data, like a fresh install), `ddp logs --since-launch` (the app process's lines since it started, no take needed) and, on Android, `ddp test`: the app's instrumentation tests with `FAIL` lines and passed, failed and skipped counts, exit 1 on a failure. `test` frees UiAutomation from ddp's runner first.
- `ddp perf` prints fps (the main thread's vsync callbacks a second) and, on iOS, the main thread's work per refresh (mean, p95, how many over a refresh): the run loop's busy time up to Core Animation's commit. iOS gives no frames-drawn count, so the work is per refresh. Missed refreshes are now counted out of all refreshes in the window, not out of those the main thread ran. New `perf.metrics` field `fps`; iOS fills `drawMeanMs`, `drawP95Ms` and `drawnOverRefresh`.
- `ddp compare --on A,B --structure` works without the library: a side can be a device id, and when either app has no library both come from the platform's accessibility tree (merged labels split, a text field's placeholder counted, only text fields told apart as a kind).
- `ddp doctor` starts the app when it is not running, or brings it to the front (never a restart), and the session follows the new run.
- `ddp launch` with an app that has no library keeps a session through the platform, as `ddp up` does, instead of failing.
- `ddp media` on Android shows the app's media session as the system lists it (a Media3 `MediaSession` too): state, position, rate and the system's description, also without the library (`--device`, `--app`).
- `ddp up` with an app that has no library keeps a session for it: actions and `tree` work without `--device`, and commands that need the library say so.
- `ddp up --platform ios|android [--install <build>] [--app <id>]`: a simulator or emulator of ddp's own for a run. iOS clones a base simulator (`ddp-base`, made and booted once on first use); Android starts the base AVD (`ddp_base`) read-only from its quickboot snapshot on the first free even port from 5560, never 5554-5558. Then it installs and starts the app and connects. `ddp down [<device>] [--all]` shuts down and removes only devices `ddp up` made, listed in `.ddp/devices.json`.
- Android apps without the library: `tap`, `double-tap`, `long-press`, `swipe`, `drag`, `type`, `press` and `tree` with `--device` go through ddp's runner, an instrumentation inside the ddp binary that it installs and starts when needed. Touches are the system's own input (a tap in about 35 ms, `adb shell input` took 70-115 ms), and a place can be a label or resource id from the platform's accessibility tree, not only `x,y`. iOS simulators work the same way, from the Mac, with nothing installed in the simulator and no XCTest: touches and keys go into the simulator's own HID service and `tree --device` reads its accessibility service (two private hooks, `simulator.hid` and `simulator.accessibility`, asked by `ddp doctor`). Before, iOS refused `--device`. Nothing is checked without the library: the output says `no checks (no SDK)`. Double tap now works too.
- `tree --device --json`: each element's `parent` (the key of the nearest listed element above it) on iOS and Android, and on iOS its UIAccessibility `traits` (`keyboardKey`, `selected`, `header`, ...), so a checker can tell the keyboard and the bars from the app's own elements. Android runner version 4.
- Android library: each element has its `parent` from the semantics and View trees and, when a clip or the window cuts it, `visible` (null when none of it shows). `tree` nests by that parent, and `tree --json` gives both, so a message scrolled half out of its list still has the list as parent. Before, the parent came from frame containment and was null there. iOS sends neither (its elements are VoiceOver's leaves).
- `wait id|text`, `wait --settled` and `find text|id` take `--device`: they read the platform's accessibility tree for an app without the library.
- `tree --json` with the library has the screen size and the scale (`screen`, `scale`), so a dp or pt check needs no `wm size`.

### Fixed

- Android library: an app on Compose 1.9 closed as soon as ddp connected (`NoClassDefFoundError: RecomposeScopeObserver`). Compose 1.9 replaced the composition observer `ddp recompositions` reads, and the library loaded it when a connection opened. It now loads only for `recompositions`; on Compose 1.9 the runs are counted and the line says the causes were not read (new hook `compose.compositionObserver`). An error inside the library now ends only that connection, never the app.
- Android: when the app ended while ddp connected to it, `launch`, `up` and `doctor` said it had no library and went on through the platform. They now say it ended and point at `ddp crash`.
- Without the library: a tap right after an app started could land on another element. Settings put a row above General while ddp was about to touch it, and the tap opened that row. ddp now looks twice before it touches, finds a target that moved again, and refuses one that keeps moving for 2 s.
- Android without the library: `back` and `press` went to whatever was in front, so Back on a USB install or a permission dialog said no for the person. While another app is in front they are now refused with its package. `back` goes through ddp's runner like the other keys and says what changed. ddp says on stderr when it installs its runner.
- Android `launch` said it launched the app while another app's activity (a USB install dialog) stayed over it. The line now ends `in front: <package>, not <app>`.
- Android without the library: a menu, a dialog or a sheet (a window of its own that takes every touch, which Android lists alone) read as every element of the app gone, and a touch on one of them said "scroll down". The line now says the window opened over the app and lists its elements as new; `tree` says it is open; a touch under it is refused; when it closes the line says what changed under it. Runner version 9.
- With the library, an element that has an id could not be named by its label (`tap Busy` said "no element", `tap busyButton` worked), though `tap` takes an id, a label or a ref. A label now names the one element that has it; a label more than one element has names none.
- `ddp doctor` on Android 11 said the app was not in front and brought it there when it already was: Android 11 names the resumed activity `mResumedActivity`, not `topResumedActivity`.
- Android `permission grant|revoke` refused by an older Android said only "Exception occurred while executing 'grant'"; it now says why (`has not requested permission`, `Unknown permission`).
- Android without the library: a key the system refused still read as pressed; the runner now checks each key it sends, as it did for touches.
- Android without the library: `type` waited for each key event before the next, about 240 ms a character in a Compose field. Only the last one waits now: 10 characters went from 2.4 s to 0.8 s.
- Android without the library: `press Enter`, `Tab` and `Backspace` did nothing. The runner's key events carried no time, and the system dropped them as stale. They now carry the time they are sent.
- `ddp permission grant` said "granted" when nothing was granted: Android 16's `pm grant` exits 0 and prints nothing for a permission the app does not declare, and `simctl privacy` takes any bundle id. Android now reads the permission back from the package, and iOS refuses an app that is not installed.
- `ddp devices` listed sessions from an earlier emulator on the same serial as using the new one. On Android it now lists only sessions saved since the device booted.
- Android without the library: the first command after `ddp up` failed with "the app closed the connection without answering". On an emulator booted a minute before, the runner took 21 s to start and ddp waited 10 s. It now waits 40 s, and says the runner did not start if it still does not.
- Without the library, `scroll --to` right after `back` could print an element at its place in the middle of the transition. Its first look now waits for the screen to be still.
- iOS library: the app aborted when a focused text field's layers held an infinite number (`Invalid number value (infinite) in JSON write`): `try?` does not catch the NSException JSONSerialization raises. A NaN or infinite number is now written as null.
- Android without the library: while ddp's runner held UiAutomation, TalkBack and every other accessibility service were off. The runner now asks UiAutomation to leave them running.
- Android without the library: an empty field's hint was its label and, once typed in, the typed text became its label, so an empty field read as filled and typing renamed it. A field is now named by its hint and holds what was typed as its `value`.
- Without the library, elements with no label and no id were `?`, `? [2]`...: the first had no ref and never showed in a change line, and the numbers moved to another element when one was added above. Such an element is now named by its type and place (`ImageButton [24,96 48x48]`); its ref ends when it moves instead of landing on another one, and one that moved counts as moved, or changed when its value did.
- `ddp down` run in another folder or session than `ddp up` said `next: ddp up --platform ios`, so the device kept running. It now names the folder it read and points at the session that holds the device (`next: ddp down --session run1`), or says to run it where `up` ran.
- `--until` and `query --where` with `<`, `>`, `<=` or `>=` compared a number with a word as text, so `ddp state watch spent --until '<budget'` was met at once ('123' < 'budget'), and text that is not a number could be "more" than one. A number is now ordered only against a number: a word is refused, a value that is not a number never holds. `state watch` reads another app value named on the right (`--until '>budget'`) and every value the condition names (`'total>100 and mode=done'`).
- Android: `doctor` said "agent-ddp library in the build" for an app without it on a phone that also had ddp's sample: the check matched any package named in the dump. It now looks for the library's starter in the app's own manifest, and `launch`/`up` do not wait 15 s for an app without it.
- iOS: `tap` refused SwiftUI's `VideoPlayer` ("taking no touch") although a tap shows its controls. AVKit puts an empty SwiftUI view over the video and takes the tap with UIKit recognizers on a view around it; the hit test now counts those for what is inside that view and shown. A hidden control in there (the volume while the controls are hidden) is still refused.
- iOS: `ddp media` listed a second player, paused with nothing loaded, for every SwiftUI `VideoPlayer`: AVKit's hidden spare layer. Hidden and clear layers, and what is under them, are left out.
- `ddp media` prints the now-playing fields in one order (iOS hands them over in none).
- iOS without the library: `tree --device` showed SwiftUI's navigation bar and tab bar (iOS 26 and later) as one empty `Group`, so Close, toolbar buttons and tabs could not be tapped by name. Their children now come from the full accessibility tree.
- Without the library, a label or id that names more than one element (the tab "Sets" and a bar titled "Sets") touched the first one. It is now refused with the refs to pick from.
- Android without the library: an element that scrolled out of view, or that the keyboard pushed off screen, was reported `gone`. It now counts as moved, as with the library; the runner marks such elements `shown: false` and `tree` leaves them out. A runner left running by another ddp is replaced.
- Android library: nodes under `clearAndSetSemantics` were elements (with `tap`) although TalkBack never reads them. They are now paint of the element that cleared them.
- `long-press` and `double-tap` with the library did not wait for the hit test as `tap` does, so a press on a covered element went to the cover. They now refuse it the same way (`--force` presses anyway).
- `type --into` on an Android Compose field returned before the field held the text. It now waits until the field's text changed (2 s at most, and says so).
- iOS `set text-size largest` said done and changed nothing: simctl ignores names it does not know. `default` and `largest` now work on both platforms, and a name the platform does not take is refused.
- iOS without the library: after an `xcodebuild test` UI test run, `tree --device` showed 0 elements (or only the status bar) for every app until the simulator rebooted. XCTest sets the simulator's `ApplicationAccessibilityEnabled` to false when it ends. ddp now reads that preference on each look, turns it back on when it is off, says so, and reads the tree again (about 2.5 s, once).
- `check overlap` said COVERED for a text its list had scrolled almost away (7 px left at the list's edge): the strip held none of its glyphs. A text cut by its container is no longer judged.
- Without the library, an action on an element failed at once when the tree did not list it at that moment, as while an iOS context menu opens. It now waits up to 2 s for the element, as `tap` with the library does.
- Android without the library: ddp's runner kept running after the last command and held UiAutomation, so the app's own UI tests on that device failed with "UiAutomationService already registered". It now ends itself after 5 minutes without a command, and `ddp disconnect [--device <device>]` stops it at once.
- iOS without the library: a tap on an element below the fold (a long consent sheet at the largest text size) touched outside the screen and said "nothing changed". VoiceOver lists a scroll view's whole content; ddp now marks elements with no part on screen `shown: false` as on Android, leaves them out of `tree`, and refuses a touch on one with its frame. An element partly on screen has the frame of that part.
- Without the library, an element whose id showed up between two looks (SwiftUI's tab buttons, a moment after launch) was reported gone and new. The same label, type and place is now one element.
- iOS `set locale es-ES` wrote only `AppleLanguages`, so dates and numbers kept the old region's format (`AppleLocale` stayed `en_CO`). It now writes both (`es_ES`).
- iOS without the library: a tap on an element under a bar (a chat's composer over the end of the list) touched the bar and said "nothing changed", or opened the keyboard. The touch now goes to the point UIKit's accessibility says reaches the element (its visible point), and is refused with `is covered` when none does; `tap --force` touches the middle anyway.
- iOS without the library: the keyboard's prediction bar came as plain buttons. Every element in the keyboard's window is now `window: "keyboard"` in `tree --json`.
- iOS without the library: in a full screen cover over a sheet, VoiceOver's flat tree has no navigation bar, so Back and the title had no `parent`. `tree` now lists named containers the flat tree leaves out from the full tree, as their elements' parent (also the keyboard's `Typing Predictions`).
- `--help` said `--device` was Android only on `tap`, `type`, `long-press` and others; it works on iOS simulators too.

## 0.4.0 (2026-11-03)

- `ddp recompositions [--for 3s] [--then CMD]` (Android): which composables ran in the window, how often, and which state objects made Compose run them again; androidx's own composables are counted and listed with `--full`. The counts come from the trace calls the Compose compiler writes in every composable body, the causes from Compose's composition observer. A tracer the app has (Perfetto's runtime-tracing) keeps working. Two new engine hooks: `compose.tracer`, `compose.wrappedComposition`.
- `ddp source <element>`: which line of the app's code made an element. Android: the composable calls above it with file and line, then its modifiers in chain order, from the source information the Compose compiler keeps in Debug builds (Layout Inspector's data). Google's `ui-tooling-data` reads it from the app's own copy, so ddp ships no Compose library of its own. Two new engine hooks: `compose.inspectionTables`, `compose.sourceInformation`. iOS: for a UIKit view, the app's functions that created it, with file and line, from its allocation stack (launch with `--env MallocStackLogging=1`). For a SwiftUI element, the app view whose `body` wrote it and the views around that one, with the line of each `body` and the modifier calls in it (launch with `--env SWIFTUI_VIEW_DEBUG=1`). ddp matches SwiftUI's view debug tree against the static type of each view's `body`, and answers only when exactly one view can have written the element; otherwise it says the view is not known. The app answers in about 160 ms on the sample screen. Two new engine hooks: `swiftui.viewDebugData`, `swiftui.viewTypes`.
- Android: a Compose `Icon` or `Image` is a `bitmap` node, with the painter's class and the icon's `tint`. Before, a glyph inside an `IconButton` had no node, so nothing showed under a badge drawn over it.
- Fixed: `tree --within` left out what draws inside the element's frame but belongs to another element, such as an unlabeled overlay on an icon inside a button. Those nodes now show after the element, each with its owner (`inside` in `--json`).
- Fixed: Android `record --then "am instrument ..."` said "no recording arrived". The instrumentation starts a new app process after the request went out. ddp now runs the `--then` command while it waits and asks again each second until the app starts recording.
- `ddp connect --wait 15s` keeps trying while the app starts, for a test run that opens the app's endpoint seconds later. `ddp launch` uses the same wait.
- Fixed: on iOS a layer under a filter, a blend or a material (a toolbar item under Liquid Glass) showed its own fill, white, as if it were the drawn color. Colors from before an effect now show as `fill before effects` and `color before effects`, and no state, query or check reads them. This applies on both platforms.
- Fixed: Android `check a11y` said NO LABEL for an `IconButton` named only by its `Icon`'s `contentDescription`. A control that merges its children and has no text now takes the description Compose merged into it, the one TalkBack reads.
- `ddp skills get core` now starts with which command answers which question: slow, leaking, crashed, platform warnings, a breakpoint, the app's storage and network, motion, and device actions. Before, most of the 0.3.0 commands were only in `--full`. The `ddp --help` summary lists every command, and each MCP tool says what its command does instead of pointing to the guide.

## 0.3.0 (2026-10-30)

- iOS needs Xcode 16.4 or later (was 15.4). GitHub retires its last runner with Xcode 15.4 on November 2, and 16.4 is the oldest Xcode left there with an iOS simulator, so older ones can no longer be checked.
- iOS: the shapes inside a SwiftUI `Canvas` or `drawingGroup` are `draw` nodes, like Android's Canvas replay: circle, rect, rounded rect, oval, path or line, with bounds, fill or stroke, and color alpha (a dimmed context too). They come from RenderBox, SwiftUI's renderer, through a new engine hook, `renderbox.displayList`, which turns on RenderBox's XML recorder for the app run (Debug only). Text and images in a Canvas are not read yet and are counted as `unread`. Measured on the sample: no change in capture time (5.6-6.1 ms a frame) or app CPU and memory.
- Fixed: `check a11y` said SMALL TARGET for a control partly past the screen's edge, such as a list row half scrolled off; the edge cut its reach, not its size. Such a control is no longer measured.
- `ddp skills get app`: stepping back in an app with a pure engine, through an app `replay` command; ddp does not model the engine.
- `ddp debug <FILE:LINE> [--for 30s] [--then CMD]`: stop once at a line with the platform's debugger (LLDB on the simulator, jdb over JDWP on Android), print the stack and the locals, then the app runs on. Exits 1 when the line does not run in time.
- `ddp animations` (iOS): the Core Animation animations on screen, by layer, with key path, class, duration and repeat. `ddp eval <id> layer.speed --set 0` holds one. Android refuses: Compose animations are not listed by the platform.
- `ddp eval <id> <path> --set VALUE` (iOS): try a style live, a number, `true`/`false` or a color set on the element or its layer, then read back from UIKit. Android refuses: Compose takes its values from the app's state.
- `ddp launch --arg` (iOS, repeatable): a launch argument as an Xcode scheme passes it, such as `-_UIConstraintBasedLayoutLogUnsatisfiable YES` so iOS 27 logs Auto Layout conflicts for `ddp audits`. Android refuses it and points to `--env`.
- Android: a layer dimmed in a `graphicsLayer { alpha = ... }` block now shows its opacity; only `graphicsLayer(alpha = ...)` and `Modifier.alpha` were read before. The block runs on Compose's own `GraphicsLayerScope()`, so it reads the same animated state.
- `ddp net get` shows a request's phases (`timing`: dns, connect, tls, wait, and download on iOS), its `protocol` and whether it `reused` a connection, when the app passes `AgentDDP.timing` to URLSession (iOS) or `AgentDdpNetwork.timing` as OkHttp's event listener factory (Android). On iOS a response from URLSession's cache says `cache`.
- `ddp inspect`: a person taps an element on the phone and ddp says which, from the taps History keeps. `ddp highlight <element>`: a box over it in the live app for a while (new protocol method `screen.highlight`).
- `ddp logs --follow --source`: on iOS each line also says its subsystem and the library that wrote it (`log.entry` adds `subsystem` and `sender`).
- `ddp net cookies` and `ddp net clear-cookies`: the app's cookies by name, domain and expiry (never the values) from `HTTPCookieStorage.shared` or the default `java.net.CookieManager`, and clearing them. Offline and slow networks stay `ddp net fail` and `ddp net mock`.
- `ddp profile [--for 3s]`: the functions the app spends its time in, from `sample` on the simulator or `simpleperf` on Android, top entries only, kernel waits counted apart.
- `ddp memory [summary|leaks|heap]`: the app's memory with the platform's tools: `footprint`, `leaks` and `heap` on the simulator process; `dumpsys meminfo` and `am dumpheap` (an `.hprof` in `.ddp/`) on Android.
- `ddp audits [--since 5m]`: the runtime warnings the platform wrote in the app's log (SwiftUI and AttributeGraph issues, Auto Layout conflicts (iOS 27 logs them only with `-_UIConstraintBasedLayoutLogUnsatisfiable YES`), Main Thread Checker; StrictMode, skipped frames, leaked windows), exit 1 when there is one. The samples get a `warn` command.
- `ddp back` (the Back key, or iOS's edge swipe) and `ddp background --for 2s` (leave the app and come back). History records `background` and `foreground` from the platform's notifications. `app.info` adds `screen`.
- Device actions with each platform's own tool: `ddp set location` and `set orientation` (Android), `ddp biometric enroll|match|fail`, `ddp push` (iOS, `simctl push`; `not_authorized` when the app has no notification permission) and `ddp job` (Android, JobScheduler). What a platform cannot do from the host is refused with the reason.
- The new commands work like the old ones for agents: `--json` on `state`, `events`, `storage`, `perf` and `media`; `@eN` refs for both places of `swipe` and `drag`; and the MCP server offers them (`launch` and `swipe` in `core`, the rest in `live`, `compare` in `checks`).
- Android: what Compose `drawWithContent` and `drawWithCache` lambdas draw is read like a `Canvas` or `drawBehind` one, and text drawn in a Canvas is a `text` draw op with its string. `drawWithCache` goes through a new engine hook, `compose.drawCache`.
- `ddp tap` and `check tappable` see the keyboard: a control all under it, as UIKit's keyboard notifications or Android's IME insets (API 30+) place it, is `COVERED by the keyboard` instead of reaching.
- `ddp media`: the players the platform shows (an `AVPlayerLayer` or `VideoView` on screen) with state, position, duration and rate, and the now-playing info on iOS. A player with no public way in (audio-only, Media3) is shown as an app value, with a recipe in `ddp skills get app`. New protocol method `media.list`.
- `ios/build-swiftc.sh`: builds the iOS library as a static library and module with plain `swiftc`, for apps built without an Xcode project or SwiftPM. CI builds it, and the iOS sample app, on Xcode 16.4, the oldest Xcode supported.
- `ddp compare --on ios,android --structure`: what the two phones draw by label, not pixels: labels only one phone has, and the same label drawn as another kind. Platform idiom no longer hides a missing tab or chip.
- `ddp storage`: the app's files (list, read, remove), its SQLite databases with one read-only query, and its Keychain items or Keystore aliases by name, never their data. Text is redacted like network bodies. New protocol methods `storage.files`, `storage.read`, `storage.remove`, `storage.query`, `storage.keys`. `ddp launch --reset` clears the app's data first.
- `ddp perf [--for 5s]`: refreshes the main thread missed and the worst gap, from the platform's vsync callbacks, plus the app's work per frame on Android (FrameMetrics, without the GPU wait), without a recording. New protocol method `perf.metrics`. History pauses while it measures.
- Gestures with a real finger: `ddp swipe`, `ddp drag`, `ddp double-tap`, `ddp long-press`, and `ddp tap x,y`, each followed by what changed. Without the library, `--device` uses Android's `adb input` with screen pixels.
- Fixed: a command given `--device` for another device than the session's took the session's platform and app.
- `ddp crash`: the app's last crash with its stack, from the platform's own record, after the app is gone. iOS reads the simulator crash report macOS writes, plus the `Fatal error` message; Android reads the crash log buffer (Java and native crashes). Nothing changes in the libraries.
- `ddp events`: events the app sends in Debug (`AgentDDP.event` on iOS, `AgentDdpEvents.send` on Android), the last 200 or each as it comes with `--follow`. Each one is also in `ddp history` next to frames and taps. New protocol methods `events.list`, `events.watch`, `events.unwatch`.
- `ddp state`: values the app adds in Debug (`AgentDDP.state` on iOS, `AgentDdpState.add` on Android), for any app. List, `get`, `set` the writable ones, and `watch --until`. New protocol methods `state.list`, `state.get`, `state.set`. `ddp skills get app` shows an agent how to add them.
- `ddp launch <device> --app <id> [--env KEY=VALUE ...]`: starts the app fresh with values for it and connects. iOS gets environment variables, Android string extras of the launch intent; ddp then asks the app which names arrived (new protocol method `app.launch`, names only) and prints `app received ...`. `doctor` and `logs` point to it when the app is not running, instead of a `monkey` line that did not start every app.
- `ddp compare --reference a.png --screen b.png`: two saved screenshots, so both phones can be captured first and compared later with the devices off.
- `ddp compare --max <pct>` and `--max-band <pct>`: a pass bar the caller sets on the share of pixels that differ, overall and in any one band. Over it, `compare` exits 1. Without a bar it still exits 0.
- `ddp record` keeps the platform's answers at the end of a live take (hit test and pixels), so `check overlap`, `corners`, `a11y` and `jank` on the file judge it as they would live. Before, they said `not judged`.
- Fixed: `ddp compare --device` on iOS failed in a folder without `.ddp` ("The folder screen.png doesn't exist"). Reading a reference that is not a PNG had the same problem.
- Fixed: History used a lot of CPU on an idle screen with a view that redraws every frame without changing what ddp reads, such as a looping Lottie or a spinner. Each redraw ran a full capture on the main thread. After 2 s of captures that see nothing new, History now captures at most every 250 ms, as it already did for busy elements. Measured on the sample's spinner screen: iOS 27.0 simulator 75% CPU before, 4% after, 1% without ddp; Android API 35 emulator, main thread 34-55% of a core before, 10-14% after, 5-11% without ddp.

## 0.2.1 (2026-10-27)

The CLI can compare pixels: the screen against a reference screenshot, and one element against a reference image or against the same element on the other phone. Only the CLI changed. The libraries are the same as in 0.2.0, so there is nothing to update in the app.

### Added

- Every action says what it changed, with refs: `tap`, `swipe`, `drag`, `double-tap`, `long-press` (and `type`, `press` without the library) wait for the screen to settle (the first change within 1 s, then until it stops, at most 3 s) and print `changed`, `new` and `gone` with the `@eN` of each, so the next step needs no `tree`. An element keeps its ref for the session: `tree` no longer renumbers refs an agent may still hold.
- `ddp walk`: a task walked step by step and kept as a file. `walk start "<task>"`, then every action is a step with what it touched, what changed and a screenshot taken in the background; `walk expect <element>` adds a check; `walk end pass|fail` prints one line per step. `walk replay` does it again with no model: targets are found again by id or label, never by pixels, and a replay fails only when a target or an expected element is not on screen. `walk parity` compares the last iOS and Android replays step by step. ddp calls no model; the agent walking is the model.
- `ddp up` with an app that has no library keeps a session for it: actions and `tree` work without `--device`, and commands that need the library say so.
- `ddp compare --reference <image>`: the device's screenshot against a reference screenshot of another size. The reference is scaled to the screen's width with the top edges together. ddp prints the difference overall and in 8 bands from top to bottom, and writes `ddp-compare.png` with three panels: the reference, the screen, and the difference in red. It needs only `--device`, so the app does not need the library.
- `ddp compare <element> --reference <image>` and `ddp compare <element> --on ios,android`: one element's pixels from the app's own windows (`screen.pixels`). The second form compares two sessions, for example the same card on iPhone and Android. Both images are scaled to the same size.
- `--ignore <element>...` and `--mask x,y,w,h` leave a clock, a spinner or the status bar out of the scores.
- A reference can be any image macOS opens with `sips` (JPEG, WebP, HEIC), not only PNG.
- `compare` is a measurement, not a check: it reports no problem and always exits 0.

### Docs

- A simulator booted with `xcrun simctl boot` and no Simulator.app window draws frames when the app has the library. Measured on iOS 27.0: 121 frames in 2 s and `check jank` with no missed refresh (docs/agents.md).

## 0.2.0 (2026-10-24)

The library now serves a control endpoint with names taken from Android and iOS (ADR 0008), and the CLI uses only that. Agents can act on the app, not only read it: touch and type, answer or fail its requests, edit its preferences and run commands the app adds in Debug. `ddp tap` checks first that a touch reaches the element. Every check now reports only what the platform itself answers (its hit test, the pixels of the app's own windows, its frame times), and says `not judged` where it cannot. The engine pieces it reaches outside public API were checked on the iOS 26.5 and 27.0 simulators and on Android API 29, 33 and 35 emulators (docs/hooks.md).

### Upgrading

- Update the CLI and the library together. CLI 0.2.0 speaks only the control endpoint, which libraries before 0.2.0 do not have: `ddp connect` and `ddp doctor` say so with the code `library_too_old`. CLI 0.1.x cannot reach a 0.2.0 library and says `can't reach the app`. Recordings and history files from 0.1.x still open in 0.2.0.
- Scripts that read `ddp tap` output, or expect it to always succeed, see the new output and errors below. `ddp tap --force` is the old behaviour.
- Scripts that read the output of `check overlap`, `corners`, `a11y` or `jank` see the new lines below. These checks judge only takes recorded live by a check (or `explore`); on history or an old file they say `not judged`.

### Breaking

- Protocol version 2. The v1 JSON lines endpoint is gone from both libraries: iOS no longer writes `live.json`, Android no longer opens the socket `agentddp.<package>`. `app.info` and every header say `"protocol": 2`.
- `ddp tap` asks the app's hit test before it touches. It waits up to 2 s for the element to hold still, be enabled and have a point a touch reaches, and fails with `disabled`, `covered`, `untouchable`, `outside` or, on Android, `intercepted` (a parent takes the touch on its way down) otherwise. After the touch it prints what changed, or `nothing changed within 1000ms; look again before a second tap`.
- `ddp tap` on iOS is a real touch, as on Android, instead of the element's accessibility action. Elements with no accessibility action can now be tapped; the button's pressed look shows.
- `check overlap` reports text something is drawn over so it cannot be seen, from the app's pixels, instead of nodes painted over a control by the recorded paint order. A control covered for touch is `check tappable`'s.
- `check corners` reports a draw past a rounded corner only when the app's pixels show it there.
- `check a11y`: `SMALL TARGET` is how far a touch reaches the control by the app's hit test, so SwiftUI's touch radius and Compose's 48 dp widening count; contrast comes from the app's pixels at the end of the take, not the worst frame; text of a disabled control and SwiftUI text under 4.5:1 but over 3:1 (its size is estimated) are not reported.
- `check jank` reports refreshes the app missed, counted by the library from the platform's frame times without its own capture time, instead of frame gaps over three times the usual one. `JANK the app missed 16 refreshes in one place, ...`.
- `get --curve` says `matches easeOut (off by 1%)` and `overshoots by 12%`: a comparison with named curves, not the curve the app ran. `spring` and `loose fit` are gone.
- `--all-frames` is gone from `check`: pixel checks judge the end of the take.

### Added

- Every action says what it changed, with refs: `tap`, `swipe`, `drag`, `double-tap`, `long-press` (and `type`, `press` without the library) wait for the screen to settle (the first change within 1 s, then until it stops, at most 3 s) and print `changed`, `new` and `gone` with the `@eN` of each, so the next step needs no `tree`. An element keeps its ref for the session: `tree` no longer renumbers refs an agent may still hold.
- `ddp walk`: a task walked step by step and kept as a file. `walk start "<task>"`, then every action is a step with what it touched, what changed and a screenshot taken in the background; `walk expect <element>` adds a check; `walk end pass|fail` prints one line per step. `walk replay` does it again with no model: targets are found again by id or label, never by pixels, and a replay fails only when a target or an expected element is not on screen. `walk parity` compares the last iOS and Android replays step by step. ddp calls no model; the agent walking is the model.
- `ddp up` with an app that has no library keeps a session for it: actions and `tree` work without `--device`, and commands that need the library say so.
- Control endpoint in the library: JSON-RPC over a WebSocket. Android: the abstract socket `agentddp.<package>.control`, open to adb and root only. iOS simulator: the port in `Library/Caches/agent-ddp/control.json`. Requests from web pages (with an `Origin`) and with a foreign `Host` are refused. Methods, documented in docs/protocol.md:
  - `app.info`, `app.commands`, `app.run`: the app's details, and named actions the app adds in Debug with `AgentDDP.command` (iOS) or `AgentDdpCommands.add` (Android), in its own Swift or Kotlin.
  - `screen.elements`, `screen.capture`, `screen.frame`, `screen.watch`, `screen.value`: the elements, an image of every window, one frame, a frame stream and one property.
  - `screen.hit`: where a touch on an element would land, from the platform's own hit test (UIKit, SwiftUI's gesture hit test with UIKit's touch radius and SwiftUI's responders, ViewGroup's own dispatch methods, Compose `LayoutNode.hitTest`), without touching, and with `touch` how far a touch reaches each control. On Android it also finds a parent that takes the touch first: an `onInterceptTouchEvent`, a Compose `PointerEventPass.Initial` consumer. What the platform cannot decide (app code decides it, or a hook is missing) counts as reaching.
  - `screen.pixels`: the pixels of the app's own windows, as composited (`drawHierarchy`, `PixelCopy`), and on iOS the screen's colors at each text's ink and clear points.
  - `app.hooks`: every engine piece the library reaches outside public API, its kind, and how often it answered, failed or fell back in this run.
  - `input.touch`, `input.type`, `input.key`: real touches and typing, delivered the way the system delivers them, so gesture recognizers, SwiftUI and Compose see a real finger.
  - `net.list`, `net.get`, `net.watch`, `net.send`, and `net.intercept` with `net.continue`, `net.respond`, `net.fail`, `net.release`: the request log, a request sent with the app's own client, and pausing the app's requests to let them go on changed, answer them or fail them the way the app's client fails (`offline`, `timeout`, ...).
  - `log.watch`: the app's log lines (os_log on iOS, logcat on Android).
  - `prefs.files`, `prefs.read`, `prefs.write`, `prefs.remove`, `prefs.clear`: UserDefaults and SharedPreferences. A write keeps the type the key holds; secrets read as `[redacted]`.
  - `time.*`, `history.files`, `history.read`: the virtual clock and the flight recorder's files.
- Elements carry `disabled` when the platform says so. Frames carry `missed` (refreshes the app missed); nodes carry `corners` (per-corner radii), `effects` (under a filter, blend mode or mask) and, on text, `colors` and `unknownColor`.
- `ddp doctor` prints every engine hook with its state, and fails on a failing one. docs/hooks.md lists them and the versions they were checked on.
- Every check, `check tappable` and `explore` print a line for each hook that failed in the app run, and takes keep them in their `inspect` line. The exit code does not change.
- Takes recorded by a check end with an `inspect` line: what the platform answered at the end (hit test, pixels).
- iOS: `AgentDDP.send(request) { ... }` for the app's Debug network decorator, so its requests can be paused and answered.
- New commands:
  - `ddp check tappable`: every control on screen that a touch does not reach, and why. Nothing is touched.
  - `ddp type <text> [--into <element>]` and `ddp press Enter|Tab|Backspace`.
  - `ddp net send <url>`, `ddp net mock <pattern> --status 503`, `ddp net fail <pattern> --error offline`. `mock` and `fail` answer the matching requests for `--for`, while `--then` runs.
  - `ddp prefs [list|set|rm|clear|files]`.
  - `ddp run [<command> [params]]`.
  - `ddp logs --follow`.

### Changed

- The CLI talks to the control endpoint. `ddp connect` reads `control.json` on iOS and forwards `agentddp.<package>.control` on Android. The output of the other commands is unchanged.
- `ddp explore` skips the controls a touch does not reach and says why.
- `ddp connect` and `ddp doctor` recognise a library before 0.2.0 and fail with `library_too_old` and the fix.
- iOS: the closure given to `AgentDDP.send` is `@escaping`, because `net.send` reuses the last one.

### Fixed

- Android: `prefs.*` with `"file": null` wrote to a file called `null` instead of the app's own preferences.
- Android: a streamed frame could carry the flight recorder's frame number and time when the recorder stamped it before it was sent, so a 1 s `ddp read` could end after a few frames.
- `check a11y` called a Compose control small although Compose widens its touch to 48 dp, and judged contrast against fills the recorder guessed were behind the text.
- `check corners` called a corner bleed where `maskedCorners` or per-corner radii keep that corner square.
- Android, with the keyboard up in a panned window (`adjustPan`): popups' frames, the screenshot, and the points `tap` and `check tappable` asked about were off by the pan, so controls read as covered by what was drawn one keyboard height above them. Frames and touches now go through the window's own place on screen.
- `--max-output 0` printed a `[truncated ...]` note; it now prints nothing, as `explore` expects.
- iOS: `ddp logs --follow` showed hundreds of lines a minute that the library itself causes (its own connections in `com.apple.network`, the accessibility tree it turns on in `com.apple.Accessibility`). They are left out.

## 0.1.5 (2026-10-23)

- Protocol version 1: the libraries send `"protocol": 1` in every header. The CLI stops with `protocol_too_new` when a library is newer than it, and still reads older ones.
- `ddp history` works on iOS. The library records every change, tap, swipe and screen for the last 15 minutes, like on Android.
- History throttles to 4 captures a second (was 10) while only a clock or spinner changes, and detects those animations even when they skip captures. About 4% CPU on the samples with a clock that never stops.
- History stamps a touch when the finger went down, so a swipe shows before what it caused.
- The libraries have unit tests (`ChangeTracker`, frame signatures, gzip), run in CI.
- Code layout: `checks/` has one file per check; capture code moved to `Capture.kt` and `Capture.swift`.
- docs/README.md, STATUS.md, DECISIONS.md, a decision log and ADRs 0001 to 0006.
- README rewritten with real output, prompts to give an agent, MCP setup and a FAQ.
- ARCHITECTURE.md, docs/protocol.md, CONTRIBUTING.md, SECURITY.md and AGENTS.md for contributors.
- CI also checks `rustfmt` and `clippy`, and builds the iOS and Android libraries.

## 0.1.4 (2026-10-23)

- npm is published from GitHub Actions with Trusted Publishing and provenance.

## 0.1.3 (2026-10-23)

- The npm package shows the README.

## 0.1.2 (2026-10-23)

- Fix the JitPack build.

## 0.1.1 (2026-10-23)

- The release workflow builds the CLI binaries. JitPack takes its version from the tag.

## 0.1.0 (2026-10-23)

First public release.

- `ddp` CLI as one native Rust binary, on npm as `agent-ddp`. iOS library by SwiftPM, Android library by JitPack.
- Live mode: `connect`, `tree`, `find`, `get`, `read`, `watch`, `eval`, `time`, `net`, `tap`, `wait`, `logs`, `set`, `open`, `annotate`, `explore`.
- Checks: overlap, corners, jank, settle, a11y, timeline, parity, baseline, all. Each exits 1 on a problem.
- `ddp history` (Android): the last 15 minutes from a flight recorder in the library.
- For agents: guides inside the CLI (`ddp skills`), `doctor`, errors with a next step, `@eN` refs, sessions, `batch`, output limits and an MCP server.
