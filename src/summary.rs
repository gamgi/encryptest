#[derive(Debug, PartialEq)]
pub enum Outcome {
    Passed,
    Failed,
    Unknown,
}

#[derive(Debug, PartialEq)]
pub struct Summary {
    pub outcome: Outcome,
    pub passed: usize,
    pub failed: usize,
}

const UNKNOWN: Summary = Summary {
    outcome: Outcome::Unknown,
    passed: 0,
    failed: 0,
};

/// Finds the summary of cargo test or pytest in the output of the test command.
pub fn summarize(output: &str, exit_code: i32, decrypted: usize) -> Summary {
    let cargo: Vec<_> = output.lines().filter_map(cargo_counts).collect();
    let pytest: Vec<_> = output.lines().filter_map(pytest_counts).collect();
    let (passed, failed) = match (cargo.as_slice(), pytest.as_slice()) {
        ([_, ..], []) => cargo.iter().fold((0, 0), |(p, f), (cp, cf)| {
            (cp.saturating_add(p), cf.saturating_add(f))
        }),
        ([], [one]) => *one,
        _ => return UNKNOWN,
    };
    // A saturated count is always larger than decrypted, so it gives UNKNOWN.
    if passed.saturating_add(failed) > decrypted {
        return UNKNOWN;
    }
    let outcome = if failed > 0 {
        Outcome::Failed
    } else if exit_code == 0 {
        Outcome::Passed
    } else {
        return UNKNOWN;
    };
    Summary {
        outcome,
        passed,
        failed,
    }
}

impl Summary {
    /// The text for `--output aggregated`, for example `tests failed: 2 failed, 98 passed`.
    pub fn aggregated(&self) -> String {
        match self.outcome {
            Outcome::Unknown => self.result(),
            _ => format!(
                "{}: {} failed, {} passed",
                self.result(),
                self.failed,
                self.passed
            ),
        }
    }

    /// The text for `--output result`, for example `tests failed`.
    pub fn result(&self) -> String {
        match self.outcome {
            Outcome::Passed => "tests passed",
            Outcome::Failed => "tests failed",
            Outcome::Unknown => "unknown result",
        }
        .to_string()
    }
}

/// Reads a line such as `test result: ok. 5 passed; 0 failed; 1 ignored; ...`.
fn cargo_counts(line: &str) -> Option<(usize, usize)> {
    let rest = line.strip_prefix("test result: ")?;
    let counts = rest
        .strip_prefix("ok. ")
        .or_else(|| rest.strip_prefix("FAILED. "))?;
    let (mut passed, mut failed) = (None, None);
    for part in counts.split("; ") {
        match part.split_once(' ') {
            Some((n, "passed")) => passed = n.parse().ok(),
            Some((n, "failed")) => failed = n.parse().ok(),
            _ => {}
        }
    }
    Some((passed?, failed?))
}

