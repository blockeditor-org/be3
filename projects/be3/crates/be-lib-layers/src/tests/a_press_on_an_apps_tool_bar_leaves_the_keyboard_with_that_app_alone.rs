use super::*;

#[test]
fn a_press_on_an_apps_tool_bar_leaves_the_keyboard_with_that_app_alone() {
    let text = layer(1, pos2(0.0, 0.0), (200, 200));
    let mut bar = layer(2, pos2(0.0, 100.0), (200, 80));
    bar.surface = Surface::Screen {
        instance: 1,
        surface: 1,
    };
    let other = layer(3, pos2(200.0, 0.0), (200, 200));
    let mut layers = window(vec![text, bar, other]);
    let areas = PressAreas {
        claims: Vec::new(),
        keeps_focus: vec![rect(0.0, 0.0, 200.0, 40.0)],
    };
    layers.areas.insert(LayerId(2), areas);
    let (on_bar, below) = (pos2(10.0, 110.0), pos2(10.0, 130.0));
    let takes = |at, focused| layers.takes_focus(LayerId(2), at, focused);
    assert!(!takes(on_bar, Some(LayerId(1))), "the app's text keeps it");
    assert!(takes(below, Some(LayerId(1))), "beside the bar it moves");
    assert!(
        takes(on_bar, Some(LayerId(3))),
        "another app's text loses it"
    );
    assert!(takes(on_bar, None), "the app gets it if nothing has it");
}
