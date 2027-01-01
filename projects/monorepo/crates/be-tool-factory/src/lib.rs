//! `./scripts/factory`: the queue, reviews and landing of the work many agents do at once
//! (projects/monorepo/guides/parallel_agents.md). Each command changes the state, a file on a
//! branch, and says what its caller does next, which may be to send the message that wakes whoever
//! was waiting for that. None waits for anything.

mod changed;
mod git;
mod github;
mod pictures;
mod run;
mod sheet;
mod state;
#[cfg(test)]
mod tests;

use std::{
    fmt::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use git::Git;
use github::{Gh, GitHub};
use pictures::{Gallery, Previews};
use state::{Member, ORCHESTRATOR, Pictures, Review, Stage, State, Task};

pub type Result<T> = std::result::Result<T, String>;

const HELP: &str = "\
./scripts/factory COMMAND (projects/monorepo/guides/parallel_agents.md)

Anyone:
  status                    who does what, what is in the batch, and what landed
  show ID                   one task, whole
  join NAME SESSION         join as the builder NAME, or as `orchestrator`, from this machine; a subagent
                            joins from its own worktree, with its agent's id

The orchestrator:
  tasks                     the open tasks as a sheet to edit
  tasks add FILE            add a sheet's tasks to the end of the queue
  tasks apply FILE          make an edited sheet's changes
  run                       land the batch if it passed, and make the next
  approve                   land the snapshots CI accepted in this batch
  return ID WHY             send a task back to its builder
  ready ID                  land a task's branch as it is, whatever its review said
  leave NAME                a builder is gone: what it had goes to the others

A builder:
  next                      the task to work on
  pictures PICTURE...       what the task it works on changed, as people see it, in place of any before:
                            'PAINTING[#FRAME]: WHAT TO LOOK AT', a painting by its path, drawn as it was at the
                            merge base and as it is on the branch, or '[BEFORE.png] AFTER.png: WHAT TO LOOK AT'.
                            Anyone can see them
  review ID pass|fail NOTES its reviewer's verdict on the branch as pushed
  branch NAME               the task it works on is now on the pushed branch NAME
  submit REPORT             hand in the task it works on, once the fixes and the tests of what its
                            branch changed build, in the worktree that has the branch checked out

WHY, NOTES and REPORT are the text itself, not a file's name, and do not begin with --.
FILE may be - for standard input.
";

/// How long a task may be worked on without a push before `status` calls it stuck.
const STUCK: u64 = 3 * 60 * 60;

struct Factory<'a> {
    git: Git,
    github: &'a dyn GitHub,
    gallery: &'a dyn Gallery,
    /// Seconds since 1970.
    now: u64,
    /// The file that says who this machine's agent is.
    me: PathBuf,
}

/// A change to the state that was made.
struct Update<T> {
    answer: T,
    /// Whom it could not wake, and what to do about that.
    said: String,
}

pub fn main(arguments: &[String]) -> Result<String> {
    let git = Git::here()?;
    let github = Gh::of(&git.run(&["remote", "get-url", "origin"])?)?;
    let home = std::env::var_os("HOME").ok_or("HOME is not set")?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    Factory {
        git,
        github: &github,
        gallery: &Previews,
        now,
        me: PathBuf::from(home).join(".config/be3/factory-name"),
    }
    .command(&arguments)
}

