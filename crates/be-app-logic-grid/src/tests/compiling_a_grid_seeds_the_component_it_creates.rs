use super::*;
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::Modifiers;
use be_type_logic_grid::CompiledLogicContent;

#[test]
fn compiling_a_grid_seeds_the_component_it_creates() {
    let mut editor = editor();
    editor.key(Key::Four, Modifiers::NONE);
    editor.key(Key::One, Modifiers::NONE);
    let point = canvas_point(&editor, Vec2::new(30.0, 30.0));
    editor.click(point);

    editor.click("logic-grid.compile");

    let seeded = editor.seeded();
    let component = seeded
        .iter()
        .find(|seeded| seeded.content_type == CompiledLogicContent::CONTENT_TYPE)
        .expect("compiling seeds the new component's program");
    let program = CompiledLogicContent::decode(&component.content.bytes)
        .unwrap()
        .root()
        .compiled
        .expect("the seeded component holds a program");
    assert!(program.size().width > 0);
    assert!(program.calls().is_empty());
    assert_eq!(
        editor
            .store()
            .block(component.block)
            .and_then(|info| info.parent),
        Some(be_sdk_beui::BlockParent::Unfiled),
        "nobody chose a place for the component, so it goes to Unfiled"
    );
}
