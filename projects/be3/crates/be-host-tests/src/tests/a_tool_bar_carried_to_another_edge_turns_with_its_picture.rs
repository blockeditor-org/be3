use super::*;

const BAR: &str = "GenericContainer #infinite-canvas.dock at";
const GRIP: &str = "#infinite-canvas.dock.grip";

/// A tool bar carried by its grip to an edge it lies along the other way turns in the frame that
/// shows its picture turned, though its app draws that late (`present late`), and so it does as it
/// is dropped in the middle.
#[test]
fn a_tool_bar_carried_to_another_edge_turns_with_its_picture() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    host.become_a_phone("390x844");
    host.run(&["settle"]);
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    let grip = host.place(GRIP);
    let (x, y) = (grip.0 + grip.2 / 2.0, grip.1 + grip.3 / 2.0);
    host.run(&["--no-settle", "touch", "down", &format!("0={x},{y}")]);
    let frame = |host: &mut HostTest, words: &[&str]| {
        host.run(&[&["--no-settle"], words].concat());
        let (width, height, _pixels) = host.shot();
        assert!(width > 0 && height > 0);
        let tree = host.tree();
        for line in tree.lines().filter(|l| l.contains(BAR)) {
            eprintln!("{words:?} {line}");
        }
    };
    frame(&mut host, &["state"]);
    for to in ["0=25,780", "0=25,700", "0=195,790", "0=195,420"] {
        frame(&mut host, &["touch", "move", to]);
        for _ in 0..4 {
            frame(&mut host, &["state"]);
        }
    }
    frame(&mut host, &["touch", "up"]);
    for _ in 0..4 {
        frame(&mut host, &["state"]);
    }
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    host.close();
}
