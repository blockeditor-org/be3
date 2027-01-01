use super::*;

#[test]
fn a_canvas_keeps_the_bar_its_menu_turned_off_through_a_restart_and_a_phones_menu_turns_it_on() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    host.click("#dock.editors.menu");
    host.click("#dock.editors.menu.dock.shown");
    host.wait("#dock.editors.menu.dock.show.zoom");
    host.snapshot("a_canvas_menu_lists_its_panes_and_tool_bars");
    host.click("#dock.editors.menu.dock.show.tools");
    host.gone("#infinite-canvas.dock");
    host.run(&["settle"]);

    host.restart();
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.gone("#infinite-canvas.dock");

    host.become_a_phone("390x844");
    host.pause(600);
    host.click("#dock.menu");
    host.wait_still("#sheet.handle");
    host.run(&["scroll", "#dock.menu.editor.share", "1500"]);
    host.wait_still("#dock.menu.dock.shown");
    host.click("#dock.menu.dock.shown");
    host.wait("#dock.menu.dock.show.tools");
    host.wait_still("#sheet.handle");
    host.snapshot("on_a_phone_a_canvas_menu_lists_its_panes_and_tool_bars");
    host.click("#dock.menu.dock.show.tools");
    host.wait("#infinite-canvas.dock");
    host.close();
}
