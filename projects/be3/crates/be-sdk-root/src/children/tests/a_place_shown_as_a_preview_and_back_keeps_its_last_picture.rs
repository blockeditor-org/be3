use super::*;

/// It would flash blank while the editor that takes the other's place opens.
#[test]
fn a_place_shown_as_a_preview_and_back_keeps_its_last_picture() {
    let place = rect((0.0, 0.0), (100.0, 100.0));
    let preview = wanted(placed(place, ChildMode::Preview));
    let last = picture((384.0, 384.0));
    *preview.editor.thumbnail.borrow_mut() = thumbnails::Thumb::Kept(last.clone());
    let live = wanted(placed(place, ChildMode::Live));
    assert_eq!(live.shown_preview(), ShownPreview::None);
    *live.editor.last.borrow_mut() = thumbnails::left(&preview, 0);
    assert_eq!(live.shown_preview(), ShownPreview::View);
    assert_eq!(
        live.picture().map(|picture| picture.image),
        Some(last.image)
    );
    let left = thumbnails::left(&live, 0);
    assert_eq!(left.map(|picture| picture.image), Some(last.image));
    *live.editor.showing.borrow_mut() = Showing::Failed("it stopped".to_owned());
    assert_eq!(
        live.shown_preview(),
        ShownPreview::None,
        "its placer says why"
    );
}
