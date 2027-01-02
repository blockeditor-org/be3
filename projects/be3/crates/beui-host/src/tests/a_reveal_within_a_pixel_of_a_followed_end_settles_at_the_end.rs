use super::*;
use crate::primitives::*;
use crate::reactive::*;

const VIEW: f32 = 100.0;

/// What starts a pixel above the view of a scroll at its end counts as shown there: the end
/// is followed on, and neither takes the offset back from the other.
#[test]
fn a_reveal_within_a_pixel_of_a_followed_end_settles_at_the_end() {
    let _root = crate::reactive::RootScope::new();
    let last = create_signal(21.0_f32);
    let (offset, row) = (NodeRef::new(), NodeRef::new());
    let document = build_node({
        let (offset, row) = (offset.clone(), row.clone());
        move || {
            view! {
                <Offset @node_ref=&offset follow_end=true>
                    <List spacing=0.0>
                        <Frame height=100.0 />
                        <Frame @node_ref=&row height=20.0 />
                        <Frame height=60.0 />
                        <Frame height={last} />
                    </List>
                </Offset>
            }
        }
    });
    let (offset, row) = (offset.get(), row.get());
    let mut harness = Harness::sized(document, vec2(100.0, VIEW));
    harness.frame(Vec::new());
    assert_eq!(harness.document().scroll_offset(offset), 101.0);

    harness
        .document_mut()
        .reveal(row, None, beui::OffsetMove::Jumps);
    harness.frame(Vec::new());
    assert!(harness.document().performance().latest().layout_passes <= 2);
    assert_eq!(harness.document().scroll_offset(offset), 101.0);

    with_installed(harness.document_mut(), || last.set(50.0));
    harness.frame(Vec::new());
    assert_eq!(harness.document().scroll_offset(offset), 130.0);

    harness
        .document_mut()
        .reveal(row, None, beui::OffsetMove::Jumps);
    harness.frame(Vec::new());
    assert!(harness.document().performance().latest().layout_passes <= 3);
    assert_eq!(harness.document().scroll_offset(offset), 100.0);
}
