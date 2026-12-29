use super::*;

const BAR: &str = "#infinite-canvas.dock";

/// A tool bar carried by its grip to an edge it lies along the other way turns in the frame that
/// shows its picture turned, though its app draws that late (`present late`), and so it does as it
/// is dropped in the middle: no frame cuts its tools off.
#[test]
fn a_tool_bar_carried_to_another_edge_turns_with_its_picture() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.wait(BAR);
    host.become_a_phone("390x844");
    host.run(&["settle"]);
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    let grip = host.place("#infinite-canvas.dock.grip");
    let bar = host.place(BAR);
    let whole = (0.0, 0.0, 390.0, 844.0);
    let before = Shot::of(&mut host, 390.0);
    let (mut held, tools) = (before.ink(whole), before.ink(bar));
    assert!(tools > 0, "the bar's tools show");
    let (x, y) = (grip.0 + grip.2 / 2.0, grip.1 + grip.3 / 2.0);
    host.run(&["--no-settle", "touch", "down", &format!("0={x},{y}")]);
    let moved = |to| ["--no-settle", "touch", "move", to].to_vec();
    let mut steps = ["0=25,780", "0=195,790", "0=195,640"].map(moved).to_vec();
    steps.push(vec!["--no-settle", "touch", "up"]);
    for step in steps {
        host.run(&step);
        // Each frame until it stands: as the bar was, or as it goes, whatever else either covers.
        let shown: Vec<usize> = (0..10)
            .map(|_| Shot::of(&mut host, 390.0).ink(whole))
            .collect();
        let stands = shown[shown.len() - 1];
        let least = held.min(stands) - tools / 2;
        assert!(
            shown.iter().all(|shown| *shown > least),
            "{step:?}: from {held} pixels drawn on, {tools} of them the bar's: {shown:?}"
        );
        held = stands;
    }
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    host.close();
}
