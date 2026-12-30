use super::*;

/// A picture of a block has no background, so a text's drawn in the dark theme, light on
/// nothing, is not shown on a light page: the tile has one of its own drawn, and in the dark theme
/// again the one kept.
#[test]
fn a_texts_picture_is_read_in_a_light_theme_and_a_dark_one() {
    let mut host = HostTest::start(Options {
        // A thumbnail is a texture.
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("# Bread, milk and eggs");
    host.run(&["settle"]);
    host.synced();
    host.click("Button \"Close tab\"");
    host.gone("#text.surface");
    host.click("TreeItem \"My files\"");
    host.wait("#file-tree.view");
    host.click("#file-tree.view");
    host.click("#file-tree.display.large-icons");
    host.run(&["settle"]);
    host.run(&["settle"]);
    host.snapshot("a_texts_picture_in_the_dark_theme");

    turn_light(&mut host);
    host.snapshot("a_texts_picture_in_a_light_theme");
    host.close();
}

fn turn_light(host: &mut HostTest) {
    host.key("ctrl+shift+p");
    host.wait("#root.palette.search");
    host.type_text("theme");
    host.run(&["settle"]);
    host.click("#root.palette.item.host/host.theme");
    host.gone("#root.palette.search");
    // The toast that tells of it goes.
    host.pause(10_000);
    host.run(&["settle"]);
}
