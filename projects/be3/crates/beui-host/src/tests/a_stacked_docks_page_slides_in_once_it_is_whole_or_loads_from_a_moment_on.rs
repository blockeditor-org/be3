use super::*;
use crate::dock::{DockPane, DockTab, DockingLayout, TabId, dock_opening};
use crate::reactive::*;
use beui::input::{BackEdge, BackGesture};

const FILES: u64 = 1;
/// More frames than a page is waited for.
const LONG: usize = 20;

struct Stack {
    harness: Harness,
    open: Signal<Vec<u64>>,
    /// The tabs that have their picture.
    whole: Signal<Vec<u64>>,
    closed: Signal<Vec<TabId>>,
    _root: crate::reactive::RootScope,
}

/// A stacked dock of the files and whatever `open` names, each with a page yet to open until `whole`
/// names it.
fn stack() -> Stack {
    let root = crate::reactive::RootScope::new();
    let open = create_signal(Vec::<u64>::new());
    let whole = create_signal(Vec::<u64>::new());
    let closed = create_signal(Vec::new());
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <Frame @test_id="content.1" />
                        </DockTab>
                        <ForEach value={open}>|id: u64|
                            <DockTab
                                id
                                title={format!("Page {id}")}
                                on_close={move || {
                                    closed.update(|closed| closed.push(TabId::new(id)));
                                    open.update(|open| open.retain(|other| *other != id));
                                }}
                            >
                                <Page id whole />
                            </DockTab>
                        </ForEach>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    Stack {
        harness,
        open,
        whole,
        closed,
        _root: root,
    }
}

#[component]
fn Page(id: u64, whole: Signal<Vec<u64>>) -> NodeId {
    dock_opening(create_memo(move || {
        !whole.with(|whole| whole.contains(&id))
    }));
    view! {
        <Frame @test_id={format!("content.{id}")} />
    }
}

impl Stack {
    fn change(&mut self, change: impl FnOnce(&Self)) {
        change(self);
        self.harness.frame(Vec::new());
    }

    /// Where the page `id` starts across the window, where it shows.
    fn left(&self, id: u64) -> Option<f32> {
        let document = self.harness.document();
        let node = document.find_test_id(&format!("content.{id}"))?;
        document.node_rect(node).map(|rect| rect.left())
    }

    /// Whether the page `id` is the one the accessibility tree and the keyboard have.
    fn reaches(&self, id: u64) -> bool {
        let page = format!("content.{id}");
        let nodes = self.harness.accessible();
        nodes.iter().any(|node| node.author_id() == Some(&*page))
    }

    fn loads(&self) -> bool {
        let nodes = self.harness.accessible();
        nodes.iter().any(|node| node.label() == Some("Opening"))
    }
}

#[test]
fn a_stacked_docks_page_slides_in_once_it_is_whole() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    for _ in 0..3 {
        assert_eq!(stack.left(1), Some(0.0), "the page tapped stays");
        assert!(stack.reaches(1) && !stack.reaches(2) && !stack.loads());
        stack.harness.frame(Vec::new());
    }
    stack.change(|stack| stack.whole.update(|whole| whole.push(2)));
    let mut lefts = Vec::new();
    while stack.left(2).is_some_and(|left| left > 0.0) || lefts.is_empty() {
        assert!(stack.reaches(2) && !stack.loads());
        lefts.push(stack.left(2).expect("it slides in"));
        stack.harness.frame(Vec::new());
        assert!(lefts.len() < 100, "it comes to rest: {lefts:?}");
    }
    assert!(lefts.len() > 5 && lefts[0] > VIEWPORT.x * 0.5, "{lefts:?}");
    assert!(lefts.is_sorted_by(|before, after| before >= after), "{lefts:?}");
}

#[test]
fn a_back_gesture_catches_a_page_that_slides_in() {
    let mut stack = stack();
    stack.whole.update(|whole| whole.push(2));
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    for _ in 0..4 {
        stack.harness.frame(Vec::new());
    }
    let caught = stack.left(2).expect("it slides in");
    assert!(caught > 0.0);
    let edge = BackEdge::Left;
    stack
        .harness
        .frame(vec![Input::Back(BackGesture::Started { edge })]);
    let held = stack.left(2).expect("it is held");
    assert!(held > 0.0 && held <= caught, "{caught} then {held}");
    stack
        .harness
        .frame(vec![Input::Back(BackGesture::Progressed(0.5))]);
    assert!(stack.left(2).expect("it is held") > held);
    stack.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    stack.harness.settle();
    assert_eq!(stack.left(1), Some(0.0));
    assert_eq!(stack.closed.get_untracked(), vec![TabId::new(2)]);
}

#[test]
fn a_page_that_takes_long_slides_in_loading_and_is_there_at_once_when_whole() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    let mut waited = 0;
    while !stack.loads() {
        assert!(stack.reaches(1));
        stack.harness.frame(Vec::new());
        waited += 1;
        assert!(waited < LONG, "it loads by now");
    }
    assert!(stack.reaches(2));
    for _ in 0..3 {
        stack.harness.frame(Vec::new());
    }
    let before = stack.left(2).expect("it slides in");
    stack.change(|stack| stack.whole.update(|whole| whole.push(2)));
    let after = stack.left(2).expect("it slides on");
    assert!(!stack.loads());
    assert!(after > 0.0 && after <= before, "{before} then {after}");
}

#[test]
fn a_page_opened_over_one_waited_for_takes_its_place() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    stack.whole.update(|whole| whole.push(3));
    stack.change(|stack| stack.open.update(|open| open.push(3)));
    stack.harness.settle();
    assert_eq!(stack.closed.get_untracked(), vec![TabId::new(2)]);
    assert_eq!(stack.left(3), Some(0.0));
    stack.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    stack.harness.settle();
    assert_eq!(stack.left(1), Some(0.0), "back goes to the page it left");
}

#[test]
fn back_leaves_a_page_waited_for_at_once() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    stack.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    assert_eq!(stack.closed.get_untracked(), vec![TabId::new(2)]);
    for _ in 0..LONG {
        stack.harness.frame(Vec::new());
        assert_eq!(stack.left(1), Some(0.0));
        assert!(stack.reaches(1) && !stack.loads());
    }
}
