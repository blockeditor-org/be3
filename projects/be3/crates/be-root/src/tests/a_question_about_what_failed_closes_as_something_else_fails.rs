use be_wasm_root_api::{CoreFailure, HostView};

use super::*;
use crate::{ONBOARDING_LAYER, ONBOARDING_SURFACE};

/// Asked whether to delete what is kept, for one failure, a person agrees to nothing once another
/// failure takes its place: the question goes, and what failed now is what shows.
#[test]
fn a_question_about_what_failed_closes_as_something_else_fails() {
    let mut root = embedding_beside(|path: &str| {
        shipped_with_stack(path, || Err("the disk does not answer".to_owned()))
    });
    let mut time = 1;
    until(&mut root, &mut time, Vec::new(), "the page shows", |done| {
        layer_of(done, ONBOARDING_LAYER).is_some()
    });
    let page = painting_of(&mut root, &mut time, ONBOARDING_SURFACE);

    let failure = Some(CoreFailure {
        message: "This device's copy of the blocks cannot be read.".to_owned(),
    });
    show_core(
        &mut root,
        HostView {
            failure,
            ..HostView::default()
        },
    );
    let failed = painting_of(&mut root, &mut time, ONBOARDING_SURFACE);
    hand(
        &mut root,
        &mut time,
        click(be_lib_geometry::pos2(457.0, 87.0)),
    );
    let asked = painting_of(&mut root, &mut time, ONBOARDING_SURFACE);
    assert_ne!(asked, failed, "it asks");

    show_core(&mut root, HostView::default());
    let after = painting_of(&mut root, &mut time, ONBOARDING_SURFACE);
    assert_eq!(after, page, "it no longer asks");
}
