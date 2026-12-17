#if DEBUG && canImport(UIKit)
import Foundation

/// The last requests the app's Debug network decorator reported, already redacted, for `ddp net`.
final class NetworkLog {
    static let shared = NetworkLog()

    private static let kept = 200
    private let lock = NSLock()
    private var entries: [[String: Any]] = []
    private var nextNumber = 1
    private var watchers: [UUID: ([String: Any]) -> Bool] = [:]
    private var redactor = Redactor(values: [])

    func redact(values: [String]) {
        lock.lock()
        redactor = Redactor(values: values)
        lock.unlock()
    }

    var currentRedactor: Redactor {
        lock.lock()
        defer { lock.unlock() }
        return redactor
    }

    func add(request: URLRequest, response: URLResponse?, body: Data?, error: Error?,
             startedAt: Date, finishedAt: Date, extra: [String: Any] = [:]) {
        let redactor = currentRedactor
        lock.lock()
        let id = "n\(nextNumber)"
        nextNumber += 1
        lock.unlock()

        let http = response as? HTTPURLResponse
        var entry: [String: Any] = [
            "type": "request", "id": id, "method": request.httpMethod ?? "GET",
            "url": request.url.map(redactor.url) ?? "",
            "startedAt": (startedAt.timeIntervalSince1970 * 1000).rounded(),
            "ms": ((finishedAt.timeIntervalSince(startedAt)) * 1000).rounded(),
            "requestHeaders": redactor.headers(request.allHTTPHeaderFields ?? [:]),
            "requestBytes": request.httpBody?.count ?? 0,
            "responseBytes": body?.count ?? 0,
        ]
        if let requestBody = redactor.body(request.httpBody) { entry["requestBody"] = requestBody }
        if let http {
            entry["status"] = http.statusCode
            let headers = http.allHeaderFields.reduce(into: [String: String]()) { $0["\($1.key)"] = "\($1.value)" }
            entry["responseHeaders"] = redactor.headers(headers)
        }
        if let responseBody = redactor.body(body) { entry["responseBody"] = responseBody }
        if let error { entry["error"] = redactor.text(error.localizedDescription) }
        entry.merge(extra) { current, _ in current }

        lock.lock()
        entries.append(entry)
        if entries.count > Self.kept { entries.removeFirst(entries.count - Self.kept) }
        let current = watchers
        lock.unlock()
        let summary = Self.summary(entry)
        current.filter { !$0.value(summary) }.forEach { stopWatching($0.key) }
    }

    func summaries() -> [[String: Any]] {
        lock.lock()
        defer { lock.unlock() }
        return entries.map(Self.summary)
    }

    func entry(id: String) -> [String: Any]? {
        lock.lock()
        defer { lock.unlock() }
        return entries.first { $0["id"] as? String == id }
    }

    func watch(_ watcher: @escaping ([String: Any]) -> Bool) -> UUID {
        let key = UUID()
        lock.lock()
        watchers[key] = watcher
        lock.unlock()
        return key
    }

    func stopWatching(_ key: UUID) {
        lock.lock()
        watchers[key] = nil
        lock.unlock()
    }

    private static func summary(_ entry: [String: Any]) -> [String: Any] {
        entry.filter { ["type", "id", "method", "url", "status", "ms", "responseBytes", "error", "startedAt"].contains($0.key) }
    }
}

/// One request's URLSessionTaskMetrics. `logged` makes one per request and hands it to the app's client through a task
/// local, so the metrics belong to that request and no other.
final class Timing: NSObject, URLSessionTaskDelegate {
    @TaskLocal static var current: Timing?

    private let lock = NSLock()
    private var metrics: URLSessionTaskMetrics?

    func urlSession(_ session: URLSession, task: URLSessionTask, didFinishCollecting metrics: URLSessionTaskMetrics) {
        lock.lock()
        self.metrics = metrics
        lock.unlock()
    }

