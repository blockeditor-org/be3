use be_sdk_type_guest::editor::EditorOperation;

use super::*;

mod a_dismissal_goes_to_the_callbacks_set_or_closes_the_dialog;
mod a_preview_is_not_drawn_through_the_frames_view;
mod a_watched_value_that_changes_wakes_the_editor_to_draw_it;
mod an_answer_that_comes_as_nobody_watches_is_kept_for_who_watches_next_in_the_step;
mod an_editor_waits_for_its_content_until_it_arrives_or_is_said_not_to;
mod renaming_a_listed_block_tells_its_readers_and_not_the_listings;
mod what_the_host_says_is_told_only_to_who_reads_what_changed;

/// What a test says for the replica of the content of a block, and takes of what the editor sent it.
impl EditorHost {
    pub(crate) fn set_content_of(&self, block: Uuid, content: HostContent) {
        self.update_content(Some(block), ToEditor::Snapshot(content.snapshot()));
    }

    pub(crate) fn push_content_operations(&self, operations: Vec<EditorOperation>) {
        self.update_content(None, ToEditor::Operations(operations));
    }

    pub(crate) fn push_content_operations_of(&self, block: Uuid, operations: Vec<EditorOperation>) {
        self.update_content(Some(block), ToEditor::Operations(operations));
    }

    pub(crate) fn take_content_operations(&self) -> Vec<Vec<u8>> {
        self.take_operations_where(None)
    }

    pub(crate) fn take_content_operations_of(&self, block: Uuid) -> Vec<Vec<u8>> {
        self.take_operations_where(Some(block))
    }

    fn take_operations_where(&self, block: Option<Uuid>) -> Vec<Vec<u8>> {
        let mut held = self.content_operations.borrow_mut();
        let (taken, kept) = std::mem::take(&mut *held)
            .into_iter()
            .partition::<Vec<_>, _>(|(target, _)| *target == block);
        *held = kept;
        taken
            .into_iter()
            .filter_map(|(_, outgoing)| match outgoing {
                FromEditor::Operate { operation, .. } => Some(operation),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn take_content_resend_requests(&self) -> Vec<Option<Uuid>> {
        std::mem::take(&mut self.resend_requests.borrow_mut())
    }
}
