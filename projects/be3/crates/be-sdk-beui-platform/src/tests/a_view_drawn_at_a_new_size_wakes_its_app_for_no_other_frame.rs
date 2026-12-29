use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use be_sdk::editor_session::EditorSession;
use be_sdk::toolkit::Toolkit;

use super::*;

#[test]
fn a_view_drawn_at_a_new_size_wakes_its_app_for_no_other_frame() {
    let _root = RootScope::new();
    let host = Host::default();
    let woken = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&woken);
    Toolkit::of(*open(&host, Default::default()))
        .waker()
        .install(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        });
    let module = Module::default();
    host.join_module(&module);
    // Its session has the app's wakes reach it.
    let _session = EditorSession::new(
        INSTANCE,
        host,
        Box::new(|_| Box::new(())),
        Box::new(|_| unreachable!("the test draws its view itself")),
    );
    let mut surface = launch(
        &module,
        beui_host::native::context(),
        Box::new(Windowed::new(|_| {
            let viewport = use_viewport_size();
            create_effect(move || {
                viewport.get();
            });
            view! {
                <styled::Frame />
            }
        })),
    )
    .expect("an app's program starts");
    one(&mut surface, &whole(40.0, 30.0));
    one(&mut surface, &whole(40.0, 30.0));
    let before = woken.load(Ordering::SeqCst);
    one(&mut surface, &whole(60.0, 30.0));
    assert_eq!(woken.load(Ordering::SeqCst), before, "the frame drew it");
}
