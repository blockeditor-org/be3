use super::*;

#[test]
fn a_view_laid_out_on_whole_pixels_is_covered_by_just_those() {
    let files = 392.0 / 1.5;
    assert_eq!(pixels_over(936.0 - files, 1.5), 1012);
    assert_eq!(
        pixels_over(1012.5 / 1.5, 1.5),
        1013,
        "half a pixel is covered"
    );
    assert_eq!(pixels_over(0.0, 2.0), 1);
}
