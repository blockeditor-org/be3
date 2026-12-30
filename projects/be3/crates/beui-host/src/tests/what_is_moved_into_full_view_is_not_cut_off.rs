use super::*;
use crate::primitives::{Frame, List};
use crate::reactive::*;

/// Laid out past the window's foot and moved up into it, as the surface of a sheet pulled past its
/// end is: what is moved less than that is cut off still.
#[test]
fn what_is_moved_into_full_view_is_not_cut_off() {
    let _root = RootScope::new();
    let up = create_signal(60.0_f32);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <Frame height=80.0 />
                <Frame height=20.0 translate={move || vec2(0.0, -up.get())}>
                    <List spacing=0.0>
                        <Frame height=70.0 fill=Color32::WHITE />
                    </List>
                </Frame>
            </List>
        }
    });
    let mut harness = Harness::sized(document, vec2(200.0, 100.0));
    harness.frame(Vec::new());
    assert_eq!(harness.document().overflows().len(), 0);
    up.set(40.0);
    harness.frame(Vec::new());
    assert_eq!(harness.document().overflows().len(), 1);
}
