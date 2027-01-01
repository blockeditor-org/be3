use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
};

use super::{
    github::{Check, Failure},
    *,
};

static DIRECTORIES: AtomicU32 = AtomicU32::new(0);

/// GitHub without a network: pull requests, and what the test says CI found.
struct FakeGitHub {
    pulls: RefCell<Vec<(String, String)>>,
    closed: RefCell<Vec<u64>>,
    checks: RefCell<BTreeMap<String, Check>>,
    reruns: RefCell<Vec<u64>>,
    log: RefCell<String>,
    /// How often CI was had to run the factory, or why it cannot be.
    started: RefCell<Result<u32>>,
}

impl Default for FakeGitHub {
    fn default() -> Self {
        Self {
            pulls: RefCell::default(),
            closed: RefCell::default(),
            checks: RefCell::default(),
            reruns: RefCell::default(),
            log: RefCell::default(),
            started: RefCell::new(Ok(0)),
        }
    }
}

impl GitHub for FakeGitHub {
    fn url(&self) -> String {
        "https://github.com/o/r".to_owned()
    }

    fn open_pull(&self, branch: &str, _: &str, body: &str) -> Result<u64> {
        let mut pulls = self.pulls.borrow_mut();
        pulls.push((branch.to_owned(), body.to_owned()));
        Ok(pulls.len() as u64)
    }

    fn open_pull_of(&self, _: &str) -> Result<Option<u64>> {
        Ok(None)
    }

    fn close_pull(&self, pull: u64) -> Result<()> {
        self.closed.borrow_mut().push(pull);
        Ok(())
    }

    fn check(&self, _: &str, commit: &str) -> Result<Check> {
        Ok(self
            .checks
            .borrow()
            .get(commit)
            .cloned()
            .unwrap_or(Check::Pending))
    }

    fn rerun(&self, run: u64) -> Result<()> {
        self.reruns.borrow_mut().push(run);
        Ok(())
    }

    fn log(&self, _: u64) -> Result<String> {
        Ok(self.log.borrow().clone())
    }

    fn start(&self) -> Result<()> {
        let mut started = self.started.borrow_mut();
        *started = Ok(started.clone()? + 1);
        Ok(())
    }
}

/// An origin, the orchestrator's checkout and a builder's, `ada`, both joined.
struct World {
    directory: PathBuf,
    github: FakeGitHub,
    /// What every command said.
    said: RefCell<String>,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

impl World {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "factory-{}-{}",
            std::process::id(),
            DIRECTORIES.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let world = Self {
            directory,
            github: FakeGitHub::default(),
            said: RefCell::default(),
        };
        let top = Git::at(&world.directory);
        top.run(&["init", "--quiet", "--bare", "-b", "main", "origin"])
            .unwrap();
        for name in ["orchestrator", "ada", "ci"] {
            top.run(&["clone", "--quiet", "origin", name]).unwrap();
            let git = world.git(name);
            git.run(&["config", "user.name", name]).unwrap();
            git.run(&["config", "user.email", "agent@example.com"])
                .unwrap();
            git.run(&["switch", "--quiet", "-C", "main"]).unwrap();
        }
        world.write("orchestrator", "Cargo.lock", "one\n");
        world.write("orchestrator", "projects/p/crates/a/a.rs", "a\n");
        world.write("orchestrator", "projects/p/crates/b/b.rs", "b\n");
        world.commit("orchestrator", "main", "chore: start");
        world.ok("orchestrator", &["join", "orchestrator", "session_o"]);
        world.ok("ada", &["join", "ada", "session_a"]);
        world
    }

    fn git(&self, who: &str) -> Git {
        Git::at(&self.directory.join(who))
    }

