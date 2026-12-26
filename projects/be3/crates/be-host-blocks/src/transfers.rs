//! The transfers of blocks between containers an editor asks for (delete, move, place,
//! reorder, copy in place, restore; projects/be3/guides/blocks/host.md, "Children, duplication and
//! holding"), which be-host and
//! the block stack's instance run alike: each change goes through the container's type, which
//! answers whether it made it (`be_host_stack::ChildChanged`), a block left where it was when a
//! type refuses it, and the person told why. What the host that runs them reaches of its blocks is
//! a `TransferHost`'s.

use be_block_content::{BlockMove, ChildChange, DeletedFrom, MoveStep, MovedBlock};
use be_block_graph::BlockParent;
use be_host_stack::{ChildAnswer, ChildChanged};
use uuid::Uuid;

use crate::artifacts::editor_access;

/// Where a block an editor moves or deletes is taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarDragSource {
    Root,
    Orphaned,
    Block(Uuid),
    /// The account's Unfiled, which lists nothing, so taking a block out edits nothing.
    Unfiled,
}

/// What the transfers reach of the host that runs them: the types it knows its blocks by, and
/// where it shows a copy an Unlink made. Containers change through the stack itself
/// (`be_host_stack::change_child`), each by its type.
pub trait TransferHost {
    /// The type of `block`, as the host knows it.
    fn block_type_of(&self, block: Uuid) -> Option<Uuid>;
    /// Keeps `block_type` as `block`'s type, which a command named.
    fn remember_type(&mut self, block: Uuid, block_type: Uuid);
    /// Shows the copy `copy` (of type `block_type`) an Unlink put in `container`, as it shows a
    /// block an editor opens there.
    fn show_copy(&mut self, container: Uuid, copy: Uuid, block_type: Uuid);
}

/// Whether the container `block`'s type is known, so its content can be changed through it:
/// the type is kept (`TransferHost::remember_type`) once it is.
fn ensure_container(host: &mut impl TransferHost, block: Uuid) -> bool {
    let Some(block_type) = host.block_type_of(block) else {
        return false;
    };
    host.remember_type(block, block_type);
    true
}

/// Changes `container`'s content through its type, as a step of the move `of` if it is part of
/// one: none while the host does not know the type or the stack does not have the type yet,
/// otherwise what the type answers.
fn change_child(
    host: &impl TransferHost,
    container: Uuid,
    change: ChildChange,
    of: Option<&(BlockMove, MoveStep)>,
) -> Option<ChildChanged> {
    let block_type = host.block_type_of(container)?;
    match of {
        Some((of, step)) => {
            be_host_stack::change_for_move(container, block_type, of.clone(), *step)
        }
        None => be_host_stack::change_child(container, block_type, change),
    }
}

/// Takes the move `of` back in `container` (`undone`), or makes it again there, as `change_child`.
fn step_move(
    host: &impl TransferHost,
    container: Uuid,
    of: &BlockMove,
    undone: bool,
) -> Option<ChildChanged> {
    let step = match undone {
        true => MoveStep::Undone,
        false => MoveStep::Redone,
    };
    let block_type = host.block_type_of(container)?;
    be_host_stack::change_for_move(container, block_type, of.clone(), step)
}

/// What `container`'s type's manifest says of its children, none while it is not known yet.
fn children_of(host: &impl TransferHost, container: Uuid) -> Option<be_sdk_api::ChildOperations> {
    Some(be_host_stack::apps::block_type(host.block_type_of(container)?)?.children)
}

/// Moves `child` after `after` in `container`, refused at once by a type whose manifest keeps no
/// order.
fn reorder_child(
    host: &impl TransferHost,
    container: Uuid,
    child: Uuid,
    after: Option<Uuid>,
) -> Option<ChildChanged> {
    if !children_of(host, container)?.reorder {
        return Some(ChildChanged::refused());
    }
    change_child(
        host,
        container,
        ChildChange::Reorder {
            block: child,
            after,
        },
        None,
    )
}

/// Puts a new copy of the child `source` in its place in `container` (Unlink), answering the
/// copy's id and what the type did (`be_host_stack::replace_with_copy`), none while the type or
/// the source is not known yet.
fn copy_in_place(
    host: &impl TransferHost,
    container: Uuid,
    source: Uuid,
) -> Option<(Uuid, ChildChanged)> {
    let copy = Uuid::now_v7();
    be_host_stack::replace_with_copy(container, host.block_type_of(container)?, source, copy)
        .map(|answer| (copy, answer))
}

/// The account's Unfiled once the graph has it at the root.
fn unfiled() -> Option<Uuid> {
    let block = be_host_stack::unfiled()?;
    be_host_stack::node(block)
        .is_some_and(|node| node.parent == Some(BlockParent::Root))
        .then_some(block)
}

/// The transfers, reorders, copies, undos and redos under way.
#[derive(Default)]
pub struct Transfers {
    transfers: Vec<PendingTransfer>,
    reorders: Vec<PendingReorder>,
    copies: Vec<PendingCopy>,
    steps: Vec<PendingStep>,
    /// The account and organization what is under way was queued for (`hold_for`).
    identity: Option<(Uuid, Uuid)>,
}

/// How long a transfer waits for the graph to list a block it gives another parent
/// (`child_unchecked`), or anything under way for a container's type to be known (`stalled`),
/// by the frame clock, before it is dropped.
pub const UNLISTED_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// The most transfers that may wait for their block to be listed at once: one more is refused.
pub const MAX_UNLISTED: usize = 64;

impl Transfers {
    /// Queues what an editor's `command` asks of `block`, when it is a transfer
    /// (`is_transfer`): a delete, move, placement, reorder, unlink (a copy in its place),
    /// restore, or an undo or redo, which may come to a move. Any other command is not one of the
    /// transfers', which leave it alone.
    pub fn queue(
        &mut self,
        host: &mut impl TransferHost,
        block: Uuid,
        command: be_sdk_api::BlockCommand,
    ) {
        use be_sdk_api::BlockCommand;
        match command {
            BlockCommand::Unlink { container } => {
                self.queue_copy(host, block, Uuid::from_bytes(container))
            }
            BlockCommand::Delete { block_type, source } => self.queue_delete(
                host,
                block,
                Uuid::from_bytes(block_type),
                drag_source(source),
            ),
            BlockCommand::Move {
                block_type,
                source,
                destination,
                is_reference,
            } => self.queue_move(
                host,
                block,
                Uuid::from_bytes(block_type),
                drag_source(source),
                Uuid::from_bytes(destination),
                is_reference,
            ),
            BlockCommand::Reorder { parent, after } => self.queue_reorder(
                host,
                block,
                Uuid::from_bytes(parent),
                after.map(Uuid::from_bytes),
            ),
            BlockCommand::Restore => self.restore(host, block),
            BlockCommand::Undo if editor_access(block).can_edit() => {
                self.queue_step(host, block, true);
            }
            BlockCommand::Redo if editor_access(block).can_edit() => {
                self.queue_step(host, block, false);
            }
            BlockCommand::Place {
                block_type,
                parent,
                linked,
            } => self.queue_placement(
                host,
                block,
                Uuid::from_bytes(block_type),
                Uuid::from_bytes(parent),
                linked,
            ),
            _ => {}
        }
    }

