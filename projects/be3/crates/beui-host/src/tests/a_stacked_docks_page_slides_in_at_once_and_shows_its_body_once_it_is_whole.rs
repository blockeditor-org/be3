use super::*;
use crate::dock::{DockPane, DockTab, DockingLayout, TabId, dock_opening};
use crate::reactive::*;
use beui::input::{BackEdge, BackGesture};

const FILES: u64 = 1;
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

    /// Whether the page shown says that it loads.
    fn loads(&self) -> bool {
        let nodes = self.harness.accessible();
        nodes.iter().any(|node| node.label() == Some("Opening"))
    }

    /// Where the page 2 starts in each frame until it is at rest.
    fn slides(&mut self) -> Vec<f32> {
        let mut lefts = Vec::new();
        while let Some(left) = self.left(2).filter(|left| *left > 0.0) {
            assert!(!self.loads(), "a page that slides says nothing of it");
            lefts.push(left);
            assert!(lefts.len() < 100, "it comes to rest: {lefts:?}");
            self.harness.frame(Vec::new());
        }
        assert!(lefts.is_sorted_by(|before, after| before >= after), "{lefts:?}");
        lefts
    }
}

#[test]
fn a_stacked_docks_page_slides_in_from_the_frame_that_opens_it() {
    let mut stack = stack();
    stack.whole.update(|whole| whole.push(2));
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    assert_eq!(stack.left(2), Some(VIEWPORT.x));
    let lefts = stack.slides();
    assert!(lefts.len() > 5, "{lefts:?}");
}

#[test]
fn a_page_that_turns_whole_as_it_slides_in_is_there_and_slides_on() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    for _ in 0..4 {
        stack.harness.frame(Vec::new());
    }
    let before = stack.left(2).expect("it slides in");
    stack.change(|stack| stack.whole.update(|whole| whole.push(2)));
    let after = stack.left(2).expect("it slides on");
    assert!(after > 0.0 && after <= before, "{before} then {after}");
    stack.slides();
    stack.harness.settle();
    assert!(!stack.loads());
}

#[test]
fn a_page_not_whole_once_it_slid_in_says_that_it_loads_until_it_is() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    stack.slides();
    stack.harness.frame(Vec::new());
    assert!(stack.loads(), "it says so from the slide's end on");
    stack.change(|stack| stack.whole.update(|whole| whole.push(2)));
    assert!(!stack.loads());
    stack.change(|stack| stack.whole.update(Vec::clear));
    stack.harness.settle();
    assert!(!stack.loads(), "a page that was whole stays");
}

#[test]
fn a_back_gesture_catches_a_page_that_slides_in_and_drops_it() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    for _ in 0..4 {
        stack.harness.frame(Vec::new());
    }
    let caught = stack.left(2).expect("it slides in");
    assert!(caught > 0.0);
    let edge = BackEdge::Left;
    let back = |gesture| vec![Input::Back(gesture)];
    stack.harness.frame(back(BackGesture::Started { edge }));
    let held = stack.left(2).expect("it is held");
    assert!(held > 0.0 && held <= caught, "{caught} then {held}");
    stack.harness.frame(back(BackGesture::Progressed(0.5)));
    assert!(stack.left(2).expect("it is held") > held);
    stack.harness.frame(back(BackGesture::Invoked));
    stack.harness.settle();
    assert_eq!(stack.left(1), Some(0.0));
    assert_eq!(stack.closed.get_untracked(), vec![TabId::new(2)]);
}

#[test]
fn back_as_a_page_slides_in_takes_it_away_from_where_it_is() {
    let mut stack = stack();
    stack.change(|stack| stack.open.update(|open| open.push(2)));
    for _ in 0..4 {
        stack.harness.frame(Vec::new());
    }
    stack.harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    let caught = stack.left(2).expect("it slides in");
    assert!(caught > 0.0 && caught < VIEWPORT.x);
    stack.harness.frame(Vec::new());
    assert!(stack.left(2).expect("it slides out") > caught);
    stack.harness.settle();
    assert_eq!(stack.left(1), Some(0.0));
    assert_eq!(stack.closed.get_untracked(), vec![TabId::new(2)]);
}
