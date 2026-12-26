use super::*;
use crate::WindowId;
use crate::primitives::{Frame, List};
use crate::reactive::*;
use crate::unstyled::Overlay;

/// An open overlay placed to fill a window fitted to what it holds (`Placement::Fill`) fills it
/// again once what the window holds grows it: as the card a picker frames under the child it
/// creates in, once the child grows the picker's view.
#[test]
fn an_overlay_filling_a_fitted_window_follows_it_as_it_grows() {
    let _root = crate::reactive::RootScope::new();
    let window = WindowId::next();
    let tall = create_signal(108.0_f32);
    let card = NodeRef::new();
    let document = build_node(move || {
        view! {
            <Window
                id={window}
                size={vec2(500.0, 500.0)}
                fit={Some(vec2(800.0, 600.0))}
            >|_: WindowHandle|
                <List spacing=0.0>
                    <Overlay
                        anchor={OverlayAnchor::Point(Pos2::ZERO)}
                        placement=Placement::Fill
                        policy=LayerPolicy::BlocksAll
                        open=true
                    >
                        <Frame fill=Color32::WHITE @node_ref={&card} />
                    </Overlay>
                    <Dynamic value={tall}>|tall: f32|
                        <Frame width=520.0 height=tall />
                    </Dynamic>
                </List>
            </Window>
        }
    });
    let mut harness = Harness::hosting_windows(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(harness.rect(card.get()).size(), vec2(520.0, 108.0));

    tall.set(155.0);
    harness.frame(Vec::new());
    assert_eq!(
        harness.rect(card.get()).size(),
        vec2(520.0, 155.0),
        "the card fills the window it grew to"
    );
}
