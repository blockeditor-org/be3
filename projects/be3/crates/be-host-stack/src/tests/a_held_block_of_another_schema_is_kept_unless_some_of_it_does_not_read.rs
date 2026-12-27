use be_block_content::be_block_model::{self, Document, Edit, Model};

use super::*;

/// A build whose counter has another schema, as before a field was added to it.
struct Reshaped(CounterContent);

impl BlockContent for Reshaped {
    const CONTENT_TYPE: Uuid = CounterContent::CONTENT_TYPE;

    fn schema() -> String {
        "a counter of another build".to_owned()
    }

    fn encode(&self) -> Vec<u8> {
        self.0.encode()
    }

    fn decode(bytes: &[u8]) -> Result<Self, be_block_content::ContentError> {
        CounterContent::decode(bytes).map(Self)
    }
}

/// A build whose count is in words.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct Worded {
    count: String,
}

impl be_block_content::Root for Worded {
    const CONTENT_TYPE: Uuid = CounterContent::CONTENT_TYPE;
}

/// What this device holds itself, such as its settings, survives an update that only added to its
/// type. A value it cannot read would take no change from then on, so that block is reset, and
/// the person is told.
#[test]
fn a_held_block_of_another_schema_is_kept_unless_some_of_it_does_not_read() {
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
        (outside.save(kept, &Reshaped(five), None).await).expect("the count is saved");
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
    wait_until("restamped the reset block", |shared| {
        (shared.graph.get(worded)).and_then(|node| node.metadata.get(&be_block_content::SCHEMA))
            == Some(be_block_content::schema_fingerprint::<CounterContent>())
    });
    wait_for_count(worded, 0);
    assert!(told());
}
