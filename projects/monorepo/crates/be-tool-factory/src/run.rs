//! `factory run`: lands the batch CI verified, or finds what broke it, and makes the next.
//! It waits for nothing: when CI has to verify first it ends, and CI runs it again once it has
//! (.github/workflows/factory.yml). It may hold a token that pushes to main, so of a task's
//! commits it runs nothing: to it they are data.

use std::{collections::BTreeSet, fmt::Write, path::PathBuf};

use crate::{
    Factory, Result,
    git::Git,
    github::{Check, Failure},
    state::{Batch, ORCHESTRATOR, State, Task},
};

/// What `./scripts/buckify` writes, which CI does first on a batch: a conflict in one is settled
/// by that. Not third-party/rust/downloads.bzl: pinning a crate uploads it, and CI holds no key
/// for that.
fn generated(path: &str) -> bool {
    matches!(
        path,
        "Cargo.lock"
            | "projects/monorepo/buck/rust/lock.sha256"
            | "projects/monorepo/buck/rust/members.bzl"
            | "third-party/rust/crates.bzl"
    ) || {
        let parts: Vec<&str> = path.split('/').collect();
        matches!(parts[..], ["projects", _, "crates", _, "PACKAGE"])
    }
}

/// Whether the file is an accepted snapshot, which CI makes again and accepts.
fn snapshot(path: &str) -> bool {
    path.contains("/snapshots/")
}

/// What a run said.
#[derive(Default)]
pub struct Said {
    pub all: String,
    /// What of it the orchestrator is woken for when CI ran it. CI posts it, so it says nothing
    /// that comes from a task, a branch or a log.
    pub notices: String,
}

impl Said {
    fn notice(&mut self, notice: &str) {
        for said in [&mut self.all, &mut self.notices] {
            said.push_str(notice);
            said.push('\n');
        }
    }
}

impl Write for Said {
    fn write_str(&mut self, said: &str) -> std::fmt::Result {
        self.all.write_str(said)
    }
}

/// Whether `run` goes on.
enum Step {
    Again,
    Stop,
}

/// Commits put on one another in a worktree.
struct Built {
    tip: String,
    tasks: Vec<Task>,
    /// Tasks whose commits did not go on, and why.
    back: Vec<(u64, String)>,
}

