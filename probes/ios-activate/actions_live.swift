// What a Mac accessibility client sends a simulator for each action beyond a press (increment, decrement, a custom
// action by name, show menu, scroll a page), and what the app answers. axp_dump.swift does it without a simulator, but
// custom actions need the app's own list. Here the translator's delegate carries every request to a booted simulator
// and prints the ones that are not plain attribute reads. ddp then sends the same requests (cli/src/simulator.rs).
//
//   actions_live UDID    the sample app in front; its "Last action" text says whether the action ran
import AppKit
import Foundation
import ObjectiveC

setvbuf(stdout, nil, _IOLBF, 0)  // a crash mid-run keeps every line printed before it

func stop(_ why: String) -> Never {
    print("FAIL \(why)")
    print("RESULT FAIL")
    exit(1)
}

let readAttribute: UInt = 2
let readAttributes: UInt = 5
let answerSeconds = 10.0

for framework in ["/Library/Developer/PrivateFrameworks/CoreSimulator.framework/CoreSimulator",
                  "/System/Library/PrivateFrameworks/AccessibilityPlatformTranslation.framework/AccessibilityPlatformTranslation"] {
    if dlopen(framework, RTLD_NOW) == nil { stop("dlopen \(framework)") }
}

/// The method's C function, for the calls `perform` cannot make (numbers, blocks, three arguments).
func implementation(_ object: AnyObject, _ name: String) -> (IMP, Selector) {
    let selector = NSSelectorFromString(name)
    guard let method = class_getInstanceMethod(object_getClass(object), selector) else {
        stop("no \(name) on \(type(of: object))")
    }
    return (method_getImplementation(method), selector)
}

func object(_ receiver: NSObject, _ name: String, _ argument: Any? = nil) -> AnyObject? {
    let selector = NSSelectorFromString(name)
    guard receiver.responds(to: selector) else { return nil }
    return receiver.perform(selector, with: argument)?.takeUnretainedValue()
}

/// A method that returns nothing or a BOOL: `perform` would treat that answer as an object.
func callPlain(_ receiver: NSObject, _ name: String) -> Bool {
    guard receiver.responds(to: NSSelectorFromString(name)) else { return false }
    let (function, selector) = implementation(receiver, name)
    typealias Plain = @convention(c) (AnyObject, Selector) -> Void
    unsafeBitCast(function, to: Plain.self)(receiver, selector)
    return true
}

