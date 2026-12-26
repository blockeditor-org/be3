use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, Docking, DockingLayout};
use crate::dock_host::styled::DockHostLayout;

/// The host cancels every pointer of a program that goes to the background; a pane that goes hears
/// nothing more of the pointer over it.
#[test]
fn a_secondary_drag_called_off_or_whose_pane_goes_leaves_the_split_as_it_was() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let host = DockHostLayout::new();
    let document = build_node(move || {
        let pane = |id: u64| {
            view! {
                <DockPane id={format!("pane {id}")}>
                    <DockTab id title={format!("Tab {id}")}>
                        <Frame @test_id={format!("body.{id}")} />
                    </DockTab>
                </DockPane>
            }
        };
        let modifier = Some(Modifiers::LOGO);
        view! {
            <dock_host::styled::DockHost layout=host drag_modifier=modifier>
                <Docking layout focus=1u64>
                    <DockSplit id="outer">
                        {pane(1)}
                        <DockSplit id="inner" direction={crate::Direction::Vertical}>
                            {pane(2)}
                            {pane(3)}
                        </DockSplit>
                    </DockSplit>
                </Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let width = |harness: &Harness| harness.rect(harness.find("body.1")).width();
    let was = width(&harness);
    let drag = |harness: &mut Harness| {
        let body = harness.rect(harness.find("body.2"));
        let from = pos2(body.left() + 10.0, body.center().y);
        harness.frame(vec![
            Input::PointerMoved(from),
            Input::Modifiers(Modifiers::LOGO),
        ]);
        harness.down(from, PointerButton::Secondary);
        harness.frame(vec![Input::PointerMoved(from + vec2(60.0, 0.0))]);
        harness.frame(Vec::new());
        assert_eq!(width(harness), was + 60.0);
        assert!(host.carries());
    };

    drag(&mut harness);
    harness.frame(vec![Input::PointersCancelled]);
    harness.settle();
    assert!(!host.carries(), "called off");
    assert_eq!(width(&harness), was);

    drag(&mut harness);
    let mut state = host.state().get_untracked();
    let surface = state.main();
    let second = state.leaves(surface)[1];
    let second = state.active_tab(second).expect("a tab");
    state.remove(second);
    host.restore(state);
    harness.settle();
    assert!(!host.carries(), "gone with its pane");
    assert_eq!(width(&harness), was);
}
