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

/// What a device holds itself, such as its settings, is reset when it does not read, with no
/// server either: an account kept on this device alone opens again.
#[test]
fn a_damaged_block_a_local_account_holds_is_reset_at_the_start() {
    let harness = Harness::start();
    let config = Config {
        local: true,
        server_url: String::new(),
        organization: Uuid::now_v7(),
        ..harness.config(harness.directory.join("local"))
    };
    let block = Uuid::new_v4();
    let words = Document::new(&Worded {
        count: "five".to_owned(),
    });
    crate::testing::save_locally(&config, block, &words);

    start(config);
    hold(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    assert!(
        be_host_base::notices::shown()
            .iter()
            .any(|notice| notice.message.contains("were reset")),
        "it is said"
    );
    add(block, 2);
    wait_for_count(block, 2);
}
