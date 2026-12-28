use super::*;

/// The block picker's sheet takes the place of the New menu's, which stands until it shows: the
/// page under both is as dark as under one. It is judged as an e-paper panel would show it, in a
/// theme that dims.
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
    host.settles_at_once("the New menu opening", |host| tap(host, NEW));
    host.settles_at_once("the block picker opening", |host| {
        tap(host, NEW_IN_MY_FILES);
    });
    host.close();
}
