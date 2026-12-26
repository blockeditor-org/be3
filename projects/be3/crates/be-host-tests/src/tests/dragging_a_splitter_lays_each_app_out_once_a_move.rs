use super::{an_idle_text_steps_the_root_once_a_frame::counted, *};

/// The texts beside each other are laid out at their new widths and the workspace that holds them
/// at the splitter's new place, each in one step, and painted in the next, in one frame of the
/// root's.
#[test]
fn dragging_a_splitter_lays_each_app_out_once_a_move() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    start_adding_to_my_files(&mut host, "Text");
    host.key("ctrl+a");
    host.type_text("Second");
    host.key("Enter");
    host.wait("Tab \"Second\"");
    let (x, y, width, height) = host.place("#text.surface");
    let edge = format!("{:.0},{:.0}", x + width * 0.95, y + height * 0.5);
    host.run(&["drag", "Tab \"Text\"", &edge]);
    host.run(&["clock", "stop"]);
    host.run(&["settle"]);
    // Where the editors stand is sent once it is still.
    host.pause(2_000);
    let (x, y, width, height) = host.place("#dock.splitter");
    let (x, y) = (x + width / 2.0, y + height / 2.0);
    let to = |moved: u32| format!("{:.0},{y:.0}", x - 10.0 * moved as f32);
    host.run(&["down", &to(0)]);
    host.run(&["move", &to(1)]);
    for moved in [2, 4, 6] {
        let (_, passes, _) =
            frames_until_settled(&mut host, |host| host.run(&["move", &to(moved)]));
        assert_eq!(passes, 1, "the root's frames of move {moved}");
        host.run(&["move", &to(moved + 1)]);
        let frames = host.run(&["frames"]);
        for app in ["be3.text", "be3.workspace-ui"] {
            assert_eq!(
                counted(&frames, app),
                2,
                "{app} on the move after {moved}:\n{frames}"
            );
        }
    }
    host.run(&["up"]);
    host.run(&["clock", "run"]);
    host.close();
}
