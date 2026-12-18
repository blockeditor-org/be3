use super::*;
use crate::screen::FORMAT;

#[test]
fn a_handed_cursor_is_uploaded_once_and_sized_by_its_scale() {
    let (device, queue) =
        be_lib_dmabuf::testing::vulkan_device(beui_host::native::open_vulkan_device);
    let gpu = Gpu::new(device, queue, FORMAT, &Default::default());
    let handed = |rgba: Arc<[u8]>| Handed {
        pixels: CursorPixels {
            width: 4,
            height: 6,
            hotspot: (2, 4),
            rgba,
        },
        scale: 2.0,
    };
    let white: Arc<[u8]> = Arc::from([255u8; 4 * 6 * 4]);
    let mut cursors = Cursors::default();
    let shape = cursors.get(&gpu, &handed(Arc::clone(&white)));
    assert_eq!(
        (shape.size, shape.hotspot),
        (Vec2::new(2.0, 3.0), Vec2::new(1.0, 2.0)),
        "an image drawn at two pixels a point is half its pixels in points"
    );
    let again = cursors.get(&gpu, &handed(Arc::clone(&white)));
    assert!(
        Rc::ptr_eq(&shape, &again),
        "an image handed again is uploaded once"
    );
    let other = cursors.get(&gpu, &handed(Arc::from([0u8; 4 * 6 * 4])));
    assert!(
        !Rc::ptr_eq(&shape, &other),
        "another image is uploaded anew"
    );
}
