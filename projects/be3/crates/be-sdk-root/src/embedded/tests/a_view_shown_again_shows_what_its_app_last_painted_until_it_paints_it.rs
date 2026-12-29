use super::*;
use be_sdk_api::{ParentView, ViewId, ViewportMetrics};

const EDITOR: EditorInstanceId = EditorInstanceId(1);
/// A dock bar's view, hidden and shown again with its tab.
const BAR: ScreenId = ScreenId(2);

/// The editor's main view, which the root asks for throughout, so its editor stays open.
fn main_request() -> ScreenRequest {
    ScreenRequest {
        screen: ScreenId(1),
        instance: EDITOR,
        view: ViewId::MAIN,
        placement: be_sdk_api::ViewPlacement::Parent(ParentView::Main),
        frame: None,
        metrics: ViewportMetrics {
            logical: vec2(300.0, 40.0),
            visible: pos2(0.0, 0.0),
            pixel_width: 300,
            pixel_height: 40,
            scale_factor: 1.0,
            raster: 1.0,
        },
        windows: false,
        host_place: None,
        origin: None,
        docked: false,
        anchor_space: None,
        fit: false,
        shown: be_sdk_api::EditorShown::default(),
        insets: Default::default(),
        effects: Default::default(),
    }
}

fn on(screen: ScreenId, surface: u32) -> ScreenPlacement {
    ScreenPlacement {
        screen,
        instance: EDITOR,
        view: ViewId(7),
        surface,
        width: 300,
        height: 40,
        scale_factor: 1.0,
        raster: 1.0,
    }
}

/// The root as `Embedded` keeps it: the app's run and what it last painted of each screen.
struct Root {
    run: Run<()>,
    painted: HashMap<ScreenId, ScreenPlacement>,
}

impl Root {
    /// The app lays out `screens`, as `Heard::Layout` takes it in.
    fn laid_out(&mut self, screens: Vec<ScreenPlacement>) {
        let layout = be_sdk_api::ScreenLayout { screens };
        let kept = frames_kept(&self.run, &self.painted, |_| false);
        self.painted
            .retain(|screen, _| layout.placement(*screen).is_some());
        self.run
            .lay_out(layout, |placement| kept.get(&placement.screen).copied());
        release_frames_kept(&mut self.run, &mut self.painted);
    }

    /// The app presents a frame that painted `painted`, as `Heard::Presented` takes it in.
    fn presented(&mut self, painted: &[ScreenPlacement]) {
        let release = self.run.shown.presented();
        for placement in painted {
            self.painted.insert(placement.screen, *placement);
        }
        if release.kept {
            release_frames_kept(&mut self.run, &mut self.painted);
        }
    }

    /// The surface the bar's layer shows, if it has one.
    fn shown(&self) -> Option<u32> {
        shown_from(&self.run, &self.painted, BAR).map(|placement| placement.surface)
    }
}

/// An app need not paint a view again that did not change: a dock bar shown again on a new
/// surface by a present that painted only the editor's other view shows what its app last
/// painted of it, and hidden and shown again before its app paints it, still does, rather than
/// no layer at all.
#[test]
fn a_view_shown_again_shows_what_its_app_last_painted_until_it_paints_it() {
    let mut run = Run::new(Session::new(HOST_NAME, None), Preferences::default());
    run.screens = vec![main_request()];
    let mut root = Root {
        run,
        painted: HashMap::default(),
    };
    root.laid_out(vec![on(ScreenId(1), 1), on(BAR, 8)]);
    root.presented(&[on(ScreenId(1), 1), on(BAR, 8)]);
    assert_eq!(root.shown(), Some(8), "the bar shows what its app painted");

    root.laid_out(vec![on(ScreenId(1), 1)]);
    assert_eq!(root.shown(), Some(8), "hidden, its last frame is kept");

    root.laid_out(vec![on(ScreenId(1), 1), on(BAR, 10)]);
    assert_eq!(
        root.shown(),
        Some(8),
        "shown again on a new surface, it shows its last frame until its app draws it"
    );
    root.presented(&[on(ScreenId(1), 1)]);
    assert_eq!(
        root.shown(),
        Some(8),
        "a present that did not paint it leaves it showing what its app last painted"
    );

    root.laid_out(vec![on(ScreenId(1), 1)]);
    assert_eq!(
        root.shown(),
        Some(8),
        "hidden again before its app painted it, what it last painted is kept"
    );
    assert!(
        root.run.retained_surfaces().contains(&8),
        "and its surface is held for it"
    );
    root.laid_out(vec![on(ScreenId(1), 1), on(BAR, 12)]);
    assert_eq!(
        root.shown(),
        Some(8),
        "shown again, it shows that frame at once"
    );
    root.presented(&[on(ScreenId(1), 1), on(BAR, 12)]);
    assert_eq!(
        root.shown(),
        Some(12),
        "once its app paints it, the bar shows that"
    );
}
