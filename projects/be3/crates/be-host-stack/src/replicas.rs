use std::sync::{Arc, PoisonError};

use std::sync::Mutex;

use be_block_client::{ClientError, Peer};
use be_block_commit::CommitId;
use be_block_content::Misread;
use be_block_protocol::ErrorCode;
use be_block_type_host::Conflict;
use be_sdk_type_api::{Description, EditorId, Status};
use be_sdk_type_guest::editor::ToEditor;
use uuid::Uuid;

use super::{
    Content,
    worker::{Kept, Shared, Store},
};

pub use be_block_type_host::HOST_EDITOR;

pub(super) type Replicas = be_block_type_host::Replicas<Shared>;

impl be_block_type_host::Host for Shared {
    type Store = Store;

    // Not through the worker's `Tasks` (`Shared::starting`): a replica's work is the type
    // modules', which keep the stack busy while they have any (`Seen::typing`).
    fn spawn(task: impl Future<Output = ()> + 'static) {
        super::platform::spawn_local(task);
    }

    fn wake() {
        crate::changes::wake();
    }

    fn record(shared: &Arc<Mutex<Self>>, error: ClientError) {
        super::worker::record(shared, error);
    }

    fn record_sync(shared: &Arc<Mutex<Self>>, error: ClientError) {
        super::worker::record_sync(shared, error);
    }

    fn not_taken(peer: &Peer<Store>, shared: &Arc<Mutex<Self>>, block: Uuid, code: ErrorCode) {
        super::worker::not_taken(peer, shared, block, Some(code));
    }

    fn uncombined(
        peer: &Peer<Store>,
        shared: &Arc<Mutex<Self>>,
        block: Uuid,
        misread: Option<Misread>,
    ) {
        super::worker::uncombined(peer, shared, block, misread);
    }

    fn keys_late(peer: &Peer<Store>, shared: &Arc<Mutex<Self>>, blocks: &[Uuid]) {
        super::worker::keys_late(peer, shared, blocks);
    }

    fn key_came(shared: &Arc<Mutex<Self>>, block: Uuid) {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.keep_no_more(block, Kept::Keyless);
        held.progressed += 1;
        drop(held);
        crate::changes::wake();
    }

    fn tell(
        peer: &Peer<Store>,
        shared: &Arc<Mutex<Self>>,
        block: Uuid,
        say: impl FnOnce(&str) -> String,
    ) {
        super::worker::tell(peer, shared, block, say);
    }

    fn report(shared: &Arc<Mutex<Self>>, message: String) {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.error = Some(message);
        held.progressed += 1;
    }

    fn connecting(shared: &Arc<Mutex<Self>>) -> bool {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.connecting()
    }

    fn set_locked(shared: &Arc<Mutex<Self>>, block: Uuid, locked: bool) {
        super::worker::set_locked(shared, block, locked);
    }

    fn set_marked(shared: &Arc<Mutex<Self>>, block: Uuid, marked: bool) {
        super::worker::set_marked(shared, block, marked);
    }

    fn owned(shared: &Arc<Mutex<Self>>, block: Uuid) -> bool {
        shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .owned
            .contains(&block)
    }

    fn reset_notice() {
        crate::seen::notice(crate::seen::Notice::Report(
            "Some of this device's settings could not be read, so they were reset.".to_owned(),
        ));
    }

    fn newer_notice() {
        crate::seen::notice(crate::seen::Notice::Report(
            "Some of your settings were changed by a newer version of be-host. Update this device to use and change them here."
                .to_owned(),
        ));
    }

    fn known_head(shared: &Arc<Mutex<Self>>, block: Uuid) -> Option<CommitId> {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.graph.get(block).and_then(|node| node.head)
    }

    fn to_editor(shared: &Arc<Mutex<Self>>, block: Uuid, editor: EditorId, bytes: Vec<u8>) -> bool {
        to_editor(shared, block, editor, bytes);
        true
    }

    fn content(shared: &Arc<Mutex<Self>>, block: Uuid, content_type: Uuid, bytes: Vec<u8>) {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        // A replica that opened the block may hold a version of it the device did not count.
        held.reach_dirty.insert(block);
        let revision = held
            .blocks
            .get(&block)
            .map_or(0, |content| content.revision);
        let mut content = Content::new(content_type, bytes);
        content.revision = revision + 1;
        held.blocks.insert(block, content);
        held.previewed.remove(&block);
        held.touch(block);
    }

    fn released(shared: &Arc<Mutex<Self>>, block: Uuid) {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.blocks.remove(&block);
        held.replica_heads.remove(&block);
        held.holding.remove(&block);
        held.described.remove(&block);
        held.graph.forget_derived(block);
        held.graph.forget_reported_head(block);
        held.graph.forget_references(block);
        held.previewed.remove(&block);
        held.histories.remove(&block);
        held.presence.remove(&block);
        held.peer_messages.remove(&block);
        held.touch(block);
        drop(held);
        super::worker::set_unreadable(shared, block, None);
        crate::hosting::left(shared, block);
    }

