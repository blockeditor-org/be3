use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_modal_sheet_opened_after_the_window_turned_lays_out_for_it_from_its_first_frame() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(false);
    let content = NodeRef::new();
    let document = build_node(move || {
        let room = SheetRoom::new();
        view! {
            <ModalSheet open={open} rest=1.0 stops={vec![1.0]} room={room}>||
                <Frame @node_ref=&content height={move || Extent::px(room.at(1.0))} />
            </ModalSheet>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 800.0));
    harness.frame(Vec::new());
    for size in [Vec2::new(400.0, 800.0), Vec2::new(800.0, 400.0)] {
        harness.resize(size);
        harness.frame(Vec::new());
        with_installed(harness.document_mut(), |_| open.set(true));
        harness.frame(Vec::new());
        let first = harness.rect(content.get()).height();
        harness.settle();
        let settled = harness.rect(content.get()).height();
        assert_eq!(first, settled, "at {size:?}");
        assert!(settled < size.y && settled > size.y - 60.0);
        with_installed(harness.document_mut(), |_| open.set(false));
        harness.settle();
    }
}
