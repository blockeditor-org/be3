use super::*;
use beui::{Input, Key};

#[test]
fn the_grid_sample_adds_up_the_costs_a_formula_names() {
    let mut test = alone(Vec2::new(1100.0, 1100.0), Page::Tree);
    test.frame(Vec::new());
    reveal(&mut test, "demo.budget.cell.6.0");
    test.frame(Vec::new());
    test.click("demo.budget.cell.5.1");
    test.frame(vec![Input::Text("=".to_owned())]);
    test.settle();
    test.click("demo.budget.cell.0.1");
    test.frame(vec![Input::Text("+mu".to_owned())]);
    test.settle();
    test.snapshot("a_grids_formula_typed");
    press_key(&mut test, Key::Tab);
    press_key(&mut test, Key::Enter);
    test.settle();
    press_key(&mut test, Key::ArrowUp);
    test.settle();
    assert_eq!(test.label("demo.budget.formula"), "=B1+B3");
    test.snapshot("a_grids_formula_read");
}
