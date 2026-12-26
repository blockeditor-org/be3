use super::*;
use crate::primitives::*;
use crate::reactive::*;

#[derive(Clone, Copy, Debug)]
enum Mover {
    Offset,
    Canvas,
    Translate,
}

/// How many nodes a frame that moves `rows` measured rows looked at to tell of it, how many it
/// placed, how many rows heard, and where the followed one was told it is.
fn moved(mover: Mover, rows: usize) -> [usize; 3] {
    let _root = RootScope::new();
    let by = create_signal(0.0_f32);
    let heard = create_signal(0_usize);
    let followed = create_signal(Rect::NOTHING);
    let scroll = NodeRef::new();
    let document = build_node(move || {
        let content = view! {
            <List spacing=0.0>
                <ForEach value={(0..rows).collect::<Vec<usize>>()}>|row: usize|
                    <Row follows={row == 2} heard followed />
                </ForEach>
            </List>
        };
        let mover = match mover {
            Mover::Offset => view! {
                <Offset @node_ref=&scroll>{content}</Offset>
            },
            Mover::Canvas => view! {
                <Canvas
                    view={create_memo(move || {
                        Some(CanvasView::new(pos2(0.0, by.get()), 1.0))
                    })}
                >
                    <CanvasItem x=0.0 y=0.0 width=100.0 height={rows as f32 * 10.0}>
                        {content}
                    </CanvasItem>
                </Canvas>
            },
            Mover::Translate => view! {
                <Frame translate={create_memo(move || vec2(0.0, by.get()))}>{content}</Frame>
            },
        };
        view! {
            <List spacing=0.0>
                <Frame height=200.0>{mover}</Frame>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    assert_eq!(followed.get_untracked().top(), 20.0, "{mover:?}");
    heard.set(0);
    match mover {
        Mover::Offset => harness.document_mut().set_scroll_offset(scroll.get(), 15.0),
        Mover::Canvas | Mover::Translate => by.set(-15.0),
    }
    harness.frame(Vec::new());
    assert_eq!(
        followed.get_untracked().top(),
        5.0,
        "{mover:?}: who follows a row hears where it went"
    );
    let work = harness.document().performance().latest().work;
    [work.told_nodes, work.measured, heard.get_untracked()]
}

#[component]
fn Row(follows: bool, heard: Signal<usize>, followed: Signal<Rect>) -> NodeId {
    let row = view! {
        <Frame height=10.0 fill=Color32::WHITE />
    };
    let own = measure(row);
    create_effect(move || {
        if own.get().is_some() {
            heard.update(|heard| *heard += 1);
        }
    });
    if follows {
        create_effect(move || {
            if let Some(shown) = follow_window_rect(row) {
                followed.set(shown);
            }
        });
    }
    row
}

#[test]
fn what_moves_what_it_holds_tells_only_who_follows_it() {
    for mover in [Mover::Offset, Mover::Canvas, Mover::Translate] {
        let few = moved(mover, 100);
        assert_eq!(
            few[2], 0,
            "{mover:?}: a row's own place does not change as what holds it moves it"
        );
        assert_eq!(
            few,
            moved(mover, 10_000),
            "{mover:?}: nodes looked at to tell, nodes measured, rows that heard"
        );
    }
}
