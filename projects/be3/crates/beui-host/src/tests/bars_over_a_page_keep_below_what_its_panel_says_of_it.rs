use super::*;
use crate::dock::{
    DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockTab, Docking, DockingLayout,
    dock_page_top,
};

#[test]
fn bars_over_a_page_keep_below_what_its_panel_says_of_it() {
    let _root = crate::reactive::RootScope::new();
    let said = create_signal(0.0);
    let document = || {
        build_node(move || {
            let layout = DockingLayout::<u64>::new();
            view! {
                <dock_host::styled::DockHost>
                    <Docking layout focus=1u64>
                        <DockPane id="stage" bare=true>
                            <DockTab id=1u64 title="Page">|| {
                                dock_page_top(create_memo(move || said.get()));
                                view! {
                                    <Frame @test_id="content" />
                                }
                            }</DockTab>
                        </DockPane>
                        <DockBar
                            id=9u64
                            parent=1u64
                            placement={DockBarPlacement::Over(DockEdge::Top, DockAlign::Start)}
                        >
                            <TestToolBar />
                        </DockBar>
                    </Docking>
                </dock_host::styled::DockHost>
            }
        })
    };
    for size in [WIDE_VIEWPORT, PHONE_VIEWPORT] {
        said.set(0.0);
        let mut harness = Harness::sized(document(), size);
        let mut places = |said_down: f32| {
            said.set(said_down);
            for _ in 0..3 {
                harness.frame(Vec::new());
            }
            (
                harness.rect(harness.find("content")),
                harness.rect(harness.find("bar.9")),
            )
        };
        let (page, over) = places(0.0);
        let (same, below) = places(100.0);
        assert_eq!(page, same, "the panel keeps its room");
        assert_eq!(below, over.translate(vec2(0.0, 100.0)));
    }
}
