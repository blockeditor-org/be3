use be_wasm_root_testing::FILES;

use super::*;

/// Files dragged over a panel are over the root's window it shows. Dragged on to where no panel
/// is, still over the host's window, they have left it.
#[test]
fn files_dragged_off_a_panel_in_space_are_no_longer_over_its_window() {
    let mut host = HostTest::root(
        be_wasm_root_testing::ENTRY,
        Options {
            gpu: true,
            space: Some(be_host_root::BE_SPACE),
            ..Options::default()
        },
    );
    host.run(&["settle"]);
    host.run(&["move", "550,360"]);
    host.run(&["grab", "Red.png"]);
    host.wait(&format!("{FILES}hovered"));
    assert!(!host.shown(&format!("{FILES}cancelled")));
    host.run(&["move", "2,2"]);
    host.wait(&format!("{FILES}cancelled"));
    host.run(&["move", "550,360"]);
    host.run(&["ungrab"]);
    host.run(&["settle"]);
    let said = |host: &mut HostTest, what: &str| host.count(&format!("{FILES}{what}"));
    assert_eq!(said(&mut host, "hovered"), 2, "they came back");
    assert_eq!(said(&mut host, "cancelled"), 2, "and left the window");
    host.close();
}
