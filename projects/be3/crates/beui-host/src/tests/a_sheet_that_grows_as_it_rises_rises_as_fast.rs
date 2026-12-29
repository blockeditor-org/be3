use super::*;
use crate::primitives::Frame;
use crate::reactive::*;
use crate::styled::*;

/// What a sheet holds may be measured anew in every frame it rises in: it heads for where that
/// puts it at the speed it has, not from rest each time.
#[test]
fn a_sheet_that_grows_as_it_rises_rises_as_fast() {
    let (still, grown) = (risen(0.0), risen(1.0));
    assert!(
        grown >= still,
        "after 6 frames it stands {grown} high, and one that does not grow {still}"
    );
}

/// How high a sheet stands 6 frames after it opened, holding `more` points more in each.
fn risen(more: f32) -> f32 {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(false);
    let holds = create_signal(200.0_f32);
    let document = build_node(move || {
        view! {
            <ModalSheet open={open} detent=Detent::Fit on_dismiss={move || open.set(false)}>
                <Frame height={holds} />
            </ModalSheet>
        }
    });
    let mut harness = Harness::sized(document, Vec2::new(400.0, 600.0));
    harness.settle();
    open.set(true);
    for _ in 0..6 {
        harness.frame(Vec::new());
        holds.update(|holds| *holds += more);
    }
    600.0 - harness.rect(harness.find("sheet.handle")).top()
}
