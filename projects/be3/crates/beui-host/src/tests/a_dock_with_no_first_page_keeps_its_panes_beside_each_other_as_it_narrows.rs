use super::*;

#[test]
fn a_dock_with_no_first_page_keeps_its_panes_beside_each_other_as_it_narrows() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout={DockingLayout::<u64>::new()}>
                    <DockSplit id="split" size={SplitSize::First(260.0)}>
                        <DockPane id="one">
                            <DockTab id=HOME title="One">
                                <Frame @test_id={"page.1"} />
                            </DockTab>
                        </DockPane>
                        <DockPane id="main">
                            <DockTab id=DOCUMENT title="Two">
                                <Frame @test_id={"page.2"} />
                            </DockTab>
                        </DockPane>
                    </DockSplit>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE);
    for size in [WIDE, MEDIUM] {
        harness.resize(size);
        harness.settle();
        let left = harness.rect(harness.find("page.1"));
        let right = harness.rect(harness.find("page.2"));
        assert!(left.right() <= right.left(), "{left:?} beside {right:?}");
        assert!(harness.document().find_test_id(BUTTON).is_none());
    }
}
