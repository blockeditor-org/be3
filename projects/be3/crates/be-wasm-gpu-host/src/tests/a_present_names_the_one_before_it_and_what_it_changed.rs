use super::web::*;
use super::*;

#[test]
fn a_present_names_the_one_before_it_and_what_it_changed() {
    let mut gpu = gpu();
    let device = device(&mut gpu, Vec::new()).unwrap();
    let context = canvas(&mut gpu, device, 0, (320, 200), Vec::new());
    gpu.present(context, None);
    let first = gpu.presented_surface(0).unwrap().clone();
    assert_eq!(first.previous, None, "the first present follows none");
    assert!(first.changed.is_none(), "and changed all of the canvas");

    let caret = CanvasRect {
        x: 10,
        y: 20,
        width: 2,
        height: 16,
    };
    gpu.present(context, Some(vec![caret]));
    let second = gpu.presented_surface(0).unwrap();
    assert_eq!(
        second.previous,
        Some(first.serial),
        "a host that drew the first knows what the second changed of it"
    );
    assert_ne!(
        second.generation, first.generation,
        "drawn into the other texture"
    );
    let changed = second.changed.as_deref().unwrap();
    assert!(
        matches!(
            changed,
            [CanvasRect {
                x: 10,
                y: 20,
                width: 2,
                height: 16
            }]
        ),
        "{changed:?}"
    );
    let second = second.serial;

    gpu.present(context, Some(vec![caret]));
    let third = gpu.presented_surface(0).unwrap();
    assert_eq!(
        third.generation, first.generation,
        "back in the first texture, so a host tells presents apart by their serials, not their textures"
    );
    assert_eq!(third.previous, Some(second));
    assert!(gpu.take_logged().is_empty());
}
