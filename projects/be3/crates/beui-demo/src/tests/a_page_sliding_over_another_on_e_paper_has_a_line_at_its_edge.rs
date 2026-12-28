use beui::{BackEdge, BackGesture};

use super::*;

const PHONE: Vec2 = Vec2::new(390.0, 844.0);

#[test]
fn a_page_sliding_over_another_on_e_paper_has_a_line_at_its_edge() {
    let mut test = demo_in(PHONE, beui::ThemeKind::EPaper);
    open(&mut test, Page::Buttons);
    test.frame(vec![
        Input::Back(BackGesture::Started {
            edge: BackEdge::Left,
        }),
        Input::Back(BackGesture::Progressed(1.0)),
    ]);
    test.snapshot("a_page_sliding_over_another_on_e_paper_has_a_line_at_its_edge");
}
