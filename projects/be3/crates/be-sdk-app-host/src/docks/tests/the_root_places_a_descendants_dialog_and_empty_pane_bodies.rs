use super::*;
use be_sdk_api::{DockDialog, Vec2};

#[test]
fn the_root_places_a_descendants_dialog_and_empty_pane_bodies() {
    let mut docks = nested();
    let mut inner = inner();
    inner.dialogs.push(DockDialog {
        tab: path(&[], 6),
        parent: path(&[], 5),
        title: "Dialog".to_owned(),
        glyph: String::new(),
        size: Vec2 { x: 200.0, y: 100.0 },
        modal: false,
        dismiss_on_outside_press: false,
        notice: None,
        closable: true,
    });
    docks.heard("inner", vec![declare(INNER, Some(inner))]);
    let mut pane = pane();
    if let DockNodeKind::Stack(stack) = &mut pane.kind {
        stack.keep = true;
        stack.empty = Some(7);
    }
    let mut owned = OwnedTree::default();
    owned.change(tree(&INNER_TABS), Vec::new()).unwrap();
    docks.heard(
        "inner",
        vec![edits(&mut owned, INNER, vec![pane], Vec::new())],
    );
    host(&mut docks, DockHold::Hosted(hosted_by_root()));

    for (tab, what) in [(6, "the dialog's body"), (7, "the empty pane's body")] {
        assert_eq!(
            docks.resolve(ROOT, ViewId::MAIN, &path(&[OUTER_CHILD, INNER_CHILD], tab)),
            Some((INNER_BLOCK, tab)),
            "{what} is no tab of the layout but is placed"
        );
    }
    assert_eq!(
        docks.resolve(ROOT, ViewId::MAIN, &path(&[OUTER_CHILD, INNER_CHILD], 8)),
        None
    );
    let delivered = docks
        .delivered
        .get(&(ROOT, OUTER_CHILD))
        .expect("the root heard its child");
    let dialog = delivered
        .dialog(&path(&[INNER_CHILD], 6))
        .expect("the dialog is spliced through the child that declared it");
    assert_eq!(dialog.parent, path(&[INNER_CHILD], 5));
}