impl Factory<'_> {
    fn command(&self, arguments: &[&str]) -> Result<String> {
        match arguments {
            [] | ["help" | "--help"] => Ok(HELP.to_owned()),
            ["status"] => self.status(),
            ["show", id] => self.show(number(id)?),
            ["join", name, session] => self.join(name, &text(&[session])?),
            ["tasks"] => {
                let (state, tip) = self.git.state()?;
                Ok(sheet::write(&state, tip.as_deref().unwrap_or("none")))
            }
            ["tasks", "add", file] => self.tasks(&read(file)?, false),
            ["tasks", "apply", file] => self.tasks(&read(file)?, true),
            ["run"] => self.run(),
            ["approve"] => self.approve(),
            ["return", id, why @ ..] if !why.is_empty() => self.send_back(number(id)?, &text(why)?),
            ["ready", id] => self.ready(number(id)?),
            ["leave", name] => {
                let update = self.update(&format!("leave {name}"), |state| {
                    state.leave(name, self.now)
                })?;
                Ok(format!("{name} is gone.\n{}", update.said))
            }
            ["next"] => self.next(),
            ["review", id, "pass", notes @ ..] => self.review(number(id)?, true, &text(notes)?),
            ["review", id, "fail", notes @ ..] if !notes.is_empty() => {
                self.review(number(id)?, false, &text(notes)?)
            }
            ["branch", name] => self.branch(name),
            ["pictures", pictures @ ..] => self.pictures(pictures),
            ["submit", report @ ..] if !report.is_empty() => self.submit(&text(report)?),
            _ => Err(format!("{:?} is no command\n\n{HELP}", arguments.join(" "))),
        }
    }

    /// Changes the state, and says how to wake whoever was waiting for it. A comment on a pull
    /// request would not do: a session is not told of those posted as the person it works for.
    fn update<T>(
        &self,
        message: &str,
        mut change: impl FnMut(&mut State) -> Result<T>,
    ) -> Result<Update<T>> {
        let me = self.name().ok();
        let (answer, said) = self.git.update(message, |state| {
            let answer = change(state)?;
            let said = state
                .wake(self.now)
                .iter()
                // Whoever runs this is awake.
                .filter(|name| me.as_ref() != Some(name))
                .filter_map(|name| {
                    let command = if name == ORCHESTRATOR { "run" } else { "next" };
                    let text = format!("Run: ./scripts/factory {command}");
                    state.message(me.as_deref(), name, &text)
                })
                .collect();
            Ok((answer, said))
        })?;
        Ok(Update { answer, said })
    }

    /// The file that says who the agent of this worktree is, where it is a subagent, which shares its
    /// machine.
    fn subagent(&self) -> Result<PathBuf> {
        let path = self.git.run(&["rev-parse", "--git-path", "factory-name"])?;
        Ok(self.git.root.join(path))
    }

    fn name(&self) -> Result<String> {
        std::fs::read_to_string(self.subagent()?)
            .or_else(|_| std::fs::read_to_string(&self.me))
            .map(|name| name.trim().to_owned())
            .map_err(|_| {
                "this machine's agent has not joined; run: ./scripts/factory join NAME SESSION"
                    .to_owned()
            })
    }

    fn join(&self, name: &str, session: &str) -> Result<String> {
        let plain =
            |letter: char| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-';
        if name.is_empty() || !name.chars().all(plain) {
            return Err("a name is lowercase letters, digits and dashes".to_owned());
        }
        let (state, _) = self.git.state()?;
        let inbox = match state.inbox {
            None if name == ORCHESTRATOR => Some(self.open_inbox()?),
            inbox => inbox,
        };
        let member = Member {
            session: session.to_owned(),
            waiting: false,
        };
        let file = match member.is_subagent() {
            true => self.subagent()?,
            false => self.me.clone(),
        };
        let update = self.update(&format!("join {name}"), |state| {
            state.inbox = state.inbox.or(inbox);
            state.members.insert(name.to_owned(), member.clone());
            Ok(())
        })?;
        let write = || {
            std::fs::create_dir_all(file.parent()?).ok()?;
            std::fs::write(&file, name).ok()
        };
        write().ok_or_else(|| format!("could not write {}", file.display()))?;
        Ok(match inbox.filter(|_| name == ORCHESTRATOR) {
            Some(inbox) => format!(
                "You are {name}. Subscribe to pull request #{inbox} with subscribe_pr_activity: a comment of CI's there says that it is done with a batch.\n{}Then run: ./scripts/factory run\n",
                update.said
            ),
            None => format!(
                "You are {name}.\n{}Now run: ./scripts/factory next\n",
                update.said
            ),
        })
    }

    /// The orchestrator's: a pull request of one empty commit, for its comments alone.
    fn open_inbox(&self) -> Result<u64> {
        let branch = "factory/inbox/orchestrator";
        // One is there when joining was cut short.
        if self.git.tip(branch)?.is_none() {
            let main = self.git.needed_tip("main")?;
            let commit = self.git.run(&[
                "commit-tree",
                &format!("{main}^{{tree}}"),
                "-p",
                &main,
                "-m",
                "chore: the factory's inbox",
            ])?;
            self.git.run(&[
                "push",
                "--quiet",
                "origin",
                &format!("{commit}:refs/heads/{branch}"),
            ])?;
        }
        if let Some(pull) = self.github.open_pull_of(branch)? {
            return Ok(pull);
        }
        self.github.open_pull(
            branch,
            "Factory inbox",
            "CI's comments here wake the orchestrating agent (projects/monorepo/guides/parallel_agents.md). It is never merged, and closing it leaves finished batches unseen.",
        )
    }

    fn status(&self) -> Result<String> {
        let (state, _) = self.git.state()?;
        let mut said = String::new();
        let age = |since: u64| {
            let minutes = self.now.saturating_sub(since) / 60;
            if minutes < 120 {
                format!("{minutes} min")
            } else {
                format!("{} h", minutes / 60)
            }
        };
        said.push_str("Agents:\n");
        for (name, member) in &state.members {
            let work = state.working(name).ok();
            let doing = match work {
                Some(task) => format!("works on {}", task.id),
                None if member.waiting => "waits".to_owned(),
                None if name == ORCHESTRATOR => "is awake".to_owned(),
                None => "is awake with NO TASK: if it is not between two, it never got its message; send it `Run: ./scripts/factory next`".to_owned(),
            };
            let _ = writeln!(said, "  {name} {doing} ({})", member.session);
        }
        if let Some(batch) = &state.batch {
            let ids: Vec<String> = batch.tasks.iter().map(u64::to_string).collect();
            let _ = writeln!(
                said,
                "Batch {}, for {}: tasks {} in {}/pull/{}",
                batch.number,
                age(batch.since),
                ids.join(", "),
                self.github.url(),
                batch.pull
            );
        }
        if let Some(search) = &state.search {
            let ids: Vec<String> = search.suspects.iter().map(u64::to_string).collect();
            let _ = writeln!(said, "One of tasks {} broke a batch.", ids.join(", "));
        }
        said.push_str("Tasks, most urgent first:\n");
        for task in &state.tasks {
            let _ = write!(
                said,
                "  {}: {} [{}, {}",
                task.id,
                task.title,
                sheet::stage(task.stage),
                age(task.since)
            );
            if let Some(builder) = &task.builder {
                let _ = write!(said, ", {builder}");
            }
            if let Some(plan) = &task.plan {
                let _ = write!(said, ", plan {plan}");
            }
            let waits: Vec<String> = task
                .after
                .iter()
                .filter(|id| state.is_open(**id))
                .map(u64::to_string)
                .collect();
            if !waits.is_empty() {
                let _ = write!(said, ", after {}", waits.join(", "));
            }
            if let Some(hold) = &task.hold {
                let _ = write!(said, ", held: {hold}");
            }
            if task.no_review {
                said.push_str(", no review");
            }
            said.push(']');
            if task.stage == Stage::Working && self.quiet_for(task)? > STUCK {
                said.push_str(" STUCK: nothing pushed for hours; ask its builder, or `leave` it");
            }
            said.push('\n');
        }
        said.push_str("Landed last:\n");
        for landed in state.landed.iter().rev().take(10) {
            let _ = writeln!(
                said,
                "  {}: {} (batch {}, {} ago)",
                landed.id,
                landed.title,
                landed.batch,
                age(landed.at)
            );
        }
        Ok(said)
    }

    /// How long ago a task was begun or its branch last committed to.
    fn quiet_for(&self, task: &Task) -> Result<u64> {
        let quiet = self.now.saturating_sub(task.since);
        if quiet <= STUCK {
            return Ok(quiet);
        }
        let Some(tip) = self.git.tip(&task.branch)? else {
            return Ok(quiet);
        };
        let committed = self.git.run(&["show", "-s", "--format=%ct", &tip])?;
        let committed = committed.parse().map_err(|_| "git gave no time")?;
        Ok(quiet.min(self.now.saturating_sub(committed)))
    }

    fn show(&self, id: u64) -> Result<String> {
        let (state, _) = self.git.state()?;
        Ok(describe(&state, state.task(id)?))
    }

    fn tasks(&self, text: &str, whole: bool) -> Result<String> {
        let base = match (whole, sheet::revision(text)) {
            (false, _) => None,
            (true, Some("none")) => Some(State::default()),
            (true, Some(revision)) => Some(self.git.state_at(revision)?),
            (true, None) => {
                return Err("the sheet has lost its `# revision:` line; write it again with: ./scripts/factory tasks".to_owned());
            }
        };
        let me = self.name().ok();
        let update = self.update("tasks", |state| {
            let applied = sheet::apply(text, base.as_ref(), state, self.now)?;
            for (id, why) in &applied.ready {
                let commit = self.git.needed_tip(&state.task(*id)?.branch)?;
                state.land_as_is(*id, &commit, why, self.now)?;
            }
            let tell: String = applied
                .tell
                .iter()
                .filter_map(|(name, text)| state.message(me.as_deref(), name, text))
                .collect();
            Ok((applied, tell))
        })?;
        let (applied, tell) = update.answer;
        let mut said = applied.said.join("\n");
        said.push('\n');
        said.push_str(&update.said);
        said.push_str(&tell);
        if !applied.ready.is_empty() {
            said.push_str("Now run: ./scripts/factory run\n");
        }
        self.over(applied.abandoned.as_ref(), &mut said);
        Ok(said)
    }

    /// Says what to do about a batch that a command ended.
    fn over(&self, batch: Option<&state::Batch>, said: &mut String) {
        if let Some(batch) = batch {
            self.close(Some(batch), said);
            let _ = writeln!(
                said,
                "It was in batch {}, which is over. Make the next one without it: ./scripts/factory run",
                batch.number
            );
        }
    }

    fn approve(&self) -> Result<String> {
        let (state, _) = self.git.state()?;
        let batch = state.batch.ok_or("there is no batch")?;
        let head = self.git.needed_tip(&batch.branch)?;
        let update =
            self.update(
                &format!("approve batch {}", batch.number),
                |state| match &mut state.batch {
                    Some(now) if now.number == batch.number => {
                        now.approved = Some(head.clone());
                        Ok(())
                    }
                    _ => Err("the batch is over".to_owned()),
                },
            )?;
        Ok(format!(
            "Approved. Now run: ./scripts/factory run\n{}",
            update.said
        ))
    }

    fn send_back(&self, id: u64, why: &str) -> Result<String> {
        let me = self.name().ok();
        let update = self.update(&format!("return {id}"), |state| {
            let working = state.task(id)?.stage == Stage::Working;
            let builder = state.task(id)?.builder.clone().filter(|_| working);
            let text = format!(
                "Task {id} came back with a comment. Finish the step you are on, then run: ./scripts/factory next"
            );
            let tell = builder.and_then(|name| state.message(me.as_deref(), &name, &text));
            let batch = state.send_back(id, why, self.now)?;
            // The orchestrator judged the change itself, over its review.
            state.task_mut(id)?.review = None;
            Ok((batch, tell.unwrap_or_default()))
        })?;
        let (batch, tell) = update.answer;
        let mut said = format!("Sent task {id} back.\n{}{tell}", update.said);
        self.over(batch.as_ref(), &mut said);
        Ok(said)
    }

    fn ready(&self, id: u64) -> Result<String> {
        let (state, _) = self.git.state()?;
        let commit = self.git.needed_tip(&state.task(id)?.branch)?;
        let update = self.update(&format!("ready {id}"), |state| {
            if state
                .batch
                .as_ref()
                .is_some_and(|batch| batch.tasks.contains(&id))
            {
                return Err(format!("task {id} is in the batch already"));
            }
            self.end_search(state, id, &commit)?;
            state.land_as_is(id, &commit, "The orchestrator's word.", self.now)
        })?;
        Ok(format!(
            "Task {id} lands as it is at {commit}. Now run: ./scripts/factory run\n{}",
            update.said
        ))
    }

    /// Ends the search for what broke a batch where `commit` mends one of its tasks: that one was it,
    /// as far as anybody knows, so the others are suspects no longer. A rebase alone mends nothing.
    fn end_search(&self, state: &mut State, id: u64, commit: &str) -> Result<()> {
        let failed = state
            .search
            .as_ref()
            .and_then(|search| search.batch.get(&id));
        if let Some(failed) = failed
            && failed != commit
            && !self.git.same_change(failed, commit)?
        {
            state.search = None;
        }
        Ok(())
    }

    fn next(&self) -> Result<String> {
        let name = self.name()?;
        let update = self.update(&format!("next for {name}"), |state| {
            let had = state.working(&name).ok().map(|task| task.id);
            let Some(next) = state.next(&name, self.now)? else {
                return Ok(None);
            };
            let aside = had.filter(|had| *had != next);
            let task = state.task(next)?;
            Ok(Some((task.clone(), describe(state, task), aside)))
        })?;
        let Some((task, described, aside)) = update.answer else {
            return Ok(format!(
                "No task is ready for you. End your turn; a message wakes you when one is.\n{}",
                update.said
            ));
        };
        let branch = &task.branch;
        let start = if self.git.tip(branch)?.is_some() {
            format!(
                "Its branch has work on it. Go on from there, rebased onto main if it conflicts:\n  git fetch origin main {branch} && git switch -C {branch} origin/{branch}"
            )
        } else {
            format!(
                "Start its branch from main's tip:\n  git fetch origin main && git switch --no-track -C {branch} origin/main"
            )
        };
        let aside = aside.map_or_else(String::new, |aside| {
            format!(
                "Task {aside} went back to the queue as it is, and comes again after this one. Commit and push what you have of it first.\n\n"
            )
        });
        let unless = match &task.review {
            Some(review) if review.passed => " (not if you only rebase it)",
            _ => "",
        };
        let review = match task.no_review {
            true => "It takes no review. When it is done and pushed:".to_owned(),
            false => format!(
                "When it is done and pushed, have it reviewed by a new subagent{unless}, with this and nothing else as its prompt:\n  Review task {} as projects/monorepo/guides/parallel_agents/reviewer.md says.\nThen:",
                task.id
            ),
        };
        Ok(format!(
            "{described}\n{aside}{start}\n\n{review} ./scripts/factory submit REPORT\n{}",
            update.said
        ))
    }

    fn review(&self, id: u64, passed: bool, notes: &str) -> Result<String> {
        let (state, _) = self.git.state()?;
        let commit = self.git.needed_tip(&state.task(id)?.branch)?;
        let update = self.update(&format!("review {id}"), |state| {
            let task = state.task_mut(id)?;
            if task.stage != Stage::Working {
                let first = match task.stage {
                    Stage::Submitted => format!("the orchestrator runs ./scripts/factory return {id} WHY, and "),
                    _ => String::new(),
                };
                return Err(format!(
                    "nothing was recorded: task {id} is {}, and nobody works on it. First {first}its builder runs ./scripts/factory next; once that gives it task {id}, review it again",
                    sheet::stage(task.stage)
                ));
            }
            task.review = Some(Review {
                commit: commit.clone(),
                passed,
                notes: notes.to_owned(),
            });
            Ok(())
        })?;
        let verdict = if passed { "passed" } else { "failed" };
        Ok(format!(
            "Task {id} {verdict} review at {commit}.\n{}",
            update.said
        ))
    }

    /// The review goes with the task: whether it still holds is a matter of the commit.
    fn branch(&self, branch: &str) -> Result<String> {
        let name = self.name()?;
        let tip = self.git.needed_tip(branch)?;
        let update = self.update(&format!("branch {branch} for {name}"), |state| {
            let id = state.working(&name)?.id;
            if let Some(other) = state
                .tasks
                .iter()
                .find(|task| task.id != id && task.branch == branch)
            {
                return Err(format!("{branch} is task {}'s", other.id));
            }
            state.task_mut(id)?.branch = branch.to_owned();
            Ok(id)
        })?;
        Ok(format!(
            "Task {} is on {branch} now, at {tip}.\n{}",
            update.answer, update.said
        ))
    }

    /// The worktree that has `branch` checked out at its `tip`, where what it changed is built, and
    /// the commit it left main at.
    fn checkout_of(&self, branch: &str, tip: &str) -> Result<(Git, String)> {
        let checkout = self.git.clean_worktree_at(tip).map_err(|why| {
            format!("{why}; what {branch} changed is built where it is checked out")
        })?;
        let main = self.git.needed_tip("main")?;
        Ok((checkout, self.git.run(&["merge-base", &main, tip])?))
    }

    fn pictures(&self, pictures: &[&str]) -> Result<String> {
        let name = self.name()?;
        let (state, _) = self.git.state()?;
        let task = state.working(&name)?;
        let (id, branch) = (task.id, task.branch.clone());
        let tip = self.git.needed_tip(&branch)?;
        let (checkout, base) = self.checkout_of(&branch, &tip)?;
        let shown = pictures::take(&checkout, &base, pictures, self.gallery)?;
        let pictures = Pictures {
            at: self.now,
            shown,
        };
        let said = describe_pictures(&pictures);
        let pictures = Some(pictures).filter(|pictures| !pictures.shown.is_empty());
        let update = self.update(&format!("pictures of {id}"), |state| {
            if state.working(&name)?.id != id {
                return Err(format!("{name} no longer works on task {id}"));
            }
            state.task_mut(id)?.pictures.clone_from(&pictures);
            Ok(())
        })?;
        Ok(format!(
            "Task {id} has {} pictures. Look at each.\n{said}{}",
            pictures.map_or(0, |pictures| pictures.shown.len()),
            update.said
        ))
    }

    fn submit(&self, report: &str) -> Result<String> {
        let name = self.name()?;
        let (state, _) = self.git.state()?;
        let task = state.working(&name)?;
        let (id, branch) = (task.id, task.branch.clone());
        let tip = self.git.needed_tip(&branch)?;
        let local = format!("refs/heads/{branch}");
        if let Ok(local) = self.git.run(&["rev-parse", "--verify", "--quiet", &local])
            && local != tip
        {
            return Err(format!(
                "{branch} is at {local} here and at {tip} on origin; push it, and have it reviewed"
            ));
        }
        let reviewed = task.review.as_ref().map(|review| review.commit.clone());
        let same = match &reviewed {
            Some(reviewed) => *reviewed != tip && self.git.same_change(reviewed, &tip)?,
            None => false,
        };
        let hand_in = |state: &mut State| {
            if state.working(&name)?.id != id {
                return Err(format!("{name} no longer works on task {id}"));
            }
            // A rebase alone needs no new review.
            if let Some(review) = &mut state.task_mut(id)?.review
                && same
                && Some(&review.commit) == reviewed.as_ref()
            {
                review.commit.clone_from(&tip);
            }
            self.end_search(state, id, &tip)?;
            state.submit(id, &tip, report, self.now)
        };
        // What is refused anyway is so before the build, which may take minutes.
        hand_in(&mut state.clone())?;
        let (checkout, base) = self.checkout_of(&branch, &tip)?;
        changed::builds(&checkout, &base)?;

        let update = self.update(&format!("submit {id}"), hand_in)?;
        Ok(format!(
            "Handed in task {id}.\n{}Now run: ./scripts/factory next\n",
            update.said
        ))
    }
}

