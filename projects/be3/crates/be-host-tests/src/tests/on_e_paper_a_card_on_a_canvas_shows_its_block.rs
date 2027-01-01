use super::*;

#[test]
fn on_e_paper_a_card_on_a_canvas_shows_its_block() {
    let mut host = HostTest::start(Options {
        gpu: true,
        epaper: true,
        ..Options::default()
    });
    with_a_checklist_on_a_canvas(&mut host);
    host.snapshot("on_e_paper_a_card_on_a_canvas_shows_its_block");
    host.close();
}
