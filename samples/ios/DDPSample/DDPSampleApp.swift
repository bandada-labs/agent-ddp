import AVFoundation
import AVKit
import AgentDDP
import MediaPlayer
import OSLog
import Security
import SQLite3
import SwiftUI
import UserNotifications

@main
struct DDPSampleApp: App {
    // Launch arguments for measuring History's cost: `-spinner` opens the spinner screen, `-noDDP` runs without ddp.
    private let showsSpinner = CommandLine.arguments.contains("-spinner")
    // `-media` opens a screen with a playing video, for `ddp media`.
    private let showsMedia = CommandLine.arguments.contains("-media")
    // `-list` opens a long list, for `ddp perf` while it scrolls.
    private let showsList = CommandLine.arguments.contains("-list")
    private let showsToggles = CommandLine.arguments.contains("-toggles")

    init() {
        guard !CommandLine.arguments.contains("-noDDP") else { return }
        AgentDDP.start()
        AgentDDP.redact(values: [SampleNetwork.devSecret])
        // For `ddp push`: provisional permission is granted without a dialog that would cover the screen.
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .provisional]) { _, _ in }
        AgentDDP.command("load") { _ in
            let answer = await SampleNetwork.load()
            let loads = await MainActor.run { SampleState.loads += 1; return SampleState.loads }
            AgentDDP.event("loaded", ["loads": loads, "answer": answer])
            return answer
        }
        // For `ddp audits`: two widths that cannot both hold. UIKit logs the conflict on iOS 27 only when the app runs
        // with -_UIConstraintBasedLayoutLogUnsatisfiable YES; the answer is the width the engine kept.
        AgentDDP.command("warn") { _ in
            await MainActor.run { () -> String in
                guard let window = UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene }).flatMap(\.windows).first else { return "no window" }
                let view = UIView()
                view.translatesAutoresizingMaskIntoConstraints = false
                window.addSubview(view)
                NSLayoutConstraint.activate([
                    view.leadingAnchor.constraint(equalTo: window.leadingAnchor),
                    view.topAnchor.constraint(equalTo: window.topAnchor),
                    view.heightAnchor.constraint(equalToConstant: 10),
                    view.widthAnchor.constraint(equalToConstant: 10),
                    view.widthAnchor.constraint(equalToConstant: 20),
                ])
                window.layoutIfNeeded()
                defer { view.removeFromSuperview() }
                return "width \(view.frame.width)"
            }
        }
        // For `ddp storage`: a database, a text file and a Keychain item to read.
        AgentDDP.command("seed") { _ in SampleState.seed() }
        // For `ddp perf`: the main thread busy for 200 ms, about 11 refreshes missed at 60 Hz.
        AgentDDP.command("jank") { _ in
            await MainActor.run { Thread.sleep(forTimeInterval: 0.2) }
            return nil
        }
        // For `ddp crash`: a Swift trap on the main thread, like a force unwrap of nil.
        AgentDDP.command("crash") { _ in
            DispatchQueue.main.async { SampleState.crash("the sample crashed on purpose") }
            return nil
        }
        AgentDDP.state("mode", get: { SampleState.mode }, set: { SampleState.mode = $0 as? String ?? SampleState.mode })
        AgentDDP.state("loads", get: { SampleState.loads })
    }

    var body: some Scene {
        WindowGroup {
            if showsSpinner { SpinnerView() } else if showsMedia { PlayerView() } else if showsList { LongListView() } else if showsToggles { TogglesView() } else { ContentView() }
        }
    }
}

/// The sample's own values for `ddp state`: a mode an agent can set, and how many loads ran. Main thread only.
enum SampleState {
    static var mode = "normal"
    static var loads = 0

    static func crash(_ why: String) -> Never { fatalError(why) }

    static func seed() -> String {
        let documents = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        try? "hello from the sample\n".write(to: documents.appendingPathComponent("note.txt"), atomically: true, encoding: .utf8)
        var database: OpaquePointer?
        sqlite3_open(documents.appendingPathComponent("sample.sqlite").path, &database)
        sqlite3_exec(database, "CREATE TABLE IF NOT EXISTS items(name TEXT, token TEXT); DELETE FROM items; " +
                     "INSERT INTO items VALUES ('first', 'abc123'), ('second', 'def456');", nil, nil, nil)
        sqlite3_close(database)
        let item: [String: Any] = [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "dev.agentddp.sample",
                                   kSecAttrAccount as String: "demo-user", kSecValueData as String: Data("not shown".utf8)]
        SecItemDelete(item as CFDictionary)
        let added = SecItemAdd(item as CFDictionary, nil)
        return added == errSecSuccess ? "seeded" : "seeded, but the Keychain said \(added)"
    }
}

