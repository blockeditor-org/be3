use super::*;
use crate::primitives::*;
use crate::reactive::*;

const ROW: f32 = 30.0;
const AT: Pos2 = pos2(50.0, 150.0);

/// What a person does to the scroll in the frame of a number, after rows have landed in it.
type Way = fn(&mut Harness, usize);

fn flings(harness: &mut Harness, frame: usize) {
    match frame {
        0 => drop(harness.touch(TouchPhase::Start, AT)),
        1..=3 => drop(harness.touch(TouchPhase::Move, AT - vec2(0.0, frame as f32 * 20.0))),
        4 => drop(harness.touch(TouchPhase::End, AT - vec2(0.0, 60.0))),
        _ => drop(harness.frame(Vec::new())),
    }
}

fn drags(harness: &mut Harness, frame: usize) {
    match frame {
        0 => drop(harness.touch(TouchPhase::Start, AT)),
        // Held still for a frame in the middle.
        6 => drop(harness.frame(Vec::new())),
        _ => drop(harness.touch(TouchPhase::Move, AT - vec2(0.0, frame as f32 * 12.0))),
    }
}

fn wheels(harness: &mut Harness, _: usize) {
    harness.scroll_at(AT, vec2(0.0, 9.0), Modifiers::NONE);
}

/// Where a row shown the whole time is after each frame of `way`, rows landing above in the
/// `lands`th.
fn shown(way: Way, lands: Option<usize>) -> Vec<f32> {
    let _root = crate::reactive::RootScope::new();
    let rows = create_signal((100..140).collect::<Vec<usize>>());
    let watched = NodeRef::new();
    let document = build_node(move || {
        let row = move |row: usize| match row == 116 {
            true => view! {
                <Frame @node_ref=&watched height=ROW />
            },
            false => view! {
                <Frame height=ROW />
            },
        };
        view! {
            <PlainScroll offset=360.0>
                <ForEach value={rows} view={row} />
            </PlainScroll>
        }
    });
    let mut harness = Harness::sized(document, vec2(100.0, 200.0));
    harness.frame(Vec::new());
    (0..12)
        .map(|frame| {
            if lands == Some(frame) {
                rows.update(|rows| *rows = (90..100).chain(rows.iter().copied()).collect());
            }
            way(&mut harness, frame);
            harness.rect(watched.get()).top()
        })
        .collect()
}

#[test]
fn rows_landing_above_as_a_person_scrolls_leave_the_scroll_where_it_would_have_been() {
    for (name, way) in [
        ("a fling", flings as Way),
        ("a held finger", drags),
        ("a wheel", wheels),
    ] {
        let alone = shown(way, None);
        assert!(
            (alone[0] - alone[11]).abs() > 60.0,
            "{name} scrolls while it is watched: {alone:?}"
        );
        for lands in 0..12 {
            let landed = shown(way, Some(lands));
            let furthest = alone.iter().zip(&landed).map(|(a, b)| (a - b).abs());
            assert!(
                furthest.fold(0.0, f32::max) <= 1.0,
                "rows landed above in frame {lands} of {name}: {landed:?} rather than {alone:?}"
            );
        }
    }
}
