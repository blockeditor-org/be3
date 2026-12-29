use super::*;
use crate::dock::{
    DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockSplit, DockTab, DockingLayout,
    SplitSize, TabId, use_dock_bar,
};

#[component]
fn CanvasTools(id: u64, tools: usize, pressed: Signal<Vec<u64>>) -> NodeId {
    let bar = use_dock_bar();
    let direction = create_memo(move || bar.map_or(Direction::Horizontal, |bar| bar.direction()));
    let press = beui::styled::Press::new()
        .on_press(move |_: PointerPress| pressed.update(|pressed| pressed.push(id)));
    view! {
        <Frame @test_id={format!("bar.{id}")}>
            <List direction={direction} spacing=4.0>
                <Frame @test_id={format!("grip.{id}")}>
                    <dock::styled::DockBarGrip />
                </Frame>
                <ForEach value={(0..tools).collect::<Vec<_>>()}>|tool: usize|
                    <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                        <Frame @test_id={format!("tool.{id}.{tool}")} width=24.0 height=24.0 />
                    </Interactive>
                </ForEach>
            </List>
        </Frame>
    }
}

#[component]
fn Canvased(
    id: u64,
    layout: DockingLayout<&'static str>,
    tools: usize,
    pressed: Signal<Vec<u64>>,
) -> NodeId {
    view! {
        <dock::Docking layout>
            <DockPane id="stage" bare=true>
                <DockTab id="stage" title="Stage">
                    <Frame @test_id={format!("content.{id}")} />
                </DockTab>
            </DockPane>
            <DockBar
                id="tools"
                parent="stage"
                placement={DockBarPlacement::Over(DockEdge::Bottom, DockAlign::Center)}
            >
                <CanvasTools id tools pressed />
            </DockBar>
        </dock::Docking>
    }
}

fn pick(harness: &mut Harness, grip: &str, row: &str) {
    harness.click(harness.center(harness.find(grip)));
    harness.frame(Vec::new());
    let root = harness.document().root().expect("the document has a root");
    let row =
        find_text(harness.document(), root, row, Match::Exact).expect("the grip opens its menu");
    harness.click(harness.center(row));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
}

/// Two canvases side by side, whose tools the same layout pops out: each has its tools at its own
/// page, and they go with its tab.
#[test]
fn popped_out_bars_of_two_docked_tabs_have_a_window_each_at_the_page_they_are_for() {
    let _root = crate::reactive::RootScope::new();
    let built = Rc::new(std::cell::Cell::new(None));
    let handle = Rc::clone(&built);
    let document = build_node(move || {
        let outer = DockingLayout::<u64>::new();
        let pressed = create_signal(Vec::new());
        let [one, two] = [(); 2].map(|()| DockingLayout::<&'static str>::new());
        handle.set(Some((outer, two, pressed)));
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout=outer focus=1u64>
                    <DockSplit id="root" size={SplitSize::Fraction(0.5)}>
                        <DockPane id="left">
                            <DockTab id=1u64 title="Canvas 1">
                                <Canvased id=1 layout=one tools=2 pressed />
                            </DockTab>
                            <DockTab id=3u64 title="Notes">
                                <Frame @test_id="content.3" />
                            </DockTab>
                        </DockPane>
                        <DockPane id="right">
                            <DockTab id=2u64 title="Canvas 2">
                                <Canvased id=2 layout=two tools=5 pressed />
                            </DockTab>
                        </DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let (outer, inner, pressed) = built.get().expect("the dock was built");
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let bars = outer.state().with_untracked(|state| state.bars());
    let [one, two] = bars[..] else {
        panic!("both docked tabs declared their bar: {bars:?}");
    };
    let placement = |bar: TabId| {
        let placement = outer
            .state()
            .with_untracked(|state| state.bar_placement(bar));
        placement.expect("the bar is placed")
    };
    let from_page = |harness: &Harness, id: u64| {
        let page = harness.rect(harness.find(&format!("content.{id}")));
        harness.rect(harness.find(&format!("bar.{id}"))).min - page.min
    };

    let there = placement(two);
    pick(&mut harness, "grip.1", "Pop out into a window");
    let popped = placement(one);
    assert!(popped.is_window());
    assert_eq!(
        placement(two),
        there,
        "the other's tools stay where they are"
    );

    inner.place_bar(&"tools", popped);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(
        from_page(&harness, 1),
        from_page(&harness, 2),
        "one place puts each window at its own page"
    );
    harness.click(harness.center(harness.find("tool.1.1")));
    harness.click(harness.center(harness.find("tool.2.4")));
    assert_eq!(pressed.get_untracked(), vec![1, 2]);

    let at = from_page(&harness, 1);
    outer.show(&3);
    harness.frame(Vec::new());
    assert!(
        harness.document().find_test_id("bar.1").is_none(),
        "it hides with its tab"
    );
    assert!(harness.document().find_test_id("bar.2").is_some());
    outer.show(&1);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(from_page(&harness, 1), at);

    let window = |harness: &Harness| {
        let arena = &harness.document().arena;
        let bar = harness.find("bar.1");
        let mut around = std::iter::successors(Some(bar), |node| arena.parent(*node));
        around
            .find(|node| {
                arena
                    .kind_of::<crate::base::overlay::OverlayNode>(*node)
                    .is_some()
            })
            .expect("the bar's window is an overlay")
    };
    let before = window(&harness);
    let other = harness.rect(harness.find("content.2"));
    let root = harness.document().root().expect("the document has a root");
    let tab = harness.center(dock_tab(harness.document(), root, "Canvas 1"));
    let beside = harness.rect(dock_tab(harness.document(), root, "Canvas 2"));
    harness.drag(tab, pos2(beside.right() - 2.0, beside.center().y));
    harness.frames_to_settle();
    let page = harness.rect(harness.find("content.1"));
    assert_eq!(page.left(), other.left(), "its tab moved to the other pane");
    assert_eq!(from_page(&harness, 1), at, "its bar went with the page");
    assert_eq!(window(&harness), before, "in the window it was in");

    pick(&mut harness, "grip.1", "Float over the bottom");
    assert_eq!(placement(one), there);
    assert!(placement(two).is_window());
}
