//! What the factory knows, and how each command changes it. Nothing here touches git or GitHub.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::Result;

/// The state's format. A checkout refuses a state of another version, so change it with any
/// change an older `factory` would misread or drop.
pub const VERSION: u32 = 5;

/// The member that plans, decides and lands.
pub const ORCHESTRATOR: &str = "orchestrator";

/// The most tasks one batch takes.
pub const BATCH: usize = 8;

/// How many landed tasks are remembered.
const LANDED: usize = 100;

/// How long after `run` last looked at a batch a hand-in wakes the orchestrator all the same, in
/// case the comment that says CI is done never came.
const LOST: u64 = 2 * 60 * 60;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub version: u32,
    pub next_task: u64,
    pub next_batch: u64,
    /// The pull request the orchestrator is subscribed to, where CI says that it is done.
    pub inbox: Option<u64>,
    pub members: BTreeMap<String, Member>,
    /// What the open tasks of each plan share, by the plan's name.
    pub plans: BTreeMap<String, String>,
    /// The open tasks, most urgent first.
    pub tasks: Vec<Task>,
    pub batch: Option<Batch>,
    pub search: Option<Search>,
    pub landed: Vec<Landed>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            version: VERSION,
            next_task: 1,
            next_batch: 1,
            inbox: None,
            members: BTreeMap::new(),
            plans: BTreeMap::new(),
            tasks: Vec::new(),
            batch: None,
            search: None,
            landed: Vec::new(),
        }
    }
}

/// An agent: the orchestrator or a builder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    /// What a message to it is addressed to: its session's id, or that of a subagent of the
    /// orchestrator's (`is_subagent`).
    pub session: String,
    /// It is to be woken: it ended its turn with nothing to do, or a task of its that came back is to
    /// be taken up before the one it works on.
    pub waiting: bool,
}

