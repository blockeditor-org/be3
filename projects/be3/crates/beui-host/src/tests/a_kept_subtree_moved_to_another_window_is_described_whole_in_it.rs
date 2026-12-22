use accesskit::{Node as AccessNode, NodeId as AccessNodeId};
use be_lib_stable_hash::{HashMap, HashSet};

use super::*;
use crate::native::accessibility::WINDOW_NODE;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::Window;
use crate::{HostPlacement, WindowHandle, WindowId, WindowPlacement};

/// Each window's accessibility tree as whoever holds it from its updates does.
#[derive(Default)]
struct Held(HashMap<AccessNodeId, AccessNode>);

impl Held {
    /// Takes an update and lets go of what it cut off, answering how many buttons are left. Every
    /// child is a node this holds.
    fn take(&mut self, tree: accesskit::TreeUpdate) -> usize {
        self.0.extend(tree.nodes);
        let mut reached = HashSet::default();
        let mut walk = vec![WINDOW_NODE];
        while let Some(at) = walk.pop() {
            let node = self.0.get(&at);
            let node = node.unwrap_or_else(|| panic!("{at:?} is listed and never described"));
            reached.insert(at);
            walk.extend(node.children());
        }
        self.0.retain(|id, _| reached.contains(id));
        let nodes = self.0.values();
        nodes
            .filter(|node| node.role() == accesskit::Role::Button)
            .count()
    }
}

/// A window's updates leave out what did not change, but not what moved to it from another
/// window unchanged, which it never described: a toolbar pulled off its dock into a window.
#[test]
fn a_kept_subtree_moved_to_another_window_is_described_whole_in_it() {
    let _root = crate::reactive::RootScope::new();
    let (one, two) = (WindowId::next(), WindowId::next());
    let in_first = create_signal(true);
    let document = build_node(move || {
        let bar = move || {
            view! {
                <Kept key="bar">|| { view! {
                    <List @test_id="bar" spacing=0.0>
                        <List @test_id="tools" spacing=0.0>
                            <styled::Button label="Undo" on_click={|| {}} />
                        </List>
                    </List>
                } }</Kept>
            }
        };
        view! {
            <KeepAlive>
                <List spacing=0.0>
                    <Window
                        id={one}
                        size={vec2(300.0, 120.0)}
                        placement={WindowPlacement::Host(HostPlacement("one".to_owned()))}
                    >|_: WindowHandle|
                        <List @test_id="one" spacing=0.0>
                            <Show value={in_first}>|| { bar() }</Show>
                        </List>
                    </Window>
                    <Window
                        id={two}
                        size={vec2(300.0, 120.0)}
                        placement={WindowPlacement::Host(HostPlacement("two".to_owned()))}
                    >|_: WindowHandle|
                        <List @test_id="two" spacing=0.0>
                            <Show value={move || !in_first.get()}>|| { bar() }</Show>
                        </List>
                    </Window>
                </List>
            </KeepAlive>
        }
    });
    let mut harness = Harness::hosting_windows(document, VIEWPORT);
    harness
        .context()
        .windows()
        .set_window_hosting(WindowHosting::Placed);
    let (mut first, mut second) = (Held::default(), Held::default());
    let mut frame = || {
        let output = harness.frame(Vec::new());
        let tree = |window| output.window_accessibility_tree(window, "", vec2(300.0, 120.0));
        (first.take(tree(one)), second.take(tree(two)))
    };
    frame();
    assert_eq!(frame(), (1, 0));
    in_first.set(false);
    assert_eq!(frame(), (0, 1));
    in_first.set(true);
    assert_eq!(frame(), (1, 0), "and back");
}
