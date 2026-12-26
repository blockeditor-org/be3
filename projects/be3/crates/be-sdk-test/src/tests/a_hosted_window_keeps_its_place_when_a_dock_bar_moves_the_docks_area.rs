use super::*;
use beui::dock::TabId;
use beui::dock::styled::DockBarSurface;
use beui::dock::{
    DockAlign, DockBar, DockBarPlacement, DockEdge, DockPane, DockTab, DockWindow,
    DockWindowOpening, Docking, DockingLayout,
};
use beui::dock_host::styled::{DockHost, DockHostLayout};
use beui::{Pos2, Rect, Vec2, pos2, vec2};

const DISPLAY: Vec2 = vec2(900.0, 600.0);

thread_local! {
    static LAYOUT: std::cell::Cell<Option<DockingLayout<u64>>> = const { std::cell::Cell::new(None) };
    static HOST: std::cell::Cell<Option<DockHostLayout>> = const { std::cell::Cell::new(None) };
}

struct HostedRoot;

#[component]
impl BeuiRoot for HostedRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let _ = editor;
        let layout = DockingLayout::<u64>::new();
        LAYOUT.with(|held| held.set(Some(layout)));
        let host = DockHostLayout::new();
        HOST.with(|held| held.set(Some(host)));
        view! {
            <Root>
                <DockHost layout=host>
                    <Docking layout>
                        <DockPane id="main">
                            <DockTab id=1u64 title="Main">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockWindow
                            id="window"
                            opens={DockWindowOpening::At(Rect::from_min_size(pos2(200.0, 150.0), vec2(300.0, 200.0)))}
                        >
                            <DockPane id="window">
                                <DockTab id=4u64 title="Window">
                                    <Frame />
                                </DockTab>
                            </DockPane>
                        </DockWindow>
                        <DockBar
                            id=9u64
                            placement={DockBarPlacement::Beside(DockEdge::Bottom, DockAlign::Center)}
                        >
                            <DockBarSurface label="Tools">||
                                <Button label="Bar" />
                            </DockBarSurface>
                        </DockBar>
                    </Docking>
                </DockHost>
            </Root>
        }
    }
}

#[test]
fn a_hosted_window_keeps_its_place_when_a_dock_bar_moves_the_docks_area() {
    let mut test = BeuiTest::<HostedRoot>::editing(Uuid::new_v4());
    test.show_on_displays(&[(Rect::from_min_size(Pos2::ZERO, DISPLAY), 1.0)]);
    test.run();
    test.run();
    let layout = LAYOUT
        .with(std::cell::Cell::get)
        .expect("the app made its dock");
    let host = HOST
        .with(std::cell::Cell::get)
        .expect("the app made its dock");
    let was = host.window_rect(TabId::new(4)).expect("the window is open");
    let shown = test.desk_windows();
    assert!(
        matches!(shown[..], [window] if window.contains_rect(was)),
        "the host holds the dock's window where the dock placed it, though the window was built before it was hosted: {shown:?}, {was:?}"
    );

    layout.place_bar(
        &9,
        DockBarPlacement::Beside(DockEdge::Top, DockAlign::Center),
    );
    test.run();
    test.run();
    assert_eq!(
        test.desk_windows(),
        shown,
        "the host's window stays where it was when the dock's band moves to the top"
    );
    assert_eq!(
        host.window_rect(TabId::new(4)),
        Some(was),
        "and the dock still knows where it is, though its own area moved down under the band"
    );
}

test_editor!(HostedRoot);
