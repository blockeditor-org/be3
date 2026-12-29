use super::*;
use crate::{DockAlign, DockBarEdge};

fn barred() -> DockDeclaration {
    let mut declaration = child_declaration();
    declaration.bars.push(DockBar {
        tab: DockTabPath::own(7),
        key: "tools".into(),
        kind: "canvas/tools".to_owned(),
        owner: Some(DockTabPath::own(4)),
        placement: DockBarPlacement::Over(DockBarEdge {
            edge: DockEdge::Top,
            align: DockAlign::Center,
        }),
        size: Vec2 { x: 200.0, y: 32.0 },
        direction: crate::DockDirection::Horizontal,
        open: false,
        pane: None,
        display: None,
    });
    declaration
}

#[test]
fn a_childs_bar_splices_in_and_splits_back_out() {
    let child = ChildId(9);
    let prefix = dock_prefix("nested", Uuid::from_bytes([9; 16]));
    let inner = barred();
    assert_eq!(inner.validate_own(), Ok(()));
    assert!(inner.shows_body(&DockTabPath::own(7)));
    round_trips(&inner);

    let mut orphaned = barred();
    orphaned.bars[0].owner = Some(DockTabPath::own(5));
    assert_eq!(orphaned.validate(), Err(DecodeError::MalformedPayload));
    let mut clashing = barred();
    clashing.bars[0].key = "side-tab".into();
    assert_eq!(clashing.validate(), Err(DecodeError::MalformedPayload));

    let mut spliced = declaration();
    assert_eq!(spliced.splice(3, child, &prefix, &inner, None), true);
    assert_eq!(spliced.validate(), Ok(()));
    let side = DockTabPath::own(4).through(child);
    let tools = DockTabPath::own(7).through(child);
    let bar = spliced.bar(&tools).expect("the child's bar is spliced in");
    assert_eq!(bar.key, format!("{prefix}/tools"));
    assert_eq!(bar.owner.as_ref(), Some(&side));

    let placed = |bar, owner| DockPlacedBar {
        bar,
        owner: Some(owner),
        placement: DockBarPlacement::Window(DockBarWindow {
            edge: DockEdge::Left,
            origin: Pos2::new(40.0, 60.0),
        }),
        hidden: false,
        pane: None,
        home: None,
        display: None,
    };
    let hosted = hosted(&spliced, vec![placed(tools.clone(), side)]);
    round_trips(&hosted);
    assert_eq!(hosted.validate(), Ok(()));

    assert!(hosted.own(&[(child, 3)]).arranged.bars.is_empty());
    let part = hosted.child(child).unwrap();
    let own = placed(DockTabPath::own(7), DockTabPath::own(4));
    assert_eq!(part.arranged.bars, [own]);
    let asked = DockRequest::Arrange(part.arranged).through(child);
    let DockRequest::Arrange(asked) = asked else {
        panic!("it is asked through its owner as it was");
    };
    assert_eq!(asked.bars, hosted.arranged.bars);
}
