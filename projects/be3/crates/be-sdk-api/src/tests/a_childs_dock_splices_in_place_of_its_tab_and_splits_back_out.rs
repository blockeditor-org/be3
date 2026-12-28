use super::*;
use crate::{DockCalled, DockPlacedWindow, DockWindowPlace};

#[test]
fn a_childs_dock_splices_in_place_of_its_tab_and_splits_back_out() {
    let child = ChildId(9);
    let prefix = dock_prefix("nested", Uuid::from_bytes([9; 16]));
    let side = DockTabPath::own(4).through(child);
    let mut spliced = declaration();
    assert_eq!(
        spliced.splice(3, child, &prefix, &child_declaration(), None),
        true
    );
    assert_eq!(spliced.validate(), Ok(()));
    let took = DockTabPath::own(3);
    assert!(
        spliced.tab(&took).is_some(),
        "the tab is still described, for the group to stand for"
    );
    assert_eq!(
        spliced.tab(&side).map(|tab| tab.key.clone()),
        Some(format!("{prefix}/side-tab"))
    );

    let area = DockHostedArea {
        display: 0,
        name: "left".to_owned(),
        rect: Rect::from_min_size(be_lib_geometry::Pos2::ZERO, Vec2::new(300.0, 200.0)),
    };
    let placed = |tab: DockTabPath| DockPlacedWindow {
        tab,
        place: DockWindowPlace::Hidden,
    };
    let second = DockTabPath::own(5).through(child);
    let hosted = DockHosted {
        focused: Some(side.clone()),
        visible: vec![DockTabPath::own(2), side.clone()],
        areas: vec![area.clone()],
        windows: vec![placed(side.clone()), placed(second)],
        called: Some(DockCalled {
            tab: side.clone(),
            count: 2,
        }),
        ..hosted(&spliced, Vec::new())
    };
    let own = hosted.own(&[(child, 3)]);
    assert_eq!(own.visible, [DockTabPath::own(2)]);
    assert_eq!(own.focused, Some(DockTabPath::own(3)));
    assert_eq!(
        own.areas,
        [area],
        "the dock hosted itself hears its free area"
    );
    assert_eq!(
        own.windows,
        [placed(DockTabPath::own(3))],
        "a window of the child's tabs is one of the tab hosting it, once"
    );
    assert_eq!(
        own.called.map(|called| called.tab),
        Some(DockTabPath::own(3))
    );

    let inner = hosted.child(child).unwrap();
    assert_eq!(inner.tabs, [DockTabPath::own(4)]);
    assert_eq!(inner.visible, [DockTabPath::own(4)]);
    assert_eq!(inner.focused, Some(DockTabPath::own(4)));
    assert_eq!(inner.areas, [], "a dock joined to a tab hears none");
    assert_eq!(inner.windows, [], "nor where the window it is in goes");
    assert_eq!(
        inner.called,
        Some(DockCalled {
            tab: DockTabPath::own(4),
            count: 2,
        })
    );

    assert_eq!(
        DockRequest::Show(DockTabPath::own(4)).through(child),
        DockRequest::Show(side.clone())
    );
    assert_eq!(
        DockRequest::PlaceWindow(placed(DockTabPath::own(4))).through(child),
        DockRequest::PlaceWindow(placed(side))
    );
}
