use super::*;
use be_type_database::database_schema::ChoiceColor;

#[test]
fn a_highlight_and_a_color_show_on_the_cells_selected() {
    let (mut harness, fields) = words(&[&["Rent", "due"], &["Food", "paid"], &["Trip", "due"]]);
    let highlight = [StylePart::Highlight(Some(ChoiceColor::Yellow))];
    let color = [StylePart::Color(Some(ChoiceColor::Green))];
    for line in 0..2 {
        restyle(&mut harness, line, fields[0], &highlight);
        restyle(&mut harness, line, fields[1], &color);
    }
    harness.drag(cell(0, fields[0]), cell(2, fields[1]));
    harness.run();
    harness.snapshot_looks("styled_cells_selected");
}
