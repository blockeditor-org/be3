//! The transfers of blocks between containers an editor asks for (delete, move, place,
//! reorder, copy in place, restore; projects/be3/guides/blocks/host.md, "Children, duplication and
//! holding"), which be-host and
//! the block stack's instance run alike: each change goes through the container's type, which
//! answers whether it made it (`be_host_stack::ChildChanged`), a block left where it was when a
//! type refuses it, and the person told why. What the host that runs them reaches of its blocks is
//! a `TransferHost`'s.

use be_block_content::{BlockMove, ChildChange, DeletedFrom, Misread, MoveStep, MovedBlock};
use be_block_graph::BlockParent;
use be_host_stack::{ChildAnswer, ChildChanged, Refusal, files::Copying};
use be_sdk_api::Stepped;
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

/// Changes `container`'s content through its type: none while the host does not know the type or the
/// stack does not have the type yet, otherwise what the type answers.
fn change_child(
    host: &impl TransferHost,
    container: Uuid,
    change: ChildChange,
) -> Option<ChildChanged> {
    be_host_stack::change_child(container, host.block_type_of(container)?, change)
}

/// Makes the move `of` in `container`, takes it back or makes it again there, as `change_child`.
fn step_move(
    host: &impl TransferHost,
    container: Uuid,
    of: &BlockMove,
    step: MoveStep,
) -> Option<ChildChanged> {
    let block_type = host.block_type_of(container)?;
    be_host_stack::change_for_move(container, block_type, of.clone(), step)
}

/// The step that takes a move back (`undone`), or makes it again.
fn taking_back(undone: bool) -> MoveStep {
    match undone {
        true => MoveStep::Undone,
        false => MoveStep::Redone,
    }
}

/// What `container`'s type's manifest says of its children, none while it is not known yet.
fn children_of(host: &impl TransferHost, container: Uuid) -> Option<be_sdk_api::ChildOperations> {
    Some(be_host_stack::apps::block_type(host.block_type_of(container)?)?.children)
}

/// Makes `order` in its container, refused at once by a type whose manifest keeps no order.
fn reorder_child(host: &impl TransferHost, order: Reordering) -> Option<ChildChanged> {
    if !children_of(host, order.parent)?.reorder {
        return Some(ChildChanged::refused());
    }
    let change = ChildChange::Reorder {
        block: order.child,
        after: order.after,
    };
    change_child(host, order.parent, change)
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
    /// Changes asked to be taken back or made again, whose steps are not begun.
    groups: Vec<PendingGroup>,
    /// The changes open editors asked for, which each may take back (`Changes::Step`).
    made: Vec<Made>,
    /// The group each change made of one belongs to, until it hears of it.
    arrivals: Vec<u64>,
    /// Who waits to hear of changes under way (`Changes::Made`).
    heard: Vec<Hearing>,
    groups_asked: u64,
    /// The account and organization what is under way was queued for (`hold_for`).
    identity: Option<(Uuid, Uuid)>,
}

/// How long a transfer waits for the graph to list a block it gives another parent
/// (`child_unchecked`), or anything under way for a container's type to be known (`stalled`),
/// by the frame clock, before it is dropped.
pub const UNLISTED_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// The most transfers that may wait for their block to be listed at once: one more is refused.
pub const MAX_UNLISTED: usize = 64;

/// Who asked for a change, which may take it back.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Asker {
    /// The editors that share this view block: one takes back what another did, and what one did
    /// that closed since.
    View(Uuid),
    /// One that has no view block, by its instance and itself.
    Editor(u64, u64),
}

/// A change an editor asked for, by the id it gave it.
struct Made {
    asker: Option<Asker>,
    id: Uuid,
    change: MadeChange,
}

/// What a child is after among its container's: none for the first.
type Place = Option<Uuid>;

#[derive(Clone)]
enum MadeChange {
    Move {
        of: BlockMove,
        /// What it was after in the container it left, none when that lists nothing.
        left: Option<Place>,
        /// It made the block where the delete `of` takes it from, so taking it back deletes it.
        back: bool,
    },
    Reorder {
        child: Uuid,
        parent: Uuid,
        from: Option<Uuid>,
        after: Option<Uuid>,
    },
    Define(Redefinition),
}

/// The metadata of `block` under `key`, defined as `now` where it was `was`.
#[derive(Clone)]
pub struct Redefinition {
    pub block: Uuid,
    pub key: Uuid,
    pub was: Option<Vec<u8>>,
    pub now: Option<Vec<u8>>,
}

/// Who asked whether any of `changes` was made.
struct Hearing {
    asker: Option<Asker>,
    changes: Vec<Uuid>,
    reply: MadeReply,
}

/// Hears whether any of some changes was made.
pub type MadeReply = Box<dyn FnOnce(bool) + Send>;

/// Hears how stepping a group of changes went.
pub type SteppedReply = Box<dyn FnOnce(Stepped) + Send>;

/// What an editor says of the changes it asked for.
pub enum Changes {
    /// It defined a block's metadata by the change named.
    Defined(Uuid, Redefinition),
    /// To take them back (`undone`), or make them again.
    Step {
        changes: Vec<Uuid>,
        undone: bool,
        reply: SteppedReply,
    },
    /// To hear, once none of them is under way, whether any was made.
    Made {
        changes: Vec<Uuid>,
        reply: MadeReply,
    },
}

/// Changes an editor asked to have taken back (`undone`) or made again, in the order it made
/// them: they are checked together, then go one stage after another, so none goes when one
/// cannot.
struct PendingGroup {
    id: u64,
    asker: Option<Asker>,
    changes: Vec<Uuid>,
    undone: bool,
    reply: SteppedReply,
    /// What is left to ask for, once it began.
    stages: Option<std::collections::VecDeque<Vec<Part>>>,
    /// How many of the parts asked for have not been heard of (`Transfers::arrivals`).
    asked: usize,
    /// When, by the frame clock, it first found a block of theirs unlisted (`stalled`).
    stalled_since: Option<std::time::Duration>,
}

enum Part {
    Reorder(Reordering),
    Step(BlockMove, bool),
}

/// `child` put after `after` among the children of `parent`.
#[derive(Clone, Copy, PartialEq)]
struct Reordering {
    child: Uuid,
    parent: Uuid,
    after: Place,
}

impl Reordering {
    /// Makes it in `listed`, the blocks of its container, unless what it goes after is gone.
    fn made_in(&self, listed: &mut Vec<Uuid>) -> bool {
        let mut others = listed.clone();
        others.retain(|block| *block != self.child);
        let at = match self.after {
            None => Some(0),
            Some(after) => others
                .iter()
                .position(|block| *block == after)
                .map(|at| at + 1),
        };
        let Some(at) = at else {
            return false;
        };
        others.insert(at, self.child);
        *listed = others;
        true
    }
}

