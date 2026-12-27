use super::*;

/// The stack takes in what a stroke adds while it is drawn, which the canvas shows in its next
/// frame rather than in one more of the frame under way.
#[test]
fn a_pen_drawing_on_a_canvas_has_its_app_draw_once_a_frame() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    let stage = host.place("#infinite-canvas.canvas");
    let at = |x: f32, y: f32| format!("{:.0},{:.0}", stage.0 + stage.2 * x, stage.1 + stage.3 * y);
    host.click("#infinite-canvas.dock.tool.Pen");
    host.run(&["clock", "stop"]);
    host.run(&["settle"]);
    host.pause(2_000);
    host.run(&["pen", "down", &at(0.2, 0.4)]);
    host.run(&["pen", "move", &at(0.25, 0.4), "0.5"]);
    host.run(&["frames"]);
    host.run(&["pen", "move", &at(0.7, 0.5), "0.5", "40"]);
    let frames = host.run(&["frames"]);
    assert!(
        counted(&frames, "window") >= 40,
        "each move has a frame:\n{frames}"
    );
    assert_eq!(
        counted(&frames, "app rounds"),
        counted(&frames, "root passes"),
        "each step of the root asks its apps for one frame:\n{frames}"
    );
    host.run(&["pen", "up"]);
    host.run(&["pen", "leave"]);
    host.run(&["clock", "run"]);
    host.close();
}
