use super::*;

#[test]
fn the_sidebar_goes_away_when_the_host_takes_the_chrome() {
    let mut test = editor();
    assert!(test.rect_of("pan_zoom.stage").left() > test.rect().left());

    test.set_chrome(FrameChrome::None);

    assert_eq!(test.rect_of("pan_zoom.stage"), test.rect());
}
