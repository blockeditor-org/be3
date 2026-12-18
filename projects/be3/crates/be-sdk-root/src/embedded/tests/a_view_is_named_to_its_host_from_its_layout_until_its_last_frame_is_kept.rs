use super::*;
use be_sdk_api::ViewId;

const EDITOR: EditorInstanceId = EditorInstanceId(1);
const BODY: ScreenId = ScreenId(1);
const MENU: ScreenId = ScreenId(3);

fn on(screen: ScreenId, surface: u32) -> ScreenPlacement {
    ScreenPlacement {
        screen,
        instance: EDITOR,
        view: ViewId(7),
        surface,
        width: 300,
        height: 40,
        scale_factor_millis: 1000,
        raster_millis: 1000,
    }
}

/// A view its root stops showing (its tab left) is named to the host from the app's layout
/// until the layout that leaves it out is taken in, which keeps its last frame: never by
/// neither, so a host that hears the app let go of its surface before the root takes that
/// layout in (the page) keeps what it shows. An anchored view is named as one, not here.
#[test]
fn a_view_is_named_to_its_host_from_its_layout_until_its_last_frame_is_kept() {
    let mut run = Run::new(Session::new(HOST_NAME, None), false, Preferences::default());
    let anchored = |screen| screen == MENU;
    let layout = be_sdk_api::ScreenLayout {
        screens: vec![on(BODY, 9), on(MENU, 4)],
    };
    run.lay_out(layout, |_| None);
    assert_eq!(
        kept_screens(&run, anchored),
        vec![BODY],
        "laid out, the view is named, and the anchored one is not"
    );

    // The app lays out without it: its last frame is kept (the menu's, closed, is not), and it
    // is named still.
    run.lay_out(be_sdk_api::ScreenLayout { screens: vec![] }, |placement| {
        (placement.screen == BODY).then_some(*placement)
    });
    assert_eq!(
        kept_screens(&run, anchored),
        vec![BODY],
        "left out, its kept frame names it"
    );
}
