use super::*;
use crate::EditorExt;
use be_sdk::testing::{Host, HostContent, open};
use be_sdk::toolkit::Toolkit;
use be_type_presentation::PresentationContent;

/// An editor shows its own content, so nothing of it shows before that arrives, however it reads
/// it. Another block's holds back only what reads it.
#[test]
fn a_boundary_waits_for_the_editors_own_content_and_no_others() {
    crate::editor::install();
    let host = Host::default();
    let owner = open(&host, Uuid::from_u128(1));
    let editor = *owner;
    let _root = RootScope::new();
    let scopes = [Scope::new(), Scope::new()];
    let asked_for = |scope: &Scope, block: Uuid| {
        scope.run(|| {
            let boundary = Boundary::provide();
            let _ = editor.content_signal::<PresentationContent>(block);
            boundary
        })
    };
    let own = asked_for(&scopes[0], editor.block_id());
    let other = asked_for(&scopes[1], Uuid::from_u128(2));
    assert_eq!(own.state(), Err(Pending::Loading));
    assert_eq!(other.state(), Ok(()));

    host.set_block_content(HostContent::of(&PresentationContent::default()));
    Toolkit::of(editor).begin_frame();
    assert_eq!(own.state(), Ok(()));
}
