use std::time::Duration;

use super::*;
use crate::native::FrameThreads;
use crate::native::testing::{Showing, Stepped};
use be_lib_window_system::app::Lifecycle;
use be_lib_window_system::window::WindowSize;

/// The process' first thread, which runs no test, stands for one of the program's own.
#[test]
fn a_platform_hears_which_threads_a_frame_works_on() {
    let _root = RootScope::new();
    let window = WindowSize {
        size: VIEWPORT,
        scale: 1.0,
    };
    let document = build_node(|| {
        view! {
            <List spacing=0.0 />
        }
    });
    let mut program = Stepped::new(context(), Showing(document), window, None);
    let first = i32::try_from(std::process::id()).expect("a thread's id");
    let longest = Duration::from_secs(1_000);
    let refresh = Duration::from_millis(8);
    (program.context().pacing()).set_refresh_interval(Some(refresh));
    program.context().pacing().waits_for(first, longest);
    // Only the frames of a running clock are timed, and told of once presented.
    program.clock_moved_by_drive_alone(false);
    program.drive(&["--no-settle", "clock", "run"]);
    program.frame(Vec::new());
    program.runner().present();
    program.frame(Vec::new());
    let told = (program.simulation().and_then(|window| window.worked.take())).expect("it is told");
    assert_eq!(told.0.len(), 2, "the window's own and the program's");
    assert_eq!(told.0[1], first);
    assert_eq!(told.1, longest, "the frame waited for its step");
    let threads = FrameThreads {
        threads: told.0,
        told: false,
    };
    assert_eq!(program.context().pacing().frame_threads(), threads);

    // No thread of a program nobody sees is waited on.
    (program.runner()).lifecycle(Lifecycle::Background { may_end: false });
    assert_eq!(
        program.context().pacing().frame_threads(),
        FrameThreads::default()
    );
}
