use super::{BLOCK_ID, ORGANIZATION_ID, Sequence, block_url, parse_embeds};
use uuid::Uuid;

#[test]
fn foreign_organization_url_is_not_an_embed() {
    let url = block_url("https://example.com/", Uuid::new_v4(), BLOCK_ID);
    assert!(
        parse_embeds(
            &Sequence::from_items(url.into_bytes()),
            ORGANIZATION_ID,
            true
        )
        .is_empty()
    );
}
