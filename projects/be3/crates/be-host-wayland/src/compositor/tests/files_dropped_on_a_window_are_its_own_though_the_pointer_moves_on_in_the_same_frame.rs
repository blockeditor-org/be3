use super::*;
use crate::selection::client;

#[test]
fn files_dropped_on_a_window_are_its_own_though_the_pointer_moves_on_in_the_same_frame() {
    let mut harness = Harness::new();
    let _pointer = harness.client.pointer();
    let _device = harness.client.data_device();
    let (onto, first) = harness.open();
    let (_beside, second) = harness.open();
    harness.settle();
    let windows = harness.compositor().windows();
    let at = |pos| (Input::PointerMoved(pos), Instant::now());
    let file = beui::DroppedFile {
        name: "a.txt".into(),
        path: Some("/home/me/a.txt".into()),
        bytes: None,
        kept: None,
    };

    windows.deliver(first, [at(pos2(20.0, 20.0))], None);
    windows.drag_files(first, vec![FileDrag::Hovered]);
    harness.settle();
    windows.drag_files(first, vec![FileDrag::Dropped(file)]);
    windows.deliver(first, [(Input::PointerLeft, Instant::now())], None);
    windows.deliver(second, [at(pos2(20.0, 20.0))], None);
    harness.settle();
    assert_eq!(client::dropped_on().as_ref(), Some(&onto.surface));
}
