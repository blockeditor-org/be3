use super::*;

#[test]
fn a_model_built_too_deep_makes_a_document_that_loads() {
    let mut node = Node::default();
    for _ in 0..DEEPEST_OBJECTS * 3 {
        node = Node {
            name: String::new(),
            children: [node].into_iter().collect(),
        };
    }
    let document = Document::new(&node);
    assert_eq!(count(&document.root()), DEEPEST_OBJECTS * 3);
    loads(&document);
}
