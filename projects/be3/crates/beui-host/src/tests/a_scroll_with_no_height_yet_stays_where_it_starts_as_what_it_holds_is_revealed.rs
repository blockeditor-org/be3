use super::*;
use crate::primitives::Frame;
use crate::primitives::List;
use crate::reactive::*;
use crate::styled::*;

/// As a sheet is while it is first laid out, that starts at the height of the one before it.
#[test]
fn a_scroll_with_no_height_yet_stays_where_it_starts_as_what_it_holds_is_revealed() {
    let _root = crate::reactive::RootScope::new();
    let (field, scroll) = (NodeRef::new(), NodeRef::new());
    let height = create_signal(0.0_f32);
    let reveals = create_signal(false);
    let document = build_node(move || {
        create_effect(move || {
            if reveals.get() {
                field.get().reveal();
            }
        });
        view! {
            <List spacing=0.0>
                <Frame height={move || beui::Extent::px(height.get())}>
                    <Scroll @node_ref=&scroll offset=200.0>
                        <List spacing=0.0>
                            <Frame height=210.0 />
                            <Button @node_ref=&field label="Field" />
                            <Frame height=900.0 />
                        </List>
                    </Scroll>
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    reveals.set(true);
    harness.settle();
    height.set(300.0);
    harness.settle();
    let at = harness.document().scroll_offset(scroll.get());
    assert_eq!(at, 200.0, "the field shows from where it starts");
}
