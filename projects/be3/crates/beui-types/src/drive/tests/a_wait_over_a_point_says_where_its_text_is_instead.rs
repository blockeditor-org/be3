use super::*;
use crate::{pos2, vec2};

fn tab(x: f32) -> Line<()> {
    let bounds = Rect::from_min_size(pos2(x, 191.0), vec2(138.0, 28.0));
    let description = Description {
        role: "Tab",
        label: Some("Docking"),
        value: None,
        description: None,
        toggled: None,
        disabled: false,
        selected: false,
        focused: false,
        test_ids: vec!["dock.tab.2".to_owned()],
        bounds: Some(bounds),
        clip: bounds,
    };
    describe(0, description, ())
}

#[test]
fn a_wait_over_a_point_says_where_its_text_is_instead() {
    let lines = [tab(89.0)];
    let over = Some(pos2(267.0, 211.0));
    let why = |text, over, present| still_waiting(&lines, text, over, present);
    assert_eq!(
        why("#dock.tab.2", over, true),
        r##"the tree contains "#dock.tab.2", but not over 267,211: it is at 89,191 size 138x28"##
    );
    assert_eq!(
        still_waiting(&[tab(89.0), tab(400.0)], "Docking", over, true),
        "the tree contains \"Docking\", but not over 267,211: \
         it is at 89,191 size 138x28 and at 400,191 size 138x28"
    );
    assert_eq!(
        why("#dock.tab.3", over, true),
        r##"no line of the tree contains "#dock.tab.3""##
    );
    assert_eq!(
        why("Docking", Some(pos2(100.0, 200.0)), false),
        r#"a line of the tree still contains "Docking" over 100,200"#
    );
    assert_eq!(
        why("Docking", None, false),
        r#"a line of the tree still contains "Docking""#
    );
}
