use be_block_model::{Document, Model, Text};
use be_type_text::{TextBlock, TextContent};
use be_wasm_schema::Schema;

use super::*;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NewerText {
    language: be_type_text::TextLanguage,
    indentation: NewerIndentation,
    body: Text,
}

/// As `TextIndentation`, with one more.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
enum NewerIndentation {
    Tabs,
    Spaces {
        #[schema(default = 2)]
        width: u8,
    },
    Elastic,
}

impl Default for NewerIndentation {
    fn default() -> Self {
        Self::Spaces { width: 2 }
    }
}

/// A block of which some is only for a newer build opens with the rest, and apps are told
/// (`BlockInfo::unreadable`) while it is open and holds it.
#[test]
fn a_block_partly_of_a_newer_version_is_told_of_until_none_of_it_is() {
    let harness = Harness::start();
    let shown = Uuid::new_v4();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts");
    let newer = Document::new(&NewerText {
        indentation: NewerIndentation::Elastic,
        body: Text::from("let one = 1"),
        ..NewerText::default()
    });
    let newer = TextContent::from_bytes(&newer.to_bytes()).expect("the rest of it reads");
    let outside = runtime.block_on(async {
        let outside = harness.outside_peer().await;
        outside
            .ensure::<TextContent>(shown, be_block_graph::BlockParent::Root)
            .await
            .expect("the block is created");
        outside
            .save(shown, &newer, None)
            .await
            .expect("the newer build's text is saved");
        outside
    });

    harness.connect();
    wait_until("loaded the graph", |shared| {
        shared.graph.ready(crate::Query::Roots)
    });
    let told = || {
        let info = crate::app_graph::answer(be_sdk_api::BlockQuery::Block(shown.into_bytes()));
        info.first().and_then(|info| info.unreadable)
    };
    assert_eq!(told(), None);
    open(shown, TextContent::CONTENT_TYPE);
    wait_until("found some of the block unread", |shared| {
        shared.part_unread.contains_key(&shown)
    });
    assert_eq!(told(), Some(be_sdk_api::Unreadable::PartNewer));

    runtime.block_on(async {
        let head = outside.remote_head(shown).await.expect("its head is read");
        let saved = outside.save(shown, &TextBlock::of("one"), head).await;
        let saved = saved.expect("a text that reads whole is saved");
        saved.published().expect("it is published");
    });
    wait_until("forgot what was unread", |shared| {
        !shared.part_unread.contains_key(&shown)
    });
    assert_eq!(told(), None);
}
