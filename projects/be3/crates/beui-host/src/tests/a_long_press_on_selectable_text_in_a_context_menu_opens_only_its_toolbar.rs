use super::*;
use crate::primitives::List;
use crate::primitives::Text;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_long_press_on_selectable_text_in_a_context_menu_opens_only_its_toolbar() {
    let _root = crate::reactive::RootScope::new();
    let (text, region) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        let items = view! {
            <MenuItem @test_id="outer" label="Hide" />
        };
        view! {
            <List spacing=0.0>
                <ContextMenu items>
                    <SelectableText @node_ref=&region>
                        <List spacing=4.0>
                            <Text @node_ref=&text>"hello world"</Text>
                        </List>
                    </SelectableText>
                </ContextMenu>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let (text, region) = (text.get(), region.get());
    let at = harness.center(text);

    harness.touch(TouchPhase::Start, at);
    harness.advance(Duration::from_secs(1));
    harness.frame(Vec::new());
    harness.touch(TouchPhase::End, at);
    harness.settle();
    assert!(
        harness
            .document()
            .api::<unstyled::ContextMenuApi>(region)
            .toolbar(harness.document())
            .is_some(),
        "the text shows its toolbar"
    );
    assert!(
        harness.document().find_test_id("outer").is_none(),
        "and the menu around it stays shut"
    );
}
