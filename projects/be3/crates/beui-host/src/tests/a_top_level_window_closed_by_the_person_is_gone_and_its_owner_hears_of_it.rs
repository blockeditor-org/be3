use super::*;
use crate::native::testing::{Showing, Stepped};
use crate::reactive::*;
use crate::unstyled::Window;
use crate::top_level_placement;
use crate::{WindowHandle, WindowId, WindowPlacement, WindowReport};
use be_lib_window_system::window::WindowSize;

/// The person swipes a window's card away: the program hears that it closed, shows it nowhere, and
/// goes on in its main window. One its owner closes is the system's to take away.
#[test]
fn a_top_level_window_closed_by_the_person_is_gone_and_its_owner_hears_of_it() {
    let _root = RootScope::new();
    let (first, second) = (WindowId::next(), WindowId::next());
    let open = create_signal(vec![first, second]);
    let document = build_node(move || {
        let top_level = top_level_placement();
        view! {
            <List spacing=0.0>
                <ForEach value={open}>|window: WindowId|
                    <Window
                        id={window}
                        size={vec2(10.0, 10.0)}
                        placement={move || top_level.get().unwrap_or(WindowPlacement::AtPointer)}
                        title={Some("A window".to_owned())}
                        icon={Some(crate::icons::ICON_FILE_TEXT)}
                        on_report={move |report: WindowReport| {
                            if let WindowReport::Closed(closed) = report {
                                open.update(|open| open.retain(|open| *open != closed));
                            }
                        }}
                    >|_: WindowHandle|
                        <Frame />
                    </Window>
                </ForEach>
            </List>
        }
    });
    let mut stepped = Stepped::with_top_levels(
        context(),
        Showing(document),
        WindowSize {
            size: vec2(300.0, 200.0),
            scale: 1.0,
        },
    );
    let windows = |stepped: &mut Stepped| {
        for _ in 0..3 {
            stepped.frame(Vec::new());
        }
        let windows = stepped.runner().windows().iter();
        windows.map(|window| window.id).collect::<Vec<_>>()
    };
    assert_eq!(windows(&mut stepped), [WindowId::MAIN, first, second]);
    let appearance = stepped.runner().windows()[1].state.appearance.clone();
    assert_eq!(appearance.title.as_deref(), Some("A window"));
    let icon = appearance.icon.expect("the system lists it by its icon");
    assert_eq!(icon.coverage.len(), (icon.side * icon.side) as usize);
    assert!(icon.coverage.iter().any(|covered| *covered > 0));

    stepped.simulate(|system, app| system.close(app, second));
    assert_eq!(windows(&mut stepped), [WindowId::MAIN, first]);
    assert_eq!(open.get_untracked(), [first], "its owner heard");

    open.set(Vec::new());
    assert_eq!(windows(&mut stepped), [WindowId::MAIN]);
    let simulation = stepped.simulation().expect("the platform is simulated");
    assert!(
        be_lib_window_system::platform::PlatformHandle::surface(simulation, first).is_none(),
        "the system took it away"
    );
}
