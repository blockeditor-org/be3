use super::*;
use crate::reactive::*;

#[test]
fn a_text_field_of_one_line_takes_all_the_lines_pasted_into_it() {
    let _root = crate::reactive::RootScope::new();
    let value = create_signal(String::new());
    let field = NodeRef::new();
    let mut harness = Harness::new(build_node(move || {
        view! {
            <List spacing=0.0>
                <styled::TextInput @node_ref=&field value focused=true />
            </List>
        }
    }));
    harness.settle();
    harness.frame(vec![Input::Paste(crate::ClipItem::text(
        "1. one    2. two\n   \n3. three\r\n",
    ))]);
    assert_eq!(value.get_untracked(), "1. one    2. two 3. three");
}
