use super::*;
use crate::primitives::*;

#[test]
fn a_dropped_document_leaves_its_context_no_actions_and_the_runtime_no_zone() {
    let written = OwnedSignal::new(0);
    let read = written.read_only();
    // Outlives the document, whose zone its effect waits in.
    let mut outside = None;
    let document = build_node(|| {
        Action::new("test.group", "Group", || {}).register();
        let scope = Scope::detached();
        scope.run(|| {
            create_effect(move || {
                read.get();
            })
        });
        outside = Some(scope);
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
    let zone = harness.document().zone();
    written.set(1);
    beui_reactive::flush();
    assert_eq!(listed(), vec!["test.group"]);
    assert!(beui_reactive::zone_pending(zone), "the effect waits");

    drop(std::mem::take(harness.document_mut()));

    assert_eq!(listed(), Vec::<String>::new());
    assert!(!beui_reactive::zone_pending(zone), "nothing waits for it");
}
