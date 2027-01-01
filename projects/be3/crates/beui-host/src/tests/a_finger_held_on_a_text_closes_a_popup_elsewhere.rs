use super::*;
use beui::layer::OverlayAnchor;

#[test]
fn a_finger_held_on_a_text_closes_a_popup_elsewhere() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(true);
    let mut text = TouchedText::placed("Hello there", move |state, area| {
        view! {
            <List spacing=0.0>
                <Frame height=150.0>
                    <styled::TextArea @node_ref=&area state={state} />
                </Frame>
                <beui::unstyled::Overlay
                    anchor=OverlayAnchor::Point(pos2(300.0, 200.0))
                    placement=beui::layer::Placement::At
                    policy=LayerPolicy::Pass
                    open={open}
                    on_dismiss={move |_: Dismiss| open.set(false)}
                    content={|| view! {
                        <Frame width=40.0 height=40.0 />
                    }}
                />
            </List>
        }
    });
    let word = text.at(0, 8.0);
    text.hold(word);
    assert!(!open.get_untracked());
    assert_eq!(text.state.selection_ranges(), [0..5]);
}
