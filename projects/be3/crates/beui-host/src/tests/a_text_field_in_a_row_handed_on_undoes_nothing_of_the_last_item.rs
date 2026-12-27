use super::*;
use crate::primitives::*;
use crate::reactive::*;

const ROW: f32 = 40.0;

/// Undo in a row's text field stops at the name its item came with.
#[test]
fn a_text_field_in_a_row_handed_on_undoes_nothing_of_the_last_item() {
    let _root = crate::reactive::RootScope::new();
    let names = create_signal((0..200).map(|at| format!("name {at}")).collect::<Vec<_>>());
    let scroll = NodeRef::new();
    let document = build_node(move || {
        view! {
            <PlainScroll @node_ref=&scroll>
                <VirtualList value={indices(200)} item_size=ROW>|item: ReadSignal<usize>|
                    <Frame height=ROW>
                        <styled::TextInput
                            @test_id={move || format!("name.{}", item.get())}
                            value={Binding::new(
                                move || names.with(|names| names[item.get()].clone()),
                                move |name: String| names.update(|names| names[item.get_untracked()] = name),
                            )}
                        />
                    </Frame>
                </VirtualList>
            </PlainScroll>
        }
    });
    let mut harness = Harness::sized(document, vec2(300.0, 300.0));
    harness.settle();
    let mut expected = names.get_untracked();
    for (item, expected) in expected.iter_mut().enumerate().take(6) {
        let field = harness.center(harness.find(&format!("name.{item}")));
        harness.click(field);
        harness.key(Key::End, Modifiers::NONE);
        harness.type_text("!");
        expected.push('!');
    }
    assert_eq!(names.get_untracked(), expected);
    harness.document_mut().blur();

    harness
        .document_mut()
        .set_scroll_offset(scroll.get(), 100.0 * ROW);
    harness.settle();
    for item in 100..107 {
        let field = harness.center(harness.find(&format!("name.{item}")));
        harness.click(field);
        harness.key(Key::Z, Modifiers::CTRL);
    }
    assert_eq!(names.get_untracked(), expected);
}
