use super::*;
use crate::Dismiss;
use crate::primitives::*;
use crate::reactive::*;
use beui::BackGesture;
use beui::input::BackEdge;
use beui::layer::{OverlayAnchor, Placement};

#[test]
fn a_back_gesture_closes_the_layer_it_began_on_though_one_beneath_closes_meanwhile() {
    let _root = crate::reactive::RootScope::new();
    let open = [1, 2, 3].map(|_| create_signal(true));
    let closed = create_signal(Vec::new());
    let document = build_node(move || {
        let layer = |index: usize| {
            view! {
                <beui::unstyled::Overlay
                    anchor=OverlayAnchor::Point(pos2(10.0, 10.0))
                    placement=Placement::At
                    open={open[index]}
                    on_dismiss={move |_: Dismiss| closed.update(|closed| closed.push(index))}
                >
                    <Frame width=40.0 height=30.0 />
                </beui::unstyled::Overlay>
            }
        };
        view! {
            <List spacing=0.0>
                {layer(0)}
                {layer(1)}
                {layer(2)}
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let mut back = |gesture| {
        harness.frame(vec![Input::Back(gesture)]);
        harness.frame(Vec::new());
    };

    open[2].set(false);
    let started = BackGesture::Started {
        edge: BackEdge::Left,
    };
    back(started);
    open[0].set(false);
    back(BackGesture::Progressed(0.5));
    open[2].set(true);
    back(BackGesture::Invoked);
    assert_eq!(closed.get_untracked(), [1], "the one it began on");

    back(started);
    open[2].set(false);
    back(BackGesture::Progressed(0.5));
    back(BackGesture::Invoked);
    assert_eq!(
        closed.get_untracked(),
        [1],
        "one closed meanwhile is not asked again, nor another in its place"
    );
}