impl Transfers {
    /// Queues what an editor's `command` asks of `block`, when it is a transfer
    /// (`is_transfer`): a delete, move, placement, reorder, unlink (a copy in its place),
    /// restore, or an undo or redo, which may come to a move. Any other command is not one of the transfers', which leave it alone.
    pub fn queue(
        &mut self,
        host: &mut impl TransferHost,
        asker: Option<Asker>,
        block: Uuid,
        command: be_sdk_api::BlockCommand,
    ) {
        use be_sdk_api::BlockCommand;
        match command {
            BlockCommand::Unlink { container } => self.queue_copy(host, block, container),
            BlockCommand::Delete {
                change,
                block_type,
                source,
            } => self.queue_delete(
                host,
                Change::of(asker, change),
                block,
                block_type,
                drag_source(source),
            ),
            BlockCommand::Move {
                change,
                block_type,
                source,
                destination,
                is_reference,
            } => self.queue_move(
                host,
                Change::of(asker, change),
                block,
                block_type,
                drag_source(source),
                destination,
                is_reference,
            ),
            BlockCommand::Reorder {
                change,
                parent,
                from,
                after,
            } => {
                let order = Reordering {
                    child: block,
                    parent,
                    after,
                };
                if self.queue_reorder(host, order, None) {
                    let reorder = MadeChange::Reorder {
                        child: block,
                        parent: order.parent,
                        from,
                        after: order.after,
                    };
                    self.remember(Change::of(asker, change), reorder);
                }
            }
            BlockCommand::Restore { change } => {
                self.restore(host, Change::of(asker, change), block);
            }
            BlockCommand::Undo if editor_access(block).can_edit() => {
                self.queue_step(host, block, true);
            }
            BlockCommand::Redo if editor_access(block).can_edit() => {
                self.queue_step(host, block, false);
            }
            BlockCommand::Place {
                change,
                block_type,
                parent,
                linked,
            } => {
                let change = Change::of(asker, change);
                match be_host_stack::app_graph::parent_of(parent) {
                    Some(BlockParent::Block(parent)) => {
                        self.queue_placement(host, change, block, block_type, parent, linked);
                    }
                    // Made there: all that is kept is how to take it back.
                    Some(BlockParent::Root) if !linked => {
                        self.remember(change, appeared(block, change.id, BlockParent::Root));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Takes in what `asker` says of the changes it asked for.
    pub fn hear(&mut self, host: &mut impl TransferHost, asker: Option<Asker>, changes: Changes) {
        let (changes, undone, reply) = match changes {
            Changes::Defined(_, Redefinition { was, now, .. }) if was == now => return,
            Changes::Defined(change, defined) => {
                let change = Change { asker, id: change };
                return self.remember(change, MadeChange::Define(defined));
            }
            Changes::Step {
                changes,
                undone,
                reply,
            } => (changes, undone, reply),
            Changes::Made { changes, reply } => {
                self.heard.push(Hearing {
                    asker,
                    changes,
                    reply,
                });
                return self.tell_made();
            }
        };
        self.groups_asked += 1;
        self.groups.push(PendingGroup {
            id: self.groups_asked,
            asker,
            changes,
            undone,
            reply,
            stages: None,
            asked: 0,
            stalled_since: None,
        });
        self.process_groups_at(host, be_host_base::host::now());
    }

    /// Runs what is under way as a frame does: undos and redos, transfers,
    /// then reorders, then copies.
    pub fn step(&mut self, host: &mut impl TransferHost) {
        self.step_at(host, be_host_base::host::now());
    }

    /// When the first of what cannot go on now is dropped (`UNLISTED_WAIT`), after `now`, by the
    /// frame clock.
    pub fn gives_up_at(&self, now: std::time::Duration) -> Option<std::time::Duration> {
        let transfers = self.transfers.iter();
        transfers
            .flat_map(|transfer| [transfer.unlisted_since, transfer.stalled_since])
            .chain(self.reorders.iter().map(|reorder| reorder.stalled_since))
            .chain(self.copies.iter().map(|copy| copy.stalled_since))
            .chain(self.steps.iter().map(|step| step.stalled_since))
            .chain(self.groups.iter().map(|group| group.stalled_since))
            .flatten()
            .map(|since| since + UNLISTED_WAIT)
            .filter(|at| *at > now)
            .min()
    }

    /// Runs what is under way at `now`, by the frame clock, as `step` does.
    pub(crate) fn step_at(&mut self, host: &mut impl TransferHost, now: std::time::Duration) {
        self.process_groups_at(host, now);
        self.process_steps_at(host, now);
        self.process_transfers_at(host, now);
        self.process_reorders_at(host, now);
        self.process_copies_at(host, now);
        self.process_groups_at(host, now);
        self.tell_made();
    }

    /// Answers each who waits to hear of changes that none is under way of any more.
    fn tell_made(&mut self) {
        let transfers = &self.transfers;
        let settled = self.heard.extract_if(.., |hearing| {
            !(transfers.iter()).any(|transfer| hearing.changes.contains(&transfer.change.id))
        });
        for hearing in settled {
            let any = self
                .made
                .iter()
                .any(|made| made.asker == hearing.asker && hearing.changes.contains(&made.id));
            (hearing.reply)(any);
        }
    }

    /// Why a driver should wait on them, by kind.
    pub fn busy(&self) -> [(bool, &'static str); 4] {
        [
            (
                !self.steps.is_empty() || !self.groups.is_empty(),
                "an undo is pending",
            ),
            (!self.transfers.is_empty(), "a transfer is pending"),
            (!self.reorders.is_empty(), "a reorder is pending"),
            (!self.copies.is_empty(), "a copy is pending"),
        ]
    }

    /// How many are under way.
    pub fn len(&self) -> usize {
        self.groups.len()
            + self.steps.len()
            + self.transfers.len()
            + self.reorders.len()
            + self.copies.len()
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
        for copy in self.copies.drain(..) {
            if let CopyStage::Replacing { copy_id, .. } = copy.stage {
                be_host_stack::placing(copy_id, false);
            }
        }
        self.steps.clear();
        for group in self.groups.drain(..) {
            (group.reply)(Stepped::Never);
        }
        for hearing in self.heard.drain(..) {
            (hearing.reply)(false);
        }
        self.made.clear();
        self.arrivals.clear();
    }

    /// Lets go of the changes `asker`, which closed, may no longer take back, and of those it
    /// asked to step that have not begun.
    pub fn asker_closed(&mut self, asker: Asker) {
        self.groups
            .retain(|group| group.stages.is_some() || group.asker != Some(asker));
        self.made.retain(|made| made.asker != Some(asker));
        self.heard.retain(|hearing| hearing.asker != Some(asker));
        for change in self.transfers.iter_mut().map(|it| &mut it.change) {
            change.asker = change.asker.filter(|of| *of != asker);
        }
    }

    /// Keeps `made`, which `change` asked for, for its asker to take back.
    fn remember(&mut self, change: Change, made: MadeChange) {
        if change.asker.is_none() {
            return;
        }
        self.made.push(Made {
            asker: change.asker,
            id: change.id,
            change: made,
        });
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
            .map(|reorder| reorder.order)
            .flat_map(|order| [Some(order.child), Some(order.parent), order.after]);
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

    /// What the transfers under way wait to know of the blocks they take theirs out of.
    pub fn reads(&self) -> impl Iterator<Item = be_host_stack::Query> + '_ {
        let unchecked = self.transfers.iter().filter(|it| it.unchecked);
        unchecked
            .filter_map(PendingTransfer::takes_from)
            .map(be_host_stack::Query::References)
    }

    /// Whether another transfer may wait for its block, `child`, which the graph does not know, to
    /// be listed (`MAX_UNLISTED`): refused, saying so, when it may not.
    fn refused_unlisted(&self, child: Uuid) -> bool {
        let waiting = self
            .transfers
            .iter()
            .filter(|transfer| transfer.unchecked && be_host_stack::node(transfer.child).is_none())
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
                CopyStage::Asked => "a copy to make",
                CopyStage::Copying(_) => "a copy being made",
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
        let groups = self
            .groups
            .iter()
            .map(|_| "changes to take back or make again".to_owned());
        copies
            .chain(groups)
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
        change: Change,
        child: Uuid,
        block_type: Uuid,
        parent: Uuid,
        linked: bool,
    ) {
        // One the block it is in lists in its content moves out of there.
        let holder = parent_block(child).filter(|holder| !linked && *holder != parent);
        if let Some(holder) = holder
            && lists(holder, child) == Some(true)
        {
            let source = SidebarDragSource::Block(holder);
            self.queue_move(host, change, child, block_type, source, parent, false);
            return;
        }
        let last = self.last_of(child);
        let coming = last.is_some_and(|last| last.destination == Some(parent));
        if !linked && (coming || (last.is_none() && stands_in(child, parent))) {
            self.remember(
                change,
                appeared(child, change.id, BlockParent::Block(parent)),
            );
            return;
        }
        let waits = last.is_some();
        if child == parent || coming || (linked && lists(parent, child) == Some(true)) {
            return;
        }
        if refused_offline(parent) || refused_editing(parent, child, true) {
            return;
        }
        let Ok(unlisted) = child_unchecked(child, !linked) else {
            return;
        };
        let unchecked = unlisted || holder.is_some_and(|holder| !read(holder));
        if unlisted && self.refused_unlisted(child) {
            return;
        }
        if !linked && refused_within(parent, child) {
            return;
        }
        host.remember_type(child, block_type);
        if is_unfiled(parent) && !unchecked && !waits {
            if !linked {
                let transfer = PendingTransfer::of(change, child, None, Some(parent), !linked);
                let before = be_host_stack::node(child).and_then(|node| node.parent);
                be_host_stack::set_parent(child, BlockParent::Block(parent));
                self.remember(change, transfer.made(before));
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
            unchecked,
            ..PendingTransfer::of(change, child, None, Some(parent), !linked)
        });
    }

    pub(crate) fn queue_move(
        &mut self,
        host: &mut impl TransferHost,
        change: Change,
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
        // One nothing shows, as what a link was cut from, is checked once the graph lists it.
        let unshown = matches!(source, SidebarDragSource::Block(source) if be_host_stack::node(source).is_none());
        if matches!(source, SidebarDragSource::Block(source) if !unshown && refused_editing(source, child, false))
            || refused_editing(destination, child, true)
        {
            return;
        }
        let Ok(unlisted) = child_unchecked(child, reparents) else {
            return;
        };
        let unchecked = unlisted || unshown;
        if unlisted && self.refused_unlisted(child) {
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
            SidebarDragSource::Block(source) => unshown || ensure_container(host, source),
        };
        if !source_ready || !(is_unfiled(destination) || ensure_container(host, destination)) {
            return;
        }
        if source == SidebarDragSource::Orphaned && !is_reference && !is_unfiled(destination) {
            be_host_stack::placing(child, true);
        }
        self.transfers.push(PendingTransfer {
            left: self.place_in(source, child),
            unchecked,
            ..PendingTransfer::of(
                change,
                child,
                Some(source),
                Some(destination),
                !is_reference,
            )
        });
    }

    /// Queues an undo, or a redo unless `undone`, in `container`.
    fn queue_step(&mut self, host: &mut impl TransferHost, container: Uuid, undone: bool) {
        let pending = PendingStep {
            container,
            undone,
            moved: None,
            group: None,
            stage: StepStage::Held,
            stalled_since: None,
        };
        self.process_step(host, pending, be_host_base::host::now());
    }

    /// Goes on with the groups.
    fn process_groups_at(&mut self, host: &mut impl TransferHost, now: std::time::Duration) {
        for mut group in std::mem::take(&mut self.groups) {
            match self.step_group(host, &mut group, now) {
                Some(stepped) => (group.reply)(stepped),
                None => self.groups.push(group),
            }
        }
    }

    /// Takes `group` as far as it goes now, and answers how it went once it is done.
    fn step_group(
        &mut self,
        host: &mut impl TransferHost,
        group: &mut PendingGroup,
        now: std::time::Duration,
    ) -> Option<Stepped> {
        if group.stages.is_none() {
            if let Some(away) = self.unsettled(group) {
                return away
                    .into_iter()
                    .any(refused_offline)
                    .then_some(Stepped::Later);
            }
            if let Err(stepped) = self.begin(host, group, now)? {
                return Some(stepped);
            }
        }
        loop {
            let under_way = self.steps.iter().any(|step| step.group == Some(group.id))
                || (self.reorders.iter()).any(|reorder| reorder.group == Some(group.id));
            if under_way {
                return None;
            }
            let mut made = 0;
            self.arrivals.retain(|arrived| {
                let its = *arrived == group.id;
                made += usize::from(its);
                !its
            });
            if made < std::mem::take(&mut group.asked) {
                return Some(Stepped::Never);
            }
            let Some(stage) = group.stages.as_mut().and_then(|stages| stages.pop_front()) else {
                return Some(Stepped::Made);
            };
            for part in stage {
                match part {
                    Part::Reorder(order) => {
                        // One whose neighbour is gone stays where it was put back, at the end.
                        let there = |after| lists(order.parent, after) == Some(true);
                        if order.after.is_none_or(there) {
                            group.asked += 1;
                            self.queue_reorder(host, order, Some(group.id));
                        }
                    }
                    Part::Step(moved, undone) => {
                        group.asked += 1;
                        for container in moved.from.into_iter().chain(moved.to) {
                            ensure_container(host, container);
                        }
                        let pending = PendingStep {
                            container: moved.to.or(moved.from).unwrap_or(moved.blocks[0].block),
                            undone,
                            moved: Some(moved),
                            group: Some(group.id),
                            stage: StepStage::Check,
                            stalled_since: None,
                        };
                        self.process_step(host, pending, now);
                    }
                }
            }
        }
    }

    /// Checks that every change of `group` can go, then plans its stages and names what it
    /// named: none while a block of it is not listed yet, and why not, the person told, when one
    /// cannot.
    fn begin(
        &self,
        host: &impl TransferHost,
        group: &mut PendingGroup,
        now: std::time::Duration,
    ) -> Option<Result<(), Stepped>> {
        let undone = group.undone;
        // Without those refused as they were made.
        let changes: Vec<MadeChange> = group
            .changes
            .iter()
            .filter_map(|id| {
                let of = |made: &&Made| made.asker == group.asker && made.id == *id;
                self.made.iter().find(of).map(|made| made.change.clone())
            })
            .collect();
        if changes.is_empty() {
            let again = stepped_word(undone);
            be_host_base::notices::refuse(format!("That can't be {again} any more."));
            return Some(Err(Stepped::Never));
        }
        let unlisted = changes
            .iter()
            .flat_map(MadeChange::blocks)
            .any(|block| be_host_stack::node(block).is_none());
        if unlisted && !stalled(&mut group.stalled_since, now) {
            return None;
        }
        let (mut orders, mut steps, mut left) = (Vec::new(), Vec::new(), Vec::new());
        let mut defines = Vec::new();
        let mut lists = std::collections::HashMap::<Uuid, Vec<Uuid>>::new();
        for change in &changes {
            let MadeChange::Move { of, left: at, back } = change else {
                continue;
            };
            let undone = undone != *back;
            let going = Going::of(of, undone);
            if going.stands() {
                continue;
            }
            if let Some(stepped) = going.refused(group.undone) {
                return Some(Err(stepped));
            }
            if let (true, Some(after), Some(parent)) = (undone, *at, of.from)
                && children_of(host, parent).is_some_and(|children| children.reorder)
            {
                left.extend(of.blocks.iter().map(|moved| {
                    Part::Reorder(Reordering {
                        child: moved.block,
                        parent,
                        after,
                    })
                }));
            }
            if let (false, Some(to)) = (undone, of.to) {
                let listed = lists.entry(to).or_insert_with(|| contents(to));
                listed.extend(of.blocks.iter().map(|moved| moved.block));
            }
            steps.push(Part::Step(of.clone(), undone));
        }
        // A block that came with the group has its place taken back with it, and takes it again
        // whatever its place is now.
        let came = |child: Uuid, parent: Uuid| {
            changes.iter().any(|change| {
                matches!(change, MadeChange::Move { of, .. } if of.to == Some(parent)
                    && of.blocks.iter().any(|moved| moved.block == child))
            })
        };
        for change in &changes {
            match change.clone() {
                MadeChange::Move { .. } => {}
                MadeChange::Reorder {
                    child,
                    parent,
                    from,
                    after,
                } => {
                    let came = came(child, parent);
                    let (after, was) = match undone {
                        true => (from, after),
                        false => (after, from),
                    };
                    if !(came && undone) {
                        let order = Reordering {
                            child,
                            parent,
                            after,
                        };
                        orders.push((order, (!came).then_some(was)));
                    }
                }
                MadeChange::Define(of) => {
                    let (was, now) = match undone {
                        true => (of.now, of.was),
                        false => (of.was, of.now),
                    };
                    let (block, key) = (of.block, of.key);
                    if defined(block, key) != was {
                        refuse_since(block, "changed", undone);
                        return Some(Err(Stepped::Never));
                    }
                    defines.push((block, vec![(key, now)]));
                }
            }
        }
        if undone {
            orders.reverse();
            steps.reverse();
            left.reverse();
        }
        for (order, was) in &orders {
            if refused_offline(order.parent) {
                return Some(Err(Stepped::Later));
            }
            let listed = lists
                .entry(order.parent)
                .or_insert_with(|| contents(order.parent));
            let now = place_of(listed, order.child);
            if was.is_some_and(|was| now != Some(was)) {
                refuse_since(order.child, "moved", undone);
            } else if !order.made_in(listed) {
                let name = name_of(order.child, "that block");
                let again = stepped_word(undone);
                be_host_base::notices::refuse(format!(
                    "What {name} was after is gone, so that can't be {again}."
                ));
            } else {
                continue;
            }
            return Some(Err(Stepped::Never));
        }
        for (block, definition) in defines {
            be_host_stack::define(block, definition);
        }
        let orders = (orders.into_iter().map(|(order, _)| Part::Reorder(order))).collect();
        // Where the others were is among those that came, so they go back first.
        group.stages = Some(std::collections::VecDeque::from(match undone {
            true => vec![orders, steps, left],
            false => vec![steps, orders],
        }));
        Some(Ok(()))
    }

    /// What a change that `group` waits for, one of its own still being made or one that takes a
    /// block of it elsewhere, changes: none when there is none.
    fn unsettled(&self, group: &PendingGroup) -> Option<Vec<Uuid>> {
        let made = self
            .made
            .iter()
            .filter(|made| made.asker == group.asker && group.changes.contains(&made.id));
        let blocks: Vec<Uuid> = made.flat_map(|made| made.change.blocks()).collect();
        let transfer = self.transfers.iter().find(|transfer| {
            group.changes.contains(&transfer.change.id) || blocks.contains(&transfer.child)
        });
        let reorder = (self.reorders.iter()).find(|it| blocks.contains(&it.order.child));
        let step = (self.steps.iter()).find(|step| blocks.iter().any(|block| step.moves(*block)));
        let transfer = transfer.map(|transfer| transfer.containers().collect());
        let reorder = || reorder.map(|reorder| vec![reorder.order.parent]);
        transfer
            .or_else(reorder)
            .or_else(|| step.map(|step| vec![step.container]))
    }

    /// Where `source` lists `child`, once those on their way out of it are gone: none when it
    /// does not or is no container.
    fn place_in(&self, source: SidebarDragSource, child: Uuid) -> Option<Place> {
        let SidebarDragSource::Block(container) = source else {
            return None;
        };
        let mut listed = contents(container);
        listed.retain(|block| {
            *block == child
                || !(self.transfers.iter())
                    .any(|leaves| leaves.child == *block && leaves.source == Some(source))
        });
        place_of(&listed, child)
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
            if going.refused(pending.undone).is_some() {
                return;
            }
            pending.stage = match going.into {
                None => StepStage::Take,
                Some(into) => match step_move(host, into, &moved, taking_back(pending.undone)) {
                    Some(answer) => StepStage::Adding(answer),
                    None if stalled(&mut pending.stalled_since, now) => {
                        refuse_transfer(into, &name, true, Refusal::Type);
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
                Some(ChildAnswer::Refused(why)) => {
                    match why {
                        Refusal::Type => refuse_forgotten(into, &name),
                        Refusal::Unread(why) => refuse_unread(into, &name, "moved", why),
                    }
                    return;
                }
                Some(ChildAnswer::Lost) => return,
                Some(ChildAnswer::Made) => pending.stage = StepStage::Take,
            }
        }
        if matches!(pending.stage, StepStage::Take) {
            going.set_parents(true);
            let Some(out_of) = going.out_of else {
                self.arrived(&pending, &moved, &going);
                return;
            };
            match step_move(host, out_of, &moved, taking_back(pending.undone)) {
                Some(answer) => {
                    pending.stage = StepStage::Taking(answer);
                    pending.stalled_since = None;
                }
                None if stalled(&mut pending.stalled_since, now) => {
                    self.return_step(host, pending, &going, &name, Refusal::Type);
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
                Some(ChildAnswer::Refused(why)) => {
                    self.return_step(host, pending, &going, &name, why);
                }
                // It may have let go, so nothing is undone.
                Some(ChildAnswer::Lost) => {}
                Some(ChildAnswer::Made) => self.arrived(&pending, &moved, &going),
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
        why: Refusal,
    ) {
        going.set_parents(false);
        let Some(out_of) = going.out_of else {
            return;
        };
        refuse_transfer(out_of, name, false, why);
        let (Some(into), Some(moved)) = (going.into, &pending.moved) else {
            return;
        };
        if let Some(answer) = step_move(host, into, moved, taking_back(!pending.undone)) {
            pending.stage = StepStage::Returning(answer);
            self.steps.push(pending);
        }
    }

    /// A step of `moved` is made: transfers that wait for its blocks, asked for from where it took
    /// them, take them from where they are now.
    fn arrived(&mut self, step: &PendingStep, moved: &BlockMove, going: &Going) {
        self.arrivals.extend(step.group);
        let nowhere = match moved.to {
            Some(_) => SidebarDragSource::Unfiled,
            None => SidebarDragSource::Orphaned,
        };
        let to = going.into.map_or(nowhere, SidebarDragSource::Block);
        let from = going.out_of.map_or(nowhere, SidebarDragSource::Block);
        for moved in &moved.blocks {
            went(moved.block, from, to, self.transfers.iter_mut());
        }
    }

    /// Queues `order`, one of the group `group`: whether it did, or it was to be made already.
    fn queue_reorder(
        &mut self,
        host: &mut impl TransferHost,
        order: Reordering,
        group: Option<u64>,
    ) -> bool {
        let Reordering {
            child,
            parent,
            after,
            ..
        } = order;
        if child == parent || after == Some(child) || refused_offline(parent) {
            return false;
        }
        if !may_edit(parent) {
            refuse_reorder(parent, child);
            return false;
        }
        let queued =
            (self.reorders.iter()).any(|reorder| (reorder.order, reorder.group) == (order, group));
        if queued {
            return true;
        }
        if !ensure_container(host, parent) {
            return false;
        }
        self.reorders.push(PendingReorder {
            order,
            group,
            answer: None,
            stalled_since: None,
        });
        true
    }

    fn process_reorders_at(&mut self, host: &mut impl TransferHost, now: std::time::Duration) {
        let pending = std::mem::take(&mut self.reorders);
        for mut reorder in pending {
            let Reordering {
                child,
                parent,
                after,
            } = reorder.order;
            if let Some(answer) = &reorder.answer {
                match answer.answer() {
                    None => self.reorders.push(reorder),
                    Some(ChildAnswer::Refused(Refusal::Type)) => refuse_reorder(parent, child),
                    Some(ChildAnswer::Refused(Refusal::Unread(why))) => {
                        refuse_unread(parent, &name_of(child, "that block"), "moved", why);
                    }
                    Some(ChildAnswer::Made) => self.arrivals.extend(reorder.group),
                    Some(ChildAnswer::Lost) => {}
                }
                continue;
            }
            // The block it goes after may still be on its way there too, or to its own place: one
            // folder's go in order.
            let moving = (self.reorders.iter())
                .any(|before| before.order.parent == parent && before.answer.is_none())
                || self
                    .transfers
                    .iter()
                    .any(|transfer| transfer.child == child || Some(transfer.child) == after)
                || self
                    .steps
                    .iter()
                    .any(|step| step.moves(child) || after.is_some_and(|after| step.moves(after)));
            if !moving {
                reorder.answer = reorder_child(host, reorder.order);
                // Its parent's type is not known yet: it waits, but not for ever.
                if reorder.answer.is_none() && stalled(&mut reorder.stalled_since, now) {
                    refuse_reorder(parent, child);
                    continue;
                }
            }
            self.reorders.push(reorder);
        }
    }

    pub(crate) fn restore(&mut self, host: &mut impl TransferHost, change: Change, id: Uuid) {
        let Some(root) = be_host_stack::with_graph(|graph| graph.deletions().root(id)).flatten()
        else {
            return;
        };
        self.restore_root(host, change, root);
    }

    /// Restores `root`, the deleted block at the top of what Restore put back, where
    /// `restore_to` says: refused when the account may not edit it.
    fn restore_root(&mut self, host: &mut impl TransferHost, change: Change, root: Uuid) {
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
                self.queue_placement(host, change, root, node.content_type, parent, false);
                return;
            }
            RestoreTo::Root => {
                self.reappear(change, root, BlockParent::Root);
                return;
            }
            RestoreTo::Unfiled(unfiled) => {
                self.reappear(change, root, BlockParent::Block(unfiled));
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
                self.reappear(change, root, BlockParent::Block(destination));
            }
            true => refuse_transfer(
                destination,
                &name_of(root, "that block"),
                true,
                Refusal::Type,
            ),
            false => self.queue_move(
                host,
                change,
                root,
                node.content_type,
                SidebarDragSource::Orphaned,
                destination,
                false,
            ),
        }
    }

    /// Gives `block`, which is nowhere, the parent `at`.
    fn reappear(&mut self, change: Change, block: Uuid, at: BlockParent) {
        be_host_stack::set_parent(block, at);
        self.remember(change, appeared(block, change.id, at));
    }

    pub(crate) fn queue_delete(
        &mut self,
        host: &mut impl TransferHost,
        change: Change,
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
        let Ok(unchecked) = child_unchecked(child, !matches!(source, SidebarDragSource::Block(_)))
        else {
            return;
        };
        if unchecked && self.refused_unlisted(child) {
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
            left: self.place_in(source, child),
            unchecked,
            ..PendingTransfer::of(change, child, Some(source), None, false)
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
            if transfer.unchecked {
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
                if let Some(from) = transfer.takes_from() {
                    if !read(from) && !stalled(&mut transfer.stalled_since, now) {
                        self.transfers.push(transfer);
                        continue;
                    }
                    if transfer.source.is_some() || lists(from, transfer.child) == Some(true) {
                        ensure_container(host, from);
                        let source = SidebarDragSource::Block(from);
                        transfer.left = transfer.left.or(self.place_in(source, transfer.child));
                        transfer.source = Some(source);
                    } else if lists(from, transfer.child).is_none() {
                        be_host_base::notices::refuse(format!(
                            "{} couldn't be read, so it may still show {}.",
                            name_of(from, "The folder it was in"),
                            transfer.name
                        ));
                    }
                    transfer.stalled_since = None;
                }
                transfer.unchecked = false;
                if transfer.reparents() && refused_reparenting(transfer.child) {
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
                    self.refused_transfer(transfer, refusing, Refusal::Type);
                    continue;
                }
                if let Some(within) = transfer.goes_within() {
                    self.refused_transfer(transfer, within, Refusal::Type);
                    continue;
                }
                let parent = be_host_stack::node(transfer.child).and_then(|node| node.parent);
                if transfer.step.is_none() {
                    self.remember(transfer.change, transfer.made(parent));
                    transfer.step = Some((transfer.moves(parent), MoveStep::Made));
                }
                let listed = transfer.adds_to().is_some_and(|destination| {
                    let node = be_host_stack::node(destination);
                    // Not read yet, it may.
                    node.and_then(|node| node.refers_to(transfer.child)) != Some(false)
                });
                let before = Before { parent, listed };
                transfer.stage = match transfer.adds_to() {
                    None => TransferStage::Take,
                    Some(destination) => {
                        match transfer.step_in(host, destination) {
                            Some(answer) => TransferStage::Adding(answer),
                            // The destination's type is not known yet: it waits, but not for
                            // ever.
                            None if stalled(&mut transfer.stalled_since, now) => {
                                self.refused_transfer(transfer, destination, Refusal::Type);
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
                    Some(ChildAnswer::Refused(why)) => {
                        // It added nothing.
                        transfer.before = None;
                        self.refused_transfer(transfer, destination, why);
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
                    self.refused_transfer(transfer, within, Refusal::Type);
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
                let Some(answer) = transfer.step_in(host, source) else {
                    // The source's type is not known yet: it waits, but not for ever.
                    if stalled(&mut transfer.stalled_since, now) {
                        self.refused_transfer(transfer, source, Refusal::Type);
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
                    Some(ChildAnswer::Refused(why)) => self.refused_transfer(transfer, source, why),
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
    fn refused_transfer(&mut self, transfer: PendingTransfer, container: Uuid, why: Refusal) {
        be_host_stack::placing(transfer.child, false);
        self.made.retain(|made| made.id != transfer.change.id);
        let into = transfer.source != Some(SidebarDragSource::Block(container));
        refuse_transfer(container, &transfer.name, into, why);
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
    /// container is checked, that it can be edited and still names `source`: the stack's `copy`
    /// answers for whether the account may view that. Acceptable while apps are trusted
    /// (projects/be3/guides/apps/host_services.md).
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
            stage: CopyStage::Asked,
            stalled_since: None,
        });
    }

    fn process_copies_at(&mut self, host: &mut impl TransferHost, now: std::time::Duration) {
        let pending = std::mem::take(&mut self.copies);
        for mut copy in pending {
            if let CopyStage::Asked = copy.stage {
                // Until the container's type is known, it waits, but not for ever.
                let known = ensure_container(host, copy.container)
                    .then(|| children_of(host, copy.container))
                    .flatten();
                match known.map(|children| children.replace) {
                    None if !stalled(&mut copy.stalled_since, now) => {
                        self.copies.push(copy);
                        continue;
                    }
                    None | Some(false) => {
                        refuse_copy(copy.container);
                        continue;
                    }
                    Some(true) => {}
                }
                let names = be_host_stack::node(copy.container)
                    .and_then(|container| container.refers_to(copy.source));
                if names == Some(false) {
                    let container = name_of(copy.container, "That block");
                    be_host_base::notices::refuse(format!(
                        "{container} no longer links to that block, so it wasn't copied."
                    ));
                    continue;
                }
                let copied = be_host_stack::files::copy_into(copy.source, copy.container);
                copy.stage = CopyStage::Copying(copied);
            }
            if let CopyStage::Copying(copied) = &copy.stage {
                let (copy_id, block_type) = match copied.answer() {
                    None => {
                        self.copies.push(copy);
                        continue;
                    }
                    Some(Err(why)) => {
                        let container = name_of(copy.container, "That block");
                        be_host_base::notices::refuse(format!(
                            "{container} still links to the original. {why}"
                        ));
                        continue;
                    }
                    Some(Ok(copied)) => copied,
                };
                be_host_stack::placing(copy_id, true);
                let replace = ChildChange::Replace {
                    old: copy.source,
                    new: copy_id,
                };
                copy.stage = CopyStage::Replacing {
                    copy_id,
                    block_type,
                    answer: change_child(host, copy.container, replace)
                        .unwrap_or_else(ChildChanged::refused),
                };
            }
            let CopyStage::Replacing {
                copy_id,
                block_type,
                answer,
            } = &copy.stage
            else {
                unreachable!("copy stage was just set to Replacing")
            };
            let Some(answer) = answer.answer() else {
                self.copies.push(copy);
                continue;
            };
            be_host_stack::placing(*copy_id, false);
            match answer {
                // It goes to the trash.
                ChildAnswer::Refused(why) => {
                    be_host_stack::set_parent(*copy_id, BlockParent::Detached);
                    match why {
                        Refusal::Type => refuse_copy(copy.container),
                        Refusal::Unread(why) => {
                            refuse_unread(copy.container, "that block", "copied", why);
                        }
                    }
                }
                // The container may name the copy, so it is not deleted: one that is not named is
                // in the trash once the container is saved (`Unplaced`).
                ChildAnswer::Lost => {
                    let container = name_of(copy.container, "That block");
                    be_host_base::notices::refuse(format!(
                        "{container} may still link to the original. If it does, the copy is in \
                         the trash."
                    ));
                }
                ChildAnswer::Made => {
                    host.show_copy(copy.container, *copy_id, *block_type);
                }
            }
        }
    }
}

/// Whether the account may change what `block` holds, as moving a block into, out of or along it, or
/// restoring one, does: at the access the stack gives it, under any simulated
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
    if be_host_stack::access(child).can_edit() {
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
    refuse_transfer(
        container,
        &name_of(child, "that block"),
        into,
        Refusal::Type,
    );
    true
}

/// Refuses moving `child` into itself or into what lies in it, where nothing above would hold
/// either.
fn refused_within(destination: Uuid, child: Uuid) -> bool {
    if !lies_within(destination, child) {
        return false;
    }
    refuse_transfer(
        destination,
        &name_of(child, "that block"),
        true,
        Refusal::Type,
    );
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

/// The change an editor, or the host, asks for.
#[derive(Clone, Copy)]
pub(crate) struct Change {
    asker: Option<Asker>,
    id: Uuid,
}

impl Change {
    fn of(asker: Option<Asker>, id: Uuid) -> Self {
        Self { asker, id }
    }

    /// One no editor takes back.
    #[cfg(test)]
    pub(crate) fn own() -> Self {
        Self {
            asker: None,
            id: Uuid::now_v7(),
        }
    }
}

#[derive(Clone)]
struct PendingTransfer {
    change: Change,
    child: Uuid,
    /// Where its source lists it, for a change an editor may take back.
    left: Option<Place>,
    source: Option<SidebarDragSource>,
    destination: Option<Uuid>,
    parent_after: Option<BlockParent>,
    stage: TransferStage,
    /// What it found as it began to change its destination: none before that, and while it undoes
    /// another.
    before: Option<Before>,
    /// Asked for before the graph knew what it goes by: the block it gives another parent, which
    /// the account must edit (`child_unchecked`), or what it takes it out of (`takes_from`). It
    /// waits for the graph, then is checked before anything else.
    unchecked: bool,
    /// When, by the frame clock, it first found its block unlisted (`UNLISTED_WAIT`).
    unlisted_since: Option<std::time::Duration>,
    /// When, by the frame clock, it first could not go on for a container: read what that lists
    /// (`takes_from`), or ask its type (`stalled`).
    stalled_since: Option<std::time::Duration>,
    /// What the block is called as it is queued, for a refusal to name: the graph can let it go
    /// once its source does.
    name: String,
    /// The move it makes, one step to undo in both of its containers, or takes back once a
    /// container refused it: known from its first change on.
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
    order: Reordering,
    group: Option<u64>,
    /// What the parent's type answered, once the reorder was sent.
    answer: Option<ChildChanged>,
    /// When, by the frame clock, it first could not be sent (`stalled`).
    stalled_since: Option<std::time::Duration>,
}

impl PendingTransfer {
    /// One of `child` out of `source` and into `destination`, whose child it becomes if it
    /// `reparents`.
    fn of(
        change: Change,
        child: Uuid,
        source: Option<SidebarDragSource>,
        destination: Option<Uuid>,
        reparents: bool,
    ) -> Self {
        Self {
            change,
            child,
            left: None,
            source,
            destination,
            parent_after: destination.filter(|_| reparents).map(BlockParent::Block),
            stage: TransferStage::Add,
            before: None,
            unchecked: false,
            unlisted_since: None,
            stalled_since: None,
            name: name_of(child, "that block"),
            step: None,
        }
    }

    /// Makes, or takes back, its part of the move in `container`, as `change_child`.
    fn step_in(&self, host: &impl TransferHost, container: Uuid) -> Option<ChildChanged> {
        let (of, step) = self.step.as_ref()?;
        step_move(host, container, of, *step)
    }

    /// What its editor may take back, of a block whose parent is `parent`.
    fn made(&self, parent: Option<BlockParent>) -> MadeChange {
        match self.parent_after {
            Some(after) if matches!(parent, None | Some(BlockParent::Detached)) => {
                appeared(self.child, self.change.id, after)
            }
            _ => MadeChange::Move {
                of: self.moves(parent),
                left: self.left,
                back: false,
            },
        }
    }

    /// Whether it gives its block another parent, or none, rather than moving a link to it.
    fn reparents(&self) -> bool {
        let out_of_none = |source| !matches!(source, SidebarDragSource::Block(_));
        self.parent_after.is_some() || self.source.is_some_and(out_of_none)
    }

    /// The block it takes its own out of: of one it gives another parent and no source, the
    /// parent it has, if that lists it (`lists`).
    fn takes_from(&self) -> Option<Uuid> {
        match self.source {
            Some(SidebarDragSource::Block(source)) => Some(source),
            Some(_) => None,
            None => parent_block(self.child)
                .filter(|from| self.parent_after.is_some() && self.destination != Some(*from)),
        }
    }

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

    /// The move it makes of a block whose parent is `parent`.
    fn moves(&self, parent: Option<BlockParent>) -> BlockMove {
        let from = match self.source {
            Some(SidebarDragSource::Block(source)) => Some(source),
            _ => None,
        };
        let own = match (self.parent_after, self.destination) {
            (Some(BlockParent::Block(after)), _) => Some(before_move(parent, after)),
            // Deleted where it is itself, rather than a link to it.
            (None, None) => match (parent, from) {
                (Some(BlockParent::Root), None) => Some(DeletedFrom::Root),
                (Some(BlockParent::Block(block)), None) => Some(DeletedFrom::Block(block)),
                (Some(BlockParent::Block(block)), Some(from)) if block == from => {
                    Some(DeletedFrom::Block(from))
                }
                _ => None,
            },
            _ => None,
        };
        BlockMove {
            id: self.change.id,
            blocks: vec![MovedBlock {
                block: self.child,
                parent: own,
            }],
            from,
            to: self.destination,
        }
    }

    /// It is done: what `waiting` holds for its block, asked for from where this one took it, or
    /// from nowhere before this one gave the block its parent, takes it from where it is now.
    fn done(&self, waiting: &mut std::collections::VecDeque<Self>) {
        let Some(to) = self.destination else {
            return;
        };
        let to = match is_unfiled(to) {
            true => SidebarDragSource::Unfiled,
            false => SidebarDragSource::Block(to),
        };
        if self.parent_after.is_some() {
            for later in waiting.iter_mut() {
                let placed = later.source.is_none() && later.parent_after.is_some();
                if later.child == self.child && placed {
                    later.source = Some(to);
                }
            }
        }
        if let Some(from) = self.source {
            went(self.child, from, to, waiting.iter_mut());
        }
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
    Asked,
    /// The stack copies the original and what is in it into the container, which does not name
    /// the copy yet (`be_block_graph::Unplaced`).
    Copying(Copying),
    /// All of the copy is kept, and the container's type was asked to put it, `copy_id`, in the
    /// original's place, so a stop never leaves a container that names a block nowhere.
    Replacing {
        copy_id: Uuid,
        block_type: Uuid,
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

/// The parent a block that goes into `to` had, as a move of it says (`MovedBlock::parent`).
fn before_move(parent: Option<BlockParent>, to: Uuid) -> DeletedFrom {
    match parent {
        Some(BlockParent::Root) => DeletedFrom::Root,
        Some(BlockParent::Block(block)) => DeletedFrom::Block(block),
        Some(BlockParent::Detached) | None => DeletedFrom::Block(to),
    }
}

/// What `block` is, that was nowhere, once it is in `at`: taking that back deletes it.
fn appeared(block: Uuid, id: Uuid, at: BlockParent) -> MadeChange {
    let (to, parent) = match at {
        BlockParent::Block(parent) => (
            Some(parent).filter(|parent| !is_unfiled(*parent)),
            DeletedFrom::Block(parent),
        ),
        BlockParent::Root | BlockParent::Detached => (None, DeletedFrom::Root),
    };
    MadeChange::Move {
        of: BlockMove {
            id,
            blocks: vec![MovedBlock {
                block,
                parent: Some(parent),
            }],
            from: None,
            to,
        },
        left: None,
        back: to.is_none(),
    }
}

impl MadeChange {
    /// The blocks it changed, their containers aside.
    fn blocks(&self) -> Vec<Uuid> {
        match self {
            Self::Move { of, .. } => of.blocks.iter().map(|moved| moved.block).collect(),
            Self::Reorder { child, .. } => vec![*child],
            Self::Define(of) => vec![of.block],
        }
    }
}

/// What `container` lists, in order.
fn contents(container: Uuid) -> Vec<Uuid> {
    be_host_stack::node(container).map_or(Vec::new(), |node| node.contents())
}

/// Whether `container` lists `block`: none while its content is not read.
fn lists(container: Uuid, block: Uuid) -> Option<bool> {
    be_host_stack::node(container).and_then(|node| node.refers_to(block))
}

/// Whether the content of `container` is read, or could not be: until then `lists` may yet
/// answer.
fn read(container: Uuid) -> bool {
    crate::serving::looked_up(be_host_stack::Query::References(container))
}

/// The block that is `child`'s parent, unless that is an Unfiled, which lists nothing.
fn parent_block(child: Uuid) -> Option<Uuid> {
    let parent = be_host_stack::node(child)?.parent?.block()?;
    (!is_unfiled(parent)).then_some(parent)
}

/// Whether `block` is a child of `parent`, which lists it unless it lists nothing.
fn stands_in(block: Uuid, parent: Uuid) -> bool {
    be_host_stack::node(block).and_then(|node| node.parent) == Some(BlockParent::Block(parent))
        && (is_unfiled(parent) || lists(parent, block) == Some(true))
}

fn place_of(listed: &[Uuid], child: Uuid) -> Option<Place> {
    let at = listed.iter().position(|block| *block == child)?;
    Some(at.checked_sub(1).map(|before| listed[before]))
}

/// What `block`'s metadata holds under `key`.
fn defined(block: Uuid, key: Uuid) -> Option<Vec<u8>> {
    be_host_stack::node(block)?
        .metadata
        .defined
        .get(&key)
        .cloned()
}

fn stepped_word(undone: bool) -> &'static str {
    match undone {
        true => "undone",
        false => "redone",
    }
}

/// What was done to `block` cannot be stepped, as it has been `changed` since.
fn refuse_since(block: Uuid, changed: &str, undone: bool) {
    let name = capitalized(&name_of(block, "that block"));
    let again = stepped_word(undone);
    be_host_base::notices::refuse(format!(
        "{name} has been {changed} since, so that can't be {again}."
    ));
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
    group: Option<u64>,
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
            blocks.chain(moved.from).chain(moved.to)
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
        // A block its container lets go of stays that one's child, which it is deleted from: any
        // other that is deleted has no parent.
        let there = |before: DeletedFrom| match (moved.to, before) {
            (Some(to), _) => BlockParent::Block(to),
            (None, DeletedFrom::Block(from)) if moved.from == Some(from) => {
                BlockParent::Block(from)
            }
            (None, _) => BlockParent::Detached,
        };
        let blocks = moved
            .blocks
            .iter()
            .map(|MovedBlock { block, parent }| GoingBlock {
                block: *block,
                parents: parent.map(|parent| {
                    let (there, before) = (there(parent), parent_of(parent));
                    match undone {
                        true => (there, before),
                        false => (before, there),
                    }
                }),
            })
            .collect();
        let (from, to) = (moved.from, moved.to.filter(|to| !is_unfiled(*to)));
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
            if let Some((now, after)) = *parents
                && now != after
            {
                be_host_stack::set_parent(*block, if forward { after } else { now });
            }
        }
    }

    /// Whether each of its blocks is where it goes.
    fn stands(&self) -> bool {
        self.blocks.iter().all(|GoingBlock { block, parents }| {
            let parent = be_host_stack::node(*block).and_then(|node| node.parent);
            let refers = |container: Option<Uuid>| lists(container?, *block);
            match parents {
                Some((now, after)) if now != after => parent == Some(*after),
                Some((now, _)) if parent != Some(*now) => false,
                _ => {
                    self.into
                        .is_none_or(|into| refers(Some(into)) == Some(true))
                        && refers(self.out_of) != Some(true)
                }
            }
        })
    }

    /// Refuses the whole of it, saying why, when a container cannot change now, is deleted, or
    /// one of its blocks is no longer where the move left it or may not go. Where it stands
    /// already (its undo, stepped in the history, was refused), there is nothing to say.
    fn refused(&self, undone: bool) -> Option<Stepped> {
        if self.stands() {
            return Some(Stepped::Never);
        }
        let parents = (self.blocks.iter()).filter_map(|block| block.parents?.1.block());
        let gains: Vec<Uuid> = self.into.into_iter().chain(parents).collect();
        if (gains.iter().copied().chain(self.out_of)).any(refused_offline) {
            return Some(Stepped::Later);
        }
        self.barred(&gains, undone).then_some(Stepped::Never)
    }

    /// Whether it can never go, its blocks into `gains`: the person is told why.
    fn barred(&self, gains: &[Uuid], undone: bool) -> bool {
        let Some(first) = self.blocks.first() else {
            return true;
        };
        for container in gains.iter().copied() {
            if refused_editing(container, first.block, true) {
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
            && refused_editing(container, first.block, false)
        {
            return true;
        }
        self.blocks.iter().any(|GoingBlock { block, parents }| {
            let away = match parents {
                Some((now, _)) => {
                    be_host_stack::node(*block).and_then(|node| node.parent) != Some(*now)
                }
                None => false,
            };
            let gone = self
                .out_of
                .is_some_and(|container| lists(container, *block) == Some(false));
            if away || gone {
                let since = match away && be_host_stack::node(*block).is_some() {
                    true => "moved",
                    false => "removed",
                };
                refuse_since(*block, since, undone);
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
fn refuse_transfer(container: Uuid, child: &str, into: bool, why: Refusal) {
    if let Refusal::Unread(why) = why {
        return refuse_unread(container, child, "moved", why);
    }
    let container = name_of(container, "That block");
    be_host_base::notices::refuse(match into {
        true => format!("{container} can't hold {child}, so it stays where it was."),
        false => format!("{container} can't let go of {child}, so it stays where it was."),
    });
}

/// The block called `child` was not `done` (moved or copied), as this build does not read what
/// of `container` would change: nothing of it waits.
fn refuse_unread(container: Uuid, child: &str, done: &str, why: Misread) {
    let container = name_of(container, "that block");
    let child = capitalized(child);
    be_host_base::notices::refuse(match why {
        Misread::Newer => format!(
            "{child} wasn't {done}: a newer version of be-host changed {container}. Update this \
             device, then try again."
        ),
        Misread::Damaged => format!(
            "{child} wasn't {done}: some of {container} is damaged. Replace or remove what is \
             damaged there, then try again."
        ),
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
            | BlockCommand::Restore { .. }
            | BlockCommand::Place { .. }
            | BlockCommand::Undo
            | BlockCommand::Redo
    )
}

pub fn drag_source(location: be_sdk_api::BlockParent) -> SidebarDragSource {
    match location {
        be_sdk_api::BlockParent::Root => SidebarDragSource::Root,
        be_sdk_api::BlockParent::Detached => SidebarDragSource::Orphaned,
        be_sdk_api::BlockParent::Unfiled => SidebarDragSource::Unfiled,
        be_sdk_api::BlockParent::Block(id) if is_unfiled(id) => SidebarDragSource::Unfiled,
        be_sdk_api::BlockParent::Block(id) => SidebarDragSource::Block(id),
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
