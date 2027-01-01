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
        let output = self.output(arguments, input.as_bytes())?;
        Ok(String::from_utf8_lossy(&output).trim_end().to_owned())
    }

    fn output(&self, arguments: &[&str], input: &[u8]) -> Result<Vec<u8>> {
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
            let _ = stdin.write_all(input);
        }
        let output = child.wait_with_output().map_err(|error| failed(&error))?;
        if !output.status.success() {
            return Err(failed(&String::from_utf8_lossy(&output.stderr).trim()));
        }
        Ok(output.stdout)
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

    /// Whether the checkout has the commit, which it fetches when it lacks it.
    pub fn has(&self, commit: &str) -> bool {
        self.succeeds(&["cat-file", "-e", &format!("{commit}^{{commit}}")])
            || self.succeeds(&["fetch", "--quiet", "origin", commit])
    }

    /// Whether two commits change the same on top of main, as a rebase alone leaves it.
    /// The first may be one nobody has any more, which is then no answer but no.
    pub fn same_change(&self, old: &str, new: &str) -> Result<bool> {
        if !self.has(old) {
            return Ok(false);
        }
        let main = self.needed_tip("main")?;
        Ok(self.change(&main, old)? == self.change(&main, new)?)
    }

    /// git's id of what a commit changes on top of main, whichever lines of a file it is at.
    fn change(&self, main: &str, commit: &str) -> Result<Vec<u8>> {
        let base = self.run(&["merge-base", main, commit])?;
        let diff = self.output(
            &["diff-tree", "--binary", "--no-renames", &base, commit],
            b"",
        )?;
        self.output(&["patch-id", "--verbatim"], &diff)
    }

    /// The files that differ between two commits.
    pub fn changed(&self, from: &str, to: &str) -> Result<Vec<String>> {
        Ok(self
            .run(&["diff", "--name-only", "--no-renames", from, to])?
            .lines()
            .map(str::to_owned)
            .collect())
    }

    /// The worktree of this clone that has `commit` checked out and nothing else: this one, or
    /// another.
    pub fn clean_worktree_at(&self, commit: &str) -> Result<Self> {
        let listed = self.run(&["worktree", "list", "--porcelain"])?;
        let mut why = format!("no worktree of this clone has {commit} checked out");
        let mut root = "";
        for line in listed.lines() {
            if let Some(path) = line.strip_prefix("worktree ") {
                root = path;
            } else if line.strip_prefix("HEAD ") == Some(commit) {
                let worktree = Self::at(Path::new(root));
                match worktree.run(&["status", "--porcelain"]) {
                    Ok(changes) if changes.is_empty() => return Ok(worktree),
                    Ok(_) => why = format!("{root} has changes that are not committed"),
                    // One whose directory is gone.
                    Err(_) => {}
                }
            }
        }
        Err(why)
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
