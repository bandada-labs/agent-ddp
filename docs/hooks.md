# Engine hooks

The platform pieces the libraries reach outside public API, what depends on each one, and what happens when it is missing. The third hard rule (ARCHITECTURE.md): every hook is registered in `Hooks`, counted in every run, and shown by `ddp doctor`. A hook that fails makes its answer unknown, never a problem. Every check, `check tappable` and `explore` print a line per hook that failed in the app run, and the take keeps them (`inspect.hooks`). Each release checks them all live on the sample apps with `samples/hook_matrix.py` and updates the last column. A version not in that column has not been checked.

Kinds: `private` (an Apple symbol, class or selector without a public header), `hidden` (an Android SDK member marked @hide, reached by reflection; Android blocks some per target SDK), `internal` (a framework's internals, found by name or read with Mirror; they can change with any release of the framework).

## iOS

| Hook | Kind | What depends on it | When it fails | Checked on |
| --- | --- | --- | --- | --- |
| `accessibility.automation` (`_AXSSetAutomationEnabled`) | private | SwiftUI elements at all | no SwiftUI elements; doctor fails on 0 elements | iOS 26.5 and 27.0 simulators |
| `swiftui.hitTest` (`_UIHitTestContext`, `_hitTestWithContext:`) | private | tap, check tappable, touch size in SwiftUI | points in SwiftUI content are unknown | iOS 26.5 and 27.0 simulators |
| `swiftui.gestureWinner` (gesture container `responder`, iOS 27 `base.responder`) | internal | whose gesture takes a touch | a SwiftUI gesture never counts as covering | iOS 26.5 and 27.0 simulators |
| `swiftui.responders` (accessibility node geometry, `AGGraphGetWeakValue`) | internal | whose gesture takes a touch | as above; it also fails, instead of reading memory, when the attribute is no longer a one-argument `WeakAttribute` struct whose metadata names its `Value` | iOS 26.5 and 27.0 simulators |
| `uikit.touchRadius` (`contextWithPoint:radius:event:`) | private | the radius SwiftUI hit-tests a touch with | 20 pt, what iOS 27 gives every touch | iOS 26.5 and 27.0 simulators |
| `input.hid` (IOHIDEvent functions, `_enqueueHIDEvent:`, `_contextId`) | private | tap, type, press, input.touch | those commands fail with the missing name | iOS 26.5 and 27.0 simulators |
| `renderbox.displayList` (`RBDisplayList`, `drawInDisplayList:`, `RBXMLRecorderStart`) | private | `draw` nodes inside a SwiftUI `Canvas` or `drawingGroup` | no `draw` nodes; the `opaque-drawing` node and its pixels stay | iOS 26.5 simulator |
| `swiftui.viewDebugData` (`_UIHostingView._accessibilitySwiftUIDebugData`: the view tree with each node's type and the accessibility elements made from it, with `SWIFTUI_VIEW_DEBUG` at launch; `_viewDebugData()` traps on iOS 27 when called outside SwiftUI's update) | private | `ddp source` on SwiftUI | the element gets no source information | iOS 27.0 simulator (probe app and sample, 2026-11-03) |
| `swiftui.viewTypes` (the tree's node types as metatypes; `_typeByName` for views only named in a body; `_typeName` of each body type; the nominal type descriptor in Swift's type metadata, to tell the app's types from Apple's) | internal | `ddp source` on SwiftUI: which app view wrote the element | the element's view is not known | iOS 27.0 simulator (probe app and sample, 2026-11-03) |

## Mac host (iOS apps without the library, `--device`)

ddp itself reaches these, from the Mac, for a booted simulator: nothing runs in the simulator and there is no XCTest. Each request waits for the simulator's answer; no answer fails the command with the hook's name, never a partial answer. `ddp doctor <sim UDID>` asks each once.

| Hook | Kind | What depends on it | When it fails | Checked on |
| --- | --- | --- | --- | --- |
| `simulator.hid` (CoreSimulator `SimServiceContext`, `-[SimDevice lookup:error:]`, libxpc `xpc_endpoint_create_mach_port_4sim` and `xpc_connection_enable_sim2host_4sim`, `dtuhidd`'s `IndigoDigitizerEvent` and `IndigoKeyboardButtonEvent` messages) | private | `tap`, `double-tap`, `long-press`, `swipe`, `drag`, `type`, `press` with `--device` | the command fails; a touch is only reported once `dtuhidd` answered after it | iOS 26.5 and 27.0 simulators, Xcode 27.2 |
| `simulator.accessibility` (`AccessibilityPlatformTranslation`'s `AXPTranslatorRequest`, `AXPTranslatorResponse`, `AXPTranslationObject`, archived to `com.apple.CoreSimulator.accessibility`; the flat tree, client type 0, and for a container it leaves empty, such as SwiftUI's navigation and tab bars on iOS 26 and later, that container's children from the full tree, client type 2; for `tree`, the full tree's named containers the flat tree leaves out, at most 1500 nodes; each element's window, attribute 12; the visible point of the element a touch is for, attribute 112; a press, request type 7 with action type 5, answered yes or no; `--action`, the same request with action type 3 for increment, 1 for decrement, and 4 for one of the app's own, whose list is attribute 13); and the simulator's `ApplicationAccessibilityEnabled` preference, read from `SimDevice.dataPath`, turned back on with `simctl spawn defaults write` and the notifications `com.apple.accessibility.cache.app.ax` and `com.apple.accessibility.cache.ax` when an XCTest run left it off | private | `tree --device`, places given by label or id, where a touch on one lands, `activate` on iOS, `doctor`: whether the app is the one in front | the command fails; a tree is never shown with elements missing; an answer without a visible point leaves the touch at the element's middle; a press or another action with no yes or no fails, never reported as done; an own action without a name fails too; an answer without attribute 13 is an element with none | iOS 26.5 and 27.0 simulators, Xcode 27.2; `--action` on iOS 27.0, Xcode 27.3 |
| `simulator.launchdOverrides` (launchd_sim's disable overrides in `/private/var/tmp/com.apple.CoreSimulator.SimDevice.<UDID>/disabled.plist`, a flat plist dict of label to `<true/>`; written for a shut-down clone before its first boot, read back with `simctl spawn launchctl print-disabled system`; the way and the service table come from simslim) | private | `up --platform ios` slim in one boot; `doctor`: the file agrees with launchd | `up` says so on stderr with the hook's name, turns the missing services off with `launchctl disable` and boots once more; the line counts only what launchd then holds off | iOS 27.0 simulator (2026-12-10: 173 of 173 held off from the first boot, 2528 to 601 MB phys_footprint) |
| `simulator.tcc` (the simulator's privacy store, `data/Library/TCC/TCC.db` under the device's folder: table `access`, service `kTCCServicePasteboard`, `auth_value` 2 Allow, 0 Deny, 3 Ask; read and written with `sqlite3`) | private | `type --device` of text a US keyboard has no key for (a paste), `permission grant|revoke paste` | the command fails with the hook's name before anything is typed; a write is read back | iOS 26.5 and 27.0 simulators, Xcode 27.2 |

## Android device (apps without the library, `--device`)

| Hook | Kind | What depends on it | When it fails | Checked on |
| --- | --- | --- | --- | --- |
| `miui.adbInput` (MIUI's `persist.security.adbinput` property, "USB debugging (Security settings)", read with `getprop` on a phone whose `ro.miui.ui.version.name` is set) | private | `ddp doctor` on a MIUI phone: whether MIUI lets adb's touches, keys and `pm grant` through | only "0" is reported (off, with the switch to turn on); no answer reads "unknown", never a problem | MIUI on Android 11 (Redmi Note 8) |

## Android

| Hook | Kind | What depends on it | When it fails | Checked on |
| --- | --- | --- | --- | --- |
| `windowManager.roots` (`WindowManagerGlobal`) | hidden | popups, menus and dialogs | only the activity window is read | API 26, 27, 28, 29, 33 and 35 emulators |
| `gradientDrawable.stroke` (`GradientDrawable.mStrokePaint`) | hidden | View borders | no border read | API 29, 33 and 35 emulators |
| `view.touchListener` (`View.mListenerInfo`) | hidden | whether app code decides a touch | every View is unknown | API 26, 27, 28, 29, 33 and 35 emulators |
| `decorView.window` (`DecorView.mWindow`) | hidden | whether the Activity decides a touch; pixels before API 34 | the window's touches are unknown | API 26, 27, 28, 29, 33 and 35 emulators |
| `viewGroup.touchPoint` (`isTransformedTouchPointInView`) | hidden | tap, check tappable on Views | every View is unknown | API 26, 27, 28, 29, 33 and 35 emulators |
| `viewGroup.touchOrder` (`buildTouchDispatchChildList`) | hidden | the order Views are asked | blocked from API 28: drawing order then Z, its documented rule (fallback) | API 26 and 27 emulators (answers), API 28, 29, 33 and 35 (fallback) |
| `view.canReceivePointerEvents` | hidden | which Views can get a touch | blocked: visible or animating, its own definition (fallback) | API 26, 27, 28, 29, 33 and 35 emulators (fallback) |
| `compose.hitTest` (`LayoutNode.hitTest`) | internal | tap, check tappable, touch size on Compose | Compose points are unknown | Compose UI 1.7.6 on API 26, 27, 28, 29, 33 and 35 |
| `compose.zSortedChildren` (`LayoutNode.getZSortedChildren`) | internal | the Compose node walk | no Compose nodes below the root | Compose UI 1.7.6 on API 26, 27, 28, 29, 33 and 35 |
| `compose.interopLayout` (`AndroidViewHolder.getLayoutNode`) | internal | an AndroidView inside Compose | its View is not reached | Compose UI 1.7.6 on API 26, 27, 28, 29, 33 and 35 |
| `compose.textColor` (BasicText's color producer) | internal | whether a text's color is known | the text is left out of pixel checks | Compose UI 1.7.6 on API 26, 27, 28, 29, 33 and 35 |
| `compose.drawCache` (`CacheDrawScope()`, `setCacheParams`, `DrawResult.getBlock`) | internal | what a `drawWithCache` lambda draws | its draws are not read; a cache that needs a graphics layer fails it too | Compose UI 1.7.6 on API 26, 27, 28 and 35 |
| `compose.inspectionTables` (the `inspection_slot_table_set` view tag) | internal | `ddp source` | the element gets no source information | Compose UI 1.7.6 on API 26, 27, 28 and 35 |
| `compose.sourceInformation` (ui-tooling-data `CompositionData.asTree`, the app's own copy) | internal | `ddp source` | the element gets no source information; a missing library says to add `ui-tooling-data` | Compose UI 1.7.6 on API 26, 27, 28 and 35 |
| `compose.tracer` (`ComposerKt.compositionTracer`) | internal | `ddp recompositions`: the app's own tracer (Perfetto's runtime-tracing) is kept, gets every call, and is put back | an app tracer is replaced for the window and the field is reset to none | Compose runtime 1.7.6 on API 26, 27, 28 and 35 |
| `compose.wrappedComposition` (`WrappedComposition.getOriginal`) | internal | `ddp recompositions`: which state invalidated a composable | runs are still counted; causes are not given | Compose UI 1.7.6 on API 26, 27, 28 and 35 |
| `compose.compositionObserver` (`CompositionObserver`, `RecomposeScopeObserver`, experimental) | internal | `ddp recompositions`: which state invalidated a composable | runs are still counted; the answer says the causes were not read. Compose runtime 1.9 replaced this API | Compose runtime 1.7.6 on API 26, 27, 28 and 36 (answers) and 1.9.0 (fails, as expected) |

Not hooks: `ddp launch --clock`'s library replaces the realtime clock functions through dyld's documented interposing (`DYLD_INSERT_LIBRARIES`, `__DATA,__interpose`; `man dyld`), not private API; `ddp clock` confirms every change by the time the app reads. `drawHierarchy`, `PixelCopy`, `CADisplayLink`, Choreographer, `UIView.hitTest`, `onInterceptTouchEvent` and Compose `PointerInputModifierNode` are public API.
