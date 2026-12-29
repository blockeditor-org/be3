use super::*;
use vello_common::kurbo::PathEl;

fn points(element: PathEl) -> Vec<Point> {
    match element {
        PathEl::MoveTo(p) | PathEl::LineTo(p) => vec![p],
        PathEl::QuadTo(p1, p2) => vec![p1, p2],
        PathEl::CurveTo(p1, p2, p3) => vec![p1, p2, p3],
        PathEl::ClosePath => Vec::new(),
    }
}

#[test]
fn a_rounded_path_is_the_path_kurbo_makes_of_the_rounded_rect() {
    let cases: [([f64; 4], [f32; 4]); 11] = [
        ([10.0, 20.0, 110.0, 70.0], [8.0; 4]),
        ([0.5, 0.5, 4.5, 4.5], [2.0; 4]),
        ([-3.0, 7.0, 40.0, 9.0], [1.0, 0.0, 1.0, 0.5]),
        ([0.0, 0.0, 100.0, 100.0], [0.0; 4]),
        ([0.0, 0.0, 760.0, 800.0], [366.0, 12.0, 0.5, 300.0]),
        // A corner kurbo splits into more cubics than one.
        ([0.0, 0.0, 900.0, 900.0], [400.0, 4.0, 4.0, 4.0]),
        ([5.0, 5.0, 25.0, 15.0], [-1.0, 5.0, 3.0, 5.0]),
        // Either side of the radius kurbo stops drawing a corner as one cubic (366.93).
        ([0.0, 0.0, 800.0, 800.0], [366.9; 4]),
        ([0.0, 0.0, 800.0, 800.0], [367.0; 4]),
        // An inverted rect.
        ([110.0, 70.0, 10.0, 20.0], [8.0; 4]),
        ([800.0, 800.0, 0.0, 0.0], [366.9, 2.0, 30.0, 0.0]),
    ];
    for ([x0, y0, x1, y1], radii) in cases {
        let bounds = Rect::new(x0, y0, x1, y1);
        let ours = rounded_path(bounds, radii);
        let [top_left, top_right, bottom_right, bottom_left] =
            fitted_radii([bounds.width(), bounds.height()], radii);
        let radii = RoundedRectRadii::new(top_left, top_right, bottom_right, bottom_left);
        let kurbos = RoundedRect::from_rect(bounds, radii).to_path(TOLERANCE);
        assert_eq!(
            ours.elements().len(),
            kurbos.elements().len(),
            "{bounds:?} {radii:?}"
        );
        for (mine, theirs) in ours.elements().iter().zip(kurbos.elements()) {
            assert_eq!(
                std::mem::discriminant(mine),
                std::mem::discriminant(theirs),
                "{bounds:?} {radii:?}"
            );
            for (a, b) in points(*mine).into_iter().zip(points(*theirs)) {
                assert!(
                    (a - b).hypot() < 1e-9,
                    "{bounds:?} {radii:?}: {mine:?} is not {theirs:?}"
                );
            }
        }
    }
}
