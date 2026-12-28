use super::*;
use crate::reactive::*;
use crate::styled::List;
use crate::styled::*;
use crate::{Align, MainPointer};

/// Fields and tools of every kind beside each other in a bar line up under a finger, which presses
/// each from the bar's very edge.
#[test]
fn everything_in_a_tool_bar_is_as_high_under_a_finger() {
    let _root = crate::reactive::RootScope::new();
    let shown: [NodeRef; 9] = std::array::from_fn(|_| NodeRef::new());
    let [
        bar,
        icon,
        button,
        primary,
        split,
        toggle,
        field,
        select,
        choice,
    ] = shown.clone();
    let (typed, picked) = (create_signal(String::new()), create_signal(0usize));
    let options = || {
        view! {
            <ChoiceItem value=0usize label="One" />
            <ChoiceItem value=1usize label="Two" />
        }
    };
    let document = build_node(move || {
        view! {
            <List spacing=Space::None align=Align::Start>
                <Toolbar @node_ref=&bar label="Tools">
                    <Button
                        @node_ref=&icon
                        label="More"
                        glyph={crate::icons::ICON_X}
                        icon_only=true
                    />
                    <Button @node_ref=&button label="Sort" />
                    <Button @node_ref=&primary role=ButtonRole::Primary label="Add" />
                    <Button
                        @node_ref=&split
                        label="New"
                        on_click={|| {}}
                        menu={view! {
                            <MenuItem label="Other" />
                        }}
                    />
                    <ToggleButton @node_ref=&toggle label="Grid" pressed={create_signal(false)} />
                    <List spacing=Space::None>
                        <TextInput @node_ref=&field label="Name" value={typed} />
                    </List>
                    <Select
                        @node_ref=&select
                        label="Shown"
                        options={options()}
                        selected={create_signal(Some(0usize))}
                    />
                    <SegmentedControl
                        @node_ref=&choice
                        label="Layout"
                        options={options()}
                        selected={picked}
                    />
                </Toolbar>
            </List>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.main_pointer(MainPointer::Coarse);
    harness.settle();
    let [bar, tools @ ..] = shown.each_ref().map(|node| harness.rect(node.get()));
    assert_eq!(tools.map(|tool| tool.height()), [40.0; 8]);
    assert_eq!(bar.height(), 48.0);
    assert_eq!(tools[0].width(), 32.0, "a finger's bar holds as many icons");
    let [.., field, _, choice] = tools;
    for at in [
        pos2(field.center().x, bar.top() + 1.0),
        pos2(choice.right() - 12.0, bar.bottom() - 1.0),
    ] {
        harness.touch(TouchPhase::Start, at);
        harness.touch(TouchPhase::End, at);
        if picked.get_untracked() == 0 {
            harness.type_text("a");
        }
    }
    assert_eq!(typed.get_untracked(), "a", "the field was pressed");
    assert_eq!(picked.get_untracked(), 1, "the second choice was pressed");
}
