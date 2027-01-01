use super::*;

/// What the windows showed between which of the root's steps, when that was due and when it was
/// shown, a frame that changed nothing written nowhere and a moved layer in a few bytes.
#[test]
fn what_a_window_showed_reads_back_frame_by_frame() {
    let run = Run::new("frames");
    let module = guest(COUNTS);
    let mut app = recorded(&module, &run);
    app.start().unwrap();
    let began = Instant::now();
    let at = |ms: u64| began + Duration::from_millis(ms);

    let (fill, mut held) = (placed(1, 0.0, None), placed(2, 30.0, Some(1)));
    held.held = true;
    let shown = [
        vec![window(None, vec![fill.clone(), held.clone()])],
        // Nothing but where one is.
        vec![window(
            None,
            vec![
                fill.clone(),
                Placed {
                    held: false,
                    ..placed(2, 31.0, Some(2))
                },
            ],
        )],
        // Another window opens, and the layers change places.
        vec![
            window(None, vec![placed(2, 31.0, Some(2)), fill.clone()]),
            window(Some(0), vec![fill.clone()]),
        ],
        vec![
            window(None, Vec::new()),
            window(Some(0), vec![fill.clone()]),
        ],
        // And closes.
        vec![window(None, Vec::new())],
    ];
    for (windows, number) in shown.iter().zip(0_u64..) {
        app.step().unwrap();
        let made = at(number * 16);
        // Due before it was even made, and after.
        let due = [at(number * 16 + 20), at((number * 16).saturating_sub(3))];
        let due = due[number as usize % 2];
        run.reports.framed(made, Some(due), windows.clone());
        // The next says nothing new.
        run.reports
            .framed(at(number * 16 + 8), None, windows.clone());
    }
    run.reports.shown(at(16), at(40));

    let recording = run.recording();
    let frames = frames(&recording).unwrap();
    let read: Vec<(u64, WindowFrame)> = frames
        .iter()
        .map(|frame| (frame.steps, made(frame)))
        .collect();
    let [first, moved, two, gone, _] = shown;
    let written: Vec<(u64, WindowFrame)> = [
        (2, &first[0]),
        (3, &moved[0]),
        (4, &two[0]),
        (4, &two[1]),
        (5, &gone[0]),
    ]
    .map(|(steps, frame)| (steps, frame.clone()))
    .to_vec();
    assert_eq!(read, written);

    let after = |from: Duration, to: Option<Duration>| {
        to.map(|to| to.as_secs_f64() - from.as_secs_f64())
            .map(|after| (after * 1000.0).round())
    };
    assert_eq!(after(frames[0].at, Some(frames[1].at)), Some(16.0));
    assert_eq!(after(frames[0].at, frames[0].due), Some(20.0));
    assert_eq!(after(frames[1].at, frames[1].due), Some(-3.0));
    assert_eq!(after(frames[1].at, frames[1].shown), Some(24.0));
    assert!(frames[2].shown.is_none());
    let closed: Vec<_> = frames.iter().map(|frame| frame.closed).collect();
    let [None, None, None, closed, None] = closed[..] else {
        panic!("the one window closed, and its last frame ended: {closed:?}");
    };
    assert_eq!(after(frames[0].at, closed), Some(64.0));

    // One written whole has none of the layers before it, also where it has none itself.
    let mut whole = recording.clone();
    for layers in [vec![fill.clone()], Vec::new()] {
        let at = Duration::from_secs(50 - layers.len() as u64);
        let frame = window(None, layers);
        let written = crate::frames::written((at, None), &frame, None).expect("it is written");
        Entry::Framed(written.into()).write(&mut whole);
        let read = crate::frames(&whole).unwrap();
        assert_eq!(made(read.last().unwrap()), frame);
    }

    // As it was between its steps, the root replays as it ran.
    assert_eq!(steps(&mut replay(recording, &module)).len(), 6);
    let moved = crate::frames::written(
        (Duration::from_secs(60), None),
        &window(None, vec![fill.clone(), placed(2, 32.0, Some(3))]),
        Some(&window(None, vec![fill, placed(2, 31.0, Some(2))])),
    );
    assert!(moved.expect("it moved").len() < 24);
}
