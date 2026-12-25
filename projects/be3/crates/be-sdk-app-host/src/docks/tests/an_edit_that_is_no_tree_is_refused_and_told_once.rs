use super::*;
use be_sdk_api::DockEdit;

#[test]
fn an_edit_that_is_no_tree_is_refused_and_told_once() {
    let mut docks = nested();
    docks.take("shell");
    let before = docks.trees[&INNER].clone();
    let lost = DockMessage::Edit(DockInstanceEdit {
        instance: INNER,
        edit: DockEdit {
            against: 0,
            put: vec![
                node(
                    "six",
                    Some("pane"),
                    DockNodePlace::At(1),
                    DockNodeKind::Tab(DockTabHold::Locked),
                ),
                node(
                    "seven",
                    Some("nowhere"),
                    DockNodePlace::At(0),
                    DockNodeKind::Tab(DockTabHold::Locked),
                ),
            ],
            gone: Vec::new(),
        },
    });
    docks.heard("inner", vec![lost.clone(), lost]);
    let nodes = |tree: &HeldTree| tree.nodes().cloned().collect::<Vec<_>>();
    assert_eq!(nodes(&docks.trees[&INNER]), nodes(&before), "none of it is");
    assert_eq!(docks.refused.len(), 1, "it is said of the instance once");
    assert!(docks.take("shell").is_empty());
}
