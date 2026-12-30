use std::collections::{BTreeMap, BTreeSet};

use be_wasm_schema::Schema;
use uuid::Uuid;

use crate::{Conflict, Entry, Plan, Sides, Tree, carry_conflicts, merge, merge_blocks};

/// A block as a tree has it, if it does.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Held {
    pub entry: Option<Entry>,
    pub conflict: Option<Conflict>,
}

/// What a change not saved yet makes of a block where a branch has it as `on`.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Form {
    pub on: Held,
    pub made: Held,
}

impl Form {
    pub(crate) fn entries(&self) -> impl Iterator<Item = &Entry> {
        [&self.on, &self.made].into_iter().flat_map(|held| {
            let sides = held.conflict.iter().flat_map(Conflict::sides);
            held.entry.iter().chain(sides)
        })
    }
}

impl Tree {
    pub(crate) fn held(&self, block: Uuid) -> Held {
        Held {
            entry: self.entries.get(&block).cloned(),
            conflict: self.conflicts.get(&block).cloned(),
        }
    }

    fn hold(&mut self, block: Uuid, held: Held) {
        match held.entry {
            Some(entry) => self.entries.insert(block, entry),
            None => self.entries.remove(&block),
        };
        match held.conflict {
            Some(conflict) => self.conflicts.insert(block, conflict),
            None => self.conflicts.remove(&block),
        };
    }
}

/// A change not saved yet, on its way to another branch. Of each block it changes, it keeps what
/// it makes of it on every branch it was on (`Tree::carried`): back on one that still has the
/// block so, the block reads as it did there, whatever the others made of it, with what was done
/// since on top.
pub struct Carry<'a> {
    parent: &'a Tree,
    now: &'a Tree,
    forms: BTreeMap<Uuid, Vec<Form>>,
    behind: Vec<Behind>,
}

/// What was done to a block on this branch, `before` to `since`, that form `at` of it lacks.
struct Behind {
    block: Uuid,
    at: usize,
    before: Held,
    since: Held,
}

impl Conflict {
    /// Our side with what was done from `came`, what the merge that found the conflict made of the
    /// block, to `now`. It is still in conflict where someone wrote in text that shows both sides.
    fn ours_since(&self, came: &Held, now: &Held) -> Held {
        let (Some(ours), Some(came), Some(entry)) = (&self.ours, &came.entry, &now.entry) else {
            return now.clone();
        };
        let mut entry = entry.clone();
        if entry.parent == came.parent {
            entry.parent = ours.parent;
        }
        let resolved = now.conflict.is_none();
        if !resolved && entry.metadata.defined == came.metadata.defined {
            entry.metadata.defined.clone_from(&ours.metadata.defined);
        }
        let mut conflict = None;
        if !resolved && entry.content == came.content {
            entry.content.clone_from(&ours.content);
            entry.references.clone_from(&ours.references);
            entry.metadata.derived.clone_from(&ours.metadata.derived);
        } else if came.content != ours.content {
            conflict.clone_from(&now.conflict);
        }
        Held {
            entry: Some(entry),
            conflict,
        }
    }
}

impl<'a> Carry<'a> {
    /// The change that `now` makes on `parent`, the branch's own tree.
    pub fn new(parent: &'a Tree, now: &'a Tree) -> Self {
        let mut carry = Self {
            parent,
            now,
            forms: BTreeMap::new(),
            behind: Vec::new(),
        };
        for block in blocks([parent, now]) {
            let (on, made) = (parent.held(block), now.held(block));
            let mut forms = now.carried.get(&block).cloned().unwrap_or_default();
            match forms.iter().position(|form| form.on == on) {
                Some(here) => carry.catch_up(block, &mut forms, here, made),
                None if on == made => continue,
                None => forms = vec![Form { on, made }],
            }
            carry.forms.insert(block, forms);
        }
        carry
    }

