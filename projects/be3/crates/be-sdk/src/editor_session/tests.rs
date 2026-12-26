use super::*;

mod a_drop_an_editor_does_not_answer_in_its_frame_it_did_not_take;
mod an_editor_of_no_framework_lays_out_its_dock_and_hears_what_the_user_changed;
mod an_editor_says_how_it_is_once_opened_then_only_what_changed;

struct Plain;

impl Instance for Plain {
    fn connect(&mut self, _block_id: Uuid) {}
}

/// A commit nothing is in yet.
fn commit() -> be_sdk_api::LayoutCommit {
    be_sdk_api::LayoutCommit {
        serial: 0,
        sizes: Vec::new(),
        reports: Vec::new(),
        windows: Vec::new(),
        children: Vec::new(),
        window_requests: Vec::new(),
        docks: Vec::new(),
        editors: Vec::new(),
        views: Vec::new(),
    }
}
