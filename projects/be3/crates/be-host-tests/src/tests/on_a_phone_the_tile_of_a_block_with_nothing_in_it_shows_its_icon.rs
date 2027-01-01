use super::*;

/// A picture of a block with nothing in it would leave its tile blank.
#[test]
fn on_a_phone_the_tile_of_a_block_with_nothing_in_it_shows_its_icon() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    for kind in ["Checklist", "Database", "Text", "Canvas"] {
        add_to_my_files(&mut host, kind);
    }
    host.restart_on_a_phone("#dock.back");
    host.click("#dock.back");
    host.pause(600);
    goes_into(&mut host, "My files");
    let large = files_view(&mut host, "display.large-icons");
    host.pause(600);
    host.click(&large);
    host.pause(600);
    host.run(&["settle"]);
    host.run(&["settle"]);
    host.snapshot("on_a_phone_the_tiles_of_blocks_with_nothing_in_them");
    host.close();
}
