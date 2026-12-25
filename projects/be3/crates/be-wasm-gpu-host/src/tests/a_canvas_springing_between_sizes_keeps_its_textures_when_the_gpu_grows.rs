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
            false => assert_eq!(
                made,
                SPRING.len() as u64,
                "a texture for every size, drawn once each"
            ),
            true => assert_eq!(
                made, 2,
                "the first textures, made its size, hold every smaller size it springs through"
            ),
        }
        // Held at one size, it settles into textures of that size, which draw nothing beyond it.
        for _ in 0..30 {
            let _ = current(&mut gpu, context);
            gpu.present(context, None);
        }
        let texture = current(&mut gpu, context);
        assert_eq!((texture.width(), texture.height()), (419, 639));
        // The last size's second, or both of the settled size's.
        let settled = match grows {
            false => 1,
            true => 2,
        };
        assert_eq!(gpu.textures_made, made + settled);
        assert!(gpu.take_logged().is_empty());
    }
}