impl Factory<'_> {
    pub fn run(&self, said: &mut Said) -> Result<()> {
        loop {
            let (state, _) = self.git.state()?;
            if !state.members.contains_key(ORCHESTRATOR) {
                return Err("there is no orchestrator yet; run: ./scripts/factory help".to_owned());
            }
            let step = match &state.batch {
                Some(batch) => self.advance(&state, batch, said)?,
                None => self.make(&state, said)?,
            };
            if matches!(step, Step::Stop) {
                break;
            }
        }
        let update = self.update("run: wait", |state| {
            if let Some(batch) = &mut state.batch {
                batch.looked = self.now;
            }
            Ok(())
        })?;
        said.all.push_str(&update.said);
        Ok(())
    }

    /// CI's `run`, which leaves in `file` what the orchestrator has to hear, if anything.
    pub fn ci(&self, file: &str) -> Result<String> {
        let mut said = Said::default();
        let ran = self.run(&mut said).and_then(|()| {
            // CI cannot send a message, so they still wait, and the orchestrator's `run` says
            // whom to send one.
            let (mut state, _) = self.git.state()?;
            if !state.wake().is_empty() {
                said.notice("A builder who waits has a task now. Run: ./scripts/factory run");
            }
            Ok(())
        });
        std::fs::write(file, &said.notices).map_err(|error| format!("{file}: {error}"))?;
        match ran {
            Ok(()) => Ok(said.all),
            Err(error) => Err(format!("{error}\nBefore that:\n{}", said.all)),
        }
    }

    fn advance(&self, state: &State, batch: &Batch, said: &mut Said) -> Result<Step> {
        let main = self.git.needed_tip("main")?;
        let head = self.git.needed_tip(&batch.branch)?;
        let pull = format!("{}/pull/{}", self.github.url(), batch.pull);
        if self.git.is_ancestor(&head, &main) {
            return self.landed(batch.number, &head, said);
        }
        let check = self.github.check(&batch.branch, &head)?;
        // An autofix pushed since is verified by a run of its own.
        if self.git.needed_tip(&batch.branch)? != head || check == Check::Pending {
            let _ = writeln!(
                said,
                "CI is verifying batch {}, and goes on from there: {pull}",
                batch.number
            );
            return Ok(Step::Stop);
        }
        match check {
            Check::Pending => Ok(Step::Stop),
            Check::Failed(failure) if !failure.again => {
                if let Err(error) = self.github.rerun(failure.run) {
                    // Another run may have asked first.
                    return match self.github.check(&batch.branch, &head)? {
                        Check::Failed(now) if now == failure => Err(error),
                        _ => Ok(Step::Again),
                    };
                }
                said.notice(&format!(
                    "Batch {} failed ({}), and CI tries it once more. If its log shows a flake, record it in projects/be3/plans/backlog.md item 60 and add a task for it.",
                    batch.number, failure.url
                ));
                Ok(Step::Stop)
            }
            Check::Failed(failure) => self.failed(state, batch, &failure, said),
            Check::Passed => {
                let accepted: Vec<String> = self
                    .git
                    .changed(&batch.built, &head)?
                    .into_iter()
                    .filter(|path| snapshot(path))
                    .collect();
                if !accepted.is_empty() && batch.approved.as_deref() != Some(&head) {
                    said.notice(&format!(
                        "Batch {} passed, but CI accepted snapshots that no branch did. To see which and decide, run: ./scripts/factory run",
                        batch.number
                    ));
                    let _ = writeln!(
                        said,
                        "DECISION: they are before and after in the summary comment of {pull}"
                    );
                    for path in &accepted {
                        let _ = writeln!(said, "  {path}");
                    }
                    said.all.push_str("The batch has:\n");
                    for id in &batch.tasks {
                        let _ = writeln!(said, "  {id}: {}", state.task(*id)?.title);
                    }
                    said.all.push_str("Look at each, then either land them:\n  ./scripts/factory approve\nor send back the task that changed them, which lands the rest:\n  ./scripts/factory return ID WHY\n");
                    return Ok(Step::Stop);
                }
                if main != batch.base {
                    let _ = writeln!(
                        said,
                        "main moved under batch {}, so it is made again.",
                        batch.number
                    );
                    self.abandon(batch.number, said)?;
                    return Ok(Step::Again);
                }
                if let Err(error) = self.git.run(&[
                    "push",
                    "--quiet",
                    "origin",
                    &format!("{head}:refs/heads/main"),
                ]) {
                    // main may have moved just now.
                    return match self.git.needed_tip("main")? == main {
                        true => Err(error),
                        false => Ok(Step::Again),
                    };
                }
                self.landed(batch.number, &head, said)
            }
        }
    }

    fn landed(&self, number: u64, head: &str, said: &mut Said) -> Result<Step> {
        let update = self.update("run: land", |state| Ok(state.land(number, head, self.now)))?;
        let _ = writeln!(said, "Batch {number} is on main:");
        for landed in &update.answer {
            let _ = writeln!(said, "  {}: {}", landed.id, landed.title);
        }
        let _ = writeln!(
            said,
            "CI builds the APK and starts it in the emulator: {}/commit/{head}/checks",
            self.github.url()
        );
        said.all.push_str(&update.said);
        Ok(Step::Again)
    }

    fn abandon(&self, number: u64, said: &mut Said) -> Result<()> {
        let update = self.update("run: abandon the batch", |state| {
            Ok(state.batch.take_if(|batch| batch.number == number))
        })?;
        said.all.push_str(&update.said);
        self.close(update.answer.as_ref(), &mut said.all);
        Ok(())
    }

    fn failed(
        &self,
        state: &State,
        batch: &Batch,
        failure: &Failure,
        said: &mut Said,
    ) -> Result<Step> {
        let log = self.github.log(failure.job)?;
        let packages = failed_packages(&log);
        let mut blamed = BTreeSet::new();
        for id in &batch.tasks {
            let Some(commit) = &state.task(*id)?.commit else {
                continue;
            };
            let from = self.git.run(&["merge-base", &batch.base, commit])?;
            let changed = self.git.changed(&from, commit)?;
            if changed.iter().any(|path| {
                packages
                    .iter()
                    .any(|package| path.starts_with(&format!("{package}/")))
            }) {
                blamed.insert(*id);
            }
        }
        let update = self.update("run: the batch failed", |state| {
            if state.batch.as_ref().map(|now| now.number) != Some(batch.number) {
                return Ok(None);
            }
            let alone = state.batch_failed(&blamed);
            if let Some(id) = alone {
                let why = format!(
                    "It fails CI's verification, rebased onto main and by itself: {}\n\n{}",
                    failure.url,
                    excerpt(&log)
                );
                state.send_back(id, &why, self.now)?;
            }
            Ok(alone)
        })?;
        match update.answer {
            Some(id) => {
                let _ = writeln!(
                    said,
                    "Sent task {id} back: it fails verification by itself ({}).",
                    failure.url
                );
            }
            None => said.notice(&format!(
                "Batch {} failed twice ({}). Fewer of its tasks are verified next, to find which broke it. If the log already shows which, send it back: ./scripts/factory return ID WHY",
                batch.number, failure.url
            )),
        }
        said.all.push_str(&update.said);
        self.close(Some(batch), &mut said.all);
        Ok(Step::Again)
    }

    /// Makes a batch of what is ready and has CI verify it.
    fn make(&self, state: &State, said: &mut Said) -> Result<Step> {
        let mut state = state.clone();
        let ids = state.next_batch_tasks();
        if ids.is_empty() {
            said.all.push_str("Nothing is ready to land.\n");
            return Ok(Step::Stop);
        }
        let main = self.git.needed_tip("main")?;
        let mut tasks = Vec::new();
        for id in ids {
            tasks.push(state.task(id)?.clone());
        }
        let built = self.build(&main, &tasks)?;
        if !built.back.is_empty() {
            let update = self.update("run: send back what does not apply", |state| {
                for (id, why) in &built.back {
                    if state.is_open(*id) {
                        state.send_back(*id, why, self.now)?;
                    }
                }
                Ok(())
            })?;
            for (id, why) in &built.back {
                let _ = writeln!(said, "Sent task {id} back: {why}");
            }
            said.all.push_str(&update.said);
        }
        if built.tasks.is_empty() {
            return Ok(Step::Again);
        }

        // The number is taken first, so that a run cut short here leaves a branch nobody
        // pushes to again.
        let number = self
            .update("run: number a batch", |state| {
                state.next_batch += 1;
                Ok(state.next_batch - 1)
            })?
            .answer;
        let branch = format!("factory/batch/{number}");
        self.git.run(&[
            "push",
            "--quiet",
            "origin",
            &format!("{}:refs/heads/{branch}", built.tip),
        ])?;
        let mut body = "Verified as one and landed by `./scripts/factory run` (projects/monorepo/guides/parallel_agents.md). Merging it by hand is never needed.\n\n".to_owned();
        for task in &built.tasks {
            let _ = writeln!(body, "- {}: {} (`{}`)", task.id, task.title, task.branch);
        }
        let title = match &built.tasks[..] {
            [task] => format!("Batch {number}: {}", task.title),
            tasks => format!("Batch {number}: {} tasks", tasks.len()),
        };
        let pull = self.github.open_pull(&branch, &title, &body)?;
        let batch = Batch {
            number,
            pull,
            branch,
            base: main,
            built: built.tip,
            tasks: built.tasks.iter().map(|task| task.id).collect(),
            approved: None,
            since: self.now,
            looked: self.now,
        };
        let search = &state.search;
        let update = self.update(&format!("run: batch {number}"), |state| {
            let ready = state.ready();
            let still = built.tasks.iter().all(|task| {
                ready.contains(&task.id)
                    && state
                        .task(task.id)
                        .is_ok_and(|now| now.commit == task.commit)
            });
            if state.batch.is_some() || !still {
                return Ok(false);
            }
            state.batch = Some(batch.clone());
            state.search.clone_from(search);
            Ok(true)
        })?;
        said.all.push_str(&update.said);
        if !update.answer {
            self.close(Some(&batch), &mut said.all);
            return Ok(Step::Again);
        }
        let _ = writeln!(said, "Batch {number}: {}/pull/{pull}", self.github.url());
        for task in &built.tasks {
            let _ = writeln!(said, "  {}: {}", task.id, task.title);
        }
        said.all
            .push_str("CI verifies it, and goes on from there.\n");
        Ok(Step::Stop)
    }

    /// Cherry-picks the tasks onto `main` in a worktree of the factory's own.
    fn build(&self, main: &str, tasks: &[Task]) -> Result<Built> {
        let path: PathBuf = self.git.root.join("target/factory/batch");
        let at = path.to_string_lossy().into_owned();
        self.git.run(&["worktree", "prune"])?;
        if path.exists() {
            // One left by a run cut short holds only what this one makes again.
            self.git
                .run(&["worktree", "remove", "--force", "--force", &at])?;
        }
        self.git
            .run(&["worktree", "add", "--quiet", "--detach", &at, main])?;
        let tree = Git::at(&path);
        let built = self.pick(&tree, main, tasks);
        self.git
            .run(&["worktree", "remove", "--force", "--force", &at])?;
        built
    }

    fn pick(&self, tree: &Git, main: &str, tasks: &[Task]) -> Result<Built> {
        let mut built = Built {
            tip: main.to_owned(),
            tasks: Vec::new(),
            back: Vec::new(),
        };
        for task in tasks {
            let commit = task.commit.as_deref().unwrap_or_default();
            if !tree.succeeds(&["cat-file", "-e", &format!("{commit}^{{commit}}")]) {
                self.git.needed_tip(&task.branch)?;
            }
            match pick_one(tree, main, commit) {
                Ok(()) => {
                    let tip = tree.run(&["rev-parse", "HEAD"])?;
                    if tip == built.tip {
                        built.back.push((
                            task.id,
                            "Its commits change nothing that is not on main or in the batch already.".to_owned(),
                        ));
                        continue;
                    }
                    built.tip = tip;
                    built.tasks.push(task.clone());
                }
                Err(why) => {
                    // There is none under way when it was refused before the first pick.
                    let _ = tree.run(&["cherry-pick", "--abort"]);
                    tree.run(&["reset", "--quiet", "--hard", &built.tip])?;
                    let with: Vec<String> = built
                        .tasks
                        .iter()
                        .map(|task| format!("{} (`{}`)", task.id, task.branch))
                        .collect();
                    let beside = if with.is_empty() {
                        String::new()
                    } else {
                        format!(
                            " It was put on main after tasks {}, so it may conflict with one of those, which land first.",
                            with.join(", ")
                        )
                    };
                    built.back.push((task.id, format!("{why}{beside}")));
                }
            }
        }
        Ok(built)
    }

    /// Closes the pull request of a batch that is over. That it stays open hurts nothing.
    pub fn close(&self, batch: Option<&Batch>, said: &mut String) {
        if let Some(batch) = batch
            && let Err(error) = self.github.close_pull(batch.pull)
        {
            let _ = writeln!(said, "Could not close #{}: {error}", batch.pull);
        }
    }
}

