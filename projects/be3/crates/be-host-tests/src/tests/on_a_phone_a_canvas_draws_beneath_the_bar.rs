use super::*;

/// A canvas runs on beneath the floating bar, to the top of the window.
#[test]
fn on_a_phone_a_canvas_draws_beneath_the_bar() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.run(&["resize", "390x844"]);
    host.wait("#dock.stack");
    let (_, y, _, height) = host.place("#infinite-canvas.canvas");
    assert_eq!((y, height), (0.0, 844.0), "it fills the window");
    host.close();
}
