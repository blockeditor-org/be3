use super::*;

thread_local! {
    static SCALES: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
    static LAID: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
}

#[beui::reactive::component]
fn ScaledBody() -> beui::NodeId {
    use beui::reactive::*;
    use beui::styled::ListItem;
    let scale = pixels_per_point();
    create_effect(move || {
        let scale = scale.get();
        SCALES.with(|scales| scales.borrow_mut().push(scale));
    });
    let third = view! {
        <beui::styled::Frame />
    };
    let measured = measure(third);
    create_effect(move || {
        if let Some(measured) = measured.get() {
            LAID.with(|laid| laid.borrow_mut().push(measured.size.x));
        }
    });
    view! {
        <beui::styled::List direction=beui::Direction::Horizontal spacing=beui::styled::Space::None>
            <ListItem grow=1.0>{third}</ListItem>
            <ListItem grow=1.0>
                <beui::styled::Frame />
            </ListItem>
            <ListItem grow=1.0>
                <beui::styled::Frame />
            </ListItem>
        </beui::styled::List>
    }
}

struct ScaledRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for ScaledRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use beui::dock::{DockPane, DockTab, Docking, DockingLayout};
        use beui::reactive::*;
        let _ = editor;
        let layout = DockingLayout::<u64>::new();
        view! {
            <beui::styled::Root>
                <Docking layout>
                    <DockPane id="tabs">
                        <DockTab id=1u64 title="One">
                            <ScaledBody />
                        </DockTab>
                    </DockPane>
                </Docking>
            </beui::styled::Root>
        }
    }
}

/// Shows the main view at one pixel per point and, on a display of 2.5, the tab.
fn show(session: &mut EditorSession, tab: Option<u64>) {
    let mut screens = vec![dock_screen(View::MAIN, 0, true)];
    if let Some(screen) = tab {
        let (mut placement, mut request) = dock_screen(View::dock(ViewId(1)), screen, true);
        placement.scale_factor_millis = 2500;
        placement.raster_millis = 2500;
        request.metrics.scale_factor = 2.5;
        request.metrics.raster = 2.5;
        screens.push((placement, request));
    }
    let framed: Vec<_> = screens.iter().map(|(_, asked)| (asked.view, 0)).collect();
    let (placements, requests): (Vec<_>, Vec<_>) = screens.into_iter().unzip();
    session.place(&placements, &requests);
    session.frame(&framed);
    session.frame(&framed);
}

#[test]
fn a_tab_shown_again_on_a_display_of_its_own_scale_is_laid_out_at_it() {
    let mut session = session::<ScaledRoot>(Uuid::new_v4());
    show(&mut session, None);
    session
        .host()
        .receive_dock_updates(vec![hosted_tabs(&[1], &[1], Some(1))]);
    show(&mut session, None);

    show(&mut session, Some(1));
    show(&mut session, None);
    show(&mut session, Some(1));

    assert_eq!(
        SCALES.with(|scales| scales.borrow().clone()),
        [2.5],
        "what it shows reads its display's scale from the start, and again once it is back"
    );
    assert_eq!(
        LAID.with(|laid| laid.borrow().clone()),
        [166.8, 166.8],
        "a third of it ends on its display's pixels, laid out once each time it is shown"
    );
}
