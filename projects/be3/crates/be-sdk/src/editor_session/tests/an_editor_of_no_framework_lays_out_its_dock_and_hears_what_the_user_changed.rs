use super::*;
use be_sdk_api::{
    DockDeclaration, DockMessage, DockNodeId, DockNodeKind, DockNodePlace, DockParent, DockStack,
    DockTab, DockTabHold, DockTabPath, DockTreeNode, DockUpdate, HeldTree,
};

fn own(name: &str) -> DockNodeId {
    DockNodeId::Own(name.to_owned())
}

fn node(id: &str, parent: Option<&str>, place: DockNodePlace, kind: DockNodeKind) -> DockTreeNode {
    DockTreeNode {
        id: own(id),
        parent: parent.map(|id| DockParent { up: 0, id: own(id) }),
        place,
        kind,
    }
}

/// An editor whose documents are the tabs of its dock, which it lays out with be-sdk alone.
struct Documents {
    surface: Toolkit,
    open: Vec<u64>,
}

impl Documents {
    fn open(&mut self, document: u64) {
        self.open.push(document);
        let tabs = self.open.iter().map(|document| DockTab {
            tab: DockTabPath::own(*document),
            node: own(&document.to_string()),
            within: None,
            key: document.to_string(),
            title: format!("Document {document}"),
            glyph: String::new(),
            closable: true,
            adds: false,
            may_rename: false,
            back_closes: true,
            path: Vec::new(),
            unread: 0,
            group: None,
            notice: None,
            picture: None,
            may_fullscreen: false,
            may_hide: false,
            side_pane_of: None,
            view: Default::default(),
        });
        self.surface.declare_dock(Some(DockDeclaration {
            closed: Vec::new(),
            lifted: Vec::new(),
            tabs: tabs.collect(),
            focus: None,
            groups: Vec::new(),
            dialogs: Vec::new(),
            bars: Vec::new(),
        }));
        self.lay_out();
    }

    /// Puts what the tree lacks in it, and leaves the rest where the user has it.
    fn lay_out(&self) {
        let there = self.surface.dock_nodes();
        let stack = DockNodeKind::Stack(DockStack {
            active: None,
            vertical: false,
            icons_only: false,
            sidebar: 180.0,
            keep: false,
            area: None,
            empty: None,
            first_page_of: None,
            bare: false,
            hide_empty_bar: false,
        });
        let pane = node("pane", None, DockNodePlace::Body, stack);
        let tabs = self.open.iter().zip(0..).flat_map(|(document, at)| {
            let tab = document.to_string();
            let body = node(
                &format!("view {tab}"),
                Some(&tab),
                DockNodePlace::Body,
                DockNodeKind::View(*document),
            );
            let kind = DockNodeKind::Tab(DockTabHold::Locked);
            [node(&tab, Some("pane"), DockNodePlace::At(at), kind), body]
        });
        let wanted = std::iter::once(pane).chain(tabs);
        let lacks = wanted.filter(|node| there.iter().all(|held| held.id != node.id));
        let put = lacks.collect();
        self.surface
            .edit_dock(put, Vec::new())
            .expect("it is a tree");
    }
}

fn sent(session: &mut EditorSession, root: &mut HeldTree) -> Vec<DockNodeId> {
    let mut commit = commit();
    session.report_states(&mut commit);
    let edits = commit
        .docks
        .into_iter()
        .filter_map(|message| match message {
            DockMessage::Edit(edit) => Some(edit.edit),
            _ => None,
        });
    let mut put = Vec::new();
    for edit in edits {
        root.take(&edit).expect("the root takes it");
        put.extend(edit.put.into_iter().map(|node| node.id));
    }
    put
}

#[test]
fn an_editor_of_no_framework_lays_out_its_dock_and_hears_what_the_user_changed() {
    let host = Host::default();
    let mut session = plain(&host);
    let mut editor = Documents {
        surface: Toolkit::of(session.editor()),
        open: Vec::new(),
    };
    let mut root = HeldTree::default();
    editor.open(1);
    editor.open(2);
    let first = [
        own("pane"),
        own("1"),
        own("view 1"),
        own("2"),
        own("view 2"),
    ];
    assert_eq!(sent(&mut session, &mut root), first);

    // The user moves the first document into a pane of the dock around this one, and meanwhile
    // the editor opens another.
    let mut moved = root.node(&own("1")).expect("the tab is there").clone();
    moved.parent = Some(DockParent {
        up: 1,
        id: own("files"),
    });
    let edit = root.change(vec![moved.clone()], Vec::new());
    let edit = edit.expect("it is a tree").expect("it changed");
    editor.open(3);
    assert_eq!(sent(&mut session, &mut root), [own("3"), own("view 3")]);
    host.receive_dock_updates(vec![DockUpdate::Edit(edit)]);
    editor.lay_out();
    assert_eq!(sent(&mut session, &mut root), [], "the tree lacks nothing");

    let nodes = editor.surface.dock_nodes();
    assert!(nodes.contains(&moved), "it is where the user put it");
    let held: Vec<_> = root.nodes().cloned().collect();
    assert_eq!(nodes, held, "both have the one tree");
}
