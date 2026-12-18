use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::Scroll;

#[test]
fn fingers_resting_past_the_wheel_latch_timeout_still_let_go_of_a_stretch() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <Scroll @node_ref=&scroll style={plain_scroll()}>
                        <ForEach value={indices(300)}>|index: usize|
                            <LabelledButton label={format!("Row {index}")} on_click={|| {}} />
                        </ForEach>
                    </Scroll>
                </ListItem>
            </List>
        }
    });
    let scroll = scroll.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let center = harness.rect(scroll).center();
    harness.frame(vec![Input::PointerMoved(center)]);

    harness.frame(vec![Input::ScrollStarted]);
    for _ in 0..3 {
        harness.frame(vec![Input::Scroll(ScrollDelta::Pixels(vec2(0.0, 15.0)))]);
    }
    assert!(
        harness.document().scroll_overscroll(scroll) < -1.0,
        "the fingers stretch it past its start"
    );
    harness.advance(WHEEL_LATCH_TIMEOUT * 2);
    for _ in 0..60 {
        harness.frame(Vec::new());
    }
    harness.frame(vec![Input::ScrollEnded]);
    for _ in 0..240 {
        harness.frame(Vec::new());
    }
    assert_eq!(
        harness.document().scroll_overscroll(scroll),
        0.0,
        "lifted, however long they rested, the fingers let it spring back"
    );
}
