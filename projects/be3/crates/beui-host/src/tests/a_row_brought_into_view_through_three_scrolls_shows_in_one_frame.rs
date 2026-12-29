use super::*;
use crate::reactive::*;
use crate::styled::Scroll;

/// Each scroll waits for the one inside it, one layout for each, so they settle within the frame.
#[test]
fn a_row_brought_into_view_through_three_scrolls_shows_in_one_frame() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(|| {
        view! {
            <Scroll @test_id="outer">
                <List spacing=0.0>
                    <Frame height=900.0 />
                    <Frame height=400.0>
                        <Scroll>
                            <List spacing=0.0>
                                <Frame height=700.0 />
                                <Frame height=200.0>
                                    <Scroll>
                                        <List spacing=0.0>
                                            <Frame height=500.0 />
                                            <Frame @test_id="row" height=50.0 />
                                            <Frame height=500.0 />
                                        </List>
                                    </Scroll>
                                </Frame>
                                <Frame height=700.0 />
                            </List>
                        </Scroll>
                    </Frame>
                    <Frame height=900.0 />
                </List>
            </Scroll>
        }
    });
    let mut harness = Harness::sized(document, PHONE_VIEWPORT);
    harness.settle();
    let row = harness.find("row");
    with_installed(harness.document_mut(), || row.reveal());
    harness.frame(Vec::new());
    let shown = harness.rect(harness.find("outer"));
    let at = harness.rect(row);
    assert!(shown.contains_rect(at), "the row is at {at:?} in {shown:?}");
}
