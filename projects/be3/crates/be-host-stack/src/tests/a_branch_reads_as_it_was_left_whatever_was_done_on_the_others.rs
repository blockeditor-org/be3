use std::collections::{BTreeMap, BTreeSet};

use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::{ConflictSide, VersionCommand};

/// How many seeds are walked, and how many steps each.
const SEEDS: u64 = 4;
const STEPS: usize = 24;

/// What the two notes read.
type Texts = [String; 2];

/// A branch's working change, as far as the walk knows it. What a step merged into it is read, as
/// soon as it is shown.
#[derive(Clone, Debug, Default)]
struct Change {
    texts: Option<Texts>,
    /// What the version it was made on reads.
    on: Option<Texts>,
    /// Whether it holds what no version does.
    held: Option<bool>,
}

/// What each branch's newest version reads, each branch's change, and the branch shown.
#[derive(Clone, Debug, Default)]
struct Held {
    saved: BTreeMap<String, Option<Texts>>,
    changes: BTreeMap<String, Change>,
    shown: String,
}

impl Held {
    fn shown(&mut self) -> &mut Change {
        self.changes.entry(self.shown.clone()).or_default()
    }

    fn go_to(&mut self, branch: &str) {
        self.shown = branch.to_owned();
        let saved = self.saved[branch].clone();
        let change = self.shown();
        if change.held == Some(false) {
            *change = Change {
                texts: saved.clone(),
                on: saved,
                held: Some(false),
            };
        }
    }
}

struct Walk {
    seed: u64,
    state: u64,
    harness: Harness,
    checkout: Uuid,
    notes: [Uuid; 2],
    /// Another checkout, which saves to main, and its first note.
    elsewhere: (Uuid, Uuid),
    held: Held,
    typed: usize,
    told: Vec<String>,
}

/// Two notes are worked on over three branches of one checkout, while another checkout saves to one
/// of them, what is typed meets a move to another branch, and the device stops amid one. Whatever is
/// done on a branch, the others read as they were left when they are shown again, or without
/// changes as their newest version does. At the end two devices work on it apart, and all they
/// typed is there.
#[test]
fn a_branch_reads_as_it_was_left_whatever_was_done_on_the_others() {
    for seed in 0..SEEDS {
        Walk::start(seed).go();
    }
}

fn newest_step(checkout: Uuid) -> Option<Uuid> {
    with_shared(|shared| {
        let status = version_status(shared, checkout)?;
        Some(status.operations.first()?.id)
    })
    .flatten()
}

fn error(checkout: Uuid) -> Option<String> {
    with_shared(|shared| version_status(shared, checkout)?.error.clone()).flatten()
}

/// Runs `command` in `checkout`, and answers the step it was kept as.
fn done(checkout: Uuid, command: VersionCommand, told: &str) -> Uuid {
    let before = newest_step(checkout);
    version(checkout, command);
    stepped(checkout, before, told)
}

/// Waits for a step after `before`, and answers it.
fn stepped(checkout: Uuid, before: Option<Uuid>, told: &str) -> Uuid {
    wait_until(told, |shared| {
        settled(shared, checkout)
            && version_status(shared, checkout)
                .is_some_and(|status| status.operations.first().map(|step| step.id) != before)
    });
    assert_eq!(error(checkout), None, "{told}");
    newest_step(checkout).expect("the step is kept")
}

