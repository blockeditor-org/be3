use super::*;
use crate::native::{enter, with_document};

/// What runs of others while someone holds the document has to be lent it first.
#[test]
#[should_panic(expected = "holds the document")]
fn a_document_held_is_not_handed_out_again() {
    let _root = crate::reactive::RootScope::new();
    let mut document = build_node(|| {
        view! {
            <Frame fill=Color32::BLACK radius=0.0 />
        }
    });
    enter(&mut document, || {
        with_document(|_| with_document(|document| document.zone()))
    });
}
