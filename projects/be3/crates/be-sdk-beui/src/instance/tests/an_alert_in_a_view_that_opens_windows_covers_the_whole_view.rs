use super::*;
use beui::reactive::*;

struct AlertRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for AlertRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use beui::styled::{Dialog, DialogKind, Frame, Text};
        let _ = editor;
        view! {
            <beui::styled::Root>
                <beui::styled::List spacing=beui::styled::Space::None>
                    <Frame />
                    <Dialog open=true kind=DialogKind::Alert title="Discard?" on_dismiss={|| {}}>
                        <Text>"Body"</Text>
                    </Dialog>
                </beui::styled::List>
            </beui::styled::Root>
        }
    }
}

#[test]
fn an_alert_in_a_view_that_opens_windows_covers_the_whole_view() {
    let mut session = session::<AlertRoot>(Uuid::new_v4());
    let (placement, mut request) = dock_screen(View::MAIN, 0, false);
    request.windows = true;
    session.place(&[placement], &[request]);
    let mut opened = Vec::new();
    for _ in 0..3 {
        session.frame(&[View::MAIN.id]);
        let mut commit = be_sdk_api::LayoutCommit {
            serial: 0,
            sizes: Vec::new(),
            reports: Vec::new(),
            windows: Vec::new(),
            children: Vec::new(),
            window_requests: Vec::new(),
            docks: Vec::new(),
            editors: Vec::new(),
            views: Vec::new(),
        };
        session.commit(&mut commit);
        opened.extend(commit.window_requests);
    }
    let levels: Vec<_> = opened
        .iter()
        .filter_map(|request| match request {
            be_sdk_api::WindowRequest::Open(open) => Some(open.level),
            _ => None,
        })
        .collect();
    assert_eq!(
        levels,
        [be_sdk_api::WindowLevel::Normal],
        "the alert opens as a window of its own, at the normal level: an app's dialog never \
         floats over other programs while its cover blocks only the app's view: {opened:?}"
    );
    let report = session.report(View::MAIN.id).expect("the frame reports");
    // But for where the alert's own window is, which takes its presses itself.
    for corner in [(1.0, 1.0), (399.0, 1.0), (1.0, 599.0), (399.0, 599.0)] {
        let at = be_sdk_api::Pos2::new(corner.0, corner.1);
        assert!(
            report.floating.iter().any(|rect| rect.contains(at)),
            "its cover blocks the whole view it is opened over, not a corner the size of its \
             window: {:?}",
            report.floating
        );
    }
}
