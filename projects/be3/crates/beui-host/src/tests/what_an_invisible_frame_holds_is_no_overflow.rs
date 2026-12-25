use super::*;
use crate::primitives::Frame;
use crate::styled::Text;

#[test]
fn what_an_invisible_frame_holds_is_no_overflow() {
    let _root = crate::reactive::RootScope::new();
    let overflows = |opacity: f32| {
        let document = build_node(move || {
            view! {
                <Frame height=0.0 opacity={opacity}>
                    <Text>"taller than its frame"</Text>
                </Frame>
            }
        });
        let mut harness = Harness::sized(document, Vec2::new(200.0, 100.0));
        harness.frame(Vec::new());
        harness.document().overflows().len()
    };
    assert_eq!(overflows(1.0), 1);
    assert_eq!(overflows(0.0), 0);
}
