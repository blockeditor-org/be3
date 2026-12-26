use super::*;

/// More blocks takes the menu's place in the frame it is pressed, at the card's own size: its
/// app's view, and the popover its placer draws around it, are laid out at it at once.
#[test]
fn the_more_blocks_card_opens_at_its_size() {
    let mut host = HostTest::start(Options::default());
    open_add_to_my_files(&mut host);
    host.wait("#picker.more");
    host.run(&["step", "on"]);
    let menu = host.place("#picker.child");
    host.run(&["--no-settle", "click", "#picker.more"]);
    host.snapshot_unsettled("the_more_blocks_card_opens_at_its_size");
    let first = host.place("#picker.child");
    let field = host.place("#picker.search");
    assert!(
        first.2 > menu.2 && field.0 + field.2 < first.0 + first.2,
        "the first frame shows the card whole, {menu:?} to {first:?} around the search field {field:?}"
    );
    host.run(&["settle"]);
    assert_eq!(first, host.place("#picker.child"), "and it stays so");
    host.run(&["step", "off"]);
    host.key("Escape");
    host.close();
}
