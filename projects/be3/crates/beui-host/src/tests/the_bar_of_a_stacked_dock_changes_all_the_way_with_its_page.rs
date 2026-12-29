use super::*;
use crate::dock::dock_menu;
use be_lib_glass_look::{GlassLook, NAME};
use beui::{BackEdge, BackGesture};

/// A page, which the bar holds a menu of or not.
#[component]
fn Held(id: u64, menu: bool) -> NodeId {
    if menu {
        let rename = Action::new("rename", "Rename", || {}).detached();
        dock_menu(create_memo(move || vec![MenuNode::action(&rename)]));
    }
    view! {
        <Frame @test_id={format!("content.{id}")} />
    }
}

/// Where the bar is cut, from its left, and how much of each title is there, the one below first.
fn drawn(harness: &Harness) -> (Vec<f32>, Vec<f32>) {
    let document = harness.document();
    let bar = harness.rect(harness.find("dock.stack"));
    let mut cuts: Vec<f32> = document
        .effect_panes(WindowId::MAIN)
        .iter()
        .filter(|(_, pane)| GlassLook::of(&pane.params).is_some_and(|look| look.cut))
        .map(|(_, pane)| pane.rect.center().x - bar.left())
        .collect();
    cuts.sort_by(f32::total_cmp);
    let titles = ["dock.below.stack.title", "dock.stack.title"];
    let titles = titles.map(|title| document.find_test_id(title));
    let there = titles.into_iter().flatten().map(|title| {
        let frame = document.arena.kind_of::<FrameNode>(title);
        document.arena.get_as(frame.expect("it is a frame")).opacity
    });
    (cuts, there.collect())
}

/// A page has the way back and a menu beside its name, or neither, so its bar is cut twice or not at
/// all. From one to the other the cuts go as far along as the page does, held or by itself, and one
/// title is gone before the other comes.
#[test]
fn the_bar_of_a_stacked_dock_changes_all_the_way_with_its_page() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(Vec::<u64>::new());
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <Held id=FILES menu=false />
                        </DockTab>
                        <ForEach value={open}>|id: u64|
                            <DockTab
                                id
                                title={format!("Page {id}")}
                                on_close={move || open.update(|open| open.retain(|other| *other != id))}
                            >
                                <Held id menu={id == 2} />
                            </DockTab>
                        </ForEach>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness
        .context()
        .windows()
        .set_hosted_effect(WindowId::MAIN, Some(NAME));
    harness.settle();
    let bar = harness.rect(harness.find("dock.stack")).width();
    assert_eq!(drawn(&harness), (vec![], vec![1.0]), "of the files");

    // Where the bar of the page `over` is cut, and of the one `under` it, by their pieces' lengths.
    let piece = 48.5;
    let ends = |id: u64| match id {
        FILES => [0.0, 0.0],
        2 => [piece, piece],
        _ => [piece, 0.0],
    };
    let check = |harness: &Harness, over: u64, under: u64| -> Option<f32> {
        let document = harness.document();
        let page = document.find_test_id(&format!("content.{over}"))?;
        let gone = document.node_rect(page)?.left() / VIEWPORT.x;
        if gone <= 0.0 {
            return None;
        }
        let (cuts, titles) = drawn(harness);
        let [start, end] =
            [0, 1].map(|side| ends(over)[side] * (1.0 - gone) + ends(under)[side] * gone);
        let mut wanted = Vec::new();
        wanted.extend((start > 2.0).then_some(start));
        wanted.extend((end > 2.0).then_some(bar - end));
        let shown: Vec<f32> = cuts
            .iter()
            .copied()
            .filter(|cut| (2.0..bar - 2.0).contains(cut))
            .collect();
        assert_eq!(shown.len(), wanted.len(), "{gone}: {cuts:?}, {wanted:?}");
        for (cut, wanted) in shown.iter().zip(&wanted) {
            assert!((cut - wanted).abs() <= 1.0, "{gone}: {cuts:?}, {wanted}");
        }
        let there = [2.0 * gone - 1.0, 1.0 - 2.0 * gone].map(|there| there.max(0.0));
        assert_eq!(titles.len(), 2);
        for (title, there) in titles.iter().zip(there) {
            assert!((title - there).abs() < 0.02, "{gone}: {titles:?}, {there}");
        }
        Some(gone)
    };
    for (over, under) in [(2, FILES), (3, 2)] {
        open.update(|open| open.push(over));
        harness.frame(Vec::new());
        let mut way = Vec::new();
        while let Some(gone) = check(&harness, over, under) {
            way.push(gone);
            assert!(way.len() < 100, "it comes to rest: {way:?}");
            harness.frame(Vec::new());
        }
        assert!(way.len() > 5, "it slides in: {way:?}");
        harness.settle();
        assert_eq!(drawn(&harness).1, [1.0]);
    }
    for (over, under) in [(3, 2), (2, FILES)] {
        harness.frame(vec![Input::Back(BackGesture::Started {
            edge: BackEdge::Left,
        })]);
        for progress in [0.1, 0.5, 1.0] {
            harness.frame(vec![Input::Back(BackGesture::Progressed(progress))]);
            let held = check(&harness, over, under).expect("the page follows the gesture");
            assert!((held - 0.3 * progress).abs() < 0.01, "{held}");
        }
        harness.frame(vec![Input::Back(BackGesture::Invoked)]);
        let mut way = Vec::new();
        while let Some(gone) = check(&harness, over, under) {
            way.push(gone);
            assert!(way.len() < 100, "it leaves: {way:?}");
            harness.frame(Vec::new());
        }
        assert!(way.len() > 2, "it slides away: {way:?}");
        harness.settle();
        assert_eq!(drawn(&harness).1, [1.0]);
    }
    assert_eq!(drawn(&harness), (vec![], vec![1.0]), "of the files again");
}
