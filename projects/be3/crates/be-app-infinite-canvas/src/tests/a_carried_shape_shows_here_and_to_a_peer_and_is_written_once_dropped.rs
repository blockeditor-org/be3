use super::*;

#[test]
fn a_carried_shape_shows_here_and_to_a_peer_and_is_written_once_dropped() {
    let mut shape = card();
    shape.text = "Plan".into();
    let mut mover = editor(std::slice::from_ref(&shape));
    mover.click("infinite-canvas.dock.tool.Select");
    let mut watcher = editor(std::slice::from_ref(&shape));
    join_session(&mut mover, &mut watcher);
    mover.presence_visible(true);
    mover.run();
    let mut shown = BTreeMap::new();
    let item = format!("infinite-canvas.entity.{}", shape.id);
    let label = format!("infinite-canvas.text.{}", shape.id);
    let (resting, written) = (mover.rect_of(&item), mover.rect_of(&label));

    let from = resting.center();
    let by = Vec2::new(120.0, 60.0);
    mover.pen(PenPhase::Down(PointerButton::Primary), from, 0.5);
    mover.pen(PenPhase::Move, from + by / 2.0, 0.5);
    mover.pen(PenPhase::Move, from + by, 0.5);
    assert_eq!(
        mover.rect_of(&item).center(),
        resting.center() + by,
        "the carried move shows here, from the block itself"
    );
    assert_eq!(
        mover.rect_of(&label).center(),
        written.center() + by,
        "its label goes with it"
    );
    assert_eq!(
        entities(&mover)[0].transform().center,
        CanvasPoint::new(by.x, by.y),
        "every view of the block on this device reads the held move"
    );
    mover.snapshot("a_carried_shape_shows_here_and_to_a_peer_and_is_written_once_dropped");
    assert_eq!(
        relay_session(&mut mover, &mut watcher, FIRST_PEER),
        0,
        "nothing of a move not yet dropped is written"
    );
    forward_presence(&mut mover, &mut watcher, &mut shown);
    assert_eq!(
        watcher.rect_of(&item).center(),
        resting.center() + by,
        "the peer draws the shape where it is carried, from the mover's held move"
    );
    watcher.snapshot("a_carried_shape_shows_to_a_peer_mid_move");

    mover.pen(PenPhase::Up(PointerButton::Primary), from + by, 0.0);
    assert!(
        relay_session(&mut mover, &mut watcher, FIRST_PEER) > 0,
        "the drop is sent"
    );
    forward_presence(&mut mover, &mut watcher, &mut shown);
    assert_eq!(entities(&watcher), entities(&mover), "the drop is written");
    assert_eq!(watcher.rect_of(&item).center(), resting.center() + by);

    undo(&mut mover);
    assert_eq!(
        entities(&mover)[0].transform().center,
        CanvasPoint::default(),
        "one undo takes the whole move back"
    );
}
