use super::*;

#[test]
fn a_sheet_and_a_dialog_on_e_paper_dim_nothing_and_have_a_line() {
    let mut test = demo_in(WIDE, beui::ThemeKind::EPaper);
    reveal(&mut test, "demo.dialog.modal");
    test.click("demo.dialog.modal");
    test.settle();
    test.snapshot("a_dialog_on_e_paper_dims_nothing");

    let mut test = demo_in(Vec2::new(390.0, 844.0), beui::ThemeKind::EPaper);
    open(&mut test, Page::Overlays);
    reveal(&mut test, "demo.rename.open");
    test.click("demo.rename.open");
    test.settle();
    test.snapshot("a_sheet_on_e_paper_dims_nothing");
}
