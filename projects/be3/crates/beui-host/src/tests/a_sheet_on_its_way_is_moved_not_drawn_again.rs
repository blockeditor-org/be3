use super::*;
use crate::reactive::*;
use crate::styled::{ColorRole, Detent, Frame, List, ModalSheet, Size, Space, VirtualList};

const ROW: f32 = 25.0;

/// An escaped sheet's picture is all of it, under the screen's end too, a list's rows among it, so
/// rising, dragged and leaving it is only placed; what it holds changing draws it again.
#[test]
fn a_sheet_on_its_way_is_moved_not_drawn_again() {
    let _root = RootScope::new();
    let open = create_signal(true);
    let filled = create_signal(ColorRole::Surface);
    let built = StoredCell::new(0_usize);
    let document = build_node(move || {
        view! {
            <ModalSheet open={open} detent=Detent::Fit on_close={move || open.set(false)}>
                <List spacing=Space::None>
                    <Frame height=Size::Custom(50.0) fill={filled} />
                    <VirtualList value={indices(40)} item_size=ROW>|_: ReadSignal<usize>| {
                        built.set(built.get() + 1);
                        view! {
                            <Frame height=Size::Custom(ROW) fill=ColorRole::Accent />
                        }
                    }</VirtualList>
                </List>
            </ModalSheet>
        }
    });
    let mut harness = Harness::sized(document, vec2(400.0, 300.0));
    give_layer_space(&mut harness);
    let frame = |harness: &mut Harness| {
        let output = harness.frame(Vec::new());
        let shown = output.escaped.first();
        shown.map(|shown| (shown.layer.rect, shown.output.changed))
    };
    let moving = |harness: &mut Harness| {
        let mut places = Vec::new();
        for _ in 0..40 {
            if let Some((rect, changed)) = frame(harness) {
                places.push((rect.min.y, rect.size(), changed));
            }
        }
        places
    };
    let rising = moving(&mut harness);
    let last = *rising.last().expect("it is up");
    let sized: Vec<_> = rising
        .iter()
        .filter(|(_, size, _)| *size == last.1)
        .collect();
    assert!(
        sized.len() > 5,
        "it takes its whole size as it sets out: {rising:?}"
    );
    assert!(sized[0].0 > last.0 + 20.0, "it rises: {rising:?}");
    let drawn = sized.iter().filter(|(_, _, changed)| *changed).count();
    assert!(drawn <= 1, "drawn {drawn} times as it rose: {rising:?}");
    let (tall, rows) = (last.1.y - 100.0, built.get());
    assert!(rows as f32 * ROW > tall, "{rows} rows in {tall}");

    filled.set(ColorRole::Accent);
    let (rect, changed) = frame(&mut harness).expect("it is up");
    assert!(changed, "what it holds is another colour");
    assert_eq!(rect.min.y, last.0);

    open.set(false);
    let leaving = moving(&mut harness);
    let drawn = leaving.iter().filter(|(_, _, changed)| *changed).count();
    // Setting out, it settles on the height it leaves with.
    assert!(leaving.len() > 3 && drawn <= 1, "{leaving:?}");
    assert!(leaving.last().expect("it left").0 > last.0 + 20.0);
}
