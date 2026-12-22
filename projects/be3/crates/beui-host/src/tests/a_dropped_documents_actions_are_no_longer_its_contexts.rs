use super::*;
use crate::primitives::*;

#[test]
fn a_dropped_documents_actions_are_no_longer_its_contexts() {
    let document = build_node(|| {
        Action::new("test.group", "Group", || {}).register();
        view! {
            <Text>"text"</Text>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let context = harness.context().clone();
    let listed = || {
        context
            .actions()
            .every_document_action()
            .iter()
            .flat_map(|group| &group.actions)
            .map(|action| action.id.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(listed(), vec!["test.group"]);

    drop(std::mem::take(harness.document_mut()));

    assert_eq!(listed(), Vec::<String>::new());
}
