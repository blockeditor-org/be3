use super::*;
use crate::reactive::*;
use crate::styled::{List, Scroll, SelectableText, Space, Text};

const ROWS: usize = 300;

#[test]
fn select_all_around_a_scroll_copies_the_texts_far_out_of_its_view() {
    let _root = crate::reactive::RootScope::new();
    let last = NodeRef::new();
    let document = build_node(move || {
        view! {
            <SelectableText child_grow=1.0>
                <Scroll>
                    <List spacing=Space::Xs>
                        <ForEach value={indices(ROWS)}>|index: usize|
                            <List direction=Direction::Horizontal spacing=Space::Md>
                                <Text
                                    @node_ref={&if index + 1 == ROWS { last } else { NodeRef::new() }}
                                >
                                    {format!("#{index}")}
                                </Text>
                                <Text>"ready"</Text>
                            </List>
                        </ForEach>
                    </List>
                </Scroll>
            </SelectableText>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    harness.key(Key::Tab, Modifiers::NONE);
    harness.frame(pressed_with(Key::A, Modifiers::CTRL));
    harness.frame(Vec::new());
    assert_eq!(harness.document().node_rect(last.get()), None);
    let copied = harness
        .frame(pressed_with(Key::C, Modifiers::CTRL))
        .copied_text();

    let lines: Vec<String> = (0..ROWS).map(|index| format!("#{index} ready")).collect();
    assert_eq!(copied, Some(lines.join("\n")));
}
