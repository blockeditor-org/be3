use super::*;
use be_sdk_beui::beui::{Key, Modifiers};

#[test]
fn the_layers_panel_folds_what_a_thing_holds_and_shows_the_selected_one_there() {
    let mut frame = frame(
        9,
        CanvasPoint::new(0.0, 0.0),
        CanvasPoint::new(400.0, 160.0),
    );
    frame.center_at(CanvasPoint::default());
    let mut group = group();
    group.id = Uuid::from_u128(8);
    group.name_holder(frame.id);
    let mut slabs =
        [(1, -160.0), (2, 0.0), (3, 160.0)].map(|(id, x)| slab(id, CanvasPoint::new(x, 0.0)));
    slabs[0].name_holder(group.id);
    slabs[1].name_holder(group.id);
    slabs[2].name_holder(frame.id);
    let [first, second, beside] = slabs.clone().map(|slab| slab.id);
    let mut all = vec![frame.clone(), group.clone()];
    all.extend(slabs);
    let mut editor = vector_editor(&all);
    let folded = |editor: &BeuiTest<CanvasRoot>, id: Uuid| {
        !editor.shown(&format!("infinite-canvas.layer.{id}.row"))
    };
    let selected = |editor: &BeuiTest<CanvasRoot>| editor.label("infinite-canvas.selection");
    let at = editor
        .rect_of(&format!("infinite-canvas.entity.{first}"))
        .center();

    editor.click(format!("infinite-canvas.layer.{}.chevron", group.id));
    editor.settle();
    assert!(folded(&editor, first) && !folded(&editor, beside));
    editor.click(format!("infinite-canvas.layer.{}.chevron", frame.id));
    editor.settle();
    assert!(folded(&editor, group.id) && folded(&editor, beside));

    editor.click(at);
    assert_eq!(selected(&editor), "Group · 2 objects");
    editor.click("infinite-canvas.layers.reveal");
    editor.settle();
    assert!(!folded(&editor, group.id), "the frame is unfolded for it");
    editor.click(format!("infinite-canvas.layer.{}.chevron", group.id));
    editor.settle();

    editor.click(layer(&editor, second).center());
    assert_eq!(
        selected(&editor),
        "Rectangle selected",
        "itself, not its group"
    );
    editor.click(at);
    assert_eq!(
        selected(&editor),
        "Rectangle selected",
        "its group is entered"
    );
    editor.snapshot("the_layers_panel_folds_what_a_thing_holds_and_shows_the_selected_one_there");

    editor.double_click(at);
    editor.type_text("Named");
    editor.key(Key::Escape, Modifiers::NONE);
    let row = editor.label(&format!("infinite-canvas.layer.{first}.row"));
    assert!(row.starts_with("Named"), "{row}");

    editor.hold_modifiers(Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    });
    editor.click(layer(&editor, beside).center());
    editor.hold_modifiers(Modifiers::NONE);
    assert_eq!(
        selected(&editor),
        "2 objects selected",
        "its group, with the one beside that"
    );
    editor.key(Key::Delete, Modifiers::NONE);
    let left: Vec<Uuid> = entities(&editor).iter().map(|held| held.id).collect();
    assert_eq!(left, [frame.id]);
}
