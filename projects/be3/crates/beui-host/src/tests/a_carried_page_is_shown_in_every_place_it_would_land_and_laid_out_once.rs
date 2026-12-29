use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, DockingLayout};
use crate::primitives::Canvas;
use crate::reactive::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// A page carried over the side of another pane, over the middle of it, to where it would float in a
/// window and back is seen in each as it was laid out, its old pane showing the tab beside it, and
/// has another size only once it is let go.
#[test]
fn a_carried_page_is_shown_in_every_place_it_would_land_and_laid_out_once() {
    let _root = RootScope::new();
    let slot = EmbedSlot::new();
    let builds = create_signal(0_u32);
    let laid = Rc::new(Cell::new(0_u32));
    let counted = Rc::clone(&laid);
    let dock = NodeRef::new();
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost @node_ref=&dock>
                <dock::Docking layout>
                    <DockSplit id="split" size={crate::dock::SplitSize::Fraction(0.3)}>
                        <DockPane id="left">
                            <DockTab id=1u64 title="Tab 1">
                                <Frame @test_id="content.1" />
                            </DockTab>
                        </DockPane>
                        <DockPane id="right">
                            <DockTab id=2u64 title="Tab 2">
                                <Frame @test_id="content.2" />
                            </DockTab>
                            <DockTab
                                id=3u64
                                title="Tab 3"
                                content={move || {
                                    builds.update(|builds| *builds += 1);
                                    let counted = Rc::clone(&counted);
                                    let counting = CanvasArrangement::new(move |_| {
                                        counted.set(counted.get() + 1);
                                        Vec::new()
                                    });
                                    view! {
                                        <Layers>
                                            <Embed slot />
                                            <Canvas arrangement={Some(counting)} />
                                        </Layers>
                                    }
                                }}
                            />
                        </DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let dock = dock.get();
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    harness.click(harness.center(dock_tab(harness.document(), dock, "Tab 3")));
    harness.settle();
    let placed = slot
        .placement()
        .expect("the app is placed in its pane")
        .rect;
    let sizes = Rc::new(RefCell::new(Vec::<Option<Vec2>>::new()));
    {
        let sizes = Rc::clone(&sizes);
        slot.on_place(move |placement| {
            let size = placement.map(|placement| placement.rect.size());
            let mut sizes = sizes.borrow_mut();
            if sizes.last() != Some(&size) {
                sizes.push(size);
            }
        });
    }

    let before = laid.get();
    let from = harness.center(dock_tab(harness.document(), dock, "Tab 3"));
    let beside = harness.rect(harness.find("content.1"));
    let edge = pos2(beside.left() + 40.0, beside.center().y);
    harness.down(from, PointerButton::Primary);
    let carried = |harness: &mut Harness, to: Pos2| {
        harness.hover(to);
        harness.pause(Duration::from_millis(600));
        let place = harness.rect(harness.find("dock.drop"));
        let page = slot.placement().expect("the page is seen").rect;
        assert!(place.contains(page.min), "{page:?} in {place:?}");
        assert_eq!(page.size(), placed.size(), "as large as it was");
        // Its old pane shows what it is left with.
        harness.find("content.2");
        place
    };
    let side = carried(&mut harness, edge);
    let middle = carried(&mut harness, beside.center());
    harness.frame(vec![Input::Modifiers(Modifiers::ALT)]);
    let window = carried(&mut harness, beside.center() + vec2(30.0, 10.0));
    let along = carried(&mut harness, beside.center() + vec2(60.0, 10.0));
    assert_eq!(
        along,
        window.translate(vec2(30.0, 0.0)),
        "it follows the pointer"
    );
    harness.frame(vec![Input::Modifiers(Modifiers::NONE)]);
    let again = carried(&mut harness, beside.center());
    assert!(side.width() < middle.width());
    assert_eq!(again, middle);
    let moves = 4;
    assert_eq!(
        laid.get(),
        before + moves,
        "once as it comes to each place, not as that opens"
    );
    harness.up(beside.center(), PointerButton::Primary);
    harness.frames_to_settle();

    assert_eq!(laid.get(), before + moves + 1);
    assert_eq!(builds.get_untracked(), 1, "its panel is not built again");
    let after = slot.placement().expect("in its new pane").rect;
    assert_eq!(
        *sizes.borrow(),
        [Some(placed.size()), Some(after.size())],
        "never unplaced, and laid out once"
    );
}