/// A still screen with a view that redraws every frame without changing anything ddp reads, like a looping Lottie.
struct SpinnerView: View {
    var body: some View {
        VStack(alignment: .leading) {
            RedrawEveryFrame().frame(width: 40, height: 40)
            // For `ddp animations`: UIKit spins it with a Core Animation animation.
            ProgressView()
            ForEach(0..<30, id: \.self) { Text("Row \($0)").accessibilityIdentifier("row\($0)") }
        }
        .padding(24)
    }
}

/// For `ddp toggle`: a SwiftUI Toggle, one whose app keeps it off, and a UIKit switch.
struct TogglesView: View {
    @State private var wifi = false

    var body: some View {
        VStack(alignment: .leading) {
            Toggle("Wi-Fi", isOn: $wifi).accessibilityIdentifier("wifi")
            Toggle("Locked", isOn: .constant(false)).accessibilityIdentifier("locked")
            UIKitSwitch().frame(width: 60, height: 40)
        }
        .padding(24)
    }
}

struct UIKitSwitch: UIViewRepresentable {
    func makeUIView(context: Context) -> UISwitch {
        let control = UISwitch()
        control.accessibilityIdentifier = "airplane"
        return control
    }

    func updateUIView(_ control: UISwitch, context: Context) {}
}

/// A thousand rows to scroll through, for `ddp perf`.
struct LongListView: View {
    var body: some View {
        List(0..<1000, id: \.self) { row in
            VStack(alignment: .leading) {
                Text("Row \(row)").font(.headline)
                Text("Detail for row \(row)").font(.subheadline).foregroundStyle(.secondary)
            }
        }
    }
}

/// SwiftUI's own video player on a 30 s clip, playing, and what it gave the system as now playing: `ddp media` finds
/// the player AVKit draws and the now-playing info.
struct PlayerView: View {
    @State private var player = AVPlayer(url: Bundle.main.url(forResource: "clip", withExtension: "mp4")!)

    var body: some View {
        VideoPlayer(player: player)
            .frame(width: 320, height: 180)
            .onAppear {
                player.play()
                MPNowPlayingInfoCenter.default().nowPlayingInfo = [MPMediaItemPropertyTitle: "Sample clip",
                                                                   MPMediaItemPropertyArtist: "agent-ddp",
                                                                   MPMediaItemPropertyPlaybackDuration: 30.0,
                                                                   MPNowPlayingInfoPropertyElapsedPlaybackTime: 0.0,
                                                                   MPNowPlayingInfoPropertyPlaybackRate: 1.0]
            }
    }
}

struct RedrawEveryFrame: UIViewRepresentable {
    func makeUIView(context: Context) -> RedrawView { RedrawView() }
    func updateUIView(_ view: RedrawView, context: Context) {}
}

final class RedrawView: UIView {
    private var link: CADisplayLink?

    override func didMoveToWindow() {
        link?.invalidate()
        guard window != nil else { return }
        link = CADisplayLink(target: self, selector: #selector(redraw))
        link?.add(to: .main, forMode: .common)
    }

    @objc private func redraw() { setNeedsDisplay() }

    override func draw(_ rect: CGRect) {
        UIColor.systemBlue.setFill()
        UIBezierPath(ovalIn: bounds.insetBy(dx: 4, dy: 4)).fill()
    }
}

struct ContentView: View {
    @State private var isSelected = false
    @State private var name = ""
    @State private var lastAction = "none"
    @State private var volume = 5.0
    @State private var isFlashing = false

    var body: some View {
        VStack(spacing: 24) {
            Button {
                Logger(subsystem: "dev.agentddp.sample", category: "ui").info("animatedButton tapped")
                withAnimation(.easeInOut(duration: 2.0)) { isSelected.toggle() }
                // Planted bug for the v1 proof: a border that exists only while animating.
                withAnimation(.easeInOut(duration: 0.4)) { isFlashing = true }
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) {
                    withAnimation(.easeInOut(duration: 0.4)) { isFlashing = false }
                }
            } label: {
                Text(isSelected ? "Selected" : "Tap me")
                    .font(.headline)
                    .foregroundStyle(isSelected ? .white : .blue)
                    .padding(.horizontal, 32)
                    .padding(.vertical, 14)
                    .background(
                        RoundedRectangle(cornerRadius: 12)
                            .fill(isSelected ? Color.blue : Color.white)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: 12)
                            .stroke(isSelected ? Color.orange : Color.blue, lineWidth: isSelected ? 6 : 2)
                    )
            }
            .accessibilityIdentifier("animatedButton")

