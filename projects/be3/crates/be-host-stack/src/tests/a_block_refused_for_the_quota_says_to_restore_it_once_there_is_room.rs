use be_block::OrganizationPolicies;
use be_type_text::{TextBlock, TextContent};

use super::*;

/// A block the server refuses to make for the organization's quota is not made again by itself once
/// there is room, so the notice says who does that.
#[test]
fn a_block_refused_for_the_quota_says_to_restore_it_once_there_is_room() {
    let harness = Harness::relayed();
    harness.connect();
    wait_until("knew text", |_| is_known(TextContent::CONTENT_TYPE));
    harness.relay().offline(true);
    wait_until("noticed the server was gone", |shared| !shared.connected);
    // Nothing of it compresses below the quota, and a new policy still fits.
    let large = (0..4096).map(|_| Uuid::new_v4().to_string());
    create(
        Uuid::new_v4(),
        TextContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
        be_block_content::BlockMetadata::named("Long"),
        Some(TextBlock::of(&large.collect::<String>()).written()),
        false,
    );
    wait_until("kept the block", |shared| shared.waiting > 0);
    let policy = OrganizationPolicies::set_storage_quota(Some(48 * 1024));
    let runtime = runtime();
    let _policies = runtime.block_on(with_policy(&harness, &policy));
    harness.relay().offline(false);
    retry_now();
    assert_eq!(
        noticed("“Long”"),
        "The server refused to make “Long”: it would go over a limit: restore it once there is room. It waits among the unsent edits."
    );
}