    /// Runs what is under way as a frame does: undos and redos, transfers,
    /// then reorders, then copies.
    pub fn step(&mut self, host: &mut impl TransferHost) {
        self.step_at(host, be_host_base::host::now());
    }

    /// Runs what is under way at `now`, by the frame clock, as `step` does.
    pub(crate) fn step_at(&mut self, host: &mut impl TransferHost, now: std::time::Duration) {
        self.process_steps_at(host, now);
        self.process_transfers_at(host, now);
        self.process_reorders_at(host, now);
        self.process_copies_at(host, now);
    }

    /// Why a driver should wait on them, by kind.
    pub fn busy(&self) -> [(bool, &'static str); 4] {
        [
            (!self.steps.is_empty(), "an undo is pending"),
            (!self.transfers.is_empty(), "a transfer is pending"),
            (!self.reorders.is_empty(), "a reorder is pending"),
            (!self.copies.is_empty(), "a copy is pending"),
        ]
    }

    /// How many are under way.
    pub fn len(&self) -> usize {
        self.steps.len() + self.transfers.len() + self.reorders.len() + self.copies.len()
    }

    /// Whether nothing is under way.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Lets go of everything under way, as another account signs in or the account signs out:
    /// each was checked against the account's access as it was queued, and is not the next
    /// account's to run. A transfer waiting for its block to be listed stops placing it.
    pub fn forget_moves(&mut self) {
        for transfer in self.transfers.drain(..) {
            be_host_stack::placing(transfer.child, false);
        }
        self.reorders.clear();
        self.copies.clear();
        self.steps.clear();
    }

    /// Holds what is under way for `identity`, the account and organization open now
    /// (`be_host_stack::identity`): another than before (signed out, or another account or
    /// organization) forgets it all (`forget_moves`). Answers whether it did.
    pub fn hold_for(&mut self, identity: Option<(Uuid, Uuid)>) -> bool {
        if self.identity == identity {
            return false;
        }
        self.identity = identity;
        self.forget_moves();
        true
    }

    /// Every block what is under way moves, reorders or copies, for a host to keep the types it
    /// was told of only while they are needed.
    pub fn blocks(&self) -> impl Iterator<Item = Uuid> + '_ {
        let transfers = self.transfers.iter().flat_map(|transfer| {
            let source = match transfer.source {
                Some(SidebarDragSource::Block(source)) => Some(source),
                _ => None,
            };
            [Some(transfer.child), source, transfer.destination]
        });
        let reorders = self
            .reorders
            .iter()
            .flat_map(|reorder| [Some(reorder.child), Some(reorder.parent), reorder.after]);
        let copies = self
            .copies
            .iter()
            .flat_map(|copy| [Some(copy.source), Some(copy.container)]);
        let steps = self.steps.iter().flat_map(PendingStep::blocks).map(Some);
        transfers
            .chain(reorders)
            .chain(copies)
            .chain(steps)
            .flatten()
    }

    /// Whether another transfer may wait for its block to be listed (`MAX_UNLISTED`): refused,
    /// saying so, when it may not.
    fn refused_unlisted(&self, child: Uuid) -> bool {
        let waiting = self
            .transfers
            .iter()
            .filter(|transfer| transfer.unchecked_child)
            .count();
        if waiting < MAX_UNLISTED {
            return false;
        }
        let name = name_of(child, "That block");
        be_host_base::notices::refuse(format!(
            "{name} can't be moved yet: too many blocks are still being made."
        ));
        true
    }