    fn status(shared: &Arc<Mutex<Self>>, block: Uuid, status: &Status, behind: bool) {
        let locked = {
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            let said = held.replica_heads.get(&block).copied();
            let before = match said {
                Some((head, _)) => head,
                // It opens on what the graph knows, and saved nothing yet.
                None => held.graph.get(block).and_then(|node| node.head),
            };
            if status.undo.is_some() {
                held.replica_heads
                    .insert(block, (status.head, status.clean));
            }
            match status.holder {
                true => held.holding.insert(block),
                false => held.holding.remove(&block),
            };
            if before != status.head {
                held.saves += 1;
                if status.holder {
                    held.search.sealed(block);
                }
                held.touch(block);
            }
            // A replica that opens on nothing saved has saved nothing: what it said stands. One
            // whose edits are in its head after all, undone, saves nothing either, but nothing
            // of them is refused any more.
            let undone = status.clean && said.is_some_and(|(_, clean)| !clean);
            let taken = undone || before != status.head && status.head.is_some();
            let combined = !status.uncombined && status.undo.is_some();
            for (kept, over) in [(Kept::NotTaken, taken), (Kept::Twice, combined)] {
                if over {
                    held.keep_no_more(block, kept);
                }
            }
            // Read first: a write through `Part` copies what a `Seen` handed over shares, and
            // a replica reports its status on every edit, mostly with the head unchanged.
            if !behind && !held.graph.reports(block, status.head) {
                held.graph.report_head(block, status.head);
            }
            if let Some(undo) = &status.undo {
                let history = super::History {
                    can_undo: undo.can_undo,
                    can_redo: undo.can_redo,
                    restarted_at: undo.restarted_at,
                    lost_edits: undo.lost_edits,
                };
                if held.histories.get(&block) != Some(&history) {
                    held.histories.insert(block, history);
                    held.touch(block);
                }
            }
            held.locked.contains(&block)
        };
        if status.uncombined {
            super::worker::counted_twice(shared, block);
        }
        // One without its key does not open for that, whatever else it said of itself. One still
        // opening says nothing yet: what was said before it opened again stands until it has.
        let opening = status.undo.is_none() && status.unreadable.is_none();
        if locked || !opening {
            let status = Some(status).filter(|status| !locked || status.unreadable.is_none());
            super::worker::set_unreadable(shared, block, status);
        }
    }

    fn described(
        shared: &Arc<Mutex<Self>>,
        block: Uuid,
        references: Vec<Uuid>,
        description: Description,
    ) {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if !held.graph.refers(block, &references) {
            held.graph.refer(block, references);
        }
        if held.described.get(&block) != Some(&description) {
            held.described.insert(block, description);
            held.touch(block);
        }
    }

    fn conflict(shared: &Arc<Mutex<Self>>, block: Uuid, conflict: Conflict) {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.conflicts.entry(block).or_default().push(conflict);
        crate::changes::stale();
        held.progressed += 1;
        held.touch(block);
    }

    fn counted(
        shared: &Arc<Mutex<Self>>,
        unsealed_blocks: Vec<be_block_type_host::Owing>,
        owing_blocks: Vec<be_block_type_host::Owing>,
        undurable_blocks: Vec<be_block_type_host::Owing>,
        unwritten: impl FnOnce() -> usize,
    ) {
        let unsealed = unsealed_blocks.len();
        let owing = owing_blocks.len();
        let undurable = undurable_blocks.len();
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        // A seal moved edits into the outbox, which `waiting` counts only at the next `report`.
        held.recounting |= unsealed < held.unsealed;
        if (held.unsealed, held.owing, held.undurable) != (unsealed, owing, undurable) {
            held.progressed += 1;
        }
        held.progress.owing_blocks = owing_blocks;
        held.progress.unsealed_blocks = unsealed_blocks;
        held.progress.undurable_blocks = undurable_blocks;
        held.unsealed = unsealed;
        held.owing = owing;
        held.undurable = undurable;
        held.unwritten = unwritten();
    }

    fn leaving(shared: &Arc<Mutex<Self>>, leaving: bool) {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.leaving = leaving;
        held.progressed += 1;
    }

    fn asking(shared: &Arc<Mutex<Self>>, asking: Vec<String>) {
        shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .progress
            .asking = asking;
    }
}

fn to_editor(shared: &Arc<Mutex<Shared>>, block: Uuid, editor: EditorId, bytes: Vec<u8>) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    if editor == HOST_EDITOR {
        match ToEditor::decode(&bytes) {
            Some(ToEditor::Presence { peers, .. }) => {
                held.presence_revision += 1;
                held.progressed += 1;
                let revision = held.presence_revision;
                held.presence.insert(block, (revision, peers));
                held.touch(block);
            }
            Some(ToEditor::PeerMessages(messages)) => {
                for message in messages {
                    held.peer_message_count += 1;
                    let sequence = held.peer_message_count;
                    let queue = held.peer_messages.entry(block).or_default();
                    queue.push_back((sequence, message));
                    if queue.len() > super::worker::PEER_MESSAGE_LIMIT {
                        queue.pop_front();
                    }
                }
                held.touch(block);
            }
            _ => {}
        }
        return;
    }
    let number = held.frames_queued;
    held.frames_queued += 1;
    held.editor_frames
        .entry(editor)
        .or_default()
        .push(crate::seen::Frame {
            number,
            block,
            bytes: Arc::new(bytes),
        });
    drop(held);
    crate::changes::wake();
}

pub fn snapshot_frame(content_type: Uuid, bytes: Vec<u8>) -> Vec<u8> {
    ToEditor::Snapshot(be_sdk_type_guest::editor::Snapshot {
        content_type,
        bytes,
        session: Vec::new(),
        unsettled: Vec::new(),
        applied: 0,
        reloads: 0,
    })
    .encode()
}
