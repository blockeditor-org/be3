use super::*;

/// `HostTest::settles_at_once` fails on anything a panel would flash. Opening a text is not here
/// yet (projects/be3/plans/epaper_frames.md, step 7).
#[test]
fn on_e_paper_what_a_person_does_with_a_text_is_drawn_once() {
    let mut host = epaper(None);
    work_in_a_text(&mut host);
    host.close();
}
