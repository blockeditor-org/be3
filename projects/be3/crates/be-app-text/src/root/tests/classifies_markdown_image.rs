use super::{BLOCK_ID, ORGANIZATION_ID, Sequence, block_url, parse_embeds};

#[test]
fn classifies_markdown_image() {
    let url = block_url("https://example.com/", ORGANIZATION_ID, BLOCK_ID);
    let markdown_image = format!("![link]({url})");

    let image = parse_embeds(
        &Sequence::from_items(markdown_image.into_bytes()),
        ORGANIZATION_ID,
        true,
    );
    let plain = parse_embeds(
        &Sequence::from_items(url.clone().into_bytes()),
        ORGANIZATION_ID,
        true,
    );

    assert_eq!(image.len(), 1);
    assert_eq!(image[0].range, 8..8 + url.len());
    assert_eq!(image[0].large.as_deref(), Some("link"));
    assert_eq!(plain.len(), 1);
    assert_eq!(plain[0].large, None);
}
