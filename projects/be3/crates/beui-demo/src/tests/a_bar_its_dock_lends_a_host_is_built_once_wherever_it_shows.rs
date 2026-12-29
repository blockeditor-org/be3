use super::*;
use beui::dock::{DockBar, DockHostLink, DockPane, DockState, DockTab, Docking, TabId};
use beui::dock_host::styled::DockHost;
use std::cell::Cell;
use std::rc::Rc;

thread_local! {
    static BUILT: Cell<usize> = const { Cell::new(0) };
}

#[component]
fn Tools() -> NodeId {
    BUILT.with(|built| built.set(built.get() + 1));
    view! {
        <Frame @test_id={"tools"} />
    }
}

/// A dock that lends its tab's tool bar to a host (`DockHost`'s `bars`, as an app's editor
/// lends its bars to its root) shows the bar itself until the host holds it, then the host
/// shows it, and the dock again once the host lets it go: one panel, built once, which the
/// bar's content measures throughout, wherever it shows.
#[test]
fn a_bar_its_dock_lends_a_host_is_built_once_wherever_it_shows() {
    let lender = Lender::new();
    let link: Rc<dyn DockHostLink> = lender.clone();
    let document = build(move || {
        view! {
            <Root>
                <DockHost bars={Some(link.clone())}>
                    <Docking>
                        <DockPane id="main">
                            <DockTab id=1u64 title="Page">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockBar id=9u64 parent=1u64>
                            <Tools />
                        </DockBar>
                    </Docking>
                </DockHost>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, Vec2::new(900.0, 600.0));
    for _ in 0..3 {
        test.frame(Vec::new());
    }
    assert_eq!(BUILT.with(Cell::get), 1, "the dock builds its bar");
    assert!(
        test.document().find_test_id("tools").is_some(),
        "and shows it"
    );

    let bar = lender.declared().bars[0].tab;
    lender.hold(DockState::new(Vec::<TabId>::new()));
    test.frame(Vec::new());
    let placed = lender.takes(&mut test, bar);
    test.frame(Vec::new());
    assert_eq!(
        BUILT.with(Cell::get),
        1,
        "the host shows the panel the dock built, not one of its own"
    );

    placed.dispose();
    lender.holds.set(None);
    for _ in 0..2 {
        test.frame(Vec::new());
    }
    assert_eq!(BUILT.with(Cell::get), 1, "nor does the dock build it again");
    assert!(
        test.document().find_test_id("tools").is_some(),
        "which shows it again"
    );
}
