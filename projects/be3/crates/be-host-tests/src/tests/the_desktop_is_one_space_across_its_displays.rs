use super::*;

/// The desktop over two displays, driven through each display's own window as its platform would:
/// a window dragged from one to the other, what the second's shows of the pointer and the
/// keyboard, a file dropped on it, and a toolbar carried to another edge there.
#[test]
fn the_desktop_is_one_space_across_its_displays() {
    let mut host = HostTest::start(Options {
        desktop: true,
        displays: Some("1100x720,800x600@2"),
        ..Options::default()
    });
    let windows = host.run(&["windows"]);
    let second = windows
        .lines()
        .find(|window| !window.contains(" main "))
        .and_then(|window| window.split(' ').nth(1))
        .unwrap_or_else(|| panic!("a window on the second display: {windows}"))
        .to_owned();
    // The first display's Apps button, both displays' bars having one.
    host.click("52,700");
    host.run(&["settle"]);
    host.click("#desktop.apps.sessions.new");
    host.run(&["settle"]);
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    let tree = host.tree();
    let grip = tree
        .split_whitespace()
        .rfind(|word| word.starts_with("#dock.window.grip."))
        .expect("the new session opens in a window with a grip")
        .to_owned();

    // Held across onto the second display, which its own input says.
    host.run(&["down", &grip]);
    host.run(&["move", "1000,200"]);
    host.run(&["move", "300,150", "in", &second]);
    host.run(&["up", "in", &second]);
    host.run(&["settle"]);
    host.pause(1000);
    let holds = |(x, y, width, height): (f32, f32, f32, f32), at: (f32, f32)| {
        x <= at.0 && at.0 <= x + width && y <= at.1 && at.1 <= y + height
    };
    // The root's dock is described in each display's window, in its points.
    let held = host.place(&grip);
    assert!(
        holds(held, (300.0, 150.0)),
        "the window's grip is where the pointer let go of it on the second display: {held:?}"
    );

    // Its chip is on that display's bar, not the first's.
    let tree = host.tree();
    let chip = tree
        .find("#desktop.windows.block.")
        .expect("the window has a chip");
    let second_bar = tree
        .rfind("#desktop.windows ")
        .expect("the second display's bar");
    assert!(chip > second_bar, "{tree}");

    // What the second display's window shows of the pointer and the keyboard is its own.
    let state = host.run(&["state", "in", &second]);
    assert!(state.contains("cursor Grab"), "over the grip: {state}");
    assert!(host.run(&["state"]).contains("cursor Default"));
    let point = |(x, y, width, height): (f32, f32, f32, f32)| {
        format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0)
    };
    // The window is as wide as that display, which has the files behind a button.
    let tree = host.tree();
    let files = tree
        .split_whitespace()
        .find(|word| word.starts_with("#dock.") && word.ends_with(".beside"))
        .expect("the window's bar has a button for the files");
    let files = host.place(files);
    host.run(&["click", &point(files), "in", &second]);
    host.run(&["settle"]);
    let search = host.place("#file-tree.search");
    host.run(&["click", &point(search), "in", &second]);
    host.run(&["settle"]);
    let state = host.run(&["state", "in", &second]);
    assert!(state.contains("asks for an input method"), "{state}");
    let state = host.run(&["state"]);
    assert!(!state.contains("asks for an input method"), "{state}");

    // A press on the page puts the search away, and another the files.
    for page in ["760,400", "700,400"] {
        host.run(&["click", page, "in", &second]);
        host.run(&["settle"]);
    }

    // A file dragged from outside over the second display's window lands on what shows there.
    let folder = std::env::temp_dir().join(format!("be3-dropped-there-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the test makes a folder for the image it drops");
    let file = folder.join("Red.png");
    std::fs::write(&file, PNG).expect("the test writes the image it drops");
    host.run(&["grab", &file.to_string_lossy(), "in", &second]);
    host.run(&["drop", "700,400", "in", &second]);
    host.run(&["settle"]);
    let landed: Vec<[f32; 4]> = cards(&mut host)
        .into_iter()
        .map(|(_, place)| place)
        .collect();
    let [[left, top, ..]] = landed[..] else {
        panic!("the image lands on the canvas under the pointer: {landed:?}");
    };
    assert!(left < 700.0 && top < 400.0, "at {landed:?}");

    // The second display's toolbar carried up its left edge to the top lies over that display's
    // corner while it is held, and stays there let go.
    let tree = host.tree();
    let toolbar = tree
        .lines()
        .filter(|line| line.contains("#dock.bar.") && line.contains(".grip at 4,5"))
        .find_map(|line| line.split_whitespace().find(|word| word.starts_with('#')))
        .expect("the second display's Apps button is in a toolbar with a grip")
        .to_owned();
    host.run(&["down", "19,580", "in", &second]);
    for at in ["40,500", "100,300", "120,60"] {
        host.run(&["move", at, "in", &second]);
    }
    host.pause(1000);
    let held = host.place(&toolbar);
    assert!(held.0 < 30.0 && held.1 < 30.0, "{held:?}");
    host.run(&["up", "in", &second]);
    host.run(&["settle"]);
    assert_eq!(host.place(&toolbar), held);

    // And a window held from the second back onto the first, now drawn on both.
    host.run(&["down", "300,150", "in", &second]);
    host.run(&["move", "10,150", "in", &second]);
    host.run(&["move", "1000,300"]);
    host.run(&["up"]);
    host.run(&["settle"]);
    host.pause(1000);
    let back = host.place(&grip);
    // Most of it is still on the second display, which describes it whole, in its own points.
    let let_go = (1000.0 - 1100.0, 300.0);
    assert!(holds(back, let_go), "back on the first: {back:?}");
    host.paint_window(&second);
    host.snapshot("the_desktop_is_one_space_across_its_displays");

    // So the menu of its chip there sends it to the first.
    let tree = host.tree();
    let chip = tree
        .split_whitespace()
        .find(|word| word.starts_with("#desktop.windows.block."))
        .expect("the window has a chip")
        .to_owned();
    let at = point(host.place(&chip));
    host.run(&["click", &at, "right", "in", &second]);
    host.run(&["settle"]);
    let first = point(host.place(&format!("{chip}.display.0")));
    host.run(&["click", &first, "in", &second]);
    host.run(&["settle"]);
    let sent = host.place(&grip);
    assert!(sent.0 < 900.0, "all of it on the first: {sent:?}");
    host.close();
    let _ = std::fs::remove_dir_all(&folder);
}
