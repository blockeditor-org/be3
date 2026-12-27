use super::*;

#[test]
fn the_main_pointer_is_a_finger_only_where_nothing_else_points() {
    let device = |touch, pointer| Points { touch, pointer };
    let (screen, mouse, keyboard) = (
        device(true, false),
        device(false, true),
        device(false, false),
    );
    let mut attached = vec![keyboard, screen];
    assert_eq!(main_pointer(attached.clone()), MainPointer::Coarse);
    attached.push(mouse);
    assert_eq!(
        main_pointer(attached.clone()),
        MainPointer::Fine,
        "a mouse beside the touch screen"
    );
    attached.pop();
    assert_eq!(
        main_pointer(attached),
        MainPointer::Coarse,
        "the mouse unplugged again"
    );
    assert_eq!(main_pointer([mouse]), MainPointer::Fine);
    assert_eq!(main_pointer([]), MainPointer::Fine, "nothing attached");
}
