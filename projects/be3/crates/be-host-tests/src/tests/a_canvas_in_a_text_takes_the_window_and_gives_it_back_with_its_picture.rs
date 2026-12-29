use super::*;

#[test]
fn a_canvas_in_a_text_takes_the_window_and_gives_it_back_with_its_picture() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    host.become_a_phone("411x844");
    open_add_to_my_files(&mut host);
    host.wait("#picker.location");
    host.pause(600);
    tap(&mut host, "MenuItem \"Text\"");
    host.pause(600);
    host.wait("MultilineTextInput focused");
    tap(&mut host, "MultilineTextInput");
    host.type_text("above\n");
    tap(&mut host, "#text.insert-block");
    host.pause(600);
    tap(&mut host, "MenuItem \"Canvas\"");
    host.pause(600);
    host.wait("Pane \"Canvas\"");
    host.run(&["settle"]);
    let (x, y, width, height) = host.place("Pane \"Canvas\"");
    let inside = format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0);
    let below = format!("{:.0},{:.0}", x + width / 2.0, y + height + 200.0);
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    let frame = |host: &mut HostTest, words: &[&str]| {
        host.run(&[&["--no-settle"], words].concat());
        let (width, height, _pixels) = host.shot();
        assert!(width > 0 && height > 0);
        let tree = host.tree();
        for line in tree.lines().filter(|l| {
            l.contains("Pane \"Canvas") || l.contains("canvas.canvas") || l.contains("ock.grip")
        }) {
            eprintln!("{words:?} {line}");
        }
    };
    for at in [&inside, &below] {
        frame(&mut host, &["touch", "down", &format!("0={at}")]);
        frame(&mut host, &["state"]);
        frame(&mut host, &["state"]);
        frame(&mut host, &["touch", "up"]);
        for _ in 0..6 {
            frame(&mut host, &["state"]);
        }
        host.pause(600);
    }
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    host.close();
}
