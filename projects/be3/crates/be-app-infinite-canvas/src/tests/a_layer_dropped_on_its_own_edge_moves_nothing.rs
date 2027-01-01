use super::*;
use be_sdk_beui::beui::pos2;

/// Held over either of its edges, or its neighbour's nearest, it has nowhere to go: no row parts.
#[test]
fn a_layer_dropped_on_its_own_edge_moves_nothing() {
    let ids = [1, 2, 3, 4].map(Uuid::from_u128);
    let slabs = ids.map(|id| slab(id.as_u128(), CanvasPoint::default()));
    let mut editor = vector_editor(&slabs);
    let rows = |editor: &BeuiTest<CanvasRoot>| ids.map(|id| layer(editor, id));
    let resting = rows(&editor);
    let before = entities(&editor);
    let own = resting[1];
    editor.down(own.center(), PointerButton::Primary);
    editor.hover(own.center() + Vec2::new(0.0, 8.0));
    for at in [own.bottom() - 2.0, own.top() + 2.0] {
        editor.hover(pos2(own.center().x, at));
        editor.settle();
        let now = rows(&editor);
        for other in [0, 2, 3] {
            assert_eq!(now[other], resting[other], "at {at}, row {other}");
        }
    }
    let at = pos2(own.center().x, own.bottom() - 2.0);
    editor.hover(at);
    editor.up(at, PointerButton::Primary);
    editor.settle();
    assert_eq!(entities(&editor), before);
}
