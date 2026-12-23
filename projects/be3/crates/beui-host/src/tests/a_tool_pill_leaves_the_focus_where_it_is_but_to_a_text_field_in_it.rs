use super::*;
use crate::primitives::Frame;
use crate::styled::{Button, TextInput, ToolPill};

#[test]
fn a_tool_pill_leaves_the_focus_where_it_is_but_to_a_text_field_in_it() {
    let document = build_node(|| {
        view! {
            <Frame width={VIEWPORT.x} height={VIEWPORT.y}>
                <List spacing=8.0>
                    <TextInput @test_id="text" value="" label="Text" />
                    <ToolPill>||
                        <Button @test_id="bold" label="Bold" />
                        <Frame width=80.0>
                            <TextInput @test_id="size" value="" label="Size" />
                        </Frame>
                    </ToolPill>
                </List>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    let output = harness.frame(Vec::new());
    let [text, bold, size] = ["text", "bold", "size"]
        .map(|id| output.test_id_rect(id).expect("the control shows").center());

    harness.click(text);
    let editing = harness.document().input().focused();
    assert!(editing.is_some(), "a press on the text focuses it");
    harness.click(bold);
    assert_eq!(
        harness.document().input().focused(),
        editing,
        "a press on a tool leaves the keyboard in the text"
    );
    harness.click(size);
    let sizing = harness.document().input().focused();
    assert!(
        sizing.is_some() && sizing != editing,
        "a press on a text field in the bar focuses that field"
    );
}
