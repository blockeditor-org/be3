use be_lib_texture_readback::Pixels;

use crate::drawing::difference;

#[test]
fn a_picture_on_a_larger_texture_differs_only_where_it_shows_something_else() {
    let picture = |width: u32, height: u32, odd: Option<(u32, u32)>| Pixels {
        width,
        height,
        rgba: (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|at| match (at.0 < 3 && at.1 < 2, odd == Some(at)) {
                (true, false) => [at.0 as u8 * 50, at.1 as u8 * 50, 0, 255],
                _ => [200; 4],
            })
            .collect(),
    };
    let seen = |held: &Pixels, looked: fn(u32, u32) -> bool| {
        difference(held, &picture(3, 2, None), (3, 2), looked).map(|(_, told)| told)
    };
    assert_eq!(seen(&picture(5, 4, None), |_, _| true), None);
    let odd = picture(5, 4, Some((2, 1)));
    let told = seen(&odd, |_, _| true).expect("a pixel differs");
    assert!(told.starts_with("1 pixels"), "{told}");
    assert!(told.ends_with("columns 2 to 2, rows 1 to 1"), "{told}");
    assert_eq!(seen(&odd, |x, _| x < 2), None);
}
