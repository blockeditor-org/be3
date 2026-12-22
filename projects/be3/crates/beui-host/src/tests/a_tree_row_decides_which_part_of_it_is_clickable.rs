use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{TreeApi, TreeItem, TreeRowHandle};

const MARGIN: f32 = 40.0;

#[test]
fn a_tree_row_decides_which_part_of_it_is_clickable() {
    let _root = crate::reactive::RootScope::new();
    let chosen = create_signal::<Vec<usize>>(Vec::new());
    let tree = NodeRef::new();
    let document = build_node(move || {
        let item = |key: usize| TreeItem {
            label: format!("row {key}"),
            depth: 0,
            expandable: false,
            expanded: false,
        };
        view! {
            <unstyled::Tree
                parts={styled::Movement::Settle.spring()}
                @node_ref=&tree
                keys={vec![0usize, 1]}
                item
                selected=None
                on_select={move |key: usize| chosen.update(|chosen| chosen.push(key))}
                on_expand={move |_: (usize, bool)| {}}
            >|handle: TreeRowHandle<usize>| {
                let TreeRowHandle { key, select, .. } = handle;
                let press = beui::styled::Press::new().on_click(select);
                view! {
                    <List direction=Direction::Horizontal align=Align::Center spacing=0.0>
                        <ListItem length=MARGIN>
                            <Frame />
                        </ListItem>
                        <ListItem grow=1.0>
                            <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                                <Text @test_id={format!("name.{key}")}>{format!("row {key}")}</Text>
                            </Interactive>
                        </ListItem>
                    </List>
                }
            }</unstyled::Tree>
        }
    });

    let tree = tree.get();
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let name = harness.document().find_test_id("name.0").expect("the name");
    let row = harness.rect(name);

    harness.click(Pos2::new(row.left() - MARGIN / 2.0, row.center().y));
    harness.frame(Vec::new());

    assert!(
        chosen.with_untracked(|chosen| chosen.is_empty()),
        "the margin the row left outside its own catcher must not select it"
    );
    assert_eq!(
        harness.document().api::<TreeApi<usize>>(tree).focused(),
        Some(0),
        "pressing anywhere in the row still moves the tree's focus to it"
    );

    harness.click(row.center());
    harness.frame(Vec::new());

    assert_eq!(
        chosen.get_untracked(),
        [0],
        "the part the row made clickable selects"
    );
}
