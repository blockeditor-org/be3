use super::*;

#[test]
fn an_owner_loses_no_update_while_the_user_never_stops() {
    let mut ends = Ends::new();
    for step in 0..60_u32 {
        ends.resize(0.2 + (step % 7) as f32 * 0.1);
        if step.is_multiple_of(10) {
            ends.guest.open.push(format!("panel {step}"));
            ends.declare();
        }
        // Each end is always three edits behind the other.
        if ends.up.len() > 3 {
            ends.hear_up();
        }
        if ends.down.len() > 3 {
            ends.hear_down();
        }
        if step % 10 == 9 {
            while let Some(taken) = ends.hear_up() {
                assert_eq!(
                    taken,
                    Ok(()),
                    "a splitter's lengths are no panel's business"
                );
            }
            let mut open = ends.guest.open.clone();
            open.sort();
            assert_eq!(ends.tabs(), open, "it is open though the drag goes on");
            assert!(!ends.down.is_empty(), "the guest has yet to hear of it all");
        }
    }
    ends.settle();
}
