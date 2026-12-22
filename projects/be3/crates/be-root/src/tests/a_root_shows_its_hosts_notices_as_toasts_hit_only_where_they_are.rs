use be_lib_geometry::pos2;
use be_lib_layers::Area;
use be_wasm_host_types::Notice;

use super::*;
use crate::{ROOT_LAYER, TOAST_LAYER, TOAST_SURFACE};

/// Well past the time an ordinary toast shows for (beui's `TOAST_DURATION`), in nanoseconds.
const PAST_ITS_TIME: u64 = 60_000_000_000;
/// Long enough a frame, in nanoseconds, that a few of them see a toast slide all the way in
/// or out.
const FRAME: u64 = 100_000_000;
/// When the toasts have slid in and rest, well before an ordinary one's time is up.
const SETTLED: u64 = 1_000_000_000;

#[test]
fn a_root_shows_its_hosts_notices_as_toasts_hit_only_where_they_are() {
    let mut root = embedding();
    let toasts = |done: &FrameDone| layer_of(done, TOAST_LAYER);
    let first = step(&mut root, 1);
    assert!(
        toasts(&first).is_none(),
        "with no notice, no toasts' layer shows or takes input"
    );

    // The host shows a failure, which offers its report, and a refusal.
    root.show_notices(vec![
        Notice {
            id: 1,
            message: "This device could not save the draft.".to_owned(),
            failure: true,
            report: Some("the disk is full".to_owned()),
            link: None,
        },
        Notice {
            id: 2,
            message: "Only the owner can rename this folder.".to_owned(),
            failure: false,
            report: None,
            link: None,
        },
    ]);
    // The root hears them as it steps, and draws them in a frame it then asks for.
    (2..12)
        .map(|time| step(&mut root, time))
        .find(|done| toasts(done).is_some())
        .expect("the root shows its host's notices within a few frames");
    // They slide in from the side; once they rest, they are hit where they are drawn.
    let drawn = step(&mut root, SETTLED);
    let layer = toasts(&drawn).expect("the toasts' layer shows");
    assert_eq!(
        shown(&drawn).last(),
        Some(&TOAST_LAYER),
        "the toasts show over everything else"
    );
    assert!(
        !layer.input.focuses,
        "a press on a toast never takes the focus"
    );
    let Area::Region(rects) = &layer.input.hit else {
        panic!(
            "the toasts' layer is hit only where a toast is: {:?}",
            layer.input.hit
        );
    };
    let hit = |x: f32, y: f32| rects.iter().any(|rect| rect.contains(pos2(x, y)));
    let (width, height) = WINDOW;
    assert!(
        hit(width - 40.0, 40.0),
        "a toast at the top right takes a press there: {rects:?}"
    );
    assert!(
        !hit(10.0, 10.0) && !hit(width - 40.0, height - 40.0),
        "past the toasts, a press reaches what lies under them: {rects:?}"
    );
    // As the root's router hits its layers: the root's own surface under the toasts' takes a
    // press beside them, and the toasts one on them.
    let windows = LayerList::decode(
        drawn
            .layers
            .as_deref()
            .expect("the root host fills in the layers"),
    )
    .expect("the frame is a layer list");
    let layers = &windows.windows[0].layers;
    let under = |x: f32, y: f32| {
        layers
            .iter()
            .rev()
            .find(|layer| layer.shown && layer.takes(pos2(x, y)))
            .map(|layer| layer.id)
    };
    assert_eq!(
        under(10.0, 10.0),
        Some(ROOT_LAYER),
        "a press beside the toasts reaches what lies under them"
    );
    assert_eq!(under(width - 40.0, 40.0), Some(TOAST_LAYER));
    // The first toast, the failure, is at the top right, where the accepted painting shows it:
    // its close button at its top right, its action under its message, at the right.
    let close = pos2(width - 40.0, 36.0);
    let action = pos2(width - 52.0, 72.0);

    // What beui drew: the failure as an alert with its action, the refusal under it.
    let mut time = SETTLED;
    let painting = painting_of(&mut root, &mut time, TOAST_SURFACE);
    beui_paint_snapshot::assert_painting(
        "a_root_shows_its_hosts_notices_as_toasts_hit_only_where_they_are",
        painting,
    );
    assert!(
        root.take_dismissed_notices().is_empty(),
        "nothing answered the notices yet"
    );

    // Pressed through the root's router: the failure's Copy report, which the root does with
    // its own host and which ends the failure.
    assert_eq!(
        press(&mut root, &mut time, action),
        vec![1],
        "pressing the failure's action ends it"
    );
    let copies = root.take_copies();
    let [copy] = copies.as_slice() else {
        panic!("the root copied once, got {copies:?}");
    };
    let copied: Vec<_> = copy
        .iter()
        .map(|item| {
            be_sdk_api::ops::decode::<be_lib_ui_types::ClipItem>(item)
                .and_then(|item| item.as_text())
        })
        .collect();
    assert_eq!(
        copied,
        vec![Some("the disk is full".to_owned())],
        "it copied the report with its host's clipboard"
    );

    // The refusal goes when its time is up, which the root tells its host; a failure stays
    // until the person answers it.
    let answers: Vec<_> = (0..10)
        .flat_map(|frame| {
            step(&mut root, PAST_ITS_TIME + frame * FRAME);
            root.take_dismissed_notices()
        })
        .collect();
    assert_eq!(
        answers,
        vec![2],
        "the refusal is dismissed once its time is up"
    );

    // A notice with a link offers Open, which the root opens with its host's `open-page` and
    // which ends it.
    let mut time = PAST_ITS_TIME + 10 * FRAME;
    let link = "https://example.com/release".to_owned();
    root.show_notices(vec![Notice {
        id: 3,
        message: "A new version of the app is ready.".to_owned(),
        failure: true,
        report: None,
        link: Some(link.clone()),
    }]);
    settle(&mut root, &mut time);
    assert_eq!(
        press(&mut root, &mut time, action),
        vec![3],
        "pressing Open ends the notice"
    );
    assert_eq!(
        root.take_pages(),
        vec![link],
        "and opens its link with the host"
    );

    // A failure's close button dismisses it.
    root.show_notices(vec![Notice {
        id: 4,
        message: "This device could not save the draft.".to_owned(),
        failure: true,
        report: None,
        link: None,
    }]);
    settle(&mut root, &mut time);
    assert_eq!(
        press(&mut root, &mut time, close),
        vec![4],
        "pressing its close button dismisses it"
    );
    assert!(root.take_copies().is_empty() && root.take_pages().is_empty());
}

/// Presses `at` through the root's router, then draws a few frames on from `*time`, answering
/// the notices it dismissed meanwhile.
fn press(root: &mut Root, time: &mut u64, at: be_lib_geometry::Pos2) -> Vec<u64> {
    root.input(None, 1.0, be_lib_ui_types::input::encode(&click(at)))
        .expect("the root takes input");
    (0..5)
        .flat_map(|_| {
            *time += FRAME;
            step(root, *time);
            root.take_dismissed_notices()
        })
        .collect()
}

/// Draws frames from `*time` until the toasts shown slid in and rest.
fn settle(root: &mut Root, time: &mut u64) {
    for _ in 0..12 {
        *time += FRAME;
        step(root, *time);
    }
}
