use super::*;
use beui::Key;

#[test]
fn the_launcher_sample_narrows_its_programs_as_a_name_is_typed() {
    let mut test = alone(WIDE, Page::Overlays);
    test.click("demo.launcher.open");
    test.frame(Vec::new());
    assert!(test.shown("launcher.item.files"));
    assert!(test.shown("launcher.item.terminal"));
    test.snapshot("launcher");

    test.frame(vec![Input::Text("te".to_owned())]);
    test.frame(Vec::new());
    assert!(test.shown("launcher.item.text"));
    assert!(test.shown("launcher.item.terminal"));
    assert!(!test.shown("launcher.item.files"));
    test.snapshot("launcher_filtered");

    let press = |key: Key| {
        [true, false].map(|pressed| {
            Input::Key(beui::Keystroke {
                key: Some(key),
                pressed,
                ..Default::default()
            })
        })
    };
    test.frame(vec![Input::Text("zz".to_owned())]);
    test.frame(Vec::new());
    test.snapshot("launcher_matching_nothing");

    for key in [Key::Backspace, Key::Backspace, Key::Enter] {
        test.frame(press(key).to_vec());
        test.frame(Vec::new());
    }
    assert!(!test.shown("launcher"), "launching closes the launcher");
}
