use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::*;

/// A focused item out of sight is laid out after those in sight, and so read after them: back in
/// sight it is read in its own place again, though the canvas holds what it held.
#[test]
fn a_focused_item_panned_back_into_view_is_read_where_it_stands() {
    let _root = crate::reactive::RootScope::new();
    let view = create_signal(Some(CanvasView::new(Pos2::ZERO, 1.0)));
    let input = NodeRef::new();
    let document = build_node(move || {
        view! {
            <Canvas view={view}>
                <CanvasItem x=10.0 y=10.0 width=120.0 height=30.0>
                    <TextInput @node_ref={&input} value="field" />
                </CanvasItem>
                <CanvasItem x=10.0 y=60.0 width=120.0 height=900.0>
                    <Text>"tall"</Text>
                </CanvasItem>
            </Canvas>
        }
    });
    let mut harness = Harness::new(document);
    let mut dump = beui_core::program::accessibility_dump::AccessibilityDump::new();
    let mut read = |harness: &mut Harness| {
        let output = harness.frame(Vec::new());
        dump.update(output.accessibility_tree("Test", VIEWPORT));
        let tree = dump.rendered().text().to_owned();
        let at = |text: &str| {
            tree.find(text)
                .unwrap_or_else(|| panic!("{text} in {tree}"))
        };
        at("field") < at("tall")
    };
    harness.frame(Vec::new());
    harness.click(harness.center(input.get()));
    assert!(read(&mut harness), "the field is the first of the two");

    view.set(Some(CanvasView::new(pos2(0.0, 300.0), 1.0)));
    let first_out_of_sight = read(&mut harness);
    view.set(Some(CanvasView::new(Pos2::ZERO, 1.0)));
    assert!(read(&mut harness), "it is again, back in sight");
    assert!(!first_out_of_sight, "out of sight it is laid out last");
}
