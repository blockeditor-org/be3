use super::a_device_following_a_tree_hears_another_devices_publish::heard;
use super::*;
use be_type_text::{TextBlock, TextContent};

/// Its clock never moves, so no ping of its own fetches what the server has for it.
#[tokio::test]
async fn a_device_over_posts_hears_another_devices_publish_with_nothing_to_send() {
    let harness = Harness::start().await;
    let phone = harness.owner("phone@example.com").await;
    let block = phone
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let laptop = harness.second(&phone).await;
    let (connection, signed_in) = Connection::connect(
        &crate::http_url(&harness.url),
        &Clock::manual(),
        &Credentials::Token(laptop.token()),
    )
    .await
    .unwrap();
    laptop.attach(connection, signed_in.token.0).await.unwrap();
    let mut on_laptop = laptop.connection().subscribe();
    let summary = laptop.summary(block).await.unwrap();
    let (_, _, mut since) = laptop.changed_since(block, summary.changed).await.unwrap();

    let mut head = None;
    for text in ["first", "second", "third"] {
        let saved = phone.save(block, &TextBlock::of(text), head).await.unwrap();
        head = saved.published();
        since = heard(&laptop, &mut on_laptop, block, head.unwrap(), since).await;
    }
    harness.stop().await;
}
