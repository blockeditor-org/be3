use super::*;

use be_block::SettingsProfileContent;
use be_block_graph::{Access, BlockParent};
use be_type_example_counter::CounterContent;

/// A block only its owner reads is made in the account's own settings and nowhere else: made in
/// a block others hold, or in someone else's settings it may edit, nobody there could see what
/// it is.
#[test]
fn an_owner_only_block_is_made_only_in_the_accounts_own_settings() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let profile = SettingsProfileContent::CONTENT_TYPE;
    knows(profile);
    let ada = harness.server().account("Ada");
    let ada = harness.invite(
        be_host_stack::testing::SignIn {
            url: harness.server().url(),
            account: ada.id,
            token: harness.server().token(ada.id),
            email: ada.email,
        },
        "Ada",
    );
    let hers = ada.make(profile, BlockParent::Root);
    ada.share(&harness, hers, Access::Edit);
    harness.connect();
    be_host_stack::wait_until("Ada's settings may be edited here", |shared| {
        shared
            .graph
            .get(hers)
            .filter(|node| node.access.can_edit())
            .map(|_| ())
    });
    let (own, folder) = (Uuid::now_v7(), Uuid::now_v7());
    for (block, content_type) in [(own, profile), (folder, CounterContent::CONTENT_TYPE)] {
        be_host_stack::create(
            block,
            content_type,
            BlockParent::Root,
            Default::default(),
            None,
            false,
        );
    }

    let mut editor = Editor::open(folder, CounterContent::CONTENT_TYPE);
    let mut make = |parent: be_sdk_api::BlockParent| {
        editor
            .ask(|| {
                blocks::create_block(
                    Uuid::now_v7(),
                    CounterContent::CONTENT_TYPE,
                    parent,
                    Default::default(),
                    None,
                    true,
                )
            })
            .take()
    };
    let within = |block: Uuid| be_sdk_api::BlockParent::Block(block);
    assert_eq!(
        make(be_sdk_api::BlockParent::Root),
        Some(Err(OpError::Denied))
    );
    assert_eq!(make(within(folder)), Some(Err(OpError::Denied)));
    assert_eq!(make(within(hers)), Some(Err(OpError::Denied)));
    assert_eq!(make(within(own)), Some(Ok(())));
}