    /// The stages of what is under way, in words, for a driver or a test that waits on them.
    pub fn stages(&self) -> String {
        let copies = self.copies.iter().map(|copy| {
            match copy.stage {
                CopyStage::Duplicate => "a copy to duplicate",
                CopyStage::Replacing { .. } => "a copy replacing",
            }
            .to_owned()
        });
        let transfers = self.transfers.iter().map(|transfer| {
            let stage = match transfer.stage {
                TransferStage::Add => "to add to its destination",
                TransferStage::Adding(_) => "adding to its destination",
                TransferStage::Take => "to take out of its source",
                TransferStage::Taking(_) => "taking out of its source",
            };
            format!("a transfer {stage} {:?}", transfer.destination)
        });
        let reorders = self.reorders.iter().map(|reorder| {
            match reorder.answer {
                Some(_) => "a reorder sent",
                None => "a reorder to send",
            }
            .to_owned()
        });
        let steps = self.steps.iter().map(|step| {
            match step.stage {
                StepStage::Held => "an undo or a redo to ask",
                StepStage::Asked(_) => "an undo or a redo asked",
                StepStage::Check => "a move to step",
                StepStage::Adding(_) => "a move's step adding to its destination",
                StepStage::Take => "a move's step to take out of its source",
                StepStage::Taking(_) => "a move's step taking out of its source",
                StepStage::Returning(_) => "a move's step refused",
            }
            .to_owned()
        });
        copies
            .chain(steps)
            .chain(transfers)
            .chain(reorders)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// How many copies are under way.
    pub fn copies(&self) -> usize {
        self.copies.len()
    }

    pub(crate) fn queue_placement(
        &mut self,
        host: &mut impl TransferHost,
        child: Uuid,
        block_type: Uuid,
        parent: Uuid,
        linked: bool,
    ) {
        // One the block it is in lists in its content moves out of there.
        if !linked
            && let Some(BlockParent::Block(holder)) =
                be_host_stack::node(child).and_then(|node| node.parent)
            && holder != parent
            && be_host_stack::node(holder).and_then(|node| node.refers_to(child)) == Some(true)
        {
            let source = SidebarDragSource::Block(holder);
            self.queue_move(host, child, block_type, source, parent, false);
            return;
        }
        if refused_offline(parent) || refused_editing(parent, child, true) {
            return;
        }
        let Ok(unchecked_child) = child_unchecked(child, !linked) else {
            return;
        };
        if unchecked_child && self.refused_unlisted(child) {
            return;
        }
        let last = self.last_of(child);
        if child == parent || last.is_some_and(|last| last.destination == Some(parent)) {
            return;
        }
        let waits = last.is_some();
        if !linked && refused_within(parent, child) {
            return;
        }
        host.remember_type(child, block_type);
        if is_unfiled(parent) && !unchecked_child && !waits {
            if !linked {
                be_host_stack::set_parent(child, BlockParent::Block(parent));
            }
            return;
        }
        if !is_unfiled(parent) && !ensure_container(host, parent) {
            return;
        }
        if !linked && !is_unfiled(parent) {
            be_host_stack::placing(child, true);
        }
        self.transfers.push(PendingTransfer {
            child,
            source: None,
            destination: Some(parent),
            parent_after: (!linked).then_some(BlockParent::Block(parent)),
            stage: TransferStage::Add,
            before: None,
            unchecked_child,
            unlisted_since: None,
            stalled_since: None,
            name: name_of(child, "that block"),
            step: None,
        });
    }

    pub(crate) fn queue_move(
        &mut self,
        host: &mut impl TransferHost,
        child: Uuid,
        block_type: Uuid,
        source: SidebarDragSource,
        destination: Uuid,
        is_reference: bool,
    ) {
        // Where it is already: taken out after it is added, it would be gone.
        if source == SidebarDragSource::Block(destination) {
            return;
        }
        if refused_offline(destination)
            || matches!(source, SidebarDragSource::Block(source) if refused_offline(source))
        {
            return;
        }
        // A move that is not of a reference gives the block a parent, and one out of the root
        // detaches it at least.
        let reparents = !is_reference || !matches!(source, SidebarDragSource::Block(_));
        if matches!(source, SidebarDragSource::Block(source) if refused_editing(source, child, false))
            || refused_editing(destination, child, true)
        {
            return;
        }
        let Ok(unchecked_child) = child_unchecked(child, reparents) else {
            return;
        };
        if unchecked_child && self.refused_unlisted(child) {
            return;
        }
        if !is_reference && refused_within(destination, child) {
            return;
        }
        if self
            .last_of(child)
            .is_some_and(|last| last.destination == Some(destination))
        {
            return;
        }
        host.remember_type(child, block_type);
        let source_ready = match source {
            SidebarDragSource::Root | SidebarDragSource::Orphaned | SidebarDragSource::Unfiled => {
                true
            }
            SidebarDragSource::Block(source) => ensure_container(host, source),
        };
        if !source_ready || !(is_unfiled(destination) || ensure_container(host, destination)) {
            return;
        }
        if source == SidebarDragSource::Orphaned && !is_reference && !is_unfiled(destination) {
            be_host_stack::placing(child, true);
        }
        self.transfers.push(PendingTransfer {
            child,
            source: Some(source),
            destination: Some(destination),
            parent_after: (!is_reference).then_some(BlockParent::Block(destination)),
            stage: TransferStage::Add,
            before: None,
            unchecked_child,
            unlisted_since: None,
            stalled_since: None,
            name: name_of(child, "that block"),
            step: None,
        });
    }

    /// Queues an undo, or a redo unless `undone`, in `container`.
    fn queue_step(&mut self, host: &mut impl TransferHost, container: Uuid, undone: bool) {
        let pending = PendingStep {
            container,
            undone,
            moved: None,
            stage: StepStage::Held,
            stalled_since: None,
        };
        self.process_step(host, pending, be_host_base::host::now());
    }

    fn process_steps_at(&mut self, host: &mut impl TransferHost, now: std::time::Duration) {
        for pending in std::mem::take(&mut self.steps) {
            self.process_step(host, pending, now);
        }
    }

    /// Whether an undo or a redo in `container` must wait: one asked for before it there, or a
    /// move that changes it, is under way, and what it would step next is not known until then.
    fn holds(&self, container: Uuid) -> bool {
        let stepped = self.steps.iter().any(|step| {
            step.container == container || step.blocks().any(|block| block == container)
        });
        let moved = self.transfers.iter().any(|transfer| {
            !matches!(transfer.stage, TransferStage::Add)
                && transfer.containers().any(|block| block == container)
        });
        stepped || moved
    }

    /// Runs `pending`, asked for after those of `steps`, as far as it goes now, and keeps it
    /// there unless it is done.
    fn process_step(
        &mut self,
        host: &mut impl TransferHost,
        mut pending: PendingStep,
        now: std::time::Duration,
    ) {
        if matches!(pending.stage, StepStage::Held) {
            if self.holds(pending.container) {
                self.steps.push(pending);
                return;
            }
            pending.stage = StepStage::Asked(match pending.undone {
                true => be_host_stack::undo(pending.container),
                false => be_host_stack::redo(pending.container),
            });
        }
        if let StepStage::Asked(stepped) = &pending.stage {
            match stepped.answer() {
                None => {
                    self.steps.push(pending);
                    return;
                }
                Some(None) => return,
                Some(moved) => {
                    pending.moved = moved;
                    pending.stage = StepStage::Check;
                }
            }
        }
        let Some(moved) = pending.moved.clone() else {
            return;
        };
        let going = Going::of(&moved, pending.undone);
        // Named for all of them, which go in one change, in a refusal.
        let Some(first) = moved.blocks.first().map(|moved| moved.block) else {
            return;
        };
        let name = name_of(first, "that block");
        if matches!(pending.stage, StepStage::Check) {
            // Its blocks may be on their way elsewhere, or not listed: nothing shown may ask for
            // them.
            let moving = moved.blocks.iter().any(|moved| {
                self.last_of(moved.block).is_some()
                    || self.steps.iter().any(|step| step.moves(moved.block))
            });
            let unlisted = pending
                .blocks()
                .any(|block| be_host_stack::node(block).is_none());
            if moving || (unlisted && !stalled(&mut pending.stalled_since, now)) {
                self.steps.push(pending);
                return;
            }
            if going.refused(pending.undone) {
                return;
            }
            pending.stage = match going.into {
                None => StepStage::Take,
                Some(into) => match step_move(host, into, &moved, pending.undone) {
                    Some(answer) => StepStage::Adding(answer),
                    None if stalled(&mut pending.stalled_since, now) => {
                        refuse_transfer(into, &name, true);
                        return;
                    }
                    None => {
                        self.steps.push(pending);
                        return;
                    }
                },
            };
            pending.stalled_since = None;
        }
        if let (StepStage::Adding(answer), Some(into)) = (&pending.stage, going.into) {
            match answer.answer() {
                None => {
                    self.steps.push(pending);
                    return;
                }
                Some(ChildAnswer::Refused) => {
                    refuse_forgotten(into, &name);
                    return;
                }
                Some(ChildAnswer::Lost) => return,
                Some(ChildAnswer::Made) => pending.stage = StepStage::Take,
            }
        }
        if matches!(pending.stage, StepStage::Take) {
            going.set_parents(true);
            let Some(out_of) = going.out_of else {
                self.arrived(&moved, &going);
                return;
            };
            match step_move(host, out_of, &moved, pending.undone) {
                Some(answer) => {
                    pending.stage = StepStage::Taking(answer);
                    pending.stalled_since = None;
                }
                None if stalled(&mut pending.stalled_since, now) => {
                    self.return_step(host, pending, &going, &name);
                    return;
                }
                None => {
                    self.steps.push(pending);
                    return;
                }
            }
        }
        match &pending.stage {
            StepStage::Taking(answer) => match answer.answer() {
                None => self.steps.push(pending),
                Some(ChildAnswer::Refused) => self.return_step(host, pending, &going, &name),
                // It may have let go, so nothing is undone.
                Some(ChildAnswer::Lost) => {}
                Some(ChildAnswer::Made) => self.arrived(&moved, &going),
            },
            StepStage::Returning(answer) if answer.answer().is_none() => self.steps.push(pending),
            _ => {}
        }
    }

    /// The container `pending` takes its blocks out of would not let them go: they stay there, and
    /// go from where they were put.
    fn return_step(
        &mut self,
        host: &mut impl TransferHost,
        mut pending: PendingStep,
        going: &Going,
        name: &str,
    ) {
        going.set_parents(false);
        let Some(out_of) = going.out_of else {
            return;
        };
        refuse_transfer(out_of, name, false);
        let (Some(into), Some(moved)) = (going.into, &pending.moved) else {
            return;
        };
        if let Some(answer) = step_move(host, into, moved, !pending.undone) {
            pending.stage = StepStage::Returning(answer);
            self.steps.push(pending);
        }
    }

    /// A step of `moved` is made: transfers that wait for its blocks, asked for from where it took
    /// them, take them from where they are now.
    fn arrived(&mut self, moved: &BlockMove, going: &Going) {
        let to = match going.into {
            Some(into) => SidebarDragSource::Block(into),
            None => SidebarDragSource::Unfiled,
        };
        let from = match going.out_of {
            Some(out_of) => SidebarDragSource::Block(out_of),
            None => SidebarDragSource::Unfiled,
        };
        for moved in &moved.blocks {
            went(moved.block, from, to, self.transfers.iter_mut());
        }
    }

    pub(crate) fn queue_reorder(
        &mut self,
        host: &mut impl TransferHost,
        child: Uuid,
        parent: Uuid,
        after: Option<Uuid>,
    ) {
        if child == parent || after == Some(child) || refused_offline(parent) {
            return;
        }
        if !may_edit(parent) {
            refuse_reorder(parent, child);
            return;
        }
        let queued = self.reorders.iter().any(|reorder| {
            (reorder.child, reorder.parent, reorder.after) == (child, parent, after)
        });
        if queued || !ensure_container(host, parent) {
            return;
        }
        self.reorders.push(PendingReorder {
            child,
            parent,
            after,
            answer: None,
            stalled_since: None,
        });
    }

    fn process_reorders_at(&mut self, host: &mut impl TransferHost, now: std::time::Duration) {
        let pending = std::mem::take(&mut self.reorders);
        for mut reorder in pending {
            if let Some(answer) = &reorder.answer {
                match answer.answer() {
                    None => self.reorders.push(reorder),
                    Some(ChildAnswer::Refused) => refuse_reorder(reorder.parent, reorder.child),
                    Some(ChildAnswer::Made | ChildAnswer::Lost) => {}
                }
                continue;
            }
            // The block it goes after may still be on its way there too.
            let moving = self.transfers.iter().any(|transfer| {
                transfer.child == reorder.child || Some(transfer.child) == reorder.after
            }) || self.steps.iter().any(|step| {
                step.moves(reorder.child) || reorder.after.is_some_and(|after| step.moves(after))
            });
            if !moving {
                reorder.answer = reorder_child(host, reorder.parent, reorder.child, reorder.after);
                // Its parent's type is not known yet: it waits, but not for ever.
                if reorder.answer.is_none() && stalled(&mut reorder.stalled_since, now) {
                    refuse_reorder(reorder.parent, reorder.child);
                    continue;
                }
            }
            self.reorders.push(reorder);
        }
    }

    pub(crate) fn restore(&mut self, host: &mut impl TransferHost, id: Uuid) {
        let Some(root) = be_host_stack::with_graph(|graph| graph.deletions().root(id)).flatten()
        else {
            return;
        };
        self.restore_root(host, root);
    }

    /// Restores `root`, the deleted block at the top of what Restore put back, where
    /// `restore_to` says: refused when the account may not edit it.
    fn restore_root(&mut self, host: &mut impl TransferHost, root: Uuid) {
        if !may_edit(root) {
            refuse_restore(root);
            return;
        }
        let Some(node) = be_host_stack::node(root) else {
            return;
        };
        let usable = restorable_into;
        let addable = |parent: Uuid| {
            be_host_stack::node(parent)
                .and_then(|parent| be_host_stack::apps::block_type(parent.content_type))
                .is_some_and(|block_type| block_type.children.add)
        };
        let restoring = Restoring {
            parent: node.parent,
            deleted_from: node.metadata.get(&be_block_content::DELETED_FROM),
            unfiled: unfiled(),
            root_addable: addable(root),
        };
        let destination = match restore_to(&restoring, usable, addable) {
            RestoreTo::Nowhere => return,
            RestoreTo::Placed(parent) => {
                self.queue_placement(host, root, node.content_type, parent, false);
                return;
            }
            RestoreTo::Root => {
                be_host_stack::set_parent(root, BlockParent::Root);
                return;
            }
            RestoreTo::Unfiled(unfiled) => {
                be_host_stack::set_parent(root, BlockParent::Block(unfiled));
                return;
            }
            RestoreTo::Into(destination) => destination,
        };
        // While the destination's content is not read, as the server says it holds the block.
        let listed = be_host_stack::node(destination)
            .and_then(|parent| parent.refers_to(root))
            .unwrap_or(node.held && node.parent == Some(BlockParent::Block(destination)));
        match listed {
            true if may_edit(destination) => {
                be_host_stack::set_parent(root, BlockParent::Block(destination))
            }
            true => refuse_transfer(destination, &name_of(root, "that block"), true),
            false => self.queue_move(
                host,
                root,
                node.content_type,
                SidebarDragSource::Orphaned,
                destination,
                false,
            ),
        }
    }

    pub(crate) fn queue_delete(
        &mut self,
        host: &mut impl TransferHost,
        child: Uuid,
        block_type: Uuid,
        source: SidebarDragSource,
    ) {
        if let SidebarDragSource::Block(source) = source
            && (refused_offline(source) || refused_editing(source, child, false))
        {
            return;
        }
        // A delete from the root, the orphaned or Unfiled detaches the block itself.
        let Ok(unchecked_child) =
            child_unchecked(child, !matches!(source, SidebarDragSource::Block(_)))
        else {
            return;
        };
        if unchecked_child && self.refused_unlisted(child) {
            return;
        }
        if self
            .last_of(child)
            .is_some_and(|last| last.source == Some(source) && last.destination.is_none())
        {
            return;
        }
        host.remember_type(child, block_type);
        let ready = match source {
            SidebarDragSource::Root | SidebarDragSource::Orphaned | SidebarDragSource::Unfiled => {
                true
            }
            SidebarDragSource::Block(source) => ensure_container(host, source),
        };
        if !ready {
            return;
        }
        self.transfers.push(PendingTransfer {
            child,
            source: Some(source),
            destination: None,
            parent_after: None,
            stage: TransferStage::Add,
            before: None,
            unchecked_child,
            unlisted_since: None,
            stalled_since: None,
            name: name_of(child, "that block"),
            step: None,
        });
    }

    /// Runs the transfers under way at `now`, by the frame clock.
    pub(crate) fn process_transfers_at(
        &mut self,
        host: &mut impl TransferHost,
        now: std::time::Duration,
    ) {
        let mut pending = std::collections::VecDeque::from(std::mem::take(&mut self.transfers));
        while let Some(mut transfer) = pending.pop_front() {
            // One at a time for each block, in the order they were asked for.
            let stepping = self
                .steps
                .iter()
                .any(|step| step.under_way() && step.moves(transfer.child));
            if stepping || self.last_of(transfer.child).is_some() {
                self.transfers.push(transfer);
                continue;
            }
            if transfer.unchecked_child {
                if be_host_stack::node(transfer.child).is_none() {
                    let since = *transfer.unlisted_since.get_or_insert(now);
                    if now.saturating_sub(since) >= UNLISTED_WAIT {
                        be_host_stack::placing(transfer.child, false);
                        be_host_base::notices::refuse(format!(
                            "{} can't be moved: it never arrived.",
                            capitalized(&transfer.name)
                        ));
                        continue;
                    }
                    self.transfers.push(transfer);
                    continue;
                }
                transfer.unchecked_child = false;
                if refused_reparenting(transfer.child) {
                    be_host_stack::placing(transfer.child, false);
                    continue;
                }
            }
            if matches!(transfer.stage, TransferStage::Add) {
                // Where the one before it put the block (`done`): it is there.
                if transfer.destination.map(SidebarDragSource::Block) == transfer.source
                    && transfer.source.is_some()
                {
                    continue;
                }
                // Begun once both of its ends are at hand, so it seldom stops halfway.
                let away = |block| !is_unfiled(block) && be_host_stack::out_of_reach(block);
                if transfer.containers().any(away) {
                    self.transfers.push(transfer);
                    continue;
                }
                // The account's access may have changed since it was queued: checked again
                // before the destination and the source are changed.
                if let Some(refusing) = transfer.containers().find(|block| !may_edit(*block)) {
                    self.refused_transfer(transfer, refusing);
                    continue;
                }
                if let Some(within) = transfer.goes_within() {
                    self.refused_transfer(transfer, within);
                    continue;
                }
                let parent = be_host_stack::node(transfer.child).and_then(|node| node.parent);
                transfer.step = transfer.moves(parent).map(|of| (of, MoveStep::Made));
                let listed = transfer.adds_to().is_some_and(|destination| {
                    let node = be_host_stack::node(destination);
                    // Not read yet, it may.
                    node.and_then(|node| node.refers_to(transfer.child)) != Some(false)
                });
                let before = Before { parent, listed };
                transfer.stage = match transfer.adds_to() {
                    None => TransferStage::Take,
                    Some(destination) => {
                        let adding = change_child(
                            host,
                            destination,
                            ChildChange::Add(transfer.child),
                            transfer.step.as_ref(),
                        );
                        match adding {
                            Some(answer) => TransferStage::Adding(answer),
                            // The destination's type is not known yet: it waits, but not for
                            // ever.
                            None if stalled(&mut transfer.stalled_since, now) => {
                                self.refused_transfer(transfer, destination);
                                continue;
                            }
                            None => {
                                self.transfers.push(transfer);
                                continue;
                            }
                        }
                    }
                };
                transfer.stalled_since = None;
                transfer.before = Some(before);
            }
            if let (TransferStage::Adding(answer), Some(destination)) =
                (&transfer.stage, transfer.destination)
            {
                match answer.answer() {
                    None => {
                        self.transfers.push(transfer);
                        continue;
                    }
                    Some(ChildAnswer::Refused) => {
                        // It added nothing.
                        transfer.before = None;
                        self.refused_transfer(transfer, destination);
                        continue;
                    }
                    Some(ChildAnswer::Lost) => {
                        be_host_stack::placing(transfer.child, false);
                        continue;
                    }
                    Some(ChildAnswer::Made) => transfer.stage = TransferStage::Take,
                }
            }
            if matches!(transfer.stage, TransferStage::Take) {
                // Another block's move may have put its destination in it meanwhile.
                if let Some(within) = transfer.goes_within() {
                    self.refused_transfer(transfer, within);
                    continue;
                }
                match (transfer.parent_after, transfer.source) {
                    (Some(parent), _) => be_host_stack::set_parent(transfer.child, parent),
                    (None, Some(SidebarDragSource::Root)) => {
                        be_host_stack::set_parent(transfer.child, BlockParent::Detached);
                    }
                    (None, Some(SidebarDragSource::Unfiled)) if transfer.destination.is_none() => {
                        be_host_stack::set_parent(transfer.child, BlockParent::Detached);
                    }
                    (None, _) => {}
                }
                if transfer.parent_after.is_none() {
                    be_host_stack::placing(transfer.child, false);
                }
            }
            let Some(SidebarDragSource::Block(source)) = transfer.source else {
                transfer.done(&mut pending);
                continue;
            };
            if matches!(transfer.stage, TransferStage::Take) {
                let taking = change_child(
                    host,
                    source,
                    ChildChange::Delete(transfer.child),
                    transfer.step.as_ref(),
                );
                let Some(answer) = taking else {
                    // The source's type is not known yet: it waits, but not for ever.
                    if stalled(&mut transfer.stalled_since, now) {
                        self.refused_transfer(transfer, source);
                    } else {
                        self.transfers.push(transfer);
                    }
                    continue;
                };
                transfer.stage = TransferStage::Taking(answer);
            }
            if let TransferStage::Taking(answer) = &transfer.stage {
                match answer.answer() {
                    None => self.transfers.push(transfer),
                    Some(ChildAnswer::Refused) => self.refused_transfer(transfer, source),
                    // It may have let go, so nothing is undone: the block stays in its destination.
                    Some(ChildAnswer::Lost) => {}
                    Some(ChildAnswer::Made) => transfer.done(&mut pending),
                }
            }
        }
    }

    /// The last transfer of `child` under way.
    fn last_of(&self, child: Uuid) -> Option<&PendingTransfer> {
        self.transfers
            .iter()
            .rfind(|pending| pending.child == child)
    }

    /// `container` refused a transfer's change: its type did, or the account may not edit it. The
    /// block stays where it was, what the transfer did undone (`Before`), and the person is told
    /// why.
    fn refused_transfer(&mut self, transfer: PendingTransfer, container: Uuid) {
        be_host_stack::placing(transfer.child, false);
        let into = transfer.source != Some(SidebarDragSource::Block(container));
        refuse_transfer(container, &transfer.name, into);
        let Some(before) = &transfer.before else {
            return;
        };
        if transfer.parent_after.is_some()
            && let Some(parent) = before.parent
        {
            be_host_stack::set_parent(transfer.child, parent);
        }
        if !before.listed
            && let Some(destination) = transfer.adds_to()
        {
            self.transfers.push(PendingTransfer {
                source: Some(SidebarDragSource::Block(destination)),
                destination: None,
                parent_after: None,
                stage: TransferStage::Take,
                before: None,
                stalled_since: None,
                step: transfer.step.map(|(of, _)| (of, MoveStep::Undone)),
                ..transfer
            });
        }
    }

    /// Queues putting a copy of `source` in its place in `container` (Unlink). Only the
    /// container is checked: not that it holds `source`, nor that the account may view
    /// `source`, which its type and the stack's `duplicate` answer for. Acceptable while apps are
    /// trusted (projects/be3/guides/apps/host_services.md).
    pub(crate) fn queue_copy(
        &mut self,
        host: &mut impl TransferHost,
        source: Uuid,
        container: Uuid,
    ) {
        if refused_offline(container) {
            return;
        }
        if !may_edit(container) {
            refuse_copy(container);
            return;
        }
        if self
            .copies
            .iter()
            .any(|pending| pending.source == source && pending.container == container)
        {
            return;
        }
        ensure_container(host, source);
        ensure_container(host, container);
        self.copies.push(PendingCopy {
            source,
            container,
            stage: CopyStage::Duplicate,
            stalled_since: None,
        });
    }

    fn process_copies_at(&mut self, host: &mut impl TransferHost, now: std::time::Duration) {
        let pending = std::mem::take(&mut self.copies);
        for mut copy in pending {
            if let CopyStage::Duplicate = copy.stage {
                // Until the source and the container's type are known, it waits, but not for
                // ever.
                let known =
                    ensure_container(host, copy.source) && ensure_container(host, copy.container);
                let replace = known
                    .then(|| children_of(host, copy.container).map(|children| children.replace))
                    .flatten();
                if replace.is_none() {
                    if stalled(&mut copy.stalled_since, now) {
                        refuse_copy(copy.container);
                    } else {
                        self.copies.push(copy);
                    }
                    continue;
                }
                match replace {
                    None => unreachable!("an unknown type waited above"),
                    Some(false) => {
                        refuse_copy(copy.container);
                        continue;
                    }
                    Some(true) => {}
                }
                // The stack makes the copy as the container takes it, before it answers.
                let replacing = copy_in_place(host, copy.container, copy.source);
                let Some((copy_id, answer)) = replacing else {
                    if stalled(&mut copy.stalled_since, now) {
                        refuse_copy(copy.container);
                    } else {
                        self.copies.push(copy);
                    }
                    continue;
                };
                copy.stage = CopyStage::Replacing { copy_id, answer };
            }
            let CopyStage::Replacing { copy_id, answer } = &copy.stage else {
                unreachable!("copy stage was just set to Replacing")
            };
            let copy_id = *copy_id;
            match answer.answer() {
                None => {
                    self.copies.push(copy);
                    continue;
                }
                // Refused before any copy was made: nothing is left behind.
                Some(ChildAnswer::Refused) => {
                    refuse_copy(copy.container);
                    continue;
                }
                Some(ChildAnswer::Lost) => continue,
                Some(ChildAnswer::Made) => {}
            }
            // Made: the copy exists, detached, and goes in the container now. A host stopped
            // before this leaves it detached, and the container still names it.
            // Placed whether or not its type is known yet: only showing it needs the type.
            be_host_stack::set_parent(copy_id, BlockParent::Block(copy.container));
            let made = be_host_stack::node(copy_id).map(|node| node.content_type);
            if let Some(block_type) = made.or_else(|| host.block_type_of(copy.source)) {
                host.show_copy(copy.container, copy_id, block_type);
            }
        }
    }
}

/// Whether the account may change `block`, as moving a block into, out of or along it, or
/// restoring it, does: at the access the stack gives it, under any simulated
/// (`be_host_stack::access`). The signed-in account's own Unfiled (`be_host_stack::unfiled`),
/// which lists nothing, is its own; another Unfiled is not (`is_unfiled` says only what type a
/// block is).
fn may_edit(block: Uuid) -> bool {
    be_host_stack::unfiled() == Some(block) || be_host_stack::access(block).can_edit()
}

/// Whether a transfer that gives `child` another parent (`reparents`) waits to check the
/// account's access to it (`refused_reparenting`) until the graph lists it: a block its editor
/// just made (a creation committed, `commit_child`) can be placed before the stack has made it.
/// Refuses one the graph lists that the account may not edit (`Err`).
fn child_unchecked(child: Uuid, reparents: bool) -> Result<bool, ()> {
    if !reparents {
        return Ok(false);
    }
    if be_host_stack::node(child).is_none() {
        return Ok(true);
    }
    match refused_reparenting(child) {
        true => Err(()),
        false => Ok(false),
    }
}

/// Refuses a transfer that gives `child` another parent when the account may not edit it, as
/// setting its parent outright (`BlockCommand::SetParent`) is refused.
fn refused_reparenting(child: Uuid) -> bool {
    if may_edit(child) {
        return false;
    }
    let name = name_of(child, "That block");
    be_host_base::notices::refuse(format!("{name} can't be moved: you can't edit it."));
    true
}

/// Refuses moving `child` into `container` (`into`) or out of it when the account may not edit
/// the container, saying so as its type's refusal does (`refuse_transfer`).
fn refused_editing(container: Uuid, child: Uuid, into: bool) -> bool {
    if may_edit(container) {
        return false;
    }
    refuse_transfer(container, &name_of(child, "that block"), into);
    true
}

/// Refuses moving `child` into itself or into what lies in it, where nothing above would hold
/// either.
fn refused_within(destination: Uuid, child: Uuid) -> bool {
    if !lies_within(destination, child) {
        return false;
    }
    refuse_transfer(destination, &name_of(child, "that block"), true);
    true
}

/// Whether `block` is `above` or lies in it at any depth, as far as the graph knows.
fn lies_within(block: Uuid, above: Uuid) -> bool {
    let mut seen = std::collections::HashSet::new();
    let mut at = Some(block);
    while let Some(block) = at.filter(|block| seen.insert(*block)) {
        if block == above {
            return true;
        }
        at = be_host_stack::node(block)
            .and_then(|node| node.parent)
            .and_then(BlockParent::block);
    }
    false
}

/// A deleted block the account may not edit cannot be restored.
fn refuse_restore(block: Uuid) {
    let name = name_of(block, "That block");
    be_host_base::notices::refuse(format!("{name} can't be restored: you can't edit it."));
}

#[derive(Clone)]
struct PendingTransfer {
    child: Uuid,
    source: Option<SidebarDragSource>,
    destination: Option<Uuid>,
    parent_after: Option<BlockParent>,
    stage: TransferStage,
    /// What it found as it began to change its destination: none before that, and while it undoes
    /// another.
    before: Option<Before>,
    /// Gives the block another parent, which the account must edit, before the graph listed it
    /// (`child_unchecked`): it waits for the graph, then is checked before anything else.
    unchecked_child: bool,
    /// When, by the frame clock, it first found its block unlisted (`UNLISTED_WAIT`).
    unlisted_since: Option<std::time::Duration>,
    /// When, by the frame clock, it first could not ask a container's type (`stalled`).
    stalled_since: Option<std::time::Duration>,
    /// What the block is called as it is queued, for a refusal to name: the graph can let it go
    /// once its source does.
    name: String,
    /// The move it makes, one step to undo in both of its containers, or takes back once a
    /// container refused it: known from its first change on, none for one that only places or
    /// deletes the block.
    step: Option<(BlockMove, MoveStep)>,
}

/// Where a transfer's block was before it, to undo no more than it did.
#[derive(Clone, Copy)]
struct Before {
    parent: Option<BlockParent>,
    /// Whether the destination listed the block already, as a link to it, or may have.
    listed: bool,
}

#[derive(Clone)]
struct PendingReorder {
    child: Uuid,
    parent: Uuid,
    after: Option<Uuid>,
    /// What the parent's type answered, once the reorder was sent.
    answer: Option<ChildChanged>,
    /// When, by the frame clock, it first could not be sent (`stalled`).
    stalled_since: Option<std::time::Duration>,
}

impl PendingTransfer {
    /// The containers it changes: its destination, then its source.
    fn containers(&self) -> impl Iterator<Item = Uuid> + use<> {
        let source = match self.source {
            Some(SidebarDragSource::Block(source)) => Some(source),
            _ => None,
        };
        self.destination.into_iter().chain(source)
    }

