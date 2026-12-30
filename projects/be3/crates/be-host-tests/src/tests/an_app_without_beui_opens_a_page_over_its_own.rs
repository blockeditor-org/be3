use super::*;

/// It asks for one as it asks for any block, and is there again as the person goes back.
#[test]
fn an_app_without_beui_opens_a_page_over_its_own() {
    let mut host = HostTest::start(Options::default());
    open_triangle(&mut host, "Shape");
    host.key("o");
    host.wait("SearchInput \"Search Shape\"");
    host.gone("Image \"Triangle\"");
    assert_eq!(host.count("Tab \"Shape\""), 1, "both lie in one tab");
    host.click("#dock.editors.back");
    host.wait("Image \"Triangle\"");
    host.gone("SearchInput \"Search Shape\"");
    host.close();
}
