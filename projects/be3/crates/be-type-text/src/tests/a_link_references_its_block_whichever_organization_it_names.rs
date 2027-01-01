use be_block_content::block_url::block_url;
use uuid::Uuid;

use super::*;

#[test]
fn a_link_references_its_block_whichever_organization_it_names() {
    let blocks = [1, 2].map(Uuid::from_u128);
    let organizations = [3, 4].map(Uuid::from_u128);
    let link = |at: usize| block_url("https://example.com/", organizations[at], blocks[at]);
    let content = TextBlock::of(&format!("{} and {}", link(0), link(1)));

    assert_eq!(content.references(), blocks);
}