    /// The destination, unless that is an Unfiled, which lists nothing.
    fn adds_to(&self) -> Option<Uuid> {
        self.destination
            .filter(|destination| !is_unfiled(*destination))
    }

    /// Its destination, when that would become the block's parent though it lies within it.
    fn goes_within(&self) -> Option<Uuid> {
        self.parent_after?
            .block()
            .filter(|parent| lies_within(*parent, self.child))
    }

    /// The move it makes of a block whose parent is `parent`: none for one that comes from
    /// nowhere, a link just placed or a block just made or restored, or goes nowhere.
    fn moves(&self, parent: Option<BlockParent>) -> Option<BlockMove> {
        let from = match self.source {
            Some(SidebarDragSource::Block(source)) => Some(source),
            _ => None,
        };
        let parent = self
            .parent_after
            .and(parent)
            .and_then(|parent| match parent {
                BlockParent::Detached => None,
                BlockParent::Root => Some(DeletedFrom::Root),
                BlockParent::Block(block) => Some(DeletedFrom::Block(block)),
            });
        (from.is_some() || parent.is_some()).then_some(BlockMove {
            id: Uuid::now_v7(),
            blocks: vec![MovedBlock {
                block: self.child,
                parent,
            }],
            from,
            to: self.destination?,
        })
    }

