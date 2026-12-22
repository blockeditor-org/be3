use super::*;
use crate::primitives::*;
use crate::reactive::*;

const CONTENT_HEIGHT: f32 = 2000.0;

#[test]
fn an_unstyled_scroll_keeps_the_whole_width_for_its_content() {
    let _root = crate::reactive::RootScope::new();
    let (scroll, content) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <PlainScroll @node_ref=&scroll>
                        <Frame @node_ref=&content height=CONTENT_HEIGHT />
                    </PlainScroll>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());

    assert_eq!(
        harness.rect(content.get()).width(),
        harness.rect(scroll.get()).width()
    );
}
