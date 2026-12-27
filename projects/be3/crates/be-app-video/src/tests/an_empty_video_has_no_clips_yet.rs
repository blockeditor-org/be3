use super::*;

#[test]
fn an_empty_video_has_no_clips_yet() {
    let mut fixture = editor();

    assert_eq!(fixture.video().duration(), 0);
    fixture.editor.snapshot("an_empty_video_has_no_clips_yet");
}
