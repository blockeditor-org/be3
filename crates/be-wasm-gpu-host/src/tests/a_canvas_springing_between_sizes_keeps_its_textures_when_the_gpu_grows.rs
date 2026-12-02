use super::web::*;
use super::*;

/// The widths a dock's pane sprang through moving to a new drop zone, at 639 pixels high: 23
/// sizes in 27 frames, measured in be-host.
const SPRING: [u32; 24] = [
    839, 817, 765, 700, 635, 576, 526, 486, 456, 435, 421, 413, 410, 409, 410, 411, 412, 413, 414,
    415, 416, 417, 418, 419,
];

#[test]
fn a_canvas_springing_between_sizes_keeps_its_textures_when_the_gpu_grows() {
    for grows in [false, true] {
        let mut gpu = match grows {
            true => gpu().growing(),
            false => gpu(),
        };
        let device = device(&mut gpu, Vec::new()).unwrap();
        let context = canvas(&mut gpu, device, 0, (SPRING[0], 639), Vec::new());
        for width in SPRING.into_iter().skip(1) {
            gpu.resize(context, width, 639);
            let texture = current(&mut gpu, context);
            assert!(texture.width() >= width && texture.height() >= 639);
            assert_eq!(
                gpu.age(context),
                0,
                "a texture kept across a resize holds the old size's frame, so it is drawn whole"
            );
            gpu.present(context, None);
            assert_eq!(
                gpu.presented_surface(0).map(|shown| shown.canvas),
                Some((width, 639))
            );
        }
        let made = gpu.textures_made;
        match grows {
            false => assert_eq!(made, 2 * SPRING.len() as u64, "two textures for every size"),
            true => assert_eq!(
                made, 2,
                "the first textures hold every size the pane springs through"
            ),
        }
        assert!(gpu.take_logged().is_empty());
    }
}