    /// The last network transaction's phases in ms, only the ones the system measured, with its protocol and whether it
    /// reused a connection; `cache` when URLSession answered from its cache without the network. Empty when the client
    /// did not take the delegate.
    var fields: [String: Any] {
        lock.lock()
        defer { lock.unlock() }
        let transactions = metrics?.transactionMetrics ?? []
        // A cached response revalidated with a 304 has a network transaction and a cache one; the phases are the first's.
        let network = transactions.last { $0.resourceFetchType == .networkLoad }
        guard let transaction = network ?? transactions.last else { return [:] }
        func milliseconds(_ start: Date?, _ end: Date?) -> Double? {
            guard let start, let end else { return nil }
            return (end.timeIntervalSince(start) * 1000).rounded()
        }
        // Apple's connect end includes the TLS handshake, so plain connect stops where TLS starts.
        let phases: [(String, Double?)] = [
            ("dns", milliseconds(transaction.domainLookupStartDate, transaction.domainLookupEndDate)),
            ("connect", milliseconds(transaction.connectStartDate, transaction.secureConnectionStartDate ?? transaction.connectEndDate)),
            ("tls", milliseconds(transaction.secureConnectionStartDate, transaction.secureConnectionEndDate)),
            ("wait", milliseconds(transaction.requestEndDate, transaction.responseStartDate)),
            ("download", milliseconds(transaction.responseStartDate, transaction.responseEndDate)),
        ]
        var fields: [String: Any] = [
            "timing": Dictionary(uniqueKeysWithValues: phases.compactMap { name, value in value.map { (name, $0) } }),
            "reused": transaction.isReusedConnection,
        ]
        if let name = transaction.networkProtocolName { fields["protocol"] = name }
        if network == nil && transaction.resourceFetchType == .localCache { fields["cache"] = true }
        return fields
    }
}

/// Removes secrets before a request is kept: header and query names and JSON keys that look secret,
/// plus literal values the app registers (its dev secret). Bodies are cut at 16 KB.
/// `net.send`: a request sent through `AgentDDP.send` with the last client the app passed there, so it is logged and
/// can be paused like the app's own. Headers the app adds before calling `AgentDDP.send` are not in it. Before the app
/// sends a request, URLSession.shared.
// ponytail: the last client wins. Name clients when an app has several that matter.
final class AppClient {
    static let shared = AppClient()

    typealias Send = (URLRequest) async throws -> (Data, URLResponse)

    private let lock = NSLock()
    private var latest: Send?

    func remember(_ send: @escaping Send) {
        lock.lock()
        latest = send
        lock.unlock()
    }

    func send(_ params: [String: Any]) async throws -> [String: Any] {
        guard let url = (params["url"] as? String).flatMap(URL.init(string:)) else { throw Control.Failure(description: "net.send needs a url") }
        var request = URLRequest(url: url)
        request.httpMethod = params["method"] as? String ?? "GET"
        request.allHTTPHeaderFields = params["headers"] as? [String: String]
        request.httpBody = (params["body"] as? String).map { Data($0.utf8) }
        let (body, response) = try await AgentDDP.logged(request, using: client())
        let http = response as? HTTPURLResponse
        let redactor = NetworkLog.shared.currentRedactor
        return ["status": http?.statusCode ?? 0, "headers": redactor.headers(http?.allHeaderFields as? [String: String] ?? [:]),
                "body": redactor.body(body) ?? ""]
    }

    private func client() -> Send {
        lock.lock()
        defer { lock.unlock() }
        return latest ?? { try await URLSession.shared.data(for: $0) }
    }
}

struct Redactor {
    static let mask = "[redacted]"
    private static let secretName = try! NSRegularExpression(
        pattern: "secret|token|key|password|attest|authorization|cookie", options: .caseInsensitive)
    private static let bodyLimit = 16 * 1024

    let values: [String]

    static func isSecret(_ name: String) -> Bool {
        secretName.firstMatch(in: name, range: NSRange(name.startIndex..., in: name)) != nil
    }