// The simulator, as ddp finds it: CoreSimulator's device set of the selected Xcode.
guard CommandLine.arguments.count == 2, let udid = UUID(uuidString: CommandLine.arguments[1]) else {
    stop("usage: actions_live UDID")
}
let xcodeSelect = Process()
let xcodeSelectOutput = Pipe()
xcodeSelect.executableURL = URL(fileURLWithPath: "/usr/bin/xcode-select")
xcodeSelect.arguments = ["-p"]
xcodeSelect.standardOutput = xcodeSelectOutput
try xcodeSelect.run()
xcodeSelect.waitUntilExit()
let developerDir = String(decoding: xcodeSelectOutput.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
    .trimmingCharacters(in: .whitespacesAndNewlines)
guard let contextClass = objc_getClass("SimServiceContext") as? NSObject.Type,
      let context = contextClass.perform(NSSelectorFromString("sharedServiceContextForDeveloperDir:error:"),
                                         with: developerDir, with: nil)?.takeUnretainedValue() as? NSObject,
      let deviceSet = object(context, "defaultDeviceSetWithError:") as? NSObject,
      let devices = object(deviceSet, "devicesByUDID") as? NSDictionary,
      let device = devices[udid] as? NSObject else {
    stop("no simulator \(CommandLine.arguments[1]) from CoreSimulator")
}
/// A class cannot close over what a top-level guard binds, only over a global.
let simulator: NSObject = device

var isPrinting = false
var isPrintingReads = false  // the attribute reads too: where a list comes from
var printed = 0

func describe(_ request: NSObject, _ response: NSObject?) {
    let kind = request.value(forKey: "requestType") as? UInt ?? 0
    guard isPrintingReads || (isPrinting && kind != readAttribute && kind != readAttributes) else { return }
    printed += 1
    let fields = ["requestType", "actionType", "attributeType", "clientType", "parameters"]
        .map { "\($0)=\(request.value(forKey: $0).map { String(describing: $0) } ?? "nil")" }
    let result = response?.value(forKey: "resultData").map { String(describing: $0) } ?? "nil"
    let error = response?.value(forKey: "error").map { String(describing: $0) } ?? "no response"
    print("  REQUEST \(fields.joined(separator: " ")) -> error=\(error) result=\(result.prefix(1500))")
}

typealias Answer = @convention(block) (AnyObject?) -> Void
typealias SendRequest = @convention(c) (AnyObject, Selector, AnyObject, DispatchQueue, @escaping Answer) -> Void
let (sendFunction, sendSelector) = implementation(device, "sendAccessibilityRequestAsync:completionQueue:completionHandler:")
let sendRequest = unsafeBitCast(sendFunction, to: SendRequest.self)
let answerQueue = DispatchQueue(label: "ddp.actions-live")

final class Bridge: NSObject {
    @objc func accessibilityTranslationDelegateBridgeCallbackWithToken(_ token: NSString) -> AnyObject {
        let callback: @convention(block) (AnyObject) -> AnyObject? = { request in
            let answered = DispatchSemaphore(value: 0)
            var response: NSObject?
            sendRequest(simulator, sendSelector, request, answerQueue) { answer in
                response = answer as? NSObject
                answered.signal()
            }
            if answered.wait(timeout: .now() + answerSeconds) == .timedOut {
                stop("the simulator did not answer within \(answerSeconds) s: \(request)")
            }
            describe(request as! NSObject, response)
            return response
        }
        // A Swift closure returned as Any would be boxed, not handed over as a block.
        return unsafeBitCast(callback, to: AnyObject.self)
    }
    @objc func accessibilityTranslationConvertPlatformFrameToSystem(_ frame: NSRect, withToken token: NSString) -> NSRect { frame }
    @objc func accessibilityTranslationRootParent(withToken token: NSString) -> AnyObject? { nil }
}

let token = "ddp-probe" as NSString
let bridge = Bridge()
guard let translatorClass = objc_getClass("AXPTranslator") as? NSObject.Type,
      let translator = translatorClass.perform(NSSelectorFromString("sharedInstance"))?.takeUnretainedValue() as? NSObject else {
    stop("no AXPTranslator")
}
translator.setValue(bridge, forKey: "bridgeTokenDelegate")
translator.setValue(true, forKey: "supportsDelegateTokens")
translator.setValue(true, forKey: "accessibilityEnabled")

func elementsOnScreen() -> [NSObject] {
    typealias FrontApp = @convention(c) (AnyObject, Selector, UInt32, NSString) -> Unmanaged<AnyObject>?
    let (function, selector) = implementation(translator, "frontmostApplicationWithDisplayId:bridgeDelegateToken:")
    guard let app = unsafeBitCast(function, to: FrontApp.self)(translator, selector, 0, token)?.takeUnretainedValue() as? NSObject else {
        stop("no app in front")
    }
    app.setValue(token, forKey: "bridgeDelegateToken")
    guard let root = object(translator, "macPlatformElementFromTranslation:", app) as? NSObject else {
        stop("no Mac element for the app in front")
    }
    var found: [NSObject] = []
    var waiting = [root]
    while let element = waiting.popLast(), found.count < 500 {
        (element.value(forKey: "translation") as? NSObject)?.setValue(token, forKey: "bridgeDelegateToken")
        found.append(element)
        waiting += (object(element, "accessibilityChildren") as? [NSObject] ?? []).reversed()
    }
    return found
}

func label(_ element: NSObject) -> String { object(element, "accessibilityLabel") as? String ?? "" }

func named(_ name: String) -> NSObject {
    let elements = elementsOnScreen()
    guard let element = elements.first(where: { label($0) == name }) else {
        stop("no element '\(name)'; on screen: \(elements.map(label).filter { !$0.isEmpty })")
    }
    return element
}

func lastAction() -> String { elementsOnScreen().map(label).first { $0.hasPrefix("Last action: ") } ?? "no Last action text" }

var failures: [String] = []

/// Runs one action with the printer on. `expected`: the "Last action" text it must leave; nil when the sample has no
/// text for it, and then only the request is wanted.
func attempt(_ name: String, expected: String?, _ action: () -> Bool) {
    print("ACTION \(name)")
    let before = printed
    isPrinting = true
    let isKnown = action()
    RunLoop.current.run(until: Date().addingTimeInterval(1))  // the request may go out, and SwiftUI draw, a turn later
    isPrinting = false
    let after = lastAction()
    let isDone = isKnown && printed > before && (expected == nil || after == expected)
    print("\(isDone ? "PASS" : "FAIL") \(name): expected \(expected ?? "a request"); got \(printed - before) request(s), \(after)"
        + (isKnown ? "" : ", no such method"))
    if !isDone { failures.append(name) }
}

/// The custom action the way AppKit runs it: its handler, or its target and selector.
func runCustomAction(_ name: String, of element: NSObject) -> Bool {
    isPrintingReads = true
    let actions = object(element, "accessibilityCustomActions") as? [NSAccessibilityCustomAction] ?? []
    isPrintingReads = false
    print("  custom actions: \(actions.map(\.name))")
    guard let action = actions.first(where: { $0.name == name }) else { return false }
    if let handler = action.handler { return handler() }
    guard let target = action.target as? NSObject, let selector = action.selector else { return false }
    _ = target.perform(selector, with: action)
    return true
}

for name in ["Row with actions", "Volume", "Row with context menu", "Only a11y"] {
    print("ACTION NAMES \(name): \(object(named(name), "accessibilityActionNames").map { String(describing: $0) } ?? "nil")")
}
attempt("custom Rename", expected: "Last action: rename") { runCustomAction("Rename", of: named("Row with actions")) }
attempt("custom Delete", expected: "Last action: delete") { runCustomAction("Delete", of: named("Row with actions")) }
attempt("increment", expected: "Last action: volume 6") { callPlain(named("Volume"), "performIncrementAction") }
attempt("decrement", expected: "Last action: volume 5") { callPlain(named("Volume"), "performDecrementAction") }
attempt("scroll down a page", expected: nil) { callPlain(named("Row with actions"), "performScrollDownByPageAction") }
attempt("scroll up a page", expected: nil) { callPlain(named("Row with actions"), "performScrollUpByPageAction") }
attempt("escape", expected: nil) { callPlain(named("Row with actions"), "performEscapeAction") }
// What an element without the action answers.
attempt("increment on a row", expected: nil) { callPlain(named("Row with actions"), "performIncrementAction") }
print("custom actions of a plain row: \(runCustomAction("Nope", of: named("Volume")))")
// Last: the menu it opens covers the rows.
attempt("show menu", expected: nil) { callPlain(named("Row with context menu"), "accessibilityPerformShowMenu") }
print("RESULT " + (failures.isEmpty ? "PASS" : "FAIL " + failures.joined(separator: ", ")))
exit(failures.isEmpty ? 0 : 1)
