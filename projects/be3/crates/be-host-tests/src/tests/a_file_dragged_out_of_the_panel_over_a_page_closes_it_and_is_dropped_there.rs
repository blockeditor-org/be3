use super::*;

/// Carries the row `name` out of the panel to `to`, by the mouse or, held first, by a finger.
fn carries_out(host: &mut HostTest, finger: bool, name: &str, to: (f32, f32)) {
    host.click("#dock.editors.beside");
    host.wait("#dock.over");
    host.wait("#file-tree.tools.menu");
    host.pause(600);
    let (left, top, _, height) = host.place(&format!("#file-tree.files > TreeItem \"{name}\""));
    let (x, y) = (left + 90.0, top + height / 2.0);
    let does = |host: &mut HostTest, what: &str, x: f32, y: f32| {
        let at = format!("{x},{y}");
        match finger {
            true => host.run(&["touch", what, &at]),
            false => host.run(&[what, &at]),
        };
    };
    does(host, "down", x, y);
    if finger {
        host.pause(800);
    }
    for step in 1..=6 {
        let share = step as f32 / 6.0;
        does(host, "move", x + (to.0 - x) * share, y + (to.1 - y) * share);
    }
    host.wait("#root.carried");
    host.gone("#dock.over");
    host.pause(300);
    match finger {
        true => host.run(&["touch", "up"]),
        false => host.run(&["up"]),
    };
    host.pause(1000);
    host.gone("#root.carried");
}

/// The panel is what a row of it is carried in, and closes while that goes on.
#[test]
fn a_file_dragged_out_of_the_panel_over_a_page_closes_it_and_is_dropped_there() {
    for finger in [false, true] {
        let mut host = HostTest::start(Options::default());
        goes_into(&mut host, "My files");
        for name in ["Plans", "Trips"] {
            makes_a_folder(&mut host, name);
        }
        for name in ["First", "Second"] {
            adds(&mut host, "My files", name);
        }
        host.click("Tab \"My files\"");
        host.wait("SearchInput \"Search My files\"");
        glide(&mut host);
        if finger {
            host.become_a_phone("820x720");
        } else {
            host.run(&["resize", "820x720"]);
        }
        host.wait("#dock.editors.beside");
        glide(&mut host);

        // The page is all of the width now, so the row of the folder there is found by itself.
        let plans = host.place("TreeItem \"Plans\"");
        let onto = (plans.0 + plans.2 - 120.0, plans.1 + plans.3 / 2.0);
        carries_out(&mut host, finger, "First", onto);
        host.wait("TreeItem \"Plans\" description=\"1 item\"");

        let tab = host.place("Tab \"My files\"");
        let last = host.place("Tab \"Second\"");
        let along = (last.0 + last.2 + 60.0, tab.1 + tab.3 / 2.0);
        carries_out(&mut host, finger, "Trips", along);
        host.wait("Tab \"Trips\"");
        host.close();
    }
}
