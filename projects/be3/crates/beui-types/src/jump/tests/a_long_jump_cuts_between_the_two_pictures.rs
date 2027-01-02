use super::*;

#[test]
fn a_long_jump_cuts_between_the_two_pictures() {
    let jump = Jump::new(-481.0, 400.0, 256.0);
    assert!(jump.fades());
    let first = jump.at(Duration::ZERO).unwrap();
    assert!(first.old.abs() < 0.01 && (first.new + 160.0).abs() < 0.01);
    assert!(first.old_opacity > 0.99 && first.new_opacity < 0.01);
    let late = jump.at(Duration::from_millis(150)).unwrap();
    assert_eq!(late.old_opacity, 0.0);
    assert!(late.new_opacity > 0.9 && late.new_opacity < 1.0);
    assert_eq!(jump.at(Duration::from_millis(220)), None);
}
