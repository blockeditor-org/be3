use super::*;

/// On a phone on its side a tool bar docked along the edge with the camera's cutout floats beside the
/// cutout, and the page is drawn on beneath both.
#[test]
fn on_a_phone_on_its_side_a_bar_is_clear_of_the_cutout_and_the_page_beneath_it() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    let (x, y, width, height) = host.place("#infinite-canvas.canvas");
    host.click("#infinite-canvas.dock.tool.Ellipse");
    let at = |across: f32, down: f32| format!("{:.0},{:.0}", x + width * across, y + height * down);
    host.run(&["drag", &at(0.05, 0.2), &at(0.6, 0.8)]);
    host.click("#infinite-canvas.dock.grip");
    host.click("#grip.dock.bar.beside.left");
    host.run(&["settle"]);
    host.restart_on_a_phone_on_its_side("#infinite-canvas.canvas");
    host.pause(900);
    host.run(&["settle"]);
    assert_eq!(
        host.place("#infinite-canvas.canvas"),
        (0.0, 0.0, 844.0, 390.0),
        "all of the screen"
    );
    let bar = host.place("GenericContainer #infinite-canvas.dock at");
    assert_eq!(bar.0, 48.0, "beside the cutout, {bar:?}");
    assert!(
        bar.1 + bar.3 <= 390.0 - 24.0,
        "above the gesture bar, {bar:?}"
    );
    host.snapshot("on_a_phone_on_its_side_a_bar_is_clear_of_the_cutout");
    host.close();
}
