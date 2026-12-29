use super::*;

/// The one shape on the canvas and where it is, if it is there.
fn shape(host: &mut HostTest) -> Option<(f32, f32, f32, f32)> {
    let tree = host.tree();
    let line = tree
        .lines()
        .find(|line| line.contains("#infinite-canvas.entity."))?;
    let id = line.split(' ').find(|word| word.starts_with('#'))?;
    Some(host.place(id))
}

/// So many fingers tap the canvas, below what is drawn on it.
fn tap(host: &mut HostTest, fingers: usize) {
    let down: Vec<String> = (0..fingers)
        .map(|finger| format!("{finger}={},600", 100 + 80 * finger))
        .collect();
    let mut words = vec!["touch", "down"];
    words.extend(down.iter().map(String::as_str));
    host.run(&words);
    host.run(&["touch", "up"]);
    host.run(&["settle"]);
}

/// The canvas's camera has the fingers, which its app hears called off.
#[test]
fn on_a_phone_two_fingers_that_tap_a_canvas_undo_and_three_redo() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    host.click("#infinite-canvas.dock.tool.Rectangle");
    host.run(&["drag", "640,340", "720,410"]);
    host.become_a_phone("390x844");
    host.run(&["settle"]);
    let drawn = shape(&mut host);
    assert!(drawn.is_some(), "a rectangle is drawn:\n{}", host.tree());
    tap(&mut host, 2);
    assert_eq!(shape(&mut host), None, "two fingers undo it");
    tap(&mut host, 3);
    assert_eq!(shape(&mut host), drawn, "three bring it back");

    // With touch off neither a pinch nor a tap does anything.
    host.run(&["pinch", "#infinite-canvas.canvas", "2"]);
    host.run(&["settle"]);
    let zoomed = shape(&mut host);
    assert_ne!(zoomed, drawn);
    host.run(&["find", "#infinite-canvas.dock.ignore-touch", "reveal"]);
    host.click("#infinite-canvas.dock.ignore-touch");
    host.wait("Button \"Ignore touch\" toggled=True");
    host.run(&["pinch", "#infinite-canvas.canvas", "0.5"]);
    host.run(&["settle"]);
    tap(&mut host, 2);
    assert_eq!(shape(&mut host), zoomed);
    host.close();
}
