//! The transfers of blocks between containers an editor asks for (delete, move, place,
//! reorder, copy in place, restore; projects/be3/guides/blocks/host.md, "Children, duplication and
//! holding"), which be-host and
//! the block stack's instance run alike: each change goes through the container's type, which
//! answers whether it made it (`be_host_stack::ChildChanged`), a block put back where a type
//! refused it, and the person told why. What the host that runs them reaches of its blocks is
//! a `TransferHost`'s.

use be_block_graph::BlockParent;
use be_host_stack::ChildChanged;
use uuid::Uuid;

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

/// Changes `container`'s content through its type: none while the host does not know the type
/// or the stack does not have the type yet, otherwise what the type answers.
fn change_child(
    host: &impl TransferHost,
    container: Uuid,
    change: be_block_content::ChildChange,
) -> Option<ChildChanged> {
    be_host_stack::change_child(container, host.block_type_of(container)?, change)
}

/// What `container`'s type's manifest says of its children, none while it is not known yet.
fn children_of(
    host: &impl TransferHost,
    container: Uuid,
) -> Option<be_sdk_manifest::ChildOperations> {
    Some(be_host_staged::discovery::block_type(host.block_type_of(container)?)?.children)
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
        be_block_content::ChildChange::Reorder {
            block: child,
            after,
        },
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

/// The transfers, reorders and copies under way.
#[derive(Default)]
pub struct Transfers {
    transfers: Vec<PendingTransfer>,
    reorders: Vec<PendingReorder>,
    copies: Vec<PendingCopy>,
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
    /// (`is_transfer`): a delete, move, placement, reorder, unlink (a copy in its place) or
    /// restore. Any other command is not one of the transfers', which leave it alone.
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

    /// Runs what is under way as a frame does: transfers, then reorders, then copies.
    pub fn step(&mut self, host: &mut impl TransferHost) {
        self.step_at(host, be_host_base::host::now());
    }

    /// Runs what is under way at `now`, by the frame clock, as `step` does.
    pub(crate) fn step_at(&mut self, host: &mut impl TransferHost, now: std::time::Duration) {
        self.process_transfers_at(host, now);
        self.process_reorders_at(host, now);
        self.process_copies_at(host, now);
    }

    /// Why a driver should wait on them, by kind.
    pub fn busy(&self) -> [(bool, &'static str); 3] {
        [
            (!self.transfers.is_empty(), "a transfer is pending"),
            (!self.reorders.is_empty(), "a reorder is pending"),
            (!self.copies.is_empty(), "a copy is pending"),
        ]
    }

    /// Whether nothing is under way.
    pub fn is_empty(&self) -> bool {
        self.transfers.is_empty() && self.reorders.is_empty() && self.copies.is_empty()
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
        transfers.chain(reorders).chain(copies).flatten()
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
                TransferStage::DeleteSource => "to delete from its source",
                TransferStage::DeletingSource(_) => "deleting from its source",
                TransferStage::AddDestination => "to add to its destination",
                TransferStage::AddingDestination(_) => "adding to its destination",
            };
            let what = match transfer.putting_back {
                true => "a transfer putting a block back",
                false => "a transfer",
            };
            format!("{what} {stage} {:?}", transfer.destination)
        });
        let reorders = self.reorders.iter().map(|reorder| {
            match reorder.answer {
                Some(_) => "a reorder sent",
                None => "a reorder to send",
            }
            .to_owned()
        });
        copies
            .chain(transfers)
            .chain(reorders)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// How many copies are under way.
    pub fn copies(&self) -> usize {
        self.copies.len()
    }

    /// The copy the first copy under way puts in its original's place, once its container's type
    /// was asked to.
    pub fn first_copy(&self) -> Option<Uuid> {
        match self.copies.first()?.stage {
            CopyStage::Replacing { copy_id, .. } => Some(copy_id),
            CopyStage::Duplicate => None,
        }
    }

    /// What it sent to containers' types and waits to hear back.
    pub fn awaited(&self) -> Vec<ChildChanged> {
        let copies = self.copies.iter().filter_map(|copy| match &copy.stage {
            CopyStage::Replacing { answer, .. } => Some(answer.clone()),
            _ => None,
        });
        let transfers = self
            .transfers
            .iter()
            .filter_map(|transfer| match &transfer.stage {
                TransferStage::DeletingSource(answer)
                | TransferStage::AddingDestination(answer) => Some(answer.clone()),
                _ => None,
            });
        let reorders = self
            .reorders
            .iter()
            .filter_map(|reorder| reorder.answer.clone());
        copies.chain(transfers).chain(reorders).collect()
    }

    pub(crate) fn queue_placement(
        &mut self,
        host: &mut impl TransferHost,
        child: Uuid,
        block_type: Uuid,
        parent: Uuid,
        linked: bool,
    ) {
        if refused_offline(parent) || refused_editing(parent, child, true) {
            return;
        }
        let Ok(unchecked_child) = child_unchecked(child, !linked) else {
            return;
        };
        if unchecked_child && self.refused_unlisted(child) {
            return;
        }
        if child == parent
            || self
                .transfers
                .iter()
                .any(|pending| pending.child == child && pending.destination == Some(parent))
        {
            return;
        }
        host.remember_type(child, block_type);
        if is_unfiled(parent) && !unchecked_child {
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
            stage: TransferStage::AddDestination,
            putting_back: false,
            unchecked_child,
            unlisted_since: None,
            stalled_since: None,
            name: name_of(child, "that block"),
            was_after: None,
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
        if refused_offline(destination)
            || matches!(source, SidebarDragSource::Block(source) if refused_offline(source))
        {
            return;
        }
        // A move that is not of a reference gives the block a parent, and one out of the root,
        // the orphaned or Unfiled detaches it on the way.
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
        if self
            .transfers
            .iter()
            .any(|pending| pending.child == child && pending.destination == Some(destination))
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
            stage: TransferStage::DeleteSource,
            putting_back: false,
            unchecked_child,
            unlisted_since: None,
            stalled_since: None,
            name: name_of(child, "that block"),
            was_after: match source {
                SidebarDragSource::Block(source) => sibling_before(source, child),
                _ => None,
            },
        });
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

    pub fn process_pending_reorders(&mut self, host: &mut impl TransferHost) {
        self.process_reorders_at(host, be_host_base::host::now());
    }

    fn process_reorders_at(&mut self, host: &mut impl TransferHost, now: std::time::Duration) {
        let pending = std::mem::take(&mut self.reorders);
        for mut reorder in pending {
            if let Some(answer) = &reorder.answer {
                match answer.answer() {
                    None => self.reorders.push(reorder),
                    Some(false) => refuse_reorder(reorder.parent, reorder.child),
                    Some(true) => {}
                }
                continue;
            }
            let moving = self
                .transfers
                .iter()
                .any(|transfer| transfer.child == reorder.child);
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
        let Some(root) = be_host_stack::with_graph(|graph| graph.deleted_root(id)).flatten() else {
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
                .and_then(|parent| be_host_staged::discovery::block_type(parent.content_type))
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
        if self.transfers.iter().any(|pending| {
            pending.child == child
                && pending.source == Some(source)
                && pending.destination.is_none()
        }) {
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
            stage: TransferStage::DeleteSource,
            putting_back: false,
            unchecked_child,
            unlisted_since: None,
            stalled_since: None,
            name: name_of(child, "that block"),
            was_after: None,
        });
    }

    pub fn process_pending_transfers(&mut self, host: &mut impl TransferHost) {
        self.process_transfers_at(host, be_host_base::host::now());
    }

    /// Runs the transfers under way at `now`, by the frame clock.
    pub(crate) fn process_transfers_at(
        &mut self,
        host: &mut impl TransferHost,
        now: std::time::Duration,
    ) {
        let pending = std::mem::take(&mut self.transfers);
        for mut transfer in pending {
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
            // The transfer lives only in memory: leaving the source before the destination can
            // take the block would lose it from both on a restart.
            if matches!(transfer.stage, TransferStage::DeleteSource)
                && transfer.destination.is_some_and(|destination| {
                    !is_unfiled(destination) && be_host_stack::out_of_reach(destination)
                })
            {
                self.transfers.push(transfer);
                continue;
            }
            // The account's access may have changed since it was queued: checked again before
            // the source and the destination are changed.
            if matches!(transfer.stage, TransferStage::DeleteSource)
                && let Some(SidebarDragSource::Block(source)) = transfer.source
                && !may_edit(source)
            {
                self.refused_transfer(transfer, false);
                continue;
            }
            if matches!(transfer.stage, TransferStage::DeleteSource) {
                transfer.stage = match transfer.source {
                    None | Some(SidebarDragSource::Orphaned) => TransferStage::AddDestination,
                    Some(SidebarDragSource::Unfiled) if transfer.destination.is_some() => {
                        TransferStage::AddDestination
                    }
                    Some(SidebarDragSource::Root | SidebarDragSource::Unfiled) => {
                        be_host_stack::set_parent(transfer.child, BlockParent::Detached);
                        TransferStage::AddDestination
                    }
                    Some(SidebarDragSource::Block(source)) => {
                        let deleting = change_child(
                            host,
                            source,
                            be_block_content::ChildChange::Delete(transfer.child),
                        );
                        let Some(answer) = deleting else {
                            // The source's type is not known yet: it waits, but not for ever.
                            if stalled(&mut transfer.stalled_since, now) {
                                self.refused_transfer(transfer, false);
                            } else {
                                self.transfers.push(transfer);
                            }
                            continue;
                        };
                        transfer.stalled_since = None;
                        TransferStage::DeletingSource(answer)
                    }
                };
            }
            if let TransferStage::DeletingSource(answer) = &transfer.stage {
                match answer.answer() {
                    None => {
                        self.transfers.push(transfer);
                        continue;
                    }
                    Some(false) => {
                        self.refused_transfer(transfer, false);
                        continue;
                    }
                    Some(true) => transfer.stage = TransferStage::AddDestination,
                }
            }
            if matches!(transfer.stage, TransferStage::AddDestination)
                && let Some(destination) = transfer.destination
                && !may_edit(destination)
            {
                self.refused_transfer(transfer, true);
                continue;
            }
            if matches!(transfer.stage, TransferStage::AddDestination)
                && let Some(destination) = transfer.destination
                && !is_unfiled(destination)
            {
                let adding = change_child(
                    host,
                    destination,
                    be_block_content::ChildChange::Add(transfer.child),
                );
                let Some(answer) = adding else {
                    // The destination's type is not known yet: it waits, but not for ever, and
                    // the block goes back where it was.
                    if stalled(&mut transfer.stalled_since, now) {
                        self.refused_transfer(transfer, true);
                    } else {
                        self.transfers.push(transfer);
                    }
                    continue;
                };
                transfer.stalled_since = None;
                transfer.stage = TransferStage::AddingDestination(answer);
            }
            if let TransferStage::AddingDestination(answer) = &transfer.stage {
                match answer.answer() {
                    None => {
                        self.transfers.push(transfer);
                        continue;
                    }
                    Some(false) => {
                        self.refused_transfer(transfer, true);
                        continue;
                    }
                    Some(true) => {}
                }
            }

            // A block put back goes where it sat, when its source keeps an order and still
            // holds the sibling it followed: adding put it last.
            if transfer.putting_back
                && let (Some(after), Some(source)) = (transfer.was_after, transfer.destination)
                && keeps_order(host, source)
                && after.is_none_or(|sibling| {
                    be_host_stack::node(source)
                        .is_some_and(|node| node.contents().contains(&sibling))
                })
            {
                self.queue_reorder(host, transfer.child, source, after);
            }
            if let Some(parent) = transfer.parent_after {
                be_host_stack::set_parent(transfer.child, parent);
            }
            if !matches!(transfer.parent_after, Some(BlockParent::Block(_))) {
                be_host_stack::placing(transfer.child, false);
            }
        }
    }

    /// A container's type refused a transfer's change: out of its source (`into` false) or into
    /// its destination. The block goes back where the file tree showed it, its source taking it
    /// again when it already let it go, and the person is told why.
    fn refused_transfer(&mut self, transfer: PendingTransfer, into: bool) {
        be_host_stack::placing(transfer.child, false);
        if into {
            match transfer.source {
                Some(SidebarDragSource::Block(source)) => {
                    self.transfers.push(PendingTransfer {
                        child: transfer.child,
                        source: None,
                        destination: Some(source),
                        parent_after: None,
                        stage: TransferStage::AddDestination,
                        putting_back: true,
                        unchecked_child: false,
                        unlisted_since: None,
                        stalled_since: None,
                        name: transfer.name.clone(),
                        was_after: transfer.was_after,
                    });
                }
                Some(SidebarDragSource::Root) => {
                    be_host_stack::set_parent(transfer.child, BlockParent::Root);
                }
                Some(SidebarDragSource::Unfiled | SidebarDragSource::Orphaned) | None => {}
            }
        }
        if transfer.putting_back {
            if let Some(source) = transfer.destination {
                refuse_put_back(source, &transfer.name);
            }
            return;
        }
        let container = match (into, transfer.destination, transfer.source) {
            (true, Some(destination), _) => destination,
            (false, _, Some(SidebarDragSource::Block(source))) => source,
            _ => return,
        };
        refuse_transfer(container, &transfer.name, into);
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

    pub fn process_pending_copies(&mut self, host: &mut impl TransferHost) {
        self.process_copies_at(host, be_host_base::host::now());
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
                Some(false) => {
                    refuse_copy(copy.container);
                    continue;
                }
                Some(true) => {}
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

/// A deleted block the account may not edit cannot be restored.
fn refuse_restore(block: Uuid) {
    let name = name_of(block, "That block");
    be_host_base::notices::refuse(format!("{name} can't be restored: you can't edit it."));
}

/// Whether `block`'s type keeps an order of its children (its manifest's
/// `children.reorder`).
fn keeps_order(host: &impl TransferHost, block: Uuid) -> bool {
    host.block_type_of(block)
        .and_then(be_host_staged::discovery::block_type)
        .is_some_and(|block_type| block_type.children.reorder)
}

#[derive(Clone)]
struct PendingTransfer {
    child: Uuid,
    source: Option<SidebarDragSource>,
    destination: Option<Uuid>,
    parent_after: Option<BlockParent>,
    stage: TransferStage,
    /// Puts a block back in the source a refused move took it out of: refused again, it is not
    /// reported twice.
    putting_back: bool,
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
    /// Where the block sat in a source block, after which sibling (none: first), as it was
    /// queued: a block put back after a refusal goes back there when the source keeps an order.
    was_after: Option<Option<Uuid>>,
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

/// A transfer takes a block out of its source, then puts it in its destination, each through
/// the container's type, which answers whether it made the change.
#[derive(Clone)]
enum TransferStage {
    DeleteSource,
    DeletingSource(ChildChanged),
    AddDestination,
    AddingDestination(ChildChanged),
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
    pub deleted_from: Option<be_block_content::DeletedFrom>,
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
        Some(BlockParent::Block(parent)) => Some(be_block_content::DeletedFrom::Block(parent)),
        _ => restoring.deleted_from,
    };
    match from {
        Some(be_block_content::DeletedFrom::Block(parent))
            if restoring.unfiled == Some(parent) && usable(parent) =>
        {
            RestoreTo::Unfiled(parent)
        }
        Some(be_block_content::DeletedFrom::Root) if restoring.root_addable => RestoreTo::Root,
        Some(be_block_content::DeletedFrom::Block(parent)) if usable(parent) && addable(parent) => {
            RestoreTo::Into(parent)
        }
        Some(be_block_content::DeletedFrom::Root | be_block_content::DeletedFrom::Block(_))
        | None => restoring
            .unfiled
            .map_or(RestoreTo::Nowhere, RestoreTo::Unfiled),
    }
}

/// Whether `block` is an account's Unfiled, which lists nothing: a block goes into it by its
/// parent alone.
pub fn is_unfiled(block: Uuid) -> bool {
    be_host_stack::node(block).is_some_and(|node| node.unfiled())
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

/// The sibling `child` follows in `container`'s content (none: it is first), or none when the
/// container does not hold it.
fn sibling_before(container: Uuid, child: Uuid) -> Option<Option<Uuid>> {
    let contents = be_host_stack::node(container)?.contents();
    let at = contents.iter().position(|held| *held == child)?;
    Some(at.checked_sub(1).map(|before| contents[before]))
}

/// A source that let a block go refused to take it back after its destination refused it.
fn refuse_put_back(source: Uuid, child: &str) {
    let source = name_of(source, "Its folder");
    be_host_base::notices::refuse(format!("{source} couldn't take {child} back either."));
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
        && be_host_stack::with_graph(|graph| graph.deleted_root(parent).is_none()).unwrap_or(false)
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
