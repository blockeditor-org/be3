use super::*;
use be_sdk_beui::beui::{Modifiers, TouchPhase};

#[test]
fn what_is_folded_away_in_the_layers_panel_stays_selected() {
    let mut frame = frame(
        9,
        CanvasPoint::new(-160.0, 0.0),
        CanvasPoint::new(140.0, 160.0),
    );
    frame.center_at(CanvasPoint::new(-160.0, 0.0));
    let [mut held, one, two, three] = [(1, -160.0), (2, 0.0), (3, 100.0), (4, 200.0)]
        .map(|(id, x)| slab(id, CanvasPoint::new(x, 0.0)));
    held.name_holder(frame.id);
    let ids = [&held, &one, &two, &three].map(|slab| slab.id);
    let mut editor = open_sized(
        &vector([frame.clone(), held, one, two, three]),
        false,
        &[],
        Some(Vec2::new(900.0, 1400.0)),
    );
    let selected = |editor: &BeuiTest<CanvasRoot>| editor.label("infinite-canvas.selection");
    let click = |editor: &mut BeuiTest<CanvasRoot>, id: Uuid, held: Modifiers| {
        editor.hold_modifiers(held);
        editor.click(layer(editor, id).center());
        editor.hold_modifiers(Modifiers::NONE);
        editor.label("infinite-canvas.selection")
    };
    let folded = format!("infinite-canvas.entity.{}", ids[0]);
    editor.click(format!("infinite-canvas.layer.{}.chevron", frame.id));
    editor.settle();

    click(&mut editor, ids[1], Modifiers::NONE);
    assert_eq!(
        click(&mut editor, ids[2], Modifiers::SHIFT),
        "2 objects selected"
    );
    assert_eq!(
        click(&mut editor, ids[3], Modifiers::SHIFT),
        "3 objects selected",
        "on from the first"
    );

    let row = layer(&editor, ids[1]).center();
    editor.fingers(TouchPhase::Start, &[(1, row)]);
    editor.advance(std::time::Duration::from_secs(1));
    editor.run();
    editor.fingers(TouchPhase::End, &[(1, row)]);
    editor.settle();
    editor.click(&folded[..]);
    editor.settle();
    assert_eq!(selected(&editor), "Rectangle selected");

    assert_eq!(
        click(&mut editor, ids[2], Modifiers::CTRL),
        "2 objects selected"
    );
    let below = layer(&editor, ids[1]);
    editor.drag(
        layer(&editor, ids[2]).center(),
        below.center() + Vec2::new(0.0, below.height() / 4.0),
    );
    editor.settle();
    let all: Vec<Uuid> = entities(&editor).iter().map(|held| held.id).collect();
    assert_eq!(all, [frame.id, ids[0], ids[2], ids[1], ids[3]]);
    assert_eq!(holders(&editor, ids), [None; 4]);
}