fn describe(state: &State, task: &Task) -> String {
    let mut said = format!(
        "Task {}: {}\n[{}, branch {}",
        task.id,
        task.title,
        sheet::stage(task.stage),
        task.branch
    );
    if let Some(builder) = &task.builder {
        let _ = write!(said, ", {builder}");
    }
    if let Some(hold) = &task.hold {
        let _ = write!(said, ", held: {hold}");
    }
    if task.no_review {
        said.push_str(", no review");
    }
    said.push_str("]\n");
    if !task.body.is_empty() {
        let _ = writeln!(said, "\n{}", task.body);
    }
    if let Some((plan, note)) = state.plan(task) {
        let _ = writeln!(
            said,
            "\nIt is a step of the plan {plan}, whose tasks share this:\n{note}"
        );
    }
    if let Some(why) = &task.returned {
        let _ = writeln!(said, "\nIt came back:\n{why}");
    }
    if let Some(review) = &task.review {
        let verdict = if review.passed { "passed" } else { "failed" };
        let _ = writeln!(
            said,
            "\nReview of {}: {verdict}. {}",
            review.commit, review.notes
        );
    }
    if !task.report.is_empty() {
        let _ = writeln!(said, "\nIts builder's report:\n{}", task.report);
    }
    if let Some(pictures) = &task.pictures {
        let _ = write!(said, "\nIts pictures:\n{}", describe_pictures(pictures));
    }
    said
}

