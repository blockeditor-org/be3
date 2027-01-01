//! The open tasks as one text, which the orchestrator edits to add, change, reorder, hold,
//! reassign and drop any number of them at once.

use std::{collections::BTreeMap, fmt::Write};

use crate::{
    Result,
    state::{ORCHESTRATOR, Stage, State, Task},
};

const HEAD: &str = "\
# The open tasks, most urgent first. Edit this and run: ./scripts/factory tasks apply FILE
# Move a task to reorder it, delete it to drop it. A new one is `=== NAME: Title`, where NAME
# is any word, which `after:` may use too. Lines before the blank one:
#   after: 3, NAME    not handed out until these have landed
#   builder: NAME     only this builder takes it, before those anyone may; on a task under way, hands it over
#   hold: WHY         neither handed out nor landed
#   review: no        handed in without a review
#   branch: NAME      made from the title unless named
#   ready: WHY        only on a new one: its branch lands as it is, and nobody works on it
";

const REVISION: &str = "# revision: ";

/// A task as the sheet has it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Entry {
    key: String,
    title: String,
    body: String,
    branch: Option<String>,
    builder: Option<String>,
    after: Vec<String>,
    hold: Option<String>,
    no_review: bool,
    ready: Option<String>,
}

impl Entry {
    fn of(task: &Task) -> Self {
        Self {
            key: task.id.to_string(),
            title: task.title.clone(),
            body: task.body.clone(),
            branch: Some(task.branch.clone()),
            builder: task.builder.clone(),
            after: task.after.iter().map(u64::to_string).collect(),
            hold: task.hold.clone(),
            no_review: task.no_review,
            ready: None,
        }
    }
}

pub fn write(state: &State, revision: &str) -> String {
    let mut sheet = format!("{HEAD}{REVISION}{revision}\n");
    for task in &state.tasks {
        let entry = Entry::of(task);
        let in_batch = state
            .batch
            .as_ref()
            .is_some_and(|batch| batch.tasks.contains(&task.id));
        let _ = writeln!(sheet, "\n=== {}: {}", entry.key, entry.title);
        let _ = writeln!(
            sheet,
            "# {}",
            if in_batch {
                "in the batch"
            } else {
                stage(task.stage)
            }
        );
        let mut field = |name: &str, value: &str| {
            if !value.is_empty() {
                let _ = writeln!(sheet, "{name}: {value}");
            }
        };
        field("after", &entry.after.join(", "));
        field("builder", entry.builder.as_deref().unwrap_or_default());
        field("hold", entry.hold.as_deref().unwrap_or_default());
        field("review", if entry.no_review { "no" } else { "" });
        field("branch", entry.branch.as_deref().unwrap_or_default());
        sheet.push('\n');
        for line in entry.body.lines() {
            if line.trim_start_matches('\\').starts_with("=== ") {
                sheet.push('\\');
            }
            let _ = writeln!(sheet, "{line}");
        }
    }
    sheet
}

pub fn stage(stage: Stage) -> &'static str {
    match stage {
        Stage::Queued => "queued",
        Stage::Working => "being worked on",
        Stage::Returned => "sent back",
        Stage::Submitted => "ready to land",
    }
}

/// The state's commit a sheet was written from.
pub fn revision(sheet: &str) -> Option<&str> {
    sheet
        .lines()
        .take_while(|line| !line.starts_with("=== "))
        .find_map(|line| line.strip_prefix(REVISION))
        .map(str::trim)
}

