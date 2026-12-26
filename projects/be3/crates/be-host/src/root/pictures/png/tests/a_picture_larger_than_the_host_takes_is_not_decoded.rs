use super::*;

#[test]
fn a_picture_larger_than_the_host_takes_is_not_decoded() {
    let side = be_wasm_sandbox_host::MAX_PICTURE_SIDE;
    let png = |width: u32, height: u32| {
        png_of(&vec![200; (width * height * 4) as usize], width, height).unwrap()
    };
    let (rgba, width, height) = pixels_of(&png(side, side / 2)).unwrap();
    assert_eq!((width, height), (side, side / 2));
    assert_eq!(rgba.len(), (side * side / 2 * 4) as usize);
    assert!(pixels_of(&png(side + 1, 1)).is_none());
    assert!(pixels_of(&png(1, side + 1)).is_none());
    // One whose header claims a huge picture is refused before anything is allocated for it.
    assert!(pixels_of(&png(20_000, 1)).is_none());
}