    fn write(&self, who: &str, path: &str, text: &str) {
        let path = self.directory.join(who).join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn commit(&self, who: &str, branch: &str, message: &str) -> String {
        let git = self.git(who);
        git.run(&["add", "--all"]).unwrap();
        git.run(&["commit", "--quiet", "-m", message]).unwrap();
        git.run(&[
            "push",
            "--quiet",
            "origin",
            &format!("HEAD:refs/heads/{branch}"),
        ])
        .unwrap();
        git.run(&["rev-parse", "HEAD"]).unwrap()
    }

    fn command_at(&self, who: &str, arguments: &[&str], now: u64) -> Result<String> {
        let factory = Factory {
            git: self.git(who),
            github: &self.github,
            now,
            me: self.directory.join(format!("{who}-name")),
            ci: who == "ci",
        };
        let said = factory.command(arguments)?;
        self.said.borrow_mut().push_str(&said);
        Ok(said)
    }

    fn command(&self, who: &str, arguments: &[&str]) -> Result<String> {
        self.command_at(who, arguments, 1000)
    }

    fn ok(&self, who: &str, arguments: &[&str]) -> String {
        self.command(who, arguments).unwrap()
    }

    /// CI's run: what it leaves for the orchestrator.
    fn ci(&self) -> String {
        let path = self.directory.join("notices");
        self.ok("ci", &["ci", path.to_str().unwrap()]);
        std::fs::read_to_string(path).unwrap()
    }

    fn started(&self) -> u32 {
        self.github.started.borrow().clone().unwrap()
    }

    fn state(&self) -> State {
        self.git("orchestrator").state().unwrap().0
    }

    fn sheet(&self, text: &str) -> String {
        let path = self.directory.join("sheet");
        std::fs::write(&path, text).unwrap();
        path.to_str().unwrap().to_owned()
    }

    fn add(&self, text: &str) -> String {
        self.ok("orchestrator", &["tasks", "add", &self.sheet(text)])
    }

    /// Adds a task and has ada do it, writing `text` to `path`, up to its hand-in.
    fn hand_in(&self, title: &str, path: &str, text: &str) -> u64 {
        self.add(&format!("=== t: {title}\nbuilder: ada\n"));
        self.ok("ada", &["next"]);
        self.redo(path, text)
    }

    /// What ada is working on, done and handed in.
    fn redo(&self, path: &str, text: &str) -> u64 {
        let task = self.state().working("ada").unwrap().clone();
        let git = self.git("ada");
        git.run(&["fetch", "--quiet", "origin"]).unwrap();
        git.run(&[
            "switch",
            "--quiet",
            "--no-track",
            "-C",
            &task.branch,
            "origin/main",
        ])
        .unwrap();
        self.write("ada", path, text);
        git.run(&["add", "--all"]).unwrap();
        git.run(&["commit", "--quiet", "-m", &task.title]).unwrap();
        git.run(&["push", "--quiet", "--force", "origin", &task.branch])
            .unwrap();
        let id = task.id.to_string();
        self.ok("ada", &["review", &id, "pass"]);
        self.ok("ada", &["submit", "done"]);
        task.id
    }

    /// The tip of the batch CI is verifying.
    fn batch_tip(&self) -> String {
        let branch = self.state().batch.unwrap().branch;
        self.git("orchestrator").needed_tip(&branch).unwrap()
    }

    fn passes(&self) {
        let tip = self.batch_tip();
        self.github.checks.borrow_mut().insert(tip, Check::Passed);
    }

    fn fails(&self, again: bool) {
        let failure = Failure {
            run: 5,
            job: 6,
            again,
            url: "https://ci/5".to_owned(),
        };
        let tip = self.batch_tip();
        self.github
            .checks
            .borrow_mut()
            .insert(tip, Check::Failed(failure));
    }

    fn on_main(&self, path: &str) -> String {
        let git = self.git("orchestrator");
        let main = git.needed_tip("main").unwrap();
        git.run(&["show", &format!("{main}:{path}")]).unwrap()
    }
}

/// How often a command said to wake `session`.
fn woken(world: &World, session: &str) -> usize {
    let wake = format!("session_id {session} and message: Run: ");
    world.said.borrow().matches(&wake).count()
}

const A: &str = "projects/p/crates/a/a.rs";
const B: &str = "projects/p/crates/b/b.rs";

mod a_batch_is_made_again_when_main_moved;
mod a_batch_lands_as_ci_verified_it;
mod a_change_made_at_the_same_time_is_kept;
mod a_failure_is_tried_once_more_and_then_searched_for_its_task;
mod a_failure_nobody_is_to_blame_for_is_halved;
mod a_hand_in_is_passed_on_by_message_when_ci_cannot_be_started;
mod a_landing_cut_short_after_its_push_is_recorded_by_the_next_run;
mod a_sheet_changes_many_tasks_at_once;
mod a_sheet_that_makes_no_sense_changes_nothing;
mod a_state_of_another_version_is_refused;
mod a_task_moves_to_another_builder;
mod a_task_of_the_batch_that_is_held_ends_it;
mod a_task_that_conflicts_goes_back_and_the_rest_go_on;
mod ci_goes_on_by_itself_and_tells_the_orchestrator_only_what_needs_it;
mod ci_is_started_when_there_is_something_to_land;
mod generated_files_that_conflict_are_left_to_ci;
mod only_a_reviewed_commit_is_handed_in;
mod only_cis_run_on_the_batchs_own_pull_request_counts;
mod only_who_is_waiting_is_woken_and_once;
mod snapshots_ci_accepted_wait_for_approval;
mod the_batch_another_run_made_is_not_taken_for_the_one_that_landed;
mod the_repository_is_read_from_any_url_of_origin;