fn read(sheet: &str) -> Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut in_fields = false;
    for line in sheet.lines() {
        if let Some(heading) = line.strip_prefix("=== ") {
            let (key, title) = heading
                .split_once(':')
                .ok_or_else(|| format!("{line:?} is not `=== NAME: Title`"))?;
            let (key, title) = (key.trim(), title.trim());
            if key.is_empty() || key.contains([' ', ',']) || title.is_empty() {
                return Err(format!("{line:?} is not `=== NAME: Title`"));
            }
            if entries.iter().any(|entry| entry.key == key) {
                return Err(format!("two tasks are called {key}"));
            }
            entries.push(Entry {
                key: key.to_owned(),
                title: title.to_owned(),
                ..Entry::default()
            });
            in_fields = true;
            continue;
        }
        let Some(entry) = entries.last_mut() else {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            return Err(format!("{line:?} is before the first task"));
        };
        if !in_fields {
            let escaped =
                line.starts_with('\\') && line.trim_start_matches('\\').starts_with("=== ");
            entry.body.push_str(if escaped { &line[1..] } else { line });
            entry.body.push('\n');
        } else if line.trim().is_empty() {
            in_fields = false;
        } else if !line.starts_with('#') {
            let (name, value) = line.split_once(':').ok_or_else(|| {
                format!(
                    "{line:?} is no field of task {}: a blank line comes before the body",
                    entry.key
                )
            })?;
            let value = value.trim();
            let some = (!value.is_empty()).then(|| value.to_owned());
            match name.trim() {
                "after" => {
                    entry.after = value
                        .split(',')
                        .map(|key| key.trim().to_owned())
                        .filter(|key| !key.is_empty())
                        .collect();
                }
                "builder" => entry.builder = some,
                "hold" => entry.hold = some,
                "branch" => entry.branch = some,
                "review" if value.is_empty() || value == "no" => {
                    entry.no_review = !value.is_empty()
                }
                "review" => {
                    return Err(format!(
                        "task {} says `review: {value}`; it is `review: no`, or left out",
                        entry.key
                    ));
                }
                "ready" => {
                    let why = some.ok_or_else(|| {
                        format!("task {} does not say why it is ready", entry.key)
                    })?;
                    entry.ready = Some(why);
                }
                name => return Err(format!("task {} has no field {name:?}", entry.key)),
            }
        }
    }
    for entry in &mut entries {
        entry.body = entry.body.trim().to_owned();
    }
    Ok(entries)
}

/// What a sheet changed.
#[derive(Debug, Default, PartialEq)]
pub struct Applied {
    pub said: Vec<String>,
    /// Builders whose task changed under them, and what to tell each.
    pub tell: Vec<(String, String)>,
    /// The batch that is over, as a task of it was dropped or held.
    pub abandoned: Option<crate::state::Batch>,
    /// New tasks whose branches land as they are, and why.
    pub ready: Vec<(u64, String)>,
}