    /// It is done: what `waiting` holds for its block, asked for from where this one took it,
    /// takes it from where it is now.
    fn done(&self, waiting: &mut std::collections::VecDeque<Self>) {
        let (Some(from), Some(to)) = (self.source, self.destination) else {
            return;
        };
        let to = match is_unfiled(to) {
            true => SidebarDragSource::Unfiled,
            false => SidebarDragSource::Block(to),
        };
        went(self.child, from, to, waiting.iter_mut());
    }
}

/// A transfer puts a block in its destination, gives it its parent, then takes it out of its
/// source, each container changed through its type, which answers whether it made the change. It
/// lives in memory alone: stopped between any two, the block is in both containers, never in
/// neither.
#[derive(Clone)]
enum TransferStage {
    Add,
    Adding(ChildChanged),
    /// To change its parent and take it out of its source.
    Take,
    Taking(ChildChanged),
}

#[derive(Clone)]
struct PendingCopy {
    source: Uuid,
    container: Uuid,
    stage: CopyStage,
    /// When, by the frame clock, it first could not ask the container's type (`stalled`).
    stalled_since: Option<std::time::Duration>,
}

#[derive(Clone)]
enum CopyStage {
    Duplicate,
    /// The container's type was asked to put a copy, `copy_id`, in the original's place: the
    /// stack makes the copy as the type takes it (`be_host_stack::replace_with_copy`), so a
    /// refusal leaves no copy behind, and the host places it in the container once it answers.
    Replacing {
        copy_id: Uuid,
        answer: ChildChanged,
    },
}

/// What Restore knows of a deleted block: where it was, and what it was deleted from when its
/// parent no longer says (`DELETED_FROM`).
pub struct Restoring {
    pub parent: Option<BlockParent>,
    pub deleted_from: Option<DeletedFrom>,
    /// The account's Unfiled, once the graph has it at the root.
    pub unfiled: Option<Uuid>,
    /// Whether the block itself may stand at the root (a workspace).
    pub root_addable: bool,
}

#[derive(Debug, PartialEq)]
pub enum RestoreTo {
    /// Its parent still holds it in place: list it there again.
    Placed(Uuid),
    Root,
    /// Into the account's Unfiled, which lists nothing, so setting the parent is enough.
    Unfiled(Uuid),
    /// Into a block that must list it.
    Into(Uuid),
    Nowhere,
}

/// Where Restore puts a deleted block back: where it was deleted from when that still takes
/// it, else into the account's Unfiled.
pub fn restore_to(
    restoring: &Restoring,
    usable: impl Fn(Uuid) -> bool,
    addable: impl Fn(Uuid) -> bool,
) -> RestoreTo {
    if let Some(BlockParent::Block(parent)) = restoring.parent
        && usable(parent)
        && addable(parent)
    {
        return RestoreTo::Placed(parent);
    }
    let from = match restoring.parent {
        Some(BlockParent::Block(parent)) => Some(DeletedFrom::Block(parent)),
        _ => restoring.deleted_from,
    };
    match from {
        Some(DeletedFrom::Block(parent)) if restoring.unfiled == Some(parent) && usable(parent) => {
            RestoreTo::Unfiled(parent)
        }
        Some(DeletedFrom::Root) if restoring.root_addable => RestoreTo::Root,
        Some(DeletedFrom::Block(parent)) if usable(parent) && addable(parent) => {
            RestoreTo::Into(parent)
        }
        Some(DeletedFrom::Root | DeletedFrom::Block(_)) | None => restoring
            .unfiled
            .map_or(RestoreTo::Nowhere, RestoreTo::Unfiled),
    }
}

/// Whether `block` is an account's Unfiled, which lists nothing: a block goes into it by its
/// parent alone.
pub fn is_unfiled(block: Uuid) -> bool {
    be_host_stack::node(block).is_some_and(|node| node.unfiled())
}

/// The parent a block had before a move.
fn parent_of(before: DeletedFrom) -> BlockParent {
    match before {
        DeletedFrom::Root => BlockParent::Root,
        DeletedFrom::Block(block) => BlockParent::Block(block),
    }
}

/// `child` went from `from` to `to`: those of `waiting` that would take it from there take it from
/// where it is now.
fn went<'a>(
    child: Uuid,
    from: SidebarDragSource,
    to: SidebarDragSource,
    waiting: impl Iterator<Item = &'a mut PendingTransfer>,
) {
    for later in waiting {
        if later.child == child && later.source == Some(from) {
            later.source = Some(to);
        }
    }
}

