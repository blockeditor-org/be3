use super::*;
use crate::primitives::*;
use crate::reactive::*;

#[test]
fn a_glide_given_no_spring_arrives_at_once() {
    let _root = RootScope::new();
    let grown = create_trigger();
    let above = create_signal(0.0_f32);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Frame height={move || Extent::px(above.get())} />
                <unstyled::Glide on={grown}>
                    <Frame @test_id="row" width=50.0 height=GLIDE_ROW fill=Color32::WHITE />
                </unstyled::Glide>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();

    above.set(100.0);
    grown.notify();
    let frames = harness.frames_to_settle();
    assert!(frames <= 3, "it takes no time, but took {frames} frames");
    assert_eq!(top_of(&harness, "row"), 100.0);
}
