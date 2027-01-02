use super::*;
use crate::primitives::*;
use crate::reactive::*;

const ROW: f32 = 20.0;
const VIEW: f32 = 100.0;
const ROWS: usize = 60;

/// Narrows a list as a search does, its rows found best first, and brings the rows back, revealing
/// one of them each time: that one is in view after the one frame, whatever was held in place.
#[test]
fn a_filtered_list_that_reveals_its_highlight_settles_with_it_in_view() {
    let _root = crate::reactive::RootScope::new();
    let shown = create_signal((0..ROWS).collect::<Vec<usize>>());
    let built = std::rc::Rc::new(std::cell::RefCell::new([None::<NodeId>; ROWS]));
    let nodes = built.clone();
    let document = build_node(move || {
        let row = move |row: usize| {
            // Made of parts, any of which may be what is held.
            let node = view! {
                <List spacing=0.0>
                    <Frame height={ROW / 2.0} />
                    <Frame height={ROW / 2.0} />
                </List>
            };
            built.borrow_mut()[row] = Some(node);
            node
        };
        view! {
            <PlainScroll>
                <ForEach value={shown} view={row} />
            </PlainScroll>
        }
    });
    let mut harness = Harness::sized(document, vec2(100.0, VIEW));
    harness.frame(Vec::new());
    for step in 0..200_usize {
        // Narrowed at every other step, to other rows and in the other order each time; what is
        // highlighted is a row shown before and after.
        let every = 2 + step / 2 % 7;
        let mut found: Vec<usize> = (0..ROWS)
            .filter(|row| (row + step / 2) % every == 0)
            .collect();
        let highlight = found[(step / 2 * 7) % found.len()];
        if step % 4 == 0 {
            found.reverse();
        }
        shown.set(match step % 2 == 0 {
            true => found,
            false => (0..ROWS).collect(),
        });
        let node = nodes.borrow()[highlight].expect("the highlighted row is built");
        harness
            .document_mut()
            .reveal(node, None, beui::OffsetMove::Jumps);
        harness.frame(Vec::new());
        let rect = harness.rect(node);
        assert!(
            rect.top() >= -0.01 && rect.bottom() <= VIEW + 0.01,
            "in step {step} row {highlight} is at {rect:?}"
        );
    }
}
