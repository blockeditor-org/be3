use super::*;
use be_sdk::testing::{Host, open};

#[test]
fn a_waker_notifies_only_in_the_frame_after_it_woke() {
    let editor = open(&Host::default(), Uuid::new_v4());
    install();
    let _root = RootScope::new();
    let woken = create_trigger();
    let (waker, _woken) = editor.on_wake(move || woken.notify());
    let runs = Rc::new(Cell::new(0));
    create_effect({
        let runs = Rc::clone(&runs);
        move || {
            woken.track();
            runs.set(runs.get() + 1);
        }
    });
    Surface::of(*editor).begin_frame();
    flush();
    assert_eq!(runs.get(), 1, "a frame it did not wake leaves it alone");

    waker.wake();
    waker.wake();
    Surface::of(*editor).begin_frame();
    flush();
    assert_eq!(runs.get(), 2, "wakes before one frame notify once");

    Surface::of(*editor).begin_frame();
    flush();
    assert_eq!(runs.get(), 2, "and that frame alone");
}
