use super::*;

const PEN: Pen = Pen {
    pressure: 0.0,
    tilt: Vec2::ZERO,
    eraser: false,
};

/// Where the pointer is, and the frames the pen's hover drew.
fn hovered(panel: Option<Panel>) -> (Pos2, usize) {
    let mut rig = Rig::on(vec![display(1, "A", 32)], panel);
    rig.shows(&[("A", Some(RED))]);
    // The program's cursor, an 8 pixel square of white.
    rig.session.outputs.borrow_mut().image = Some(crate::cursors::Handed {
        pixels: be_lib_window_system::window::CursorPixels {
            width: 8,
            height: 8,
            hotspot: (0, 0),
            rgba: vec![255; 8 * 8 * 4].into(),
        },
        scale: 1.0,
    });
    rig.session.point(pos2(4.0, 4.0));
    assert!(rig.session.outputs.borrow().wants_frame());
    rig.session.present();
    rig.flip();
    rig.frames();

    // It comes near, moves over the screen and goes, never touching it.
    for (at, phase) in [
        (pos2(10.0, 10.0), PenPhase::Move),
        (pos2(20.0, 12.0), PenPhase::Move),
        (pos2(24.0, 12.0), PenPhase::Gone),
    ] {
        rig.session.pen_at(at, phase, PEN);
        rig.session.present();
        rig.flip();
    }
    let heard = &rig.asked.borrow().heard;
    let gone = Input::Pen {
        phase: PenPhase::Gone,
        pos: pos2(24.0, 12.0),
        pen: PEN,
    };
    assert_eq!(heard.last(), Some(&(WindowId::MAIN, gone)));
    (rig.session.pointer(), rig.frames().len())
}

#[test]
fn a_pen_leaves_the_pointer_drawn_on_e_paper_where_it_was() {
    let (pointer, frames) = hovered(Some(Panel::deaf()));
    assert_eq!((pointer, frames), (pos2(4.0, 4.0), 0));

    // On any other display it moves it: a tablet beside the screen has no other pointer.
    let (pointer, frames) = hovered(None);
    assert_eq!((pointer, frames), (pos2(24.0, 12.0), 3));
}
