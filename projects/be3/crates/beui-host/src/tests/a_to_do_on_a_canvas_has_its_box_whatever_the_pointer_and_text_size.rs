use super::*;
use crate::reactive::*;
use crate::styled::*;
use crate::styled::{Frame, List};
use crate::{Align2, MainPointer, PreferenceLayer, PreferenceSource, TextScale};

/// A checkbox beside text of a size of its own, as in a canvas's to-dos, is 18 points beside text of
/// 14 and as many times larger as that is, for everyone; one in an app has 48 to tap.
#[test]
fn a_to_do_on_a_canvas_has_its_box_whatever_the_pointer_and_text_size() {
    let _root = crate::reactive::RootScope::new();
    let (written, page) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        view! {
            <Frame align=Align2::START>
                <List align=crate::Align::Start spacing=Space::None>
                    <Checkbox
                        @node_ref=&written
                        size=TextSize::Custom(28.0)
                        checked={create_signal(false)}
                    />
                    <Checkbox @node_ref=&page checked={create_signal(false)} />
                </List>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    let mut sizes = |pointer: MainPointer, scale: f32| {
        harness.context().preferences().set_layer(
            PreferenceSource::System,
            PreferenceLayer {
                system_text: Some(TextScale::new(scale)),
                pointer: Some(pointer),
                ..PreferenceLayer::EMPTY
            },
        );
        harness.settle();
        [written.get(), page.get()].map(|node| harness.rect(node).height())
    };
    let [mouse, compact] = sizes(MainPointer::Fine, 1.0);
    assert_eq!(mouse, 36.0);
    let [finger, tapped] = sizes(MainPointer::Coarse, 1.5);
    assert_eq!(finger, mouse);
    assert!(compact < 30.0 && tapped >= 48.0, "{compact} to {tapped}");
}
