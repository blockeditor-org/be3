use be_lib_glass_look::NAME;

use super::*;
use crate::WindowId;
use crate::reactive::*;
use beui::styled::{Dialog, DialogAnchor, Text};

/// A pane is a rounded rect, so a filled beak beside one would stand out from it.
#[test]
fn a_dialog_on_glass_has_no_beak_and_is_where_it_is_without() {
    let _root = RootScope::new();
    let control = NodeRef::new();
    let document = build_node(move || {
        view! {
            <List spacing=0.0 align=Align::Center>
                <Frame @node_ref=&control width=40.0 height=20.0 />
                <Dialog
                    open=true
                    title="A form"
                    anchor={DialogAnchor::Control(control)}
                    on_dismiss={|| ()}
                >
                    <Text @test_id="body">"What it asks"</Text>
                </Dialog>
            </List>
        }
    });
    let mut harness = Harness::sized(document, vec2(1000.0, 700.0));
    harness.settle();
    // Only a beak is drawn turned.
    let turned = |harness: &mut Harness| {
        let output = harness.frame(Vec::new());
        let turned =
            |shape: &Shape| matches!(shape, Shape::Rect { rotation, .. } if rotation.turns());
        output.main().shapes().iter().any(turned)
    };
    assert!(turned(&mut harness));
    let stood = harness.rect(harness.find("body"));

    harness
        .context()
        .windows()
        .set_hosted_effect(WindowId::MAIN, Some(NAME));
    assert!(!turned(&mut harness));
    assert_eq!(harness.rect(harness.find("body")), stood);
    let panes = harness.document().effect_panes(WindowId::MAIN);
    assert_eq!(panes.len(), 1, "the dialog is one pane: {panes:?}");
}
