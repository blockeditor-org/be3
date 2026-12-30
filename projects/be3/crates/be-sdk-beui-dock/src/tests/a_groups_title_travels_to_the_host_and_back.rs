use super::*;
use beui::dock::DockDeclaredGroup;

#[test]
fn a_groups_title_travels_to_the_host_and_back() {
    let group = DockSpecEntry::Group {
        key: "notes".to_owned(),
        kind: DockGroupKind::Pinned,
        root: Box::new(DockSpecNode::Pane(pane("inner", vec![tab(5)]))),
    };
    let main = DockSpecNode::Pane(pane("main", vec![group]));
    let mut declaration = declaration(main, vec![declared(5, "Five")]);
    declaration.groups.push(DockDeclaredGroup {
        key: "notes".to_owned(),
        title: "Notes".to_owned(),
    });
    let looks = looks(&declaration);
    let trees = [child_tree(1, &[], 0, &declaration)];
    let (mut paths, mut names) = Default::default();
    let mut trees = Trees::new(&trees, &looks, &mut paths, &mut names);
    assert_eq!(
        trees.titles(&looks),
        [("notes".to_owned(), "Notes".to_owned())]
    );
    assert_eq!(
        trees.belongs(&looks),
        [(TabId::new(1), "notes".to_owned())],
        "nor is the group each tab may go back into forgotten"
    );
}
