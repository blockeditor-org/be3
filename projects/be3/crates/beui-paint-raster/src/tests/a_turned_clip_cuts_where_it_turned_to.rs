use super::*;

#[test]
fn a_turned_clip_cuts_where_it_turned_to() {
    let mut frame = frame([255; 4]);
    frame.primitives[0].content = Content::RoundedRect(RoundedRect {
        rect: [0.0, 0.0, 8.0, 8.0],
        corner_radius: 0.0,
        stroke_width: 0.0,
        color: [255; 4],
        turn: Turn::NONE,
    });
    frame.primitives[0].rounds = vec![Round {
        rect: [0.0, 3.0, 8.0, 5.0],
        radii: [0.0; 4],
        turn: Turn {
            pivot: [4.0, 4.0],
            angle: std::f32::consts::FRAC_PI_2,
        },
    }];
    let painted = crate::render(&Snapshot::of(frame, BTreeMap::new()), 0).unwrap();
    assert_eq!(painted.get_pixel(4, 1).0, [255; 4]);
    assert_eq!(painted.get_pixel(1, 4).0, [0, 0, 0, 255]);
}