impl Walk {
    fn start(seed: u64) -> Self {
        let harness = Harness::relayed();
        harness.connect();
        let versioned = start_versioning("one two three\n");
        let (checkout, second) = (versioned.checkout, Uuid::new_v4());
        create(
            second,
            be_type_text::TextContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Block(versioned.folder),
            be_block_content::BlockMetadata::named("Other note"),
            Some(be_type_text::TextBlock::of("four five six\n").written()),
            false,
        );
        assert!(made(change_child(
            versioned.folder,
            be_type_workspace::FolderContent::CONTENT_TYPE,
            be_block_content::ChildChange::Add(second)
        )));
        flush_and_send();
        show_version(checkout, CheckoutContent::CONTENT_TYPE);
        wait_until("listed the other note", |shared| {
            settled(shared, checkout)
                && version_status(shared, checkout).is_some_and(|status| {
                    status
                        .changes
                        .iter()
                        .any(|change| change.block_id == second)
                })
        });
        let description = "Another note".to_owned();
        done(checkout, VersionCommand::Finish { description }, "saved it");
        let elsewhere = second_checkout(&versioned);
        let mut walk = Self {
            seed,
            state: seed,
            harness,
            checkout,
            notes: [versioned.note, second],
            elsewhere: (elsewhere, copy_of(versioned.note, elsewhere)),
            held: Held::default(),
            typed: 0,
            told: Vec::new(),
        };
        walk.show();
        let saved = walk.read();
        walk.held
            .saved
            .insert(MAIN_BRANCH.to_owned(), Some(saved.clone()));
        walk.held.shown = MAIN_BRANCH.to_owned();
        walk.held.shown().held = Some(false);
        walk.held.go_to(MAIN_BRANCH);
        for name in ["a", "b"] {
            let step = VersionCommand::CreateBranch { name: name.into() };
            done(checkout, step, "made the branch");
            walk.held.saved.insert(name.into(), Some(saved.clone()));
            walk.held.shown = name.into();
            walk.held.shown().held = Some(false);
            walk.held.go_to(name);
        }
        walk
    }

    /// Shows the checkouts and their notes, as after a start.
    fn show(&self) {
        let checkouts = [self.checkout, self.elsewhere.0];
        for checkout in checkouts {
            show_version(checkout, CheckoutContent::CONTENT_TYPE);
        }
        let notes = [self.notes[0], self.notes[1], self.elsewhere.1];
        for note in notes {
            hold(note, be_type_text::TextContent::CONTENT_TYPE);
        }
        wait_until("opened the notes", |shared| {
            notes.iter().all(|note| text_of(shared, *note).is_some())
                && checkouts.iter().all(|checkout| {
                    settled(shared, *checkout) && checkout_state(shared, *checkout).is_some()
                })
        });
    }

