use super::*;
use crate::primitives::*;
use crate::reactive::*;

const ROW: f32 = 20.0;

/// A box of a set size is laid out apart from what it is in, also where the row it is in is handed
/// another item while a layout is laying such boxes out: what it says now is placed as it is, and
/// painted once.
#[test]
fn a_row_handed_on_lays_out_its_boxes_of_a_set_size_in_the_same_frame() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let document = build_node(move || {
        view! {
            <Frame width=300.0 height=200.0>
                <PlainScroll @node_ref=&scroll>
                    <VirtualList value={indices(400)} item_size=ROW>|item: ReadSignal<usize>| {
                        let says = create_memo(move || says(item.get()));
                        view! {
                            <List direction=Direction::Horizontal spacing=0.0>
                                <Frame width=200.0 height=ROW>
                                    <List direction=Direction::Horizontal spacing=0.0>
                                        <Text>{says}</Text>
                                    </List>
                                </Frame>
                            </List>
                        }
                    }</VirtualList>
                </PlainScroll>
            </Frame>
        }
    });
    let scroll = scroll.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    for step in 1..8 {
        let offset = step as f32 * ROW * 11.0;
        harness.document_mut().set_scroll_offset(scroll, offset);
        harness.frame(Vec::new());
        let widths = text_rects(&harness).into_iter().filter_map(|(text, rect)| {
            let width = rect?.width();
            Some((text, width))
        });
        let widths: Vec<_> = widths.collect();
        assert!(widths.len() >= 10, "{widths:?}");
        for (text, width) in widths {
            let long = text.starts_with("longer");
            assert_eq!(width > 60.0, long, "{text} is {width} wide");
        }
    }
}

fn says(item: usize) -> String {
    match item % 3 {
        0 => format!("longer by far {item}"),
        _ => item.to_string(),
    }
}