fn describe_pictures(pictures: &Pictures) -> String {
    let mut said = String::new();
    for picture in &pictures.shown {
        let _ = writeln!(said, "{}", picture.says);
        if let Some(before) = &picture.before {
            let _ = writeln!(said, "  before {}", before.url);
        }
        let _ = writeln!(said, "  after  {}", picture.after.url);
    }
    said
}

/// The words a command keeps as they are. Ones that begin as an option does were not meant as text:
/// `submit --help` would hand the task in. Nor was a file's name: others can't read the file.
fn text(words: &[&str]) -> Result<String> {
    let text = words.join(" ");
    if text.trim_start().starts_with("--") {
        return Err(format!(
            "{text:?} begins with --, so it is no text\n\n{HELP}"
        ));
    }
    if is_file_name(text.trim()) {
        return Err(format!(
            "{text:?} is a file's name, and nobody else can read the file. Give what it says instead, as \"$(cat {})\"",
            text.trim()
        ));
    }
    Ok(text)
}

fn is_file_name(text: &str) -> bool {
    let path = Path::new(text);
    let ends_as_one = path.extension().is_some_and(|end| {
        (1..=4).contains(&end.len())
            && end
                .to_string_lossy()
                .chars()
                .all(|letter| letter.is_ascii_alphabetic())
    });
    let begins_as_one = ["/", "./", "../", "~/"]
        .iter()
        .any(|start| text.starts_with(start));
    path.is_file() || (!text.contains(char::is_whitespace) && (begins_as_one || ends_as_one))
}

fn number(id: &str) -> Result<u64> {
    id.parse()
        .map_err(|_| format!("{id:?} is no task's number"))
}

fn read(file: &str) -> Result<String> {
    if file == "-" {
        std::io::read_to_string(std::io::stdin())
    } else {
        std::fs::read_to_string(file)
    }
    .map_err(|error| format!("{file}: {error}"))
}
