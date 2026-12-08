//! Test and build output → counts. Only summary lines of known tools are read. Without one the count stays unknown:
//! exit code 0 alone never becomes "all tests passed".
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevParser")]
pub enum Parser {
    /// no test result expected (services, builds, formatters)
    None,
    CargoTest,
    Pytest,
    /// Vitest and Jest summaries
    Vitest,
    NodeTest,
    Playwright,
    GoTest,
    DotnetTest,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "DevCounts")]
pub struct Counts {
    pub passed: u32,
    pub failed: u32,
    pub skipped: u32,
}

/// Remove escape sequences and control characters from captured program output.
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\u{1b}' => match it.next() {
                // CSI: parameters, then one final byte
                Some('[') => {
                    for x in it.by_ref() {
                        if ('@'..='~').contains(&x) {
                            break;
                        }
                    }
                }
                // OSC / DCS / PM / APC: until BEL or ESC \
                Some(']' | 'P' | '^' | '_' | 'X') => {
                    while let Some(x) = it.next() {
                        if x == '\u{7}' {
                            break;
                        }
                        if x == '\u{1b}' {
                            it.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\r' => {
                if it.peek() != Some(&'\n') {
                    out.push('\n');
                }
            }
            '\n' | '\t' => out.push(c),
            c if c.is_control() => {}
            // invisible direction changes could show text that differs from what is there
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {}
            c => out.push(c),
        }
    }
    out
}

