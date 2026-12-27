use super::*;
use crate::MainPointer;
use crate::reactive::*;
use crate::styled::List;
use crate::styled::*;

/// The controls and rows of an app, by what the device's main pointer is.
#[test]
fn a_finger_has_48_points_to_tap_and_a_mouse_less() {
    let _root = crate::reactive::RootScope::new();
    let shown: [NodeRef; 6] = std::array::from_fn(|_| NodeRef::new());
    let [button, icon, menu, field, number, choice] = shown.clone();
    let document = build_node(move || {
        view! {
            <List spacing=Space::Md>
                <Button @node_ref=&button label="Save" />
                <Button @node_ref=&icon label="More" glyph={crate::icons::ICON_X} icon_only=true />
                <Button
                    @node_ref=&menu
                    label="New"
                    on_click={|| {}}
                    menu={view! {
                        <MenuItem label="Other" />
                    }}
                />
                <TextInput @node_ref=&field label="Name" value={create_signal(String::new())} />
                <NumberInput @node_ref=&number label="Count" value={create_signal(1.0)} />
                <SegmentedControl
                    @node_ref=&choice
                    label="Layout"
                    options={view! {
                        <ChoiceItem value=0usize label="One" />
                        <ChoiceItem value=1usize label="Two" />
                    }}
                    selected={create_signal(0usize)}
                />
            </List>
        }
    });
    let mut harness = Harness::new(document);
    let mut heights = |to: MainPointer| {
        harness.main_pointer(to);
        harness.settle();
        shown
            .each_ref()
            .map(|node| harness.rect(node.get()).height())
    };
    let finger = heights(MainPointer::Coarse);
    assert!(finger.iter().all(|height| *height >= 48.0), "{finger:?}");
    let mouse = heights(MainPointer::Fine);
    assert!(mouse.iter().all(|height| *height <= 40.0), "{mouse:?}");
}
