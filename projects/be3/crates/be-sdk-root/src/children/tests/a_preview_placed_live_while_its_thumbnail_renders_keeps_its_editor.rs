use super::*;

#[test]
fn a_preview_placed_live_while_its_thumbnail_renders_keeps_its_editor() {
    let place = rect((10.0, 20.0), (110.0, 70.0));

    // A preview whose editor draws its thumbnail, holding one of the places among renders.
    let previewed = wanted(placed(place, ChildMode::Preview));
    *previewed.editor.thumbnail.borrow_mut() = thumbnails::Thumb::Rendering {
        stale: None,
        app: "app".to_owned(),
        source: b"its content".to_vec(),
        own: false,
        light: false,
        keeping: true,
        slot: Some(thumbnails::Slot::taken(Duration::ZERO)),
    };
    let editor = Rc::clone(&previewed.editor);
    assert!(thumbnails::rendering(&editor));
    assert_eq!(thumbnails::running(), 1);

    // Placed live while it draws, as a canvas does a card it focuses: its editor is kept, not
    // opened afresh, it is drawn live, and its place among the renders is freed.
    let promoted = reconcile(
        vec![previewed],
        vec![wanted(placed(place, entered(1)))],
        &[],
    );
    assert!(promoted.opened.is_empty());
    assert!(promoted.gone.is_empty());
    assert!(Rc::ptr_eq(&promoted.kept[0].editor, &editor));
    assert!(matches!(
        &*editor.thumbnail.borrow(),
        thumbnails::Thumb::Live
    ));
    assert_eq!(thumbnails::running(), 0);

    // A keep that finishes afterwards leaves it live, so no settle closes its editor.
    assert!(
        !thumbnails::kept_as(&editor, Some(9)),
        "the picture offered for it is let go of"
    );
    assert!(matches!(
        &*editor.thumbnail.borrow(),
        thumbnails::Thumb::Live
    ));
}
