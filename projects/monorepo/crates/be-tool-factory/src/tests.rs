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
#[derive(Default)]
struct FakeGitHub {
    pulls: RefCell<Vec<(String, String)>>,
    closed: RefCell<Vec<u64>>,
    checks: RefCell<BTreeMap<String, Check>>,
    log: RefCell<String>,
    /// What another does while the next pull request is opened.
    meanwhile: RefCell<Option<Box<dyn FnOnce()>>>,
}

impl GitHub for FakeGitHub {
    fn url(&self) -> String {
        "https://github.com/o/r".to_owned()
    }

    fn open_pull(&self, branch: &str, _: &str, body: &str) -> Result<u64> {
        if let Some(meanwhile) = self.meanwhile.take() {
            meanwhile();
        }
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

    fn log(&self, _: u64) -> Result<String> {
        Ok(self.log.borrow().clone())
    }
}

/// Keeps what it is given, by number.
#[derive(Default)]
struct FakeGallery {
    kept: RefCell<Vec<Vec<u8>>>,
}

impl Gallery for FakeGallery {
    fn keep(&self, image: &[u8]) -> Result<String> {
        let mut kept = self.kept.borrow_mut();
        kept.push(image.to_owned());
        Ok(format!("https://pictures/{}", kept.len()))
    }
}

/// An origin, the orchestrator's checkout and a builder's, `ada`, both joined.
struct World {
    directory: PathBuf,
    github: FakeGitHub,
    gallery: FakeGallery,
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
            gallery: FakeGallery::default(),
            said: RefCell::default(),
        };
        let top = Git::at(&world.directory);
        top.run(&["init", "--quiet", "--bare", "-b", "main", "origin"])
            .unwrap();
        for name in ["orchestrator", "ada"] {
            world.checkout(name);
        }
        world.write("orchestrator", "Cargo.lock", "one\n");
        world.write("orchestrator", "projects/p/crates/a/a.rs", "a\n");
        world.write("orchestrator", "projects/p/crates/b/b.rs", "b\n");
        world.write("orchestrator", "projects/p/crates/a/BUCK", "");
        world.write("orchestrator", PAINTING, "painted\n");
        world.write("orchestrator", "scripts/buck", "exit 0\n");
        world.write(
            "orchestrator",
            "scripts/buckify",
            "echo made > Cargo.lock\n",
        );
        world.commit("orchestrator", "main", "chore: start");
        world.ok("orchestrator", &["join", "orchestrator", "session_o"]);
        world.ok("ada", &["join", "ada", "session_a"]);
        world
    }

    /// A checkout of origin that has fetched nothing yet.
    fn checkout(&self, who: &str) -> Git {
        Git::at(&self.directory)
            .run(&["init", "--quiet", "-b", "main", who])
            .unwrap();
        let git = self.git(who);
        for arguments in [
            ["remote", "add", "origin", "../origin"].as_slice(),
            &["config", "user.name", who],
            &["config", "user.email", "agent@example.com"],
        ] {
            git.run(arguments).unwrap();
        }
        git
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
            gallery: &self.gallery,
            now,
            me: self.directory.join(format!("{who}-name")),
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
        self.hand_in_all(title, &[(path, Some(text))])
    }

    /// What ada is working on, done and handed in.
    fn redo(&self, path: &str, text: &str) -> u64 {
        self.redo_all(&[(path, Some(text))])
    }

    /// Adds a task and has ada do it, writing the files or deleting those without a text, up to
    /// its hand-in.
    fn hand_in_all(&self, title: &str, files: &[(&str, Option<&str>)]) -> u64 {
        self.add(&format!("=== t: {title}\nbuilder: ada\n"));
        self.ok("ada", &["next"]);
        self.redo_all(files)
    }

    fn redo_all(&self, files: &[(&str, Option<&str>)]) -> u64 {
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
        for (path, text) in files {
            match text {
                Some(text) => self.write("ada", path, text),
                None => std::fs::remove_file(self.directory.join("ada").join(path)).unwrap(),
            }
        }
        git.run(&["add", "--all"]).unwrap();
        git.run(&["commit", "--quiet", "-m", &task.title]).unwrap();
        git.run(&["push", "--quiet", "--force", "origin", &task.branch])
            .unwrap();
        let id = task.id.to_string();
        self.ok("ada", &["review", &id, "pass"]);
        self.ok("ada", &["submit", "done"]);
        task.id
    }

    /// CI's autofixes of the batch, which write these files.
    fn ci_writes(&self, files: &[(&str, &str)]) {
        let git = self.git("orchestrator");
        let tip = self.batch_tip();
        git.run(&["switch", "--quiet", "--detach", &tip]).unwrap();
        for (path, text) in files {
            self.write("orchestrator", path, text);
        }
        let branch = self.state().batch.unwrap().branch;
        let message = "style: apply the fixes from ./scripts/verify";
        self.commit("orchestrator", &branch, message);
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

    fn fails(&self) {
        let failure = Failure {
            job: 6,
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
const PAINTING: &str = "projects/p/crates/a/snapshots/a.paint";

mod a_batch_is_made_again_when_main_moved;
mod a_batch_lands_as_ci_verified_it;
mod a_builder_moves_its_task_to_another_branch;
mod a_builder_takes_up_a_returned_task_first;
mod a_change_made_at_the_same_time_is_kept;
mod a_cure_handed_in_while_a_batch_is_made_ends_the_search;
mod a_cured_task_ends_the_search;
mod a_failure_is_searched_for_its_task;
mod a_failure_nobody_is_to_blame_for_is_halved;
mod a_files_name_is_no_report;
mod a_flake_costs_no_second_review;
mod a_hand_in_wakes_an_orchestrator_with_nothing_to_land;
mod a_landing_cut_short_after_its_push_is_recorded_by_the_next_run;
mod a_picture_says_what_to_draw_and_what_to_look_at;
mod a_plan_goes_with_its_last_task;
mod a_plans_tasks_share_its_note;
mod a_rebase_cures_nothing;
mod a_review_is_of_what_the_task_said;
mod a_sheet_changes_many_tasks_at_once;
mod a_sheet_that_makes_no_sense_changes_nothing;
mod a_snapshot_deleted_on_one_side_stays_deleted;
mod a_state_of_another_version_is_refused;
mod a_subagent_is_a_member_like_any_other;
mod a_task_added_as_ready_wakes_nobody;
mod a_task_may_take_no_review;
mod a_task_moves_to_another_builder;
mod a_task_of_nothing_but_conflicting_snapshots_goes_back;
mod a_task_of_the_batch_that_is_held_ends_it;
mod a_task_that_conflicts_goes_back_and_the_rest_go_on;
mod a_task_that_conflicts_in_more_than_snapshots_goes_back;
mod generated_files_that_conflict_are_made_again;
mod names_are_told_apart_by_what_breaks_their_users;
mod nothing_is_recorded_of_a_task_nobody_works_on;
mod only_a_reviewed_commit_is_handed_in;
mod only_cis_run_on_the_batchs_own_pull_request_counts;
mod only_the_jobs_that_matter_are_waited_for;
mod only_who_is_waiting_is_woken_and_once;
mod pictures_show_what_a_task_changed_and_stay_once_it_landed;
mod snapshots_ci_accepted_wait_for_approval;
mod snapshots_that_conflict_are_left_to_ci;
mod tasks_that_came_back_are_taken_up_one_after_another;
mod text_that_begins_as_an_option_is_refused;
mod the_batch_another_run_made_is_not_taken_for_the_one_that_landed;
mod the_repository_is_read_from_any_url_of_origin;
mod what_a_task_changed_builds_before_it_is_handed_in;