    /// The values the app registered, as they are and as JSON may write them (some escape each `/`).
    private var forms: [String] {
        values.filter { !$0.isEmpty }.flatMap { value -> [String] in
            let escaped = value.replacingOccurrences(of: "\\", with: "\\\\").replacingOccurrences(of: "\"", with: "\\\"")
            return [value, escaped].flatMap { [$0, $0.replacingOccurrences(of: "/", with: "\\/")] }
        }
    }

    func text(_ text: String) -> String {
        forms.reduce(text) { $0.replacingOccurrences(of: $1, with: Self.mask) }
    }

    /// Text cut at the limit, without the start of a registered value the cut went through. Up to 3 characters of one
    /// are as likely the start of any other word.
    private func withoutCutValue(_ text: String) -> String {
        forms.reduce(text) { result, form in
            let cutAt = stride(from: form.count - 1, to: 3, by: -1).first { result.hasSuffix(form.prefix($0)) }
            return cutAt.map { String(result.dropLast($0)) + Self.mask } ?? result
        }
    }

    func headers(_ headers: [String: String]) -> [String: String] {
        headers.reduce(into: [:]) { $0[$1.key] = Self.isSecret($1.key) ? Self.mask : text($1.value) }
    }

    func url(_ url: URL) -> String {
        guard var components = URLComponents(url: url, resolvingAgainstBaseURL: false) else { return text(url.absoluteString) }
        components.queryItems = components.queryItems?.map {
            URLQueryItem(name: $0.name, value: Self.isSecret($0.name) ? Self.mask : $0.value)
        }
        return text(components.string ?? url.absoluteString)
    }

    func body(_ data: Data?) -> String? {
        guard let data, !data.isEmpty else { return nil }
        if let cleaned = redactedJSON(data) { return cut(cleaned) }
        guard let string = String(data: data, encoding: .utf8) else { return "<\(data.count) bytes, not text>" }
        let whole = NSRange(string.startIndex..., in: string)
        guard let prefix = Self.beforeJSON.firstMatch(in: string, range: whole), let found = Range(prefix.range, in: string) else {
            return cut(text(string))
        }
        let json = String(string[found.upperBound...])
        if let cleaned = redactedJSON(Data(json.utf8)) { return cut(cleaned) }
        // Not quite JSON, and its secrets are still not to be shown. By name first: a registered value can be part of a
        // name. Only as much as is shown is read through.
        guard json.utf8.count > Self.bodyLimit else { return text(Self.redactJSONText(json)) }
        var start = String(decoding: json.utf8.prefix(Self.bodyLimit), as: UTF8.self)
        while start.last == "\u{FFFD}" { start.removeLast() }
        return text(Self.redactJSONText(withoutCutValue(start))) + Self.cutNote
    }

    private func redactedJSON(_ data: Data) -> String? {
        guard let json = try? JSONSerialization.jsonObject(with: data, options: .fragmentsAllowed),
              let cleaned = try? JSONSerialization.data(withJSONObject: redactJSON(json),
                                                        options: [.sortedKeys, .fragmentsAllowed, .withoutEscapingSlashes])
        else { return nil }
        return text(String(decoding: cleaned, as: UTF8.self))
    }

