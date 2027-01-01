use super::*;

#[test]
fn the_replace_panel_stands_beside_the_player() {
    let (mut test, editor) = editor();

    assert!(test.shown("audio.replace"));
    assert!(editor.content_rect().right() < test.rect().right());
    test.snapshot("the_replace_panel_stands_beside_the_player");
    test.snapshot_light_and_on_e_paper("the_replace_panel_stands_beside_the_player");
}
