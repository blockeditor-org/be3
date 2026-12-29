use beui::styled::{Material, Pane, Size};

use super::*;

/// What the first presents of a view and of its menu lie on, a page drawn before them or not.
#[test]
fn a_view_and_its_menu_lie_on_their_effect_from_the_first() {
    let _root = RootScope::new();
    let program = || {
        Windowed::new(|_| {
            let items = view! {
                <styled::MenuItem label="Item" on_click={|| {}} />
            };
            view! {
                <styled::ContextMenu items>
                    <Pane material=Material::Chrome height=Size::Sm />
                </styled::ContextMenu>
            }
        })
        .reporting()
    };
    let bar = offered(true, true);
    let mut surface = launched(program());
    pane(&one(&mut surface, &bar));

    let mut surface = launched(program());
    let mut page = whole(100.0, 60.0);
    page.view = be_sdk::View::PREVIEW;
    let frames = surface.frame(&[page.clone()]);
    assert_eq!(frames[0].effects, []);
    let mut frames = surface.frame(&[page.clone(), bar.clone()]);
    pane(&frames.remove(1));
    assert!(!frames[0].changed, "a bar that comes draws no page anew");
    // As a dock's tab is hidden and shown again.
    let page_alone = surface.frame(&[page.clone()]);
    assert!(!page_alone[0].changed, "nor one that goes");
    let mut frames = surface.frame(&[page.clone(), bar.clone()]);
    pane(&frames.remove(1));

    press_secondary(&mut surface, &bar, pos2(20.0, 10.0));
    let mut frames = surface.frame(&[page, bar.clone()]);
    let menu = anchored_shown(&bar, &frames.remove(1).anchored[0]);
    pane(&one_anchored(&mut surface, &menu));
    assert!(!frames[0].changed, "nor does its menu");
}
