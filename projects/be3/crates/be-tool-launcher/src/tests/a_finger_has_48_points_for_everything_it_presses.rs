use beui::accesskit::{Action, Role};

use super::*;

const LEAST: f32 = 48.0;

#[test]
fn a_finger_has_48_points_for_everything_it_presses() {
    let mut phone = Phone::start(PHONE, |network, android| {
        network.answer(OPEN, 200, some_pull_requests());
        network.deploy("two", &[(APP_APK, b"new"), (LAUNCHER_APK, b"new")]);
        android.hold(App::Host.package(), b"old");
        android.hold(App::Launcher.package(), b"old");
    });
    let mut small = small(&mut phone);
    phone.test.tap("launcher.pull_request.412");
    phone.test.settle();
    small.extend(self::small(&mut phone));
    assert!(small.is_empty(), "\n{}", small.join("\n"));
}

fn small(phone: &mut Phone) -> Vec<String> {
    let heights = phone.test.finger_heights();
    let view = phone.test.document().accessibility_view();
    let view = view.expect("an accessibility tree");
    let said = heights.into_iter().filter_map(|(pressed, height)| {
        let node = view.get(&view.id_of(pressed))?;
        // A link is as tall as the line of text it is in.
        let pressed = node.supports_action(Action::Click) && node.role() != Role::Link;
        (pressed && height + 1.0 < LEAST)
            .then(|| format!("{:?} {:?} has {height} points", node.role(), node.label()))
    });
    said.collect()
}
