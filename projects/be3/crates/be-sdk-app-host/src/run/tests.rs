use be_sdk_api::{
    AppIdentity, EditorInstanceId, ScreenId, SurfaceSupport,
    accesskit::{NodeId, TreeId},
};

use super::*;

mod an_editor_closed_before_the_app_was_told_of_it_is_never_sent;
mod surroundings_changed_since_the_hello_are_told_once;
mod what_comes_with_a_frame_asks_for_one_however_it_is_sent;
mod what_is_sent_asks_for_a_frame_and_waits_for_the_session;
mod what_is_sent_is_taken_in_once_a_frame_asked_for_after_it_is_drawn;

fn running() -> Run<()> {
    let mut run = Run::new(Session::new("Test", None));
    connect(&mut run);
    run
}

/// Starts the run's session and connects the app.
fn connect(run: &mut Run<()>) {
    run.session.start(0);
    run.connect(
        &Hello {
            app: AppIdentity {
                id: "demo".into(),
                name: "Demo".into(),
                version: "1".into(),
            },
            surface: SurfaceSupport::None,
        },
        Surroundings::default(),
    );
}
