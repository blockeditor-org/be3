//! git, and the state's branch.

use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::{
    Result,
    state::{State, VERSION},
};

/// The branch that holds the state, as one file. Every change is a commit on it, and a push
/// that is not on its tip is refused, so changes made at once come one after the other.
const BRANCH: &str = "factory/state";
const FILE: &str = "state.json";

/// How often a change is made again because another came first.
const ATTEMPTS: u32 = 10;

/// A checkout.
#[derive(Clone)]
pub struct Git {
    pub root: PathBuf,
}

impl Git {
    pub fn here() -> Result<Self> {
        let here = Self {
            root: PathBuf::from("."),
        };
        let root = here.run(&["rev-parse", "--show-toplevel"])?;
        Ok(Self { root: root.into() })
    }

    pub fn at(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
        }
    }

    /// What `git ARGUMENTS` prints, or what it said when it failed.
    pub fn run(&self, arguments: &[&str]) -> Result<String> {
        self.with_input(arguments, "")
    }

    fn with_input(&self, arguments: &[&str], input: &str) -> Result<String> {
        let failed =
            |error: &dyn std::fmt::Display| format!("git {}: {error}", arguments.join(" "));
        let mut child = Command::new("git")
            .args(arguments)
            .current_dir(&self.root)
            .env("GIT_EDITOR", "true")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| failed(&error))?;
        if let Some(mut stdin) = child.stdin.take() {
            // git may close its input before reading it all, and its exit code says if that matters.
            let _ = stdin.write_all(input.as_bytes());
        }
        let output = child.wait_with_output().map_err(|error| failed(&error))?;
        if !output.status.success() {
            return Err(failed(&String::from_utf8_lossy(&output.stderr).trim()));
        }
        Ok(String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_owned())
    }

    pub fn succeeds(&self, arguments: &[&str]) -> bool {
        self.run(arguments).is_ok()
    }

    /// The remote's tip of a branch, fetched, or `None` when it has no such branch.
    pub fn tip(&self, branch: &str) -> Result<Option<String>> {
        let full = format!("refs/heads/{branch}");
        if self.run(&["ls-remote", "origin", &full])?.is_empty() {
            return Ok(None);
        }
        let to = format!("refs/remotes/origin/{branch}");
        self.run(&["fetch", "--quiet", "origin", &format!("+{full}:{to}")])?;
        self.run(&["rev-parse", &to]).map(Some)
    }

    pub fn needed_tip(&self, branch: &str) -> Result<String> {
        self.tip(branch)?
            .ok_or_else(|| format!("{branch} is not pushed"))
    }

    pub fn is_ancestor(&self, ancestor: &str, of: &str) -> bool {
        self.succeeds(&["merge-base", "--is-ancestor", ancestor, of])
    }

    /// Whether two commits change the same on top of main, line for line, wherever in main's files.
    /// The first may be one nobody has any more, which is then no answer but no.
    pub fn same_change(&self, old: &str, new: &str) -> Result<bool> {
        if !self.succeeds(&["cat-file", "-e", &format!("{old}^{{commit}}")])
            && !self.succeeds(&["fetch", "--quiet", "origin", old])
        {
            return Ok(false);
        }
        let main = self.needed_tip("main")?;
        Ok(self.change(&main, old)? == self.change(&main, new)?)
    }

    /// What a commit changes on top of main, without what differs with what else a file holds:
    /// hunks' places and blobs' hashes.
    fn change(&self, main: &str, commit: &str) -> Result<String> {
        let base = self.run(&["merge-base", main, commit])?;
        let diff = self.run(&["diff-tree", "--binary", "--no-renames", &base, commit])?;
        let mut change = String::new();
        for line in diff.lines().filter(|line| !line.starts_with("index ")) {
            change.push_str(if line.starts_with("@@ ") { "@@" } else { line });
            change.push('\n');
        }
        Ok(change)
    }

    /// The files that differ between two commits.
    pub fn changed(&self, from: &str, to: &str) -> Result<Vec<String>> {
        Ok(self
            .run(&["diff", "--name-only", "--no-renames", from, to])?
            .lines()
            .map(str::to_owned)
            .collect())
    }

    /// The state and the commit it is from. A repository without one has an empty state.
    pub fn state(&self) -> Result<(State, Option<String>)> {
        match self.tip(BRANCH)? {
            Some(tip) => Ok((self.state_at(&tip)?, Some(tip))),
            None => Ok((State::default(), None)),
        }
    }

    pub fn state_at(&self, commit: &str) -> Result<State> {
        let json = self.run(&["show", &format!("{commit}:{FILE}")])?;
        let value: serde_json::Value =
            serde_json::from_str(&json).map_err(|error| format!("{BRANCH}: {error}"))?;
        if value["version"] != VERSION {
            return Err(format!(
                "the state is of version {}, and this checkout's factory is of {VERSION}: run it from a checkout of main's tip",
                value["version"]
            ));
        }
        serde_json::from_value(value).map_err(|error| format!("{BRANCH}: {error}"))
    }

    /// Changes the state and pushes it, making the change again on the newer state when
    /// another came first.
    pub fn update<T>(
        &self,
        message: &str,
        mut change: impl FnMut(&mut State) -> Result<T>,
    ) -> Result<T> {
        for _ in 0..ATTEMPTS {
            let (old, tip) = self.state()?;
            let mut state = old.clone();
            let answer = change(&mut state)?;
            if state == old {
                return Ok(answer);
            }
            let json = serde_json::to_string_pretty(&state).map_err(|error| error.to_string())?;
            let blob = self.with_input(&["hash-object", "-w", "--stdin"], &(json + "\n"))?;
            let tree = self.with_input(&["mktree"], &format!("100644 blob {blob}\t{FILE}\n"))?;
            let mut commit = vec!["commit-tree", &tree, "-m", message];
            if let Some(tip) = &tip {
                commit.extend(["-p", tip]);
            }
            let commit = self.run(&commit)?;
            match self.run(&[
                "push",
                "--quiet",
                "origin",
                &format!("{commit}:refs/heads/{BRANCH}"),
            ]) {
                Ok(_) => return Ok(answer),
                // Another change came first, or the push failed for a reason of its own.
                Err(error) => {
                    if self.tip(BRANCH)? == tip {
                        return Err(error);
                    }
                }
            }
        }
        Err(format!(
            "{BRANCH} changed under each of {ATTEMPTS} attempts"
        ))
    }
}
