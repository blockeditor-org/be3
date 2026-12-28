use super::*;

#[test]
fn a_boundary_waits_for_what_is_read_under_it_until_it_arrives() {
    let host = EditorHost::default();
    let _root = RootScope::new();
    let (read, held) = (BlockQuery::Roots, BlockQuery::Shared);
    let (reading, holding) = (host.graph(), host.graph());
    let scope = Scope::new();
    let boundary = scope.run(|| {
        let boundary = Boundary::provide();
        let count = create_memo(move || reading.blocks(read).read().map_or(0, |list| list.len()));
        let shared = holding.blocks(held).signal();
        create_binding(move || {
            count.track();
            shared.track();
        });
        boundary
    });
    assert_eq!(boundary.state(), Err(Pending::Loading));

    host.set_blocks(read, Vec::new());
    assert_eq!(
        boundary.state(),
        Err(Pending::Loading),
        "one of the two has yet to arrive"
    );

    host.set_blocks(held, Vec::new());
    assert_eq!(boundary.state(), Ok(()));
}
