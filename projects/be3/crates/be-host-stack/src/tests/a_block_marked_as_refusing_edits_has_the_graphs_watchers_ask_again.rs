use super::*;

/// Apps are told in a block's info that its edits are refused, which moves nothing of its node.
#[test]
fn a_block_marked_as_refusing_edits_has_the_graphs_watchers_ask_again() {
    let shared = std::sync::Arc::new(std::sync::Mutex::new(Shared::default()));
    let watch = crate::ChangeWatch::new();
    for (marked, told) in [(true, true), (true, false), (false, true)] {
        let _ = watch.take();
        crate::worker::set_marked(&shared, Uuid::from_u128(1), marked);
        assert_eq!(watch.take().graph, told);
    }
}
