use super::*;
use crate::primitives::*;
use crate::reactive::*;

const ROW: f32 = 20.0;

/// A list that is empty, or fits, makes no rows ahead and asks for no frame to; grown past its view
/// it makes them as one that was long from the start does.
#[test]
fn a_list_makes_rows_ready_once_it_is_longer_than_its_view() {
    let _root = crate::reactive::RootScope::new();
    let built = StoredCell::new(0usize);
    let keys = create_signal(Vec::<usize>::new());
    let document = build_node(move || {
        view! {
            <PlainScroll>
                <VirtualList value={keys} item_size=ROW>|_: ReadSignal<usize>| {
                    built.set(built.get() + 1);
                    view! {
                        <Frame height=ROW />
                    }
                }</VirtualList>
            </PlainScroll>
        }
    });
    let mut harness = Harness::sized(document, vec2(200.0, 200.0));
    harness.settle();
    for (rows, expected) in [(0, 0), (5, 5), (11, 11)] {
        with_installed(harness.document_mut(), || keys.set(indices(rows)));
        harness.frame(Vec::new());
        let output = harness.frame(Vec::new());
        assert!(
            !output.repaint && output.repaint_after > Duration::ZERO,
            "{rows} rows ask for no frame more"
        );
        assert!(built.get() <= expected, "{} of {rows} rows", built.get());
    }
    with_installed(harness.document_mut(), || keys.set(indices(500)));
    harness.frame(Vec::new());
    let shown = built.get();
    harness.settle();
    assert_eq!(built.get(), shown + 3);
}
