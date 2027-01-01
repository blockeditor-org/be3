use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{Scroll, ScrollHandle, ScrollViewport, Scrollbar, ScrollbarHandle};

/// A 200-point scroll over 1000 points whose bar starts at 300: the bar reads the 700 points
/// past it as its scroll, and stays hidden while the scroll is short of it.
#[test]
fn a_scrolls_bar_shows_only_the_offsets_past_where_it_starts() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let shown = StoredCell::new(None::<ScrollbarHandle>);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem length=200.0>
                    <Scroll @node_ref=&scroll bar_from=300.0>|_: ScrollHandle|
                        <Layers>
                            <ScrollViewport>
                                <Frame height=1000.0 />
                            </ScrollViewport>
                            <Frame align={Align2::horizontal(Align::End)}>
                                <Scrollbar>|bar: ScrollbarHandle| {
                                    shown.set(Some(bar));
                                    view! {
                                        <Frame width=8.0 />
                                    }
                                }</Scrollbar>
                            </Frame>
                        </Layers>
                    </Scroll>
                </ListItem>
            </List>
        }
    });
    let scroll = scroll.get();
    let mut harness = Harness::sized(document, vec2(200.0, 200.0));
    harness.frame(Vec::new());
    let ScrollbarHandle {
        position,
        visibility,
        ..
    } = shown.get().expect("the bar is built");
    let offset_node = harness
        .document()
        .first_offset_within(scroll)
        .expect("a scroll lays its content out in an offset");
    let scroll_by = |harness: &mut Harness, offset: f32| {
        harness
            .document_mut()
            .drive_offset(offset_node, offset, beui::OffsetMove::Puts);
        harness.frame(Vec::new());
    };

    assert_eq!(
        position.get_untracked(),
        ScrollPosition {
            offset: 0.0,
            content: 700.0,
            viewport: 200.0,
            covered: (0.0, 0.0),
        },
        "the bar reads what lies past where it starts"
    );
    scroll_by(&mut harness, 250.0);
    assert_eq!(position.get_untracked().offset, 0.0);
    assert_eq!(
        visibility.get_untracked(),
        0.0,
        "moving short of where it starts shows no bar"
    );
    scroll_by(&mut harness, 400.0);
    assert_eq!(
        position.get_untracked().offset,
        100.0,
        "past it, the bar follows"
    );
    assert_eq!(visibility.get_untracked(), 1.0, "and shows");

    harness.click(pos2(196.0, 196.0));
    harness.frame(Vec::new());
    assert_eq!(
        harness.document().offset_value(offset_node),
        600.0,
        "a press on the bar past its thumb pages on from where the scroll is"
    );
}
