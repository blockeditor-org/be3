use super::*;
use crate::reactive::*;
use crate::styled::*;

/// In a dropdown and in a sheet, a row that can't be done takes the highlight as the others do.
#[test]
fn the_keys_light_a_menu_row_that_cannot_be_done_too() {
    let _root = crate::reactive::RootScope::new();
    for finger in [false, true] {
        let (document, [button]) = toolbar_of(|| {
            [view! {
                <Button
                    label="Edit"
                    menu={view! {
                        <MenuItem label="Rename" />
                        <MenuItem label="Paste" disabled=true />
                    }}
                />
            }]
        });
        let mut harness = Harness::sized(document, TALL_VIEWPORT);
        harness.settle();
        let at = harness.center(button);
        match finger {
            true => {
                harness.touch(TouchPhase::Start, at);
                harness.touch(TouchPhase::End, at);
            }
            false => harness.click(at),
        }
        harness.settle();
        let root = harness.document().root().expect("the document has a root");
        let paste = find_text(harness.document(), root, "Paste", Match::Exact);
        let paste = harness.center(paste.expect("the menu is open"));
        let lit = |harness: &mut Harness| {
            let output = harness.frame(Vec::new());
            let found = output.main().shapes().iter().any(|shape| match shape {
                crate::native::Shape::Rect { rect, color, .. } => {
                    (30.0..60.0).contains(&rect.height())
                        && rect.contains(paste)
                        && color.alpha() > 0
                }
                _ => false,
            });
            found
        };
        let before = lit(&mut harness);
        assert!(!before, "with a finger: {finger}");
        harness.key(Key::End, Modifiers::NONE);
        harness.settle();
        assert!(lit(&mut harness), "with a finger: {finger}");
    }
}