    fn catch_up(&mut self, block: Uuid, forms: &mut [Form], here: usize, made: Held) {
        let came = std::mem::replace(&mut forms[here].made, made.clone());
        if came == made {
            return;
        }
        // What was removed, and kept by the branch that has it otherwise, is there again.
        let restored = matches!(&came.conflict, Some(conflict) if conflict.ours.is_none());
        let (before, since) = match &came.conflict {
            Some(conflict) if !restored => (
                Held {
                    entry: conflict.ours.clone(),
                    conflict: None,
                },
                conflict.ours_since(&came, &made),
            ),
            _ => (
                Held {
                    entry: came.entry.clone(),
                    conflict: None,
                },
                made,
            ),
        };
        for (at, form) in forms.iter_mut().enumerate() {
            if at == here {
                continue;
            }
            if restored && form.made.entry.is_none() {
                form.made = form.on.clone();
            }
            if since.entry.is_none() || form.made == before {
                form.made = since.clone();
            } else {
                self.behind.push(Behind {
                    block,
                    at,
                    before: before.clone(),
                    since: since.clone(),
                });
            }
        }
    }

    /// The next merge of what was changed since the change came here into what it is elsewhere,
    /// whose outcome `caught_up` takes.
    pub fn behind(&self) -> Option<Plan> {
        let Behind {
            block,
            at,
            before,
            since,
        } = self.behind.last()?;
        let of = |held: &Held| {
            let mut tree = Tree::default();
            tree.hold(*block, held.clone());
            tree
        };
        let sides = Sides {
            base: &of(before),
            ours: &of(since),
            theirs: &of(&self.forms[block][*at].made),
        };
        let mut plan = merge_blocks(&sides);
        carry_conflicts(&mut plan, &sides);
        Some(plan)
    }

    pub fn caught_up(&mut self, tree: &Tree) {
        if let Some(Behind { block, at, .. }) = self.behind.pop()
            && let Some(forms) = self.forms.get_mut(&block)
        {
            forms[at].made = tree.held(block);
        }
    }

    /// The change made on `onto`, the tree of the branch it goes to.
    pub fn onto(&self, onto: &Tree) -> Plan {
        let (mut base, mut ours) = (self.parent.clone(), self.now.clone());
        for (block, forms) in &self.forms {
            let there = onto.held(*block);
            // Elsewhere it goes by the branch it was made on: another may have part of it.
            let form = forms
                .iter()
                .find(|form| form.on == there)
                .or_else(|| forms.iter().find(|form| form.made.conflict.is_none()))
                .or(forms.last());
            if let Some(form) = form {
                base.hold(*block, form.on.clone());
                ours.hold(*block, form.made.clone());
            }
        }
        merge(&base, &ours, onto)
    }

    /// `tree`, what became of the change on `onto`, with what it is elsewhere.
    pub fn landed(mut self, mut tree: Tree, onto: &Tree) -> Tree {
        for block in blocks([self.parent, self.now, &tree, onto]) {
            let (on, made) = (onto.held(block), tree.held(block));
            let mut forms = match self.forms.remove(&block) {
                Some(forms) => forms,
                None if on == made => continue,
                // Only the merge changed it, as one whose parent this branch lacks.
                None => vec![Form {
                    on: self.parent.held(block),
                    made: self.now.held(block),
                }],
            };
            match forms.iter_mut().find(|form| form.on == on) {
                Some(form) => form.made = made,
                None => forms.push(Form { on, made }),
            }
            if forms.iter().any(|form| form.on != form.made) {
                tree.carried.insert(block, forms);
            }
        }
        tree
    }
}

fn blocks<const N: usize>(trees: [&Tree; N]) -> BTreeSet<Uuid> {
    let of = |tree: &&Tree| {
        let entries = tree.entries.keys().chain(tree.carried.keys());
        entries.copied().collect::<Vec<_>>()
    };
    trees.iter().flat_map(of).collect()
}
