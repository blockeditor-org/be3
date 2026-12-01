use super::*;
use crate::presents::{Presents, REDRAW_WAIT};
use std::time::Duration;

#[test]
fn a_redraw_that_never_comes_holds_input_back_only_briefly() {
    // A minimised window gets no redraw; its input is still taken in.
    let start = Instant::now();
    let mut presents = Presents::default();
    presents.ran_ahead(start);
    assert!(!presents.may_run(start + REDRAW_WAIT - Duration::from_millis(1)));
    assert!(presents.may_run(start + REDRAW_WAIT));
}
