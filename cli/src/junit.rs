//! JUnit XML for CI: `check baseline`, `walk replay` and `test` write one with `--junit <file>`. A report only repeats
//! what the command itself found; it never judges a case the command did not.
use crate::state::{write_file, Result};
use std::path::Path;

/// What happened to one case.
pub enum Verdict {
    Passed,
    /// The check ran and found a problem: its one-line message, and the whole of what it said when there is more.
    Failed {
        message: String,
        detail: Option<String>,
    },
    /// The case could not run to a verdict (the run stopped in it).
    Error {
        message: String,
    },
    Skipped {
        message: Option<String>,
    },
}

pub struct Case {
    pub name: String,
    pub classname: Option<String>,
    pub seconds: Option<f64>,
    pub verdict: Verdict,
    /// Kept beside the verdict: where the failure evidence was written, a flaky test's first failure.
    pub output: Option<String>,
}

impl Case {
    pub fn new(name: impl Into<String>, verdict: Verdict) -> Case {
        Case { name: name.into(), classname: None, seconds: None, verdict, output: None }
    }
}

/// XML 1.0 has no way to write most control characters, not even escaped: one in a message (a terminal colour, a NUL)
/// makes a parser turn the whole report down.
fn allowed(text: &str) -> String {
    let is_allowed = |c: char| matches!(c, '\t' | '\n' | '\r' | ' '..='\u{FFFD}' | '\u{10000}'..);
    text.chars().map(|c| if is_allowed(c) { c } else { '\u{FFFD}' }).collect()
}

fn escape_text(text: &str) -> String {
    allowed(text).replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn quote_attribute(text: &str) -> String {
    let escaped = allowed(text)
        .replace('&', "&amp;")
        .replace('>', "&gt;")
        .replace('<', "&lt;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
        .replace('\t', "&#9;");
    if escaped.contains('"') {
        if escaped.contains('\'') {
            format!("\"{}\"", escaped.replace('"', "&quot;"))
        } else {
            format!("'{escaped}'")
        }
    } else {
        format!("\"{escaped}\"")
    }
}

/// One `<testsuite>`. The counts for errors and skipped cases are written only when there are some, so a report
/// with neither reads as it always did.
pub fn render(suite: &str, cases: &[Case], seconds: Option<f64>) -> String {
    let count = |pick: fn(&Verdict) -> bool| cases.iter().filter(|case| pick(&case.verdict)).count();
    let failures = count(|v| matches!(v, Verdict::Failed { .. }));
    let errors = count(|v| matches!(v, Verdict::Error { .. }));
    let skipped = count(|v| matches!(v, Verdict::Skipped { .. }));
    let mut head =
        format!("<testsuite name={} tests=\"{}\" failures=\"{failures}\"", quote_attribute(suite), cases.len());
    if errors > 0 {
        head.push_str(&format!(" errors=\"{errors}\""));
    }
    if skipped > 0 {
        head.push_str(&format!(" skipped=\"{skipped}\""));
    }
    if let Some(seconds) = seconds {
        head.push_str(&format!(" time=\"{}\"", crate::py::round_f(seconds, 3)));
    }
    let mut lines = vec![head + ">"];
    for case in cases {
        let mut open = format!("  <testcase name={}", quote_attribute(&case.name));
        if let Some(classname) = &case.classname {
            open.push_str(&format!(" classname={}", quote_attribute(classname)));
        }
        if let Some(seconds) = case.seconds {
            open.push_str(&format!(" time=\"{}\"", crate::py::round_f(seconds, 3)));
        }
        let inner = match &case.verdict {
            Verdict::Passed => None,
            Verdict::Failed { message, detail: Some(detail) } => {
                Some(format!("<failure message={}>{}</failure>", quote_attribute(message), escape_text(detail)))
            }
            Verdict::Failed { message, detail: None } => {
                Some(format!("<failure message={}/>", quote_attribute(message)))
            }
            Verdict::Error { message } => Some(format!("<error message={}/>", quote_attribute(message))),
            Verdict::Skipped { message: Some(message) } => {
                Some(format!("<skipped message={}/>", quote_attribute(message)))
            }
            Verdict::Skipped { message: None } => Some("<skipped/>".to_string()),
        };
        let output = case.output.as_ref().map(|text| format!("<system-out>{}</system-out>", escape_text(text)));
        let body: String = inner.into_iter().chain(output).collect();
        lines.push(if body.is_empty() { format!("{open}/>") } else { format!("{open}>{body}</testcase>") });
    }
    lines.push("</testsuite>".into());
    lines.join("\n") + "\n"
}

pub fn write(path: &Path, suite: &str, cases: &[Case], seconds: Option<f64>) -> Result<()> {
    write_file(path, render(suite, cases, seconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_suite_without_errors_or_skips_reads_as_before() {
        let cases = [
            Case::new("a", Verdict::Passed),
            Case::new("b", Verdict::Failed { message: "x < y".into(), detail: None }),
        ];
        assert_eq!(
            render("ddp baseline before", &cases, None),
            "<testsuite name=\"ddp baseline before\" tests=\"2\" failures=\"1\">\n  <testcase name=\"a\"/>\n  \
             <testcase name=\"b\"><failure message=\"x &lt; y\"/></testcase>\n</testsuite>\n"
        );
    }

    #[test]
    fn errors_skips_times_and_output_are_written() {
        let mut failed =
            Case::new("two", Verdict::Failed { message: "boom".into(), detail: Some("a<b\n\tat X".into()) });
        failed.classname = Some("fake.Suite".into());
        failed.seconds = Some(1.23456);
        failed.output = Some("evidence: e/two.txt".into());
        let cases = [
            failed,
            Case::new("three", Verdict::Error { message: "the process died".into() }),
            Case::new("four", Verdict::Skipped { message: None }),
        ];
        let xml = render("s", &cases, Some(2.0));
        assert!(
            xml.starts_with("<testsuite name=\"s\" tests=\"3\" failures=\"1\" errors=\"1\" skipped=\"1\" time=\"2\">"),
            "{xml}"
        );
        assert!(xml.contains(
            "<testcase name=\"two\" classname=\"fake.Suite\" time=\"1.235\"><failure message=\"boom\">a&lt;b\n\tat X</failure>\
             <system-out>evidence: e/two.txt</system-out></testcase>"
        ), "{xml}");
        assert!(xml.contains("<testcase name=\"three\"><error message=\"the process died\"/></testcase>"), "{xml}");
        assert!(xml.contains("<testcase name=\"four\"><skipped/></testcase>"), "{xml}");
    }

    #[test]
    fn characters_xml_cannot_hold_do_not_break_the_report() {
        assert_eq!(escape_text("\u{1b}[31mred\u{0} & 1 < 2\tok"), "\u{FFFD}[31mred\u{FFFD} &amp; 1 &lt; 2\tok");
        assert_eq!(quote_attribute("a\u{1b}b\n"), "\"a\u{FFFD}b&#10;\"");
    }
}
