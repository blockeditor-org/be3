use beui_reactive::*;

use super::*;

/// What the frames that take `act` do in all: the nodes measured, placed, painted and described,
/// and the effects and memos run.
fn work_of(harness: &mut Harness, act: impl FnOnce(&mut Harness)) -> [usize; 5] {
    let before = harness.document().performance().latest().number;
    act(harness);
    harness.frame(Vec::new());
    let done = harness.document().performance().snapshot();
    let mut sums = [0; 5];
    for frame in done.frames.iter().filter(|frame| frame.number > before) {
        let work = frame.work;
        let counts = [
            work.measured,
            work.placed,
            work.painted_nodes,
            work.described_nodes,
            work.computed,
        ];
        sums = std::array::from_fn(|at| sums[at] + counts[at]);
    }
    sums
}

/// The work of a tab renamed, and of another picked by a click, in a strip of `tabs` tabs too long
/// for its pane.
fn renamed_and_picked_among(tabs: u64) -> [[usize; 5]; 2] {
    let dock = NodeRef::new();
    let title = StoredCell::new(None);
    let document = build_node(move || {
        let layout = dock::DockingLayout::<u64>::new();
        let renamed = create_signal("Tab 3".to_owned());
        title.set(Some(renamed));
        let open = create_signal((1..=tabs).collect::<Vec<_>>());
        view! {
            <dock_host::styled::DockHost @node_ref=&dock>
                <dock::Docking layout>
                    <dock::DockPane id="tabs">
                        <ForEach value={open}>|id: u64|
                            <dock::DockTab
                                id
                                title={move || match id {
                                    3 => renamed.get(),
                                    _ => format!("Tab {id}"),
                                }}
                            >
                                <Frame @test_id={format!("content.{id}")} />
                            </dock::DockTab>
                        </ForEach>
                    </dock::DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let renamed = title.get().expect("the dock is built");
    let rename = work_of(&mut harness, |harness| {
        with_installed(harness.document_mut(), |_| renamed.set("Notes".to_owned()));
    });
    let tab = |harness: &Harness, name| dock_tab(harness.document(), dock.get(), name);
    let at = harness.center(tab(&harness, "Notes"));
    let pick = work_of(&mut harness, |harness| harness.click(at));
    assert!(
        harness.document().find_test_id("content.3").is_some(),
        "the click picks the renamed tab"
    );
    [rename, pick]
}

#[test]
fn renaming_or_picking_one_tab_of_many_works_only_around_it() {
    let _root = crate::reactive::RootScope::new();
    let few = renamed_and_picked_among(50);
    let many = renamed_and_picked_among(500);
    assert_eq!(
        few, many,
        "what a renamed tab, then a picked one, make measured, placed, painted, described and \
         computed do not grow with the tabs beside it"
    );
}
