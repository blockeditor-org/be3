use super::*;
use beui::{BackEdge, BackGesture};

/// It is of one page and then of the other: a panel that is slow to draw has it to draw once, however
/// often the finger moves.
#[test]
fn on_e_paper_the_bar_of_a_stacked_dock_changes_once_as_its_page_goes() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(Vec::<u64>::new());
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <ThemeProvider theme=Theme::EPAPER>
                <dock_host::styled::DockHost>
                    <dock::Docking layout focus=FILES>
                        <DockPane id="tabs">
                            <DockTab id=FILES title="Files">
                                <Frame />
                            </DockTab>
                            <ForEach value={open}>|id: u64|
                                <DockTab id title="Page" on_close={move || open.set(Vec::new())}>
                                    <Frame @test_id="page" />
                                </DockTab>
                            </ForEach>
                        </DockPane>
                    </dock::Docking>
                </dock_host::styled::DockHost>
            </ThemeProvider>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    open.set(vec![2]);
    harness.settle();
    // Each title, where it is and whether it is there.
    let bar = |harness: &Harness| -> Vec<(Rect, f32)> {
        let document = harness.document();
        let titles = ["dock.below.stack.title", "dock.stack.title"];
        let titles = titles.map(|title| document.find_test_id(title));
        let titles = titles.into_iter().flatten().map(|title| {
            let frame = document.arena.kind_of::<FrameNode>(title);
            let there = document.arena.get_as(frame.expect("it is a frame")).opacity;
            let name = document.children(title)[0];
            (document.node_rect(name).expect("it is laid out"), there)
        });
        titles.collect()
    };
    harness.frame(vec![Input::Back(BackGesture::Started {
        edge: BackEdge::Left,
    })]);
    harness.frame(vec![Input::Back(BackGesture::Progressed(0.1))]);
    let mut shown = vec![bar(&harness)];
    let mut see = |harness: &Harness| {
        let titles = bar(harness);
        if titles.len() == 2 && shown.last() != Some(&titles) {
            shown.push(titles);
        }
    };
    for progress in 2..=10 {
        harness.frame(vec![Input::Back(BackGesture::Progressed(
            progress as f32 / 10.0,
        ))]);
        see(&harness);
    }
    harness.frame(vec![Input::Back(BackGesture::Invoked)]);
    for _ in 0..60 {
        see(&harness);
        harness.frame(Vec::new());
    }
    assert!(shown.len() <= 2, "it changes once: {shown:?}");
    for titles in &shown {
        let there: f32 = titles.iter().map(|(_, there)| there).sum();
        assert_eq!(there, 1.0, "one title is there: {titles:?}");
    }
}
