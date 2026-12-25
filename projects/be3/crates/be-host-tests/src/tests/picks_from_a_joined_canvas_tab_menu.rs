use super::*;

const MENU: &str = "#dock.editors.menu";
const INSPECTOR_MENU: &str = "#dock.joined:2/inspector.menu";

#[test]
fn picks_from_a_joined_canvas_tab_menu() {
    // A canvas in the workspace's editors' area joins its dock to the workspace's, and its menu
    // is its tab's. Under the root, a pick from that menu
    // (`shell-message.run-action`) reaches the canvas, as under be-host
    // (`the_canvas_menu_ticks_its_grid_and_profile_in_submenus`): picking the vector profile
    // ticks it in the menu of the canvas's Inspector tab.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.click(MENU);
    host.click(&format!("{MENU}.canvas.profile"));
    host.wait(&format!("{MENU}.canvas.profile.vector"));
    host.click(&format!("{MENU}.canvas.profile.vector"));
    host.gone(&format!("{MENU}.canvas.profile.vector"));
    // The canvas and its panels have the room of the whole area between them, so its inspector
    // has what it leaves out where there is little.
    host.wait("Shortcuts");
    host.click(INSPECTOR_MENU);
    host.click(&format!("{INSPECTOR_MENU}.canvas.profile"));
    host.wait(&format!("{INSPECTOR_MENU}.canvas.profile.vector"));
    host.snapshot("be_root_ticks_the_vector_profile_once_picked");
    host.close();
}
