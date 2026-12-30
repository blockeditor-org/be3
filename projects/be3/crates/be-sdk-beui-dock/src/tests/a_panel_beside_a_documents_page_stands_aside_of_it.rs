use super::*;
use crate::tree::stands_aside;

const PLACED: ChildId = ChildId(9);

fn beside(first: DockSpecPane, second: DockSpecPane) -> DockDeclaration {
    let tabs = [&first, &second].into_iter().flat_map(|pane| &pane.entries);
    let tabs = tabs.filter_map(|entry| match entry {
        DockSpecEntry::Tab(tab) => Some(declared(tab.value(), &tab.value().to_string())),
        DockSpecEntry::Group { .. } => None,
    });
    let tabs = tabs.collect();
    let root = DockSpecNode::Split {
        key: "both".to_owned(),
        direction: beui::Direction::Horizontal,
        size: SplitSize::First(200.0),
        first: Box::new(DockSpecNode::Pane(first)),
        second: Box::new(DockSpecNode::Pane(second)),
    };
    declaration(root, tabs)
}

fn stage(tab_id: u64) -> DockSpecPane {
    DockSpecPane {
        bare: true,
        ..pane("stage", vec![tab(tab_id)])
    }
}

fn locked(entries: Vec<DockSpecEntry>) -> DockSpecPane {
    DockSpecPane {
        area: Some("side".to_owned()),
        ..pane("side", entries)
    }
}

fn aside(trees: &[ChildTree], via: &[ChildId], tab: u64) -> bool {
    let via = via.to_vec();
    stands_aside(trees, &DockTabPath { via, tab })
}

#[test]
fn a_panel_beside_a_documents_page_stands_aside_of_it() {
    // An editor's stage beside a panel, whose stage holds another editor's of the same kind.
    let outer = beside(pane("side", vec![tab(1)]), stage(2));
    let inner = beside(stage(3), pane("side", vec![tab(4)]));
    let trees = [
        child_tree(1, &[], 0, &outer),
        child_tree(2, &[PLACED], 2, &inner),
    ];
    assert!(aside(&trees, &[], 1));
    assert!(!aside(&trees, &[], 2));
    assert!(!aside(&trees, &[PLACED], 3), "the page of the page");
    assert!(aside(&trees, &[PLACED], 4));

    let trees = [
        child_tree(1, &[], 0, &outer),
        child_tree(2, &[PLACED], 1, &inner),
    ];
    assert!(
        aside(&trees, &[PLACED], 3),
        "the page of what is in a panel"
    );

    // With no stage each tab is a page, but for those of a locked pane beside others.
    let pages = beside(locked(vec![tab(1)]), pane("pages", vec![tab(2), tab(3)]));
    let trees = [child_tree(1, &[], 0, &pages)];
    assert!(aside(&trees, &[], 1));
    assert!(!aside(&trees, &[], 2) && !aside(&trees, &[], 3));
}
