use be_block::FilesSection;

use super::a_block_in_unfiled_stays_live_without_a_listing_until_it_is_deleted::make;
use super::*;

#[tokio::test]
async fn nobody_makes_the_block_of_another_accounts_section_of_the_files() {
    let harness = Harness::start().await;
    let mut owner = harness.member("owner@example.com").await;
    let (account, organization) = (owner.id(), owner.personal().await);
    let mut other = harness.member("other@example.com").await;
    other.personal().await;
    for section in [FilesSection::Shared, FilesSection::Deleted] {
        let page = section.block(organization, account);
        let taken = make(&mut other, page, CONTENT, BlockParent::Root).await;
        assert!(refused_as(&taken, ErrorCode::PermissionDenied), "{taken:?}");
        let made = make(&mut owner, page, CONTENT, BlockParent::Root).await;
        assert!(made.is_ok(), "{made:?}");
    }
    harness.stop().await;
}
