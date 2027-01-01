use super::*;

#[test]
fn the_add_menu_fits_a_short_window_and_scrolls_inside_itself() {
    let mut host = HostTest::start(Options::default());
    host.run(&["resize", "1100x290"]);
    open_add_to_my_files(&mut host);
    host.wait("#picker.page");
    let (_, y, _, height) = host.place("#picker.name");
    assert!(
        y >= 0.0 && y + height <= 290.0,
        "the menu starts inside the window"
    );
    assert!(
        host.shown("Button \"More kinds")
            && host
                .tree()
                .lines()
                .any(|line| line.contains("Button \"More kinds") && line.contains("offscreen")),
        "the rows that do not fit wait below, inside the menu's own scroll"
    );
    host.snapshot("the_add_menu_fits_a_short_window_and_scrolls_inside_itself");
    let (x, y, width, height) = host.place("#picker.child");
    // Over the kinds, beneath the name.
    let inside = format!("{:.0},{:.0}", x + width / 2.0, y + height - 20.0);
    host.run(&["wheel", &inside, "40"]);
    host.run(&["settle"]);
    assert!(
        host.tree()
            .lines()
            .any(|line| line.contains("Button \"More kinds") && !line.contains("offscreen")),
        "scrolling the menu brings them up"
    );
    host.key("Escape");
    host.gone("#picker.page");
    host.close();
}