            // Harder case: gradient, shadow, custom path. Checks whether these stay readable as layers.
            Capsule()
                .fill(LinearGradient(colors: [.purple, isSelected ? .green : .pink], startPoint: .leading, endPoint: .trailing))
                .frame(width: isSelected ? 220 : 120, height: 30)
                .shadow(color: .black.opacity(0.4), radius: isSelected ? 10 : 2)
                .accessibilityIdentifier("gradientCapsule")

            // Survey cases that may not map to plain CALayers: custom Path, Canvas, drawingGroup.
            HStack(spacing: 20) {
                Triangle()
                    .fill(isSelected ? Color.green : Color.red)
                    .overlay(Triangle().stroke(isSelected ? Color.black : Color.orange, lineWidth: isSelected ? 6 : 2))
                    .frame(width: 60, height: 60)
                    .offset(x: isSelected ? 20 : 0)
                    .accessibilityIdentifier("customPath")

                CanvasDot(progress: isSelected ? 1 : 0)
                    .frame(width: 80, height: 60)
                    .accessibilityIdentifier("canvasDot")

                RoundedRectangle(cornerRadius: 10)
                    .fill(isSelected ? Color.yellow : Color.purple)
                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(Color.cyan, lineWidth: isSelected ? 6 : 2))
                    .frame(width: isSelected ? 80 : 50, height: 50)
                    .drawingGroup()
                    .accessibilityIdentifier("drawingGroupBox")
            }
            .frame(height: 70)

            HStack(spacing: 40) {
                Text("Flash")
                    .padding(10)
                    .overlay(RoundedRectangle(cornerRadius: 8).stroke(Color.red, lineWidth: isFlashing ? 4 : 0))
                    .accessibilityIdentifier("flashBox")

                // Planted bug for the v1 proof: a banner drawn on top of a label.
                Text("Covered label")
                    .accessibilityIdentifier("coveredLabel")
                    .overlay(Rectangle().fill(Color.gray).frame(width: 140, height: 30))

                // Planted bug for `ddp check jank`: work on the main thread that misses about 15 refreshes.
                Button("Busy") {
                    Thread.sleep(forTimeInterval: 0.25)
                    lastAction = "busy"
                }
                .accessibilityIdentifier("busyButton")
            }

            HStack(spacing: 24) {
                // Too small to tap comfortably (24 pt, Apple asks for 44), and too close to its neighbor: SwiftUI's
                // touch radius cannot make up for it on that side.
                HStack(spacing: 2) {
                    Button { lastAction = "small" } label: { Color.gray.opacity(0.3).frame(width: 24, height: 24) }
                        .accessibilityIdentifier("smallTarget")
                        .accessibilityLabel("Small")
                    Button { lastAction = "next" } label: { Color.gray.opacity(0.3).frame(width: 24, height: 24) }
                        .accessibilityIdentifier("smallNext")
                        .accessibilityLabel("Next")
                }
                Text("Faint text")
                    .foregroundStyle(Color(white: 0.8))
                    .accessibilityIdentifier("faintText")
                // Must stay quiet: its touch area is 12 pt wider than its frame on every side, so a touch just
                // outside the frame still reaches it. ddp must not call it covered or small.
                Button("Wide") { lastAction = "wide" }
                    .contentShape(Rectangle().inset(by: -12))
                    .accessibilityIdentifier("wideHit")
            }

            // An app timeline on ddp's clock: `ddp time pause/step/seek` freeze, step and rewind it.
            TimelineView(.animation) { _ in
                let phase = AgentDDP.elapsedTime().truncatingRemainder(dividingBy: 2) / 2
                Rectangle().fill(Color.orange).frame(width: 20 + 100 * phase, height: 8)
                    .frame(width: 120, alignment: .leading)
                    .accessibilityElement().accessibilityIdentifier("clockBar")
            }

            // Buttons that show but cannot be tapped, for `ddp check tappable` and `ddp tap`.
            HStack(spacing: 12) {
                Button("Off") { lastAction = "off" }
                    .disabled(true)
                    .accessibilityIdentifier("trapDisabled")
                ZStack {
                    Button("Under") { lastAction = "under" }
                        .accessibilityIdentifier("trapCovered")
                    // A clear view that takes the touch and draws nothing.
                    Color.clear.contentShape(Rectangle()).onTapGesture {}
                }
                .frame(width: 70, height: 44)
                HStack {
                    Button("Ignored") { lastAction = "ignored" }
                        .accessibilityIdentifier("trapIgnored")
                }
                .allowsHitTesting(false)
                OutsideButton { lastAction = "outside" }
                    .frame(width: 20, height: 44)
            }
            .padding(.trailing, 60)

