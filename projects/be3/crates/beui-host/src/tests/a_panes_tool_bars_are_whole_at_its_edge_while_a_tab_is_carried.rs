use super::*;
use crate::dock::{
    DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockSplit, DockTab, DockingLayout,
    SplitSize,
};

/// While a carried tab parts the panes, a pane's page stays as large as it was, clipped, and its
/// tool bars go with the pane's edges, laid out at once for the length they have where the pane
/// comes to rest: whole and in sight there, and no other after the drop.
#[test]
fn a_panes_tool_bars_are_whole_at_its_edge_while_a_tab_is_carried() {
    use DockAlign::{Center, End, Start};
    use DockBarPlacement::{Beside, Over};
    use DockEdge::{Bottom, Left, Right};
    let _root = crate::reactive::RootScope::new();
    let short = 80.0;
    let cases: [(&[(DockBarPlacement, f32)], bool, f32); 10] = [
        (&[(Beside(Bottom, Center), short)], false, 1.0),
        (&[(Beside(Bottom, End), short)], true, 1.0),
        (&[(Over(Bottom, End), short)], false, 1.0),
        (&[(Over(Bottom, Center), short)], true, 1.0),
        (&[(Beside(Left, End), short)], true, 1.0),
        (&[(Over(Right, Center), short)], true, 1.0),
        // More than half the edge each, once the pane is halved.
        (
            &[(Over(Bottom, Start), 280.0), (Over(Bottom, End), 280.0)],
            false,
            1.0,
        ),
        (
            &[(Beside(Left, Start), 260.0), (Beside(Left, End), 260.0)],
            true,
            1.0,
        ),
        (
            &[(Over(Bottom, Start), 280.0), (Over(Bottom, End), 280.0)],
            false,
            1.5,
        ),
        (&[(Beside(Bottom, Center), 560.0)], false, 1.75),
    ];
    for (bars, below, scale) in cases {
        let case = format!("{bars:?} below: {below} at {scale}");
        carries(bars, below, scale, &case);
    }
}

#[component]
fn LongBar(id: u64, length: f32) -> NodeId {
    let bar = dock::use_dock_bar();
    let vertical = create_memo(move || {
        bar.is_some_and(|bar| bar.direction() == Direction::Vertical)
    });
    let side = move |along: bool| {
        create_memo(move || match vertical.get() == along {
            true => length,
            false => 24.0,
        })
    };
    view! {
        <Frame @test_id={format!("bar.{id}")}>
            <Frame width={side(false)} height={side(true)} />
        </Frame>
    }
}

fn carries(bars: &[(DockBarPlacement, f32)], below: bool, scale: f32, case: &str) {
    let ids: Vec<u64> = (9..).take(bars.len()).collect();
    let made = bars.to_vec();
    let shown = ids.clone();
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        let bars = create_signal(shown).read_only();
        let placed = move |id: u64| made[(id - 9) as usize];
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout>
                    <DockSplit id="root" size={SplitSize::Fraction(0.6)}>
                        <DockPane id="stage">
                            <DockTab id=1u64 title="Tab 1">
                                <Frame @test_id="content.1" />
                            </DockTab>
                        </DockPane>
                        <DockPane id="side">
                            <DockTab id=2u64 title="Side">
                                <Frame @test_id="content.2" />
                            </DockTab>
                        </DockPane>
                    </DockSplit>
                    <ForEach value={bars}>|id: u64| {
                        let (placement, length) = placed(id);
                        view! {
                            <DockBar id parent=1u64 placement>
                                <LongBar id length />
                            </DockBar>
                        }
                    }</ForEach>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.rescale(scale);
    harness.settle();
    let lie = |harness: &Harness| -> Vec<Rect> {
        let bar = |id: &u64| harness.rect(harness.find(&format!("bar.{id}")));
        ids.iter().map(bar).collect()
    };
    // In the screen's pixels, which are what an app is presented at.
    let pixels = |at: f32| (at * scale).round() as i32;
    let sizes = |bars: &[Rect]| -> Vec<(i32, i32)> {
        let size = |bar: &Rect| (pixels(bar.width()), pixels(bar.height()));
        bars.iter().map(size).collect()
    };
    let root = harness.document().root().expect("the dock was built");
    let page = harness.rect(harness.find("content.1"));
    let from = harness.center(dock_tab(harness.document(), root, "Side"));
    harness.down(from, PointerButton::Primary);
    harness.frame(vec![Input::PointerMoved(from + vec2(10.0, 0.0))]);
    let over = match below {
        true => pos2(page.center().x, page.bottom() - 10.0),
        false => pos2(page.right() - 10.0, page.center().y),
    };
    let mut seen = vec![sizes(&lie(&harness))];
    let mut note = |harness: &Harness| {
        let now = sizes(&lie(harness));
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    };
    for _ in 0..45 {
        harness.frame(vec![Input::PointerMoved(over)]);
        let held = harness.rect(harness.find("content.1"));
        assert_eq!(held.size(), page.size(), "{case}: the page as it was");
        note(&harness);
    }
    let carried = lie(&harness);
    let opening = harness.rect(harness.find("dock.drop"));
    for (at, bar) in carried.iter().enumerate() {
        assert!(
            !bar.shrink(0.5).intersects(opening)
                && bar.left() >= page.left() - 60.0
                && bar.top() >= page.top() - 60.0,
            "{case}: whole beside {opening:?}: {bar:?}"
        );
        for other in &carried[..at] {
            let apart = !bar.shrink(0.5).intersects(*other);
            assert!(apart, "{case}: {bar:?} over {other:?}");
        }
    }
    harness.up(over, PointerButton::Primary);
    for _ in 0..45 {
        harness.frame(Vec::new());
        note(&harness);
    }
    harness.settle();
    for (dropped, carried) in lie(&harness).iter().zip(&carried) {
        let moved = (dropped.min - carried.min).length();
        assert!(
            moved < 0.01,
            "{case}: {dropped:?} where it was carried, {carried:?}"
        );
    }
    assert!(seen.len() <= 2, "{case}: laid out once: {seen:?}");
}
