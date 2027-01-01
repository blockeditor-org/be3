use super::*;

#[test]
fn the_mode_dock_switches_the_profile() {
    let mut editor = editor(&[]).with_top_bar();
    let profile =
        |editor: &BeuiTest<CanvasRoot>| editor.content::<CanvasContent>(None).root().profile;
    assert!(!editor.shown("infinite-canvas.mode"), "it starts hidden");
    editor.pick_menu("dock.show.mode");
    editor.run();
    let canvas = editor.rect_of("infinite-canvas.canvas");
    let mode = editor.rect_of("infinite-canvas.mode");
    assert!(
        mode.left() - canvas.left() < 24.0 && mode.top() - canvas.top() < 24.0,
        "the mode dock sits in the top-left corner, at {mode:?} in {canvas:?}"
    );
    let zoom = editor.rect_of("editor.zoom_bar");
    assert!(
        mode.right() < zoom.left(),
        "the mode dock keeps clear of the zoom pill"
    );
    assert!(pressed(&editor, "infinite-canvas.mode.prototyping"));
    assert!(!pressed(&editor, "infinite-canvas.mode.raster"));
    assert!(!editor.shown("infinite-canvas.dock.tool.pencil"));

    editor.click("infinite-canvas.mode.raster");
    assert_eq!(profile(&editor), CanvasProfile::Raster);
    assert!(pressed(&editor, "infinite-canvas.mode.raster"));
    assert!(!pressed(&editor, "infinite-canvas.mode.prototyping"));
    assert!(editor.shown("infinite-canvas.dock.tool.pencil"));
    assert!(
        !editor.shown("infinite-canvas.dock.tool.Rectangle"),
        "the raster profile draws with pixel tools"
    );
    assert!(
        editor.shown("infinite-canvas.raster"),
        "and has its own panel"
    );
    assert!(editor.menu_entry("canvas.profile.raster").enabled);
    editor.snapshot("the_mode_dock_switches_the_profile");

    editor.click("infinite-canvas.mode.vector");
    assert_eq!(profile(&editor), CanvasProfile::Vector);
    assert!(editor.shown("infinite-canvas.selection"));
    assert!(!editor.shown("infinite-canvas.raster"));

    editor.pick_menu("canvas.profile.raster");
    editor.run();
    assert!(
        pressed(&editor, "infinite-canvas.mode.raster"),
        "the dock follows the Profile menu"
    );

    let mut phone = phone(&[]);
    phone.run_action("dock.show.mode");
    phone.run();
    let mode = phone.rect_of("infinite-canvas.mode");
    let zoom = phone.rect_of("editor.zoom_bar");
    assert!(
        mode.right() < zoom.left(),
        "a phone has room for both, at {mode:?} and {zoom:?}"
    );
    phone.click("infinite-canvas.mode.raster");
    assert_eq!(profile(&phone), CanvasProfile::Raster);
    assert!(phone.shown("infinite-canvas.dock.tool.pencil"));
}
