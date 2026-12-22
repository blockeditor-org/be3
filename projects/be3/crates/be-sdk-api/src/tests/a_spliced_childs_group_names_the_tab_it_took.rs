use super::*;

#[test]
fn a_spliced_childs_group_names_the_tab_it_took() {
    let child = ChildId(9);
    let prefix = dock_prefix("nested", [9; 16]);
    let mut spliced = declaration();
    let host_title = spliced
        .tab(&DockTabPath::own(3))
        .map(|tab| tab.title.clone())
        .expect("the outer dock declares the tab");
    assert_eq!(
        spliced.splice(3, child, &prefix, &child_declaration()),
        Ok(true)
    );
    let nodes = spliced.tree.nest().unwrap();
    let groups = nodes.groups();
    let group = groups
        .iter()
        .find(|group| group.child == Some(child))
        .expect("the child's dock is a group in place of the tab");
    let host = group
        .host
        .as_ref()
        .expect("the group names the tab it took");
    assert_eq!(
        spliced.tab(host).map(|tab| tab.title.clone()),
        Some(host_title),
        "which the dock still describes"
    );
}
