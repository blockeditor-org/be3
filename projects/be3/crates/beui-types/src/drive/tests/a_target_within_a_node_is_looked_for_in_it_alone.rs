use super::*;
use crate::{pos2, vec2};

#[test]
fn a_target_within_a_node_is_looked_for_in_it_alone() {
    let line = |depth, role, label, id: Option<&str>, x| {
        let bounds = Rect::from_min_size(pos2(x, 0.0), vec2(10.0, 10.0));
        let description = Description {
            role,
            label,
            value: None,
            description: None,
            toggled: None,
            disabled: false,
            selected: false,
            focused: false,
            test_ids: id.map(str::to_owned).into_iter().collect(),
            bounds: Some(bounds),
            clip: bounds,
        };
        describe(depth, description, ())
    };
    let lines = [
        line(0, "Tree", None, Some("files"), 0.0),
        line(1, "TreeItem", Some("Plans"), Some("plans"), 1.0),
        line(0, "Tree", None, Some("page"), 2.0),
        line(1, "TreeItem", Some("Plans"), Some("plans"), 3.0),
        line(1, "TreeItem", Some("A > B"), None, 4.0),
        line(0, "TreeItem", Some("Trips"), None, 5.0),
        line(1, "Button", Some("New here"), None, 6.0),
        line(0, "Button", Some("New here"), None, 7.0),
    ];
    let left = |target: &str| crate::target::locate(target, &lines).map(|place| place.min.x);
    assert!(left("TreeItem \"Plans\"").is_err(), "it names two");
    assert_eq!(left("#files > TreeItem \"Plans\""), Ok(1.0));
    assert_eq!(left("#page > #plans"), Ok(3.0));
    assert_eq!(left("TreeItem \"A > B\""), Ok(4.0));
    assert!(left("#files > A > B").is_err());
    assert_eq!(left("TreeItem \"Trips\" > Button \"New here\""), Ok(6.0));

    let waits = |text| waited(&lines, text, None).is_some();
    assert!(waits("#page > TreeItem \"Plans\""));
    assert!(!waits("#files > TreeItem \"A"));
    assert!(!waits("#elsewhere > TreeItem \"Plans\""));
}
