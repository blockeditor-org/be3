use std::collections::BTreeMap;

use super::*;

use be_block_repository::{CheckoutContent, MAIN_BRANCH};
use be_sdk_api::{ConflictSide, VersionCommand};

/// How many seeds are walked, and how many steps each.
const SEEDS: u64 = 4;
const STEPS: usize = 30;

/// A branch's working change, as far as the test knows it: an undo of an older step merges, and
/// what came of it is read when the branch is next shown.
#[derive(Clone, Debug, Default)]
struct Change {
    text: Option<String>,
    /// What the version it was made on reads.
    on: Option<String>,
    /// Whether it holds what no version does.
    held: bool,
}

/// What the repository and the checkout hold: what each branch's newest version reads, each
/// branch's change, and the branch shown.
#[derive(Clone, Debug, Default)]
struct Held {
    saved: BTreeMap<String, String>,
    changes: BTreeMap<String, Change>,
    shown: String,
}

impl Held {
    fn shown(&mut self) -> &mut Change {
        self.changes.entry(self.shown.clone()).or_default()
    }

    fn go_to(&mut self, branch: &str) {
        self.shown = branch.to_owned();
        if !self.changes.get(branch).is_some_and(|change| change.held) {
            let saved = self.saved[branch].clone();
            let change = Change {
                text: Some(saved.clone()),
                on: Some(saved),
                held: false,
            };
            self.changes.insert(branch.to_owned(), change);
        }
    }
}

fn drawn(state: &mut u64, limit: usize) -> usize {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut mixed = *state;
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((mixed ^ (mixed >> 31)) % limit as u64) as usize
}

fn newest_step(checkout: Uuid) -> Option<Uuid> {
    with_shared(|shared| {
        let status = version_status(shared, checkout)?;
        Some(status.operations.first()?.id)
    })
    .flatten()
}

/// Runs `command` in `checkout`, and answers the step it was kept as.
fn done(checkout: Uuid, command: VersionCommand, told: &str) -> Uuid {
    let before = newest_step(checkout);
    version(checkout, command);
    wait_until(told, |shared| {
        settled(shared, checkout)
            && version_status(shared, checkout)
                .is_some_and(|status| status.operations.first().map(|step| step.id) != before)
    });
    let error = with_shared(|shared| version_status(shared, checkout)?.error.clone()).flatten();
    assert_eq!(error, None, "{told}");
    newest_step(checkout).expect("the step is kept")
}

/// What `note` reads once nothing is under way.
fn read(note: Uuid) -> String {
    rest();
    with_shared(|shared| text_of(shared, note))
        .flatten()
        .expect("the note is open")
}

fn rest() {
    wait_until("is at rest", |shared| shared.busy(true).is_empty());
}

fn conflicts(checkout: Uuid) -> Vec<Uuid> {
    rest();
    with_shared(|shared| checkout_state(shared, checkout))
        .flatten()
        .map(|state| state.conflicts.iter().map(|item| item.block).collect())
        .unwrap_or_default()
}

/// Two notes' worth of work goes on over three branches of one checkout, while another checkout
/// saves to one of them. Whatever is done on a branch, the others read as they were left when
/// they are shown again, or without changes as their newest version does.
#[test]
fn a_branch_reads_as_it_was_left_whatever_was_done_on_the_others() {
    for seed in 0..SEEDS {
        walk(seed);
    }
}

/// Reads what became of the change shown as a step merged something into it: that may be what its
/// version holds already. Where only a clash is left in it, or was in its version, what it is
/// next shown as is not told.
fn merged(checkout: Uuid, note: Uuid, change: &mut Change) {
    let clashes = !conflicts(checkout).is_empty();
    let held = with_shared(|shared| {
        let status = version_status(shared, checkout)?;
        let combines = status.working.as_ref()?.parents.len() > 1;
        Some(combines || !status.changes.is_empty())
    });
    change.held = held.flatten().expect("the status is shown");
    change.text = (change.held || !clashes).then(|| read(note));
}

/// A branch that is not the one shown.
fn other(held: &Held, state: &mut u64) -> String {
    let others: Vec<&String> = held
        .saved
        .keys()
        .filter(|name| **name != held.shown)
        .collect();
    others[drawn(state, others.len())].clone()
}

