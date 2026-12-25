use super::*;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;

/// What an app reports of a bar in a view of its own (`press_keeps_focus`) says what a press on
/// it does within one document.
#[test]
fn a_tool_bar_leaves_the_keyboard_but_for_the_field_in_it() {
    let _root = crate::reactive::RootScope::new();
    let field = NodeRef::new();
    let bold = NodeRef::new();
    let document = build_node(move || {
        view! {
            <Toolbar label="Format">
                <Text @node_ref=&bold>"Bold"</Text>
                <TextInput value="12" @node_ref=&field />
            </Toolbar>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let field = harness.center(field.get());
    let bold = harness.center(bold.get());
    let keeps = harness.document().press_keeps_focus(WindowId::MAIN);
    let keeps = |at: Pos2| keeps.iter().any(|rect| rect.contains(at));
    assert!(keeps(bold), "a press on a tool leaves the keyboard");
    assert!(!keeps(field), "the field is typed into, so it takes it");
}
