use super::*;
use beui::dock::{
    DockAlign, DockBar, DockBarPlacement, DockChrome, DockEdge, DockPane, DockTab, Docking,
    provide_dock_chrome,
};
use beui::dock_host::styled::DockHost;
use std::cell::Cell;

#[component]
fn CountedTools(built: Rc<Cell<u32>>) -> NodeId {
    built.set(built.get() + 1);
    view! {
        <Text @test_id={"tools"}>"Tools"</Text>
    }
}

/// A dock that draws itself leaves out its bars of chrome while another shows its own in their
/// place, whether or not a host held them, and builds nothing anew once it has them back.
#[test]
fn bars_of_chrome_another_holds_take_no_room_and_are_whole_again_at_once() {
    let lender = Lender::new();
    let link: Rc<dyn DockHostLink> = lender.clone();
    let chrome = OwnedSignal::new(DockChrome::Shown);
    let given = chrome.read_only();
    let built = Rc::new(Cell::new(0));
    let builds = Rc::clone(&built);
    let document = build(move || {
        provide_dock_chrome(create_memo(move || given.get()));
        view! {
            <Root>
                <DockHost bars={Some(link.clone())}>
                    <Docking>
                        <DockPane id="main">
                            <DockTab id=1u64 title="Page">
                                <Frame @test_id={"page"} height=Length::FILL />
                            </DockTab>
                        </DockPane>
                        <DockBar
                            id=8u64
                            parent=1u64
                            placement=DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::Center)
                            chrome=true
                        >
                            <CountedTools built={Rc::clone(&builds)} />
                        </DockBar>
                        <DockBar
                            id=9u64
                            parent=1u64
                            placement=DockBarPlacement::Over(DockEdge::Top, DockAlign::End)
                        >
                            <Text @test_id={"always"}>"Always"</Text>
                        </DockBar>
                    </Docking>
                </DockHost>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, Vec2::new(900.0, 600.0));
    let shows = |test: &mut DocumentTest| {
        settle(test);
        assert!(test.document().find_test_id("always").is_some());
        let tools = test.document().find_test_id("tools").is_some();
        (tools, test.rect_of("page").height())
    };
    let (shown, page) = shows(&mut test);
    assert!(shown);

    chrome.set(DockChrome::Held);
    let (shown, whole) = shows(&mut test);
    assert!(!shown && whole > page + 10.0, "{page} of {whole}");
    chrome.set(DockChrome::Shown);
    assert_eq!(shows(&mut test), (true, page));

    let declared = lender.declared();
    lender.hold(DockState::from_spec(&declared.spec));
    let taken = lender.takes(&mut test, declared.bars[0].tab);
    chrome.set(DockChrome::Held);
    taken.dispose();
    assert_eq!(shows(&mut test), (false, whole), "the host lets go of it");
    lender.holds.set(None);
    chrome.set(DockChrome::Shown);
    assert_eq!(shows(&mut test), (true, page));
    assert_eq!(built.get(), 1);

    chrome.set(DockChrome::Hidden);
    assert_eq!(shows(&mut test), (false, whole));
}