/// Puts what `commit` has and main has not onto the worktree's tip.
fn pick_one(tree: &Git, main: &str, commit: &str) -> Result<()> {
    let range = format!("{main}..{commit}");
    if !tree.run(&["rev-list", "--merges", &range])?.is_empty() {
        return Err("It has merge commits. Rebase it onto main.".to_owned());
    }
    for pick in tree.run(&["rev-list", "--reverse", &range])?.lines() {
        if tree.succeeds(&["cherry-pick", pick]) {
            continue;
        }
        let status = tree.run(&["status", "--porcelain", "--untracked-files=no"])?;
        let mut hard = Vec::new();
        for line in status.lines() {
            let (kind, path) = line.split_at_checked(3).unwrap_or((line, ""));
            match kind {
                "UU " | "AA " if generated(path) => {
                    tree.run(&["checkout", "--ours", "--", path])?;
                    tree.run(&["add", "--", path])?;
                }
                "UU " | "AA " if snapshot(path) => {
                    tree.run(&["checkout", "--theirs", "--", path])?;
                    tree.run(&["add", "--", path])?;
                }
                "UU " | "AA " | "DU " | "UD " | "AU " | "UA " | "DD " => hard.push(path),
                _ => {}
            }
        }
        if !hard.is_empty() {
            return Err(format!(
                "It conflicts in {}. Rebase it onto main.",
                hard.join(", ")
            ));
        }
        let step = if tree.succeeds(&["diff", "--cached", "--quiet"]) {
            "--skip"
        } else {
            "--continue"
        };
        tree.run(&["cherry-pick", step])?;
    }
    Ok(())
}

/// The packages, as `projects/p/crates/foo`, buck2 says an action failed in.
pub fn failed_packages(log: &str) -> BTreeSet<String> {
    log.lines()
        .filter_map(|line| {
            let label = line
                .split_once("Action failed: root//")
                .or_else(|| line.split_once("Failed to build 'root//"))?
                .1;
            Some(label.split_once(':')?.0.to_owned())
        })
        .collect()
}

/// What failed, as the log says it: from its first failure on.
fn excerpt(log: &str) -> String {
    const LINES: usize = 60;
    const LENGTH: usize = 300;
    let lines: Vec<&str> = log
        .lines()
        // GitHub puts the time before each line.
        .map(|line| {
            line.split_once("Z ")
                .filter(|(time, _)| time.len() < 32)
                .map_or(line, |(_, line)| line)
        })
        .collect();
    let first = lines
        .iter()
        .position(|line| line.contains("Action failed: "))
        .unwrap_or_else(|| lines.len().saturating_sub(LINES));
    let mut excerpt = String::new();
    for line in lines.iter().skip(first).take(LINES) {
        excerpt.extend(line.chars().take(LENGTH));
        excerpt.push('\n');
    }
    excerpt
}
