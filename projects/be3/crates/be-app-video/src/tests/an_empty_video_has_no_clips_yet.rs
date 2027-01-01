use super::*;
use be_sdk_beui::beui::icons::ICON_FILM;

#[test]
fn an_empty_video_has_no_clips_yet() {
    let mut fixture = editor();

    assert_eq!(fixture.video().duration(), 0);
    fixture
        .editor
        .of_kind(VideoContent::CONTENT_TYPE, ICON_FILM, [44, 158, 128]);
    fixture.editor.snapshot("an_empty_video_has_no_clips_yet");
    fixture
        .editor
        .snapshot_light_and_on_e_paper("an_empty_video_has_no_clips_yet");
}
