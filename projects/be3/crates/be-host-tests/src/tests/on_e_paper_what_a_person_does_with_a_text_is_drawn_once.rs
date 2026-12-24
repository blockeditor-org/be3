use super::*;

/// `HostTest::settles_at_once` fails on anything a panel would flash. A text opens at once in this
/// order of its apps' steps, not in every one (projects/be3/plans/epaper_frames.md, step 7).
#[test]
fn on_e_paper_what_a_person_does_with_a_text_is_drawn_once() {
    let mut host = epaper(None);
    work_in_a_text(&mut host);
    host.settles_at_once("the text opening", |host| tap(host, "TreeItem \"N\""));
    host.close();
}
