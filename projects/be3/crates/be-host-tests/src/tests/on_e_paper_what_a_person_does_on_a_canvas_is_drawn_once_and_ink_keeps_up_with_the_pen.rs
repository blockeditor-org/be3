use super::*;

/// As with a text, and no pen sample is inked in a later frame than the one that delivers it.
#[test]
fn on_e_paper_what_a_person_does_on_a_canvas_is_drawn_once_and_ink_keeps_up_with_the_pen() {
    let mut host = epaper(None);
    work_on_a_canvas(&mut host);
    host.close();
}
