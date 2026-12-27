use be_block_model::{Count, Document, Model};

use super::*;

/// A newer build, whose count comes with something that must be understood.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Newer {
    count: Count,
    #[schema(critical)]
    unit: String,
}

impl be_block_content::Root for Newer {
    const CONTENT_TYPE: Uuid = CounterContent::CONTENT_TYPE;
}

/// What this device holds itself, such as its settings, is shared by devices whose builds differ:
/// one a newer build wrote is not reset by an older one, whose edit does not write over it either,
/// and the person is told that this device needs an update.
#[test]
fn a_held_block_a_newer_build_wrote_is_left_as_it_is() {
    let harness = Harness::start();
    let block = Uuid::new_v4();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts");
    let newer = Document::new(&Newer {
        count: Count::default(),
        unit: "pages".to_owned(),
    });
    let outside = runtime.block_on(async {
        let outside = harness.outside_peer().await;
        outside
            .ensure::<CounterContent>(block, be_block_graph::BlockParent::Root)
            .await
            .expect("the block is created");
        (outside.save(block, &newer, None).await).expect("the newer content is saved");
        outside
    });
    let told = |said: &str| {
        be_host_base::notices::shown()
            .iter()
            .any(|notice| notice.message.contains(said))
    };

    harness.connect();
    wait_until("loaded the graph", |shared| {
        shared.graph.ready(crate::Query::Roots)
    });
    hold(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    assert!(told("newer version"));
    add(block, 5);
    crate::flush();

    let saved = runtime
        .block_on(outside.open::<Document<Newer>>(block))
        .expect("the block loads")
        .expect("the block has content");
    assert_eq!(saved.root().unit, "pages");
    assert!(!told("were reset"));
}
