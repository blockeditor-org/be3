use super::*;

#[test]
fn a_picture_is_no_larger_than_it_is_shown() {
    let made = Made::new()
        .chapter("a.xhtml", "a")
        .file("OPS/a.png", png(40, 30));
    for (largest, size) in [
        ((20, 20), (20, 15)),
        ((100, 100), (40, 30)),
        ((0, 9), (1, 1)),
    ] {
        let path = "OPS/a.png".to_owned();
        let Ok(Converted::Picture(picture)) = run(made.zip(), Task::Picture { path, largest })
        else {
            panic!("it is read");
        };
        assert_eq!((picture.width, picture.height), size);
        assert_eq!(picture.rgba.len() as u32, size.0 * size.1 * 4);
        assert_eq!(picture.rgba[..4], [10, 20, 30, 255]);
    }
}
