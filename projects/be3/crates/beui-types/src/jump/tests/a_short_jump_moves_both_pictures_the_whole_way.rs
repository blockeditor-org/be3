use super::*;

#[test]
fn a_short_jump_moves_both_pictures_the_whole_way() {
    let jump = Jump::new(480.0, 400.0, 80.0);
    assert!(!jump.fades());
    let first = jump.at(Duration::ZERO).unwrap();
    assert!(first.old.abs() < 0.01 && (first.new - 480.0).abs() < 0.01);
    let mut last = first.new;
    for elapsed in [20, 90, 179] {
        let frame = jump.at(Duration::from_millis(elapsed)).unwrap();
        assert!((frame.new - frame.old - 480.0).abs() < 0.01);
        assert_eq!((frame.old_opacity, frame.new_opacity), (1.0, 1.0));
        assert!(frame.new < last);
        last = frame.new;
    }
    assert_eq!(jump.at(Duration::from_millis(180)), None);
    assert!(
        Jump::new(480.0, 400.0, 79.0).fades(),
        "what lies between them would be blank"
    );
}
