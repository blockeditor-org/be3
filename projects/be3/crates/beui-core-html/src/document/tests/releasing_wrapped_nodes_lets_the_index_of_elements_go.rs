use super::*;

#[test]
fn releasing_wrapped_nodes_lets_the_index_of_elements_go() {
    let before = indexed_count();
    for _ in 0..100 {
        let scope = beui_reactive::Scope::root();
        scope.run(|| {
            let control = create_reaching("control", "button");
            let wrapper = wrap("wrapper", control);
            set_accessibility(wrapper, accesskit::Node::new(accesskit::Role::Button), 0);
        });
        scope.dispose();
        drop(scope);
    }
    create("after", "div");
    assert!(
        indexed_count() <= before + 1,
        "a wrapper and its control released together leave nothing in the index: {} from {before}",
        indexed_count()
    );
}