/// An undo or a redo asked for in `container`. One that comes to a move (`moved`) takes it back
/// or makes it again whole: every block of it goes, or, when one cannot, none does and the person
/// is told why. As a transfer does, it puts them in the one container, gives them their parents,
/// then takes them out of the other.
struct PendingStep {
    container: Uuid,
    undone: bool,
    moved: Option<BlockMove>,
    stage: StepStage,
    /// When, by the frame clock, it first could not go on (`stalled`).
    stalled_since: Option<std::time::Duration>,
}

enum StepStage {
    /// To ask once nothing holds it (`Transfers::holds`).
    Held,
    Asked(be_host_stack::Stepped),
    /// It came to a move, to check and then begin.
    Check,
    Adding(ChildChanged),
    /// To give the blocks their parents and take them out.
    Take,
    Taking(ChildChanged),
    /// Refused halfway: what was added goes.
    Returning(ChildChanged),
}

impl PendingStep {
    /// Whether it began changing a move's containers.
    fn under_way(&self) -> bool {
        !matches!(
            self.stage,
            StepStage::Held | StepStage::Asked(_) | StepStage::Check
        )
    }

    /// Whether `block` is one of those it moves.
    fn moves(&self, block: Uuid) -> bool {
        let moved = self.moved.iter().flat_map(|moved| &moved.blocks);
        moved.into_iter().any(|moved| moved.block == block)
    }

