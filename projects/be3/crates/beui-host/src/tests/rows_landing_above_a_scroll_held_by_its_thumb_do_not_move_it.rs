use super::*;
use crate::primitives::*;
use crate::reactive::*;
use crate::styled::Scroll;

const ROW: f32 = 30.0;

#[test]
fn rows_landing_above_a_scroll_held_by_its_thumb_do_not_move_it() {
    let _root = crate::reactive::RootScope::new();
    let rows = create_signal((100..200).collect::<Vec<usize>>());
    let (scroll, watched) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        let row = move |row: usize| match row == 150 {
            true => view! {
                <Frame @node_ref=&watched height=ROW />
            },
            false => view! {
                <Frame height=ROW />
            },
        };
        view! {
            <List spacing=0.0>
                <ListItem grow=1.0>
                    <Scroll @node_ref=&scroll>
                        <List spacing=0.0>
                            <ForEach value={rows} view={row} />
                        </List>
                    </Scroll>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let bar = harness.rect(
        harness
            .document()
            .children(scrollbar_of(&harness, scroll.get()))[0],
    );
    let mut at = pos2(bar.center().x, bar.top() + 5.0);
    let top = |harness: &Harness| harness.rect(watched.get()).top();

    harness.down(at, PointerButton::Primary);
    let pressed = top(&harness);
    let mut last = pressed;
    for frame in 0..40 {
        // Rows land with a move of the pointer, and with it still.
        if frame == 20 || frame == 30 {
            rows.update(|rows| {
                *rows = (rows[0] - 40..rows[0])
                    .chain(rows.iter().copied())
                    .collect()
            });
        }
        match frame {
            30 => drop(harness.frame(Vec::new())),
            _ => {
                at.y += 1.0;
                harness.hover(at);
            }
        }
        let now = top(&harness);
        // A point of the pointer is about 10 to 20 points of the rows.
        let steps = match frame {
            30 => 0.0..=0.0,
            _ => 5.0..=30.0,
        };
        assert!(
            steps.contains(&(last - now)),
            "in frame {frame} the rows went from {last} to {now}"
        );
        last = now;
    }

    harness.key_down(Key::Escape);
    harness.frame(Vec::new());
    assert!(
        (top(&harness) - pressed).abs() <= 1.0,
        "Escape goes back to what was shown at the press: {} rather than {pressed}",
        top(&harness)
    );
    harness.up(at, PointerButton::Primary);
}