/// Reads a line such as `==== 1 failed, 8 passed, 1 skipped in 0.12s ====`, also without the `=`.
fn pytest_counts(line: &str) -> Option<(usize, usize)> {
    let line = line.trim_matches(|c| c == '=' || c == ' ');
    let (parts, time) = line.rsplit_once(" in ")?;
    // Long runs also show the time as h:mm:ss, for example `65.12s (0:01:05)`.
    let seconds = time.split(' ').next()?.strip_suffix('s')?;
    seconds.parse::<f64>().ok()?;
    if parts == "no tests ran" {
        return Some((0, 0));
    }
    let (mut passed, mut failed) = (0, 0);
    for part in parts.split(", ") {
        let (n, kind) = part.split_once(' ')?;
        let n: usize = n.parse().ok()?;
        match kind {
            "passed" => passed = n.saturating_add(passed),
            "failed" | "error" | "errors" => failed = n.saturating_add(failed),
            "skipped" | "xfailed" | "xpassed" | "warning" | "warnings" | "deselected" => {}
            _ => return None,
        }
    }
    Some((passed, failed))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARGO_PASSED: &str = "\
   Compiling fixture v0.1.0 (/tmp/rust)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.97s
     Running unittests src/lib.rs (target/debug/deps/fixture-679ccf6c3d35dc26)

running 7 tests
test tests::ignored ... ignored
test tests::adds ... ok
test tests::panics - should panic ... ok

test result: ok. 6 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/integration.rs (target/debug/deps/integration-42976f36b768af99)

running 2 tests
test adds_from_outside ... ok
test overflows - should panic ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests fixture

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
";

    const CARGO_FAILED: &str = "\
running 7 tests
test tests::adds ... FAILED

failures:

---- tests::adds stdout ----
assertion `left == right` failed
  left: 5
 right: 6

failures:
    tests::adds

test result: FAILED. 5 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s

error: test failed, to rerun pass `--lib`
";

    const CARGO_BUILD_ERROR: &str = "\
   Compiling fixture v0.1.0 (/tmp/rust)
error[E0425]: cannot find function `ad` in this scope
error: could not compile `fixture` (lib test) due to 1 previous error
";

    const PYTEST_PASSED: &str = "\
============================= test session starts ==============================
platform darwin -- Python 3.15.0, pytest-9.2.0, pluggy-1.7.0
collected 10 items

tests/test_calc.py ..........                                            [100%]

============================== 10 passed in 0.06s ==============================
";

    const PYTEST_FAILED: &str = "\
tests/test_calc.py:11: AssertionError
=========================== short test summary info ============================
FAILED tests/test_calc.py::test_add - assert 5 == 6
ERROR tests/test_calc.py::test_broken - RuntimeError: x
===================== 1 failed, 9 passed, 1 error in 0.27s =====================
";

    const PYTEST_QUIET_PASSED: &str = "\
..........                                                               [100%]
10 passed in 0.01s
";

    const PYTEST_QUIET_FAILED: &str = "\
FAILED tests/test_calc.py::test_add - assert 5 == 6
ERROR tests/test_calc.py::test_broken - RuntimeError: x
1 failed, 9 passed, 1 error in 0.38s
";

    fn summary(outcome: Outcome, passed: usize, failed: usize) -> Summary {
        Summary {
            outcome,
            passed,
            failed,
        }
    }

    #[test]
    fn cargo_adds_the_counts_of_all_test_binaries() {
        assert_eq!(
            summarize(CARGO_PASSED, 0, 10),
            summary(Outcome::Passed, 8, 0)
        );
    }

    #[test]
    fn cargo_failed() {
        assert_eq!(
            summarize(CARGO_FAILED, 101, 10),
            summary(Outcome::Failed, 5, 1)
        );
    }

    #[test]
    fn pytest_normal_and_quiet() {
        assert_eq!(
            summarize(PYTEST_PASSED, 0, 11),
            summary(Outcome::Passed, 10, 0)
        );
        assert_eq!(
            summarize(PYTEST_QUIET_PASSED, 0, 11),
            summary(Outcome::Passed, 10, 0)
        );
    }

    #[test]
    fn pytest_counts_an_error_as_failed() {
        assert_eq!(
            summarize(PYTEST_FAILED, 1, 11),
            summary(Outcome::Failed, 9, 2)
        );
        assert_eq!(
            summarize(PYTEST_QUIET_FAILED, 1, 11),
            summary(Outcome::Failed, 9, 2)
        );
    }

    #[test]
    fn pytest_other_parts_and_no_tests() {
        let output = "== 2 xfailed, 1 passed, 3 skipped, 1 xpassed, 4 deselected, 2 warnings in 65.12s (0:01:05) ==";
        assert_eq!(summarize(output, 0, 11), summary(Outcome::Passed, 1, 0));
        assert_eq!(
            summarize("no tests ran in 0.01s", 0, 11),
            summary(Outcome::Passed, 0, 0)
        );
    }

    #[test]
    fn ordinary_output_is_not_a_summary() {
        for line in [
            "the user logged in 5s",
            "2 passed in time",
            "2 passed, 1 retried in 0.1s",
            "test result: maybe. 1 passed; 0 failed",
        ] {
            assert_eq!(summarize(line, 0, 11), UNKNOWN, "{line}");
        }
    }

    #[test]
    fn no_summary_is_unknown() {
        assert_eq!(summarize(CARGO_BUILD_ERROR, 101, 10), UNKNOWN);
    }

    #[test]
    fn two_summaries_are_unknown() {
        let two_pytest = format!("{PYTEST_PASSED}{PYTEST_QUIET_PASSED}");
        assert_eq!(summarize(&two_pytest, 0, 100), UNKNOWN);
        let cargo_and_pytest = format!("{CARGO_PASSED}{PYTEST_PASSED}");
        assert_eq!(summarize(&cargo_and_pytest, 0, 100), UNKNOWN);
    }

    #[test]
    fn too_large_count_is_unknown() {
        assert_eq!(summarize(PYTEST_FAILED, 1, 10), UNKNOWN);
    }

    #[test]
    fn count_overflow_is_unknown() {
        let pytest = "18446744073709551615 passed, 1 failed in 0.01s";
        assert_eq!(summarize(pytest, 1, 10), UNKNOWN);
        let cargo = "\
test result: ok. 18446744073709551615 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
";
        assert_eq!(summarize(cargo, 101, 10), UNKNOWN);
    }

    #[test]
    fn no_failure_with_exit_code_is_unknown() {
        assert_eq!(summarize(PYTEST_PASSED, 1, 11), UNKNOWN);
    }

    #[test]
    fn texts() {
        let passed = summary(Outcome::Passed, 98, 0);
        assert_eq!(passed.aggregated(), "tests passed: 0 failed, 98 passed");
        assert_eq!(passed.result(), "tests passed");
        let failed = summary(Outcome::Failed, 98, 2);
        assert_eq!(failed.aggregated(), "tests failed: 2 failed, 98 passed");
        assert_eq!(failed.result(), "tests failed");
        assert_eq!(UNKNOWN.aggregated(), "unknown result");
        assert_eq!(UNKNOWN.result(), "unknown result");
    }
}
