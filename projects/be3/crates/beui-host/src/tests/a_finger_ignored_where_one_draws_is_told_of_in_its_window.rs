use super::*;
use crate::FingerClaim;
use crate::primitives::*;
use crate::reactive::*;
use crate::{CanvasTouch, PreferenceLayer, PreferenceSource};

#[test]
fn a_finger_ignored_where_one_draws_is_told_of_in_its_window() {
    let _root = crate::reactive::RootScope::new();
    let refused = create_signal(0);
    let surface = NodeRef::new();
    let document = build_node(move || {
        on_finger_refused(move || refused.update(|refused| *refused += 1));
        view! {
            <List spacing=0.0>
                <Interactive @node_ref=&surface takes={FingerClaim::drawing()}>
                    <Frame width=300.0 height=300.0 />
                </Interactive>
                <Frame width=300.0 height=60.0 />
            </List>
        }
    });
    let surface = surface.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let rect = harness.rect(surface);
    let (center, beside) = (rect.center(), rect.left_bottom() + vec2(30.0, 30.0));
    let tap = |harness: &mut Harness, at| {
        harness.touch(TouchPhase::Start, at);
        harness.touch(TouchPhase::Move, at + vec2(20.0, 0.0));
        harness.touch(TouchPhase::End, at + vec2(20.0, 0.0));
    };
    tap(&mut harness, center);
    assert_eq!(refused.get_untracked(), 0, "a finger draws by default");

    harness.context().preferences().set_layer(
        PreferenceSource::Program,
        PreferenceLayer {
            canvas_touch: Some(CanvasTouch::Off),
            ..PreferenceLayer::EMPTY
        },
    );
    harness.frame(Vec::new());
    tap(&mut harness, center);
    assert_eq!(refused.get_untracked(), 1, "once for each finger");
    tap(&mut harness, beside);
    assert_eq!(refused.get_untracked(), 1, "one beside it is not ignored");
}
