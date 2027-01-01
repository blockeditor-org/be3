use super::*;

/// The block picker's sheet takes the place of a row's menu, which stands until it shows and goes in
/// the same frame, though it is the higher of them: the page under both is as dark as under one. It
/// is judged as an e-paper panel would show it, in a theme that dims.
#[test]
fn a_sheet_taking_anothers_place_dims_the_page_once() {
    let mut host = epaper(None);
    open_settings(&mut host);
    host.click("#settings.display");
    host.click("#display.theme");
    host.click("ListBoxOption \"Light\"");
    host.wait("Theme now applies on");
    host.click("Button \"Close tab\"");
    host.gone("#display.theme");
    host.gone("Theme now applies on");
    let menu = row_menu(&mut host, "My files");
    host.settles_at_once("the row's menu opening", |host| tap(host, &menu));
    host.settles_at_once("the rest of its rows showing", |host| {
        tap(host, "#file-tree.more");
    });
    host.settles_at_once("the block picker opening", |host| {
        tap(host, "#file-tree.add");
    });
    host.close();
}
