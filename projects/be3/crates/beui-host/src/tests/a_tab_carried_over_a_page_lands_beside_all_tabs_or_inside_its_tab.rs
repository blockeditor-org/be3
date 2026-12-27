use super::*;

#[test]
fn a_tab_carried_over_a_page_lands_beside_all_tabs_or_inside_its_tab() {
    for several in [false, true] {
        for side in SIDES {
            let page = |docks: &Docks| match several {
                false => docks.content(3),
                true => docks.content(3).union(docks.content(4)),
            };
            let docks = lands(several, "Beside all tabs", |docks| {
                in_from(page(docks), side, 10.0)
            });
            let (landed, beside) = (docks.content(2), page(&docks));
            match side {
                Side::Left => assert!(landed.right() <= beside.left()),
                Side::Right => assert!(landed.left() >= beside.right()),
                Side::Above => assert!(landed.bottom() <= beside.top()),
                Side::Below => assert!(landed.top() >= beside.bottom()),
            }

            let docks = lands(several, "In this tab, beside Tab 3", |docks| {
                in_from(docks.content(3), side, DEEP)
            });
            let (landed, beside) = (docks.content(2), docks.content(3));
            let across = |rect: Rect| match side {
                Side::Left | Side::Right => (rect.top(), rect.bottom()),
                Side::Above | Side::Below => (rect.left(), rect.right()),
            };
            assert_eq!(across(landed), across(beside));
            assert!(
                landed.top() > 60.0,
                "under the tab's own row and its pane's"
            );
        }
    }
    let docks = lands(false, "Group with Tab 3", |docks| docks.content(3).center());
    assert!(
        docks.content(2).top() > 60.0,
        "in the tab, in its pane's row"
    );
}