    fn drawn(&mut self, limit: usize) -> usize {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % limit as u64) as usize
    }

    fn rest(&self) {
        let checkout = self.checkout;
        wait_until("is at rest", |shared| {
            shared.busy(true).is_empty() && settled(shared, checkout)
        });
    }

    /// What the notes read once nothing is under way.
    fn read(&self) -> Texts {
        self.rest();
        let read = |note| with_shared(|shared| text_of(shared, note)).flatten();
        self.notes.map(|note| read(note).expect("the note is open"))
    }

    fn conflicts(&self) -> Vec<Uuid> {
        self.rest();
        let state = with_shared(|shared| checkout_state(shared, self.checkout)).flatten();
        let state = state.expect("the checkout is open");
        state.conflicts.iter().map(|clash| clash.block).collect()
    }

    /// A branch that is not the one shown.
    fn other(&mut self) -> String {
        let names = self.held.saved.keys().cloned();
        let others: Vec<String> = names.filter(|name| *name != self.held.shown).collect();
        let at = self.drawn(others.len());
        others[at].clone()
    }

    /// Types something said nowhere else into one of the notes, and answers what.
    fn types(&mut self) -> String {
        let note = self.notes[self.drawn(2)];
        self.typed += 1;
        let text = format!("[{}.{}]", self.seed, self.typed);
        // Where it goes is drawn over what the note reads as it is typed: a move may be writing it.
        let mut editor = Editor::<be_type_text::TextContent>::attach(note);
        editor.wait("was sent the note", |_| true);
        let length = be_type_text::TextBlock::text(editor.content()).len();
        let at = self.drawn(length);
        type_into(&mut editor, at, &text);
        wait_until("took what was typed", |shared| {
            text_of(shared, note).is_some_and(|held| held.contains(&text))
        });
        text
    }

    /// Reads what became of the change shown as a step merged something into it: that may be what
    /// its version holds already. Where only a clash is left in it, or was in its version, what it
    /// is next shown as is not told.
    fn learn(&mut self) {
        let clashes = !self.conflicts().is_empty();
        let checkout = self.checkout;
        let holds = with_shared(|shared| {
            let status = version_status(shared, checkout)?;
            let combines = status.working.as_ref()?.parents.len() > 1;
            Some(combines || !status.changes.is_empty())
        });
        let holds = holds.flatten().expect("the status is shown");
        let texts = self.read();
        let change = self.held.shown();
        change.held = Some(holds);
        change.texts = (holds || !clashes).then_some(texts);
    }

    /// Has the next write of a block by a version command wait: told as it is reached, and let go.
    fn hold_a_write(
        &self,
    ) -> (
        tokio::sync::oneshot::Receiver<Uuid>,
        tokio::sync::oneshot::Sender<()>,
    ) {
        let (reached, held) = tokio::sync::oneshot::channel();
        let (go, gone) = tokio::sync::oneshot::channel();
        crate::hold_next_version_write((reached, gone));
        (held, go)
    }

    fn go(mut self) {
        // The last step, with what was held before it, until something else is done.
        let mut last: Option<(Uuid, Held)> = None;
        // Older steps, with the branch each changed the working change of, and whether it saved.
        let mut older: Vec<(Uuid, String, bool)> = Vec::new();
        for step in 0..STEPS {
            let before = self.held.clone();
            let shown = self.held.shown.clone();
            let checkout = self.checkout;
            let mut made = None;
            let choice = self.drawn(18);
            self.told.push(format!("{choice} on {shown}"));
            match choice {
                0..=3 => {
                    self.types();
                    flush_and_send();
                    let texts = self.read();
                    let change = self.held.shown();
                    change.texts = Some(texts);
                    change.held = Some(true);
                    last = None;
                }
                4..=5 => {
                    let branch = self.other();
                    let step = VersionCommand::Switch {
                        branch: branch.clone(),
                    };
                    made = Some(done(checkout, step, "moved to the branch"));
                    self.arrives(&branch);
                }
                6..=8 => {
                    let branch = self.other();
                    if self.moves_eventfully(&branch, choice == 8) {
                        last = None;
                    }
                }
                9 | 10 => {
                    self.rest();
                    let behind = with_shared(|shared| {
                        version_status(shared, checkout).is_some_and(|status| status.behind)
                    });
                    let command = match behind {
                        Some(true) => VersionCommand::Update,
                        _ if self.held.shown().held == Some(true) => VersionCommand::Finish {
                            description: format!("Step {step}"),
                        },
                        _ => continue,
                    };
                    let finishes = matches!(command, VersionCommand::Finish { .. });
                    let id = done(checkout, command, "saved or brought in");
                    made = Some(id);
                    older.push((id, shown.clone(), finishes));
                    if finishes {
                        let texts = self.read();
                        if let Some(before) = &before.changes[&shown].texts {
                            assert_eq!(&texts, before, "{:?}", self.told);
                        }
                        self.held.saved.insert(shown.clone(), Some(texts));
                        self.held.shown().held = Some(false);
                        self.held.go_to(&shown);
                    } else {
                        self.held.shown().on = self.held.saved[&shown].clone();
                        self.learn();
                    }
                }
                11 => {
                    self.saves_elsewhere(step);
                    last = None;
                }
                12 => {
                    if let Some(block) = self.conflicts().first() {
                        let take = [
                            ConflictSide::Ours,
                            ConflictSide::Theirs,
                            ConflictSide::Merged,
                        ];
                        let resolve = VersionCommand::Resolve {
                            block_id: *block,
                            take: take[self.drawn(take.len())],
                        };
                        let id = done(checkout, resolve, "resolved the clash");
                        made = Some(id);
                        older.push((id, shown.clone(), false));
                        self.learn();
                    }
                }
                13 | 14 => {
                    let branch = self.other();
                    if let Some(id) = self.merges(branch) {
                        made = Some(id);
                        older.push((id, shown.clone(), false));
                        self.learn();
                    }
                }
                _ => {
                    if let Some((id, was)) = last.take() {
                        let undo = VersionCommand::Undo { operation: id };
                        done(checkout, undo, "undid the last");
                        older.retain(|(step, ..)| *step != id);
                        let moved = was.shown != self.held.shown;
                        self.held = was;
                        if moved {
                            let back = self.held.shown.clone();
                            self.arrives(&back);
                        }
                    } else if !older.is_empty() {
                        let at = self.drawn(older.len());
                        self.undoes(older.remove(at));
                    }
                }
            }
            if let Some(id) = made {
                last = Some((id, before));
            }
            self.check();
        }
        self.visit_known();
        self.goes_apart();
    }

    fn arrives(&mut self, branch: &str) {
        self.held.go_to(branch);
        if self.held.shown().texts.is_none() {
            self.learn();
        }
    }

    /// Moves to `branch`, where something is typed as the move writes the notes, or the device
    /// stops amid it, and something is typed as it is back. Whether it could, for what the branch
    /// reads.
    fn moves_eventfully(&mut self, branch: &str, stops: bool) -> bool {
        let checkout = self.checkout;
        let mut then = self.held.clone();
        then.go_to(branch);
        let (Some(wanted), Some(now)) = (then.shown().texts.clone(), Some(self.read())) else {
            return false;
        };
        let differ = (0..2).filter(|note| wanted[*note] != now[*note]).count();
        if differ == 0 {
            return false;
        }
        let before = newest_step(checkout);
        let (reached, mut go) = self.hold_a_write();
        let command = VersionCommand::Switch {
            branch: branch.to_owned(),
        };
        version(checkout, command);
        reached.blocking_recv().expect("the move writes a note");
        if differ == 2 && self.drawn(2) == 0 {
            let (next, after) = self.hold_a_write();
            go.send(()).expect("the move waits");
            next.blocking_recv()
                .expect("the move writes the other note");
            go = after;
        }
        let types = !stops || self.drawn(2) == 0;
        let mut text = String::new();
        if stops {
            kill();
            drop(go);
            self.harness.connect();
            self.show();
            if types {
                text = self.types();
            }
            wait_until("finished the move", |shared| {
                settled(shared, checkout)
                    && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
            });
        } else {
            text = self.types();
            go.send(()).expect("the move waits");
            stepped(checkout, before, "moved to the branch");
        }
        flush_and_send();
        self.held.go_to(branch);
        let texts = self.read();
        for (held, wanted) in texts.iter().zip(&wanted) {
            let without = match types {
                true => held.replace(&text, ""),
                false => held.clone(),
            };
            // Typed on a line the two branches write differently, both are kept.
            let marks = |text: &str| text.matches("<<<<<<<").count();
            let clashes = marks(held) > marks(wanted);
            let kept = without == *wanted
                || types && clashes && wanted.lines().all(|line| without.contains(line));
            assert!(
                kept,
                "{held:?} for {wanted:?}, {text} was typed: {:?}",
                self.told
            );
        }
        let all = texts.concat();
        assert_eq!(
            all.matches(&text).count(),
            if types { 1 } else { all.len() + 1 }
        );
        let change = self.held.shown();
        change.texts = Some(texts);
        change.held = Some(change.held == Some(true) || types);
        true
    }

    /// Another checkout saves to main.
    fn saves_elsewhere(&mut self, step: usize) {
        let (elsewhere, note) = self.elsewhere;
        version(elsewhere, VersionCommand::Update);
        wait_until("the other checkout is up to date", |shared| {
            settled(shared, elsewhere)
                && version_status(shared, elsewhere).is_some_and(|status| !status.behind)
        });
        self.rest();
        let length = with_shared(|shared| text_of(shared, note)).flatten();
        let at = self.drawn(length.expect("the note is open").len());
        type_text(note, at, &format!("<{}.{step}>", self.seed));
        flush_and_send();
        let description = format!("Elsewhere {step}");
        let id = done(
            elsewhere,
            VersionCommand::Finish { description },
            "saved elsewhere",
        );
        self.rest();
        let other = copy_of(self.notes[1], elsewhere);
        hold(other, be_type_text::TextContent::CONTENT_TYPE);
        wait_until("opened its other note", |shared| {
            text_of(shared, other).is_some()
        });
        let read = |note| with_shared(|shared| text_of(shared, note)).flatten();
        let texts = [note, other].map(|note| read(note).expect("the note is open"));
        self.held.saved.insert(MAIN_BRANCH.to_owned(), Some(texts));
        let checkout = self.checkout;
        wait_until("heard of the save elsewhere", |shared| {
            version_status(shared, checkout)
                .is_some_and(|status| status.operations.first().is_some_and(|step| step.id == id))
        });
    }

    /// Combines `branch` into the one shown. No step where everything there is here already.
    fn merges(&self, branch: String) -> Option<Uuid> {
        let checkout = self.checkout;
        self.rest();
        let newest = newest_step(checkout);
        let told = |shared: &Shared| shared.versions[&checkout].revision;
        let before = with_shared(told).expect("the status is shown");
        version(checkout, VersionCommand::Merge { branch });
        wait_until("combined the branch", |shared| {
            settled(shared, checkout)
                && version_status(shared, checkout).is_some_and(|status| {
                    status.operations.first().map(|step| step.id) != newest
                        // Told as it started and as it ended, so it is not the last one's.
                        || (status.error.is_some() && told(shared) > before + 1)
                })
        });
        newest_step(checkout).filter(|id| Some(*id) != newest)
    }

    /// Undoes a step that others came after. What a later step moved is left alone, which the
    /// status says. What came of the change is read as soon as it is shown.
    fn undoes(&mut self, (id, branch, saved): (Uuid, String, bool)) {
        let checkout = self.checkout;
        version(checkout, VersionCommand::Undo { operation: id });
        wait_until("undid an older step", |shared| {
            settled(shared, checkout)
                && version_status(shared, checkout).is_some_and(|status| {
                    let mut steps = status.operations.iter();
                    steps.any(|step| step.id == id && step.undone)
                })
        });
        if saved {
            self.held.saved.insert(branch.clone(), None);
        }
        self.held.changes.insert(branch.clone(), Change::default());
        if branch == self.held.shown {
            self.learn();
        }
    }

    /// The branch shown reads as it should, and each branch says whether it has changes. A merge
    /// may leave a text reading as it did and still be one.
    fn check(&self) {
        self.rest();
        let (checkout, held) = (self.checkout, &self.held);
        let texts = held.changes[&held.shown].texts.as_ref();
        let told = format!("reads {texts:?} on {} after {:?}", held.shown, self.told);
        wait_until(&told, |shared| {
            let reads = self
                .notes
                .map(|note| text_of(shared, note).unwrap_or_default());
            checkout_state(shared, checkout).is_some_and(|state| state.branch == held.shown)
                && texts.is_none_or(|texts| *texts == reads)
        });
        for (name, change) in &held.changes {
            eprintln!(
                "ROWS {name} {change:?} {:?} {:?}",
                with_shared(|s| version_status(s, checkout).map(|s| (
                    s.branches
                        .iter()
                        .map(|b| (b.name.clone(), b.unsaved))
                        .collect::<Vec<_>>(),
                    s.changes.len()
                ))),
                with_shared(|s| checkout_state(s, checkout))
            );
            let (Some(texts), Some(on), Some(holds)) = (&change.texts, &change.on, change.held)
            else {
                continue;
            };
            let told = format!(
                "{name} says whether {change:?} is saved, on {} after {:?}",
                held.shown, self.told
            );
            wait_until(&told, |shared| {
                settled(shared, checkout)
                    && version_status(shared, checkout).is_some_and(|status| {
                        let row = status.branches.iter().find(|branch| branch.name == *name);
                        row.is_some_and(|row| match row.unsaved {
                            0 => texts == on,
                            _ => holds,
                        })
                    })
            });
        }
    }

    /// Every branch whose change is known is shown once more, as it was left.
    fn visit_known(&mut self) {
        for branch in self.held.saved.keys().cloned().collect::<Vec<_>>() {
            if branch != self.held.shown {
                let step = VersionCommand::Switch {
                    branch: branch.clone(),
                };
                done(self.checkout, step, "went back to the branch");
                self.arrives(&branch);
            }
            self.check();
        }
    }

    /// This device and another work on the checkout apart, and meet. All that was typed is on some
    /// branch, and a branch neither showed reads as it was left.
    fn goes_apart(mut self) {
        self.harness.relay().offline(true);
        wait_until("noticed the server was gone", |shared| !shared.connected);
        let mut typed = Vec::new();
        let mut showed = BTreeSet::from([self.held.shown.clone()]);
        self.works_apart(&mut typed, &mut showed);
        let away = self.held.shown.clone();
        kill();

        self.harness.relay().offline(false);
        start(
            self.harness
                .config(self.harness.directory.join("other device")),
        );
        self.held.shown = showed.first().expect("one was shown").clone();
        self.show();
        let checkout = self.checkout;
        let shown = with_shared(|shared| checkout_state(shared, checkout)).flatten();
        self.held.shown = shown.expect("the checkout is open").branch;
        showed.insert(self.held.shown.clone());
        self.works_apart(&mut typed, &mut showed);
        flush_and_send();
        self.rest();
        quit();

        self.harness.connect();
        self.show();
        sent_what_was_left();
        self.rest();
        let told = format!(
            "{typed:?} apart, {showed:?} shown, {away} last, {:?}",
            self.told
        );
        // What the open checkout shows of the other device's work may lag; a move reads it.
        self.shows(MAIN_BRANCH, &told);
        self.shows("a", &told);
        let rows = with_shared(|shared| {
            let status = version_status(shared, checkout)?;
            let names = status.branches.iter().map(|row| row.name.clone());
            Some(names.collect::<Vec<_>>())
        });
        let mut found = String::new();
        for branch in rows.flatten().expect("the status is shown") {
            self.shows(&branch, &told);
            let texts = self.read();
            found += &texts.concat();
            if !showed.contains(&branch) {
                let left = self
                    .held
                    .changes
                    .get(&branch)
                    .and_then(|change| change.texts.as_ref());
                assert!(
                    left.is_none_or(|left| *left == texts),
                    "{branch} {texts:?}: {told}"
                );
            }
        }
        for text in &typed {
            assert!(
                found.contains(text),
                "{text} is on no branch: {told}: {found}"
            );
        }
        assert_eq!(error(checkout), None, "{told}");
    }

    /// Moves to `branch`, or finds it shown.
    fn shows(&self, branch: &str, told: &str) {
        let checkout = self.checkout;
        let revision = |shared: &Shared| shared.versions[&checkout].revision;
        self.rest();
        let before = with_shared(revision).expect("the status is shown");
        let step = VersionCommand::Switch {
            branch: branch.to_owned(),
        };
        version(checkout, step);
        wait_until(&format!("showed {branch} after {told}"), |shared| {
            // Told as it started and as it ended.
            settled(shared, checkout)
                && revision(shared) > before + 1
                && checkout_state(shared, checkout).is_some_and(|state| state.branch == branch)
        });
        assert_eq!(error(checkout), None, "{told}");
    }

    fn works_apart(&mut self, typed: &mut Vec<String>, showed: &mut BTreeSet<String>) {
        let work = self.drawn(4);
        if work & 1 == 0 {
            typed.push(self.types());
        }
        if work > 0 {
            let branch = self.other();
            let step = VersionCommand::Switch {
                branch: branch.clone(),
            };
            done(self.checkout, step, "moved to the branch apart");
            self.held.shown = branch.clone();
            showed.insert(branch);
        }
        if work > 1 {
            typed.push(self.types());
        }
    }
}
