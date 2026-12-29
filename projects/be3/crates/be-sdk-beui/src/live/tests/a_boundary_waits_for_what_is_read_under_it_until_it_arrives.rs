use super::*;
use be_sdk::surface::Surface;
use be_sdk::testing::{Host, open};

#[test]
fn a_boundary_waits_for_what_is_read_under_it_until_it_arrives() {
    crate::editor::install();
    let host = Host::default();
    let owner = open(&host, Uuid::nil());
    let editor = *owner;
    let _root = RootScope::new();
    let (read, held) = (BlockQuery::Roots, BlockQuery::Shared);
    let scope = Scope::new();
    let boundary = scope.run(|| {
        let boundary = Boundary::provide();
        let count = create_memo(move || editor.blocks(read).get().map_or(0, |list| list.len()));
        let shared = editor.blocks(held).signal();
        create_binding(move || {
            count.track();
            shared.track();
        });
        boundary
    });
    assert_eq!(boundary.state(), Err(Pending::Loading));

    host.set_blocks(read, Vec::new());
    Surface::of(editor).begin_frame();
    assert_eq!(
        boundary.state(),
        Err(Pending::Loading),
        "one of the two has yet to arrive"
    );

    host.set_blocks(held, Vec::new());
    Surface::of(editor).begin_frame();
    assert_eq!(boundary.state(), Ok(()));
}