impl Member {
    /// Whether it runs in the orchestrator's session, on its machine, rather than in one of its own.
    pub fn is_subagent(&self) -> bool {
        !self.session.starts_with("session_")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub body: String,
    /// The plan it is a step of, in `State::plans`.
    pub plan: Option<String>,
    pub branch: String,
    /// Who works on it, or while nobody does, the only one who may take it.
    pub builder: Option<String>,
    /// The tasks that must land first.
    pub after: Vec<u64>,
    /// Why it is neither handed out nor landed for now.
    pub hold: Option<String>,
    /// It is handed in without a review.
    pub no_review: bool,
    pub stage: Stage,
    /// When it came to this stage, in seconds since 1970.
    pub since: u64,
    pub review: Option<Review>,
    /// The commit handed in.
    pub commit: Option<String>,
    /// What its builder said when handing it in.
    pub report: String,
    pub pictures: Option<Pictures>,
    /// Why it came back.
    pub returned: Option<String>,
}

/// What a task changed, as a person sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pictures {
    /// When they were taken, in seconds since 1970.
    pub at: u64,
    pub shown: Vec<Picture>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    /// What to look at.
    pub says: String,
    /// None where what it shows is new.
    pub before: Option<Image>,
    pub after: Image,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Image {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Stage {
    /// Not begun, or set aside by its builder for one that came back.
    Queued,
    Working,
    /// Sent back to its builder, or left by one, and not picked up again yet.
    Returned,
    /// Handed in, with a passing review unless it takes none: ready to land.
    Submitted,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Review {
    pub commit: String,
    pub passed: bool,
    pub notes: String,
}

/// The tasks CI is verifying together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Batch {
    pub number: u64,
    pub pull: u64,
    pub branch: String,
    /// main's tip, which it was built on.
    pub base: String,
    /// Its tip as the factory pushed it. What is after that, CI fixed or accepted.
    pub built: String,
    pub tasks: Vec<u64>,
    /// The tip whose unexpected snapshots the orchestrator approved.
    pub approved: Option<String>,
    pub since: u64,
    /// When `run` last looked at it.
    pub looked: u64,
}

/// The search for which of a failed batch's tasks broke it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Search {
    /// The batch that failed: each task's commit in it.
    pub batch: BTreeMap<u64, String>,
    pub suspects: Vec<u64>,
    /// Those to verify next.
    pub next: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Landed {
    pub id: u64,
    pub title: String,
    pub batch: u64,
    pub commit: String,
    pub at: u64,
    pub pictures: Option<Pictures>,
}

impl State {
    pub fn task(&self, id: u64) -> Result<&Task> {
        self.tasks
            .iter()
            .find(|task| task.id == id)
            .ok_or_else(|| self.not_open(id))
    }

    pub fn task_mut(&mut self, id: u64) -> Result<&mut Task> {
        let missing = self.not_open(id);
        self.tasks
            .iter_mut()
            .find(|task| task.id == id)
            .ok_or(missing)
    }

    fn not_open(&self, id: u64) -> String {
        match self.landed.iter().find(|landed| landed.id == id) {
            Some(landed) => format!("task {id} landed in batch {}", landed.batch),
            None => format!("there is no open task {id}"),
        }
    }

    pub fn is_open(&self, id: u64) -> bool {
        self.tasks.iter().any(|task| task.id == id)
    }

    pub fn builder(&self, name: &str) -> Result<&Member> {
        self.members
            .get(name)
            .filter(|_| name != ORCHESTRATOR)
            .ok_or_else(|| format!("there is no builder {name:?}"))
    }

    /// The name of the plan a task is a step of, and what its tasks share.
    pub fn plan(&self, task: &Task) -> Option<(&str, &str)> {
        let (name, note) = self.plans.get_key_value(task.plan.as_ref()?)?;
        Some((name, note))
    }

    /// A plan goes with the last of its tasks.
    pub fn drop_empty_plans(&mut self) {
        self.plans.retain(|name, _| {
            self.tasks
                .iter()
                .any(|task| task.plan.as_ref() == Some(name))
        });
    }

    fn unblocked(&self, task: &Task) -> bool {
        task.hold.is_none() && !task.after.iter().any(|id| self.is_open(*id))
    }

    /// Whether `name` could take the task now.
    fn offered(&self, task: &Task, name: &str) -> bool {
        matches!(task.stage, Stage::Queued | Stage::Returned)
            && self.unblocked(task)
            && task
                .builder
                .as_deref()
                .is_none_or(|builder| builder == name)
    }

    /// Whether `next` would give `name` the task now, where it is the first such one. At work it takes
    /// up only one of its own that came back, and not while it works on another that did.
    fn takes(&self, task: &Task, name: &str) -> bool {
        self.offered(task, name)
            && self.working(name).ok().is_none_or(|working| {
                working.returned.is_none()
                    && task.stage == Stage::Returned
                    && task.builder.is_some()
            })
    }

    /// The task `name` is to work on: its own that came back, else the one it has, else one only it
    /// may take, else the first. The one it has goes back to the queue as it is when another comes
    /// before it, to be the next of its own. Without any it waits.
    pub fn next(&mut self, name: &str, now: u64) -> Result<Option<u64>> {
        self.builder(name)?;
        let working = self.working(name).ok().map(|task| task.id);
        let taken = || self.tasks.iter().filter(|task| self.takes(task, name));
        let own = || taken().filter(|task| task.builder.is_some());
        let found = own()
            .find(|task| task.stage == Stage::Returned)
            .or_else(|| own().chain(taken()).next())
            .map(|task| task.id)
            .or(working);
        if let Some(aside) = working.filter(|_| working != found) {
            let task = self.task_mut(aside)?;
            task.stage = Stage::Queued;
            task.since = now;
        }
        if let Some(id) = found {
            let task = self.task_mut(id)?;
            if task.stage != Stage::Working {
                task.stage = Stage::Working;
                task.since = now;
                task.builder = Some(name.to_owned());
            }
        }
        // One that came back and can't be taken up yet comes first once it can.
        let back = self
            .tasks
            .iter()
            .any(|task| task.stage == Stage::Returned && task.builder.as_deref() == Some(name));
        if let Some(member) = self.members.get_mut(name) {
            member.waiting = found.is_none() || back;
        }
        Ok(found)
    }

    /// The task `name` is working on.
    pub fn working(&self, name: &str) -> Result<&Task> {
        self.builder(name)?;
        self.tasks
            .iter()
            .find(|task| task.stage == Stage::Working && task.builder.as_deref() == Some(name))
            .ok_or_else(|| format!("{name} is working on no task; run: ./scripts/factory next"))
    }

    /// Hands in a task as it is at `commit`, by the orchestrator's word.
    pub fn land_as_is(&mut self, id: u64, commit: &str, why: &str, now: u64) -> Result<()> {
        let task = self.task_mut(id)?;
        task.review = Some(Review {
            commit: commit.to_owned(),
            passed: true,
            notes: why.to_owned(),
        });
        let report = task.report.clone();
        self.submit(id, commit, &report, now)
    }

    pub fn submit(&mut self, id: u64, commit: &str, report: &str, now: u64) -> Result<()> {
        let task = self.task_mut(id)?;
        match &task.review {
            _ if task.no_review => {}
            Some(review) if review.commit == commit && review.passed => {}
            Some(review) if review.commit == commit => {
                return Err(format!("the review of {commit} failed: {}", review.notes));
            }
            Some(review) => {
                return Err(format!(
                    "the review was of {}, and the branch is at {commit} now: have the new commits reviewed",
                    review.commit
                ));
            }
            None => return Err(format!("task {id} is not reviewed yet")),
        }
        task.stage = Stage::Submitted;
        task.since = now;
        task.commit = Some(commit.to_owned());
        task.report = report.to_owned();
        task.returned = None;
        Ok(())
    }

    /// Sends a task back to its builder, and gives the batch it was in, which is over. Its review
    /// stays, for when nothing but a rebase turns out to be needed.
    pub fn send_back(&mut self, id: u64, why: &str, now: u64) -> Result<Option<Batch>> {
        let task = self.task_mut(id)?;
        if task.stage == Stage::Queued {
            return Err(format!("task {id} is queued, and nobody works on it"));
        }
        // A builder working on it reads why at its next command all the same.
        task.stage = Stage::Returned;
        task.since = now;
        task.commit = None;
        task.returned = Some(why.to_owned());
        let builder = task.builder.clone().unwrap_or_default();
        if self.working(&builder).is_ok()
            && let Some(member) = self.members.get_mut(&builder)
        {
            member.waiting = true;
        }
        Ok(self.abandon_with(id))
    }

    /// Ends the batch, if `id` is in it. Its other tasks are ready again.
    pub fn abandon_with(&mut self, id: u64) -> Option<Batch> {
        self.batch.take_if(|batch| batch.tasks.contains(&id))
    }

    /// What may land: handed in, not held, and what it waits for has landed.
    pub fn ready(&self) -> Vec<u64> {
        self.tasks
            .iter()
            .filter(|task| task.stage == Stage::Submitted && self.unblocked(task))
            .map(|task| task.id)
            .collect()
    }

    /// The tasks of the next batch: while a failed one is searched, what the search asks for.
    pub fn next_batch_tasks(&mut self) -> Vec<u64> {
        let ready = self.ready();
        if let Some(search) = &mut self.search {
            search.suspects.retain(|id| ready.contains(id));
            search.next.retain(|id| ready.contains(id));
            if search.next.is_empty() {
                search.next = half(&search.suspects);
            }
            if !search.next.is_empty() {
                return search.next.clone();
            }
            self.search = None;
        }
        ready.into_iter().take(BATCH).collect()
    }

    /// The batch `number` is on main at `commit`. Gives the tasks that landed with it: none when
    /// another run said so already.
    pub fn land(&mut self, number: u64, commit: &str, now: u64) -> Vec<Task> {
        let Some(batch) = self.batch.take_if(|batch| batch.number == number) else {
            return Vec::new();
        };
        let landed: Vec<Task> = self
            .tasks
            .extract_if(.., |task| batch.tasks.contains(&task.id))
            .collect();
        self.drop_empty_plans();
        self.landed.extend(landed.iter().map(|task| Landed {
            id: task.id,
            title: task.title.clone(),
            batch: batch.number,
            commit: commit.to_owned(),
            at: now,
            pictures: task.pictures.clone(),
        }));
        let old = self.landed.len().saturating_sub(LANDED);
        self.landed.drain(..old);
        if let Some(search) = &mut self.search {
            search.next.clear();
        }
        landed
    }

    /// The batch failed, and is not verified again as it is. A batch of one is to blame itself,
    /// and comes back as the answer. Otherwise the search goes on among its tasks: first without
    /// `blamed`, those that changed what failed, since they are most likely it, or else with half
    /// of them. Nothing is sent back until it fails alone, as the failure may be in code that one
    /// task changed and another broke.
    pub fn batch_failed(&mut self, blamed: &BTreeSet<u64>) -> Option<u64> {
        let batch = self.batch.take()?;
        if let [id] = batch.tasks[..] {
            self.search = None;
            return Some(id);
        }
        let without: Vec<u64> = batch
            .tasks
            .iter()
            .copied()
            .filter(|id| !blamed.contains(id))
            .collect();
        let next = if without.is_empty() || without.len() == batch.tasks.len() {
            half(&batch.tasks)
        } else {
            without
        };
        let commit = |id: &u64| Some((*id, self.task(*id).ok()?.commit.clone()?));
        self.search = Some(Search {
            batch: batch.tasks.iter().filter_map(commit).collect(),
            suspects: batch.tasks,
            next,
        });
        None
    }

    /// What the member `from`, or whoever runs this, calls to tell `to` something. Only who runs in
    /// the orchestrator's session reaches its subagents, so it passes on what others tell one.
    pub fn message(&self, from: Option<&str>, to: &str, text: &str) -> Option<String> {
        let is_subagent = |name: &str| self.members.get(name).is_some_and(Member::is_subagent);
        let beside = from.is_some_and(|name| name == ORCHESTRATOR || is_subagent(name));
        let member = self.members.get(to)?;
        let to_subagent = format!("SendMessage with to {} and message: {text}", member.session);
        let to_session = |session: &str, text: &str| {
            format!("send_message with priority \"now\", session_id {session} and message: {text}")
        };
        let call = match (member.is_subagent(), beside) {
            (true, true) => to_subagent,
            (true, false) => to_session(
                &self.members.get(ORCHESTRATOR)?.session,
                &format!("Call {to_subagent}"),
            ),
            (false, true) if to == ORCHESTRATOR => {
                format!("SendMessage with to main and message: {text}")
            }
            (false, _) => to_session(&member.session, text),
        };
        Some(format!("Now call {call}\n"))
    }

    /// A builder is gone. What it had is anyone's.
    pub fn leave(&mut self, name: &str, now: u64) -> Result<()> {
        self.builder(name)?;
        self.members.remove(name);
        for task in &mut self.tasks {
            if task.builder.as_deref() != Some(name) {
                continue;
            }
            task.builder = None;
            if task.stage == Stage::Working {
                task.stage = Stage::Returned;
                task.since = now;
                task.returned = Some(format!("{name}, who worked on it, is gone."));
            }
        }
        Ok(())
    }

    /// Who is waiting and has something to do now. They wait no longer.
    pub fn wake(&mut self, now: u64) -> Vec<String> {
        let mut woken = Vec::new();
        let waiting: Vec<String> = self
            .members
            .iter()
            .filter(|(_, member)| member.waiting)
            .map(|(name, _)| name.clone())
            .collect();
        let lost = self
            .batch
            .as_ref()
            .is_none_or(|batch| now.saturating_sub(batch.looked) > LOST);
        if lost && waiting.iter().any(|name| name == ORCHESTRATOR) && !self.ready().is_empty() {
            woken.push(ORCHESTRATOR.to_owned());
        }
        for task in &self.tasks {
            let taker = waiting.iter().find(|name| {
                *name != ORCHESTRATOR && !woken.contains(*name) && self.takes(task, name)
            });
            woken.extend(taker.cloned());
        }
        for name in &woken {
            if let Some(member) = self.members.get_mut(name) {
                member.waiting = false;
            }
        }
        woken
    }
}

fn half(tasks: &[u64]) -> Vec<u64> {
    tasks[..tasks.len().div_ceil(2)].to_vec()
}
