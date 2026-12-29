use super::*;

#[test]
fn a_joined_docks_own_bar_is_lent_to_its_first_tab_and_comes_back_as_its_own() {
    let child = ChildId(9);
    let prefix = dock_prefix("nested", Uuid::from_bytes([9; 16]));
    let mut inner = child_declaration();
    inner.bars.push(DockBar {
        tab: DockTabPath::own(6),
        key: "apps".into(),
        kind: "desktop/apps".to_owned(),
        owner: None,
        placement: DockBarPlacement::Beside(DockBarEdge {
            edge: DockEdge::Bottom,
            align: DockAlign::Center,
        }),
        size: Vec2 { x: 40.0, y: 40.0 },
        direction: crate::DockDirection::Horizontal,
        open: false,
        pane: None,
        display: None,
    });
    assert_eq!(
        inner.validate_own(),
        Ok(()),
        "a dock declares a bar of its own with no owner"
    );
    let mut spliced = declaration();
    assert_eq!(
        spliced.splice(3, child, &prefix, &inner, Some(DockTabPath::own(4))),
        true
    );
    assert_eq!(spliced.validate(), Ok(()));
    let bar = DockTabPath::own(6).through(child);
    let side = DockTabPath::own(4).through(child);
    assert_eq!(
        spliced.bar(&bar).map(|bar| bar.owner.as_ref()),
        Some(Some(&side)),
        "the root gives it to the first tab of the group that joined"
    );

    let hosted = hosted(
        &spliced,
        vec![DockPlacedBar {
            bar,
            owner: Some(side),
            placement: DockBarPlacement::Beside(DockBarEdge {
                edge: DockEdge::Top,
                align: DockAlign::Center,
            }),
            hidden: false,
            pane: None,
            home: None,
            display: None,
        }],
    );
    let mut part = hosted
        .child(child)
        .expect("the child's part of what the root hosts");
    part.own_dock_bars(&inner);
    assert_eq!(
        part.arranged.bars,
        [DockPlacedBar {
            bar: DockTabPath::own(6),
            owner: None,
            placement: DockBarPlacement::Beside(DockBarEdge {
                edge: DockEdge::Top,
                align: DockAlign::Center,
            }),
            hidden: false,
            pane: None,
            home: None,
            display: None,
        }],
        "the child hears it back as its dock's own"
    );
    assert_eq!(part.validate(), Ok(()));
}
