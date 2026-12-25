use super::*;

#[test]
fn the_desktop_shows_a_view_on_each_display_and_locks_them_all() {
    // With a second display beside its own, the root opens a window on it, at its size and
    // scale, which shows that display's view of the desktop shell; locked, each shows a lock
    // screen at its size.
    let mut host = HostTest::start(Options {
        desktop: true,
        displays: Some("1100x720,800x600@2"),
        ..Options::default()
    });
    let windows = host.run(&["windows"]);
    let further: Vec<&str> = windows
        .lines()
        .filter(|window| !window.contains(" main "))
        .collect();
    let [further] = further[..] else {
        panic!("one window beside the main one, on the second display: {windows}");
    };
    let further = further
        .split(' ')
        .nth(1)
        .expect("a window's number")
        .to_owned();
    host.record();
    host.paint_window(&further);
    host.snapshot("the_desktop_shows_a_view_on_each_display");
    host.key("super+l");
    host.run(&["settle"]);
    host.snapshot("the_desktop_locks_each_display");
    host.close();
}
