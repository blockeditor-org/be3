use super::*;

#[test]
fn a_value_past_full_shows_how_far_past() {
    let close = |value: f32, past_full: Option<f32>, expected: (f32, f32, f32)| {
        let (before, full, past, rest) = value_spans(value, past_full);
        before == 0.0
            && (full - expected.0).abs() < 1e-5
            && (past - expected.1).abs() < 1e-5
            && (rest - expected.2).abs() < 1e-5
    };
    assert!(close(0.4, Some(1.5), (0.4, 0.0, 0.6)));
    assert!(close(1.0, Some(1.5), (1.0, 0.0, 0.0)));
    assert!(
        close(1.2, Some(1.5), (1.0 / 1.5, 0.2 / 1.5, 0.2)),
        "past full the bar reaches to its most, the part past full apart"
    );
    assert!(close(2.0, Some(1.5), (0.5, 0.5, 0.0)), "or to the value, past that");
    assert!(close(1.2, None, (1.2, 0.0, -0.2)), "without it nothing is past full");
}
