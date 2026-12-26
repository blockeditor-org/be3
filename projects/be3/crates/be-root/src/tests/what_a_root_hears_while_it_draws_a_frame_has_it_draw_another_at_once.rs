use be_wasm_root_host::Polled;

use super::*;

/// Most of what a root hears it reads only as a frame begins, and its host sleeps through what
/// wakes it while it draws one. Its first frame waits for its host's fonts, by when it has heard
/// that memory is short, which it hears from before that frame.
#[test]
fn what_a_root_hears_while_it_draws_a_frame_has_it_draw_another_at_once() {
    let first = |short: bool| {
        let mut root = embedding();
        root.prepare().expect("the root starts");
        root.begin_frame(request(1), Instant::now() + PATIENT)
            .expect("the root runs");
        if short {
            root.set_memory_pressure(true);
        }
        loop {
            if let Polled::Drawn(done) = root.poll_frame() {
                return done.expect("the root draws").next;
            }
        }
    };
    assert_ne!(first(false), Some(0), "a frame that heard nothing");
    assert_eq!(first(true), Some(0), "a frame that heard memory is short");
}
