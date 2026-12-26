use super::*;

/// What a hand does between two frames arrives as several events: a mouse that moved and turned
/// its wheel, each finger of two. The app takes all of it in one step: it steps as often as for one of
/// them alone.
#[test]
fn what_arrives_together_reaches_an_app_together() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    for _ in 0..40 {
        host.key("Enter");
    }
    host.run(&["clock", "stop"]);
    host.run(&["settle"]);
    // Where the editors stand is sent once it is still.
    host.pause(2_000);
    let (x, y, width, height) = host.place("#text.surface");
    let at = |right: f32, down: f32| {
        format!(
            "{:.0},{:.0}",
            x + width * 0.5 + right,
            y + height * 0.5 + down
        )
    };
    // How often the app stepped for what `act` sent, and how often the window drew for it.
    let steps = |host: &mut HostTest, act: &[&str]| {
        host.run(&["frames"]);
        host.run(act);
        let frames = host.run(&["frames"]);
        let count = |name| counted(&frames, name);
        (count("be3.text"), count("root passes"), frames)
    };
    let no_more = |what: &str, alone: (u64, u64, String), together: (u64, u64, String)| {
        let said = format!("{what}: alone\n{}\ntogether\n{}", alone.2, together.2);
        assert!(alone.0 > 0, "{said}");
        assert_eq!(together.1, alone.1, "as many frames, {said}");
        assert_eq!(together.0, alone.0, "as many steps, {said}");
    };
    host.run(&["wheel", &at(0.0, 0.0), "-3"]);
    let wheel = steps(&mut host, &["wheel", &at(0.0, 0.0), "-3"]);
    let both = steps(&mut host, &["wheel", &at(20.0, 10.0), "-3"]);
    no_more("the wheel turned, as the mouse moved", wheel, both);
    let first = |down: f32| format!("0={}", at(-40.0, down));
    let second = |down: f32| format!("1={}", at(40.0, down));
    host.run(&["touch", "down", &first(0.0), &second(0.0)]);
    host.run(&["touch", "move", &first(-30.0), &second(-30.0)]);
    let one = steps(&mut host, &["touch", "move", &first(-60.0)]);
    host.run(&["touch", "move", &second(-60.0)]);
    let both = steps(&mut host, &["touch", "move", &first(-90.0), &second(-90.0)]);
    no_more("a finger moved, and another with it", one, both);
    host.run(&["touch", "up"]);
    host.run(&["clock", "run"]);
    host.close();
}
