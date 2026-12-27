use be_block_model::{Document, Model};

use super::*;

/// A build whose count is in words.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Worded {
    count: String,
}

impl be_block_content::Root for Worded {
    const CONTENT_TYPE: Uuid = CounterContent::CONTENT_TYPE;
}

/// In what this device holds itself, such as its settings, a value it cannot read would take no
/// change from then on, so that block is reset, and the person is told. One that reads is kept.
#[test]
fn a_held_block_some_of_which_does_not_read_is_reset() {
    let harness = Harness::start();
    let (kept, worded) = (Uuid::new_v4(), Uuid::new_v4());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts");
    let _outside = runtime.block_on(async {
        let outside = harness.outside_peer().await;
        let mut five = CounterContent::default();
        five.apply(&Counter::add(5));
        let words = Document::new(&Worded {
            count: "five".to_owned(),
        });
        for block in [kept, worded] {
            outside
                .ensure::<CounterContent>(block, be_block_graph::BlockParent::Root)
                .await
                .expect("the block is created");
        }
        (outside.save(kept, &five, None).await).expect("the count is saved");
        (outside.save(worded, &words, None).await).expect("the words are saved");
        outside
    });
    let told = || {
        be_host_base::notices::shown()
            .iter()
            .any(|notice| notice.message.contains("were reset"))
    };

    harness.connect();
    wait_until("loaded the graph", |shared| {
        shared.graph.ready(crate::Query::Roots)
    });
    hold(kept, CounterContent::CONTENT_TYPE);
    wait_for_count(kept, 5);
    assert!(!told());

    hold(worded, CounterContent::CONTENT_TYPE);
    wait_for_count(worded, 0);
    assert!(told());
}
