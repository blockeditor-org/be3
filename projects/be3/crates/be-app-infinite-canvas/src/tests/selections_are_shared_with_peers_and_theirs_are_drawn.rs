use super::*;
use crate::presence::CanvasCursor;
use be_sdk_beui::PeerPresence;
use be_sdk_beui::be_block_content::presence::{PresenceKind, UserActive};
use be_type_infinite_canvas::CanvasColor;

#[test]
fn selections_are_shared_with_peers_and_theirs_are_drawn() {
    let mut rectangle = entity(Uuid::from_u128(1));
    rectangle.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(180.0, 120.0),
        0.0,
    ));
    rectangle.style.fill = CanvasFill::Solid;
    rectangle.style.fill_color = CanvasColor::Rgba {
        red: 60,
        green: 110,
        blue: 90,
        alpha: 255,
    };
    let mut editor = editor(std::slice::from_ref(&rectangle));
    editor.presence_visible(true);
    editor.run();

    editor.click(format!("infinite-canvas.entity.{}", rectangle.id));

    let shown = editor.take_shown_presence();
    let cursor: CanvasCursor = shown
        .iter()
        .rev()
        .find(|shown| shown.kind == CanvasCursor::ID)
        .and_then(|shown| CanvasCursor::decoded(shown.value.as_ref()?))
        .expect("the canvas shows its cursor to its peers");
    assert_eq!(cursor.selection, [rectangle.id]);

    let theirs = CanvasCursor {
        pointer: Some(CanvasPoint::new(40.0, 30.0)),
        selection: vec![rectangle.id],
        caret: None,
        drawing: None,
    };
    editor.set_peers(
        None,
        // Purple, by their number.
        vec![
            PeerPresence {
                client: 6,
                seat: 6,
                kind: UserActive::ID,
                value: UserActive.encoded(),
            },
            PeerPresence {
                client: 6,
                seat: 6,
                kind: CanvasCursor::ID,
                value: theirs.encoded(),
            },
        ],
    );
    editor.run();

    editor.snapshot("selections_are_shared_with_peers_and_theirs_are_drawn");
}
