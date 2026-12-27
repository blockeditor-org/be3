use super::*;
use crate::reactive::*;
use crate::styled::List;
use crate::styled::*;

/// The controls and rows of an app, at the density its phone layout gives them and at a desktop's.
#[test]
fn a_finger_has_48_points_to_tap_on_a_phone_and_a_pointer_less() {
    let _root = crate::reactive::RootScope::new();
    let density = create_signal(Density::Comfortable);
    provide_density(create_memo(move || density.get()));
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
    let mut heights = |to: Density| {
        density.set(to);
        harness.settle();
        shown
            .each_ref()
            .map(|node| harness.rect(node.get()).height())
    };
    let phone = heights(Density::Comfortable);
    assert!(phone.iter().all(|height| *height >= 48.0), "{phone:?}");
    let desktop = heights(Density::Compact);
    assert!(desktop.iter().all(|height| *height <= 40.0), "{desktop:?}");
}
