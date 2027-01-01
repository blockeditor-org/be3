use super::*;
use beui::{ClipItem, Input, Key, Modifiers, ThemeKind};

/// Every part of a grid by the keyboard alone, and text from another program.
#[test]
fn the_grid_sample_is_gone_over_typed_in_filled_and_pasted_into() {
    // Tall enough to show the sample without scrolling the page.
    let mut test = alone(Vec2::new(1100.0, 1100.0), Page::Tree);
    test.frame(Vec::new());
    reveal(&mut test, "demo.budget.cell.6.0");
    test.frame(Vec::new());
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };

    test.click("demo.budget.cell.1.0");
    press_key_with(&mut test, Key::ArrowDown, shift);
    press_key_with(&mut test, Key::ArrowRight, shift);
    test.settle();
    test.snapshot("a_range_of_a_grids_cells");
    themed(&mut test, ThemeKind::Light);
    test.settle();
    test.snapshot("a_range_of_a_grids_cells_light");
    themed(&mut test, ThemeKind::EPaper);
    test.settle();
    test.snapshot("a_range_of_a_grids_cells_e_paper");
    themed(&mut test, ThemeKind::Dark);

    press_key(&mut test, Key::Escape);
    press_key_with(&mut test, Key::End, Modifiers::CTRL);
    press_key(&mut test, Key::Home);
    press_key(&mut test, Key::ArrowDown);
    test.frame(vec![Input::Paste(ClipItem::text(
        "Food\tabout 800\nMusic\t450\n",
    ))]);
    test.settle();
    assert!(
        test.shown("demo.budget.cell.8.0"),
        "a paste makes the rows it needs, and one more to type in"
    );

    test.click("demo.budget.cell.5.1");
    test.frame(vec![Input::Text("12".to_owned())]);
    test.settle();
    test.snapshot("a_grids_cell_typed_in");
    press_key(&mut test, Key::Tab);
    test.settle();
    press_key(&mut test, Key::Space);
    test.settle();
    assert!(
        !test.shown("demo.budget.typing"),
        "a Space that ticks a box types nothing"
    );
    test.snapshot("a_grids_box_ticked");

    press_key_with(&mut test, Key::End, Modifiers::CTRL);
    press_key_with(&mut test, Key::ArrowDown, shift);
    press_key_with(&mut test, Key::D, Modifiers::CTRL);
    test.settle();
    assert!(
        test.shown("demo.budget.cell.9.0"),
        "a fill over the blank row at the end makes it"
    );
}
