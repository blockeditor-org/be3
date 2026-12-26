use super::*;

#[test]
fn a_child_placed_in_a_dock_tabs_body_joins_its_placers_dock() {
    // Editor 1 places a block in the bodies of its dock's tabs 3 and 4, and a card on its canvas.
    let mut tabbed = placed(rect((0.0, 0.0), (300.0, 200.0)), ChildMode::Live);
    tabbed.docks = Some(3);
    let mut again = tabbed.clone();
    (again.child, again.docks) = (ChildId(9), Some(4));
    let mut card = placed(rect((10.0, 10.0), (60.0, 60.0)), ChildMode::Passive);
    card.child = ChildId(8);
    let placements = [ChildPlacements {
        instance: EditorInstanceId(1),
        view: ViewId::MAIN,
        children: vec![tabbed, card, again],
        occluders: Vec::new(),
        after: None,
    }];
    let docked = docked_children(&placements);
    let children = &docked[&EditorInstanceId(1)];
    assert_eq!(children.len(), 2);
    assert_eq!((children[0].child, children[0].tab), (ChildId(7), 3));
    assert_eq!((children[1].child, children[1].tab), (ChildId(9), 4));

    // Its docks then ask each child, once an editor of its own shows the block, for its frame
    // docked, however often a settle says which editor is whose.
    let mut docks = Docks::default();
    docks.register(EditorInstanceId(1), &app_key(5), None);
    let instance = EditorInstanceId(1);
    let settle = |docks: &mut Docks| {
        for (editor, child) in [(2, 7), (3, 9)] {
            let child = ChildId(child);
            let of = DockChild { instance, child };
            docks.register(EditorInstanceId(editor), &app_key(6), Some(of));
        }
    };
    settle(&mut docks);
    docks.placed(EditorInstanceId(1), children, None);
    for _ in 0..2 {
        settle(&mut docks);
        assert!(docks.docked(EditorInstanceId(2)));
        assert!(docks.docked(EditorInstanceId(3)));
    }
    assert!(!docks.docked(EditorInstanceId(1)));
}
