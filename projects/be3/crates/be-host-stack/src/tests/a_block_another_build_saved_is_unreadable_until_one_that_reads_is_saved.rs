use super::*;

struct Unreadable;

impl BlockContent for Unreadable {
    const CONTENT_TYPE: Uuid = CounterContent::CONTENT_TYPE;

    fn encode(&self) -> Vec<u8> {
        b"saved by another build".to_vec()
    }

    fn decode(_: &[u8]) -> Result<Self, be_block_content::ContentError> {
        Ok(Self)
    }
}

/// What does not read is had, so asking again is no use: the block says so, also when it is closed
/// and opened again, until a version that reads is saved. One this device holds itself is reset.
#[test]
fn a_block_another_build_saved_is_unreadable_until_one_that_reads_is_saved() {
    let harness = Harness::start();
    let (shown, held) = (Uuid::new_v4(), Uuid::new_v4());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts");
    let outside = runtime.block_on(async {
        let outside = harness.outside_peer().await;
        for block in [shown, held] {
            outside
                .ensure::<Unreadable>(block, be_block_graph::BlockParent::Root)
                .await
                .expect("the block is created");
            outside
                .save(block, &Unreadable, None)
                .await
                .expect("another build's content is saved");
        }
        outside
    });

    harness.connect();
    wait_until("loaded the graph", |shared| {
        shared.graph.ready(crate::Query::Roots)
    });
    let told = || {
        let info = crate::app_graph::answer(be_sdk_api::BlockQuery::Block(shown.into_bytes()));
        info.first()
            .is_some_and(|info| info.unreadable == Some(be_sdk_api::Unreadable::Whole))
    };
    for _ in 0..2 {
        open(shown, CounterContent::CONTENT_TYPE);
        wait_until("found the block unreadable", |shared| {
            shared.unreadable.contains_key(&shown)
        });
        assert!(told(), "apps are told the block cannot be read");
        close(shown);
        wait_until("let go of the block", |shared| {
            !shared.unreadable.contains_key(&shown)
        });
    }

    open(shown, CounterContent::CONTENT_TYPE);
    wait_until("found the block unreadable", |shared| {
        shared.unreadable.contains_key(&shown)
    });
    // An app's own content does not write over what another build may read.
    let before = runtime
        .block_on(outside.remote_head(shown))
        .expect("its head is read");
    crate::replace(
        shown,
        CounterContent::CONTENT_TYPE,
        be_lib_parts::WrittenContent::whole(CounterContent::default().encode()),
    );
    wait_until("refused to replace the block", |shared| {
        (shared.error.as_deref()).is_some_and(|error| error.contains("is not replaced"))
    });
    let mut five = CounterContent::default();
    five.apply(&be_type_example_counter::Counter::add(5));
    runtime.block_on(async {
        let head = outside.remote_head(shown).await.expect("its head is read");
        assert_eq!(head, before, "the replacement was saved over it");
        let saved = outside.save(shown, &five, head).await;
        let saved = saved.expect("content that reads is saved");
        saved.published().expect("it is published");
    });
    wait_for_count(shown, 5);
    wait_until("forgot the block was unreadable", |shared| {
        !shared.unreadable.contains_key(&shown)
    });
    assert!(!told());

    hold(held, CounterContent::CONTENT_TYPE);
    wait_for_count(held, 0);
    assert!(
        be_host_base::notices::shown()
            .iter()
            .any(|notice| notice.message.contains("were reset")),
        "resetting a held block said nothing"
    );
}