fn walk(seed: u64) {
    let harness = Harness::start();
    harness.connect();
    let mut state = seed;
    let versioned = start_versioning("one two three\n");
    let second = second_checkout(&versioned);
    let (checkout, note, theirs) = (
        versioned.checkout,
        versioned.note,
        copy_of(versioned.note, second),
    );
    for checkout in [checkout, second] {
        show_version(checkout, CheckoutContent::CONTENT_TYPE);
    }
    for note in [note, theirs] {
        hold(note, be_type_text::TextContent::CONTENT_TYPE);
    }
    wait_until("opened the notes", |shared| {
        text_of(shared, note).is_some()
            && text_of(shared, theirs).is_some()
            && settled(shared, checkout)
            && settled(shared, second)
    });

    let mut held = Held::default();
    held.saved.insert(MAIN_BRANCH.to_owned(), read(note));
    held.go_to(MAIN_BRANCH);
    for name in ["a", "b"] {
        let step = VersionCommand::CreateBranch { name: name.into() };
        done(checkout, step, "made the branch");
        held.saved.insert(name.into(), read(note));
        held.go_to(name);
    }
    // The last step, with what was held before it, until something else is done.
    let mut last: Option<(Uuid, Held)> = None;
    // Older steps, with the branch each changed the working change of.
    let mut older: Vec<(Uuid, String)> = Vec::new();
    let mut told = Vec::new();
    for step in 0..STEPS {
        let before = held.clone();
        let shown = held.shown.clone();
        let mut made = None;
        let choice = drawn(&mut state, 14);
        told.push(format!("{choice} on {shown}"));
        match choice {
            0..=3 => {
                let text = read(note);
                let at = drawn(&mut state, text.len());
                type_text(note, at, &format!("[{seed}.{step}]"));
                flush_and_send();
                let text = read(note);
                let change = held.shown();
                change.text = Some(text);
                change.held = true;
                last = None;
            }
            4..=6 => {
                let branch = other(&held, &mut state);
                let switch = VersionCommand::Switch {
                    branch: branch.clone(),
                };
                made = Some(done(checkout, switch, "moved to the branch"));
                held.go_to(&branch);
            }
            7 | 8 => {
                rest();
                let behind = with_shared(|shared| {
                    version_status(shared, checkout).is_some_and(|status| status.behind)
                });
                let command = match behind {
                    Some(true) => VersionCommand::Update,
                    _ if held.shown().held => VersionCommand::Finish {
                        description: format!("Step {step}"),
                    },
                    _ => continue,
                };
                let finishes = matches!(command, VersionCommand::Finish { .. });
                let id = done(checkout, command, "saved or brought in");
                made = Some(id);
                older.push((id, shown.clone()));
                let text = read(note);
                if finishes {
                    assert_eq!(
                        Some(&text),
                        before.changes[&shown].text.as_ref(),
                        "{told:?}"
                    );
                    held.saved.insert(shown.clone(), text);
                    held.shown().held = false;
                    held.go_to(&shown);
                } else {
                    let on = held.saved[&shown].clone();
                    held.shown().on = Some(on);
                    merged(checkout, note, held.shown());
                }
            }
            9 => {
                // Another checkout saves to main.
                version(second, VersionCommand::Update);
                wait_until("the other checkout is up to date", |shared| {
                    settled(shared, second)
                        && version_status(shared, second).is_some_and(|status| !status.behind)
                });
                let at = drawn(&mut state, read(theirs).len());
                type_text(theirs, at, &format!("<{seed}.{step}>"));
                flush_and_send();
                let finish = VersionCommand::Finish {
                    description: format!("Elsewhere {step}"),
                };
                let id = done(second, finish, "saved elsewhere");
                held.saved.insert(MAIN_BRANCH.to_owned(), read(theirs));
                wait_until("heard of the save elsewhere", |shared| {
                    version_status(shared, checkout).is_some_and(|status| {
                        status.operations.first().is_some_and(|step| step.id == id)
                    })
                });
                last = None;
            }
            10 => {
                let clashing = conflicts(checkout);
                if let Some(block) = clashing.first() {
                    let take = [
                        ConflictSide::Ours,
                        ConflictSide::Theirs,
                        ConflictSide::Merged,
                    ];
                    let resolve = VersionCommand::Resolve {
                        block_id: *block,
                        take: take[drawn(&mut state, take.len())],
                    };
                    let id = done(checkout, resolve, "resolved the clash");
                    made = Some(id);
                    older.push((id, shown.clone()));
                    merged(checkout, note, held.shown());
                }
            }
            11 | 12 => {
                let branch = other(&held, &mut state);
                let merge = VersionCommand::Merge { branch };
                let newest = newest_step(checkout);
                rest();
                let told = |shared: &Shared| shared.versions[&checkout].revision;
                let before_it = with_shared(told).expect("the status is shown");
                version(checkout, merge);
                wait_until("combined the branch", |shared| {
                    settled(shared, checkout)
                        && version_status(shared, checkout).is_some_and(|status| {
                            status.operations.first().map(|step| step.id) != newest
                                // Told as it started and as it ended, so it is not the last one's.
                                || (status.error.is_some() && told(shared) > before_it + 1)
                        })
                });
                // It says so where everything there is here already.
                if let Some(id) = newest_step(checkout).filter(|id| Some(*id) != newest) {
                    made = Some(id);
                    older.push((id, shown.clone()));
                    merged(checkout, note, held.shown());
                }
            }
            _ => {
                if let Some((id, was)) = last.take() {
                    done(
                        checkout,
                        VersionCommand::Undo { operation: id },
                        "undid the last",
                    );
                    older.retain(|(step, _)| *step != id);
                    held = was;
                } else if !older.is_empty() {
                    let (id, branch) = older.remove(drawn(&mut state, older.len()));
                    version(checkout, VersionCommand::Undo { operation: id });
                    wait_until("undid an older step", |shared| {
                        settled(shared, checkout)
                            && version_status(shared, checkout).is_some_and(|status| {
                                status
                                    .operations
                                    .iter()
                                    .any(|step| step.id == id && step.undone)
                            })
                    });
                    // What a later step moved is left alone, which the status says. What came of
                    // the change is read as long as it is shown, and may be nothing: then the
                    // branch is next shown as its version is.
                    let text = read(note);
                    let unsaved = with_shared(|shared| {
                        let status = version_status(shared, checkout)?;
                        let row = status.branches.iter().find(|row| row.name == branch)?;
                        Some(row.unsaved > 0)
                    });
                    let change = Change {
                        held: unsaved.flatten() == Some(true),
                        text: (branch == shown).then_some(text),
                        on: None,
                    };
                    held.changes.insert(branch, change);
                    // Its version may have gone back: start over from what the walk can tell.
                    return finish_walk(checkout, note, &held, &told);
                }
            }
        }
        if let Some(id) = made {
            last = Some((id, before));
        }
        check(checkout, note, &held, &told);
    }
    finish_walk(checkout, note, &held, &told);
}

