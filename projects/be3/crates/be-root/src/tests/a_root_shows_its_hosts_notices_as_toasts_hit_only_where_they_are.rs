use be_lib_geometry::{Rect, pos2};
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
    // They slide in from beneath; once they rest, they are hit where they are drawn.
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
    let rects = cards(&layer);
    let [failure, refusal] = rects.as_slice() else {
        panic!("it is hit only where its toasts are: {rects:?}");
    };
    let hit = |x: f32, y: f32| rects.iter().any(|rect| rect.contains(pos2(x, y)));
    let (width, height) = WINDOW;
    assert!(
        (refusal.center().x - width / 2.0).abs() < 1.0
            && (height - refusal.bottom() - 16.0).abs() < 1.0
            && failure.bottom() < refusal.top(),
        "they stack upwards from the middle of the window's foot, the newest at the bottom: {rects:?}"
    );
    assert!(
        !hit(10.0, 10.0) && !hit(width / 2.0, (failure.bottom() + refusal.top()) / 2.0),
        "beside and between the toasts, a press reaches what lies under them: {rects:?}"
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
    let on = failure.center();
    assert_eq!(under(on.x, on.y), Some(TOAST_LAYER));
    // Its button is beside its text, and its X at its end, as the accepted painting shows.
    let close = |card: Rect| pos2(card.right() - 20.0, card.center().y);
    let action = |card: Rect| pos2(card.right() - 70.0, card.center().y);
    let failure = *failure;

    // What beui drew: the failure as an alert with its action, the refusal beneath it.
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
        press(&mut root, &mut time, action(failure)),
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
    let card = settle(&mut root, &mut time);
    assert_eq!(
        press(&mut root, &mut time, action(card)),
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
    let card = settle(&mut root, &mut time);
    assert_eq!(
        press(&mut root, &mut time, close(card)),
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

/// Draws frames from `*time` until the toast shown slid in and rests, and where that is.
fn settle(root: &mut Root, time: &mut u64) -> Rect {
    let mut card = None;
    for _ in 0..12 {
        *time += FRAME;
        let done = step(root, *time);
        card = layer_of(&done, TOAST_LAYER).and_then(|layer| cards(&layer).first().copied());
    }
    card.expect("a toast shows")
}

/// Where the toasts' layer is hit.
fn cards(layer: &be_lib_layers::Layer) -> Vec<Rect> {
    match &layer.input.hit {
        Area::Region(rects) => rects.clone(),
        hit => panic!("the toasts' layer is hit only where a toast is: {hit:?}"),
    }
}
