//! Work on the branches of one checkout, drawn from a seed, and what each reads after it.

use std::collections::{BTreeMap, BTreeSet};

use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::{ConflictSide, VersionCommand};

/// How many steps a walk takes.
const STEPS: usize = 24;

const NAMES: [&str; 3] = ["Note", "Other note", "Third note"];

/// What the notes of these names read, each none where the folder doesn't list one.
type Texts = [Option<String>; 3];

/// Between the texts of notes of one name.
const BESIDE: &str = "-- and --\n";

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

pub(crate) struct Walk {
    seed: u64,
    state: u64,
    harness: Harness,
    /// The personal space, where the checkouts lie in a folder that somebody else shares, if they
    /// don't lie in this account's own.
    shared: Option<(Uuid, Sharer)>,
    /// Whether they are at it, on their own device.
    theirs: bool,
    checkout: Uuid,
    /// Another checkout, which saves to main.
    elsewhere: Uuid,
    held: Held,
    typed: usize,
    told: Vec<String>,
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

/// All that `texts` say.
fn said(texts: &Texts) -> String {
    texts.iter().flatten().cloned().collect()
}

/// The block versioned in `checkout`.
fn folder_of(checkout: Uuid) -> Uuid {
    let state = with_shared(|shared| checkout_state(shared, checkout)).flatten();
    state.and_then(|state| state.root).expect("it has a root").0
}

impl Walk {
    pub(crate) fn start(seed: u64) -> Self {
        let harness = Harness::relayed();
        let shared = (seed % 3 == 2).then(|| (harness.personal(), sharer(&harness)));
        let place = match &shared {
            Some((_, sharer)) => {
                let folder = folder_shared_by(sharer, harness.account);
                be_block_graph::BlockParent::Block(folder)
            }
            None => {
                harness.connect();
                be_block_graph::BlockParent::Root
            }
        };
        let versioned = start_versioning_in(place, "one two three\n");
        let (checkout, second) = (versioned.checkout, Uuid::new_v4());
        create(
            second,
            be_type_text::TextContent::CONTENT_TYPE,
            be_block_graph::BlockParent::Block(versioned.folder),
            be_block_content::BlockMetadata::named(NAMES[1]),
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
            shared,
            theirs: false,
            checkout,
            elsewhere,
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

    fn connect(&self) {
        match &self.shared {
            Some((personal, sharer)) if self.theirs => {
                start(sharer.someone.config(&self.harness, *personal));
            }
            Some((personal, _)) => self.harness.start_in(*personal),
            None => self.harness.connect(),
        }
    }

    /// Whoever isn't at it goes on, where the checkouts are shared.
    fn hands_over(&mut self) {
        flush_and_send();
        self.rest();
        let checkout = self.checkout;
        let folder = folder_of(checkout);
        let notes = self.notes(checkout).concat();
        let left = |shared: &Shared| {
            let texts = notes.iter().map(|note| text_of(shared, *note));
            let folder = shared.blocks.get(&folder)?;
            let folder = be_type_workspace::FolderContent::decode(folder.bytes()).ok()?;
            let status = version_status(shared, checkout)?;
            let steps = status.operations.iter().map(|step| (step.id, step.undone));
            let told = (steps.collect::<Vec<_>>(), status.behind);
            let state = checkout_state(shared, checkout)?;
            Some((
                texts.collect::<Vec<_>>(),
                folder.root().blocks(),
                state,
                told,
            ))
        };
        let before = with_shared(&left).flatten();
        assert!(before.is_some(), "all of it is shown");
        quit();
        self.theirs = !self.theirs;
        self.connect();
        self.show();
        for note in &notes {
            hold(*note, be_type_text::TextContent::CONTENT_TYPE);
        }
        wait_until("shows what the other left", |shared| left(shared) == before);
    }

    /// Shows the checkouts, as after a start.
    fn show(&self) {
        for checkout in [self.checkout, self.elsewhere] {
            show_version(checkout, CheckoutContent::CONTENT_TYPE);
            wait_until("shows the checkout", |shared| {
                settled(shared, checkout) && checkout_state(shared, checkout).is_some()
            });
            self.notes(checkout);
        }
    }

    /// The notes the folder of `checkout` lists, by name, each opened: more than one where a branch
    /// has a third note of its own beside one typed in on another.
    fn notes(&self, checkout: Uuid) -> [Vec<Uuid>; 3] {
        let folder = folder_of(checkout);
        hold(folder, be_type_workspace::FolderContent::CONTENT_TYPE);
        let listed = std::cell::RefCell::new([const { Vec::new() }; 3]);
        wait_until("lists the notes", |shared| {
            let Some(held) = shared.blocks.get(&folder) else {
                return false;
            };
            let held = be_type_workspace::FolderContent::decode(held.bytes());
            let mut notes = [const { Vec::new() }; 3];
            for block in held.expect("the folder decodes").root().blocks() {
                let block = match shared.graph.scope_of(folder) {
                    Some(scope) => {
                        let role = be_sdk_api::BlockIdRole::Existing;
                        shared.graph.to_real(scope, block, role)
                    }
                    None => block,
                };
                let Some(node) = shared.graph.get(block) else {
                    return false;
                };
                let name = node.metadata.name();
                let at = NAMES.iter().position(|of| Some(*of) == name.as_deref());
                let at = at.expect("only the notes are listed");
                assert!(!notes[at].contains(&block), "a note is listed once");
                notes[at].push(block);
            }
            listed.replace(notes);
            true
        });
        let found: [Vec<Uuid>; 3] = listed.into_inner();
        for note in found.iter().flatten() {
            hold(*note, be_type_text::TextContent::CONTENT_TYPE);
        }
        wait_until("opened the notes", |shared| {
            let mut notes = found.iter().flatten();
            notes.all(|note| text_of(shared, *note).is_some())
        });
        found
    }

    fn drawn(&mut self, limit: usize) -> usize {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % limit as u64) as usize
    }

    /// Nothing is under way, and what is open reads as its block does: a command that wrote it is
    /// done before the editors hear of it.
    fn rest(&self) {
        let checkout = self.checkout;
        wait_until("is at rest", |shared| {
            let mut open = shared.replica_heads.iter();
            shared.busy(true).is_empty()
                && settled(shared, checkout)
                && open.all(|(block, (head, _))| {
                    let node = shared.graph.get(*block);
                    node.is_none_or(|node| node.head == *head)
                })
        });
    }

    /// What the notes read once nothing is under way.
    fn read(&self) -> Texts {
        self.rest();
        self.reads(self.checkout)
    }

    fn reads(&self, checkout: Uuid) -> Texts {
        let read = |note| with_shared(|shared| text_of(shared, note)).flatten();
        self.notes(checkout).map(|notes| {
            let texts = notes
                .into_iter()
                .map(|note| read(note).expect("the note is open"));
            let mut texts: Vec<String> = texts.collect();
            texts.sort();
            (!texts.is_empty()).then(|| texts.join(BESIDE))
        })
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
        let notes: Vec<Uuid> = self.notes(self.checkout).into_iter().flatten().collect();
        let note = notes[self.drawn(notes.len())];
        self.typed += 1;
        let text = format!("[{}.{}]", self.seed, self.typed);
        // Where it goes is drawn over what the note reads as it is typed: a move may be writing it.
        let mut editor = Editor::<be_type_text::TextContent>::attach(note);
        editor.wait("was sent the note", |_| true);
        let length = be_type_text::TextBlock::text(editor.content()).len();
        let at = self.drawn(length.max(1));
        type_into(&mut editor, at, &text);
        // Where a move writes the note just then, the editor sends it again.
        editor.until("had it taken", |editor| editor.mirror.pending() == 0);
        text
    }

    /// Adds the third note, or takes it out of the folder. One another program made has nothing in it
    /// yet.
    fn adds_or_removes(&mut self) {
        let folder = folder_of(self.checkout);
        let change = match self.notes(self.checkout)[2].first() {
            Some(&note) => be_block_content::ChildChange::Delete(note),
            None if self.shared.is_none() && self.drawn(2) == 0 => {
                let note = runtime().block_on(async {
                    let metadata = be_block_content::BlockMetadata::named(NAMES[2]);
                    let other = self.harness.outside_peer().await;
                    let (note, of) = (Uuid::new_v4(), be_type_text::TextContent::CONTENT_TYPE);
                    let within = be_block_graph::BlockParent::Block(folder);
                    let made = other.create_block(note, of, within, &metadata, false).await;
                    made.expect("the note is made").id
                });
                wait_until("heard of the note", |shared| {
                    shared.graph.get(note).is_some()
                });
                be_block_content::ChildChange::Add(note)
            }
            None => {
                let note = Uuid::new_v4();
                self.typed += 1;
                let text = format!("seven [{}.{}] eight\n", self.seed, self.typed);
                create(
                    note,
                    be_type_text::TextContent::CONTENT_TYPE,
                    be_block_graph::BlockParent::Block(folder),
                    be_block_content::BlockMetadata::named(NAMES[2]),
                    Some(be_type_text::TextBlock::of(&text).written()),
                    false,
                );
                be_block_content::ChildChange::Add(note)
            }
        };
        assert!(made(change_child(
            folder,
            be_type_workspace::FolderContent::CONTENT_TYPE,
            change
        )));
        flush_and_send();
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

    pub(crate) fn go(mut self) -> Self {
        // The last step, with what was held before it, until something else is done.
        let mut last: Option<(Uuid, Held)> = None;
        // Older steps, with the branch each changed the working change of, and whether it saved.
        let mut older: Vec<(Uuid, String, bool)> = Vec::new();
        for step in 0..STEPS {
            if self.shared.is_some() && self.drawn(4) == 0 {
                self.hands_over();
                self.told.push(format!("theirs: {}", self.theirs));
            }
            let before = self.held.clone();
            let shown = self.held.shown.clone();
            let checkout = self.checkout;
            let mut made = None;
            let choice = self.drawn(20);
            self.told.push(format!("{choice} on {shown}"));
            match choice {
                0..=3 | 18 | 19 => {
                    if choice < 4 {
                        self.types();
                    } else {
                        self.adds_or_removes();
                    }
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
                    let id = match finishes {
                        true => Some(done(checkout, command, "saved")),
                        false => self.brings_in(command),
                    };
                    let Some(id) = id else { continue };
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
                    if let Some(id) = self.brings_in(VersionCommand::Merge { branch }) {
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
        self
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
        // The move writes these; what one of a note that comes back reads was it already.
        let differs = |at: &usize| now[*at].is_some() && wanted[*at] != now[*at];
        let differ = (0..2).filter(differs).count();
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
            self.connect();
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
            // A note typed in stays, though the branch has none.
            let (Some(held), Some(wanted)) = (held, wanted) else {
                let told = (&text, &self.told);
                assert!(wanted.is_none(), "a note is gone: {told:?}");
                assert!(
                    held.as_ref()
                        .is_none_or(|held| types && held.contains(&text)),
                    "a note stayed: {told:?}"
                );
                continue;
            };
            let without = match types {
                true => held.replace(&text, ""),
                false => held.clone(),
            };
            // Typed on a line the two branches write differently, or in a note that is the other
            // branch's alone, both are kept.
            let marks = |text: &str| text.matches("<<<<<<<").count() + text.matches(BESIDE).count();
            let clashes = marks(held) > marks(wanted);
            let kept = without == *wanted
                || types && clashes && wanted.lines().all(|line| without.contains(line));
            assert!(
                kept,
                "{held:?} for {wanted:?}, {text} was typed: {:?}",
                self.told
            );
        }
        if types {
            let all = said(&texts);
            assert_eq!(all.matches(&text).count(), 1, "{text}: {:?}", self.told);
        }
        let change = self.held.shown();
        change.texts = Some(texts);
        change.held = Some(change.held == Some(true) || types);
        true
    }

    /// Another checkout saves to main.
    fn saves_elsewhere(&mut self, step: usize) {
        let elsewhere = self.elsewhere;
        version(elsewhere, VersionCommand::Update);
        wait_until("the other checkout is up to date", |shared| {
            settled(shared, elsewhere)
                && version_status(shared, elsewhere).is_some_and(|status| !status.behind)
        });
        self.rest();
        let note = self.notes(elsewhere)[0][0];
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
        let texts = self.reads(elsewhere);
        self.held.saved.insert(MAIN_BRANCH.to_owned(), Some(texts));
        let checkout = self.checkout;
        wait_until("heard of the save elsewhere", |shared| {
            version_status(shared, checkout)
                .is_some_and(|status| status.operations.first().is_some_and(|step| step.id == id))
        });
    }

    /// Brings something into the branch shown. No step where everything there is here already.
    fn brings_in(&self, command: VersionCommand) -> Option<Uuid> {
        let updates = matches!(command, VersionCommand::Update);
        let checkout = self.checkout;
        self.rest();
        let newest = newest_step(checkout);
        let told = |shared: &Shared| shared.versions[&checkout].revision;
        let before = with_shared(told).expect("the status is shown");
        version(checkout, command);
        wait_until("brought it in", |shared| {
            settled(shared, checkout)
                && version_status(shared, checkout).is_some_and(|status| {
                    status.operations.first().map(|step| step.id) != newest
                        // Told as it started and as it ended, so it is not the last one's.
                        || (told(shared) > before + 1
                            && (status.error.is_some() || updates && !status.behind))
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
            checkout_state(shared, checkout).is_some_and(|state| state.branch == held.shown)
        });
        if let Some(texts) = texts {
            assert_eq!(self.read(), *texts, "{told}");
        }
        for (name, change) in &held.changes {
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

    /// This device and another work on the checkout apart, and meet. All that was typed is on one
    /// branch, and a branch neither showed reads as it was left.
    pub(crate) fn goes_apart(mut self) {
        self.harness.relay().offline(true);
        wait_until("noticed the server was gone", |shared| !shared.connected);
        let mut typed = Vec::new();
        let mut showed = BTreeSet::from([self.held.shown.clone()]);
        self.works_apart(&mut typed, &mut showed);
        let away = self.held.shown.clone();
        kill();

        self.harness.relay().offline(false);
        match &self.shared {
            Some(_) => {
                self.theirs = true;
                self.connect();
            }
            None => start(
                self.harness
                    .config(self.harness.directory.join("other device")),
            ),
        }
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

        self.theirs = false;
        self.connect();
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
        let mut found = Vec::new();
        for branch in rows.flatten().expect("the status is shown") {
            self.shows(&branch, &told);
            let texts = self.read();
            found.push(said(&texts));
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
            let has = |read: &&String| {
                // Another may have been typed inside it.
                let mut left = (*read).clone();
                for _ in &typed {
                    for other in typed.iter().filter(|other| *other != text) {
                        left = left.replace(other, "");
                    }
                }
                left.contains(text)
            };
            let on = found.iter().filter(has).count();
            assert_eq!(on, 1, "branches that have {text}: {told}: {found:?}");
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
        let work = self.drawn(6);
        if work & 1 == 0 {
            typed.push(self.types());
        }
        if work > 3 {
            // The other device may have made one of this name.
            let name = format!("new-{}", self.drawn(2) as u64 + self.typed as u64 * 2);
            let step = VersionCommand::CreateBranch { name: name.clone() };
            done(self.checkout, step, "made a branch apart");
            self.held.shown = name.clone();
            showed.insert(name);
        } else if work > 0 {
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
