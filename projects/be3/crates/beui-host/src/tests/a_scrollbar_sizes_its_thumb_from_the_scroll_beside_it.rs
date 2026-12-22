use super::*;
use crate::primitives::Frame;
use crate::primitives::List;
use crate::primitives::Offset;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;

const ROWS: usize = 100;
const ROW_HEIGHT: f32 = 20.0;

#[test]
fn a_scrollbar_sizes_its_thumb_from_the_scroll_beside_it() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <Scroll @node_ref=&scroll>
                        <VirtualList
                            value={indices(ROWS)}
                            item_size=ROW_HEIGHT
                        >|index: ReadSignal<usize>|
                            <Frame height=ROW_HEIGHT>
                                <Text color=Color32::WHITE>
                                    {create_memo(move || format!("Row {}", index.get()))}
                                </Text>
                            </Frame>
                        </VirtualList>
                    </Scroll>
                </ListItem>
            </List>
        }
    });

    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.scroll_at(
        harness.rect(scroll.get()).center(),
        vec2(0.0, -40.0),
        Modifiers::NONE,
    );
    let output = harness.frame(Vec::new());

    let content = ROWS as f32 * ROW_HEIGHT;
    let viewport = VIEWPORT.y;
    let track = track_within(&harness, scrollbar_of(&harness, scroll.get()));
    let painted = painted_thumb(&output, track).height();
    let track = track.height();
    let wanted = track * (viewport / content);
    assert!(
        painted < track / 2.0,
        "the thumb filled the track: {painted} of {track}"
    );
    assert_eq!(painted, painted.round(), "the thumb missed the pixel grid");
    assert!(
        (painted - wanted).abs() <= 1.0,
        "thumb {painted} wanted {wanted}"
    );
}