            // Controls a parent takes the touch from while it travels down to them.
            HStack(spacing: 12) {
                HStack {
                    Button("High") { lastAction = "high" }
                        .accessibilityIdentifier("trapHighPriority")
                }
                .padding(6)
                .highPriorityGesture(TapGesture())
                TapAwayRow(
                    row: { lastAction = "row" },
                    button: { lastAction = "uikit button" },
                    swiftUI: AnyView(Button("SwiftUI") { lastAction = "hosted" }.accessibilityIdentifier("tapAwaySwiftUI"))
                )
                .frame(width: 240, height: 44)
            }

            List {
                Text("Row with context menu")
                    .accessibilityIdentifier("menuRow")
                    .contextMenu {
                        Button("Rename") { lastAction = "rename" }
                        Button("Delete", role: .destructive) { lastAction = "delete" }
                    }
                // Reachable only through accessibility: VoiceOver can activate it, and nothing in it takes a touch.
                Text("Only a11y")
                    .accessibilityIdentifier("trapAccessibilityOnly")
                    .accessibilityAddTraits(.isButton)
                    .accessibilityAction { lastAction = "accessibility" }
                // Actions only a screen reader offers: the app's own two, by label (`ddp activate --action Rename`).
                Text("Row with actions")
                    .accessibilityIdentifier("actionsRow")
                    .accessibilityAction(named: "Rename") { lastAction = "rename" }
                    .accessibilityAction(named: "Delete") { lastAction = "delete" }
                // A slider VoiceOver moves a step at a time (`ddp activate Volume --action increment`).
                Slider(value: $volume, in: 0...10, step: 1) { Text("Volume") }
                    .accessibilityIdentifier("volume")
                    .onChange(of: volume) { lastAction = "volume \(Int(volume))" }
                Text("Last action: \(lastAction)")
                // For `Input` typing: Enter submits and shows the text as the last action.
                TextField("Name", text: $name)
                    .accessibilityIdentifier("nameField")
                    .onSubmit { lastAction = "submit \(name)" }
                Button("Load") { Task { lastAction = await SampleNetwork.load() } }
                    .accessibilityIdentifier("netButton")
            }
        }
        .padding(.top, 60)
        // A deep link (ddpsample://...) shows up as the last action, for `ddp open`.
        .onOpenURL { lastAction = "link \($0.absoluteString)" }
    }
}

/// A UIKit button placed outside its parent's bounds: it draws (the parent does not clip) but no touch reaches it.
struct OutsideButton: UIViewRepresentable {
    let action: () -> Void

    func makeUIView(context: Context) -> UIView {
        let parent = UIView()
        let button = UIButton(type: .system, primaryAction: UIAction { _ in action() })
        button.setTitle("Outside", for: .normal)
        button.accessibilityIdentifier = "trapOutside"
        button.frame = CGRect(x: 30, y: 0, width: 70, height: 44)
        parent.addSubview(button)
        return parent
    }

    func updateUIView(_ view: UIView, context: Context) {}
}

/// "Tap anywhere to close the keyboard": a tap recognizer on the parent. It takes the tap from a table row (the row is
/// never selected) but not from a UIButton, which UIKit lets win.
struct TapAwayRow: UIViewRepresentable {
    let row: () -> Void
    let button: () -> Void
    let swiftUI: AnyView

    func makeCoordinator() -> Coordinator { Coordinator(row: row, hosted: UIHostingController(rootView: swiftUI)) }

