use super::*;
use crate::presence::CanvasCursor;
use be_sdk_beui::PeerPresence;
use be_sdk_beui::be_block_content::presence::{PresenceKind, UserActive};
use be_sdk_beui::beui::{Rect, pos2};

/// Their pointer first, and what they have selected while they have none over the canvas.
#[test]
fn pressing_another_person_brings_them_into_view() {
    let near = card();
    let mut far = card();
    far.id = Uuid::from_u128(2);
    far.transform.center = CanvasPoint::new(4000.0, 3000.0);
    let mut editor = editor(&[near.clone(), far.clone()]);
    editor.presence_visible(true);
    editor.run();
    let size = editor.rect().size();
    // The near shape in the middle, and the far one out of view.
    editor.set_view(Rect::from_min_size(pos2(0.0, 0.0), size), 1.0);
    let show = |editor: &mut BeuiTest<CanvasRoot>, pointer, selection| {
        let cursor = CanvasCursor {
            pointer,
            selection,
            caret: None,
            drawing: None,
        };
        let kinds = [
            (UserActive::ID, UserActive.encoded()),
            (CanvasCursor::ID, cursor.encoded()),
        ];
        let shown = kinds.map(|(kind, value)| PeerPresence {
            client: 6,
            seat: 6,
            kind,
            value,
        });
        editor.set_peers(None, shown.to_vec());
        editor.run();
    };
    let middle = |editor: &BeuiTest<CanvasRoot>, shape: Uuid| {
        let stage = editor.rect_of("infinite-canvas.canvas");
        let shape = editor.rect_of(&format!("infinite-canvas.entity.{shape}"));
        (shape.center() - stage.center()).length()
    };

    show(&mut editor, None, vec![far.id]);
    editor.click("editor.people.6");
    editor.settle();
    assert!(middle(&editor, far.id) < 1.0, "to what they selected");
    editor.snapshot("pressing_another_person_brings_them_into_view");

    show(&mut editor, Some(near.transform.center), vec![far.id]);
    editor.click("editor.people.6");
    editor.settle();
    assert!(middle(&editor, near.id) < 1.0, "to their pointer");

    show(&mut editor, None, Vec::new());
    let document = editor.document();
    let button = document.find_test_id("editor.people.6");
    let button = button.expect("they are still shown");
    let described = document.accessibility.get(&button);
    assert!(described.is_some_and(|described| described.is_disabled()));
    drop(document);

    editor.set_peers(None, Vec::new());
    editor.run();
    let bar = editor.document().find_test_id("editor.people");
    assert!(bar.is_none(), "the bar goes as the last of them leaves");
}
