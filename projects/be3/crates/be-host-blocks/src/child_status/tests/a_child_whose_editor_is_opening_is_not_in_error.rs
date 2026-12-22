use super::*;

/// A child no editor shows yet, as a slide or a side panel is at first: its placer shows that it
/// is loading, and what went wrong only once something did.
#[test]
fn a_child_whose_editor_is_opening_is_not_in_error() {
    let status = |error: Option<&str>| {
        let child = ShownChild {
            shown_in: None,
            error: error.map(str::to_owned),
            ..shown_in(1, 3, 4)
        };
        let facts = ChildFacts::<crate::instance_host::InstanceHost> {
            shown: None,
            will_show: None,
            creation: None,
            by_shell: false,
            desktop: false,
        };
        child_status((1, 2, 10), &child, facts)
    };
    let opening = status(None);
    assert!(!opening.available);
    assert_eq!(opening.error, None);
    let refused = status(Some("no app opens this block"));
    assert!(!refused.available);
    assert_eq!(refused.error.as_deref(), Some("no app opens this block"));
}