    /// The blocks of its move and every container of it.
    fn blocks(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.moved.iter().flat_map(|moved| {
            let blocks = moved.blocks.iter().flat_map(|moved| {
                let parent = moved.parent.and_then(|parent| parent_of(parent).block());
                [Some(moved.block), parent].into_iter().flatten()
            });
            blocks.chain(moved.from).chain([moved.to])
        })
    }
}

/// Where taking a move back, or making it again, takes its blocks: out of one container and into
/// the other, none for one that lists nothing, each by the parent it must still have and the one
/// it gets.
struct Going {
    out_of: Option<Uuid>,
    into: Option<Uuid>,
    blocks: Vec<GoingBlock>,
}

struct GoingBlock {
    block: Uuid,
    /// Its parent now and after, none for a link.
    parents: Option<(BlockParent, BlockParent)>,
}

impl Going {
    fn of(moved: &BlockMove, undone: bool) -> Self {
        let there = BlockParent::Block(moved.to);
        let blocks = moved
            .blocks
            .iter()
            .map(|MovedBlock { block, parent }| GoingBlock {
                block: *block,
                parents: parent.map(parent_of).map(|before| match undone {
                    true => (there, before),
                    false => (before, there),
                }),
            })
            .collect();
        let (from, to) = (moved.from, Some(moved.to).filter(|to| !is_unfiled(*to)));
        let (out_of, into) = match undone {
            true => (to, from),
            false => (from, to),
        };
        Self {
            out_of,
            into,
            blocks,
        }
    }

