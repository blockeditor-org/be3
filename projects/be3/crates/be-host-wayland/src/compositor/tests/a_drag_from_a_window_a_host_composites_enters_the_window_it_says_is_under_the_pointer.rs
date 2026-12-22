use super::*;
use crate::selection::client;

#[test]
fn a_drag_from_a_window_a_host_composites_enters_the_window_it_says_is_under_the_pointer() {
    // A host that composites its windows itself (a root) hands the window a press holds what its
    // router delivered, saying which other window the pointer is over, in that window's pixels:
    // a drag the program began enters that window and drops there.
    let mut store = None;
    let mut harness = Harness::showing(None, |windows| {
        store = Some(windows);
        view! {
            <Frame />
        }
    });
    let windows = store.expect("the document was built");
    let _keyboard = harness.client.keyboard();
    let _pointer = harness.client.pointer();
    let device = harness.client.data_device();
    let (from, first) = harness.open();
    let (onto, second) = harness.open();
    let size = Vec2::new(300.0, 200.0);
    windows.place(
        first,
        Some(Placed::upright(Rect::from_min_size(pos2(10.0, 10.0), size))),
    );
    windows.place(
        second,
        Some(Placed::upright(Rect::from_min_size(
            pos2(400.0, 10.0),
            size,
        ))),
    );
    harness.settle();

    let mut catch = beui::Catch::default();
    let mut deliver = |inputs: Vec<beui::Input>, over: Option<WindowId>, harness: &mut Harness| {
        let now = harness.context().clock().now();
        let caught = catch.caught(
            inputs.into_iter().map(|input| (input, now)),
            beui::WindowId::MAIN,
            size,
        );
        windows.deliver(first, caught, over);
        harness.settle();
    };
    deliver(
        vec![
            beui::Input::PointerMoved(pos2(50.0, 50.0)),
            beui::Input::PointerButton {
                pos: pos2(50.0, 50.0),
                button: PointerButton::Primary,
                pressed: true,
            },
        ],
        None,
        &mut harness,
    );
    let serial = harness
        .client
        .received
        .serial
        .expect("the press carried a serial");
    harness.client.start_drag(&device, &from.surface, serial);
    harness.settle();

    deliver(
        vec![beui::Input::PointerMoved(pos2(60.0, 50.0))],
        None,
        &mut harness,
    );
    assert_eq!(
        client::drop_target().as_ref(),
        Some(&from.surface),
        "over no other window, the drag stays over the one it began in"
    );
    deliver(
        vec![beui::Input::PointerMoved(pos2(100.0, 80.0))],
        Some(second),
        &mut harness,
    );
    assert_eq!(
        client::drop_target().as_ref(),
        Some(&onto.surface),
        "the drag enters the window the host says the pointer is over"
    );
    deliver(
        vec![beui::Input::PointerButton {
            pos: pos2(100.0, 80.0),
            button: PointerButton::Primary,
            pressed: false,
        }],
        Some(second),
        &mut harness,
    );
    assert_eq!(
        client::dropped_on().as_ref(),
        Some(&onto.surface),
        "and drops there"
    );
}
