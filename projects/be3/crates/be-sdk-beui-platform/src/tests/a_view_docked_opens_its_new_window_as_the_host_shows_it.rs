use beui::styled::{Material, Pane, Size};

use super::*;

/// An app shows a view that is docked in another window than before (be-sdk-beui's `ModuleWindows`).
#[test]
fn a_view_docked_opens_its_new_window_as_the_host_shows_it() {
    let _root = RootScope::new();
    let program = Windowed::new(|_| {
        view! {
            <Pane material=Material::Chrome height=Size::Sm />
        }
    });
    let mut surface = launched(program.reporting());
    let free = offered(true, true);
    let across = pane(&one(&mut surface, &free));
    let docked = ShownView {
        docked: true,
        ..offered(true, true)
    };
    let frame = one(&mut surface, &docked);
    assert_eq!(pane(&frame), across, "its first picture has its glass");
}
