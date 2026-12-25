use super::web::*;
use super::*;

#[test]
fn a_still_canvas_keeps_only_the_texture_it_shows() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let context = canvas(&mut gpu, device, 0, (320, 200), Vec::new());
    let _ = current(&mut gpu, context);
    gpu.present(context, None);
    assert_eq!(gpu.textures_made, 1, "a canvas drawn once has one texture");

    for _ in 0..3 {
        let _ = current(&mut gpu, context);
        gpu.present(context, None);
    }
    assert_eq!(gpu.textures_made, 2, "a moving one draws two in turn");
    assert_eq!(gpu.age(context), 2);

    let shown = gpu.surface(0).map(|(texture, _)| texture.clone());
    gpu.surfaces[&0].resting.let_go_now();
    assert_eq!(gpu.surface(0).map(|(texture, _)| texture.clone()), shown);
    assert_eq!(
        gpu.age(context),
        1,
        "the next is made holding what the canvas shows"
    );
    let next = current(&mut gpu, context);
    assert_eq!(gpu.age(context), 1);
    assert_eq!(gpu.textures_made, 3);
    gpu.present(context, None);
    assert_eq!(gpu.surface(0).map(|(texture, _)| texture), Some(&next));
    assert_eq!(gpu.age(context), 2);
    assert!(gpu.take_logged().is_empty());
}
