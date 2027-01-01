//! `factory run`: lands the batch CI verified, or finds what broke it, and makes the next.
//! It waits for nothing: when CI has to run first it says so, and CI's last job wakes the
//! orchestrator.

use std::{
    collections::BTreeSet,
    fmt::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::{
    Factory, Result,
    git::Git,
    github::{Check, Failure},
    state::{Batch, ORCHESTRATOR, State, Task},
};

/// What `./scripts/buckify` writes: a conflict in one is settled by making it again.
fn generated(path: &str) -> bool {
    matches!(
        path,
        "Cargo.lock"
            | "projects/monorepo/buck/rust/lock.sha256"
            | "projects/monorepo/buck/rust/members.bzl"
            | "third-party/rust/crates.bzl"
            | "third-party/rust/downloads.bzl"
    ) || {
        let parts: Vec<&str> = path.split('/').collect();
        matches!(parts[..], ["projects", _, "crates", _, "PACKAGE"])
    }
}

/// Whether the file is an accepted snapshot in `commit`, which CI makes again and accepts.
fn snapshot(git: &Git, commit: &str, path: &str) -> bool {
    be_lib_snapshot_accept::package_of(Path::new(path)).is_some_and(|package| {
        git.succeeds(&[
            "cat-file",
            "-e",
            &format!("{commit}:{}/BUCK", package.display()),
        ])
    })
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
    pub fn run(&self) -> Result<String> {
        let mut said = String::new();
        loop {
            let (state, _) = self.git.state()?;
            if !state.members.contains_key(ORCHESTRATOR) {
                return Err("there is no orchestrator yet; run: ./scripts/factory help".to_owned());
            }
            let step = match &state.batch {
                Some(batch) => self.advance(&state, batch, &mut said)?,
                None => self.make(&state, &mut said)?,
            };
            if matches!(step, Step::Again) {
                continue;
            }
            // Handed in since the state was read: whoever did saw nobody waiting.
            let more = self.update("run: wait", |state| {
                let more = state.batch.is_none() && !state.ready().is_empty();
                if let Some(batch) = &mut state.batch {
                    batch.looked = self.now;
                }
                if let Some(member) = state.members.get_mut(ORCHESTRATOR) {
                    member.waiting = !more;
                }
                Ok(more)
            })?;
            said.push_str(&more.said);
            if !more.answer {
                return Ok(said);
            }
        }
    }

    fn advance(&self, state: &State, batch: &Batch, said: &mut String) -> Result<Step> {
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
                "CI is verifying batch {}: {pull}\nEnd your turn; a comment on your inbox wakes you when it is done.",
                batch.number
            );
            return Ok(Step::Stop);
        }
        match check {
            Check::Pending => Ok(Step::Stop),
            Check::Failed(failure) => self.failed(state, batch, &failure, said),
            Check::Passed => {
                let mut accepted: Vec<String> = self
                    .git
                    .changed(&batch.built, &head)?
                    .into_iter()
                    .filter(|path| snapshot(&self.git, &head, path))
                    .collect();
                if !accepted.is_empty() {
                    let left = self.left_out(state, batch)?;
                    accepted.retain(|path| !left.contains(path));
                }
                if !accepted.is_empty() && batch.approved.as_deref() != Some(&head) {
                    let _ = writeln!(
                        said,
                        "DECISION: batch {} passed, but CI accepted snapshots that no branch did. To see be3's before and after:\n  git fetch origin {} && git switch --detach FETCH_HEAD && ./scripts/buck run //projects/be3:changed -- --base {}",
                        batch.number, batch.branch, batch.built
                    );
                    for path in &accepted {
                        let _ = writeln!(said, "  {path}");
                    }
                    said.push_str("The batch has:\n");
                    for id in &batch.tasks {
                        let _ = writeln!(said, "  {id}: {}", state.task(*id)?.title);
                    }
                    said.push_str("Look at each, then either land them:\n  ./scripts/factory approve\nor send back the task that changed them, which lands the rest:\n  ./scripts/factory return ID WHY\nthen: ./scripts/factory run\n");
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
                self.git.run(&[
                    "push",
                    "--quiet",
                    "origin",
                    &format!("{head}:refs/heads/main"),
                ])?;
                self.landed(batch.number, &head, said)
            }
        }
    }

    fn landed(&self, number: u64, head: &str, said: &mut String) -> Result<Step> {
        let update = self.update("run: land", |state| Ok(state.land(number, head, self.now)))?;
        let _ = writeln!(said, "Batch {number} is on main:");
        for task in &update.answer {
            let _ = writeln!(said, "  {}: {}", task.id, task.title);
            for line in task.report.lines() {
                let _ = writeln!(said, "    {line}");
            }
        }
        let _ = writeln!(
            said,
            "CI builds the APK and starts it in the emulator: {}/commit/{head}/checks",
            self.github.url()
        );
        said.push_str(&update.said);
        Ok(Step::Again)
    }

    fn abandon(&self, number: u64, said: &mut String) -> Result<()> {
        let update = self.update("run: abandon the batch", |state| {
            Ok(state.batch.take_if(|batch| batch.number == number))
        })?;
        said.push_str(&update.said);
        self.close(update.answer.as_ref(), said);
        Ok(())
    }

    fn failed(
        &self,
        state: &State,
        batch: &Batch,
        failure: &Failure,
        said: &mut String,
    ) -> Result<Step> {
        let log = self.github.log(failure.job)?;
        let packages = failed_packages(&log);
        let mut blamed = BTreeSet::new();
        for id in &batch.tasks {
            let commit = self.commit(state.task(*id)?)?;
            if self.changed_by(batch, commit)?.iter().any(|path| {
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
                    "It fails CI's verification, rebased onto main and by itself: {}\nIf its change cannot have caused that, it is a flake: follow Flaky tests in projects/monorepo/guides/parallel_agents/protocol.md.\n\n{}",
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
            None => {
                let _ = writeln!(
                    said,
                    "Batch {} failed ({}). Fewer of its tasks are verified next, to find which broke it. If its log shows a flake, add a task for that.",
                    batch.number, failure.url
                );
            }
        }
        said.push_str(&update.said);
        self.close(Some(batch), said);
        Ok(Step::Again)
    }

    /// Makes a batch of what is ready and has CI verify it.
    fn make(&self, state: &State, said: &mut String) -> Result<Step> {
        let searched = &state.search;
        let mut state = state.clone();
        let ids = state.next_batch_tasks();
        if ids.is_empty() {
            said.push_str(
                "Nothing is ready to land.\nEnd your turn; you are woken when something is.\n",
            );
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
            said.push_str(&update.said);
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
        let inbox = state.inbox.ok_or("the orchestrator has not joined")?;
        // .github/workflows/ci.yml reads the inbox from the first line.
        let mut body = format!(
            "<!-- factory-inbox: {inbox} -->\nVerified as one and landed by `./scripts/factory run` (projects/monorepo/guides/parallel_agents.md). Merging it by hand is never needed.\n\n"
        );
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
            // One handed in meanwhile may have ended the search this batch is part of.
            if state.batch.is_some() || !still || state.search != *searched {
                return Ok(false);
            }
            state.batch = Some(batch.clone());
            state.search.clone_from(search);
            Ok(true)
        })?;
        said.push_str(&update.said);
        if !update.answer {
            self.close(Some(&batch), said);
            return Ok(Step::Again);
        }
        let _ = writeln!(said, "Batch {number}: {}/pull/{pull}", self.github.url());
        for task in &built.tasks {
            let _ = writeln!(said, "  {}: {}", task.id, task.title);
        }
        said.push_str(
            "End your turn; a comment on your inbox wakes you when CI has verified it.\n",
        );
        Ok(Step::Stop)
    }

    /// The commit a task was handed in at, which the checkout has from here on: another may have
    /// made the batch.
    fn commit<'a>(&self, task: &'a Task) -> Result<&'a str> {
        task.commit
            .as_deref()
            .filter(|commit| self.git.has(commit))
            .ok_or_else(|| format!("the commit task {} was handed in at is gone", task.id))
    }

    /// The files a task's commits change on top of main.
    fn changed_by(&self, batch: &Batch, commit: &str) -> Result<Vec<String>> {
        let from = self.git.run(&["merge-base", &batch.base, commit])?;
        self.git.changed(&from, commit)
    }

    /// The files a task of the batch changed otherwise than the batch has them: where one was a
    /// snapshot that conflicted (`pick_one`), what CI makes of it is that task's change.
    fn left_out(&self, state: &State, batch: &Batch) -> Result<BTreeSet<String>> {
        let mut left = BTreeSet::new();
        for id in &batch.tasks {
            let commit = self.commit(state.task(*id)?)?;
            let other = self.git.changed(&batch.built, commit)?;
            left.extend(
                self.changed_by(batch, commit)?
                    .into_iter()
                    .filter(|path| other.contains(path)),
            );
        }
        Ok(left)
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
        let mut regenerate = false;
        for task in tasks {
            let commit = self.commit(task)?;
            match pick_one(tree, main, commit) {
                Ok(again) => {
                    let tip = tree.run(&["rev-parse", "HEAD"])?;
                    if tip == built.tip && !again {
                        built.back.push((
                            task.id,
                            "Its commits change nothing but what is on main or in the batch already, and snapshots that conflict, which CI makes by itself. If nothing else is left of it, tell the orchestrator to drop it.".to_owned(),
                        ));
                        continue;
                    }
                    built.tip = tip;
                    built.tasks.push(task.clone());
                    regenerate |= again;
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
        if regenerate {
            script(tree, "buckify", &[])?;
            // Its daemon and relay would outlive the worktree.
            script(tree, "buck", &["kill"])?;
            tree.run(&["add", "--all"])?;
            if !tree.succeeds(&["diff", "--cached", "--quiet"]) {
                tree.run(&[
                    "commit",
                    "--quiet",
                    "-m",
                    "build: regenerate the crates' facts",
                ])?;
                built.tip = tree.run(&["rev-parse", "HEAD"])?;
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

/// Puts what `commit` has and main has not onto the worktree's tip. Answers whether generated
/// files have to be made again.
fn pick_one(tree: &Git, main: &str, commit: &str) -> Result<bool> {
    let range = format!("{main}..{commit}");
    if !tree.run(&["rev-list", "--merges", &range])?.is_empty() {
        return Err("It has merge commits. Rebase it onto main.".to_owned());
    }
    let mut regenerate = false;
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
                    regenerate = true;
                }
                // CI makes it again, so what is there already does until then. One that either
                // side deleted stays deleted.
                "UU " | "AA " | "AU " if snapshot(tree, "HEAD", path) => {
                    tree.run(&["checkout", "--ours", "--", path])?;
                    tree.run(&["add", "--", path])?;
                }
                "DU " | "UD " | "UA " | "DD " if snapshot(tree, "HEAD", path) => {
                    tree.run(&["rm", "--quiet", "--force", "--", path])?;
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
    Ok(regenerate)
}

fn script(tree: &Git, name: &str, arguments: &[&str]) -> Result<()> {
    let status = Command::new("sh")
        .arg(format!("scripts/{name}"))
        .args(arguments)
        .current_dir(&tree.root)
        .stdout(Stdio::null())
        .status()
        .map_err(|error| format!("scripts/{name}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("scripts/{name} failed in {}", tree.root.display()))
    }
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
pub fn excerpt(log: &str) -> String {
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
