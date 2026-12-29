use super::*;

#[test]
fn a_hosted_state_waiting_for_the_editor_is_replaced_by_the_latest() {
    let hosted = |mode| {
        DockUpdate::Hosted(Some(DockHosted {
            mode,
            ..hosted(&declaration(), Vec::new())
        }))
    };
    let close = DockUpdate::Event(crate::DockTabEvent::Close(DockTabPath::own(1)));
    let (tiled, stacked) = (crate::DockMode::Tiled, crate::DockMode::Stacked);
    let mut waiting = Vec::new();
    for update in [hosted(tiled), close.clone(), hosted(stacked)] {
        DockUpdate::queue(&mut waiting, update);
    }
    assert_eq!(waiting, [close, hosted(stacked)]);
    round_trips(&waiting);
}
