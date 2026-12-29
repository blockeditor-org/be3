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
    let (all, tools) = (before.ink(whole), before.ink(bar));
    assert!(tools > 0, "the bar's tools show");
    let frame = |host: &mut HostTest, step: &[&str]| {
        host.run(&[&["--no-settle"], step].concat());
        let shown = Shot::of(host, 390.0).ink(whole);
        assert!(
            shown + tools / 2 > all,
            "{step:?}: {shown} of {all} pixels are drawn on, {tools} of them the bar's"
        );
    };
    let (x, y) = (grip.0 + grip.2 / 2.0, grip.1 + grip.3 / 2.0);
    frame(&mut host, &["touch", "down", &format!("0={x},{y}")]);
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
