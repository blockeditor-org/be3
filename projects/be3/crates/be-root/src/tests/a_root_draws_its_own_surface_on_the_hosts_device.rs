use super::*;
use crate::{DIALOG_SURFACE, ROOT_LAYER, ROOT_SURFACE};

#[test]
fn a_root_draws_its_own_surface_on_the_hosts_device() {
    let mut root = embedding();
    assert!(
        root.own_surface(ROOT_SURFACE).is_none(),
        "the root has drawn nothing of its own before its first frame"
    );
    let done = step(&mut root, 1);
    let own = layer_of(&done, ROOT_LAYER).expect("the root shows its own surface");
    assert_eq!(
        own.surface,
        be_lib_layers::Surface::Root(ROOT_SURFACE),
        "the root names its own surface by the id it drew it with"
    );
    let drawn = root
        .own_surface(ROOT_SURFACE)
        .expect("the host holds what the root presented to its own surface")
        .clone();
    let (width, height) = WINDOW;
    assert_eq!(
        drawn.size,
        (width as u32, height as u32),
        "the root drew its surface at the size it asked for, on the host's device"
    );
    assert_eq!(own.size, drawn.size, "its layer shows the whole of it");

    step(&mut root, 2);
    let kept = root
        .own_surface(ROOT_SURFACE)
        .expect("the surface still shows what the root presented");
    assert_eq!(
        kept.generation, drawn.generation,
        "a root that presents nothing new shows the same texture, so its host draws nothing anew"
    );
    assert!(
        root.own_surface(DIALOG_SURFACE).is_none(),
        "a surface the root never presented resolves to nothing"
    );
}
