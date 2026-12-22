use super::*;
use be_sdk_api::shell_types::DockedTab;

#[test]
fn a_tab_two_levels_down_is_its_owners_view() {
    let docks = nested();
    let view = |tab| {
        let tab = DockedTab {
            child: OUTER_CHILD,
            tab,
        };
        docks
            .tab_view(ROOT, tab)
            .map(|(app, view)| (app.to_owned(), view.instance, view.view))
    };

    assert_eq!(
        view(path(&[INNER_CHILD], 5)),
        Some(("inner".to_owned(), INNER, ViewId(5))),
        "where a command picked from its menu runs"
    );
    assert_eq!(
        view(path(&[], 1)),
        Some(("outer".to_owned(), OUTER, ViewId(1)))
    );
}
