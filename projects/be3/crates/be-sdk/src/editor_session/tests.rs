use super::*;

mod a_dock_changed_outside_a_frame_is_owed_until_it_is_reported;
mod a_dock_declared_while_opening_is_sent_once_the_content_arrives;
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

fn empty_dock() -> be_sdk_api::DockDeclaration {
    be_sdk_api::DockDeclaration {
        tabs: Vec::new(),
        focus: None,
        groups: Vec::new(),
        dialogs: Vec::new(),
        bars: Vec::new(),
        closed: Vec::new(),
    }
}

/// How many messages of its docks the session's next commit holds.
fn docks_said(session: &mut EditorSession) -> usize {
    let mut commit = commit();
    session.report_states(&mut commit);
    commit.docks.len()
}
