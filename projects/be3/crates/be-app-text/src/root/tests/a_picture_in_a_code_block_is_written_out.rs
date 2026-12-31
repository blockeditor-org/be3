use super::*;

#[test]
fn a_picture_in_a_code_block_is_written_out() {
    let (mut editor, _) = linking(picture([360, 240]));
    editor.run();
    assert!(shown_block(&editor).is_some());
    peer_insert(&mut editor, 0, "```\n");
    editor.run();
    assert!(shown_block(&editor).is_none());
    assert!(
        shows(&editor, "![Blue.png](https://example.com/"),
        "as it is written"
    );
    editor.snapshot("a_picture_in_a_code_block_is_written_out");
}
