use super::*;

#[test]
fn a_demo_tab_unlocked_from_its_grip_moves_beneath_the_demo_with_its_page() {
    let mut host = HostTest::start(Options::default());
    open_beui_demo(&mut host);
    let ids = host.run(&["ids"]);
    let grip = ids
        .split_whitespace()
        .map(|id| id.trim_start_matches('#'))
        .find(|id| id.starts_with("dock.grip.") && id.ends_with("/pages"))
        .map(|id| format!("#{id}"))
        .expect("the demo's pages pane has a grip in the workspace dock");
    host.run(&["click", &grip, "right"]);
    host.click("MenuItemCheckBox \"Locked\"");
    host.gone("MenuItemCheckBox \"Locked\"");
    let tab = host.place("Tab \"Docking\"");
    let (_, _, _, height) = host.place("#root.dock");
    let middle = height * 0.5;
    let below = format!("{:.0},{:.0}", tab.0 + 300.0, height - 6.0);
    host.run(&["drag", "Tab \"Docking\"", &below]);
    host.run(&["settle"]);
    // The panes glide into the layout the drop made on the stopped clock: the settle
    // spring (stiffness 500, damping ratio 0.75) swings a 600-point move past its place once and
    // lands within a quarter point in about half a second, so a second is twice that.
    host.pause(1000);
    let tab = host.place("Tab \"Docking\"");
    assert!(tab.1 > middle, "the unlocked tab moved beneath, to {tab:?}");
    host.wait("Tab \"Components\"");
    host.snapshot("a_demo_tab_unlocked_from_its_grip_moves_beneath_the_demo_with_its_page");
    host.close();
}
