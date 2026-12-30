use super::*;
use be_sdk_beui::beui::TouchPhase;

#[test]
fn tapping_a_text_after_its_neighbour_does_not_open_it() {
    let mut above = card();
    above.shape = CanvasShape::Text;
    above.text = "Above".into();
    above.set_transform(CanvasTransform::new(
        CanvasPoint::default(),
        CanvasPoint::new(180.0, 30.0),
        0.0,
    ));
    let mut below = above.clone();
    below.id = Uuid::from_u128(2);
    below.text = "Below".into();
    below.center_at(CanvasPoint::new(below.transform().center.x, 34.0));
    let mut editor = phone(&[above.clone(), below.clone()]);
    let tap = |editor: &mut BeuiTest<CanvasRoot>, id: Uuid| {
        let at = editor.rect_of(&format!("infinite-canvas.entity.{id}"));
        editor.fingers(TouchPhase::Start, &[(1, at.center())]);
        editor.fingers(TouchPhase::End, &[(1, at.center())]);
    };
    tap(&mut editor, above.id);
    tap(&mut editor, below.id);
    assert_eq!(edited_text(&editor), None, "each is tapped once");
    tap(&mut editor, below.id);
    assert!(edited_text(&editor).is_some(), "the second is tapped again");
}
