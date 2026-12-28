use super::*;

/// The frame after one that animates waits for the display, and what wakes the app meanwhile does
/// not wait with it.
#[test]
fn an_app_woken_while_its_next_frame_waits_goes_on_before_it() {
    let called = Rc::new(RefCell::new(Vec::new()));
    let calls = called.clone();
    let size = WindowSize {
        size: Vec2::new(800.0, 600.0),
        scale: 1.0,
    };
    runs(size, Vec::new(), move |_, call| match call {
        Call::Resumed(_) => None,
        Call::Woken => {
            calls.borrow_mut().push("woken");
            None
        }
        Call::Frame(platform) => {
            calls.borrow_mut().push("frame");
            platform.waker().expect("it can be woken").wake();
            (calls.borrow().len() < 3).then_some(Frame {
                repaint: true,
                animating: true,
                ..STILL
            })
        }
    });
    assert_eq!(*called.borrow(), ["frame", "woken", "frame"]);
}
