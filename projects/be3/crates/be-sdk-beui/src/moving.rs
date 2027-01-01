//! What moving blocks and what else is done to them says: who gains access where they go, as they
//! are asked to go there, and what was done, with Undo beside it.

use std::cell::RefCell;

use beui::reactive::*;
use uuid::Uuid;

use crate::{BlockParent, Editor, MovedBlock, Task};

/// Said where who gains access can't be told, as offline.
pub const CANNOT_TELL: &str = "Can\u{2019}t tell who gains access right now.";

/// Who gains access to blocks by a move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gaining {
    /// It is asked.
    Asking,
    /// This many people who may not view one of them now.
    People(u32),
    /// It can't be told (`CANNOT_TELL`).
    Unknown,
}

impl Gaining {
    /// What a move to the place called `place` is called: that, or how many people it shares with.
    pub fn move_to(self, place: &str) -> String {
        match self {
            Self::People(1) => "Move and share with 1 person".to_owned(),
            Self::People(people) if people > 1 => format!("Move and share with {people} people"),
            _ => format!("Move to {place}"),
        }
    }
}

/// Who gains access by the move of blocks to a place that `asked` names, asked of the host as that
/// changes.
pub fn use_gaining(editor: Editor, asked: Memo<Option<(Vec<MovedBlock>, Uuid)>>) -> Memo<Gaining> {
    let told = create_signal(Gaining::People(0));
    let asking = store(RefCell::new(None::<Task>));
    create_effect(move || {
        // A link shows nobody what it leads to.
        let moves = asked.get().map(|(blocks, place)| {
            let blocks = blocks.into_iter().filter(|block| !block.linked);
            (
                blocks.map(|block| block.block_id).collect::<Vec<_>>(),
                place,
            )
        });
        if let Some(before) = asking.with(|asking| asking.take()) {
            before.cancel();
        }
        let Some((blocks, place)) = moves.filter(|(blocks, _)| !blocks.is_empty()) else {
            return told.set(Gaining::People(0));
        };
        told.set(Gaining::Asking);
        let task = editor.then(editor.count_gaining(blocks, place), move |counted| {
            told.set(counted.map_or(Gaining::Unknown, Gaining::People));
        });
        asking.with(|asking| *asking.borrow_mut() = Some(task));
    });
    create_memo(move || told.get())
}

/// What blocks are called together by their `names`: the one by its own.
pub fn called<'a>(mut names: impl ExactSizeIterator<Item = &'a String>) -> String {
    match (names.len(), names.next()) {
        (1, Some(name)) => format!("\u{201c}{name}\u{201d}"),
        (count, _) => format!("{count} blocks"),
    }
}

/// What a move of blocks, `named` together, to the place called `name` did.
pub fn moved_to(named: &str, name: &str) -> String {
    format!("{named} moved to {name}")
}

/// Something done to blocks as one act.
#[derive(Clone, Debug, PartialEq)]
pub struct Done {
    /// The changes asked for (`Editor::step_changes`).
    pub changes: Vec<Uuid>,
    /// What was done, for the person to read once it is.
    pub said: String,
}

impl Done {
    /// Says what was done once it is, with Undo beside it, which runs `undo`. Nothing is said of what
    /// the host refused, which it told of itself.
    pub fn tell(self, editor: Editor, undo: impl Fn() + 'static) {
        if self.changes.is_empty() {
            return;
        }
        let said = self.said;
        let _ = editor.then(editor.changes_made(&self.changes), move |made| {
            if made {
                editor.offer(said, "Undo", undo);
            }
        });
    }

    /// Says what was done as [`Self::tell`] does, where no history keeps it: Undo takes it back.
    pub fn tell_alone(self, editor: Editor) {
        let changes = self.changes.clone();
        self.tell(editor, move || take_back(editor, &changes));
    }
}

/// Takes back `changes`, and nothing done since.
pub fn take_back(editor: Editor, changes: &[Uuid]) {
    let _ = editor.then(editor.step_changes(changes, true), |_| {});
}

/// Moves `blocks` to `place`, a block called `name`: `named` is what they are called together, and
/// each goes with its type. One that is there already stays.
pub fn move_blocks(
    editor: Editor,
    blocks: &[(MovedBlock, Uuid)],
    named: &str,
    (place, name): (Uuid, &str),
) -> Done {
    let elsewhere = blocks
        .iter()
        .filter(|(block, _)| block.from != BlockParent::Block(place));
    let changes = elsewhere.map(|(block, block_type)| {
        editor.move_block(block.block_id, *block_type, block.from, place, block.linked)
    });
    Done {
        changes: changes.collect(),
        said: moved_to(named, name),
    }
}
