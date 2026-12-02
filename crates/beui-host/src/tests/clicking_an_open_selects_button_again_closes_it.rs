use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::*;
use crate::Dismiss;
use crate::unstyled::LayerPolicy;
use beui::layer::{OverlayAnchor, Placement};

#[test]
fn clicking_an_open_selects_button_again_closes_it() {
    let _root = crate::reactive::RootScope::new();
    let select = ComponentRef::<styled::SelectApi<&str>>::new();
    let document = build_node(move || {
        view! {
            <Frame>
                <beui::unstyled::Overlay
                    anchor=OverlayAnchor::Point(pos2(20.0, 20.0))
                    placement=Placement::BELOW_START
                    policy=LayerPolicy::Pass
                    contains_focus=false
                    open=true
                    on_dismiss={|_: Dismiss| {}}
                >|| {
                    let options = view! {
                        <unstyled::ChoiceOption value="Apple" label="Apple" />
                        <unstyled::ChoiceOption value="Banana" label="Banana" />
                    };
                    view! {
                        <Select api={select} options />
                    }
                }</beui::unstyled::Overlay>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let trigger = select.get().trigger();

    harness.click(harness.center(trigger));
    harness.frame(Vec::new());
    assert!(select.get().open(), "the first click opens the select");

    harness.click(harness.center(trigger));
    for _ in 0..4 {
        harness.frame(Vec::new());
    }
    assert!(
        !select.get().open(),
        "a second click on the button of a select floating over a layer closes it rather than closing and opening it again"
    );
}
