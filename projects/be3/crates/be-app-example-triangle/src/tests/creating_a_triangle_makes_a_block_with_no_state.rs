use super::*;
use be_sdk::testing::{Host, at_once, creation};

#[test]
fn creating_a_triangle_makes_a_block_with_no_state() {
    let host = Host::default();
    let (creation, _open) = creation(&host, Creation::MAIN);
    let _opened = Triangle::open(Opening::Creation(creation.clone()));

    let created = at_once(creation.create_block()).expect("a triangle can always be made");

    let commands = host.take_graph_commands();
    let [GraphCommand::Create { id, block_type, .. }] = commands.as_slice() else {
        panic!(
            "expected one block to be created, got {} commands",
            commands.len()
        );
    };
    assert_eq!(*id, created);
    assert_eq!(*block_type, TriangleContent::CONTENT_TYPE);
}