/// Makes the changes between `base`, the state the sheet was written from, and the sheet to
/// `state`, which may have moved on since. Without a base every task in it is new.
pub fn apply(sheet: &str, base: Option<&State>, state: &mut State, now: u64) -> Result<Applied> {
    let entries = read(sheet)?;
    let mut applied = Applied::default();
    let mut ids: BTreeMap<String, u64> = BTreeMap::new();
    for entry in &entries {
        if entry.key.starts_with(|first: char| first.is_ascii_digit()) {
            let known = base.and_then(|base| {
                let id = entry.key.parse().ok()?;
                base.is_open(id).then_some(id)
            });
            let id = known.ok_or_else(|| {
                format!(
                    "{} is no task of the sheet's; a new one is named with a word",
                    entry.key
                )
            })?;
            ids.insert(entry.key.clone(), id);
        } else {
            ids.insert(entry.key.clone(), state.next_task);
            state.next_task += 1;
        }
    }
    let next_task = state.next_task;
    let after = |entry: &Entry| -> Result<Vec<u64>> {
        entry
            .after
            .iter()
            .map(|key| {
                ids.get(key)
                    .copied()
                    .or_else(|| key.parse().ok().filter(|id| *id < next_task))
                    .ok_or_else(|| format!("{} is after {key}, which is no task", entry.key))
            })
            .collect()
    };

    let mut order = Vec::new();
    for entry in &entries {
        let id = ids[&entry.key];
        order.push(id);
        let old = base.and_then(|base| base.task(id).ok());
        let Some(old) = old else {
            check_builder(state, entry)?;
            state.tasks.push(Task {
                id,
                title: entry.title.clone(),
                body: entry.body.clone(),
                branch: entry
                    .branch
                    .clone()
                    .unwrap_or_else(|| branch(id, &entry.title)),
                builder: entry.builder.clone(),
                after: after(entry)?,
                hold: entry.hold.clone(),
                no_review: entry.no_review,
                stage: Stage::Queued,
                since: now,
                review: None,
                commit: None,
                report: String::new(),
                returned: None,
            });
            applied.said.push(format!("Added {id}: {}", entry.title));
            applied
                .ready
                .extend(entry.ready.clone().map(|why| (id, why)));
            continue;
        };
        let was = Entry::of(old);
        if was == *entry {
            continue;
        }
        if entry.ready.is_some() {
            return Err(format!(
                "task {id} is no new one; to land its branch as it is, run: ./scripts/factory ready {id}"
            ));
        }
        if !state.is_open(id) {
            applied.said.push(format!(
                "Task {id} is no longer open, so its changes were left out."
            ));
            continue;
        }
        if entry.builder != was.builder {
            check_builder(state, entry)?;
        }
        let new_after = after(entry)?;
        let task = state.task_mut(id)?;
        let worker = (task.stage == Stage::Working)
            .then(|| task.builder.clone())
            .flatten();
        let mut reread = false;
        if entry.title != was.title || entry.body != was.body {
            task.title.clone_from(&entry.title);
            task.body.clone_from(&entry.body);
            // It was of what the task said before.
            task.review = None;
            reread = true;
        }
        if entry.branch != was.branch
            && let Some(branch) = &entry.branch
        {
            task.branch.clone_from(branch);
            reread = true;
        }
        if entry.no_review != was.no_review {
            task.no_review = entry.no_review;
            reread = true;
        }
        if entry.after != was.after {
            task.after = new_after;
        }
        let held = entry.hold != was.hold;
        if held {
            task.hold.clone_from(&entry.hold);
            reread |= task.hold.is_some();
        }
        let mut taken = false;
        if entry.builder != was.builder && entry.builder != task.builder {
            task.builder.clone_from(&entry.builder);
            if task.stage == Stage::Working {
                task.stage = Stage::Returned;
                task.since = now;
                task.returned = Some("It was handed over from another builder.".to_owned());
                taken = true;
            }
        }
        let holds_batch = held && task.hold.is_some();
        applied.said.push(format!("Changed {id}: {}", task.title));
        if let Some(worker) = worker {
            if taken {
                applied.tell.push((worker, format!("Task {id} is someone else's now. Push what you have, stop, and run: ./scripts/factory next")));
            } else if reread {
                applied.tell.push((worker, format!("Task {id} changed. Finish the step you are on, then run: ./scripts/factory show {id}")));
            }
        }
        if holds_batch && let Some(batch) = state.abandon_with(id) {
            applied.abandoned = Some(batch);
        }
    }

    for old in base.map(|base| &base.tasks[..]).unwrap_or_default() {
        if order.contains(&old.id) {
            continue;
        }
        let Ok(task) = state.task(old.id) else {
            continue;
        };
        applied
            .said
            .push(format!("Dropped {}: {}", task.id, task.title));
        if task.stage == Stage::Working
            && let Some(builder) = &task.builder
        {
            applied.tell.push((
                builder.clone(),
                format!(
                    "Task {} was dropped. Stop, and run: ./scripts/factory next",
                    task.id
                ),
            ));
        }
        if let Some(waits) = state
            .tasks
            .iter()
            .find(|task| order.contains(&task.id) && task.after.contains(&old.id))
        {
            return Err(format!(
                "task {} is after {}, which is dropped",
                waits.id, old.id
            ));
        }
        if let Some(batch) = state.abandon_with(old.id) {
            applied.abandoned = Some(batch);
        }
        state.tasks.retain(|task| task.id != old.id);
    }

    // Tasks added since the sheet was written come after its own.
    if base.is_some() {
        state.tasks.sort_by_key(|task| {
            order
                .iter()
                .position(|id| *id == task.id)
                .unwrap_or(usize::MAX)
        });
    }
    if let Some(id) = in_a_cycle(state) {
        return Err(format!(
            "task {id} is after itself, through the tasks it is after"
        ));
    }
    Ok(applied)
}

fn check_builder(state: &State, entry: &Entry) -> Result<()> {
    match entry.builder.as_deref() {
        Some(ORCHESTRATOR) => Err("the orchestrator takes no tasks".to_owned()),
        Some(name) => state.builder(name).map(|_| ()),
        None => Ok(()),
    }
}

fn in_a_cycle(state: &State) -> Option<u64> {
    let mut open: Vec<&Task> = state.tasks.iter().collect();
    loop {
        let ids: Vec<u64> = open.iter().map(|task| task.id).collect();
        let before = open.len();
        open.retain(|task| task.after.iter().any(|id| ids.contains(id)));
        if open.is_empty() {
            return None;
        }
        if open.len() == before {
            return open.first().map(|task| task.id);
        }
    }
}

fn branch(id: u64, title: &str) -> String {
    let words: Vec<String> = title
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .take(5)
        .map(str::to_ascii_lowercase)
        .collect();
    format!("b/{id}-{}", words.join("-"))
        .trim_end_matches('-')
        .to_owned()
}
