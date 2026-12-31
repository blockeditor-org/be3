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
    // Nor is one it was drawn from read any more.
    let inside = be_wasm_stack_api::Given {
        of: be_wasm_stack_api::GivenOf::Content(Uuid::from_bytes([2; 16])),
        was: b"head".to_vec(),
    };
    let of = Rc::new(thumbnails::Contents {
        shows: thumbnails::Shows::of(vec![inside]),
        ..thumbnails::Contents::default()
    });
    let shows = thumbnails::Picture { of, ..last };
    *live.editor.last.borrow_mut() = Some(shows);
    assert!(thumbnails::left(&live, 0).is_some());
    let id = thumbnails::given(&live).expect("the stack follows it").id;
    thumbnails::previewed_at(be_wasm_stack_api::PreviewedHeads {
        generation: 1,
        heads: Vec::new(),
        pictures: vec![be_wasm_stack_api::PictureStands { id, now: None }],
    });
    assert!(thumbnails::left(&live, 0).is_none());
    *live.editor.showing.borrow_mut() = Showing::Failed("it stopped".to_owned());
    assert_eq!(
        live.shown_preview(),
        ShownPreview::None,
        "its placer says why"
    );
}
