use super::*;
use crate::primitives::*;
use crate::reactive::*;

const ROW: f32 = 20.0;

/// The rows made ahead of a list's first scroll are made one in a frame that shows nothing new, in
/// a few frames and no more, and none while a person or an animation keeps the frames busy.
#[test]
fn a_list_makes_a_few_rows_ready_once_nothing_goes_on() {
    let _root = crate::reactive::RootScope::new();
    let built = StoredCell::new(0usize);
    let scroll = NodeRef::new();
    let moving = StoredCell::new(true);
    let document = build_node(move || {
        let animation = create_animation(move |_| moving.get(), || {});
        animation.start();
        view! {
            <PlainScroll @node_ref=&scroll>
                <VirtualList value={indices(500)} item_size=ROW>|index: ReadSignal<usize>| {
                    built.set(built.get() + 1);
                    view! {
                        <Frame height=ROW>
                            <Text>{create_memo(move || index.get().to_string())}</Text>
                        </Frame>
                    }
                }</VirtualList>
            </PlainScroll>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let shown = built.get();
    let frames = |harness: &mut Harness, count: usize| {
        for _ in 0..count {
            harness.advance(Duration::from_millis(16));
            harness.frame(Vec::new());
        }
    };
    frames(&mut harness, 5);
    assert_eq!(built.get(), shown, "none while something moves");

    harness.down(pos2(100.0, 100.0), PointerButton::Primary);
    moving.set(false);
    frames(&mut harness, 5);
    assert_eq!(built.get(), shown, "none while something is pressed");

    harness.up(pos2(100.0, 100.0), PointerButton::Primary);
    let mut asked = 0;
    loop {
        let before = built.get();
        let output = harness.frame(Vec::new());
        assert!(built.get() - before <= 1, "one in a frame");
        if !output.repaint && output.repaint_after > Duration::ZERO {
            break;
        }
        assert!(output.main().damage().is_none(), "nothing is drawn anew");
        asked += 1;
        assert!(asked <= 4, "it comes to rest");
    }
    assert_eq!(built.get(), shown + 3);

    // The rows that come are those made ready and then those that left.
    for step in 1..200 {
        harness
            .document_mut()
            .set_scroll_offset(scroll.get(), step as f32 * ROW);
        harness.frame(Vec::new());
    }
    harness.settle();
    assert_eq!(built.get(), shown + 3, "none is built in a scroll");
}
