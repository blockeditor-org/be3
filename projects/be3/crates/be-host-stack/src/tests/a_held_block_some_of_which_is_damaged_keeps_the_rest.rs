use be_block_model::{Document, Model, Text};
use be_type_text::{TextBlock, TextContent, TextIndentation, TextLanguage};

use super::*;

/// A text whose indentation is in words, as no build of this one's types writes it.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct WordedText {
    language: TextLanguage,
    indentation: String,
    body: Text,
}

/// What this device holds itself, such as its settings, is not reset for a damaged value, found as
/// it opens or while it is open: the others stay, and the damaged one is as any not set, until it
/// is set.
#[test]
fn a_held_block_some_of_which_is_damaged_keeps_the_rest() {
    let harness = Harness::start();
    let [from_the_start, meanwhile] = [(); 2].map(|()| Uuid::new_v4());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts");
    let worded = Document::new(&WordedText {
        indentation: "wide".to_owned(),
        body: Text::from("the rest"),
        ..WordedText::default()
    });
    let worded = TextContent::from_bytes(&worded.to_bytes()).expect("the rest of it reads");
    let outside = runtime.block_on(async {
        let outside = harness.outside_peer().await;
        for (block, text) in [
            (from_the_start, &worded),
            (meanwhile, &TextBlock::of("before")),
        ] {
            outside
                .ensure::<TextContent>(block, be_block_graph::BlockParent::Root)
                .await
                .expect("the block is created");
            (outside.save(block, text, None).await).expect("the text is saved");
        }
        outside
    });
    let shows = |block, body: &str| {
        wait_until(body, |shared| {
            let held = shared.blocks.get(&block);
            held.and_then(|held| TextContent::decode(&held.bytes).ok())
                .is_some_and(|text| TextBlock::text(&text) == body)
        });
    };
    let damaged = |block| {
        with_shared(|shared| shared.part_unread.get(&block).copied()).flatten()
            == Some(be_block_content::Misread::Damaged)
    };

    harness.connect();
    wait_until("loaded the graph", |shared| {
        shared.graph.ready(crate::Query::Roots)
    });
    hold(from_the_start, TextContent::CONTENT_TYPE);
    hold(meanwhile, TextContent::CONTENT_TYPE);
    shows(from_the_start, "the rest");
    shows(meanwhile, "before");
    runtime.block_on(async {
        let head = (outside.remote_head(meanwhile).await).expect("its head is read");
        let saved = outside.save(meanwhile, &worded, head).await;
        let saved = saved.expect("the damaged text is saved");
        saved.published().expect("it is published");
    });
    shows(meanwhile, "the rest");
    for block in [from_the_start, meanwhile] {
        assert!(damaged(block));
        crate::operate(
            block,
            TextContent::encode_operation(&TextBlock::set_indentation(TextIndentation::Tabs)),
        );
        wait_until("wrote over what was damaged", |shared| {
            !shared.part_unread.contains_key(&block)
        });
        shows(block, "the rest");
    }
    let told = be_host_base::notices::shown();
    assert!(!told.iter().any(|told| told.message.contains("were reset")));
}