    /// Gives its blocks the parents they go to (`forward`), or those they had.
    fn set_parents(&self, forward: bool) {
        for GoingBlock { block, parents } in &self.blocks {
            if let Some((now, after)) = *parents {
                be_host_stack::set_parent(*block, if forward { after } else { now });
            }
        }
    }

    /// Whether each of its blocks is where it goes.
    fn stands(&self) -> bool {
        self.blocks.iter().all(|GoingBlock { block, parents }| {
            let refers = |container: Option<Uuid>| {
                container
                    .and_then(be_host_stack::node)
                    .and_then(|node| node.refers_to(*block))
            };
            match parents {
                Some((_, after)) => {
                    be_host_stack::node(*block).and_then(|node| node.parent) == Some(*after)
                }
                None => refers(self.into) == Some(true) && refers(self.out_of) != Some(true),
            }
        })
    }

    /// Refuses the whole of it, saying why, when a container cannot change now, is deleted, or
    /// one of its blocks is no longer where the move left it or may not go. Where it stands
    /// already (its undo, stepped in the history, was refused), there is nothing to say.
    fn refused(&self, undone: bool) -> bool {
        if self.stands() {
            return true;
        }
        let Some(first) = self.blocks.first() else {
            return true;
        };
        let parents = self
            .blocks
            .iter()
            .filter_map(|block| block.parents?.1.block());
        for container in self.into.into_iter().chain(parents) {
            if refused_offline(container) || refused_editing(container, first.block, true) {
                return true;
            }
            if !restorable_into(container) {
                let (container, child) = (
                    name_of(container, "That block"),
                    name_of(first.block, "that block"),
                );
                be_host_base::notices::refuse(format!(
                    "{container} is deleted, so {child} can't go back into it."
                ));
                return true;
            }
        }
        if let Some(container) = self.out_of
            && (refused_offline(container) || refused_editing(container, first.block, false))
        {
            return true;
        }
        self.blocks.iter().any(|GoingBlock { block, parents }| {
            let node = be_host_stack::node(*block);
            let gone = match parents {
                Some((now, _)) => node.and_then(|node| node.parent) != Some(*now),
                None => self.out_of.is_some_and(|container| {
                    let node = be_host_stack::node(container);
                    node.and_then(|node| node.refers_to(*block)) == Some(false)
                }),
            };
            if gone {
                let name = capitalized(&name_of(*block, "that block"));
                let again = match undone {
                    true => "undone",
                    false => "made again",
                };
                be_host_base::notices::refuse(format!(
                    "{name} has been moved since, so that move can't be {again}."
                ));
                return true;
            }
            parents.is_some_and(|(_, after)| {
                refused_reparenting(*block)
                    || after
                        .block()
                        .is_some_and(|parent| refused_within(parent, *block))
            })
        })
    }
}

/// What `block` is called, or `otherwise` while the graph has no name for it.
pub fn name_of(block: Uuid, otherwise: &str) -> String {
    be_host_stack::node(block)
        .and_then(|node| node.metadata.name())
        .unwrap_or_else(|| otherwise.to_owned())
}

/// A container's type refused to let the block called `child` out (`into` false) or to take it
/// in.
fn refuse_transfer(container: Uuid, child: &str, into: bool) {
    let container = name_of(container, "That block");
    be_host_base::notices::refuse(match into {
        true => format!("{container} can't hold {child}, so it stays where it was."),
        false => format!("{container} can't let go of {child}, so it stays where it was."),
    });
}

/// A container cannot put the block called `child` back as it was: it no longer has the step
/// that says how.
fn refuse_forgotten(container: Uuid, child: &str) {
    let container = name_of(container, "That block");
    be_host_base::notices::refuse(format!(
        "{container} no longer knows where {child} was, so it stays where it is."
    ));
}

/// A container's type refused to put `child` somewhere else in its order.
fn refuse_reorder(container: Uuid, child: Uuid) {
    let (container, child) = (
        name_of(container, "That block"),
        name_of(child, "that block"),
    );
    be_host_base::notices::refuse(format!(
        "{container} can't move {child} within it, so it stays where it was."
    ));
}

fn refuse_copy(container: Uuid) {
    let name = name_of(container, "That block");
    be_host_base::notices::refuse(format!(
        "{name} can't take its own copy of that block, so it still links to the original."
    ));
}

/// Offline, a block goes into, out of or along a container by changing the container's content,
/// which this device must hold: refuses, saying why, when it holds none
/// (`be_host_stack::out_of_reach`).
fn refused_offline(container: Uuid) -> bool {
    if is_unfiled(container) || !be_host_stack::out_of_reach(container) {
        return false;
    }
    let name = be_host_stack::node(container)
        .and_then(|node| node.metadata.name())
        .unwrap_or_else(|| "That folder".to_owned());
    be_host_base::notices::refuse(format!(
        "{name} hasn't been opened on this device, so it can't be changed while you're offline. \
         Try again once you're back online."
    ));
    true
}

/// Whether `command` is one of the transfers' (`Transfers::queue`).
pub fn is_transfer(command: &be_sdk_api::BlockCommand) -> bool {
    use be_sdk_api::BlockCommand;
    matches!(
        command,
        BlockCommand::Unlink { .. }
            | BlockCommand::Delete { .. }
            | BlockCommand::Move { .. }
            | BlockCommand::Reorder { .. }
            | BlockCommand::Restore
            | BlockCommand::Place { .. }
            | BlockCommand::Undo
            | BlockCommand::Redo
    )
}

pub fn drag_source(location: be_sdk_api::BlockLocation) -> SidebarDragSource {
    match location {
        be_sdk_api::BlockLocation::Root => SidebarDragSource::Root,
        be_sdk_api::BlockLocation::Detached => SidebarDragSource::Orphaned,
        be_sdk_api::BlockLocation::Unfiled => SidebarDragSource::Unfiled,
        be_sdk_api::BlockLocation::Block(id) if is_unfiled(Uuid::from_bytes(id)) => {
            SidebarDragSource::Unfiled
        }
        be_sdk_api::BlockLocation::Block(id) => SidebarDragSource::Block(Uuid::from_bytes(id)),
    }
}

/// Whether Restore may put a block back in `parent`: the account may edit it
/// (`may_edit`, under any simulated access) and it is not deleted itself.
fn restorable_into(parent: Uuid) -> bool {
    may_edit(parent)
        && be_host_stack::with_graph(|graph| graph.deletions().root(parent).is_none())
            .unwrap_or(false)
}

/// Whether something under way that could not ask a container's type yet (`change_child`
/// answering none while the type is not known) has waited `UNLISTED_WAIT` since it first could
/// not (`since`, by the frame clock, set here): then it gives up, so nothing waits for ever.
fn stalled(since: &mut Option<std::time::Duration>, now: std::time::Duration) -> bool {
    now.saturating_sub(*since.get_or_insert(now)) >= UNLISTED_WAIT
}

/// `name` with its first letter in upper case, to start a sentence.
fn capitalized(name: &str) -> String {
    let mut letters = name.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
