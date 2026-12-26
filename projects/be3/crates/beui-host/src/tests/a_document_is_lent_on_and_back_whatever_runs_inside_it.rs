use super::*;
use crate::native::{enter, try_with_document, with_document};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// A document entered inside another is the one asked for until it is left, however it is left;
/// then the outer one is again, and nothing once that is left too.
#[test]
fn a_document_is_lent_on_and_back_whatever_runs_inside_it() {
    let _root = crate::reactive::RootScope::new();
    let label = || {
        view! {
            <Frame fill=Color32::BLACK radius=0.0 />
        }
    };
    let (mut outer, mut inner) = (build_node(label), build_node(label));
    let shown = [outer.zone(), inner.zone()];
    let zone = || with_document(|document| document.zone());
    enter(&mut outer, || {
        assert_eq!(zone(), shown[0]);
        enter(&mut inner, || assert_eq!(zone(), shown[1]));
        assert_eq!(zone(), shown[0]);
        let left = catch_unwind(AssertUnwindSafe(|| {
            enter(&mut inner, || panic!("left by a panic"))
        }));
        assert!(left.is_err());
        assert_eq!(zone(), shown[0]);
    });
    assert!(try_with_document(|_| ()).is_none());
    assert_eq!([outer.zone(), inner.zone()], shown);
    assert!(outer.root().is_some() && inner.root().is_some());
}
