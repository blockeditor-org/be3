use super::*;

/// Two fingers on a canvas with a rectangle selected and another beside it: landing one after the
/// other they move the canvas and leave the selection, and once the first drags what it pressed
/// the second does nothing, whichever of them lifts first.
#[test]
fn a_second_finger_pinches_a_canvas_only_before_the_first_drags() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    let stage = host.place("#infinite-canvas.canvas");
    let at = |x: f32, y: f32| (stage.0 + stage.2 * x, stage.1 + stage.3 * y);
    for x in [0.3, 0.6] {
        host.click("#infinite-canvas.dock.tool.Rectangle");
        host.run(&["drag", &point(at(x, 0.3)), &point(at(x + 0.12, 0.45))]);
        host.run(&["settle"]);
    }
    // A rectangle is empty until it is selected: the edge beside its middle handle is it.
    let (left, right, free) = (at(0.36, 0.37), at(0.63, 0.3), at(0.5, 0.7));
    host.run(&["click", &point(at(0.33, 0.3))]);
    host.run(&["settle"]);
    let drawn = shapes(&mut host);
    assert_eq!(drawn.len(), 2, "{}", host.tree());

    for pressed in [right, left] {
        let before = shapes(&mut host);
        down(&mut host, 0, pressed);
        down(&mut host, 1, free);
        host.run(&[
            "touch",
            "move",
            &format!("0={}", point(moved(pressed, 40.0))),
            &format!("1={}", point(moved(free, 40.0))),
        ]);
        host.run(&["touch", "up"]);
        host.run(&["settle"]);
        let after = shapes(&mut host);
        for (from, to) in before.iter().zip(&after) {
            assert!(
                near(moved(*from, 40.0), *to),
                "the canvas moved with both fingers: {before:?} to {after:?}"
            );
        }
        // Back, with the wheel's own way to move it.
        host.run(&["scroll", &point(free), "-40", "0"]);
        host.run(&["settle"]);
    }

    // The left one is still what is selected: it moves alone. Then a box from the free canvas.
    for first in [0, 1] {
        let before = shapes(&mut host);
        drag_beside_another(&mut host, before[0], free, first);
        let after = shapes(&mut host);
        assert!(
            near(moved(before[0], 60.0), after[0]) && near(before[1], after[1]),
            "the drag went on and nothing panned, finger {first} lifted first: {before:?} to {after:?}"
        );
    }
    host.click("#infinite-canvas.dock.tool.Box");
    let before = shapes(&mut host);
    drag_beside_another(&mut host, free, at(0.2, 0.8), 1);
    assert_eq!(shapes(&mut host), before, "a box pans nothing");
    host.close();
}

/// Drags `from` right with one finger, lands another at `beside` on the way and moves both on,
/// then lifts `first` before the other.
fn drag_beside_another(host: &mut HostTest, from: (f32, f32), beside: (f32, f32), first: u8) {
    down(host, 0, from);
    for by in [20.0, 40.0] {
        host.run(&["touch", "move", &format!("0={}", point(moved(from, by)))]);
    }
    down(host, 1, beside);
    host.run(&[
        "touch",
        "move",
        &format!("0={}", point(moved(from, 60.0))),
        &format!("1={}", point(moved(beside, 90.0))),
    ]);
    for finger in [first, 1 - first] {
        host.run(&["touch", "up", &finger.to_string()]);
    }
    host.run(&["settle"]);
}

fn down(host: &mut HostTest, finger: u8, place: (f32, f32)) {
    host.run(&["touch", "down", &format!("{finger}={}", point(place))]);
}

fn moved((x, y): (f32, f32), by: f32) -> (f32, f32) {
    (x + by, y)
}

fn near(one: (f32, f32), other: (f32, f32)) -> bool {
    (one.0 - other.0).abs() < 3.0 && (one.1 - other.1).abs() < 3.0
}

fn point((x, y): (f32, f32)) -> String {
    format!("{x:.0},{y:.0}")
}

/// The middle of each shape on the canvas, from the left.
fn shapes(host: &mut HostTest) -> Vec<(f32, f32)> {
    let mut shapes: Vec<_> = host
        .tree()
        .lines()
        .filter(|line| line.contains("#infinite-canvas.entity."))
        .filter_map(place_in)
        .map(middle)
        .collect();
    shapes.sort_by(|one, other| one.0.total_cmp(&other.0));
    shapes
}
