use be_sdk_api::{AppIdentity, Hello, SurfaceSupport, ViewId};
use be_sdk_app_host::session::Session;

use super::*;

/// The updates of a view's dock an app is told, while a splitter is dragged a step a frame.
fn told(updates: &mut DockUpdates, run: &mut Run<()>) -> usize {
    let told = updates.take(run, true);
    let count = told
        .iter()
        .map(|call| match call {
            AppCall::Surface(_, SurfaceEvent::Docks(updates)) => updates.len(),
            _ => 0,
        })
        .sum();
    if count > 0 {
        run.send_for_frame(told);
        updates.sent = run.last_sent();
    }
    count
}

/// An app that has yet to draw what it was told of a dock hears nothing more of it until it did,
/// and then where the dock is by then, not each step it took: however long the drag, no more than
/// one update waits. An editor that closed meanwhile is told nothing.
#[test]
fn an_app_slow_to_draw_is_told_only_the_latest_of_a_dock() {
    let hello = Hello {
        app: AppIdentity {
            id: "demo".into(),
            name: "Demo".into(),
            version: "1".into(),
        },
        surface: SurfaceSupport::None,
    };
    let mut run = Run::<()>::new(Session::new("Test", None), Preferences::default());
    run.session.start(0);
    run.session.connect(&hello, run.preferences());
    let mut updates = DockUpdates::default();
    let step = |updates: &mut DockUpdates, editor| {
        let released = be_sdk_api::DockHostedView {
            view: ViewId::MAIN,
            hosted: None,
        };
        updates.queue(EditorInstanceId(editor), DockUpdate::Hosted(released));
    };
    step(&mut updates, 1);
    assert_eq!(told(&mut updates, &mut run), 1, "the first at once");
    asked(&mut run.pacing);
    for _ in 0..100 {
        step(&mut updates, 1);
        step(&mut updates, 2);
        assert_eq!(told(&mut updates, &mut run), 0);
    }
    run.pacing.presented(NOW, false, None, false);
    updates.forget(EditorInstanceId(2));
    assert_eq!(told(&mut updates, &mut run), 1);
    assert_eq!(told(&mut updates, &mut run), 0);
}
