use beui_host::native::SkrifaFonts;

use super::*;

/// Displays the root turned off stay off through frames nobody asked for, and come back in the
/// first frame that carries input.
#[test]
fn displays_turned_off_come_back_once_the_session_is_used() {
    let mut document = started();
    let context = Context::new(SkrifaFonts::default());
    let mut frame = |used: bool| {
        context.clock().advance(std::time::Duration::from_secs(1));
        if used {
            Linux::used();
        }
        let _ = context.run(|context| {
            Linux::before(context, Rect::ZERO, &mut document);
            Linux::after(context);
        });
        Linux::displays_off()
    };
    assert!(!frame(false));
    Linux::turn_displays_off();
    assert!(frame(false), "nobody used it");
    assert!(!frame(true), "input wakes them");
    Linux::exiting();
    drop(document);
}
