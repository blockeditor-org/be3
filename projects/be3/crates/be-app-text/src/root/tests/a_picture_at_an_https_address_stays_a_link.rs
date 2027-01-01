use super::*;

/// Loading it would tell the site who reads the text.
#[test]
fn a_picture_at_an_https_address_stays_a_link() {
    let (mut editor, _) = linking(picture([360, 240]));
    peer_insert(&mut editor, 0, "![Cat](https://example.com/cat.png)\n");
    editor.run();
    assert!(shows(&editor, "![Cat](https://example.com/cat.png)"));
    let placed = editor.children();
    assert_eq!(placed.len(), 1, "only the block is placed: {placed:?}");
}