    private static let unreadable = "[redacted from here: not valid JSON]"
    private static let cutNote = "... [cut at 16 KB]"
    /// What servers put before JSON: a byte order mark, or a prefix that keeps a script tag from running it.
    private static let beforeJSON = try! NSRegularExpression(
        pattern: #"^[\uFEFF\s]*(?:\)\]\}',?|while\s*\(1\);|for\s*\(;;\);)?\s*(?=[{\[])"#)
    /// What JSON has outside its strings. A literal cut by the end of the text counts.
    private static let literals = try! NSRegularExpression(
        pattern: #"[{}\[\],:\s]+|-?[0-9][0-9.eE+-]*(?![\w'"])|(?:true|false|null)(?![\w'"])|(?:-|t|tr|tru|f|fa|fal|fals|n|nu|nul)$"#)
    private static let quote = UInt16(UInt8(ascii: "\""))
    private static let backslash = UInt16(UInt8(ascii: "\\"))

    /// JSON text that does not parse, with the value after each secret name masked, up to where the text ends. Where it
    /// stops being JSON (a quote too many, a name without quotes) nothing says any more what is a name and what a value,
    /// so the rest is masked whole. The Android library does the same (Network.kt).
    private static func redactJSONText(_ json: String) -> String {
        let text = Array(json.utf16)
        func slice(_ from: Int, _ to: Int) -> String { String(decoding: text[from..<to], as: UTF16.self) }
        func afterSpace(_ from: Int) -> Int { text[from...].firstIndex { !isSpace($0) } ?? text.count }
        func endsWell(_ from: Int) -> Bool {
            let next = afterSpace(from)
            return next == text.count || ":,}]".utf16.contains(text[next])
        }
        var result = ""
        var at = 0
        while at < text.count {
            guard text[at] == quote else {
                let literal = literals.rangeOfFirstMatch(in: json, options: .anchored, range: NSRange(location: at, length: text.count - at))
                guard literal.location != NSNotFound else { return result + unreadable }
                result += slice(at, at + literal.length)
                at += literal.length
                continue
            }
            let nameEnd = endOfString(text, at)
            let colon = afterSpace(nameEnd)
            let raw = slice(at, nameEnd)
            let name = (try? JSONSerialization.jsonObject(with: Data(raw.utf8), options: .fragmentsAllowed)) as? String ?? raw
            if colon < text.count, text[colon] == UInt16(UInt8(ascii: ":")), isSecret(name) {
                result += slice(at, colon + 1) + "\"\(mask)\""
                at = endOfValue(text, afterSpace(colon + 1))
            } else {
                // A string that the next character does not end as JSON would: its quote was inside a value.
                guard endsWell(nameEnd) else { return result + unreadable }
                result += raw
                at = nameEnd
            }
            guard endsWell(at) else { return result + unreadable }
        }
        return result
    }

    private static func isSpace(_ unit: UInt16) -> Bool { unit == 32 || (9...13).contains(unit) }

    /// After the closing quote of the string that opens at `from`, or the end of the text.
    private static func endOfString(_ text: [UInt16], _ from: Int) -> Int {
        var at = from + 1
        while at < text.count, text[at] != quote { at += text[at] == backslash ? 2 : 1 }
        return min(at + 1, text.count)
    }

    private static func endOfValue(_ text: [UInt16], _ from: Int) -> Int {
        var depth = 0
        var at = from
        while at < text.count {
            switch text[at] {
            case quote:
                at = endOfString(text, at)
                if depth == 0 { return at }
                continue
            case UInt16(UInt8(ascii: "{")), UInt16(UInt8(ascii: "[")):
                depth += 1
            case UInt16(UInt8(ascii: "}")), UInt16(UInt8(ascii: "]")):
                if depth == 0 { return at }
                depth -= 1
                if depth == 0 { return at + 1 }
            case UInt16(UInt8(ascii: ",")) where depth == 0:
                return at
            default:
                break
            }
            at += 1
        }
        return text.count
    }

    private func redactJSON(_ value: Any) -> Any {
        if let object = value as? [String: Any] {
            return object.reduce(into: [String: Any]()) { $0[$1.key] = Self.isSecret($1.key) ? Self.mask : redactJSON($1.value) }
        }
        if let array = value as? [Any] { return array.map(redactJSON) }
        if let string = value as? String { return text(string) }
        return value
    }

    private func cut(_ text: String) -> String {
        text.utf8.count <= Self.bodyLimit ? text
            : String(decoding: text.utf8.prefix(Self.bodyLimit), as: UTF8.self) + Self.cutNote
    }
}
#endif
