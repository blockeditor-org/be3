use super::*;
use be_sdk_beui::beui::Vec2;

#[test]
fn the_layers_panel_selects_reorders_and_hides() {
    let shapes: Vec<CanvasEntity> = (1..=3)
        .map(|index| {
            let mut shape = card();
            shape.id = Uuid::from_u128(index);
            shape.center_at(CanvasPoint::new(index as f32 * 60.0 - 120.0, 0.0));
            shape
        })
        .collect();
    let [back, middle, front] = [shapes[0].id, shapes[1].id, shapes[2].id];
    let mut editor = vector_editor(&shapes);
    let row = |editor: &BeuiTest<CanvasRoot>, id: Uuid| {
        editor.rect_of(&format!("infinite-canvas.layer.{id}.row"))
    };
    assert!(
        row(&editor, front).top() < row(&editor, middle).top()
            && row(&editor, middle).top() < row(&editor, back).top(),
        "the frontmost layer is listed first"
    );

    editor.click(format!("infinite-canvas.layer.{back}.row"));
    assert_eq!(
        editor.label("infinite-canvas.selection"),
        "Rectangle selected"
    );
    editor.click("infinite-canvas.selection-bar.delete");
    assert_eq!(
        order(&editor),
        vec![middle, front],
        "clicking a layer selected that object"
    );

    let dragged = row(&editor, middle).center();
    let onto = row(&editor, front);
    editor.drag(dragged, onto.center() - Vec2::new(0.0, onto.height() / 4.0));
    editor.settle();
    assert_eq!(
        order(&editor),
        vec![front, middle],
        "carrying a layer above another puts it in front"
    );

    editor.click(format!("infinite-canvas.layer.{front}.visibility"));
    let hidden: Vec<_> = entities(&editor)
        .into_iter()
        .filter(|entity| entity.hidden)
        .map(|entity| entity.id)
        .collect();
    assert_eq!(hidden, vec![front], "the eye hides just its layer");
    editor.snapshot("the_layers_panel_selects_reorders_and_hides");
    let mut said = |id: Uuid| {
        editor.click(row(&editor, id).center());
        let document = editor.document();
        let focused = document.focus_ancestry();
        let row = document.accessibility.get(&focused[0]);
        row.expect("the row").description().map(str::to_owned)
    };
    assert_eq!(said(front).as_deref(), Some("Hidden"));
    assert_eq!(said(middle), None);
}

fn order(editor: &BeuiTest<CanvasRoot>) -> Vec<Uuid> {
    entities(editor)
        .into_iter()
        .map(|entity| entity.id)
        .collect()
}
