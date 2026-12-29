use super::*;
use beui::dock::{
    DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockTab, Docking, use_dock_bar,
};
use beui::dock_host::styled::DockHost;

#[component]
fn Tools(name: &'static str) -> NodeId {
    let bar = use_dock_bar().expect("it is in a bar");
    let upright = create_memo(move || bar.direction() == beui::Direction::Vertical);
    let long = |long: bool| Length::Size(Size::Custom(if long { 120.0 } else { 24.0 }));
    let width = create_memo(move || long(!upright.get()));
    let height = create_memo(move || long(upright.get()));
    view! {
        <Frame @test_id={name} width={width} height={height} />
    }
}

/// The host has the views of the bars it holds some frames after it says that it holds them, each in
/// its own time: until then the dock shows each, where the host has it.
#[test]
fn a_bar_its_dock_lends_a_host_shows_where_that_has_it_until_the_host_takes_it() {
    let lender = Lender::new();
    let link: Rc<dyn DockHostLink> = lender.clone();
    let document = build(move || {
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
                        >
                            <Tools name="tools" />
                        </DockBar>
                        <DockBar
                            id=9u64
                            parent=1u64
                            placement=DockBarPlacement::Over(DockEdge::Top, DockAlign::End)
                        >
                            <Tools name="zoom" />
                        </DockBar>
                    </Docking>
                </DockHost>
            </Root>
        }
    });
    let mut test = DocumentTest::new(document, Vec2::new(900.0, 600.0));
    let place = |test: &mut DocumentTest, name: &str| {
        settle(test);
        test.document().find_test_id(name)?;
        Some(test.rect_of(name))
    };
    let lent = place(&mut test, "tools").expect("the dock shows its bar");
    assert!(lent.center().y > 500.0 && lent.width() > lent.height());
    let zoom = place(&mut test, "zoom");
    assert!(zoom.is_some());
    let above = test.rect_of("page");

    let declared = lender.declared();
    let [tools, zooms] = [0, 1].map(|at| declared.bars[at].tab);
    let mut state = DockState::from_spec(&declared.spec);
    state.set_bar_placement(
        tools,
        DockBarPlacement::Beside(DockEdge::Left, DockAlign::Center),
    );
    lender.hold(state.clone());
    let moved = place(&mut test, "tools").expect("the host does not show it yet");
    assert!(moved.center().x < 100.0 && moved.width() < moved.height());
    assert_eq!(place(&mut test, "zoom"), zoom);

    let origin = pos2(300.0, 300.0);
    let edge = DockEdge::Right;
    state.set_bar_placement(tools, DockBarPlacement::Window { edge, origin });
    lender.hold(state.clone());
    let kept = place(&mut test, "tools").expect("its window is not there yet");
    assert!(kept.center().x > 800.0 && kept.width() < kept.height());
    let page = test.rect_of("page");
    assert!(
        page.width() == 900.0 && page.height() > above.height(),
        "a window takes no room from the page: {page:?}, and the bar beneath it did: {above:?}"
    );

    state.set_bar_hidden(tools, true);
    lender.hold(state.clone());
    assert_eq!(place(&mut test, "tools"), None, "the host hides it");
    assert_eq!(place(&mut test, "zoom"), zoom);

    state.set_bar_hidden(tools, false);
    lender.hold(state);
    assert_eq!(place(&mut test, "tools"), Some(kept));
    let zoom = place(&mut test, "zoom");
    let taken = lender.takes(&mut test, zooms);
    assert_eq!(place(&mut test, "zoom"), None, "the host shows it");
    assert!(place(&mut test, "tools").is_some(), "but not this one");

    taken.dispose();
    lender.holds.set(None);
    assert_eq!(place(&mut test, "zoom"), zoom);
    assert_eq!(place(&mut test, "tools"), Some(kept), "it stays there");
}
