use super::*;

#[test]
fn stepping_from_a_row_that_left_the_view_goes_on_from_its_place() {
    for (step, next) in [(1, "delta"), (-1, "beta")] {
        let mut fixture = named_table(&["alpha", "beta", "gamma", "delta", "epsilon"]);
        let name = fixture.fields[0];
        let data = fixture.data();
        fixture.harness.click("database-view.search");
        fixture.run();
        fixture.harness.type_text("a");
        fixture.settle();
        let gamma = fixture.row(2);
        data.cells.select(Line::Row(gamma), Some(name));
        fixture.settle();

        data.set_cell(
            Line::Row(gamma),
            name,
            Some(DatabaseValue::String("hidden".into()).into()),
        );
        fixture.settle();
        assert!(
            data.lines
                .with_untracked(|lines| !lines.contains(&Line::Row(gamma)))
        );
        let selected = data.cells.picked.get_untracked().map(|held| held.row);
        assert_eq!(selected, Some(Line::Row(gamma)), "it can still be edited");

        data.cells.step(step, 0);
        let Some(Line::Row(row)) = data.cells.picked.get_untracked().map(|held| held.row) else {
            panic!("a row is selected")
        };
        assert_eq!(fixture.database().title(row, Some(name)), next);
    }
}