/// The branch shown reads as it should, and each branch says whether it has changes. A merge may
/// leave a text reading as it did and still be one.
fn check(checkout: Uuid, note: Uuid, held: &Held, told: &[String]) {
    rest();
    let text = held.changes[&held.shown].text.as_ref();
    wait_until(
        &format!("reads {text:?} on {} after {told:?}", held.shown),
        |shared| {
            checkout_state(shared, checkout).is_some_and(|state| state.branch == held.shown)
                && text.is_none_or(|text| text_of(shared, note).as_ref() == Some(text))
        },
    );
    for (name, change) in &held.changes {
        let (Some(text), Some(on)) = (&change.text, &change.on) else {
            continue;
        };
        wait_until("each branch says what is not saved", |shared| {
            settled(shared, checkout)
                && version_status(shared, checkout).is_some_and(|status| {
                    let row = status.branches.iter().find(|branch| branch.name == *name);
                    row.is_some_and(|row| match row.unsaved {
                        0 => text == on,
                        _ => change.held,
                    })
                })
        });
    }
}

/// Every branch whose change is known is shown once more, as it was left.
fn finish_walk(checkout: Uuid, note: Uuid, held: &Held, told: &[String]) {
    let mut held = held.clone();
    let known: Vec<String> = held
        .changes
        .iter()
        .filter(|(_, change)| change.held && change.text.is_some())
        .map(|(name, _)| name.clone())
        .collect();
    for branch in known {
        if branch != held.shown {
            let switch = VersionCommand::Switch {
                branch: branch.clone(),
            };
            done(checkout, switch, "went back to the branch");
            held.go_to(&branch);
        }
        check(checkout, note, &held, told);
    }
}
