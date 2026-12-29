use super::*;

/// What a local account keeps of a block is nowhere else: one whose summary does not read is
/// missing from its folder, which shows the rest and says that it is not all.
#[test]
fn a_folder_says_that_something_in_it_does_not_read() {
    let harness = Harness::start();
    let organization = Uuid::now_v7();
    let directory = harness.directory.join("local");
    let local = || Config {
        local: true,
        server_url: String::new(),
        organization,
        ..harness.config(directory.clone())
    };
    start(local());
    let peer = crate::wait_until("has its peer", |shared| shared.peer.clone());
    let made = || {
        let making = peer.create::<CounterContent>(be_block_graph::BlockParent::Root);
        runtime().block_on(making).expect("it is made")
    };
    let (damaged, other) = (made(), made());
    drop(peer);
    quit();

    crate::testing::damage_summary(&directory, damaged);

    start(local());
    refetch(Query::Roots);
    wait_until("lists the rest and says it is not all", |shared| {
        let roots: Vec<Uuid> = (shared.graph.query(Query::Roots).iter())
            .map(|node| node.id)
            .collect();
        let failure = shared.graph.failure(Query::Roots);
        shared.graph.ready(Query::Roots)
            && roots == [other]
            && failure.is_some_and(|failure| failure.contains("is damaged"))
    });
    crate::hold(damaged, CounterContent::CONTENT_TYPE);
    wait_until("does not say that the block is nowhere", |shared| {
        let told = shared.unreadable.get(&damaged);
        told.is_some_and(|told| told.damaged && !told.gone)
    });
}
