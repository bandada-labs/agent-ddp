#if DEBUG
import XCTest
@testable import AgentDDP

/// What `ddp net` may show of a body. UrlConnectionTest.kt checks the same texts on Android.
final class RedactorTests: XCTestCase {
    private func shown(_ body: String, values: [String] = []) -> String {
        Redactor(values: values).body(Data(body.utf8)) ?? ""
    }

    func testJSONThatParsesIsMaskedByName() {
        XCTAssertEqual(shown(#"{"items":3,"token":"s"}"#), #"{"items":3,"token":"[redacted]"}"#)
        XCTAssertEqual(shown(#"{"a":{"password":["s"]},"url":"https://x/y"}"#), #"{"a":{"password":"[redacted]"},"url":"https://x/y"}"#)
        XCTAssertEqual(shown("not json: token"), "not json: token")
    }

    func testJSONThatDoesNotParseIsMaskedInItsText() {
        XCTAssertEqual(shown(#"{"a":[1,-2.5e3,true,null],"b":tr"#), #"{"a":[1,-2.5e3,true,null],"b":tr"#)
        XCTAssertEqual(shown(#"{"token":"s","b":["#), #"{"token":"[redacted]","b":["#)
        XCTAssertEqual(shown(#"{"token":{"a":["s"]},"b":["#), #"{"token":"[redacted]","b":["#)
        XCTAssertEqual(shown("{\"a\":1}\n{\"token\":\"s\"}"), "{\"a\":1}\n{\"token\":\"[redacted]\"}")
        XCTAssertEqual(shown(")]}',\n{\"token\":\"s\"}"), #"{"token":"[redacted]"}"#)
        XCTAssertEqual(shown("\u{FEFF}{\"token\":\"s\","), #"{"token":"[redacted]","#)
    }

    func testWhereItStopsBeingJSONTheRestIsMasked() {
        for broken in [
            #"{"note":"5" tall","token":"SECRET"}"#, #"{"password":"ab"SECRET","x":1"#, #"{"a":1,'token':'SECRET',"b":""#,
            #"{"a":1,token:"SECRET","b":""#, #"{"a":"x\""#, #"{"a":1 SECRET"#, #"{"token":SECRET SECRET,"b":["#, #"{"to\u006ben":"SECRET","#,
        ] {
            XCTAssertFalse(shown(broken).contains("SECRET"), "\(broken) became \(shown(broken))")
        }
    }

    func testARegisteredValueIsMaskedHoweverJSONWritesIt() {
        let values = ["ab/cd==", "a\"quote"]
        XCTAssertEqual(shown(#"{"a":"ab/cd=="}"#, values: values), #"{"a":"[redacted]"}"#)
        XCTAssertEqual(shown(#"{"a":"ab\/cd==","#, values: values), #"{"a":"[redacted]","#)
        XCTAssertEqual(shown(#"{"a":"a\"quote"}"#, values: values), #"{"a":"[redacted]"}"#)
        XCTAssertEqual(shown(#"{"a":"a\"quote","#, values: values), #"{"a":"[redacted]","#)
        // One that is also part of a secret name does not uncover what the name hides.
        XCTAssertEqual(shown(#"{"password":"hunter2","a":1,}"#, values: ["password"]), #"{"[redacted]":"[redacted]","a":1,}"#)
        XCTAssertFalse(shown("{\"a\":1}\n{\"client_secret\":\"S3CR3T\"}", values: ["secret"]).contains("S3CR3T"))
    }

    func testTheCutShowsNoStartOfARegisteredValue() {
        let start = #"{"x":""#
        let body = start + String(repeating: "y", count: 16 * 1024 - start.count - 6) + "SECRETVALUE\",\"a\":"
        XCTAssertFalse(shown(body, values: ["SECRETVALUE"]).contains("SECRE"))    }

    func testALongBodyIsCutAndSaysSo() {
        let long = String(repeating: "y", count: 20_000)
        for body in [#"{"token":"SECRET","x":"\#(long)"}"#, #"{"token":"SECRET","x":"\#(long)"#] {
            XCTAssertTrue(shown(body).hasSuffix("... [cut at 16 KB]"))
            XCTAssertFalse(shown(body).contains("SECRET"))
        }
        XCTAssertEqual(shown(#"{"password":"\#(long)","x":1}"#), #"{"password":"[redacted]","x":1}"#)
    }
}
#endif
