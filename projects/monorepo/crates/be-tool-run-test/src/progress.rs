//! What a libtest harness says of its tests, read from its output as it comes.
//!
//! It names a test and what became of it on a line, `test NAME ... ok`. Running its tests one after
//! another it writes the name as the test begins and the rest once it ended, after whatever the
//! test itself wrote under `--nocapture`; running several at once it writes the line as one ended,
//! and says which have been running for over 60 seconds.

/// What libtest prints first when it runs exactly one test.
const ONE_TEST: &str = "running 1 test";

const SLOW: &str = " has been running for over 60 seconds";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    /// What came of the line the output is in the middle of.
    line: Vec<u8>,
    /// Whether that line named a test already.
    named: bool,
    /// The test named last, until it is said to have ended.
    begun: Option<String>,
    /// Those said to have been running for long, until they are said to have ended.
    slow: Vec<String>,
    last_ended: Option<String>,
    pub ran_one: bool,
}

impl Progress {
    /// Takes in what came next of the output, and says whether a test ended, or one began, as it
    /// does once the one before it ended.
    pub fn read(&mut self, output: &[u8]) -> bool {
        let mut moved = false;
        for piece in output.split_inclusive(|byte| *byte == b'\n') {
            self.line.extend(piece);
            let whole = piece.ends_with(b"\n");
            if !whole && (self.named || !self.line.starts_with(b"test ")) {
                continue;
            }
            let text = String::from_utf8_lossy(&self.line).into_owned();
            let line = text.trim_end_matches('\n');
            let named = named(line);
            if let Some((name, _)) = named
                && !self.named
            {
                self.end();
                self.begun = Some(name.to_owned());
                self.named = true;
                moved = true;
            }
            if !whole {
                continue;
            }
            self.line.clear();
            self.named = false;
            let result = named.map_or(line, |(_, result)| result);
            if result == "ok" || result == "FAILED" || result.starts_with("ignored") {
                moved |= self.end();
            }
            if let Some(name) = line
                .strip_prefix("test ")
                .and_then(|line| line.strip_suffix(SLOW))
            {
                self.slow.push(name.to_owned());
            }
            self.ran_one |= line == ONE_TEST;
        }
        moved
    }

    /// The test named last ended, if it had not. Says whether it did.
    fn end(&mut self) -> bool {
        let Some(name) = self.begun.take() else {
            return false;
        };
        self.slow.retain(|slow| *slow != name);
        self.last_ended = Some(name);
        true
    }

    /// Whether the output stopped in the middle of a line.
    pub fn mid_line(&self) -> bool {
        !self.line.is_empty()
    }

    /// Why a test was stopped, once `limit` went by without one ending.
    pub fn stopped(&self, limit: &str) -> String {
        let running: Vec<&str> = (self.slow.iter())
            .chain(&self.begun)
            .map(String::as_str)
            .collect();
        match (&running[..], &self.last_ended) {
            ([], None) => format!("the test ran for over {limit} and was stopped"),
            ([], Some(last)) => format!(
                "no test ended for {limit}, so the run was stopped; the last to end was {last}"
            ),
            (running, _) => format!(
                "no test ended for {limit}, so the run was stopped; still running: {}",
                running.join(", ")
            ),
        }
    }
}

/// The test a line names, as the line that says it is slow does, and what follows on it.
fn named(line: &str) -> Option<(&str, &str)> {
    let (name, result) = line.strip_prefix("test ")?.split_once(" ... ")?;
    Some((name.strip_suffix(" - should panic").unwrap_or(name), result))
}