    func makeUIView(context: Context) -> UIView {
        let parent = UIView()
        parent.addGestureRecognizer(UITapGestureRecognizer(target: parent, action: #selector(UIView.endEditing(_:))))
        let table = UITableView(frame: CGRect(x: 0, y: 0, width: 80, height: 44))
        table.dataSource = context.coordinator
        table.delegate = context.coordinator
        table.rowHeight = 44
        table.isScrollEnabled = false
        parent.addSubview(table)
        let uiButton = UIButton(type: .system, primaryAction: UIAction { _ in button() })
        uiButton.setTitle("UIKit", for: .normal)
        uiButton.accessibilityIdentifier = "tapAwayButton"
        uiButton.frame = CGRect(x: 90, y: 0, width: 60, height: 44)
        parent.addSubview(uiButton)
        let hosted = context.coordinator.hosted.view!
        hosted.backgroundColor = .clear
        hosted.frame = CGRect(x: 160, y: 0, width: 80, height: 44)
        parent.addSubview(hosted)
        return parent
    }

    func updateUIView(_ view: UIView, context: Context) {}

    final class Coordinator: NSObject, UITableViewDataSource, UITableViewDelegate {
        let row: () -> Void
        let hosted: UIHostingController<AnyView>
        init(row: @escaping () -> Void, hosted: UIHostingController<AnyView>) {
            self.row = row
            self.hosted = hosted
        }

        func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { 1 }

        func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
            let cell = UITableViewCell()
            cell.textLabel?.text = "Row"
            cell.isAccessibilityElement = true
            cell.accessibilityLabel = "Row"
            cell.accessibilityTraits = .button
            cell.accessibilityIdentifier = "trapTapAway"
            return cell
        }

        func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) { row() }
    }
}

struct Triangle: Shape {
    func path(in rect: CGRect) -> Path {
        Path { path in
            path.move(to: CGPoint(x: rect.midX, y: rect.minY))
            path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY))
            path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY))
            path.closeSubpath()
        }
    }
}

// Canvas does not interpolate on its own; Animatable feeds it the in-between progress.
struct CanvasDot: View, Animatable {
    var progress: Double
    var animatableData: Double {
        get { progress }
        set { progress = newValue }
    }

    var body: some View {
        Canvas { context, size in
            let diameter = 20 + 20 * progress
            let dotRect = CGRect(x: (size.width - diameter) * progress, y: (size.height - diameter) / 2, width: diameter, height: diameter)
            let dotColor = Color(red: 1 - progress, green: 0, blue: progress)
            context.fill(Path(ellipseIn: dotRect), with: .color(dotColor))
            context.stroke(Path(ellipseIn: dotRect), with: .color(.black), lineWidth: 1 + 3 * progress)
            // For `draw` nodes: a dimmed and a moved brick, a line, a curve, a gradient, and text (not read, `unread`).
            var brick = context
            brick.opacity = 0.5
            brick.fill(Path(CGRect(x: 2, y: 2, width: 20, height: 8)), with: .color(.green))
            brick.translateBy(x: 30, y: 0)
            brick.fill(Path(roundedRect: CGRect(x: 2, y: 2, width: 20, height: 8), cornerRadius: 3), with: .color(.blue))
            var line = Path()
            line.move(to: CGPoint(x: 0, y: 58))
            line.addLine(to: CGPoint(x: 80, y: 50))
            context.stroke(line, with: .color(.orange), lineWidth: 2)
            var curve = Path()
            curve.move(to: CGPoint(x: 60, y: 10))
            curve.addQuadCurve(to: CGPoint(x: 78, y: 20), control: CGPoint(x: 80, y: 0))
            curve.closeSubpath()
            context.fill(curve, with: .color(.pink))
            context.fill(Path(ellipseIn: CGRect(x: 40, y: 40, width: 20, height: 10)),
                         with: .linearGradient(Gradient(colors: [.red, .blue]), startPoint: .zero, endPoint: CGPoint(x: 80, y: 60)))
            context.draw(Text("Hi"), at: CGPoint(x: 10, y: 30))
        }
    }
}

/// The sample's network call. `ddp net` sees it through the Debug decorator below, the way an app
/// wraps its own network port in its Debug composition root.
enum SampleNetwork {
    static let devSecret = "dev-secret-123"
    // A local test server (python3 -m http.server style) on the host; nothing leaves the machine.
    static let session = ObservedSession(session: .shared)

    static func load() async -> String {
        var request = URLRequest(url: URL(string: "http://127.0.0.1:18765/items.json?token=abc&page=1")!)
        request.setValue("Bearer \(devSecret)", forHTTPHeaderField: "Authorization")
        request.setValue("sample", forHTTPHeaderField: "X-Client")
        do {
            let (_, response) = try await session.data(for: request)
            return "loaded \((response as? HTTPURLResponse)?.statusCode ?? 0)"
        } catch {
            return "load failed"
        }
    }
}

/// Debug decorator around URLSession: ddp sees each request and can pause, answer or fail it. Release builds would
/// use the plain session; `AgentDDP.send` only calls the session there anyway.
struct ObservedSession {
    let session: URLSession

    func data(for request: URLRequest) async throws -> (Data, URLResponse) {
        try await AgentDDP.send(request) { try await session.data(for: $0, delegate: AgentDDP.timing) }
    }
}