/// The number written directly before `word` ("3 passed").
fn before(l: &str, word: &str) -> Option<u32> {
    let i = l.find(word)?;
    let digits: String = l[..i]
        .trim_end()
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.chars().rev().collect::<String>().parse().ok()
}
fn after(l: &str, word: &str) -> Option<u32> {
    let r = l[l.find(word)? + word.len()..].trim_start();
    r.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// Counts of the whole run. `t` is plain text (see [`plain`]).
pub fn counts(p: Parser, t: &str) -> Option<Counts> {
    let n = |l: &str, w: &str| before(l, w).unwrap_or(0);
    let last = |f: &dyn Fn(&str) -> bool| t.lines().rev().map(str::trim).find(|l| f(l));
    match p {
        Parser::None => None,
        // one line per test binary; they add up
        Parser::CargoTest => {
            let mut c = Counts::default();
            let mut any = false;
            for l in t
                .lines()
                .filter(|l| l.trim_start().starts_with("test result:"))
            {
                any = true;
                c.passed += n(l, " passed");
                c.failed += n(l, " failed");
                c.skipped += n(l, " ignored");
            }
            any.then_some(c)
        }
        Parser::Pytest => {
            let l = last(&|l| {
                l.contains(" in ")
                    && [" passed", " failed", " error", " skipped"]
                        .iter()
                        .any(|w| before(l, w).is_some())
            })?;
            Some(Counts {
                passed: n(l, " passed"),
                failed: n(l, " failed") + n(l, " error"),
                skipped: n(l, " skipped"),
            })
        }
        // "Tests  2 failed | 10 passed (12)" / "Tests: 1 failed, 2 skipped, 3 passed, 6 total"
        Parser::Vitest => {
            let l = last(&|l| {
                l.starts_with("Tests")
                    && (before(l, " passed").is_some() || before(l, " failed").is_some())
            })?;
            Some(Counts {
                passed: n(l, " passed"),
                failed: n(l, " failed"),
                skipped: n(l, " skipped") + n(l, " todo"),
            })
        }
        // "ℹ pass 12" or "# pass 12"
        Parser::NodeTest => {
            let get = |w: &str| {
                last(&|l| l.trim_start_matches(['#', 'ℹ', ' ']).starts_with(w))
                    .and_then(|l| after(l, w))
            };
            Some(Counts {
                passed: get("pass ")?,
                failed: get("fail ")?,
                skipped: get("skipped ").unwrap_or(0),
            })
        }
        // separate lines: "  1 failed", "  2 skipped", "  10 passed (3.2s)"
        Parser::Playwright => {
            let get = |w: &str| {
                last(&|l| {
                    l.starts_with(|c: char| c.is_ascii_digit())
                        && before(l, w).is_some()
                        && l.split(' ').nth(1) == Some(w.trim())
                })
            };
            let (p, f) = (get(" passed"), get(" failed"));
            if p.is_none() && f.is_none() {
                return None;
            }
            Some(Counts {
                passed: p.map_or(0, |l| n(l, " passed")),
                failed: f.map_or(0, |l| n(l, " failed")),
                skipped: get(" skipped").map_or(0, |l| n(l, " skipped")),
            })
        }
        // needs `-v`: one line per test
        Parser::GoTest => {
            let c = |w: &str| t.lines().filter(|l| l.starts_with(w)).count() as u32;
            let r = Counts {
                passed: c("--- PASS:"),
                failed: c("--- FAIL:"),
                skipped: c("--- SKIP:"),
            };
            (r != Counts::default()).then_some(r)
        }
        // "Failed:     0, Passed:    12, Skipped:     1, Total:    13" (one per project)
        Parser::DotnetTest => {
            let mut c = Counts::default();
            let mut any = false;
            for l in t.lines() {
                if let (Some(f), Some(p), Some(s)) = (
                    after(l, "Failed:"),
                    after(l, "Passed:"),
                    after(l, "Skipped:"),
                ) {
                    any = true;
                    c.failed += f;
                    c.passed += p;
                    c.skipped += s;
                }
            }
            any.then_some(c)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(passed: u32, failed: u32, skipped: u32) -> Option<Counts> {
        Some(Counts {
            passed,
            failed,
            skipped,
        })
    }

    #[test]
    fn known_summaries() {
        let cargo = "test a ... ok\ntest result: ok. 3 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out\n\ntest result: FAILED. 2 passed; 1 failed; 0 ignored;";
        assert_eq!(counts(Parser::CargoTest, cargo), c(5, 1, 1));
        assert_eq!(
            counts(
                Parser::Pytest,
                "==== 1 failed, 10 passed, 2 skipped in 0.34s ===="
            ),
            c(10, 1, 2)
        );
        assert_eq!(counts(Parser::Pytest, "3 passed in 0.01s"), c(3, 0, 0));
        assert_eq!(
            counts(
                Parser::Vitest,
                " Test Files  1 passed (1)\n      Tests  2 failed | 10 passed (12)"
            ),
            c(10, 2, 0)
        );
        assert_eq!(
            counts(
                Parser::Vitest,
                "Tests:       1 failed, 2 skipped, 3 passed, 6 total"
            ),
            c(3, 1, 2)
        );
        assert_eq!(
            counts(
                Parser::NodeTest,
                "ℹ tests 4\nℹ pass 3\nℹ fail 1\nℹ skipped 0"
            ),
            c(3, 1, 0)
        );
        assert_eq!(
            counts(
                Parser::Playwright,
                "  1 failed\n    [chromium] › a.spec.ts\n  2 skipped\n  10 passed (3.2s)"
            ),
            c(10, 1, 2)
        );
        assert_eq!(
            counts(Parser::GoTest, "--- PASS: A (0.0s)\n--- FAIL: B\nFAIL"),
            c(1, 1, 0)
        );
        assert_eq!(
            counts(
                Parser::DotnetTest,
                "Passed!  - Failed:     0, Passed:    12, Skipped:     1, Total:    13"
            ),
            c(12, 0, 1)
        );
    }

    #[test]
    fn without_a_summary_the_count_is_unknown() {
        for p in [
            Parser::None,
            Parser::CargoTest,
            Parser::Pytest,
            Parser::Vitest,
            Parser::NodeTest,
            Parser::Playwright,
            Parser::GoTest,
            Parser::DotnetTest,
        ] {
            assert_eq!(
                counts(p, "everything is fine, tests passed\nDone in 3s"),
                None,
                "{p:?}"
            );
        }
    }

    #[test]
    fn escape_sequences_are_removed() {
        assert_eq!(
            plain(
                "\u{1b}[1;32mok\u{1b}[0m \u{1b}]52;c;ZXZpbA==\u{7}x\u{1b}]0;t\u{1b}\\y\r\nz\u{202e}"
            ),
            "ok xy\nz"
        );
        assert_eq!(plain("10%\r20%\n"), "10%\n20%\n");
    }
}
